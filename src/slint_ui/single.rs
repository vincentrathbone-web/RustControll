//! One client Home window per Windows sign-in: starting the app again brings the open window
//! forward instead of opening a second copy.

use std::{ffi::OsStr, os::windows::ffi::OsStrExt, ptr::null_mut, time::Duration};
use winapi::{
    shared::{
        minwindef::{BOOL, FALSE, LPARAM, TRUE},
        windef::HWND,
    },
    um::{
        synchapi::{CreateMutexW, WaitForSingleObject},
        winuser::{
            EnumWindows, GetPropW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
            SetForegroundWindow, SetPropW, ShowWindow, SW_RESTORE, SW_SHOW,
        },
    },
};

/// Held by the open Home window's process ("Local" = this Windows sign-in only).
const MUTEX: &str = "Local\\RustControll-Home";
/// Window property that marks the Home window, so it can be found again.
const MARK: &str = "RustControllHome";
const ERROR_ALREADY_EXISTS: i32 = 183;
const WAIT_OBJECT_0: u32 = 0;
const WAIT_ABANDONED: u32 = 0x80;
/// How long to wait for an open copy that may be closing (for example after Install).
const HANDOVER_WAIT: Duration = Duration::from_secs(3);

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

/// True if this process may open the Home window. False means another copy has it open; that
/// window was brought forward and this process should close.
pub fn claim() -> bool {
    let name = wide(MUTEX);
    // The handle stays open for the life of the process, which keeps the claim.
    let handle = unsafe { CreateMutexW(null_mut(), TRUE, name.as_ptr()) };
    if handle.is_null() {
        return true;
    }
    if std::io::Error::last_os_error().raw_os_error() != Some(ERROR_ALREADY_EXISTS) {
        return true;
    }
    bring_forward();
    // If the open copy is closing, take over once it has gone.
    let r = unsafe { WaitForSingleObject(handle, HANDOVER_WAIT.as_millis() as u32) };
    r == WAIT_OBJECT_0 || r == WAIT_ABANDONED
}

/// Marks this process's visible windows as the Home window (call once it is shown).
pub fn mark() {
    unsafe extern "system" fn each(hwnd: HWND, _: LPARAM) -> BOOL {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == std::process::id() && IsWindowVisible(hwnd) != 0 {
            let mark = wide(MARK);
            SetPropW(hwnd, mark.as_ptr(), 1 as _);
        }
        TRUE
    }
    unsafe { EnumWindows(Some(each), 0) };
}

fn bring_forward() {
    unsafe extern "system" fn each(hwnd: HWND, _: LPARAM) -> BOOL {
        let mark = wide(MARK);
        if GetPropW(hwnd, mark.as_ptr()).is_null() {
            return TRUE;
        }
        ShowWindow(hwnd, if IsIconic(hwnd) != 0 { SW_RESTORE } else { SW_SHOW });
        SetForegroundWindow(hwnd);
        FALSE
    }
    unsafe { EnumWindows(Some(each), 0) };
}
