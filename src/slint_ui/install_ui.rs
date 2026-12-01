//! "Install on this PC" on the client Home window.

use super::ClientHome;
use crate::rustcontroll::install;
use hbb_common::log;
use slint::ComponentHandle;
use std::time::{Duration, Instant};

const WAIT_FOR_INSTALL: Duration = Duration::from_secs(180);

pub fn wire(window: &ClientHome) {
    window.set_can_install(install::can_install());
    let weak = window.as_weak();
    window.on_install(move || {
        let Some(w) = weak.upgrade() else { return };
        let exe = match std::env::current_exe() {
            Ok(exe) => exe,
            Err(e) => {
                w.set_install_status(format!("Could not install: {e}").into());
                return;
            }
        };
        w.set_install_busy(true);
        w.set_install_status("".into());
        let weak = w.as_weak();
        std::thread::spawn(move || {
            let result = install::start_elevated(&exe).and_then(|started| {
                if !started {
                    return Ok("The install was cancelled.".to_owned());
                }
                let deadline = Instant::now() + WAIT_FOR_INSTALL;
                while Instant::now() < deadline {
                    std::thread::sleep(Duration::from_secs(1));
                    if install::install_finished() {
                        // Give the service a moment to start its server before we hand over.
                        std::thread::sleep(Duration::from_secs(3));
                        install::open_installed()?;
                        std::process::exit(0);
                    }
                }
                Ok("The install did not finish. Please try again or call us.".to_owned())
            });
            let text = result.unwrap_or_else(|e| {
                log::error!("Install failed: {e}");
                format!("Could not install: {e}")
            });
            let _ = weak.upgrade_in_event_loop(move |w| {
                w.set_install_busy(false);
                w.set_install_status(text.into());
            });
        });
    });
}
