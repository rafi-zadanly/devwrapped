//! Story extras: month by month, big moments, shipping and fun facts.
//!
//! Each function takes the period's commits sorted by time. Thresholds keep
//! weak signals off the cards; they are listed in `docs/METRICS.md`.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use super::share;
use crate::date::Date;
use crate::model::*;
use crate::text;

/// A break shorter than this is just a weekend or a trip, not a story.
const MIN_BREAK_DAYS: u32 = 14;
/// A diff smaller than this is not a "big" moment.
const MIN_BIG_COMMIT_LINES: u64 = 200;
/// A file needs this many commits to be the one you could not leave alone.
const MIN_HOT_FILE_COMMITS: u32 = 10;
/// Conventional commit types are shown only when this share of commits uses them.
const MIN_CONVENTIONAL_SHARE: f64 = 0.3;
/// Commits inside one hour needed for a rapid-fire fact.
const MIN_RAPID_FIRE: u32 = 5;

/// Files that change with every dependency bump or release, not with real work.
/// They never count as the file you couldn't leave alone.
const HOUSEKEEPING_FILES: &[&str] = &[
    "package.json",
    "Cargo.toml",
    "pyproject.toml",
    "requirements.txt",
    "go.mod",
    "composer.json",
    "Gemfile",
    "pubspec.yaml",
    "build.gradle",
    "pom.xml",
    "README.md",
    "CHANGELOG.md",
    ".gitignore",
];

/// Named days worth a mention, as (month, day, name).
const SPECIAL_DAYS: &[(u8, u8, &str)] = &[
    (1, 1, "New Year's Day"),
    (2, 14, "Valentine's Day"),
    (4, 1, "April Fools' Day"),
    (10, 31, "Halloween"),
    (12, 25, "Christmas Day"),
    (12, 31, "New Year's Eve"),
];

pub(super) fn rhythm(commits: &[&CommitRecord], days: &[u32], first: Date) -> Rhythm {
    let mut by_month = [0u32; 12];
    for c in commits {
        by_month[usize::from(c.time.date.month - 1)] += 1;
    }
    let best_month = by_month
        .iter()
        .enumerate()
        .filter(|&(_, &n)| n > 0)
        .fold(None::<(usize, u32)>, |best, (i, &n)| match best {
            Some((_, b)) if b >= n => best,
            _ => Some((i, n)),
        })
        .map(|(i, _)| i);

    Rhythm { by_month, best_month, comeback: comeback(days, first) }
}

/// The longest gap between two active days, if it is long enough to be a story.
fn comeback(days: &[u32], first: Date) -> Option<Comeback> {
    let active: Vec<usize> = days.iter().enumerate().filter(|&(_, &n)| n > 0).map(|(i, _)| i).collect();
    let (before, after) = active
        .windows(2)
        .map(|w| (w[0], w[1]))
        // The first longest gap wins ties.
        .fold(None::<(usize, usize)>, |best, (a, b)| match best {
            Some((x, y)) if y - x >= b - a => best,
            _ => Some((a, b)),
        })?;
    let days_off = (after - before - 1) as u32;
    if days_off < MIN_BREAK_DAYS {
        return None;
    }
    let week_end = (after + 7).min(days.len());
    Some(Comeback {
        days_off,
        last_before: Some(first.add_days(before as i64)),
        back_on: Some(first.add_days(after as i64)),
        commits_first_week: days[after..week_end].iter().sum(),
    })
}

pub(super) fn moments(commits: &[&CommitRecord], scan: &ScanResult) -> Moments {
    let big = |c: &CommitRecord| BigCommit {
        added: c.lines_added,
        deleted: c.lines_deleted,
        subject: Some(c.subject.trim().to_string()),
        repo: scan.repos.get(c.repo).map(|r| r.name.clone()),
        date: Some(c.time.date),
    };
    // `max_by_key` keeps the last maximum; commits are sorted by time, so ties go to the later one.
    let bang = commits.iter().filter(|c| c.lines_added >= MIN_BIG_COMMIT_LINES).max_by_key(|c| c.lines_added);
    let purge = commits
        .iter()
        .filter(|c| c.lines_deleted >= MIN_BIG_COMMIT_LINES)
        .filter(|c| bang.is_none_or(|b| b.id != c.id))
        .max_by_key(|c| c.lines_deleted);

    let mut touches: HashMap<(usize, &str), u32> = HashMap::new();
    for c in commits {
        for path in c.files.iter().filter(|p| !is_housekeeping(p)) {
            *touches.entry((c.repo, path.as_str())).or_default() += 1;
        }
    }
    let hot_file = touches
        .into_iter()
        .filter(|&(_, n)| n >= MIN_HOT_FILE_COMMITS)
        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.1.cmp(a.0.1)))
        .map(|((repo, path), commits)| HotFile {
            path: path.to_string(),
            repo: scan.repos.get(repo).map(|r| r.name.clone()),
            commits,
        });

    Moments { big_bang: bang.map(|c| big(c)), purge: purge.map(|c| big(c)), hot_file }
}

