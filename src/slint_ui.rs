//! RustControll Slint screens (built with `--features slint`).
//!
//! In Slint so far:
//! - no arguments: the client Home window (ID, one-time code, server status)
//! - `--cm`: the incoming-connection window (Accept / Deny, then Connected with chat), see `cm`
//!
//! Any other mode (remote session, install, …) still falls back to the stock RustDesk screens
//! in `crate::ui`.

use hbb_common::log;

slint::include_modules!();

mod cm;
#[cfg(windows)]
mod install_ui;
#[cfg(windows)]
mod single;
#[cfg(windows)]
mod front;
#[cfg(windows)]
mod tools_pane;
mod updates;
#[cfg(feature = "admin")]
mod admin;
#[cfg(feature = "admin")]
mod session;
#[cfg(feature = "admin")]
mod files;

/// First letter of a name, upper-cased, for the round avatar ("?" if empty).
pub fn initial(name: &str) -> String {
    name.trim()
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_else(|| "?".to_owned())
}

/// Seconds -> "m:ss", or "h:mm:ss" from one hour (same as `formatClock` in the prototype).
pub fn format_clock(secs: u64) -> String {
    let (h, m, s) = (secs / 3600, (secs / 60) % 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// "184302557" -> "184 302 557" (same as `formatId` in the prototype).
pub fn format_id(id: &str) -> String {
    let digits: Vec<char> = id.chars().filter(|c| !c.is_whitespace()).collect();
    if digits.len() != 9 || !digits.iter().all(|c| c.is_ascii_digit()) {
        return id.to_owned();
    }
    digits
        .chunks(3)
        .map(|c| c.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn start(args: &mut [String]) {
    if crate::rustcontroll::is_outgoing(args) {
        // The client app is receive-only: it never connects out to another computer.
        log::warn!("Refused outgoing connection request (client app is receive-only): {args:?}");
        return;
    }
    let result = match args.first().map(|s| s.as_str()) {
        #[cfg(feature = "admin")]
        None => admin::run(),
        #[cfg(not(feature = "admin"))]
        None => run_home(),
        Some("--cm") => cm::run(),
        #[cfg(feature = "admin")]
        Some("--connect") if args.len() > 1 => session::run(&args[1], args[2..].to_vec()),
        #[cfg(feature = "admin")]
        Some("--file-transfer") if args.len() > 1 => files::run(&args[1], args[2..].to_vec()),
        Some(_) => {
            // Not built in Slint yet: use the stock screens.
            crate::ui::start(args);
            return;
        }
    };
    if let Err(e) = result {
        log::error!("Slint window failed: {e}");
    }
}

/// Keeps a window's size when it is dragged to a screen with other scaling (125% to 100%).
/// Windows and winit can leave it an odd size, and the pointer jump between such screens can
/// land on a top edge and maximise it. Within a moment of a scaling change this puts back the
/// size from before and undoes that maximise; maximising at other times is left alone.
fn keep_size_on_scale_change(
    window: slint::Weak<impl slint::ComponentHandle + 'static>,
) -> slint::Timer {
    use slint::ComponentHandle as _;
    use slint::LogicalSize;
    use std::time::{Duration, Instant};
    const WINDOW_AFTER_CHANGE: Duration = Duration::from_millis(1500);

    struct Last {
        scale: f32,
        size: LogicalSize,
        maximized: bool,
        changed_at: Option<(Instant, LogicalSize)>,
    }
    let mut last: Option<Last> = None;
    let timer = slint::Timer::default();
    timer.start(slint::TimerMode::Repeated, Duration::from_millis(150), move || {
        let Some(c) = window.upgrade() else { return };
        let win = c.window();
        let scale = win.scale_factor();
        let size = win.size().to_logical(scale);
        let maximized = win.is_maximized();
        let Some(l) = last.as_mut() else {
            last = Some(Last { scale, size, maximized, changed_at: None });
            return;
        };
        if scale != l.scale && !l.maximized {
            // Remember the size from before the change and put it back.
            l.changed_at = Some((Instant::now(), l.size));
            if maximized {
                win.set_maximized(false);
            }
            win.set_size(l.size);
        } else if let Some((at, before)) = l.changed_at {
            if at.elapsed() > WINDOW_AFTER_CHANGE {
                l.changed_at = None;
            } else if maximized && !l.maximized {
                win.set_maximized(false);
                win.set_size(before);
            }
        }
        l.scale = scale;
        l.size = win.size().to_logical(scale);
        l.maximized = win.is_maximized();
    });
    timer
}

/// How often the Home window looks for a newer release while it stays open.

/// True for the links the Home window may open (email and web only, never files or programs).
fn is_safe_link(url: &str) -> bool {
    url.starts_with("mailto:") || url.starts_with("https://")
}

/// Opens an email or web link in the default app (Home, About and the admin's About box).
pub(super) fn open_link(url: &str) {
    if !is_safe_link(url) {
        log::warn!("Refused to open link: {url}");
        return;
    }
    #[cfg(windows)]
    if let Err(e) = std::process::Command::new("explorer").arg(url).spawn() {
        log::error!("Could not open {url}: {e}");
    }
}

fn run_home() -> Result<(), slint::PlatformError> {
    // Only one Home window: a second start brings the open one forward and closes.
    #[cfg(windows)]
    if !single::claim() {
        return Ok(());
    }
    // Starts RustDesk's status loop (talks to the in-process server over IPC).
    crate::ui_interface::start_option_status_sync();

    let window = ClientHome::new()?;
    window.set_app_name(crate::common::get_app_name().into());
    window.set_version(crate::rustcontroll::VERSION.into());

    // Look for a newer release at start and every 15 minutes (the window may stay open for
    // days). A new version shows in the banner, as a Windows notification, and opens the
    // "update ready" panel with its list of changes once.
    let pending = updates::Pending::default();
    let check_now = {
        let (weak, p) = (window.as_weak(), pending.clone());
        move |manual: bool| {
            let (weak, p) = (weak.clone(), p.clone());
            if manual {
                if let Some(w) = weak.upgrade() {
                    w.set_about_busy(true);
                }
            }
            updates::check(false, move |r| match r {
                Ok(Some(a)) => {
                    let text = updates::ready_text(&a);
                    let (version, changes) = (a.version.clone(), updates::changes_text(&a));
                    updates::notify_once(&crate::common::get_app_name(), &a);
                    let new = {
                        let mut p = p.lock().unwrap();
                        let new = p.as_ref().map(|old| old.version != a.version).unwrap_or(true);
                        *p = Some(a);
                        new
                    };
                    let _ = weak.upgrade_in_event_loop(move |w| {
                        w.set_about_busy(false);
                        if !w.get_update_busy() {
                            w.set_update_status(text.into());
                            w.set_update_version(version.into());
                            w.set_update_changes(changes.into());
                            if new {
                                w.set_show_update(true);
                            }
                        }
                    });
                }
                Ok(None) => {
                    let _ = weak.upgrade_in_event_loop(|w| {
                        w.set_about_busy(false);
                        w.set_update_checked(true);
                        w.set_about_status("You have the latest version.".into());
                    });
                }
                Err(e) => {
                    let _ = weak.upgrade_in_event_loop(move |w| {
                        w.set_about_busy(false);
                        w.set_about_status(format!("Could not check for updates: {e}").into());
                    });
                }
            });
        }
    };
    check_now(false);
    let update_timer = slint::Timer::default();
    update_timer.start(slint::TimerMode::Repeated, updates::CHECK_EVERY, {
        let check_now = check_now.clone();
        move || check_now(false)
    });
    window.on_check_updates(move || check_now(true));
    let weak = window.as_weak();
    window.on_update_now(move || {
        let Some(w) = weak.upgrade() else { return };
        let Some(a) = pending.lock().unwrap().clone() else { return };
        w.set_update_busy(true);
        let weak = w.as_weak();
        updates::install(a, move |e| {
            let _ = weak.upgrade_in_event_loop(move |w| {
                w.set_update_busy(false);
                w.set_update_status(e.into());
            });
        });
    });

    let weak = window.as_weak();
    window.on_copy_id(move || {
        let Some(w) = weak.upgrade() else { return };
        let id = crate::ipc::get_id();
        match arboard::Clipboard::new().and_then(|mut c| c.set_text(id)) {
            Ok(()) => w.set_copied(true),
            Err(e) => log::error!("Copy failed: {e}"),
        }
    });
    window.on_new_code(|| crate::ui_interface::update_temporary_password());
    window.on_open_link(|url| open_link(&url));

    #[cfg(windows)]
    install_ui::wire(&window);
    // TEMPORARY: "Tools test" button (tools-test builds only).
    #[cfg(all(windows, feature = "tools-test"))]
    tools_pane::wire_test(&window);
    let _size_guard = keep_size_on_scale_change(window.as_weak());
    // Mark the window once it is on screen, so a second start can find it.
    #[cfg(windows)]
    slint::Timer::single_shot(std::time::Duration::from_millis(500), single::mark);

    // Poll the engine once a second, like the Sciter/Flutter screens do.
    let weak = window.as_weak();
    let timer = slint::Timer::default();
    let refresh = move || {
        let Some(w) = weak.upgrade() else { return };
        let status = crate::ui_interface::get_connect_status();
        let id = if status.id.is_empty() {
            crate::ipc::get_id()
        } else {
            status.id.clone()
        };
        if !id.is_empty() {
            w.set_device_id(format_id(&id).into());
        }
        w.set_status(status.status_num.clamp(-1, 1));
        w.set_one_time_code(crate::ui_interface::temporary_password().into());
    };
    refresh();
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_secs(1),
        refresh,
    );

    window.run()
}

#[cfg(test)]
mod tests {
    use super::{format_clock, format_id, initial, is_safe_link};

    #[test]
    fn opens_only_email_and_web_links() {
        assert!(is_safe_link("mailto:help@example.com"));
        assert!(is_safe_link("https://example.com"));
        assert!(!is_safe_link(r"C:\Windows\System32\cmd.exe"));
        assert!(!is_safe_link("file:///C:/x.exe"));
        assert!(!is_safe_link("http://example.com"));
    }

    #[test]
    fn formats_nine_digit_ids() {
        assert_eq!(format_id("184302557"), "184 302 557");
        assert_eq!(format_id("12345"), "12345");
        assert_eq!(format_id(""), "");
    }

    #[test]
    fn formats_clock() {
        assert_eq!(format_clock(0), "0:00");
        assert_eq!(format_clock(724), "12:04");
        assert_eq!(format_clock(3725), "1:02:05");
    }

    #[test]
    fn takes_initial() {
        assert_eq!(initial(" vincent"), "V");
        assert_eq!(initial(""), "?");
    }
}
