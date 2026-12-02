//! Client install on top of RustDesk's built-in installer (`--silent-install`, `install_me`).
//!
//! RustDesk's installer copies the whole folder its exe runs from into Program Files, so a
//! RustControll.exe started from Downloads would take the rest of Downloads with it. `stage`
//! first puts the exe alone into a fresh folder under Program Files (which only admins can
//! write to, so no other program can swap it) and installs from there.

use hbb_common::{
    anyhow::{anyhow, bail},
    log, ResultType,
};
use std::{
    path::{Path, PathBuf},
    process::ExitCode,
};

pub const SILENT_INSTALL: &str = "--silent-install";
/// Run by the installed copy with admin rights: fetch, check and install the latest release.
pub const UPDATE: &str = "--rc-update";

fn staging_dir() -> PathBuf {
    let program_files =
        std::env::var_os("ProgramFiles").unwrap_or_else(|| r"C:\Program Files".into());
    PathBuf::from(program_files).join("RustControll-install")
}

/// Exe file name the installed copy gets (RustDesk names it after the app).
pub fn exe_file_name() -> String {
    format!("{}.exe", crate::common::get_app_name())
}

/// True when this copy runs from an MSIX package (read-only, updated by a new package).
pub fn is_packaged() -> bool {
    std::env::current_exe()
        .map(|p| is_packaged_path(&p))
        .unwrap_or(false)
}

fn is_packaged_path(p: &Path) -> bool {
    p.to_string_lossy()
        .to_lowercase()
        .contains("\\windowsapps\\")
}

/// True when this exe is the installed copy in Program Files.
pub fn is_installed_copy() -> bool {
    let (_, _, _, installed) = crate::platform::get_install_info();
    match std::env::current_exe() {
        Ok(cur) => cur.to_string_lossy().eq_ignore_ascii_case(&installed),
        Err(_) => false,
    }
}

/// The client may offer "Install on this PC": not installed yet, not the admin app, not MSIX.
pub fn can_install() -> bool {
    !cfg!(any(feature = "admin", feature = "admin-test"))
        && !hbb_common::config::is_disable_installation()
        && !crate::platform::is_installed()
        && !is_packaged()
}

/// Handles `--silent-install` and `--rc-update`. `None` means carry on normally.
pub fn stage(args: &[String]) -> Option<ExitCode> {
    let first = args.first()?.as_str();
    if first == "--service" {
        if is_installed_copy() {
            if let Err(e) = fix_apps_entry() {
                log::warn!("Could not update the Apps list entry: {e}");
            }
        }
        return None;
    }
    if first != SILENT_INSTALL && first != UPDATE {
        return None;
    }
    let cur = std::env::current_exe().ok()?;
    if first == SILENT_INSTALL && cur.parent() == Some(staging_dir().as_path()) {
        return None;
    }
    hbb_common::init_log(false, "rc-install");
    if hbb_common::config::is_disable_installation() {
        return Some(ExitCode::FAILURE);
    }
    let result = match crate::platform::is_elevated(None) {
        Ok(true) if first == UPDATE => update_elevated(),
        Ok(true) => std::fs::read(&cur)
            .map_err(Into::into)
            .and_then(|exe| install_staged(&exe, &args[1..])),
        Ok(false) => start_elevated(&cur, &args.join(" ")),
        Err(e) => Err(e),
    };
    match result {
        Ok(true) => Some(ExitCode::SUCCESS),
        Ok(false) => Some(ExitCode::FAILURE),
        Err(e) => {
            log::error!("{first} failed: {e}");
            Some(ExitCode::FAILURE)
        }
    }
}

/// Needs admin rights: writes the exe alone into the staging folder and installs from there.
fn install_staged(exe: &[u8], rest: &[String]) -> ResultType<bool> {
    let dir = staging_dir();
    if dir.exists() {
        std::fs::remove_dir_all(&dir)?;
    }
    std::fs::create_dir_all(&dir)?;
    let staged = dir.join(exe_file_name());
    std::fs::write(&staged, exe)?;
    // The installer ends this process early, so let Windows remove the folder at the next restart.
    for path in [&staged, &dir] {
        if let Err(e) = remove_on_reboot(path) {
            log::warn!("{e}");
        }
    }
    let status = std::process::Command::new(&staged)
        .arg(SILENT_INSTALL)
        .args(rest)
        .status()?;
    Ok(status.success())
}

/// RustDesk's installer writes its own version (1.5.3) and the app name as publisher into the
/// Windows Apps list. The installer ends every RustControll.exe before it could be fixed there,
/// so the service (which runs as SYSTEM after each install and update) puts ours in.
fn fix_apps_entry() -> ResultType<()> {
    use winreg::{enums::*, RegKey};
    let path = format!(
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{}",
        crate::common::get_app_name()
    );
    let key = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(path, KEY_QUERY_VALUE | KEY_SET_VALUE)?;
    let version = super::VERSION;
    let shown: String = key.get_value("DisplayVersion").unwrap_or_default();
    let publisher: String = key.get_value("Publisher").unwrap_or_default();
    if shown == version && publisher == PUBLISHER {
        return Ok(());
    }
    key.set_value("DisplayVersion", &version)?;
    key.set_value("Version", &version)?;
    key.set_value("Publisher", &PUBLISHER)?;
    let (major, minor, build) = version_parts(version);
    key.set_value("VersionMajor", &major)?;
    key.set_value("VersionMinor", &minor)?;
    key.set_value("VersionBuild", &build)?;
    Ok(())
}

