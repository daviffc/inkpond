//! Minimal calendar types. The platform layer supplies local time; the core only formats it.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalTime {
    pub year: i32,
    /// 1..=12
    pub month: u32,
    /// 1..=31
    pub day: u32,
    /// 0 = Sunday
    pub weekday: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

const WEEKDAYS: [&str; 7] = ["SUNDAY", "MONDAY", "TUESDAY", "WEDNESDAY", "THURSDAY", "FRIDAY", "SATURDAY"];
const MONTHS: [&str; 12] = [
    "JANUARY",
    "FEBRUARY",
    "MARCH",
    "APRIL",
    "MAY",
    "JUNE",
    "JULY",
    "AUGUST",
    "SEPTEMBER",
    "OCTOBER",
    "NOVEMBER",
    "DECEMBER",
];

impl LocalTime {
    /// Builds a calendar time from Unix seconds plus a fixed UTC offset in minutes.
    pub fn from_unix(secs: i64, offset_minutes: i32) -> Self {
        let t = secs + offset_minutes as i64 * 60;
        let days = t.div_euclid(86_400);
        let sod = t.rem_euclid(86_400);
        let (year, month, day) = civil_from_days(days);
        LocalTime {
            year,
            month,
            day,
            weekday: (days + 4).rem_euclid(7) as u32,
            hour: (sod / 3600) as u32,
            minute: (sod % 3600 / 60) as u32,
            second: (sod % 60) as u32,
        }
    }

    pub fn weekday_name(&self) -> &'static str {
        WEEKDAYS[(self.weekday % 7) as usize]
    }

    pub fn month_name(&self) -> &'static str {
        MONTHS[((self.month.clamp(1, 12)) - 1) as usize]
    }

    pub fn clock_text(&self, seconds: bool, hour12: bool) -> String {
        let h = if hour12 {
            match self.hour % 12 {
                0 => 12,
                h => h,
            }
        } else {
            self.hour
        };
        if seconds {
            format!("{h:02}:{:02}:{:02}", self.minute, self.second)
        } else {
            format!("{h:02}:{:02}", self.minute)
        }
    }

    pub fn date_text(&self) -> String {
        format!("{}  {:02} {} {}", self.weekday_name(), self.day, self.month_name(), self.year)
    }
}

/// Howard Hinnant's days-to-civil algorithm.
fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((if m <= 2 { y + 1 } else { y }) as i32, m, d)
}

/// System-wide load figures, supplied by the platform layer when available.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SysStats {
    pub cpu_percent: Option<f32>,
    pub mem_percent: Option<f32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unix_epoch() {
        let t = LocalTime::from_unix(0, 0);
        assert_eq!((t.year, t.month, t.day, t.weekday), (1970, 1, 1, 4));
        assert_eq!(t.weekday_name(), "THURSDAY");
    }

    #[test]
    fn known_date_with_offset() {
        // 2026-12-17T13:19:05Z is 10:19:05 in UTC-3.
        let t = LocalTime::from_unix(1_797_513_545, -180);
        assert_eq!((t.year, t.month, t.day), (2026, 12, 17));
        assert_eq!((t.hour, t.minute, t.second), (10, 19, 5));
        assert_eq!(t.weekday_name(), "THURSDAY");
        assert_eq!(t.month_name(), "DECEMBER");
    }

    #[test]
    fn leap_day_and_negative_time() {
        let t = LocalTime::from_unix(951_782_400, 0); // 2000-02-29
        assert_eq!((t.year, t.month, t.day), (2000, 2, 29));
        let t = LocalTime::from_unix(-1, 0);
        assert_eq!((t.year, t.month, t.day, t.hour), (1969, 12, 31, 23));
    }

    #[test]
    fn clock_formats() {
        let mut t = LocalTime::from_unix(0, 0);
        t.hour = 0;
        t.minute = 7;
        t.second = 9;
        assert_eq!(t.clock_text(false, false), "00:07");
        assert_eq!(t.clock_text(true, true), "12:07:09");
        t.hour = 15;
        assert_eq!(t.clock_text(false, true), "03:07");
        assert_eq!(t.date_text(), "THURSDAY  01 JANUARY 1970");
    }
}
