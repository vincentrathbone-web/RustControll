//! Admin app: two-pane file transfer window (`--file-transfer <id>`), one process per window.
//! Left pane is this PC (read directly), right pane is the customer's PC (via the engine).

use super::{format_id, session::record_peer, AdminFiles, FileRow, JobRow};
use crate::{
    admin_store::{now, Store},
    client::*,
    ui_session_interface::{InvokeUiSession, Session},
};
use base::{fs, message_proto::*};
use hbb_common::{log, rendezvous_proto::ConnType};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::{
    cell::RefCell,
    collections::BTreeSet,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex, RwLock,
    },
};

// ---------- Pure helpers (unit-tested) ----------

/// Folder + name. The drive list is "/" on Windows, so "/" + "C:" is "C:\".
pub fn join(dir: &str, name: &str, sep: &str) -> String {
    if dir.is_empty() || dir == "/" {
        if sep == "\\" {
            return format!("{name}\\");
        }
        return format!("/{name}");
    }
    if dir.ends_with(sep) {
        format!("{dir}{name}")
    } else {
        format!("{dir}{sep}{name}")
    }
}

/// One folder up. On Windows, the parent of "C:\" is the drive list "/".
pub fn parent(path: &str, sep: &str) -> String {
    let trimmed = path.trim_end_matches(sep);
    if sep == "\\" {
        if trimmed.len() <= 2 {
            return "/".to_owned();
        }
        return match trimmed.rfind('\\') {
            Some(i) if i <= 2 => format!("{}\\", &trimmed[..i]),
            Some(i) => trimmed[..i].to_owned(),
            None => "/".to_owned(),
        };
    }
    match trimmed.rfind('/') {
        Some(0) | None => "/".to_owned(),
        Some(i) => trimmed[..i].to_owned(),
    }
}

/// "C:" typed into a Windows path box means the drive's root.
pub fn normalize(path: &str, sep: &str) -> String {
    let p = path.trim();
    if sep == "\\" && p.len() == 2 && p.ends_with(':') {
        format!("{p}\\")
    } else {
        p.to_owned()
    }
}

pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut v = bytes as f64 / 1024.0;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if v < 10.0 {
        format!("{v:.1} {}", UNITS[u])
    } else {
        format!("{v:.0} {}", UNITS[u])
    }
}

fn format_time(secs: u64) -> String {
    use hbb_common::chrono::{Local, TimeZone};
    if secs == 0 {
        return String::new();
    }
    match Local.timestamp_opt(secs as i64, 0).single() {
        Some(t) => t.format("%Y-%m-%d %H:%M").to_string(),
        None => String::new(),
    }
}

fn is_dir(e: &FileEntry) -> bool {
    matches!(
        e.entry_type.enum_value(),
        Ok(FileType::Dir | FileType::DirLink | FileType::DirDrive)
    )
}

/// Folders first, then files, each by name (ignoring case).
pub fn sorted(mut entries: Vec<FileEntry>) -> Vec<FileEntry> {
    entries.sort_by_key(|e| (!is_dir(e), e.name.to_lowercase()));
    entries
}

fn rows(entries: &[FileEntry]) -> ModelRc<FileRow> {
    let v: Vec<FileRow> = entries
        .iter()
        .map(|e| FileRow {
            name: e.name.clone().into(),
            is_dir: is_dir(e),
            size_text: if is_dir(e) { "".into() } else { format_size(e.size).into() },
            time_text: format_time(e.modified_time).into(),
            selected: false,
        })
        .collect();
    ModelRc::new(VecModel::from(v))
}

// ---------- Window state (UI thread only) ----------

struct Job {
    id: i32,
    name: String,
    download: bool,
    folder: bool, // a one-step job: new folder, rename, delete a file
    delete: Option<Delete>,
    n: usize,
    total: u64,
    done: u64,
    finished: bool,
    status: String,
}

/// Deleting a folder: first its files one by one, then the empty folders.
struct Delete {
    path: String,
    remote: bool,
    removing_dir: bool,
}

#[derive(Default)]
struct Ft {
    local_path: String,
    local: Vec<FileEntry>,
    remote_path: String,
    remote: Vec<FileEntry>,
    remote_sep: &'static str,
    jobs: Vec<Job>,
    replace: Option<(i32, i32, bool)>, // job id, file number, is upload
    // Selected rows and the last plainly clicked row, per side (0 = this PC, 1 = customer).
    sel: [BTreeSet<usize>; 2],
    anchor: [Option<usize>; 2],
}

