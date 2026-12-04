//! Runs the update check and install off the UI thread (shared by the client and admin windows).

use crate::rustcontroll::{update, VERSION};
use hbb_common::log;
use std::sync::{Arc, Mutex};

pub use update::Available;

/// The newer release found by the last check, kept for the Update button.
pub type Pending = Arc<Mutex<Option<Available>>>;

/// How often both apps look for a newer release while they are open.
pub const CHECK_EVERY: std::time::Duration = std::time::Duration::from_secs(15 * 60);

/// Checks GitHub in the background; `done` runs on that thread.
pub fn check(admin: bool, done: impl FnOnce(Result<Option<Available>, String>) + Send + 'static) {
    std::thread::spawn(move || {
        let r = update::check(VERSION, admin).map_err(|e| e.to_string());
        if let Err(e) = &r {
            log::warn!("Update check failed: {e}");
        }
        done(r)
    });
}

pub fn ready_text(a: &Available) -> String {
    format!("Version {} is ready to install.", a.version)
}

/// The release's list of changes and fixes (the signed notes), one line each, without the
/// leading "- " or "* ".
pub fn change_lines(notes: &str) -> Vec<String> {
    notes
        .lines()
        .map(|l| l.trim().trim_start_matches(['-', '*', '•']).trim())
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The change list as one text for the update window.
pub fn changes_text(a: &Available) -> String {
    let lines = change_lines(&a.notes);
    if lines.is_empty() {
        return "No list of changes came with this version.".to_owned();
    }
    lines
        .iter()
        .map(|l| format!("•  {l}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Shows a Windows notification once per new version (the check runs every 15 minutes).
pub fn notify_once(app_name: &str, a: &Available) {
    static SHOWN: Mutex<String> = Mutex::new(String::new());
    {
        let mut shown = SHOWN.lock().unwrap();
        if *shown == a.version {
            return;
        }
        *shown = a.version.clone();
    }
    #[cfg(windows)]
    {
        use tauri_winrt_notification::{Duration, Sound, Toast};
        let text = format!(
            "Version {} is ready. Open {app_name} to see what is new and update.",
            a.version
        );
        let shown = Toast::new(Toast::POWERSHELL_APP_ID)
            .title(&format!("{app_name}: update ready"))
            .text1(&text)
            .sound(Some(Sound::Default))
            .duration(Duration::Short)
            .show();
        if shown.is_err() {
            log::warn!("Could not show the update notification");
        }
    }
}

/// Downloads, verifies and hands over to the installer helper, then exits this process.
/// `failed` runs on the worker thread if anything goes wrong.
pub fn install(a: Available, failed: impl FnOnce(String) + Send + 'static) {
    std::thread::spawn(move || match update::download_and_install(&a) {
        Ok(()) => std::process::exit(0),
        Err(e) => {
            log::error!("Update failed: {e}");
            failed(format!("The update failed: {e}"))
        }
    });
}

#[cfg(test)]
mod tests {
    use super::change_lines;

    #[test]
    fn change_lines_strips_bullets_and_blanks() {
        let notes = "RustControll 0.7.0\n\n- New: About button\n* Fixed: prompt\n  • Improved: chat\n";
        assert_eq!(
            change_lines(notes),
            vec![
                "RustControll 0.7.0",
                "New: About button",
                "Fixed: prompt",
                "Improved: chat"
            ]
        );
    }
}
