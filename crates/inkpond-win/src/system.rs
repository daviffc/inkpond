//! Clock, load and power queries.

use crate::support::cpu_percent;
use inkpond_core::pacing::EnvState;
use inkpond_core::time::{LocalTime, SysStats};
use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::GetSystemTimes;
use windows_sys::Win32::UI::Shell::{
    QUERY_USER_NOTIFICATION_STATE, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
    SHQueryUserNotificationState,
};

pub fn local_time() -> LocalTime {
    let mut st: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut st) };
    LocalTime {
        year: st.wYear as i32,
        month: st.wMonth as u32,
        day: st.wDay as u32,
        weekday: st.wDayOfWeek as u32,
        hour: st.wHour as u32,
        minute: st.wMinute as u32,
        second: st.wSecond as u32,
    }
}

fn ft(f: FILETIME) -> u64 {
    ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
}

fn system_times() -> Option<(u64, u64, u64)> {
    let (mut idle, mut kernel, mut user): (FILETIME, FILETIME, FILETIME) =
        unsafe { (std::mem::zeroed(), std::mem::zeroed(), std::mem::zeroed()) };
    let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
    (ok != 0).then(|| (ft(idle), ft(kernel), ft(user)))
}

pub struct StatsSampler {
    prev: Option<(u64, u64, u64)>,
    last: SysStats,
}

impl StatsSampler {
    pub fn new() -> Self {
        StatsSampler { prev: system_times(), last: SysStats::default() }
    }

    pub fn sample(&mut self) -> SysStats {
        let now = system_times();
        let cpu = match (self.prev, now) {
            (Some(p), Some(n)) => cpu_percent(p, n),
            _ => None,
        };
        self.prev = now;
        let mut mem: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        mem.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        let mem_ok = unsafe { GlobalMemoryStatusEx(&mut mem) } != 0;
        self.last = SysStats {
            cpu_percent: cpu.or(self.last.cpu_percent),
            mem_percent: mem_ok.then_some(mem.dwMemoryLoad as f32),
        };
        self.last
    }

    pub fn last(&self) -> SysStats {
        self.last
    }
}

pub fn env_state() -> EnvState {
    let mut quns: QUERY_USER_NOTIFICATION_STATE = 0;
    let hr = unsafe { SHQueryUserNotificationState(&mut quns) };
    let fullscreen = hr >= 0 && matches!(quns, QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE);
    let mut power: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    let on_battery = unsafe { GetSystemPowerStatus(&mut power) } != 0 && power.ACLineStatus == 0;
    EnvState { fullscreen_app: fullscreen, on_battery, locked: false }
}
