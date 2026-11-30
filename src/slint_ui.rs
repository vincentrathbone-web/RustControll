//! RustControll Slint screens (built with `--features slint`).
//!
//! R0: only the client Home window is in Slint. Any other mode (connection manager, remote
//! session, install, …) still falls back to the stock RustDesk screens in `crate::ui`.

use hbb_common::log;

slint::include_modules!();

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
    if !args.is_empty() {
        // Not built in Slint yet: use the stock screens.
        crate::ui::start(args);
        return;
    }
    if let Err(e) = run_home() {
        log::error!("Slint window failed: {e}");
    }
}

fn run_home() -> Result<(), slint::PlatformError> {
    // Starts RustDesk's status loop (talks to the in-process server over IPC).
    crate::ui_interface::start_option_status_sync();

    let window = ClientHome::new()?;
    window.set_app_name(crate::common::get_app_name().into());
    window.set_version(crate::VERSION.into());

    let weak = window.as_weak();
    window.on_copy_id(move || {
        let Some(w) = weak.upgrade() else { return };
        let id = crate::ui_interface::get_id();
        match arboard::Clipboard::new().and_then(|mut c| c.set_text(id)) {
            Ok(()) => w.set_copied(true),
            Err(e) => log::error!("Copy failed: {e}"),
        }
    });
    window.on_new_code(|| crate::ui_interface::update_temporary_password());

    // Poll the engine once a second, like the Sciter/Flutter screens do.
    let weak = window.as_weak();
    let timer = slint::Timer::default();
    let refresh = move || {
        let Some(w) = weak.upgrade() else { return };
        let status = crate::ui_interface::get_connect_status();
        let id = if status.id.is_empty() {
            crate::ui_interface::get_id()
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
    use super::format_id;

    #[test]
    fn formats_nine_digit_ids() {
        assert_eq!(format_id("184302557"), "184 302 557");
        assert_eq!(format_id("12345"), "12345");
        assert_eq!(format_id(""), "");
    }
}