/// Click: only row `i`. Ctrl+click: add or remove it. Shift+click: the range from the anchor
/// (added to the selection when Ctrl is held too).
fn pick(sel: &mut BTreeSet<usize>, anchor: &mut Option<usize>, i: usize, ctrl: bool, shift: bool) {
    match *anchor {
        Some(a) if shift => {
            if !ctrl {
                sel.clear();
            }
            sel.extend(a.min(i)..=a.max(i));
        }
        _ if ctrl => {
            if !sel.remove(&i) {
                sel.insert(i);
            }
            *anchor = Some(i);
        }
        _ => {
            sel.clear();
            sel.insert(i);
            *anchor = Some(i);
        }
    }
}

/// Shows side `side`'s selection in its rows and buttons.
fn show_selection(w: &AdminFiles, side: usize) {
    let model = if side == 1 { w.get_remote_rows() } else { w.get_local_rows() };
    let count = FT.with(|ft| {
        let ft = ft.borrow();
        for i in 0..model.row_count() {
            if let Some(mut r) = model.row_data(i) {
                let on = ft.sel[side].contains(&i);
                if r.selected != on {
                    r.selected = on;
                    model.set_row_data(i, r);
                }
            }
        }
        ft.sel[side].len() as i32
    });
    if side == 1 {
        w.set_remote_count(count);
    } else {
        w.set_local_count(count);
    }
}

thread_local! {
    static FT: RefCell<Ft> = RefCell::new(Ft { remote_sep: "\\", ..Default::default() });
    static SESSION: RefCell<Option<Session<FilesHandler>>> = RefCell::new(None);
}

fn with_session(f: impl FnOnce(&Session<FilesHandler>)) {
    SESSION.with(|s| {
        if let Some(s) = s.borrow().as_ref() {
            f(s);
        }
    });
}

fn show_local(w: &AdminFiles, path: &str) {
    let path = normalize(path, "\\");
    match fs::read_dir(&fs::get_path(&path), false) {
        Ok(fd) => FT.with(|ft| {
            let mut ft = ft.borrow_mut();
            ft.local = sorted(fd.entries.to_vec());
            ft.local_path = path.clone();
            w.set_local_rows(rows(&ft.local));
            w.set_local_path(path.into());
            ft.sel[0].clear();
            ft.anchor[0] = None;
            w.set_local_count(0);
        }),
        Err(e) => {
            log::warn!("Could not open {path}: {e}");
            // Put the old path back in the box.
            FT.with(|ft| w.set_local_path(ft.borrow().local_path.clone().into()));
        }
    }
}

fn ask_remote(path: &str) {
    let sep = FT.with(|ft| ft.borrow().remote_sep);
    let path = normalize(path, sep);
    with_session(|s| s.read_remote_dir(path, false));
}

fn show_jobs(w: &AdminFiles) {
    FT.with(|ft| {
        let v: Vec<JobRow> = ft
            .borrow()
            .jobs
            .iter()
            .rev()
            .map(|j| JobRow {
                id: j.id,
                name: j.name.clone().into(),
                direction: match (j.folder || j.delete.is_some(), j.download) {
                    (false, true) => "To this PC",
                    (false, false) => "To customer",
                    (true, true) => "This PC",
                    (true, false) => "Customer’s PC",
                }
                .into(),
                progress: if j.finished && j.status == "Done" {
                    1.0
                } else if j.total > 0 {
                    (j.done as f32 / j.total as f32).min(1.0)
                } else {
                    0.0
                },
                status: j.status.clone().into(),
                finished: j.finished,
            })
            .collect();
        w.set_jobs(ModelRc::new(VecModel::from(v)));
    });
}

/// Refresh the pane a finished job wrote into.
fn refresh_target(w: &AdminFiles, download: bool) {
    if download {
        let p = FT.with(|ft| ft.borrow().local_path.clone());
        show_local(w, &p);
    } else {
        let p = FT.with(|ft| ft.borrow().remote_path.clone());
        ask_remote(&p);
    }
}

