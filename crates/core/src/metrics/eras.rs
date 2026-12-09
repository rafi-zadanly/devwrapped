//! Eras: the year split where the language (or repo) you lived in changed.
//!
//! Each month counts the commits per language. Every way to cut the months
//! into one to four eras is tried; an era's "off-key" commits are the ones
//! not in its main language. The split with the fewest off-key commits wins,
//! but each extra era must win back [`NEW_ERA_GAIN`] of all commits, so small
//! wobbles stay one era. When the language never changes, repos get a turn.

use std::collections::BTreeMap;
use std::ops::Range;

use super::share;
use crate::date::Date;
use crate::lang;
use crate::model::{CommitRecord, Era, EraKind, EraVibe, Eras, ScanResult};
use crate::period::{Period, Span};

const MAX_ERAS: usize = 4;
const MIN_ERA_MONTHS: usize = 2;
/// An era needs this many commits with a language (or repo) to be one.
const MIN_ERA_COMMITS: u32 = 10;
/// An extra era must move at least this share of all commits into their era's main key.
const NEW_ERA_GAIN: f64 = 0.05;
/// Late-night share that makes an era "after dark".
const AFTER_DARK_SHARE: f64 = 0.4;

/// Commit counts per key, one map per month.
type MonthCounts = Vec<BTreeMap<String, u32>>;

pub(super) fn eras(commits: &[&CommitRecord], scan: &ScanResult, period: Period, as_of: Date) -> Option<Eras> {
    if period.span != Span::Year {
        return None;
    }
    let months = usize::from(as_of.month);
    let by_language = count_by_month(commits, months, |c| main_language(c).map(String::from));
    let by_repo = count_by_month(commits, months, |c| scan.repos.get(c.repo).map(|r| r.name.clone()));
    let (kind, counts, ranges) =
        [(EraKind::Language, by_language), (EraKind::Repo, by_repo)].into_iter().find_map(|(kind, counts)| {
            let ranges = best_split(&counts);
            (ranges.len() > 1).then_some((kind, counts, ranges))
        })?;

    let mut list = Vec::new();
    let mut traits = Vec::new();
    for r in &ranges {
        let in_era: Vec<&CommitRecord> =
            commits.iter().copied().filter(|c| r.contains(&usize::from(c.time.date.month - 1))).collect();
        let (name, main) = main_key(&counts[r.clone()]).expect("every era has keyed commits");
        traits.push(Traits::of(&in_era, r.len()));
        list.push(Era {
            first_month: r.start as u8 + 1,
            last_month: r.end as u8,
            name,
            share: share(main, keyed(&counts[r.clone()])),
            commits: in_era.len() as u32,
            vibe: None,
        });
    }
    assign_vibes(&mut list, &traits);
    Some(Eras { kind, list })
}

/// The programming language with the most lines in a commit.
fn main_language(c: &CommitRecord) -> Option<&'static str> {
    c.languages
        .iter()
        .filter(|(l, lines)| *lines > 0 && lang::is_programming_language(l))
        // On a tie, the name that sorts first wins, so the result does not depend on order.
        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(a.0)))
        .map(|&(l, _)| l)
}

fn count_by_month(
    commits: &[&CommitRecord],
    months: usize,
    key: impl Fn(&CommitRecord) -> Option<String>,
) -> MonthCounts {
    let mut counts = vec![BTreeMap::new(); months];
    for c in commits {
        let month = usize::from(c.time.date.month - 1);
        if let (Some(slot), Some(k)) = (counts.get_mut(month), key(c)) {
            *slot.entry(k).or_insert(0) += 1;
        }
    }
    counts
}

/// Commits with a key in these months.
fn keyed(months: &[BTreeMap<String, u32>]) -> u32 {
    months.iter().flat_map(|m| m.values()).sum()
}

/// The key with the most commits in these months, and its count. The first key wins ties.
fn main_key(months: &[BTreeMap<String, u32>]) -> Option<(String, u32)> {
    let mut total: BTreeMap<&str, u32> = BTreeMap::new();
    for (k, n) in months.iter().flatten() {
        *total.entry(k).or_insert(0) += n;
    }
    total.into_iter().fold(None, |best, (k, n)| match best {
        Some((_, b)) if b >= n => best,
        _ => Some((k.to_string(), n)),
    })
}

