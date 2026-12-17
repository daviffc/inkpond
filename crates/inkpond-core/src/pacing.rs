//! Decides how fast to animate given what the user is doing. Pure logic so it can be tested.

use crate::config::PowerConfig;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EnvState {
    /// A fullscreen app, game or presentation owns the screen.
    pub fullscreen_app: bool,
    pub on_battery: bool,
    /// Workstation locked or display off.
    pub locked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunMode {
    Active { fps: u32 },
    Paused,
}

impl RunMode {
    pub fn frame_interval_ms(self) -> Option<u32> {
        match self {
            RunMode::Active { fps } if fps > 0 => Some(1000 / fps),
            _ => None,
        }
    }
}

pub fn decide(power: &PowerConfig, fps: u32, env: &EnvState) -> RunMode {
    if env.locked || (power.pause_on_fullscreen && env.fullscreen_app) {
        return RunMode::Paused;
    }
    let fps = if env.on_battery { power.battery_fps.min(fps) } else { fps };
    if fps == 0 { RunMode::Paused } else { RunMode::Active { fps } }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn power(pause: bool, battery_fps: u32) -> PowerConfig {
        PowerConfig { pause_on_fullscreen: pause, battery_fps }
    }

    #[test]
    fn normal_desktop_runs_at_cap() {
        assert_eq!(decide(&power(true, 10), 24, &EnvState::default()), RunMode::Active { fps: 24 });
    }

    #[test]
    fn fullscreen_pauses_only_when_enabled() {
        let env = EnvState { fullscreen_app: true, ..Default::default() };
        assert_eq!(decide(&power(true, 10), 24, &env), RunMode::Paused);
        assert_eq!(decide(&power(false, 10), 24, &env), RunMode::Active { fps: 24 });
    }

    #[test]
    fn locked_always_pauses() {
        let env = EnvState { locked: true, ..Default::default() };
        assert_eq!(decide(&power(false, 60), 24, &env), RunMode::Paused);
    }

    #[test]
    fn battery_throttles_and_never_speeds_up() {
        let env = EnvState { on_battery: true, ..Default::default() };
        assert_eq!(decide(&power(true, 10), 24, &env), RunMode::Active { fps: 10 });
        assert_eq!(decide(&power(true, 60), 24, &env), RunMode::Active { fps: 24 });
        assert_eq!(decide(&power(true, 0), 24, &env), RunMode::Paused);
    }

    #[test]
    fn intervals() {
        assert_eq!(RunMode::Active { fps: 24 }.frame_interval_ms(), Some(41));
        assert_eq!(RunMode::Paused.frame_interval_ms(), None);
    }
}
