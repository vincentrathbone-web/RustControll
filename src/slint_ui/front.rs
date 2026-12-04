//! Puts the Accept window in front of the customer.
//!
//! The connection window runs in a process started by the background service, and Windows does
//! not let such a process take the foreground: without help the window opens behind the
//! customer's other windows. While it asks for Accept it stays on top of other windows (it does
//! not need the keyboard focus for that), it tries to take the focus, and its taskbar button
//! flashes.

use std::ptr::null_mut;
use winapi::{
    shared::{minwindef::FALSE, minwindef::TRUE, windef::HWND},
    um::winuser::{
        AttachThreadInput, BringWindowToTop, FlashWindowEx, GetForegroundWindow,
        GetWindowThreadProcessId, IsIconic, SetForegroundWindow, SetWindowPos, ShowWindow,
        FLASHWINFO, FLASHW_ALL, FLASHW_TIMERNOFG, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOMOVE,
        SWP_NOACTIVATE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_RESTORE, SW_SHOW,
    },
};

fn hwnd(win: &slint::Window) -> Option<HWND> {
    use wry::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = win.window_handle();
    let h = handle.window_handle().ok()?;
    match h.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get() as HWND),
        _ => None,
    }
}

/// Puts the window above other windows again without taking the focus. The window toolkit can
/// reset this after the window is first shown, so the Accept window calls it while it waits.
pub fn keep_on_top(win: &slint::Window) {
    if let Some(hwnd) = hwnd(win) {
        unsafe {
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
}

/// Brings the window forward. `on_top` keeps it above other windows (while it asks for
/// Accept); false lets it behave normally again. Returns false if the native window does not
/// exist yet (try again a moment later).
pub fn raise(win: &slint::Window, on_top: bool) -> bool {
    let Some(hwnd) = hwnd(win) else { return false };
    unsafe {
        if !on_top {
            SetWindowPos(hwnd, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
            return true;
        }
        ShowWindow(hwnd, if IsIconic(hwnd) != 0 { SW_RESTORE } else { SW_SHOW });
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
        );
        // Joining the input of the window that has the focus lets Windows hand it over.
        let mine = GetWindowThreadProcessId(hwnd, null_mut());
        let fg = GetForegroundWindow();
        let theirs = if fg.is_null() {
            0
        } else {
            GetWindowThreadProcessId(fg, null_mut())
        };
        let joined = theirs != 0 && theirs != mine && AttachThreadInput(mine, theirs, TRUE) != 0;
        BringWindowToTop(hwnd);
        SetForegroundWindow(hwnd);
        if joined {
            AttachThreadInput(mine, theirs, FALSE);
        }
        // If Windows still kept the focus elsewhere, the taskbar button flashes until the
        // customer looks.
        if GetForegroundWindow() != hwnd {
            let mut info = FLASHWINFO {
                cbSize: std::mem::size_of::<FLASHWINFO>() as u32,
                hwnd,
                dwFlags: FLASHW_ALL | FLASHW_TIMERNOFG,
                uCount: 0,
                dwTimeout: 0,
            };
            FlashWindowEx(&mut info);
        }
    }
    true
}
