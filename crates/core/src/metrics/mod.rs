//! Turn scanned commits into the year in review.
//!
//! Everything here is pure: same input, same output. The exact rules are
//! documented in `docs/METRICS.md`; keep both in sync.
//!
//! This file holds the core numbers (totals, words, calendar, habits, churn,
//! repos, languages, people). The story extras live in [`highlights`],
//! [`eras`] and [`mood`].

mod eras;
mod highlights;
mod mood;

use std::collections::{HashMap, HashSet};

use crate::archetype;
use crate::date::{Date, Weekday};
use crate::lang;
use crate::model::*;
use crate::period::{Period, Span};
use crate::text;

/// Compute the review. `today` decides how much of the period has passed.
pub fn compute(scan: &ScanResult, today: Date) -> Wrapped {
    let period = scan.period;
    let as_of = if period.contains(today) { today } else { period.end };
    let days_elapsed = (period.start.days_until(as_of) + 1).max(1) as u32;

    let mut commits: Vec<&CommitRecord> = scan.commits.iter().filter(|c| period.contains(c.time.date)).collect();
    commits.sort_by_key(|c| (c.time.date, c.time.hour, c.time.minute));

    let calendar = calendar(&commits, period);
    let active_days = calendar.days.iter().filter(|&&n| n > 0).count() as u32;
    let total = commits.len() as u32;
    let repos = repos(&commits, scan, as_of);

    let totals = Totals {
        commits: total,
        active_days,
        days_elapsed,
        per_day: f64::from(total) / f64::from(days_elapsed),
        per_active_day: if active_days == 0 { 0.0 } else { f64::from(total) / f64::from(active_days) },
        repos_active: repos.all.len() as u32,
        repos_scanned: scan.repos.len() as u32,
    };

    let words = words(&commits, scan);
    let habits = habits(&commits, scan);
    let churn = churn(&commits);
    let languages = languages(&commits);
    let collaborators = collaborators(&commits, scan);
    let mut rhythm = highlights::rhythm(&commits, &calendar.days, period.start);
    if period.span == Span::Month {
        rhythm.best_month = None;
    }

    let mut wrapped = Wrapped {
        year: period.year_number(),
        period,
        as_of,
        identity: scan.identity.clone(),
        totals,
        words,
        calendar,
        habits,
        churn,
        repos,
        languages,
        collaborators,
        rhythm,
        moments: highlights::moments(&commits, scan),
        first_commit: commits.first().map(|c| moment(c, scan)),
        last_commit: commits.last().filter(|_| commits.len() > 1).map(|c| moment(c, scan)),
        shipping: highlights::shipping(&commits, scan),
        fun: highlights::fun_facts(&commits),
        eras: eras::eras(&commits, scan, period, as_of),
        mood: mood::mood(&commits, scan, period, as_of),
        previous: last_year(scan),
        archetype: archetype::fallback(),
        warnings: scan.warnings.clone(),
        redacted: false,
    };
    wrapped.archetype = archetype::pick(&wrapped);
    wrapped
}

/// The period before, compared on what needs no line counts.
fn last_year(scan: &ScanResult) -> Option<LastYear> {
    let period = scan.period.previous();
    // A demo scan keeps last month in `commits`; a real one moves it to `previous`.
    let before: Vec<&CommitRecord> =
        scan.previous.iter().chain(&scan.commits).filter(|c| period.contains(c.time.date)).collect();
    let days = daily_counts(before.iter().copied(), period);
    let commits: u32 = days.iter().sum();
    let repos = before.iter().map(|c| c.repo);
    (commits > 0).then(|| LastYear {
        year: period.year_number(),
        label: period.short(),
        commits,
        active_days: days.iter().filter(|&&n| n > 0).count() as u32,
        longest_streak: longest_run(&days).map_or(0, |(_, len)| len as u32),
        repos: repos.collect::<HashSet<_>>().len() as u32,
    })
}

fn moment(c: &CommitRecord, scan: &ScanResult) -> CommitMoment {
    CommitMoment {
        subject: c.subject.trim().to_string(),
        repo: scan.repos.get(c.repo).map(|r| r.name.clone()),
        date: Some(c.time.date),
        clock: c.time.clock(),
        weekday: c.time.date.weekday(),
    }
}

fn share(part: u32, whole: u32) -> f64 {
    if whole == 0 { 0.0 } else { f64::from(part) / f64::from(whole) }
}

fn daily_counts<'a>(commits: impl IntoIterator<Item = &'a CommitRecord>, period: Period) -> Vec<u32> {
    let mut days = vec![0u32; period.days()];
    for i in commits.into_iter().filter_map(|c| period.index(c.time.date)) {
        days[i] += 1;
    }
    days
}

