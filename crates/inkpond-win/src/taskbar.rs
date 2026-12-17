//! Taskbar transparency through the undocumented `SetWindowCompositionAttribute`,
//! the same mechanism TranslucentTB uses. Windows resets it on some shell events,
//! so the app reapplies it periodically.

use crate::support::{ACCENT_RESTORE, Accent, wide};
use std::ffi::c_void;
use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, FindWindowW, GetClassNameW};
use windows_sys::core::BOOL;

#[repr(C)]
struct AccentPolicy {
    state: u32,
    flags: u32,
    color: u32,
    animation_id: u32,
}

#[repr(C)]
struct CompositionData {
    attribute: u32,
    data: *mut c_void,
    size: usize,
}

const WCA_ACCENT_POLICY: u32 = 19;

type SetWca = unsafe extern "system" fn(HWND, *mut CompositionData) -> BOOL;

fn set_wca() -> Option<SetWca> {
    let user32 = wide("user32.dll");
    unsafe {
        let module = GetModuleHandleW(user32.as_ptr());
        if module.is_null() {
            return None;
        }
        let proc = GetProcAddress(module, c"SetWindowCompositionAttribute".as_ptr().cast())?;
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, SetWca>(proc))
    }
}

unsafe extern "system" fn collect_secondary(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if n > 0 && String::from_utf16_lossy(&buf[..n as usize]) == "Shell_SecondaryTrayWnd" {
        let list = unsafe { &mut *(lparam as *mut Vec<HWND>) };
        list.push(hwnd);
    }
    1
}

fn taskbars() -> Vec<HWND> {
    let mut list: Vec<HWND> = Vec::new();
    let class = wide("Shell_TrayWnd");
    let primary = unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) };
    if !primary.is_null() {
        list.push(primary);
    }
    unsafe { EnumWindows(Some(collect_secondary), &mut list as *mut Vec<HWND> as LPARAM) };
    list
}

fn apply_accent(accent: Accent) -> usize {
    let Some(set) = set_wca() else { return 0 };
    let mut applied = 0;
    for hwnd in taskbars() {
        let mut policy =
            AccentPolicy { state: accent.state, flags: accent.flags, color: accent.color, animation_id: 0 };
        let mut data = CompositionData {
            attribute: WCA_ACCENT_POLICY,
            data: &mut policy as *mut AccentPolicy as *mut c_void,
            size: std::mem::size_of::<AccentPolicy>(),
        };
        if unsafe { set(hwnd, &mut data) } != 0 {
            applied += 1;
        }
    }
    applied
}

pub fn apply(accent: Option<Accent>) -> usize {
    accent.map_or(0, apply_accent)
}

pub fn restore() {
    apply_accent(ACCENT_RESTORE);
}
