//! Admin app: the remote session window (`--connect <id>`), one process per session.
//! Shows the customer's screen and sends our mouse and keyboard to it.

use super::{format_id, AdminSession, ChatMsg};
use crate::{
    admin_store::{now, DeviceInfo, Store},
    client::*,
    ui_session_interface::{InvokeUiSession, Session},
};
use base::message_proto::*;
use hbb_common::{log, rendezvous_proto::ConnType};
use slint::{ComponentHandle, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex, RwLock,
    },
};

/// RustDesk key name for a Slint key event text, or None to skip it (modifier keys travel as flags).
pub fn key_name(text: &str, ctrl: bool) -> Option<String> {
    let mut chars = text.chars();
    let c = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    let named = match c {
        '\u{8}' => "VK_BACK",
        '\t' | '\u{19}' => "VK_TAB",
        '\n' | '\r' => "VK_RETURN",
        '\u{1b}' => "VK_ESCAPE",
        '\u{7f}' => "VK_DELETE",
        '\u{14}' => "VK_CAPITAL",
        ' ' => "VK_SPACE",
        '\u{F700}' => "VK_UP",
        '\u{F701}' => "VK_DOWN",
        '\u{F702}' => "VK_LEFT",
        '\u{F703}' => "VK_RIGHT",
        '\u{F727}' => "VK_INSERT",
        '\u{F729}' => "VK_HOME",
        '\u{F72B}' => "VK_END",
        '\u{F72C}' => "VK_PRIOR",
        '\u{F72D}' => "VK_NEXT",
        '\u{F730}' => "VK_PAUSE",
        '\u{F704}'..='\u{F70F}' => return Some(format!("VK_F{}", c as u32 - 0xF703)),
        '\u{10}'..='\u{13}' | '\u{15}'..='\u{18}' => return None,
        // Ctrl+letter can arrive as a control character.
        '\u{1}'..='\u{1a}' if ctrl => return Some(((b'a' + c as u8 - 1) as char).to_string()),
        c if c.is_control() || ('\u{F700}'..='\u{F8FF}').contains(&c) => return None,
        c => return Some(c.to_string()),
    };
    Some(named.to_owned())
}

/// Saves what the customer's PC told us (name, Windows, brand, model, wallpaper) and starts
/// the session log entry. Shared with the file transfer window.
pub(super) fn record_peer(id: &str, pi: &PeerInfo, session_log: &mut Option<String>) {
    let details = crate::rustcontroll::device_info::parse(&pi.platform_additions);
    let mut store = Store::load(Store::default_path());
    let info = DeviceInfo {
        hostname: pi.hostname.clone(),
        username: pi.username.clone(),
        os_version: if details.os.is_empty() { pi.platform.clone() } else { details.os },
        client_version: pi.version.clone(),
        brand: details.brand,
        model: details.model,
    };
    if let Err(e) = store.update_device_info(id, &info) {
        log::error!("Could not save device details: {e}");
    }
    if store.device(id).is_none() {
        return;
    }
    if let Some(jpg) = details.wallpaper_jpg {
        if let Err(e) = crate::admin_store::save_wallpaper(id, &jpg) {
            log::error!("Could not save the wallpaper picture: {e}");
        }
    }
    if session_log.is_none() {
        match store.start_session(id, now()) {
            Ok(s) => *session_log = Some(s.id),
            Err(e) => log::error!("Could not save the session start: {e}"),
        }
    }
}

fn push_chat(w: &AdminSession, mine: bool, text: String) {
    let model = w.get_messages();
    if let Some(m) = model.as_any().downcast_ref::<VecModel<ChatMsg>>() {
        m.push(ChatMsg { mine, text: text.into() });
    }
}

/// Frame bytes are RGBA rows that may be padded; copy them into a tight Slint buffer.
fn to_pixel_buffer(raw: &[u8], w: usize, h: usize) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    if w == 0 || h == 0 || raw.len() < w * h * 4 {
        return None;
    }
    let stride = raw.len() / h;
    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(w as u32, h as u32);
    let dst = buf.make_mut_bytes();
    for y in 0..h {
        dst[y * w * 4..(y + 1) * w * 4].copy_from_slice(&raw[y * stride..y * stride + w * 4]);
    }
    Some(buf)
}