/// Longest run of non-zero days as `(start index, length)`. The first wins ties.
fn longest_run(days: &[u32]) -> Option<(usize, usize)> {
    let mut best: Option<(usize, usize)> = None;
    let mut run_start = 0;
    for (i, &n) in days.iter().enumerate() {
        if n == 0 {
            run_start = i + 1;
            continue;
        }
        let len = i + 1 - run_start;
        if best.is_none_or(|(_, b)| len > b) {
            best = Some((run_start, len));
        }
    }
    best
}

fn calendar(commits: &[&CommitRecord], period: Period) -> Calendar {
    let first = period.start;
    let days = daily_counts(commits.iter().copied(), period);

    let longest_streak = longest_run(&days).map(|(start, len)| Streak {
        days: len as u32,
        start: Some(first.add_days(start as i64)),
        end: Some(first.add_days((start + len - 1) as i64)),
    });

    let busiest_day = days
        .iter()
        .enumerate()
        .filter(|&(_, &n)| n > 0)
        // first maximum wins, so ties go to the earlier day
        .fold(None::<(usize, u32)>, |acc, (i, &n)| match acc {
            Some((_, m)) if m >= n => acc,
            _ => Some((i, n)),
        })
        .map(|(i, n)| {
            let date = first.add_days(i as i64);
            BusiestDay { date: Some(date), weekday: date.weekday(), commits: n }
        });

    Calendar { days, first_weekday: first.weekday().index(), longest_streak, busiest_day }
}

fn words(commits: &[&CommitRecord], scan: &ScanResult) -> Words {
    let mut counts: HashMap<String, u32> = HashMap::new();
    let mut fix_commits = 0;
    for c in commits {
        for w in text::meaningful_words(&c.subject) {
            *counts.entry(w).or_default() += 1;
        }
        if text::is_fix(&c.subject) {
            fix_commits += 1;
        }
    }
    let mut top: Vec<WordCount> = counts.into_iter().map(|(word, count)| WordCount { word, count }).collect();
    top.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.word.cmp(&b.word)));
    top.truncate(10);

    // Highest score wins; among equals the later commit wins, since the
    // end of a bad night is usually the most desperate part of it.
    // `commits` is sorted by time, so a stable sort keeps later ones last.
    let mut scored: Vec<(u32, &CommitRecord)> = commits
        .iter()
        .map(|c| (text::desperation_score(&c.subject, c.time.hour), *c))
        .filter(|(score, _)| *score >= 4)
        .collect();
    scored.sort_by_key(|(score, _)| *score);
    let mut candidates: Vec<CommitMoment> = Vec::new();
    for (_, c) in scored.iter().rev() {
        let subject = c.subject.trim();
        if candidates.len() == 5 {
            break;
        }
        if !candidates.iter().any(|m| m.subject.eq_ignore_ascii_case(subject)) {
            candidates.push(moment(c, scan));
        }
    }
    let desperate = candidates.first().cloned();

    Words {
        favorite: top.first().cloned(),
        top,
        fix_commits,
        fix_share: share(fix_commits, commits.len() as u32),
        desperate,
        desperate_candidates: candidates,
    }
}

fn habits(commits: &[&CommitRecord], scan: &ScanResult) -> Habits {
    let mut by_hour = [0u32; 24];
    let mut by_weekday = [0u32; 7];
    let (mut night, mut early, mut weekend, mut office) = (0, 0, 0, 0);
    for c in commits {
        let h = c.time.hour;
        let wd = c.time.date.weekday();
        by_hour[usize::from(h)] += 1;
        by_weekday[wd.index()] += 1;
        if !(5..22).contains(&h) {
            night += 1;
        }
        if (5..9).contains(&h) {
            early += 1;
        }
        if wd.is_weekend() {
            weekend += 1;
        } else if (9..18).contains(&h) {
            office += 1;
        }
    }
    let total = commits.len() as u32;
    let peak_hour = argmax(&by_hour) as u8;
    let peak_weekday = Weekday::from_index(argmax(&by_weekday));

    // "Latest" means deepest into the night: 22:00 is early, 04:59 is the latest.
    let night_depth = |c: &CommitRecord| -> Option<u32> {
        let minutes = u32::from(c.time.hour) * 60 + u32::from(c.time.minute);
        match c.time.hour {
            22 | 23 => Some(minutes - 22 * 60),
            0..=4 => Some(minutes + 120),
            _ => None,
        }
    };
    let latest_night = commits
        .iter()
        .filter_map(|c| night_depth(c).map(|d| (d, *c)))
        .max_by_key(|(d, _)| *d)
        .map(|(_, c)| moment(c, scan));

    Habits {
        by_hour,
        by_weekday,
        peak_hour,
        peak_weekday,
        night_share: share(night, total),
        early_share: share(early, total),
        weekend_share: share(weekend, total),
        office_share: share(office, total),
        latest_night,
    }
}

