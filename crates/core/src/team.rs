//! `gitreel team`: everyone's year in the scanned repos, with a leaderboard
//! and a few awards. Built from a scan with [`crate::scan::ScanOptions::everyone`].

use std::collections::HashMap;

use crate::date::Date;
use crate::metrics;
use crate::model::{ScanResult, Wrapped};
use crate::text;

/// Shares (night owl, weekend, …) need this many commits to mean anything,
/// and a share below [`MIN_SHARE`] earns no award.
const MIN_COMMITS_FOR_SHARE: u32 = 10;
const MIN_SHARE: f64 = 0.1;
/// People on the leaderboard.
pub const LEADERBOARD: usize = 5;

#[derive(Debug, Clone)]
pub struct Member {
    pub name: String,
    pub commits: u32,
    pub archetype: &'static str,
}

#[derive(Debug, Clone)]
pub struct Award {
    pub title: &'static str,
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone)]
pub struct TeamYear {
    /// The whole team as one developer: calendar, habits, totals.
    pub wrapped: Wrapped,
    /// Most commits first.
    pub members: Vec<Member>,
    pub awards: Vec<Award>,
}

impl TeamYear {
    /// Replace every name, for example with initials.
    pub fn rename(&mut self, f: impl Fn(&str) -> String) {
        for m in &mut self.members {
            m.name = f(&m.name);
        }
        for a in &mut self.awards {
            a.name = f(&a.name);
        }
    }
}

/// Split an everyone-scan by author and compute each person's year.
/// Authors with the same name (after `.mailmap`) are one person. Bots and
/// coding agents are left out. `None` when nobody committed in the year.
pub fn build(mut scan: ScanResult, today: Date) -> Option<TeamYear> {
    scan.commits.retain(|c| !text::is_bot(&c.author));
    scan.previous.retain(|c| !text::is_bot(&c.author));
    let year = scan.year;

    // Group by lowercased name; show the spelling used most.
    let mut groups: HashMap<String, (HashMap<&str, u32>, ScanResult)> = HashMap::new();
    for c in scan.commits.iter().filter(|c| c.time.date.year == year) {
        let key = c.author.to_lowercase();
        let (spellings, part) = groups
            .entry(key)
            .or_insert_with(|| (HashMap::new(), ScanResult { year, repos: scan.repos.clone(), ..Default::default() }));
        *spellings.entry(c.author.as_str()).or_default() += 1;
        part.commits.push(c.clone());
    }
    if groups.is_empty() {
        return None;
    }

    let mut people: Vec<(String, Wrapped)> = groups
        .into_values()
        .map(|(spellings, part)| {
            let name = spellings.into_iter().max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(a.0))).unwrap().0;
            (name.to_string(), metrics::compute(&part, today))
        })
        .collect();
    people.sort_by(|a, b| b.1.totals.commits.cmp(&a.1.totals.commits).then_with(|| a.0.cmp(&b.0)));

    let members = people
        .iter()
        .map(|(name, w)| Member { name: name.clone(), commits: w.totals.commits, archetype: w.archetype.name })
        .collect();
    let awards = awards(&people);
    let mut wrapped = metrics::compute(&scan, today);
    wrapped.identity.emails.clear();
    Some(TeamYear { wrapped, members, awards })
}

/// The best person for each award, if anyone earned it. The first wins ties.
fn awards(people: &[(String, Wrapped)]) -> Vec<Award> {
    let pct = |s: f64| format!("{:.0}% of commits", s * 100.0);
    let mut out = Vec::new();
    let mut give = |title: &'static str, value: &dyn Fn(&Wrapped) -> Option<f64>, show: &dyn Fn(&Wrapped) -> String| {
        let best = people.iter().filter_map(|(name, w)| value(w).filter(|v| *v > 0.0).map(|v| (name, w, v))).fold(
            None::<(&String, &Wrapped, f64)>,
            |acc, x| match acc {
                Some(a) if a.2 >= x.2 => Some(a),
                _ => Some(x),
            },
        );
        if let Some((name, w, _)) = best {
            out.push(Award { title, name: name.clone(), value: show(w) });
        }
    };
    let share = |w: &Wrapped, s: f64| (w.totals.commits >= MIN_COMMITS_FOR_SHARE && s >= MIN_SHARE).then_some(s);
    let streak = |w: &Wrapped| w.calendar.longest_streak.as_ref().map_or(0, |s| s.days);
    give("Longest streak", &|w| Some(f64::from(streak(w))), &|w| format!("{} days in a row", streak(w)));
    give("Most active days", &|w| Some(f64::from(w.totals.active_days)), &|w| {
        format!("{} days with a commit", text::thousands(u64::from(w.totals.active_days)))
    });
    give("Night owl", &|w| share(w, w.habits.night_share), &|w| format!("{} after 10 pm", pct(w.habits.night_share)));
    give("Early bird", &|w| share(w, w.habits.early_share), &|w| format!("{} before 9 am", pct(w.habits.early_share)));
    give("Weekend warrior", &|w| share(w, w.habits.weekend_share), &|w| {
        format!("{} on weekends", pct(w.habits.weekend_share))
    });
    give("The cleaner", &|w| Some(w.churn.total.deleted as f64), &|w| {
        format!("{} lines deleted", text::thousands(w.churn.total.deleted))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{commit, scan};

    fn by(author: &str, day: u8, hour: u8) -> crate::model::CommitRecord {
        let mut c = commit(0, Date::new(2026, 4, day), hour, &format!("{author} {day} {hour}"));
        c.author = author.into();
        c
    }

    #[test]
    fn splits_the_year_by_author() {
        let mut commits = Vec::new();
        for day in 1..=12 {
            commits.push(by("Ada Lovelace", day, 23));
        }
        for day in 1..=3 {
            commits.push(by("ada lovelace", day + 20, 10));
            commits.push(by("Bob", day, 10));
        }
        commits.push(by("dependabot[bot]", 1, 10));
        let team = build(scan(commits), Date::new(2026, 12, 31)).unwrap();
        let names: Vec<_> = team.members.iter().map(|m| (m.name.as_str(), m.commits)).collect();
        assert_eq!(names, [("Ada Lovelace", 15), ("Bob", 3)]);
        assert_eq!(team.wrapped.totals.commits, 18);
        let owl = team.awards.iter().find(|a| a.title == "Night owl").unwrap();
        assert_eq!(owl.name, "Ada Lovelace");
        // Bob has too few commits for a share award.
        assert!(team.awards.iter().all(|a| a.title != "Early bird"));
    }

    #[test]
    fn renaming_covers_members_and_awards() {
        let mut team = build(scan(vec![by("Ada Lovelace", 1, 10)]), Date::new(2026, 12, 31)).unwrap();
        team.rename(crate::privacy::initials);
        assert_eq!(team.members[0].name, "A. L.");
        assert!(team.awards.iter().all(|a| a.name == "A. L."));
    }
}