const PUBLISHER: &str = "Controll IT Services";

fn version_parts(version: &str) -> (u32, u32, u32) {
    let mut parts = version.split('.').map(|p| p.parse().unwrap_or(0));
    let mut next = || parts.next().unwrap_or(0);
    (next(), next(), next())
}

fn remove_on_reboot(path: &Path) -> ResultType<()> {
    use windows::{
        core::{HSTRING, PCWSTR},
        Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_DELAY_UNTIL_REBOOT},
    };
    unsafe { MoveFileExW(&HSTRING::from(path), PCWSTR::null(), MOVEFILE_DELAY_UNTIL_REBOOT) }
        .map_err(|e| anyhow!("Could not schedule removal of {}: {e}", path.display()))
}

/// Needs admin rights: fetches and checks the signed release itself, so nothing from a
/// user-writable folder is trusted.
fn update_elevated() -> ResultType<bool> {
    if !is_installed_copy() {
        bail!("only the installed copy can be updated this way");
    }
    hbb_common::sodiumoxide::init().map_err(|_| anyhow!("could not start the crypto library"))?;
    let Some(new) = super::update::check(super::VERSION, false)? else {
        return Ok(false);
    };
    install_staged(&super::update::download(&new)?, &[])
}

/// Asks Windows for admin rights (UAC). `Ok(false)` = the user said No.
pub fn start_elevated(exe: &Path, arg: &str) -> ResultType<bool> {
    let exe = exe
        .to_str()
        .ok_or_else(|| anyhow!("the exe path is not valid Unicode"))?;
    crate::platform::run_uac(exe, arg)
}

/// Runs `exe arg` with admin rights and opens the installed copy once the install is done.
/// RustDesk's installer ends every RustControll.exe, so a helper outside this process must
/// do the opening.
pub fn elevate_and_reopen(exe: &Path, arg: &str) -> ResultType<bool> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let (_, _, _, installed) = crate::platform::get_install_info();
    let mut helper = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(reopen_script(&installed, &crate::common::get_app_name()))
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()?;
    let started = start_elevated(exe, arg);
    if !matches!(started, Ok(true)) {
        if let Err(e) = helper.kill() {
            log::warn!("Could not stop the install helper: {e}");
        }
    }
    started
}

/// Waits until the installed exe is new and its service runs, then opens it.
fn reopen_script(installed: &str, service: &str) -> String {
    let exe = installed.replace('\'', "''");
    format!(
        "$e='{exe}'; function Get-RcTime {{ (Get-Item -LiteralPath $e -ErrorAction SilentlyContinue).LastWriteTimeUtc }}; \
         function Test-RcService {{ (Get-Service '{service}' -ErrorAction SilentlyContinue).Status -eq 'Running' }}; \
         $old=Get-RcTime; $end=(Get-Date).AddMinutes(5); \
         while((Get-Date) -lt $end) {{ Start-Sleep 1; $now=Get-RcTime; \
         if($now -and $now -ne $old -and (Test-RcService)) {{ Start-Sleep 5; \
         if(Test-RcService) {{ Start-Process -FilePath $e; break }} }} }}"
    )
}

/// True once the installed copy exists and its service runs.
pub fn install_finished() -> bool {
    crate::platform::is_installed() && crate::platform::is_self_service_running()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spots_msix_package_paths() {
        assert!(is_packaged_path(Path::new(
            r"C:\Program Files\WindowsApps\ControllIT.RustControll_0.6.0.0_x64__abc\RustControll.exe"
        )));
        assert!(!is_packaged_path(Path::new(r"C:\Program Files\RustControll\RustControll.exe")));
        assert!(!is_packaged_path(Path::new(r"C:\Users\me\Downloads\RustControll.exe")));
    }

    #[test]
    fn other_modes_are_left_alone() {
        assert!(stage(&[]).is_none());
        assert!(stage(&["--server".to_owned()]).is_none());
        assert!(stage(&["--uninstall".to_owned()]).is_none());
    }

    #[test]
    fn splits_the_version_for_the_apps_list() {
        assert_eq!(version_parts("0.5.2"), (0, 5, 2));
        assert_eq!(version_parts("1.0"), (1, 0, 0));
        assert_eq!(version_parts("x"), (0, 0, 0));
    }

    #[test]
    fn reopen_script_quotes_the_path() {
        let s = reopen_script(r"C:\It's here\RustControll.exe", "RustControll");
        assert!(s.contains(r"$e='C:\It''s here\RustControll.exe'"));
    }
}