#[derive(Default)]
struct Shared {
    window: Option<slint::Weak<AdminSession>>,
    session_log: Option<String>,
    direct: Option<bool>,
    insecure_prompt: bool,
    // Top-left corner of the screen shown, on the customer's whole desktop. The remote moves
    // the mouse to desktop positions, so this is added to every move.
    origin: (i32, i32),
    // The customer's pointer shapes, by the id their PC gives each one.
    cursors: HashMap<u64, Cursor>,
    // The customer's PC paints its pointer into the picture itself: don't draw a second one.
    cursor_embedded: bool,
}

/// One pointer shape from the customer's PC (RGBA pixels and the click point).
#[derive(Clone)]
struct Cursor {
    hot: (i32, i32),
    pixels: SharedPixelBuffer<Rgba8Pixel>,
}

/// True unless the customer's PC says its app is not installed (Ctrl+Alt+Del needs the
/// installed service). Older or other PCs that don't say keep the button on.
fn remote_installed(platform_additions: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(platform_additions)
        .ok()
        .and_then(|v| v.get("is_installed").and_then(|b| b.as_bool()))
        .unwrap_or(true)
}

/// Sends Windows shortcuts (Win key, Alt+Tab, Alt+F4, ...) to the customer while the remote
/// screen has focus. Windows handles those keys before a window sees them, so a keyboard hook
/// (RustDesk's rdev grab) catches them first. Ctrl+Alt+Del can't be caught: use the button.
#[cfg(windows)]
mod grab {
    use super::*;

    /// The remote screen (not the chat box) has keyboard focus.
    pub static SCREEN_FOCUSED: AtomicBool = AtomicBool::new(false);
    /// The hook is running, so the window's own key events are skipped (no double keys).
    pub static ACTIVE: AtomicBool = AtomicBool::new(false);