/// Index of the first maximum.
fn argmax(values: &[u32]) -> usize {
    values.iter().enumerate().fold((0, 0), |(bi, bv), (i, &v)| if v > bv { (i, v) } else { (bi, bv) }).0
}

fn churn(commits: &[&CommitRecord]) -> Churn {
    let mut by_quarter = [LineCounts::default(); 4];
    for c in commits {
        let q = &mut by_quarter[c.time.date.quarter0()];
        q.added += c.lines_added;
        q.deleted += c.lines_deleted;
    }
    let total = by_quarter.iter().fold(LineCounts::default(), |acc, q| LineCounts {
        added: acc.added + q.added,
        deleted: acc.deleted + q.deleted,
    });
    let ratio = |l: &LineCounts| if l.added == 0 { 0.0 } else { l.deleted as f64 / l.added as f64 };
    let cleanup_quarter = by_quarter
        .iter()
        .enumerate()
        .filter(|(_, q)| q.added + q.deleted > 0)
        .max_by(|(_, a), (_, b)| {
            // A quarter with only deletions is the ultimate cleanup.
            let key = |q: &LineCounts| if q.added == 0 { f64::INFINITY } else { ratio(q) };
            key(a).total_cmp(&key(b))
        })
        .map(|(i, _)| i);
    Churn { total, by_quarter, delete_ratio: ratio(&total), cleanup_quarter }
}

fn repos(commits: &[&CommitRecord], scan: &ScanResult, as_of: Date) -> Repos {
    let mut stats: HashMap<usize, (u32, Date, Date)> = HashMap::new();
    for c in commits {
        let d = c.time.date;
        let e = stats.entry(c.repo).or_insert((0, d, d));
        e.0 += 1;
        e.1 = e.1.min(d);
        e.2 = e.2.max(d);
    }
    let total = commits.len() as u32;
    let mut all: Vec<RepoStat> = stats
        .into_iter()
        .map(|(repo, (n, first, last))| RepoStat {
            name: scan.repos.get(repo).map_or_else(|| format!("repo {repo}"), |r| r.name.clone()),
            commits: n,
            share: share(n, total),
            first: Some(first),
            last: Some(last),
        })
        .collect();
    all.sort_by(|a, b| b.commits.cmp(&a.commits).then_with(|| a.name.cmp(&b.name)));

    let favorite = all.first().cloned();
    let abandoned = all
        .iter()
        .skip(1)
        .filter(|r| r.commits >= 5)
        .filter(|r| r.last.is_some_and(|last| last.days_until(as_of) >= 60))
        .max_by(|a, b| a.commits.cmp(&b.commits).then_with(|| b.last.cmp(&a.last)))
        .cloned();

    Repos { favorite, abandoned, all }
}

