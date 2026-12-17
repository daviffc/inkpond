//! Platform-neutral helpers for the Windows front-end, kept separate so they can be
//! unit-tested on any OS.

use inkpond_core::config::{TaskbarConfig, TaskbarMode};
use std::ffi::OsString;
use std::path::PathBuf;

/// NUL-terminated UTF-16 for Win32 `PCWSTR` parameters.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Copies `s` into a fixed UTF-16 buffer, truncating and always NUL-terminating.
pub fn copy_wide<const N: usize>(dst: &mut [u16; N], s: &str) {
    let mut n = 0;
    for (d, c) in dst.iter_mut().take(N.saturating_sub(1)).zip(s.encode_utf16()) {
        *d = c;
        n += 1;
    }
    if N > 0 {
        dst[n] = 0;
    }
}

pub fn app_dir(appdata: Option<OsString>) -> PathBuf {
    appdata.map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("inkpond")
}

pub fn config_path(appdata: Option<OsString>) -> PathBuf {
    app_dir(appdata).join("inkpond.toml")
}

/// Busy percentage between two `GetSystemTimes` samples. Kernel time includes idle time.
pub fn cpu_percent(prev: (u64, u64, u64), now: (u64, u64, u64)) -> Option<f32> {
    let idle = now.0.checked_sub(prev.0)?;
    let kernel = now.1.checked_sub(prev.1)?;
    let user = now.2.checked_sub(prev.2)?;
    let total = kernel + user;
    if total == 0 || idle > total {
        return None;
    }
    Some((total - idle) as f32 * 100.0 / total as f32)
}

/// `ACCENT_POLICY` values for `SetWindowCompositionAttribute`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Accent {
    pub state: u32,
    pub flags: u32,
    /// `0xAABBGGRR`
    pub color: u32,
}

pub const ACCENT_RESTORE: Accent = Accent { state: 0, flags: 0, color: 0 };

pub fn accent_for(cfg: &TaskbarConfig) -> Option<Accent> {
    match cfg.mode {
        TaskbarMode::Off => None,
        TaskbarMode::Clear => Some(Accent { state: 2, flags: 2, color: cfg.color.to_abgr(0) }),
        TaskbarMode::Tint => Some(Accent { state: 2, flags: 2, color: cfg.color.to_abgr(cfg.opacity) }),
        TaskbarMode::Blur => Some(Accent { state: 3, flags: 2, color: cfg.color.to_abgr(cfg.opacity) }),
        // Acrylic with alpha 0 renders as a solid block on some builds, so keep at least a little tint.
        TaskbarMode::Acrylic => Some(Accent { state: 4, flags: 2, color: cfg.color.to_abgr(cfg.opacity.max(1)) }),
    }
}

/// Where a window spanning `parent_rect` must sit so that its top-left lands on screen (0, 0).
pub fn offset_in_parent(parent_left: i32, parent_top: i32) -> (i32, i32) {
    (-parent_left, -parent_top)
}

#[cfg(test)]
mod tests {
    use super::*;
    use inkpond_core::color::Rgb;

    #[test]
    fn wide_is_nul_terminated() {
        assert_eq!(wide("ab"), vec![97, 98, 0]);
        assert_eq!(wide(""), vec![0]);
    }

    #[test]
    fn copy_wide_truncates() {
        let mut buf = [7u16; 4];
        copy_wide(&mut buf, "hello");
        assert_eq!(buf, [104, 101, 108, 0]);
        let mut buf = [7u16; 4];
        copy_wide(&mut buf, "h");
        assert_eq!(buf[..2], [104, 0]);
    }

    #[test]
    fn paths() {
        let p = config_path(Some(OsString::from("C:/Users/x/AppData/Roaming")));
        assert!(p.ends_with("inkpond/inkpond.toml"));
        assert_eq!(app_dir(None), PathBuf::from("./inkpond"));
    }

    #[test]
    fn cpu_math() {
        assert_eq!(cpu_percent((0, 0, 0), (50, 100, 100)), Some(75.0));
        assert_eq!(cpu_percent((0, 0, 0), (0, 0, 0)), None);
        assert_eq!(cpu_percent((10, 10, 10), (5, 20, 20)), None);
        assert_eq!(cpu_percent((0, 0, 0), (300, 100, 100)), None);
    }

    #[test]
    fn accents() {
        let mut cfg = TaskbarConfig { mode: TaskbarMode::Off, color: Rgb::new(1, 2, 3), opacity: 128 };
        assert_eq!(accent_for(&cfg), None);
        cfg.mode = TaskbarMode::Clear;
        assert_eq!(accent_for(&cfg).unwrap().color, 0x0003_0201);
        cfg.mode = TaskbarMode::Tint;
        assert_eq!(accent_for(&cfg).unwrap(), Accent { state: 2, flags: 2, color: 0x8003_0201 });
        cfg.mode = TaskbarMode::Acrylic;
        cfg.opacity = 0;
        assert_eq!(accent_for(&cfg).unwrap().color >> 24, 1);
    }

    #[test]
    fn parent_offset() {
        assert_eq!(offset_in_parent(-1920, 0), (1920, 0));
        assert_eq!(offset_in_parent(0, 0), (0, 0));
    }
}
