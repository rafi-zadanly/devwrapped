//! `gitreel share` and `gitreel versus`: compare two years without sharing
//! any history. The shared file holds counts and shares only: no repo names,
//! commit messages, emails or dates.

use serde::{Deserialize, Serialize};

use crate::model::Wrapped;
use crate::period::Span;

/// Written into every share file, so a file from a future format is refused.
pub const FORMAT: &str = "gitreel-share/1";
const MAX_NAME: usize = 40;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stats {
    pub format: String,
    pub name: String,
    pub year: i32,
    /// `2026-q4` or `2026-11`; empty for a whole year, as in files from before.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub period: String,
    pub commits: u32,
    pub active_days: u32,
    pub longest_streak: u32,
    pub lines_added: u64,
    pub repos: u32,
    /// Share of commits between 22:00 and 04:59.
    pub night_share: f64,
    pub weekend_share: f64,
    pub peak_hour: u8,
    pub top_language: Option<String>,
    pub archetype_id: String,
    pub archetype: String,
}

impl Stats {
    pub fn new(w: &Wrapped, name: &str) -> Self {
        Self {
            format: FORMAT.into(),
            name: clean_name(name),
            year: w.year,
            period: if w.period.span == Span::Year { String::new() } else { w.period.slug() },
            commits: w.totals.commits,
            active_days: w.totals.active_days,
            longest_streak: w.calendar.longest_streak.as_ref().map_or(0, |s| s.days),
            lines_added: w.churn.total.added,
            repos: w.totals.repos_active,
            night_share: w.habits.night_share,
            weekend_share: w.habits.weekend_share,
            peak_hour: w.habits.peak_hour,
            top_language: w.languages.top.first().map(|l| l.language.clone()),
            archetype_id: w.archetype.id.into(),
            archetype: w.archetype.name.into(),
        }
    }

    /// The file comes from someone else, so names and numbers are cleaned.
    pub fn parse(json: &str) -> Result<Self, String> {
        let mut stats: Stats = serde_json::from_str(json).map_err(|e| format!("not a gitreel share file ({e})"))?;
        if stats.format != FORMAT {
            return Err(format!("share file format `{}` is not supported; update gitreel", stats.format));
        }
        stats.name = clean_name(&stats.name);
        stats.period = stats.period.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(10).collect();
        stats.night_share = stats.night_share.clamp(0.0, 1.0);
        stats.weekend_share = stats.weekend_share.clamp(0.0, 1.0);
        stats.peak_hour %= 24;
        stats.top_language = stats.top_language.map(|l| clean_name(&l)).filter(|l| !l.is_empty());
        stats.archetype = clean_name(&stats.archetype);
        Ok(stats)
    }
}

impl Stats {
    /// What the numbers cover, comparable with [`crate::Period::slug`].
    pub fn covers(&self) -> String {
        if self.period.is_empty() { self.year.to_string() } else { self.period.clone() }
    }
}

fn clean_name(name: &str) -> String {
    let one_line: String = name.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    one_line.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MAX_NAME).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// One compared number. Contests have a winner; the rest are just facts.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub label: &'static str,
    pub left: String,
    pub right: String,
    /// The two values as numbers, for the split bar. `None` for facts.
    pub amounts: Option<(f64, f64)>,
    pub winner: Option<Side>,
}

impl Row {
    fn contest(label: &'static str, left: u64, right: u64, show: impl Fn(u64) -> String) -> Self {
        let winner = match left.cmp(&right) {
            std::cmp::Ordering::Greater => Some(Side::Left),
            std::cmp::Ordering::Less => Some(Side::Right),
            std::cmp::Ordering::Equal => None,
        };
        Row { label, left: show(left), right: show(right), amounts: Some((left as f64, right as f64)), winner }
    }

    fn fact(label: &'static str, left: String, right: String) -> Self {
        Row { label, left, right, amounts: None, winner: None }
    }
}

