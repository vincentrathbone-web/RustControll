//! Client install on top of RustDesk's built-in installer (`--silent-install`, `install_me`).
//!
//! RustDesk's installer copies the whole folder its exe runs from into Program Files, so a
//! RustControll.exe started from Downloads would take the rest of Downloads with it. `stage`
//! first copies the exe alone into a fresh temp folder and installs from there.

use hbb_common::{anyhow::anyhow, log, ResultType};
use std::path::{Path, PathBuf};

pub const SILENT_INSTALL: &str = "--silent-install";

fn staging_dir() -> PathBuf {
    std::env::temp_dir().join("RustControll-install")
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

/// `--silent-install` from anywhere but the staging folder: copy this exe there alone, run the
/// install from that copy, and return its exit code. `None` means carry on normally.
pub fn stage(args: &[String]) -> Option<std::process::ExitCode> {
    if args.first().map(String::as_str) != Some(SILENT_INSTALL) {
        return None;
    }
    let cur = std::env::current_exe().ok()?;
    let dir = staging_dir();
    if cur.parent() == Some(dir.as_path()) {
        return None;
    }
    match run_staged(&cur, &dir, &args[1..]) {
        Ok(true) => Some(std::process::ExitCode::SUCCESS),
        Ok(false) => Some(std::process::ExitCode::FAILURE),
        Err(e) => {
            log::error!("Install staging failed: {e}");
            Some(std::process::ExitCode::FAILURE)
        }
    }
}

fn run_staged(cur: &Path, dir: &Path, rest: &[String]) -> ResultType<bool> {
    if dir.exists() {
        std::fs::remove_dir_all(dir)?;
    }
    std::fs::create_dir_all(dir)?;
    let staged = dir.join(exe_file_name());
    std::fs::copy(cur, &staged)?;
    let status = std::process::Command::new(&staged)
        .arg(SILENT_INSTALL)
        .args(rest)
        .status()?;
    Ok(status.success())
}

/// Asks Windows for admin rights (UAC) and runs the silent install. `Ok(false)` = the user
/// said No to the UAC prompt.
pub fn start_elevated(exe: &Path) -> ResultType<bool> {
    let exe = exe
        .to_str()
        .ok_or_else(|| anyhow!("the exe path is not valid Unicode"))?;
    crate::platform::run_uac(exe, SILENT_INSTALL)
}

/// After `start_elevated`: true once the installed copy exists and its service runs.
pub fn install_finished() -> bool {
    crate::platform::is_installed() && crate::platform::is_self_service_running()
}

/// Starts the installed copy's window (as the signed-in user, not elevated).
pub fn open_installed() -> ResultType<()> {
    let (_, _, _, exe) = crate::platform::get_install_info();
    std::process::Command::new(exe).spawn()?;
    Ok(())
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
}