/// Sends (or gets) every selected item, one job each.
fn start_transfer(w: &AdminFiles, download: bool) {
    let picked: Vec<(String, String, String)> = FT.with(|ft| {
        let ft = ft.borrow();
        let side = usize::from(download);
        let list = if download { &ft.remote } else { &ft.local };
        let (from_dir, from_sep, to_dir, to_sep) = if download {
            (&ft.remote_path, ft.remote_sep, &ft.local_path, "\\")
        } else {
            (&ft.local_path, "\\", &ft.remote_path, ft.remote_sep)
        };
        if to_dir.is_empty() || to_dir == "/" {
            return Vec::new();
        }
        ft.sel[side]
            .iter()
            .filter_map(|&i| list.get(i))
            .filter(|e| e.entry_type.enum_value() != Ok(FileType::DirDrive))
            .map(|e| (e.name.clone(), join(from_dir, &e.name, from_sep), join(to_dir, &e.name, to_sep)))
            .collect()
    });
    for (name, from, to) in picked {
        let id = fs::get_next_job_id();
        FT.with(|ft| {
            ft.borrow_mut().jobs.push(Job {
                id,
                name,
                download,
                folder: false,
                delete: None,
                n: 0,
                total: 0,
                done: 0,
                finished: false,
                status: "Waiting".into(),
            })
        });
        with_session(|s| s.send_files(id, 0, from, to, 0, false, download));
    }
    // Start fresh, so a second Send or a Delete doesn't pick up these items by mistake.
    let side = usize::from(download);
    FT.with(|ft| ft.borrow_mut().sel[side].clear());
    show_selection(w, side);
    show_jobs(w);
}

fn finish_job(w: &AdminFiles, id: i32, status: String) {
    let target = FT.with(|ft| {
        let mut ft = ft.borrow_mut();
        let job = ft.jobs.iter_mut().find(|j| j.id == id)?;
        if job.finished {
            return None;
        }
        job.finished = true;
        job.status = status;
        Some(job.download)
    });
    if let Some(download) = target {
        refresh_target(w, download);
    }
    show_jobs(w);
}

/// Starts a one-step job (new folder, rename, delete) and shows it in the list.
fn start_action(w: &AdminFiles, name: String, remote: bool, delete: Option<Delete>) -> i32 {
    let id = fs::get_next_job_id();
    FT.with(|ft| {
        ft.borrow_mut().jobs.push(Job {
            id,
            name,
            // An action on the customer's PC refreshes their pane, like an upload.
            download: !remote,
            folder: delete.is_none(),
            delete,
            n: 0,
            total: 0,
            done: 0,
            finished: false,
            status: "Waiting".into(),
        })
    });
    show_jobs(w);
    id
}

/// The selected rows of one side: (full path, name, is a folder). Drives are left out.
fn selected_items(side: i32) -> Vec<(String, String, bool)> {
    FT.with(|ft| {
        let ft = ft.borrow();
        let (list, dir, sep) = if side == 1 {
            (&ft.remote, &ft.remote_path, ft.remote_sep)
        } else {
            (&ft.local, &ft.local_path, "\\")
        };
        if dir.is_empty() || dir == "/" {
            return Vec::new();
        }
        ft.sel[usize::from(side == 1)]
            .iter()
            .filter_map(|&i| list.get(i))
            .filter(|e| e.entry_type.enum_value() != Ok(FileType::DirDrive))
            .map(|e| (join(dir, &e.name, sep), e.name.clone(), is_dir(e)))
            .collect()
    })
}

/// Names for the Delete question: all of them when few, else the first ones and "and N more".
fn name_list(names: &[String]) -> String {
    const SHOWN: usize = 5;
    if names.len() <= SHOWN {
        return names.join(", ");
    }
    format!("{}, and {} more", names[..SHOWN].join(", "), names.len() - SHOWN)
}

/// A file of a folder delete is done; after the last one, remove the empty folders.
/// Returns false when `id` is not a folder delete.
fn delete_step(w: &AdminFiles, id: i32, file_num: i32) -> bool {
    let next = FT.with(|ft| {
        let ft = ft.borrow();
        let j = ft.jobs.iter().find(|j| j.id == id)?;
        let d = j.delete.as_ref()?;
        Some(if d.removing_dir {
            Some(true)
        } else if j.n == 0 || file_num < 0 || file_num as usize + 1 >= j.n {
            Some(false)
        } else {
            None
        })
    });
    match next {
        None => false,
        Some(Some(true)) => {
            finish_job(w, id, "Done".into());
            true
        }
        Some(Some(false)) => {
            remove_empty_dirs(w, id);
            true
        }
        Some(None) => true,
    }
}