/// The cut of the months into eras with the fewest off-key commits, as month ranges.
/// One range or none means there is no change of eras to tell.
fn best_split(months: &MonthCounts) -> Vec<Range<usize>> {
    let penalty = f64::from(keyed(months)) * NEW_ERA_GAIN;
    let mut best: (f64, Vec<Range<usize>>) = (f64::INFINITY, Vec::new());
    // Fewer cuts come first, so on equal scores the simpler story wins.
    for cuts in cut_sets(months.len(), MAX_ERAS - 1) {
        let ranges = to_ranges(&cuts, months.len());
        let Some(off_key) = off_key(months, &ranges) else { continue };
        let score = f64::from(off_key) + penalty * (ranges.len() - 1) as f64;
        if score < best.0 {
            best = (score, ranges);
        }
    }
    best.1
}

/// Off-key commits of a split, or `None` when an era is too short, too small,
/// or has the same main key as the one before it.
fn off_key(months: &MonthCounts, ranges: &[Range<usize>]) -> Option<u32> {
    let mut total = 0;
    let mut previous: Option<String> = None;
    for r in ranges {
        let era = &months[r.clone()];
        let commits = keyed(era);
        if r.len() < MIN_ERA_MONTHS || commits < MIN_ERA_COMMITS {
            return None;
        }
        let (key, main) = main_key(era)?;
        if previous.as_ref() == Some(&key) {
            return None;
        }
        total += commits - main;
        previous = Some(key);
    }
    Some(total)
}

/// Every increasing list of up to `max_cuts` cut points between 1 and `len - 1`,
/// shortest lists first.
fn cut_sets(len: usize, max_cuts: usize) -> Vec<Vec<usize>> {
    let mut all = vec![Vec::new()];
    let mut frontier: Vec<Vec<usize>> = vec![Vec::new()];
    for _ in 0..max_cuts {
        frontier = frontier
            .iter()
            .flat_map(|cuts| {
                let from = cuts.last().map_or(1, |&c| c + 1);
                (from..len).map(move |c| [cuts.as_slice(), &[c]].concat())
            })
            .collect();
        all.extend(frontier.iter().cloned());
    }
    all
}

/// `[3, 7]` over 12 months becomes `0..3, 3..7, 7..12`.
fn to_ranges(cuts: &[usize], len: usize) -> Vec<Range<usize>> {
    let bounds: Vec<usize> = [0].into_iter().chain(cuts.iter().copied()).chain([len]).collect();
    bounds.windows(2).map(|w| w[0]..w[1]).collect()
}

/// How strongly an era shows a vibe, or `None` when it does not show it.
type Strength = fn(&Traits) -> Option<f64>;

/// What can set an era apart.
struct Traits {
    commits_per_month: f64,
    night_share: f64,
    /// Lines deleted per line written, when more went than came.
    cleanup: Option<f64>,
}

impl Traits {
    fn of(commits: &[&CommitRecord], months: usize) -> Self {
        let night = commits.iter().filter(|c| !(5..22).contains(&c.time.hour)).count() as u32;
        let added: u64 = commits.iter().map(|c| c.lines_added).sum();
        let deleted: u64 = commits.iter().map(|c| c.lines_deleted).sum();
        Self {
            commits_per_month: commits.len() as f64 / months as f64,
            night_share: share(night, commits.len() as u32),
            cleanup: (deleted > added).then(|| deleted as f64 / added.max(1) as f64),
        }
    }
}