fn is_housekeeping(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    HOUSEKEEPING_FILES.iter().any(|f| f.eq_ignore_ascii_case(name))
}

pub(super) fn shipping(commits: &[&CommitRecord], scan: &ScanResult) -> Shipping {
    let mut new_project_names: Vec<String> = commits
        .iter()
        .filter(|c| c.is_root)
        .filter_map(|c| scan.repos.get(c.repo).map(|r| r.name.clone()))
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    new_project_names.sort();

    let mut counts: BTreeMap<&'static str, u32> = BTreeMap::new();
    for c in commits {
        if let Some(kind) = text::conventional_type(&c.subject) {
            *counts.entry(canonical_type(&kind)).or_default() += 1;
        }
    }
    let total = commits.len() as u32;
    let typed: u32 = counts.values().sum();
    let types = if share(typed, total) >= MIN_CONVENTIONAL_SHARE {
        let mut v: Vec<TypeShare> = counts
            .into_iter()
            .map(|(kind, n)| TypeShare { kind: kind.to_string(), commits: n, share: share(n, typed) })
            .collect();
        v.sort_by(|a, b| b.commits.cmp(&a.commits).then_with(|| a.kind.cmp(&b.kind)));
        v
    } else {
        Vec::new()
    };

    Shipping { new_projects: new_project_names.len() as u32, new_project_names, releases: scan.releases, types }
}

/// Fold spelling variants of conventional commit types together.
fn canonical_type(kind: &str) -> &'static str {
    match kind {
        "feat" | "feature" => "feat",
        "fix" | "hotfix" => "fix",
        "docs" | "doc" => "docs",
        "test" | "tests" => "test",
        "refactor" => "refactor",
        "chore" | "deps" | "release" | "build" | "ci" => "chore",
        "perf" => "perf",
        "style" => "style",
        "revert" => "revert",
        "wip" => "wip",
        _ => "other",
    }
}

pub(super) fn fun_facts(commits: &[&CommitRecord]) -> FunFacts {
    FunFacts {
        rapid_fire: rapid_fire(commits),
        time_zones: time_zones(commits),
        reverts: commits.iter().filter(|c| text::is_revert(&c.subject)).count() as u32,
        wips: commits.iter().filter(|c| text::is_wip(&c.subject)).count() as u32,
        special_days: SPECIAL_DAYS
            .iter()
            .filter(|(m, d, _)| commits.iter().any(|c| c.time.date.month == *m && c.time.date.day == *d))
            .map(|(_, _, name)| *name)
            .collect(),
    }
}

/// Daylight saving moves a place's offset by an hour, so offsets an hour apart count as one zone.
fn time_zones(commits: &[&CommitRecord]) -> u32 {
    let offsets: BTreeSet<i32> = commits.iter().map(|c| c.offset).collect();
    let mut zones = 0;
    let mut previous: Option<i32> = None;
    for offset in offsets {
        if previous.is_none_or(|p| offset - p > 3600) {
            zones += 1;
        }
        previous = Some(offset);
    }
    zones
}