fn remove_empty_dirs(w: &AdminFiles, id: i32) {
    let target = FT.with(|ft| {
        let mut ft = ft.borrow_mut();
        let d = ft.jobs.iter_mut().find(|j| j.id == id)?.delete.as_mut()?;
        d.removing_dir = true;
        Some((d.path.clone(), d.remote))
    });
    let Some((path, remote)) = target else { return };
    with_session(|s| s.remove_dir(id, path, remote));
    if !remote {
        // This PC's folders are removed at once, with no answer from the engine.
        finish_job(w, id, "Done".into());
    }
}

// ---------- Engine events ----------

#[derive(Default)]
struct Shared {
    window: Option<slint::Weak<AdminFiles>>,
    session_log: Option<String>,
    insecure_prompt: bool,
}

#[derive(Clone, Default)]
pub struct FilesHandler {
    shared: Arc<Mutex<Shared>>,
    peer_id: Arc<Mutex<String>>,
    /// Set true once the engine reports the connection is established; the relay watchdog
    /// stands down when this flips.
    connected: Arc<AtomicBool>,
}

impl FilesHandler {
    fn ui(&self, f: impl FnOnce(AdminFiles) + Send + 'static) {
        if let Some(w) = self.shared.lock().unwrap().window.clone() {
            if let Err(e) = w.upgrade_in_event_loop(f) {
                log::debug!("Files window gone: {e}");
            }
        }
    }

    fn status(&self, title: String, text: String, retry: bool) {
        let insecure = self.shared.lock().unwrap().insecure_prompt;
        self.ui(move |w| {
            w.set_status_title(title.into());
            w.set_status_text(text.into());
            w.set_show_retry(retry);
            w.set_retry_text(if insecure { "Continue anyway" } else { "Try again" }.into());
        });
    }

    fn end_log(&self) {
        if let Some(sid) = self.shared.lock().unwrap().session_log.take() {
            let mut store = Store::load(Store::default_path());
            if let Err(e) = store.end_session(&sid, now()) {
                log::error!("Could not save the session end: {e}");
            }
        }
    }
}

impl InvokeUiSession for FilesHandler {
    fn set_cursor_data(&self, _cd: CursorData) {}
    fn set_cursor_id(&self, _id: String) {}
    fn set_cursor_position(&self, _cp: CursorPosition) {}
    fn set_display(&self, _x: i32, _y: i32, _w: i32, _h: i32, _ce: bool, _scale: f64) {}
    fn switch_display(&self, _display: &SwitchDisplay) {}

    fn set_peer_info(&self, pi: &PeerInfo) {
        let id = self.peer_id.lock().unwrap().clone();
        record_peer(&id, pi, &mut self.shared.lock().unwrap().session_log);
        let name = pi.hostname.clone();
        let sep = if pi.platform == "Windows" { "\\" } else { "/" };
        self.ui(move |w| {
            w.set_peer_name(name.into());
            w.set_status_title("".into());
            w.set_status_text("".into());
            FT.with(|ft| ft.borrow_mut().remote_sep = sep);
            w.set_remote_note("Loading…".into());
            // "" = the customer's home folder.
            with_session(|s| s.read_remote_dir(String::new(), false));
        });
    }

    fn set_displays(&self, _displays: &Vec<DisplayInfo>) {}
    fn set_platform_additions(&self, _data: &str) {}
    fn on_connected(&self, _conn_type: ConnType) {
        self.connected.store(true, Ordering::SeqCst);
    }
    fn update_privacy_mode(&self) {}

    fn set_permission(&self, name: &str, value: bool) {
        if name == "file" && !value {
            self.status(
                "File transfer is off".into(),
                "The customer turned off Files. Ask them to switch it on in their RustControll window.".into(),
                false,
            );
        }
    }

    // RustDesk calls this when the "connecting" message should close (login worked).
    fn close_success(&self) {
        self.status(String::new(), String::new(), false);
    }

