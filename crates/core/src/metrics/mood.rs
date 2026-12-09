//! Mood: how the commit messages felt over the period, as a weather report.
//!
//! Every message gets a score from [`text::mood_score`]. The scores are
//! averaged per week (per day for a month), over the point and its two
//! neighbors, so one odd commit does not make a storm.

use super::moment;
use crate::date::Date;
use crate::model::{CommitRecord, Forecast, Mood, MoodPoint, ScanResult};
use crate::period::{Period, Span};
use crate::text;

/// Commits whose message says something, needed for a mood at all.
const MIN_SCORED_COMMITS: u32 = 10;
/// Points with commits, needed for an arc.
const MIN_POINTS: usize = 4;
/// Share of points on one side of zero that makes the forecast sunny or stormy.
const FORECAST_SHARE: f64 = 0.6;

pub(super) fn mood(commits: &[&CommitRecord], scan: &ScanResult, period: Period, as_of: Date) -> Option<Mood> {
    let bucket_days = if period.span == Span::Month { 1 } else { 7 };
    let points = period.start.days_until(as_of) as usize / bucket_days + 1;

    // Each commit with its point and score; `commits` is in time order.
    let scored: Vec<(usize, i32, &CommitRecord)> = commits
        .iter()
        .filter_map(|c| period.index(c.time.date).map(|day| (day / bucket_days, *c)))
        .filter(|(point, _)| *point < points)
        .map(|(point, c)| (point, text::mood_score(&c.subject), c))
        .collect();
    let wins = scored.iter().filter(|(_, s, _)| *s > 0).count() as u32;
    let struggles = scored.iter().filter(|(_, s, _)| *s < 0).count() as u32;

    let mut sums = vec![0i32; points];
    let mut counts = vec![0u32; points];
    for (point, score, _) in &scored {
        sums[*point] += score;
        counts[*point] += 1;
    }
    let active = counts.iter().filter(|&&n| n > 0).count();
    if wins + struggles < MIN_SCORED_COMMITS || active < MIN_POINTS {
        return None;
    }

    let arc: Vec<Option<f64>> = (0..points)
        .map(|p| {
            (counts[p] > 0).then(|| {
                let window = p.saturating_sub(1)..=(p + 1).min(points - 1);
                let sum: i32 = sums[window.clone()].iter().sum();
                let n: u32 = counts[window].iter().sum();
                f64::from(sum) / f64::from(n)
            })
        })
        .collect();

    let point = |p: usize, value: f64| {
        let start = period.start.add_days((p * bucket_days) as i64);
        let end = start.add_days(bucket_days as i64 - 1).min(period.end);
        // The message that sounds most like the point: the lowest score for a
        // low, the highest for a high, and only when it leans the same way.
        let in_point = scored.iter().filter(|(q, s, _)| *q == p && s.signum() == value.signum() as i32);
        let quote = if value < 0.0 { in_point.min_by_key(|(_, s, _)| *s) } else { in_point.max_by_key(|(_, s, _)| *s) };
        MoodPoint {
            bucket: p,
            value,
            start: Some(start),
            end: Some(end),
            commit: quote.map(|(_, _, c)| moment(c, scan)),
        }
    };
    let low = extreme(&arc, |v, best| v < best).filter(|&(_, v)| v < 0.0).map(|(p, v)| point(p, v));
    let high = extreme(&arc, |v, best| v > best).filter(|&(_, v)| v > 0.0).map(|(p, v)| point(p, v));

    Some(Mood { bucket_days: bucket_days as u32, forecast: forecast(&arc), arc, wins, struggles, low, high })
}

/// The first point whose value beats every other one.
fn extreme(arc: &[Option<f64>], beats: impl Fn(f64, f64) -> bool) -> Option<(usize, f64)> {
    arc.iter().enumerate().filter_map(|(p, v)| v.map(|v| (p, v))).fold(None, |best, (p, v)| match best {
        Some((_, b)) if !beats(v, b) => best,
        _ => Some((p, v)),
    })
}

fn forecast(arc: &[Option<f64>]) -> Forecast {
    let values: Vec<f64> = arc.iter().flatten().copied().collect();
    let share = |keep: fn(f64) -> bool| values.iter().filter(|&&v| keep(v)).count() as f64 / values.len() as f64;
    if share(|v| v > 0.0) >= FORECAST_SHARE {
        Forecast::Sunny
    } else if share(|v| v < 0.0) >= FORECAST_SHARE {
        Forecast::Stormy
    } else {
        Forecast::Mixed
    }
}

#[cfg(test)]
mod tests {
    use crate::date::Date;
    use crate::metrics::compute;
    use crate::model::Forecast;
    use crate::testing::{commit, scan};

    /// One commit a week, on Mondays from Jan 5, with the given subjects.
    fn weekly(subjects: &[&str]) -> Vec<crate::model::CommitRecord> {
        let first = Date::new(2026, 1, 5);
        subjects.iter().enumerate().map(|(i, s)| commit(0, first.add_days(7 * i as i64), 10, s)).collect()
    }

    #[test]
    fn finds_the_low_and_the_high() {
        let mut subjects = vec!["feat: login"; 6];
        subjects.extend(["fix: crash", "fix fix fix", "why is this broken", "fix: flaky test"]);
        subjects.extend(["feat: export", "feat: finally shipped", "feat: polish", "docs: notes"]);
        let mood = compute(&scan(weekly(&subjects)), Date::new(2026, 12, 31)).mood.expect("a mood");
        assert_eq!((mood.wins, mood.struggles), (9, 4));
        assert_eq!(mood.bucket_days, 7);
        assert_eq!(mood.arc.len(), 53);

        let low = mood.low.expect("a low");
        assert_eq!(low.start, Some(Date::new(2026, 2, 19)));
        assert_eq!(low.end, Some(Date::new(2026, 2, 25)));
        assert_eq!(low.commit.map(|c| c.subject), Some("fix fix fix".to_string()));
        let high = mood.high.expect("a high");
        assert_eq!(high.commit.map(|c| c.subject), Some("feat: finally shipped".to_string()));
        assert_eq!(mood.forecast, Forecast::Sunny);
    }

    #[test]
    fn mostly_struggles_is_stormy() {
        let subjects = ["fix: bug"; 8].into_iter().chain(["feat: one win"; 2]).collect::<Vec<_>>();
        let mood = compute(&scan(weekly(&subjects)), Date::new(2026, 12, 31)).mood.expect("a mood");
        assert_eq!(mood.forecast, Forecast::Stormy);
    }

    #[test]
    fn quiet_messages_have_no_mood() {
        let subjects = ["update readme"; 20];
        assert!(compute(&scan(weekly(&subjects)), Date::new(2026, 12, 31)).mood.is_none());
    }

    #[test]
    fn a_month_has_a_point_per_day_up_to_today() {
        let mut s = scan((1..=12).map(|d| commit(0, Date::new(2026, 11, d), 10, "feat: thing")).collect());
        s.period = crate::Period::month(2026, 11);
        let mood = compute(&s, Date::new(2026, 11, 20)).mood.expect("a mood");
        assert_eq!((mood.bucket_days, mood.arc.len()), (1, 20));
        assert!(mood.low.is_none(), "no dip below zero");
    }
}
