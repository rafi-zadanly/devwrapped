//! Minimal civil-date arithmetic.
//!
//! Commits carry a UNIX timestamp and the author's UTC offset. All metrics are
//! computed in the author's local time at commit time, so we only need to
//! shift by the offset and split into days. A full time-zone library is not
//! needed for that.

use std::fmt;

use serde::{Serialize, Serializer};

const SECONDS_PER_DAY: i64 = 86_400;

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const LONG_MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Full English name of a 0-based month, such as `January`.
pub fn long_month_name(month0: usize) -> &'static str {
    LONG_MONTHS[month0 % 12]
}

/// Three-letter name of a 0-based month, such as `Jan`.
pub fn short_month_name(month0: usize) -> &'static str {
    MONTHS[month0 % 12]
}

/// A calendar date (proleptic Gregorian).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

impl Date {
    pub fn new(year: i32, month: u8, day: u8) -> Self {
        Self { year, month, day }
    }

    /// Days since 1970-01-01. Algorithm from Howard Hinnant's `days_from_civil`.
    pub fn days_since_epoch(self) -> i64 {
        let y = i64::from(self.year) - i64::from(self.month <= 2);
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let m = i64::from(self.month);
        let mp = (m + 9) % 12;
        let doy = (153 * mp + 2) / 5 + i64::from(self.day) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    /// Inverse of [`Date::days_since_epoch`] (Hinnant's `civil_from_days`).
    pub fn from_days_since_epoch(days: i64) -> Self {
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
        let month = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
        let year = (yoe + era * 400 + i64::from(month <= 2)) as i32;
        Self { year, month, day }
    }

    pub fn first_of_year(year: i32) -> Self {
        Self::new(year, 1, 1)
    }

    pub fn last_of_year(year: i32) -> Self {
        Self::new(year, 12, 31)
    }

    pub fn is_leap_year(year: i32) -> bool {
        (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
    }

    pub fn days_in_year(year: i32) -> usize {
        if Self::is_leap_year(year) { 366 } else { 365 }
    }

    /// Zero-based day of the year.
    pub fn ordinal0(self) -> usize {
        (self.days_since_epoch() - Self::first_of_year(self.year).days_since_epoch()) as usize
    }

    /// Weekday with Monday = 0 … Sunday = 6.
    pub fn weekday(self) -> Weekday {
        // 1970-01-01 was a Thursday (index 3).
        Weekday::from_index((self.days_since_epoch() + 3).rem_euclid(7) as usize)
    }

    pub fn add_days(self, days: i64) -> Self {
        Self::from_days_since_epoch(self.days_since_epoch() + days)
    }

    pub fn days_until(self, other: Self) -> i64 {
        other.days_since_epoch() - self.days_since_epoch()
    }

    /// Quarter of the year, 0-based.
    pub fn quarter0(self) -> usize {
        usize::from((self.month - 1) / 3)
    }

    pub fn month_name(self) -> &'static str {
        MONTHS[usize::from(self.month - 1)]
    }

    /// Short human form such as `Mar 14`.
    pub fn short(self) -> String {
        format!("{} {}", self.month_name(), self.day)
    }

    /// The current date in UTC, which is precise enough for "is the year over yet".
    pub fn today_utc() -> Self {
        let secs =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        Self::from_days_since_epoch(secs.div_euclid(SECONDS_PER_DAY))
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl Serialize for Date {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl Weekday {
    pub const ALL: [Weekday; 7] = [
        Weekday::Monday,
        Weekday::Tuesday,
        Weekday::Wednesday,
        Weekday::Thursday,
        Weekday::Friday,
        Weekday::Saturday,
        Weekday::Sunday,
    ];

    pub fn from_index(i: usize) -> Self {
        Self::ALL[i % 7]
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            Weekday::Monday => "Monday",
            Weekday::Tuesday => "Tuesday",
            Weekday::Wednesday => "Wednesday",
            Weekday::Thursday => "Thursday",
            Weekday::Friday => "Friday",
            Weekday::Saturday => "Saturday",
            Weekday::Sunday => "Sunday",
        }
    }

    pub fn short(self) -> &'static str {
        &self.name()[..3]
    }

    pub fn is_weekend(self) -> bool {
        matches!(self, Weekday::Saturday | Weekday::Sunday)
    }
}

/// A moment in the author's local time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    pub date: Date,
    pub hour: u8,
    pub minute: u8,
}

impl LocalTime {
    /// Convert a UNIX timestamp plus the UTC offset recorded in the commit.
    pub fn from_timestamp(seconds: i64, offset_seconds: i32) -> Self {
        let local = seconds + i64::from(offset_seconds);
        let days = local.div_euclid(SECONDS_PER_DAY);
        let secs_of_day = local.rem_euclid(SECONDS_PER_DAY);
        Self {
            date: Date::from_days_since_epoch(days),
            hour: (secs_of_day / 3600) as u8,
            minute: ((secs_of_day % 3600) / 60) as u8,
        }
    }

    /// `02:13`
    pub fn clock(self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_epoch_days() {
        for days in -800_000..800_000 {
            if days % 997 != 0 {
                continue;
            }
            let d = Date::from_days_since_epoch(days);
            assert_eq!(d.days_since_epoch(), days, "{d}");
        }
    }

    #[test]
    fn known_dates() {
        assert_eq!(Date::new(1970, 1, 1).days_since_epoch(), 0);
        assert_eq!(Date::new(2000, 3, 1).days_since_epoch(), 11_017);
        assert_eq!(Date::new(2026, 12, 7).weekday(), Weekday::Monday);
        assert_eq!(Date::new(2024, 12, 31).ordinal0(), 365);
        assert_eq!(Date::days_in_year(2024), 366);
        assert_eq!(Date::days_in_year(2026), 365);
    }

    #[test]
    fn local_time_uses_commit_offset() {
        // 2026-01-01T00:30:00Z is still 2025-12-31 in New York (-05:00)
        // and already 07:30 in Jakarta (+07:00).
        let ts = Date::new(2026, 1, 1).days_since_epoch() * SECONDS_PER_DAY + 30 * 60;
        let ny = LocalTime::from_timestamp(ts, -5 * 3600);
        assert_eq!(ny.date, Date::new(2025, 12, 31));
        assert_eq!(ny.hour, 19);
        let jkt = LocalTime::from_timestamp(ts, 7 * 3600);
        assert_eq!(jkt.date, Date::new(2026, 1, 1));
        assert_eq!(jkt.clock(), "07:30");
    }
}