/// Lines written only count when both sides have line counts (not `--fast`).
pub fn compare(a: &Stats, b: &Stats) -> Vec<Row> {
    let n = |v: u64| crate::text::thousands(v);
    let days = |v: u64| format!("{v} {}", if v == 1 { "day" } else { "days" });
    let pct = |s: f64| format!("{:.0}%", s * 100.0);
    let mut rows = vec![
        Row::contest("Commits", a.commits.into(), b.commits.into(), n),
        Row::contest("Active days", a.active_days.into(), b.active_days.into(), n),
        Row::contest("Longest streak", a.longest_streak.into(), b.longest_streak.into(), days),
        Row::contest("Repos", a.repos.into(), b.repos.into(), n),
    ];
    if a.lines_added > 0 && b.lines_added > 0 {
        rows.insert(2, Row::contest("Lines written", a.lines_added, b.lines_added, |v| format!("+{}", n(v))));
    }
    rows.push(Row::fact("Peak hour", format!("{:02}:00", a.peak_hour), format!("{:02}:00", b.peak_hour)));
    rows.push(Row::fact("After 10 pm", pct(a.night_share), pct(b.night_share)));
    rows.push(Row::fact("Weekends", pct(a.weekend_share), pct(b.weekend_share)));
    let lang = |s: &Stats| s.top_language.clone().unwrap_or_else(|| "—".into());
    if a.top_language.is_some() || b.top_language.is_some() {
        rows.push(Row::fact("Top language", lang(a), lang(b)));
    }
    rows
}

pub fn score(rows: &[Row]) -> (usize, usize) {
    let won = |side| rows.iter().filter(|r| r.winner == Some(side)).count();
    (won(Side::Left), won(Side::Right))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Date;
    use crate::metrics::compute;
    use crate::testing::{commit, scan};

    fn stats(name: &str, commits: u32) -> Stats {
        let d = |day: u32| Date::new(2026, 3, day as u8);
        let w = compute(&scan((1..=commits).map(|i| commit(0, d(i), 10, "work")).collect()), Date::new(2026, 12, 31));
        Stats::new(&w, name)
    }

    #[test]
    fn a_share_file_round_trips_and_holds_no_history() {
        let a = stats("Ada", 3);
        let json = serde_json::to_string(&a).unwrap();
        assert!(!json.contains("work"), "commit messages must not be shared: {json}");
        assert!(!json.contains("api"), "repo names must not be shared: {json}");
        assert_eq!(Stats::parse(&json).unwrap(), a);
    }

    #[test]
    fn a_share_file_says_which_period_it_covers() {
        let year = stats("Ada", 2);
        assert_eq!(year.covers(), "2026");
        assert!(!serde_json::to_string(&year).unwrap().contains("period"), "year files stay as before");
        let mut s = scan(vec![commit(0, Date::new(2026, 3, 2), 10, "work")]);
        s.period = crate::Period::month(2026, 3);
        let month = Stats::new(&compute(&s, Date::new(2026, 12, 31)), "Ada");
        let parsed = Stats::parse(&serde_json::to_string(&month).unwrap()).unwrap();
        assert_eq!(parsed.covers(), "2026-03");
    }

    #[test]
    fn untrusted_names_are_cleaned() {
        let mut a = stats("x", 1);
        a.name = format!("Bob\n\u{1b}[31m{}", "y".repeat(100));
        a.night_share = 7.0;
        let parsed = Stats::parse(&serde_json::to_string(&a).unwrap()).unwrap();
        assert!(!parsed.name.contains('\n') && !parsed.name.contains('\u{1b}'));
        assert_eq!(parsed.name.chars().count(), MAX_NAME);
        assert_eq!(parsed.night_share, 1.0);
        assert!(Stats::parse(r#"{"format":"other"}"#).is_err());
    }

    #[test]
    fn more_commits_wins_and_ties_have_no_winner() {
        let (a, b) = (stats("Ada", 5), stats("Bob", 3));
        let rows = compare(&a, &b);
        assert_eq!(rows[0].winner, Some(Side::Left));
        let repos = rows.iter().find(|r| r.label == "Repos").unwrap();
        assert_eq!(repos.winner, None);
        let (left, right) = score(&rows);
        assert!(left > right);
    }
}