    fn update_quality_status(&self, _qs: QualityStatus) {}
    fn set_connection_type(&self, _is_secured: bool, _direct: bool, _stream_type: &str) {}
    fn set_fingerprint(&self, _fingerprint: String) {}

    fn job_error(&self, id: i32, err: String, _file_num: i32) {
        self.ui(move |w| finish_job(&w, id, format!("Failed: {err}")));
    }

    fn job_done(&self, id: i32, file_num: i32) {
        self.ui(move |w| {
            if delete_step(&w, id, file_num) {
                return;
            }
            let done = FT.with(|ft| {
                let ft = ft.borrow();
                ft.jobs
                    .iter()
                    .find(|j| j.id == id)
                    .map(|j| j.folder || file_num < 0 || j.n == 0 || file_num as usize + 1 >= j.n)
            });
            if done == Some(true) {
                finish_job(&w, id, "Done".into());
            }
        });
    }

    fn clear_all_jobs(&self) {}
    fn new_message(&self, _msg: String) {}
    fn update_transfer_list(&self) {}
    fn load_last_job(&self, _cnt: i32, _job_json: &str, _auto_start: bool) {}

    fn update_folder_files(
        &self,
        id: i32,
        entries: &Vec<FileEntry>,
        path: String,
        is_local: bool,
        _only_count: bool,
    ) {
        let entries = entries.clone();
        self.ui(move |w| {
            if id > 0 {
                // The file list of a transfer job: lets us show its progress.
                let first = FT.with(|ft| {
                    let mut ft = ft.borrow_mut();
                    let j = ft.jobs.iter_mut().find(|j| j.id == id)?;
                    j.n = entries.len();
                    j.total = entries.iter().map(|e| e.size).sum();
                    let d = j.delete.as_ref()?;
                    Some((d.path.clone(), d.remote, entries.first().map(|e| e.name.clone())))
                });
                if let Some((path, remote, first)) = first {
                    // The file list of a folder to delete: start with its first file.
                    match first {
                        Some(name) => {
                            let sep = if remote { FT.with(|ft| ft.borrow().remote_sep) } else { "\\" };
                            with_session(|s| {
                                s.set_no_confirm(id);
                                s.remove_file(id, join(&path, &name, sep), 0, remote);
                            });
                        }
                        None => remove_empty_dirs(&w, id),
                    }
                }
                show_jobs(&w);
                return;
            }
            if is_local {
                return;
            }
            FT.with(|ft| {
                let mut ft = ft.borrow_mut();
                ft.remote = sorted(entries);
                ft.remote_path = path.clone();
                ft.sel[1].clear();
                ft.anchor[1] = None;
                w.set_remote_rows(rows(&ft.remote));
            });
            w.set_remote_path(path.into());
            w.set_remote_count(0);
            w.set_remote_note("".into());
        });
    }

    fn confirm_delete_files(&self, _id: i32, _i: i32, _name: String) {}

    fn override_file_confirm(
        &self,
        id: i32,
        file_num: i32,
        to: String,
        is_upload: bool,
        is_identical: bool,
    ) {
        self.ui(move |w| {
            FT.with(|ft| ft.borrow_mut().replace = Some((id, file_num, is_upload)));
            w.set_replace_name(to.into());
            w.set_replace_identical(is_identical);
            w.set_show_replace(true);
        });
    }

    fn update_block_input_state(&self, _on: bool) {}

    fn job_progress(&self, id: i32, _file_num: i32, _speed: f64, finished_size: f64) {
        self.ui(move |w| {
            FT.with(|ft| {
                if let Some(j) = ft.borrow_mut().jobs.iter_mut().find(|j| j.id == id) {
                    if !j.finished {
                        j.done = finished_size as u64;
                        j.status = if j.total > 0 {
                            format!("{}%", (j.done * 100 / j.total).min(100))
                        } else {
                            format_size(j.done)
                        };
                    }
                }
            });
            show_jobs(&w);
        });
    }

    fn adapt_size(&self) {}
    fn on_rgba(&self, _display: usize, _rgba: &mut scrap::ImageRgb) {}