    /// The window in front belongs to this process (one session window per process).
    fn our_window_in_front() -> bool {
        use winapi::um::winuser::{GetForegroundWindow, GetWindowThreadProcessId};
        unsafe {
            let h = GetForegroundWindow();
            if h.is_null() {
                return false;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(h, &mut pid);
            pid == std::process::id()
        }
    }

    pub fn start(session: Session<SlintSessionHandler>) {
        // Hook the keyboard only, not the mouse.
        std::env::set_var("KEYBOARD_ONLY", "y");
        std::thread::spawn(move || {
            let session_id = hbb_common::SessionID::default();
            let func = move |event: rdev::Event| -> Option<rdev::Event> {
                let (key, is_press) = match event.event_type {
                    rdev::EventType::KeyPress(k) => (k, true),
                    rdev::EventType::KeyRelease(k) => (k, false),
                    _ => return Some(event),
                };
                if !SCREEN_FOCUSED.load(Ordering::SeqCst) || !our_window_in_front() {
                    return Some(event);
                }
                // Lock keys stay with this PC, like RustDesk does.
                if key == rdev::Key::CapsLock || key == rdev::Key::NumLock {
                    return Some(event);
                }
                // Legacy mode (named VK_* with modifier flags) is the most reliable path
                // for console windows (CMD, PowerShell, Windows Terminal), where Map mode's
                // raw scancodes can be swallowed. The Slint fallback path (`on_key`) also
                // uses Legacy, so both paths now behave the same.
                crate::keyboard::client::process_event_with_session(
                    "legacy", &event, None, &session, session_id,
                );
                // Swallow presses so this PC doesn't act on them; let releases through so
                // this PC never thinks a key is stuck.
                if is_press {
                    None
                } else {
                    Some(event)
                }
            };
            ACTIVE.store(true, Ordering::SeqCst);
            rdev::set_event_popup(false);
            if let Err(e) = rdev::grab(func) {
                ACTIVE.store(false, Ordering::SeqCst);
                log::error!("Keyboard hook failed, shortcuts stay on this PC: {e:?}");
            }
        });
    }
}

#[derive(Clone, Default)]
pub struct SlintSessionHandler {
    shared: Arc<Mutex<Shared>>,
    frame_pending: Arc<AtomicBool>,
    peer_id: Arc<Mutex<String>>,
    /// Set true as soon as the engine reports the connection is established, so the
    /// same-network relay watchdog knows when to stand down.
    connected: Arc<AtomicBool>,
    /// When the current drop started, while we try to get the session back.
    lost_at: Arc<Mutex<Option<std::time::Instant>>>,
    /// Starts a new connection attempt (set in `run`).
    retry: Arc<Mutex<Option<Arc<dyn Fn() + Send + Sync>>>>,
}

/// How long the admin side keeps trying to get a dropped session back. The customer's PC lets
/// the same session in without a new Accept for this long (`rustcontroll::resume::WINDOW`).
const RECOVER_FOR: std::time::Duration = crate::rustcontroll::resume::WINDOW;
/// Pause between attempts while recovering.
const RECOVER_PAUSE: std::time::Duration = std::time::Duration::from_secs(2);

impl SlintSessionHandler {
    fn ui(&self, f: impl FnOnce(AdminSession) + Send + 'static) {
        if let Some(w) = self.shared.lock().unwrap().window.clone() {
            if let Err(e) = w.upgrade_in_event_loop(f) {
                log::debug!("Session window gone: {e}");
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

    fn show_cursor(&self, c: Cursor) {
        if self.shared.lock().unwrap().cursor_embedded {
            return;
        }
        self.ui(move |w| {
            w.set_cursor_w(c.pixels.width() as i32);
            w.set_cursor_h(c.pixels.height() as i32);
            w.set_cursor_hot_x(c.hot.0);
            w.set_cursor_hot_y(c.hot.1);
            w.set_cursor_image(slint::Image::from_rgba8(c.pixels));
            w.set_cursor_visible(true);
        });
    }

    /// A connection error arrived. If the session was running and the error is one that may
    /// pass (a drop or time-out, not a Disconnect on the other side), keep trying quietly for
    /// `RECOVER_FOR` and return true so the error isn't shown yet.
    fn recover(&self, msgtype: &str, title: &str, text: &str) -> bool {
        if msgtype != "error" || title != "Connection Error" {
            return false;
        }
        let lower = text.to_lowercase();
        if lower.contains("manually") || lower.contains("not allowed") || lower.contains("mismatch") {
            *self.lost_at.lock().unwrap() = None;
            return false;
        }
        let started = {
            let mut lost = self.lost_at.lock().unwrap();
            match *lost {
                Some(t) if t.elapsed() < RECOVER_FOR => t,
                Some(_) => {
                    *lost = None;
                    return false;
                }
                None => {
                    let was_running = self.connected.load(Ordering::SeqCst);
                    if !was_running || !crate::client::check_if_retry(msgtype, title, text, false) {
                        return false;
                    }
                    let t = std::time::Instant::now();
                    *lost = Some(t);
                    self.connected.store(false, Ordering::SeqCst);
                    // Give up after RECOVER_FOR if no attempt got through.
                    let h = self.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(RECOVER_FOR + RECOVER_PAUSE);
                        let mut lost = h.lost_at.lock().unwrap();
                        if *lost == Some(t) {
                            *lost = None;
                            drop(lost);
                            log::info!("Could not get the session back in {RECOVER_FOR:?}");
                            h.status(
                                "Connection lost".into(),
                                "The connection didn't come back. Press Try again to reconnect (the customer will need to press Accept again).".into(),
                                true,
                            );
                        }
                    });
                    t
                }
            }
        };
        log::info!("Connection dropped ({text}); trying to get it back");
        let left = RECOVER_FOR.saturating_sub(started.elapsed()).as_secs();
        self.status(
            "Connection lost · reconnecting…".into(),
            format!("Trying to get the session back (up to {left} more seconds)."),
            false,
        );
        let h = self.clone();
        std::thread::spawn(move || {
            std::thread::sleep(RECOVER_PAUSE);
            if *h.lost_at.lock().unwrap() != Some(started) {
                return;
            }
            let retry = h.retry.lock().unwrap().clone();
            if let Some(retry) = retry {
                retry();
            }
        });
        true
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

impl InvokeUiSession for SlintSessionHandler {
    fn set_cursor_data(&self, cd: CursorData) {
        let (w, h) = (cd.width.max(0) as usize, cd.height.max(0) as usize);
        let Some(pixels) = to_pixel_buffer(&cd.colors, w, h) else { return };
        let cursor = Cursor { hot: (cd.hotx, cd.hoty), pixels };
        self.shared.lock().unwrap().cursors.insert(cd.id, cursor.clone());
        // New shape data means the customer's PC shows that shape now.
        self.show_cursor(cursor);
    }

    fn set_cursor_id(&self, id: String) {
        let Ok(id) = id.parse::<u64>() else { return };
        let cursor = self.shared.lock().unwrap().cursors.get(&id).cloned();
        if let Some(c) = cursor {
            self.show_cursor(c);
        }
    }

    fn set_cursor_position(&self, cp: CursorPosition) {
        // Desktop position to a pixel on the screen shown.
        let (ox, oy) = self.shared.lock().unwrap().origin;
        let (x, y) = (cp.x - ox, cp.y - oy);
        self.ui(move |w| {
            w.set_cursor_x(x);
            w.set_cursor_y(y);
        });
    }

    fn set_display(&self, x: i32, y: i32, w: i32, h: i32, cursor_embedded: bool, _scale: f64) {
        {
            let mut s = self.shared.lock().unwrap();
            s.origin = (x, y);
            s.cursor_embedded = cursor_embedded;
        }
        self.ui(move |win| {
            win.set_remote_w(w);
            win.set_remote_h(h);
            if cursor_embedded {
                win.set_cursor_visible(false);
            }
        });
    }

    fn switch_display(&self, display: &SwitchDisplay) {
        let n = display.display;
        self.ui(move |w| w.set_current_screen(n));
    }

    fn set_peer_info(&self, pi: &PeerInfo) {
        let id = self.peer_id.lock().unwrap().clone();
        record_peer(&id, pi, &mut self.shared.lock().unwrap().session_log);
        let name = pi.hostname.clone();
        let (screens, current) = (pi.displays.len() as i32, pi.current_display);
        let installed = remote_installed(&pi.platform_additions);
        self.ui(move |w| {
            w.set_remote_installed(installed);
            w.set_screen_count(screens.max(1));
            w.set_current_screen(current);
            w.set_peer_name(name.into());
            w.set_status_title("".into());
            w.set_status_text("".into());
        });
    }

    fn set_displays(&self, displays: &Vec<DisplayInfo>) {
        let screens = (displays.len() as i32).max(1);
        self.ui(move |w| w.set_screen_count(screens));
    }
    fn set_platform_additions(&self, data: &str) {
        let installed = remote_installed(data);
        self.ui(move |w| w.set_remote_installed(installed));
    }
    fn on_connected(&self, _conn_type: ConnType) {
        self.connected.store(true, Ordering::SeqCst);
        if self.lost_at.lock().unwrap().take().is_some() {
            log::info!("Session is back");
        }
    }
    fn update_privacy_mode(&self) {}

    fn set_permission(&self, name: &str, value: bool) {
        if name == "keyboard" {
            self.ui(move |w| w.set_keyboard_allowed(value));
        }
    }

    // RustDesk calls this when the "connecting" message should close (login worked).
    fn close_success(&self) {
        self.status(String::new(), String::new(), false);
    }

    fn update_quality_status(&self, qs: QualityStatus) {
        let Some(fps) = qs.fps.values().next().copied() else { return };
        let direct = self.shared.lock().unwrap().direct;
        let path = match direct {
            Some(true) => "Direct · ",
            Some(false) => "Relayed · ",
            None => "",
        };
        let text = format!("{path}{fps} fps");
        self.ui(move |w| w.set_quality(text.into()));
    }

    fn set_connection_type(&self, _is_secured: bool, direct: bool, _stream_type: &str) {
        self.shared.lock().unwrap().direct = Some(direct);
        let text = if direct { "Direct" } else { "Relayed" };
        self.ui(move |w| w.set_quality(text.into()));
    }

    fn set_fingerprint(&self, _fingerprint: String) {}
    fn job_error(&self, _id: i32, _err: String, _file_num: i32) {}
    fn job_done(&self, _id: i32, _file_num: i32) {}
    fn clear_all_jobs(&self) {}
    fn new_message(&self, msg: String) {
        self.ui(move |w| {
            push_chat(&w, false, msg);
            if !w.get_show_chat() {
                w.set_unread(w.get_unread() + 1);
            }
        });
    }
    fn update_transfer_list(&self) {}
    fn load_last_job(&self, _cnt: i32, _job_json: &str, _auto_start: bool) {}
    fn update_folder_files(
        &self,
        _id: i32,
        _entries: &Vec<FileEntry>,
        _path: String,
        _is_local: bool,
        _only_count: bool,
    ) {
    }
    fn confirm_delete_files(&self, _id: i32, _i: i32, _name: String) {}
    fn override_file_confirm(
        &self,
        _id: i32,
        _file_num: i32,
        _to: String,
        _is_upload: bool,
        _is_identical: bool,
    ) {
    }
    fn update_block_input_state(&self, _on: bool) {}
    fn job_progress(&self, _id: i32, _file_num: i32, _speed: f64, _finished_size: f64) {}
    fn adapt_size(&self) {}

    fn on_rgba(&self, _display: usize, rgba: &mut scrap::ImageRgb) {
        // Drop frames while the window is still drawing the last one.
        if self.frame_pending.swap(true, Ordering::AcqRel) {
            return;
        }
        let Some(buf) = to_pixel_buffer(&rgba.raw, rgba.w, rgba.h) else {
            self.frame_pending.store(false, Ordering::Release);
            return;
        };
        let pending = self.frame_pending.clone();
        let (w, h) = (rgba.w as i32, rgba.h as i32);
        self.ui(move |win| {
            win.set_frame(slint::Image::from_rgba8(buf));
            // After Reconnect the engine may not send peer info again; a frame means we are back.
            if win.get_status_title() == "Connecting…" {
                win.set_status_title("".into());
            }
            if win.get_remote_w() != w || win.get_remote_h() != h {
                win.set_remote_w(w);
                win.set_remote_h(h);
            }
            pending.store(false, Ordering::Release);
        });
    }

    fn msgbox(&self, msgtype: &str, title: &str, text: &str, _link: &str, retry: bool) {
        if msgtype == "success" || self.recover(msgtype, title, text) {
            return;
        }
        // Anything else (such as waiting for Accept) ends a recovery attempt.
        *self.lost_at.lock().unwrap() = None;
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
        let retry = retry || insecure || msgtype.contains("error");
        let retry = retry && msgtype != "wait-remote-accept-nook";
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
    fn set_current_display(&self, disp_idx: i32) {
        self.ui(move |w| w.set_current_screen(disp_idx));
    }
    fn update_record_status(&self, _start: bool) {}
    fn printer_request(&self, _id: i32, _path: String) {}
    fn handle_screenshot_resp(&self, _sid: String, _msg: String) {}
    fn handle_terminal_response(&self, _response: TerminalResponse) {}
}

pub fn run(id: &str, args: Vec<String>) -> Result<(), slint::PlatformError> {
    let id = crate::admin_store::clean_id(id);
    let window = AdminSession::new()?;
    window.set_peer_id_text(format_id(&id).into());

    window.set_messages(ModelRc::new(VecModel::<ChatMsg>::default()));

    let handler = SlintSessionHandler::default();
    handler.shared.lock().unwrap().window = Some(window.as_weak());
    *handler.peer_id.lock().unwrap() = id.clone();

    let force_relay = args.iter().any(|a| a == "--relay");
    let session: Session<SlintSessionHandler> = Session {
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
        .initialize(id.clone(), ConnType::DEFAULT_CONN, None, force_relay, None, None, None, "");
    // Sessions always start with the customer's sound off (it is saved per device, so set it each time).
    {
        let mut lc = session.lc.write().unwrap();
        if !lc.get_toggle_option("disable-audio") {
            let _ = lc.toggle_option("disable-audio".to_owned());
        }
    }

    {
        let s = session.clone();
        std::thread::spawn(move || {
            let round = s.connection_round_state.lock().unwrap().new_round();
            crate::ui_session_interface::io_loop(s, round);
        });
    }

    {
        let s = session.clone();
        *handler.retry.lock().unwrap() = Some(Arc::new(move || s.reconnect(false)));
    }

    // Same-network fallback: when both PCs sit behind one router, the direct TCP punch
    // often hangs forever because the router won't hairpin. If we are still not connected
    // after 8 seconds (no `on_connected` yet), retry once through our relay (hbbr).
    if !force_relay {
        let s = session.clone();
        let h = handler.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(8));
            if !h.connected.load(Ordering::SeqCst) {
                log::info!("Direct connection still pending after 8s; trying relay.");
                h.status(
                    "Connecting through the relay…".into(),
                    "The direct route is slow or blocked, trying the relay server.".into(),
                    false,
                );
                s.reconnect(true);
            }
        });
    }

    let s = session.clone();
    let h = handler.clone();
    window.on_mouse(move |kind, buttons, x, y| {
        // Down / up carry no position: the remote uses the last move.
        let (ox, oy) = h.shared.lock().unwrap().origin;
        let (x, y) = if kind == 0 { (x + ox, y + oy) } else { (0, 0) };
        s.send_mouse((buttons << 3) | kind, x, y, false, false, false, false);
    });

    let s = session.clone();
    window.on_wheel(move |dx, dy| {
        // Slint: positive dy = scroll up. RustDesk wants one notch per event.
        let (x, y) = (dx.signum(), dy.signum());
        if x != 0 || y != 0 {
            s.send_mouse(crate::common::input::MOUSE_TYPE_WHEEL, x, y, false, false, false, false);
        }
    });

    #[cfg(windows)]
    {
        grab::start(session.clone());
        window.on_screen_focus(|f| grab::SCREEN_FOCUSED.store(f, Ordering::SeqCst));
    }

    let s = session.clone();
    window.on_key(move |text, down, alt, ctrl, shift, meta| {
        // The keyboard hook sends keys while it runs; this path is the fallback.
        #[cfg(windows)]
        if grab::ACTIVE.load(Ordering::SeqCst) {
            return;
        }
        if let Some(name) = key_name(&text, ctrl) {
            s.input_key(&name, down, false, alt, ctrl, shift, meta);
        }
    });

    let (s, weak) = (session.clone(), window.as_weak());
    window.on_send_chat(move |text| {
        s.send_chat(text.to_string());
        if let Some(w) = weak.upgrade() {
            push_chat(&w, true, text.to_string());
        }
    });

    let file_id = id.clone();
    window.on_open_files(move || {
        if let Err(e) = crate::run_me(vec!["--file-transfer", file_id.as_str()]) {
            log::error!("Could not open file transfer for {file_id}: {e}");
        }
    });

    let (s, h) = (session.clone(), handler.clone());
    window.on_reconnect(move || {
        h.status("Connecting…".into(), "".into(), false);
        s.reconnect(false);
    });

    let (s, h) = (session.clone(), handler.clone());
    window.on_restart(move || {
        s.restart_remote_device();
        h.status(
            "Restarting the computer".into(),
            "Press Try again in a minute or two to reconnect.".into(),
            true,
        );
    });

    let s = session.clone();
    window.on_ctrl_alt_del(move || s.ctrl_alt_del());

    let s = session.clone();
    window.on_pick_screen(move |n| s.switch_display(n));

    let (s, h) = (session.clone(), handler.clone());
    window.on_disconnect(move || {
        h.end_log();
        s.close();
        let _ = slint::quit_event_loop();
    });

    let (s, h) = (session.clone(), handler.clone());
    window.on_retry(move || {
        let insecure = std::mem::take(&mut h.shared.lock().unwrap().insecure_prompt);
        h.status("Connecting…".into(), "".into(), false);
        if insecure {
            s.continue_insecure_connection(true);
        } else {
            s.reconnect(false);
        }
    });

    let result = window.run();
    handler.end_log();
    session.close();
    result
}

#[cfg(test)]
mod tests {
    use super::{key_name, to_pixel_buffer, remote_installed};

    #[test]
    fn reads_whether_the_customer_app_is_installed() {
        assert!(remote_installed(r#"{"is_installed":true}"#));
        assert!(!remote_installed(r#"{"is_installed":false,"os":"Windows 11"}"#));
        assert!(remote_installed(r#"{"os":"Windows 11"}"#));
        assert!(remote_installed(""));
    }

    #[test]
    fn maps_keys_to_rustdesk_names() {
        assert_eq!(key_name("a", false).as_deref(), Some("a"));
        assert_eq!(key_name("\u{8}", false).as_deref(), Some("VK_BACK"));
        assert_eq!(key_name("\n", false).as_deref(), Some("VK_RETURN"));
        assert_eq!(key_name("\u{F704}", false).as_deref(), Some("VK_F1"));
        assert_eq!(key_name("\u{F70F}", false).as_deref(), Some("VK_F12"));
        assert_eq!(key_name("\u{3}", true).as_deref(), Some("c"));
        assert_eq!(key_name("\u{10}", false), None); // Shift alone
        assert_eq!(key_name("", false), None);
    }

    #[test]
    fn copies_padded_rows() {
        // 1x2 image with 4 bytes of padding per row.
        let raw = [1, 2, 3, 4, 0, 0, 0, 0, 5, 6, 7, 8, 0, 0, 0, 0];
        let buf = to_pixel_buffer(&raw, 1, 2).unwrap();
        assert_eq!(buf.as_bytes(), &[1, 2, 3, 4, 5, 6, 7, 8]);
    }
}
