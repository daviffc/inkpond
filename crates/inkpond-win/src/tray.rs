//! Notification-area icon with a small menu: the only UI the app needs.

use crate::support::{copy_wide, wide};
use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, IDI_APPLICATION, LoadIconW, MF_SEPARATOR, MF_STRING,
    SetForegroundWindow, TPM_BOTTOMALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_APP,
};

pub const WM_TRAY: u32 = WM_APP + 1;
pub const CMD_OPEN_CONFIG: usize = 1;
pub const CMD_RELOAD: usize = 2;
pub const CMD_TOGGLE_PAUSE: usize = 3;
pub const CMD_QUIT: usize = 4;

fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut d: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    d.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    d.hWnd = hwnd;
    d.uID = 1;
    d
}

pub fn add(hwnd: HWND) {
    let mut d = data(hwnd);
    d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    d.uCallbackMessage = WM_TRAY;
    d.hIcon = unsafe { LoadIconW(std::ptr::null_mut(), IDI_APPLICATION) };
    copy_wide(&mut d.szTip, "inkpond");
    unsafe { Shell_NotifyIconW(NIM_ADD, &d) };
}

pub fn remove(hwnd: HWND) {
    let d = data(hwnd);
    unsafe { Shell_NotifyIconW(NIM_DELETE, &d) };
}

/// Shows the menu and returns the chosen command, or 0 when dismissed.
pub fn show_menu(hwnd: HWND, paused: bool) -> usize {
    let items: [(usize, &str); 4] = [
        (CMD_OPEN_CONFIG, "Open config"),
        (CMD_RELOAD, "Reload config"),
        (CMD_TOGGLE_PAUSE, if paused { "Resume" } else { "Pause" }),
        (CMD_QUIT, "Quit"),
    ];
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return 0;
        }
        for (i, (id, label)) in items.iter().enumerate() {
            if i == 3 {
                AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            }
            let text = wide(label);
            AppendMenuW(menu, MF_STRING, *id, text.as_ptr());
        }
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        let flags = TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_RETURNCMD | TPM_NONOTIFY;
        let cmd = TrackPopupMenu(menu, flags, pt.x, pt.y, 0, hwnd, std::ptr::null());
        DestroyMenu(menu);
        cmd.max(0) as usize
    }
}