    fn msgbox(&self, msgtype: &str, title: &str, text: &str, _link: &str, retry: bool) {
        if msgtype == "success" {
            return;
        }
        let (title, text) = match msgtype {
            "input-password" | "re-input-password" | "wait-remote-accept-nook" => (
                "Waiting for the customer".to_owned(),
                "Ask them to press Accept on their screen.".to_owned(),
            ),
            _ => (
                crate::client::translate(title.to_owned()),
                crate::client::translate(text.to_owned()),
            ),
        };
        let insecure = msgtype.contains("insecure-connection");
        self.shared.lock().unwrap().insecure_prompt = insecure;
        let retry =
            (retry || insecure || msgtype.contains("error")) && msgtype != "wait-remote-accept-nook";
        self.status(title, text, retry);
    }

    fn cancel_msgbox(&self, _tag: &str) {}
    fn switch_back(&self, _id: &str) {}
    fn portable_service_running(&self, _running: bool) {}
    fn on_voice_call_started(&self) {}
    fn on_voice_call_closed(&self, _reason: &str) {}
    fn on_voice_call_waiting(&self) {}
    fn on_voice_call_incoming(&self) {}

    fn get_rgba(&self, _display: usize) -> *const u8 {
        std::ptr::null()
    }

    fn next_rgba(&self, _display: usize) {}
    fn set_multiple_windows_session(&self, _sessions: Vec<WindowsSession>) {}
    fn set_current_display(&self, _disp_idx: i32) {}
    fn update_record_status(&self, _start: bool) {}
    fn printer_request(&self, _id: i32, _path: String) {}
    fn handle_screenshot_resp(&self, _sid: String, _msg: String) {}
    fn handle_terminal_response(&self, _response: TerminalResponse) {}
}