fn languages(commits: &[&CommitRecord]) -> Languages {
    let mut overall: HashMap<&'static str, u64> = HashMap::new();
    let mut quarters: [HashMap<&'static str, u64>; 4] = Default::default();
    for c in commits {
        for &(lang_name, lines) in &c.languages {
            if !lang::is_programming_language(lang_name) {
                continue;
            }
            *overall.entry(lang_name).or_default() += lines;
            *quarters[c.time.date.quarter0()].entry(lang_name).or_default() += lines;
        }
    }
    fn ranked(map: &HashMap<&'static str, u64>, limit: usize) -> Vec<LanguageShare> {
        let total: u64 = map.values().sum();
        let mut v: Vec<LanguageShare> = map
            .iter()
            .filter(|&(_, &lines)| lines > 0)
            .map(|(&l, &lines)| LanguageShare {
                language: l.to_string(),
                share: lines as f64 / total.max(1) as f64,
                lines,
            })
            .collect();
        v.sort_by(|a, b| b.lines.cmp(&a.lines).then_with(|| a.language.cmp(&b.language)));
        v.truncate(limit);
        v
    }
    Languages { top: ranked(&overall, 6), by_quarter: quarters.each_ref().map(|q| ranked(q, 3)) }
}

fn collaborators(commits: &[&CommitRecord], scan: &ScanResult) -> Collaborators {
    let own_name = scan.identity.name.as_deref().map(str::to_lowercase);
    let not_me = |n: &str| own_name.as_deref() != Some(n.to_lowercase().as_str()) && !text::is_bot(n);

    let mut counts: HashMap<String, u32> = HashMap::new();
    for c in commits {
        for name in &c.co_authors {
            if not_me(name) {
                *counts.entry(name.clone()).or_default() += 1;
            }
        }
    }
    let rank = |mut v: Vec<Person>| {
        v.sort_by(|a, b| b.commits.cmp(&a.commits).then_with(|| a.name.cmp(&b.name)));
        v.truncate(5);
        v
    };
    let co_authors = rank(counts.into_iter().map(|(name, commits)| Person { name, commits }).collect());
    let teammates = rank(
        scan.teammates
            .iter()
            .filter(|(n, _)| not_me(n))
            .map(|(name, commits)| Person { name: name.clone(), commits: *commits })
            .collect(),
    );
    Collaborators { co_authors, teammates }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{commit, scan};

    #[test]
    fn computes_streak_and_totals() {
        let d = |m, day| Date::new(2026, m, day);
        let s = scan(vec![
            commit(0, d(1, 1), 10, "feat: dashboard"),
            commit(0, d(1, 2), 10, "dashboard charts"),
            commit(0, d(1, 3), 23, "fix fix fix"),
            commit(1, d(1, 3), 2, "WHY!!!"),
            commit(1, d(2, 10), 14, "dashboard polish"),
            commit(0, d(2, 11), 14, "add cache"),
        ]);
        let w = compute(&s, d(12, 31));
        assert_eq!(w.totals.commits, 6);
        assert_eq!(w.totals.active_days, 5);
        assert_eq!(w.totals.repos_active, 2);
        let streak = w.calendar.longest_streak.unwrap();
        assert_eq!((streak.days, streak.start, streak.end), (3, Some(d(1, 1)), Some(d(1, 3))));
        assert_eq!(w.words.favorite.unwrap().word, "dashboard");
        assert_eq!(w.words.fix_commits, 1);
        assert_eq!(w.words.desperate.unwrap().subject, "WHY!!!");
        assert_eq!(w.habits.latest_night.unwrap().clock, "02:07");
        assert_eq!(w.repos.favorite.unwrap().name, "api");
        assert_eq!(w.first_commit.unwrap().subject, "feat: dashboard");
        assert_eq!(w.last_commit.unwrap().subject, "add cache");
    }

    #[test]
    fn a_single_commit_has_no_separate_last_commit() {
        let w = compute(&scan(vec![commit(0, Date::new(2026, 3, 1), 10, "init")]), Date::new(2026, 12, 31));
        assert!(w.first_commit.is_some());
        assert!(w.last_commit.is_none());
    }

    #[test]
    fn ignores_commits_outside_the_year() {
        let s = scan(vec![commit(0, Date::new(2025, 12, 31), 23, "late")]);
        let w = compute(&s, Date::new(2026, 6, 1));
        assert_eq!(w.totals.commits, 0);
        assert!(w.calendar.longest_streak.is_none());
        assert_eq!(w.totals.days_elapsed, 152);
    }

    #[test]
    fn a_month_counts_its_own_days_and_compares_with_the_month_before() {
        let mut s = scan(vec![
            commit(0, Date::new(2026, 10, 31), 9, "october"),
            commit(0, Date::new(2026, 11, 1), 9, "first"),
            commit(0, Date::new(2026, 11, 2), 9, "second"),
            commit(0, Date::new(2026, 12, 1), 9, "december"),
        ]);
        s.period = Period::month(2026, 11);
        let w = compute(&s, Date::new(2026, 12, 8));
        assert_eq!(w.totals.commits, 2);
        assert_eq!(w.calendar.days.len(), 30);
        assert_eq!(w.totals.days_elapsed, 30);
        assert_eq!(w.calendar.longest_streak.as_ref().map(|s| s.days), Some(2));
        assert_eq!(w.previous.as_ref().map(|p| (p.label.as_str(), p.commits)), Some(("Oct 2026", 1)));
        assert_eq!(w.rhythm.best_month, None);
    }

    #[test]
    fn finds_abandoned_repo() {
        let mut commits = vec![];
        for day in 1..=20 {
            commits.push(commit(0, Date::new(2026, 3, day), 10, "work"));
        }
        for day in 1..=6 {
            commits.push(commit(2, Date::new(2026, 1, day), 10, "side project"));
        }
        let w = compute(&scan(commits), Date::new(2026, 12, 31));
        let abandoned = w.repos.abandoned.unwrap();
        assert_eq!(abandoned.name, "old");
        assert_eq!(abandoned.last, Some(Date::new(2026, 1, 6)));
    }
}
