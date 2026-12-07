//! Runs a verified tool script for the Tools pane (SPEC.md section 5) and streams its output
//! line by line. Based on `rctools`' runner in the RustControll-Tools repo.
//!
//! - Not elevated: PowerShell runs the script with the inputs as `RC_INPUT_*` variables and
//!   pipes its output here.
//! - Admin tools: Windows asks for admin rights (UAC). The elevated PowerShell checks the
//!   script's SHA-256 again itself and runs a copy from a new folder under `C:\Windows\Temp`
//!   that only admins can change, so nothing on the PC can swap the script after the check. It
//!   writes its output to a log file, which this side follows (an elevated process's output
//!   can't be piped).
//!
//! Both wrappers go to PowerShell with `-EncodedCommand`, never as files.

use hbb_common::{
    base64::{engine::general_purpose::STANDARD, Engine},
    log,
};
use std::{
    fs,
    io::{BufRead, BufReader, Read},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// ERROR_CANCELLED: the customer clicked No on the UAC prompt.
const UAC_REFUSED: i32 = 1223;
const PS_ARGS: [&str; 4] = ["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass"];

pub enum Event {
    /// `kind` is "out", "err" or "sys".
    Line { kind: &'static str, text: String },
    Done { code: i32 },
}

pub struct Job {
    pub title: String,
    /// The script's exact bytes, already checked against the signed list.
    pub script: Vec<u8>,
    pub sha256: String,
    pub inputs: Vec<(String, String)>,
    pub admin: bool,
}

#[derive(Default)]
struct State {
    pid: Option<u32>,
    elevated: bool,
    done: bool,
    /// The script sees this path as `RC_STOP_FILE`; creating it asks the script to stop.
    stop_file: Option<PathBuf>,
    stop_wanted: bool,
}

impl State {
    fn ask_to_stop(&mut self) {
        self.stop_wanted = true;
        if let Some(f) = &self.stop_file {
            let _ = fs::write(f, b"stop");
        }
    }
}

/// A running (or finished) job.
#[derive(Clone, Default)]
pub struct Handle(Arc<Mutex<State>>);

impl Handle {
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn is_done(&self) -> bool {
        self.lock().done
    }

    /// Asks the run to stop: first through `RC_STOP_FILE` (scripts that watch it clean up and
    /// exit), then, for a run that is not elevated, by ending it after 3 seconds. An elevated
    /// run that does not watch the file can only be ended from Task Manager.
    pub fn stop(&self) -> Result<(), String> {
        let mut s = self.lock();
        if s.done {
            return Ok(());
        }
        s.ask_to_stop();
        if s.elevated {
            return Ok(());
        }
        let Some(pid) = s.pid else {
            return Ok(());
        };
        drop(s);
        let h = self.clone();
        thread::spawn(move || {
            for _ in 0..30 {
                if h.is_done() {
                    return;
                }
                thread::sleep(Duration::from_millis(100));
            }
            let _ = Command::new("taskkill")
                .args(["/T", "/F", "/PID", &pid.to_string()])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        });
        Ok(())
    }

    fn set_stop_file(&self, f: PathBuf) {
        let mut s = self.lock();
        s.stop_file = Some(f);
        if s.stop_wanted {
            s.ask_to_stop();
        }
    }
}

/// Starts a run on a worker thread. `emit` gets every output line, then `Done`.
pub fn start(job: Job, emit: impl Fn(Event) + Send + 'static) -> Handle {
    let handle = Handle::default();
    let h = handle.clone();
    thread::spawn(move || {
        emit(Event::Line {
            kind: "sys",
            text: format!("=== {} ===", job.title),
        });
        let code = match run(&job, &h, &emit) {
            Ok(c) => c,
            Err(e) => {
                emit(Event::Line { kind: "err", text: e });
                -1
            }
        };
        emit(Event::Line {
            kind: if code == 0 { "sys" } else { "err" },
            text: format!(
                "=== {} (exit code {code}) ===",
                if code == 0 { "done" } else { "failed" }
            ),
        });
        h.lock().done = true;
        emit(Event::Done { code });
    });
    handle
}

fn temp_dir() -> Result<PathBuf, String> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let d = std::env::temp_dir().join(format!("rc-tools-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    Ok(d)
}

fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// PowerShell's `-EncodedCommand` form: Base64 of the UTF-16LE text.
fn encode_command(s: &str) -> String {
    let bytes: Vec<u8> = s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    STANDARD.encode(bytes)
}

/// Runs `$file` and passes every output line to `Out-RcLine` (error records get a `\x01`
/// mark so they can be shown in red).
const FORWARD: &str = "$global:LASTEXITCODE = 0\r\n\
& $file *>&1 | ForEach-Object {\r\n\
  if ($_ -is [System.Management.Automation.ErrorRecord]) { Out-RcLine ([string][char]1 + $_.ToString()) }\r\n\
  else { $_ | Out-String -Stream | ForEach-Object { Out-RcLine $_ } }\r\n\
}\r\n\
if ($LASTEXITCODE) { $code = $LASTEXITCODE }\r\n";

fn plain_wrapper(script: &Path) -> String {
    format!(
        "[Console]::OutputEncoding = [Text.Encoding]::UTF8\r\n\
         $ProgressPreference = 'SilentlyContinue'\r\n\
         function Out-RcLine([string]$t) {{ [Console]::Out.WriteLine($t) }}\r\n\
         $file = {}\r\n\
         $code = 0\r\n\
         try {{\r\n{FORWARD}}} catch {{ Out-RcLine ([string][char]1 + $_.ToString()); $code = 1 }}\r\n\
         exit $code\r\n",
        ps_quote(&script.display().to_string())
    )
}

/// The elevated side: checks the hash, copies the script into an admin-only folder, sets the
/// inputs from the inputs file (then deletes it), runs the copy and logs every line.
fn elevated_wrapper(script: &Path, sha256: &str, inputs: &Path, log: &Path, stop: &Path) -> String {
    format!(
        "$log = {log}\r\n\
         $env:RC_STOP_FILE = {stop}\r\n\
         $ProgressPreference = 'SilentlyContinue'\r\n\
         function Out-RcLine([string]$t) {{ [IO.File]::AppendAllText($log, $t + \"`n\", (New-Object System.Text.UTF8Encoding $false)) }}\r\n\
         $code = 0\r\n\
         $safe = $null\r\n\
         try {{\r\n\
           $bytes = [IO.File]::ReadAllBytes({src})\r\n\
           $got = -join ([Security.Cryptography.SHA256]::Create().ComputeHash($bytes) | ForEach-Object {{ $_.ToString('x2') }})\r\n\
           if ($got -ne '{sha256}') {{ throw 'The script changed after it was checked, so it was not run.' }}\r\n\
           $safe = Join-Path ([Environment]::GetFolderPath('Windows')) ('Temp\\rc-tools-' + [Guid]::NewGuid().ToString('N'))\r\n\
           New-Item -ItemType Directory -Path $safe -ErrorAction Stop | Out-Null\r\n\
           $file = Join-Path $safe 'script.ps1'\r\n\
           [IO.File]::WriteAllBytes($file, $bytes)\r\n\
           $inp = {inputs}\r\n\
           if (Test-Path -LiteralPath $inp) {{\r\n\
             foreach ($l in [IO.File]::ReadAllLines($inp)) {{\r\n\
               $p = $l.Split(\"`t\")\r\n\
               if ($p.Count -eq 2) {{ [Environment]::SetEnvironmentVariable('RC_INPUT_' + $p[0], [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($p[1])), 'Process') }}\r\n\
             }}\r\n\
             Remove-Item -LiteralPath $inp -Force -ErrorAction SilentlyContinue\r\n\
           }}\r\n\
         {FORWARD}\
         }} catch {{ Out-RcLine ([string][char]1 + $_.ToString()); $code = 1 }}\r\n\
         finally {{ if ($safe) {{ Remove-Item -LiteralPath $safe -Recurse -Force -ErrorAction SilentlyContinue }} }}\r\n\
         [IO.File]::WriteAllText($log + '.exit', \"$code\")\r\n\
         exit $code\r\n",
        log = ps_quote(&log.display().to_string()),
        src = ps_quote(&script.display().to_string()),
        inputs = ps_quote(&inputs.display().to_string()),
        stop = ps_quote(&stop.display().to_string()),
    )
}

/// The non-elevated side that asks Windows for admin rights and waits.
fn launcher(elevated_b64: &str) -> String {
    format!(
        "try {{\r\n\
           $p = Start-Process -FilePath powershell.exe -Verb RunAs -WindowStyle Hidden -Wait -PassThru -ArgumentList @('-NoProfile','-NonInteractive','-ExecutionPolicy','Bypass','-EncodedCommand','{elevated_b64}')\r\n\
           exit $p.ExitCode\r\n\
         }} catch {{ exit {UAC_REFUSED} }}\r\n"
    )
}

/// One raw output line: drops NULs (UTF-16 from sfc/dism) and BOMs, keeps the last `\r`
/// segment like a real terminal, and turns the `\x01` mark into an error line.
fn clean_line(raw: &str, default_kind: &'static str) -> (&'static str, String) {
    let clean = raw.replace(['\0', '\u{feff}'], "");
    let seg = clean
        .split('\r')
        .filter(|s| !s.trim().is_empty())
        .last()
        .unwrap_or("")
        .trim_end()
        .to_owned();
    match seg.strip_prefix('\u{1}') {
        Some(rest) => ("err", rest.to_owned()),
        None => (default_kind, seg),
    }
}

fn emit_raw(emit: &impl Fn(Event), raw: &str, kind: &'static str) {
    let (kind, text) = clean_line(raw, kind);
    emit(Event::Line { kind, text });
}

fn run(job: &Job, h: &Handle, emit: &impl Fn(Event)) -> Result<i32, String> {
    let dir = temp_dir()?;
    let result = run_in(job, h, emit, &dir);
    // Also removes the inputs file if the elevated side never started.
    let _ = fs::remove_dir_all(&dir);
    result
}

fn run_in(job: &Job, h: &Handle, emit: &impl Fn(Event), dir: &Path) -> Result<i32, String> {
    let script = dir.join("script.ps1");
    fs::write(&script, &job.script).map_err(|e| e.to_string())?;
    let stop_file = dir.join("stop");
    h.set_stop_file(stop_file.clone());
    let elevated_now = crate::platform::is_elevated(None).unwrap_or(false);

    if !job.admin || elevated_now {
        if job.admin {
            emit(Event::Line {
                kind: "sys",
                text: "Already running as administrator.".into(),
            });
        }
        let mut cmd = Command::new("powershell.exe");
        // Plain text on both pipes (with a redirected pipe PowerShell otherwise writes some
        // streams as CLIXML).
        cmd.args(PS_ARGS)
            .args(["-OutputFormat", "Text"])
            .arg("-EncodedCommand")
            .arg(encode_command(&plain_wrapper(&script)))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW);
        for (k, v) in &job.inputs {
            cmd.env(format!("RC_INPUT_{k}"), v);
        }
        cmd.env("RC_STOP_FILE", &stop_file);
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Could not start PowerShell: {e}"))?;
        h.lock().pid = Some(child.id());
        let (tx, rx) = std::sync::mpsc::channel::<(&'static str, String)>();
        let mut readers = Vec::new();
        for (pipe, kind) in [
            (child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>), "out"),
            (child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>), "err"),
        ] {
            if let Some(p) = pipe {
                let tx = tx.clone();
                readers.push(thread::spawn(move || {
                    let mut r = BufReader::new(p);
                    let mut buf = Vec::new();
                    while r.read_until(b'\n', &mut buf).map_or(false, |n| n > 0) {
                        let _ = tx.send((kind, String::from_utf8_lossy(&buf).into_owned()));
                        buf.clear();
                    }
                }));
            }
        }
        drop(tx);
        // Lines arrive here until both pipes close.
        for (kind, raw) in rx {
            emit_raw(emit, &raw, kind);
        }
        for r in readers {
            let _ = r.join();
        }
        let status = child.wait().map_err(|e| e.to_string())?;
        return Ok(status.code().unwrap_or(-1));
    }

    // Admin: ask Windows (UAC), then follow the log file.
    let log = dir.join("out.log");
    let inputs = dir.join("inputs.txt");
    let lines: String = job
        .inputs
        .iter()
        .map(|(k, v)| format!("{k}\t{}\r\n", STANDARD.encode(v.as_bytes())))
        .collect();
    fs::write(&inputs, lines).map_err(|e| e.to_string())?;
    let elevated = encode_command(&elevated_wrapper(&script, &job.sha256, &inputs, &log, &stop_file));
    {
        let mut s = h.lock();
        s.elevated = true;
    }
    emit(Event::Line {
        kind: "sys",
        text: "Asking Windows for admin rights. Click Yes on the prompt...".into(),
    });
    let mut child = Command::new("powershell.exe")
        .args(PS_ARGS)
        .arg("-EncodedCommand")
        .arg(encode_command(&launcher(&elevated)))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Could not start PowerShell: {e}"))?;
    let mut offset = 0usize;
    let mut partial = String::new();
    let mut follow = |final_read: bool| {
        if let Ok(data) = fs::read(&log) {
            if data.len() > offset {
                partial.push_str(&String::from_utf8_lossy(&data[offset..]));
                offset = data.len();
            }
        }
        while let Some(i) = partial.find('\n') {
            let line: String = partial.drain(..=i).collect();
            emit_raw(emit, &line, "out");
        }
        if final_read && !partial.is_empty() {
            emit_raw(emit, &std::mem::take(&mut partial), "out");
        }
    };
    let launcher_code = loop {
        follow(false);
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status.code().unwrap_or(-1);
        }
        thread::sleep(Duration::from_millis(200));
    };
    follow(true);
    let exit_file = PathBuf::from(format!("{}.exit", log.display()));
    match fs::read_to_string(&exit_file) {
        Ok(c) => Ok(c.trim().parse().unwrap_or(launcher_code)),
        Err(_) if launcher_code == UAC_REFUSED => {
            log::info!("tools: UAC refused for {}", job.title);
            Err("Admin rights were not given (No on the Windows prompt), so nothing changed.".into())
        }
        Err(_) => Ok(launcher_code),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_output_lines() {
        assert_eq!(clean_line("h\0e\0l\0l\0o\0\r\n", "out"), ("out", "hello".to_owned()));
        assert_eq!(clean_line("\u{feff}STATUS a=b|ok\n", "out"), ("out", "STATUS a=b|ok".to_owned()));
        assert_eq!(clean_line("10%\r20%\r30%\r\n", "out"), ("out", "30%".to_owned()));
        assert_eq!(clean_line("\u{1}Access denied\n", "out"), ("err", "Access denied".to_owned()));
    }

    #[test]
    fn encodes_commands_as_utf16_base64() {
        // PowerShell's documented example: "dir" -> ZABpAHIA
        assert_eq!(encode_command("dir"), "ZABpAHIA");
    }

    #[test]
    fn quotes_paths_for_powershell() {
        assert_eq!(ps_quote(r"C:\it's\x.ps1"), r"'C:\it''s\x.ps1'");
    }

    #[test]
    fn wrappers_parse_in_powershell() {
        let dir = PathBuf::from(r"C:\Temp\rc-tools-1");
        let texts = [
            plain_wrapper(&dir.join("script.ps1")),
            elevated_wrapper(&dir.join("script.ps1"), &"a".repeat(64), &dir.join("inputs.txt"), &dir.join("out.log"), &dir.join("stop")),
            launcher("QUJD"),
        ];
        for text in texts {
            let check = format!(
                "$e = $null; [void][System.Management.Automation.Language.Parser]::ParseInput(\
                 [Text.Encoding]::Unicode.GetString([Convert]::FromBase64String('{}')), [ref]$null, [ref]$e); exit $e.Count",
                encode_command(&text)
            );
            let status = Command::new("powershell.exe")
                .args(PS_ARGS)
                .arg("-EncodedCommand")
                .arg(encode_command(&check))
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .expect("powershell.exe");
            assert_eq!(status.code(), Some(0), "PowerShell parse errors in:\n{text}");
        }
    }

    #[test]
    fn launcher_fits_the_command_line_limit() {
        let dir = PathBuf::from(r"C:\Users\someone-with-a-long-name\AppData\Local\Temp\rc-tools-12345-1796238629000000000");
        let el = elevated_wrapper(
            &dir.join("script.ps1"),
            &"a".repeat(64),
            &dir.join("inputs.txt"),
            &dir.join("out.log"),
            &dir.join("stop"),
        );
        let cmd = encode_command(&launcher(&encode_command(&el)));
        // Windows allows 32,767 characters on a command line.
        assert!(cmd.len() < 30_000, "launcher is {} characters", cmd.len());
    }
}