/// Most commits inside any 60-minute window.
fn rapid_fire(commits: &[&CommitRecord]) -> Option<RapidFire> {
    let mut sorted: Vec<&CommitRecord> = commits.to_vec();
    sorted.sort_by_key(|c| c.timestamp);
    let mut best: Option<(usize, u32)> = None; // (window start, size)
    let mut start = 0;
    for end in 0..sorted.len() {
        while sorted[end].timestamp - sorted[start].timestamp >= 3600 {
            start += 1;
        }
        let size = (end - start + 1) as u32;
        if best.is_none_or(|(_, b)| size > b) {
            best = Some((start, size));
        }
    }
    let (start, size) = best.filter(|&(_, n)| n >= MIN_RAPID_FIRE)?;
    let first = sorted[start];
    Some(RapidFire { commits: size, date: Some(first.time.date), clock: first.time.clock() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metrics::compute;
    use crate::testing::{commit, scan};

    fn d(m: u8, day: u8) -> Date {
        Date::new(2026, m, day)
    }

    #[test]
    fn finds_best_month_and_comeback() {
        let mut commits = vec![commit(0, d(1, 5), 10, "a"), commit(0, d(1, 6), 10, "b")];
        // 30 days off, then 3 commits in the first week back.
        for day in [6, 7, 9] {
            commits.push(commit(0, d(2, day), 10, "back"));
        }
        commits.push(commit(0, d(3, 1), 10, "c"));
        let w = compute(&scan(commits), d(12, 31));
        assert_eq!(w.rhythm.best_month, Some(1), "February has the most commits");
        let cb = w.rhythm.comeback.unwrap();
        assert_eq!((cb.days_off, cb.back_on, cb.commits_first_week), (30, Some(d(2, 6)), 3));
    }

    #[test]
    fn short_breaks_are_not_comebacks() {
        let w = compute(&scan(vec![commit(0, d(1, 1), 10, "a"), commit(0, d(1, 10), 10, "b")]), d(12, 31));
        assert!(w.rhythm.comeback.is_none());
    }

    #[test]
    fn finds_big_moments_and_hot_file() {
        let mut commits: Vec<CommitRecord> = (1..=12).map(|day| commit(0, d(3, day), 10, "tweak")).collect();
        for c in &mut commits {
            c.files.push("apps/web/package.json".into());
        }
        commits[2].lines_added = 900;
        commits[5].lines_deleted = 700;
        let w = compute(&scan(commits), d(12, 31));
        assert_eq!(w.moments.big_bang.unwrap().added, 900);
        assert_eq!(w.moments.purge.unwrap().deleted, 700);
        let hot = w.moments.hot_file.unwrap();
        assert_eq!((hot.path.as_str(), hot.commits), ("src/lib.rs", 12), "package.json is housekeeping");
    }

    #[test]
    fn shipping_counts_projects_and_types() {
        let mut first = commit(2, d(4, 1), 10, "feat: initial app");
        first.is_root = true;
        let commits = vec![
            first,
            commit(2, d(4, 2), 10, "feat(ui): login"),
            commit(2, d(4, 3), 10, "fix: crash"),
            commit(2, d(4, 4), 10, "Feature: search"),
            commit(2, d(4, 5), 10, "plain message"),
        ];
        let mut s = scan(commits);
        s.releases = 2;
        let w = compute(&s, d(12, 31));
        assert_eq!(w.shipping.new_project_names, vec!["old"]);
        assert_eq!(w.shipping.releases, 2);
        let feat = &w.shipping.types[0];
        assert_eq!((feat.kind.as_str(), feat.commits), ("feat", 3));
    }

    #[test]
    fn fun_facts() {
        let mut commits: Vec<CommitRecord> = (0..6).map(|i| commit(0, d(12, 25), 22, &format!("wip {i}"))).collect();
        for (i, c) in commits.iter_mut().enumerate() {
            c.timestamp += i as i64 * 300; // six commits in 25 minutes
        }
        commits.push(commit(0, d(1, 1), 9, "Revert \"oops\""));
        let mut tokyo = commit(0, d(5, 5), 9, "from Tokyo");
        tokyo.offset = 9 * 3600;
        commits.push(tokyo);
        let mut summer_at_home = commit(0, d(7, 1), 9, "summer time");
        summer_at_home.offset = 3600;
        commits.push(summer_at_home);
        let w = compute(&scan(commits), d(12, 31));
        assert_eq!(w.fun.rapid_fire.as_ref().map(|r| r.commits), Some(6));
        assert_eq!((w.fun.time_zones, w.fun.reverts, w.fun.wips), (2, 1, 6));
        assert_eq!(w.fun.special_days, vec!["New Year's Day", "Christmas Day"]);
    }
}
