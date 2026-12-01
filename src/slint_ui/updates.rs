//! Runs the update check and install off the UI thread (shared by the client and admin windows).

use crate::rustcontroll::{update, VERSION};
use hbb_common::log;
use std::sync::{Arc, Mutex};

pub use update::Available;

/// The newer release found by the last check, kept for the Update button.
pub type Pending = Arc<Mutex<Option<Available>>>;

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
