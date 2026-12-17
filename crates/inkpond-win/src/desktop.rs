//! Finds the window that sits between the wallpaper and the desktop icons.
//!
//! Classic shells (Windows 10, Windows 11 before 24H2): sending 0x052C to Progman
//! spawns a top-level WorkerW behind the icon layer; children of it are drawn as
//! the wallpaper. Windows 11 24H2 moved that WorkerW under Progman, next to
//! SHELLDLL_DefView, so there the window is parented to Progman and kept below
//! the icon layer instead.

use crate::support::wide;
use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, GetWindowRect, SMTO_NORMAL, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SendMessageTimeoutW, SetParent, SetWindowPos,
};
use windows_sys::core::BOOL;

#[derive(Clone, Copy, Debug)]
pub enum Host {
    /// Top-level WorkerW behind the icons.
    Legacy { workerw: HWND },
    /// 24H2+: WorkerW and the icon view are both children of Progman.
    Raised { progman: HWND, defview: HWND, workerw: HWND },
}

struct Search {
    workerw: HWND,
}

unsafe extern "system" fn find_icons_host(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let defview = wide("SHELLDLL_DefView");
    let worker = wide("WorkerW");
    unsafe {
        if !FindWindowExW(hwnd, std::ptr::null_mut(), defview.as_ptr(), std::ptr::null()).is_null() {
            let s = &mut *(lparam as *mut Search);
            s.workerw = FindWindowExW(std::ptr::null_mut(), hwnd, worker.as_ptr(), std::ptr::null());
        }
    }
    1
}

pub fn find_host() -> Result<Host, String> {
    let progman_class = wide("Progman");
    let worker = wide("WorkerW");
    let defview_class = wide("SHELLDLL_DefView");
    unsafe {
        let progman = FindWindowW(progman_class.as_ptr(), std::ptr::null());
        if progman.is_null() {
            return Err("Progman not found (is explorer.exe running?)".into());
        }
        let mut result = 0usize;
        SendMessageTimeoutW(progman, 0x052C, 0xD, 0x1, SMTO_NORMAL, 1000, &mut result);

        let mut search = Search { workerw: std::ptr::null_mut() };
        EnumWindows(Some(find_icons_host), &mut search as *mut Search as LPARAM);
        if !search.workerw.is_null() {
            return Ok(Host::Legacy { workerw: search.workerw });
        }

        let defview = FindWindowExW(progman, std::ptr::null_mut(), defview_class.as_ptr(), std::ptr::null());
        let workerw = FindWindowExW(progman, std::ptr::null_mut(), worker.as_ptr(), std::ptr::null());
        if !defview.is_null() && !workerw.is_null() {
            return Ok(Host::Raised { progman, defview, workerw });
        }
        Err("could not find the desktop WorkerW window".into())
    }
}

impl Host {
    pub fn parent(&self) -> HWND {
        match *self {
            Host::Legacy { workerw } => workerw,
            Host::Raised { progman, .. } => progman,
        }
    }

    /// Screen rectangle of the parent, used to place the child over the primary monitor.
    pub fn parent_rect(&self) -> RECT {
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        unsafe { GetWindowRect(self.parent(), &mut r) };
        r
    }

    pub fn adopt(&self, child: HWND) {
        unsafe {
            SetParent(child, self.parent());
            if let Host::Raised { defview, workerw, .. } = *self {
                let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
                SetWindowPos(child, defview, 0, 0, 0, 0, flags);
                SetWindowPos(workerw, child, 0, 0, 0, 0, flags);
            }
        }
    }
}