/// Each vibe goes to the one era that shows it most, and each era gets one
/// vibe at most. The peak comes first: every split has a busiest era.
fn assign_vibes(list: &mut [Era], traits: &[Traits]) {
    let rules: [(EraVibe, Strength); 3] = [
        (EraVibe::Peak, |t| Some(t.commits_per_month)),
        (EraVibe::AfterDark, |t| (t.night_share >= AFTER_DARK_SHARE).then_some(t.night_share)),
        (EraVibe::Cleanup, |t| t.cleanup),
    ];
    for (vibe, strength) in rules {
        let strongest = traits
            .iter()
            .enumerate()
            .filter(|&(i, _)| list[i].vibe.is_none())
            .filter_map(|(i, t)| strength(t).map(|s| (i, s)))
            // The earlier era wins ties.
            .fold(None::<(usize, f64)>, |best, (i, s)| match best {
                Some((_, b)) if b >= s => best,
                _ => Some((i, s)),
            });
        if let Some((i, _)) = strongest {
            list[i].vibe = Some(vibe);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metrics::compute;
    use crate::testing::{commit, scan};

    fn in_language(repo: usize, month: u8, day: u8, language: &'static str) -> CommitRecord {
        let mut c = commit(repo, Date::new(2026, month, day), 14, "work");
        c.languages = vec![(language, 10)];
        c
    }

    /// `per_month` commits on each of the given months, all in one language.
    fn months(range: std::ops::RangeInclusive<u8>, language: &'static str, per_month: u8) -> Vec<CommitRecord> {
        range.flat_map(|m| (1..=per_month).map(move |d| in_language(0, m, d, language))).collect()
    }

    #[test]
    fn splits_where_the_language_changes() {
        let commits = [months(1..=4, "Rust", 10), months(5..=12, "Python", 10)].concat();
        let w = compute(&scan(commits), Date::new(2026, 12, 31));
        let eras = w.eras.expect("two eras");
        assert_eq!(eras.kind, EraKind::Language);
        let summary: Vec<(u8, u8, &str)> =
            eras.list.iter().map(|e| (e.first_month, e.last_month, e.name.as_str())).collect();
        assert_eq!(summary, [(1, 4, "Rust"), (5, 12, "Python")]);
        assert_eq!(eras.list[0].share, 1.0);
        assert_eq!(eras.list[0].commits, 40);
    }

    #[test]
    fn a_small_wobble_stays_one_era() {
        // Two quiet Python months are too small to be an era.
        let commits = [months(1..=5, "Rust", 10), months(6..=7, "Python", 2), months(8..=12, "Rust", 10)].concat();
        assert!(compute(&scan(commits), Date::new(2026, 12, 31)).eras.is_none());
    }

    #[test]
    fn one_language_falls_back_to_repos() {
        let mut commits = months(1..=6, "Rust", 10);
        commits.extend(months(7..=12, "Rust", 10).into_iter().map(|mut c| {
            c.repo = 1;
            c
        }));
        let eras = compute(&scan(commits), Date::new(2026, 12, 31)).eras.expect("repo eras");
        assert_eq!(eras.kind, EraKind::Repo);
        let names: Vec<&str> = eras.list.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["api", "web"]);
    }

    #[test]
    fn only_a_year_has_eras_and_only_up_to_today() {
        let commits = [months(1..=4, "Rust", 10), months(5..=12, "Python", 10)].concat();
        // On May 31 the Python era is one month old: too short.
        assert!(compute(&scan(commits.clone()), Date::new(2026, 5, 31)).eras.is_none());
        let mut s = scan(commits);
        s.period = Period::quarter(2026, 1);
        assert!(compute(&s, Date::new(2026, 12, 31)).eras.is_none());
    }

    #[test]
    fn marks_after_dark_and_the_peak() {
        let mut commits = months(1..=3, "Rust", 10);
        for c in &mut commits {
            c.time.hour = 23;
        }
        commits.extend(months(4..=12, "Go", 12));
        let eras = compute(&scan(commits), Date::new(2026, 12, 31)).eras.expect("two eras");
        let vibes: Vec<Option<EraVibe>> = eras.list.iter().map(|e| e.vibe).collect();
        assert_eq!(vibes, [Some(EraVibe::AfterDark), Some(EraVibe::Peak)]);
    }

    #[test]
    fn each_vibe_goes_to_one_era() {
        let mut commits = [months(1..=4, "Rust", 10), months(5..=8, "Go", 10), months(9..=12, "Zig", 10)].concat();
        for c in &mut commits {
            c.time.hour = 23;
        }
        let eras = compute(&scan(commits), Date::new(2026, 12, 31)).eras.expect("three eras");
        let vibes: Vec<Option<EraVibe>> = eras.list.iter().map(|e| e.vibe).collect();
        // All three are equally busy and late: the first takes the peak, the second the night.
        assert_eq!(vibes, [Some(EraVibe::Peak), Some(EraVibe::AfterDark), None]);
    }

    #[test]
    fn lists_every_cut() {
        assert_eq!(cut_sets(3, 3), vec![vec![], vec![1], vec![2], vec![1, 2]]);
        assert_eq!(cut_sets(12, 3).len(), 1 + 11 + 55 + 165);
        assert_eq!(to_ranges(&[3, 7], 12), vec![0..3, 3..7, 7..12]);
    }
}
