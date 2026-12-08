//! The stretch of time a reel covers: a year, a quarter or a month.

use serde::Serialize;

use crate::date::{Date, long_month_name, short_month_name};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Span {
    Year,
    Quarter,
    Month,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Period {
    pub span: Span,
    pub start: Date,
    pub end: Date,
}

impl Default for Period {
    fn default() -> Self {
        Self::year(1970)
    }
}

impl Period {
    pub fn year(year: i32) -> Self {
        Self { span: Span::Year, start: Date::first_of_year(year), end: Date::last_of_year(year) }
    }

    pub fn quarter(year: i32, quarter: u8) -> Self {
        let first = (quarter.clamp(1, 4) - 1) * 3 + 1;
        Self { span: Span::Quarter, start: Date::new(year, first, 1), end: month_end(year, first + 2) }
    }

    pub fn month(year: i32, month: u8) -> Self {
        let month = month.clamp(1, 12);
        Self { span: Span::Month, start: Date::new(year, month, 1), end: month_end(year, month) }
    }

    pub fn year_number(&self) -> i32 {
        self.start.year
    }

    pub fn contains(&self, date: Date) -> bool {
        self.start <= date && date <= self.end
    }

    pub fn days(&self) -> usize {
        self.start.days_until(self.end) as usize + 1
    }

    pub fn index(&self, date: Date) -> Option<usize> {
        self.contains(date).then(|| self.start.days_until(date) as usize)
    }

    pub fn previous(&self) -> Self {
        let before = self.start.add_days(-1);
        match self.span {
            Span::Year => Self::year(before.year),
            Span::Quarter => Self::quarter(before.year, before.quarter0() as u8 + 1),
            Span::Month => Self::month(before.year, before.month),
        }
    }

    pub fn months(&self) -> std::ops::RangeInclusive<u8> {
        self.start.month..=self.end.month
    }

    /// `2026`, `Q4 2026` or `November 2026`.
    pub fn label(&self) -> String {
        match self.span {
            Span::Year => self.start.year.to_string(),
            Span::Quarter => format!("Q{} {}", self.start.quarter0() + 1, self.start.year),
            Span::Month => format!("{} {}", long_month_name(usize::from(self.start.month - 1)), self.start.year),
        }
    }

    /// `2026`, `Q4 2026` or `Nov 2026`, for tight spots.
    pub fn short(&self) -> String {
        match self.span {
            Span::Month => format!("{} {}", short_month_name(usize::from(self.start.month - 1)), self.start.year),
            _ => self.label(),
        }
    }

    pub fn noun(&self) -> &'static str {
        match self.span {
            Span::Year => "year",
            Span::Quarter => "quarter",
            Span::Month => "month",
        }
    }

    /// `2026`, `2026-q4` or `2026-11`: file names and the `share` format.
    pub fn slug(&self) -> String {
        match self.span {
            Span::Year => self.start.year.to_string(),
            Span::Quarter => format!("{}-q{}", self.start.year, self.start.quarter0() + 1),
            Span::Month => format!("{}-{:02}", self.start.year, self.start.month),
        }
    }

    pub fn flag(&self) -> String {
        match self.span {
            Span::Year => format!("--year {}", self.start.year),
            Span::Quarter => format!("--quarter {}", self.slug().to_uppercase()),
            Span::Month => format!("--month {}", self.slug()),
        }
    }

    /// `2026-11` or `11` (in `year`).
    pub fn parse_month(text: &str, year: i32) -> Result<Self, String> {
        let text = text.trim();
        let (y, m) = match text.split_once('-') {
            Some((y, m)) => (y.parse().map_err(|_| bad_month(text))?, m),
            None => (year, text),
        };
        match m.parse::<u8>() {
            Ok(m @ 1..=12) => Ok(Self::month(y, m)),
            _ => Err(bad_month(text)),
        }
    }

    /// `2026-Q4`, `Q4` or `4` (in `year`).
    pub fn parse_quarter(text: &str, year: i32) -> Result<Self, String> {
        let lower = text.trim().to_lowercase();
        let (y, q) = match lower.split_once('-') {
            Some((y, q)) => (y.parse().map_err(|_| bad_quarter(text))?, q),
            None => (year, lower.as_str()),
        };
        match q.trim_start_matches('q').parse::<u8>() {
            Ok(q @ 1..=4) => Ok(Self::quarter(y, q)),
            _ => Err(bad_quarter(text)),
        }
    }
}

fn month_end(year: i32, month: u8) -> Date {
    if month == 12 { Date::last_of_year(year) } else { Date::new(year, month + 1, 1).add_days(-1) }
}

fn bad_month(text: &str) -> String {
    format!("`{text}` is not a month; use 2026-11 or 11")
}

fn bad_quarter(text: &str) -> String {
    format!("`{text}` is not a quarter; use 2026-Q4 or Q4")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn periods_know_their_days() {
        assert_eq!(Period::year(2024).days(), 366);
        assert_eq!(Period::month(2024, 2).days(), 29);
        assert_eq!(Period::month(2026, 12).end, Date::new(2026, 12, 31));
        assert_eq!(Period::quarter(2026, 4).days(), 92);
        assert_eq!(Period::month(2026, 3).index(Date::new(2026, 3, 31)), Some(30));
        assert_eq!(Period::month(2026, 3).index(Date::new(2026, 4, 1)), None);
    }

    #[test]
    fn the_previous_period_crosses_years() {
        assert_eq!(Period::month(2026, 1).previous(), Period::month(2025, 12));
        assert_eq!(Period::quarter(2026, 1).previous(), Period::quarter(2025, 4));
        assert_eq!(Period::year(2026).previous(), Period::year(2025));
    }

    #[test]
    fn names_and_parsing() {
        let q = Period::parse_quarter("2026-Q4", 2000).unwrap();
        assert_eq!((q.label(), q.slug(), q.flag()), ("Q4 2026".into(), "2026-q4".into(), "--quarter 2026-Q4".into()));
        assert_eq!(Period::parse_quarter("q2", 2026).unwrap(), Period::quarter(2026, 2));
        let m = Period::parse_month("2026-11", 2000).unwrap();
        assert_eq!((m.label(), m.short(), m.slug()), ("November 2026".into(), "Nov 2026".into(), "2026-11".into()));
        assert_eq!(Period::parse_month("3", 2026).unwrap(), Period::month(2026, 3));
        assert!(Period::parse_month("13", 2026).is_err());
        assert!(Period::parse_quarter("Q5", 2026).is_err());
        assert_eq!(Period::quarter(2026, 3).months(), 7..=9);
    }
}