pub fn run(id: &str, args: Vec<String>) -> Result<(), slint::PlatformError> {
    let id = crate::admin_store::clean_id(id);
    let w = AdminFiles::new()?;
    w.set_peer_id_text(format_id(&id).into());

    let handler = FilesHandler::default();
    handler.shared.lock().unwrap().window = Some(w.as_weak());
    *handler.peer_id.lock().unwrap() = id.clone();

    let force_relay = args.iter().any(|a| a == "--relay");
    let session: Session<FilesHandler> = Session {
        args,
        server_keyboard_enabled: Arc::new(RwLock::new(true)),
        server_file_transfer_enabled: Arc::new(RwLock::new(true)),
        server_clipboard_enabled: Arc::new(RwLock::new(true)),
        reconnect_count: Arc::new(AtomicUsize::new(0)),
        ui_handler: handler.clone(),
        ..Default::default()
    };
    session
        .lc
        .write()
        .unwrap()
        .initialize(id, ConnType::FILE_TRANSFER, None, force_relay, None, None, None, "");
    SESSION.with(|s| *s.borrow_mut() = Some(session.clone()));
    {
        let s = session.clone();
        std::thread::spawn(move || {
            let round = s.connection_round_state.lock().unwrap().new_round();
            crate::ui_session_interface::io_loop(s, round);
        });
    }

    // Same-network fallback: retry via the relay if the direct punch hasn't
    // connected within 8 seconds (common when both PCs share one router).
    if !force_relay {
        let s = session.clone();
        let h = handler.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(8));
            if !h.connected.load(Ordering::SeqCst) {
                log::info!("File transfer still connecting after 8s; trying relay.");
                h.status(
                    "Connecting through the relay…".into(),
                    "The direct route is slow or blocked, trying the relay server.".into(),
                    false,
                );
                s.reconnect(true);
            }
        });
    }

    show_local(&w, &fs::get_home_as_string());

    let weak = w.as_weak();
    w.on_local_go(move |p| {
        if let Some(w) = weak.upgrade() {
            show_local(&w, &p);
        }
    });
    let weak = w.as_weak();
    w.on_local_up(move || {
        if let Some(w) = weak.upgrade() {
            let p = FT.with(|ft| parent(&ft.borrow().local_path, "\\"));
            show_local(&w, &p);
        }
    });
    let weak = w.as_weak();
    w.on_local_refresh(move || {
        if let Some(w) = weak.upgrade() {
            let p = FT.with(|ft| ft.borrow().local_path.clone());
            show_local(&w, &p);
        }
    });
    let weak = w.as_weak();
    w.on_local_open(move |i| {
        let Some(w) = weak.upgrade() else { return };
        let next = FT.with(|ft| {
            let ft = ft.borrow();
            let e = ft.local.get(i as usize)?;
            is_dir(e).then(|| join(&ft.local_path, &e.name, "\\"))
        });
        if let Some(p) = next {
            show_local(&w, &p);
        }
    });

    w.on_remote_go(|p| ask_remote(&p));
    w.on_remote_up(|| {
        let p = FT.with(|ft| {
            let ft = ft.borrow();
            parent(&ft.remote_path, ft.remote_sep)
        });
        ask_remote(&p);
    });
    w.on_remote_refresh(|| {
        let p = FT.with(|ft| ft.borrow().remote_path.clone());
        ask_remote(&p);
    });
    w.on_remote_open(|i| {
        let next = FT.with(|ft| {
            let ft = ft.borrow();
            let e = ft.remote.get(i as usize)?;
            is_dir(e).then(|| join(&ft.remote_path, &e.name, ft.remote_sep))
        });
        if let Some(p) = next {
            ask_remote(&p);
        }
    });

    let weak = w.as_weak();
    w.on_send(move || {
        if let Some(w) = weak.upgrade() {
            start_transfer(&w, false);
        }
    });
    let weak = w.as_weak();
    w.on_get(move || {
        if let Some(w) = weak.upgrade() {
            start_transfer(&w, true);
        }
    });

    let weak = w.as_weak();
    w.on_cancel_job(move |id| {
        with_session(|s| s.cancel_job(id));
        if let Some(w) = weak.upgrade() {
            finish_job(&w, id, "Cancelled".into());
        }
    });

    w.on_replace_answer(|replace, all| {
        if let Some((id, file_num, is_upload)) = FT.with(|ft| ft.borrow_mut().replace.take()) {
            with_session(|s| s.set_confirm_override_file(id, file_num, replace, all, is_upload));
        }
    });

    let weak = w.as_weak();
    w.on_create_folder(move |side, name| {
        let Some(w) = weak.upgrade() else { return };
        let remote = side == 1;
        let path = FT.with(|ft| {
            let ft = ft.borrow();
            if remote {
                join(&ft.remote_path, name.trim(), ft.remote_sep)
            } else {
                join(&ft.local_path, name.trim(), "\\")
            }
        });
        let id = start_action(&w, format!("New folder {}", name.trim()), remote, None);
        with_session(|s| s.create_dir(id, path, remote));
    });

    for side in [0usize, 1] {
        let weak = w.as_weak();
        let on_pick = move |i: i32, ctrl: bool, shift: bool| {
            let Some(w) = weak.upgrade() else { return };
            let Ok(i) = usize::try_from(i) else { return };
            FT.with(|ft| {
                let ft = &mut *ft.borrow_mut();
                pick(&mut ft.sel[side], &mut ft.anchor[side], i, ctrl, shift);
            });
            show_selection(&w, side);
        };
        if side == 1 {
            w.on_remote_pick(on_pick);
        } else {
            w.on_local_pick(on_pick);
        }
    }

    let weak = w.as_weak();
    w.on_ask_rename(move |side| {
        let Some(w) = weak.upgrade() else { return };
        let items = selected_items(side);
        let [(_, name, _)] = items.as_slice() else { return };
        w.set_item_side(side);
        w.set_item_name(name.clone().into());
        w.set_rename_to(name.clone().into());
        w.set_show_rename(true);
    });

    let weak = w.as_weak();
    w.on_ask_delete(move |side| {
        let Some(w) = weak.upgrade() else { return };
        let items = selected_items(side);
        if items.is_empty() {
            return;
        }
        let names: Vec<String> = items.iter().map(|(_, n, _)| n.clone()).collect();
        w.set_item_side(side);
        w.set_item_name(name_list(&names).into());
        w.set_item_count(items.len() as i32);
        w.set_item_is_dir(items.iter().any(|(_, _, folder)| *folder));
        w.set_show_delete(true);
    });

    let weak = w.as_weak();
    w.on_rename_selected(move |side, new_name| {
        let Some(w) = weak.upgrade() else { return };
        let new_name = new_name.trim().to_owned();
        let items = selected_items(side);
        let [(path, name, _)] = items.as_slice() else { return };
        if new_name.is_empty() || new_name.contains(['\\', '/']) {
            return;
        }
        let remote = side == 1;
        let id = start_action(&w, format!("Rename {name} to {new_name}"), remote, None);
        let path = path.clone();
        with_session(|s| s.rename_file(id, path, new_name, remote));
    });

    let weak = w.as_weak();
    w.on_delete_selected(move |side| {
        let Some(w) = weak.upgrade() else { return };
        let remote = side == 1;
        for (path, name, folder) in selected_items(side) {
            if folder {
                let d = Delete { path: path.clone(), remote, removing_dir: false };
                let id = start_action(&w, format!("Delete {name}"), remote, Some(d));
                with_session(|s| s.remove_dir_all(id, path, remote, true));
            } else {
                let id = start_action(&w, format!("Delete {name}"), remote, None);
                with_session(|s| s.remove_file(id, path, 0, remote));
            }
        }
    });

    let h = handler.clone();
    w.on_close_window(move || {
        h.end_log();
        with_session(|s| s.close());
        let _ = slint::quit_event_loop();
    });
    let h = handler.clone();
    w.on_retry(move || {
        let insecure = std::mem::take(&mut h.shared.lock().unwrap().insecure_prompt);
        h.status("Connecting…".into(), "".into(), false);
        with_session(|s| {
            if insecure {
                s.continue_insecure_connection(true);
            } else {
                s.reconnect(false);
            }
        });
    });

    let result = w.run();
    handler.end_log();
    session.close();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_rows_like_explorer() {
        let (mut sel, mut anchor) = (BTreeSet::new(), None);
        pick(&mut sel, &mut anchor, 2, false, false);
        assert_eq!(sel.iter().copied().collect::<Vec<_>>(), [2]);
        pick(&mut sel, &mut anchor, 5, false, true); // Shift: range 2..=5
        assert_eq!(sel.iter().copied().collect::<Vec<_>>(), [2, 3, 4, 5]);
        pick(&mut sel, &mut anchor, 3, true, false); // Ctrl: remove 3
        assert_eq!(sel.iter().copied().collect::<Vec<_>>(), [2, 4, 5]);
        pick(&mut sel, &mut anchor, 0, false, true); // Shift from the new anchor 3
        assert_eq!(sel.iter().copied().collect::<Vec<_>>(), [0, 1, 2, 3]);
        pick(&mut sel, &mut anchor, 7, false, false);
        assert_eq!(sel.iter().copied().collect::<Vec<_>>(), [7]);
    }

    #[test]
    fn lists_names_for_the_delete_question() {
        let n = |k: usize| (0..k).map(|i| format!("f{i}")).collect::<Vec<_>>();
        assert_eq!(name_list(&n(2)), "f0, f1");
        assert_eq!(name_list(&n(7)), "f0, f1, f2, f3, f4, and 2 more");
    }

    #[test]
    fn joins_and_goes_up_on_windows() {
        assert_eq!(join("/", "C:", "\\"), "C:\\");
        assert_eq!(join("C:\\", "Users", "\\"), "C:\\Users");
        assert_eq!(join("C:\\Users", "Bob", "\\"), "C:\\Users\\Bob");
        assert_eq!(parent("C:\\Users\\Bob", "\\"), "C:\\Users");
        assert_eq!(parent("C:\\Users", "\\"), "C:\\");
        assert_eq!(parent("C:\\", "\\"), "/");
        assert_eq!(normalize("d:", "\\"), "d:\\");
    }

    #[test]
    fn joins_and_goes_up_on_unix() {
        assert_eq!(join("/home", "bob", "/"), "/home/bob");
        assert_eq!(parent("/home/bob", "/"), "/home");
        assert_eq!(parent("/home", "/"), "/");
    }

    #[test]
    fn sorts_folders_first_and_formats_sizes() {
        let e = |name: &str, t: FileType| FileEntry {
            name: name.into(),
            entry_type: t.into(),
            ..Default::default()
        };
        let s = sorted(vec![e("b.txt", FileType::File), e("Zed", FileType::Dir), e("a.txt", FileType::File)]);
        let names: Vec<&str> = s.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Zed", "a.txt", "b.txt"]);
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(1536), "1.5 KB");
        assert_eq!(format_size(50 * 1024 * 1024), "50 MB");
    }
}
