//! Explainable archetypes. No model, just thresholds anyone can check.
//!
//! Each rule measures one value against a threshold. Rules that pass get a
//! strength of `value / threshold`; the strongest rule names the user and the
//! runner-up becomes the extra fact. Thresholds are first guesses and are
//! listed in `docs/METRICS.md` so they can be tuned with real data.

use crate::model::{Archetype, Wrapped};

struct Rule {
    id: &'static str,
    name: &'static str,
    tagline: &'static str,
    /// Returns `(value, threshold, reason)` or `None` when the rule cannot apply.
    measure: fn(&Wrapped) -> Option<(f64, f64, String)>,
}

fn pct(x: f64) -> String {
    format!("{:.0}%", x * 100.0)
}

const MIN_COMMITS: u32 = 10;

const RULES: &[Rule] = &[
    Rule {
        id: "night-shipper",
        name: "The Night Shipper",
        tagline: "Ships when the world sleeps.",
        measure: |w| {
            let s = w.habits.night_share;
            Some((s, 0.35, format!("{} of your commits landed after 10 p.m.", pct(s))))
        },
    },
    Rule {
        id: "early-bird",
        name: "The Early Bird",
        tagline: "Pushes before the coffee is ready.",
        measure: |w| {
            let s = w.habits.early_share;
            Some((s, 0.30, format!("{} of your commits happened between 5 and 9 a.m.", pct(s))))
        },
    },
    Rule {
        id: "refactor-monk",
        name: "The Refactor Monk",
        tagline: "Finds peace in deleting code.",
        measure: |w| {
            let c = &w.churn.total;
            (c.added >= 500).then(|| {
                let r = w.churn.delete_ratio;
                (r, 0.80, format!("You deleted {} lines for every 100 you wrote.", (r * 100.0).round()))
            })
        },
    },
    Rule {
        id: "weekend-warrior",
        name: "The Weekend Warrior",
        tagline: "Saturdays are for shipping.",
        measure: |w| {
            let s = w.habits.weekend_share;
            Some((s, 0.30, format!("{} of your commits happened on weekends.", pct(s))))
        },
    },
    Rule {
        id: "streak-machine",
        name: "The Streak Machine",
        tagline: "Never breaks the chain.",
        measure: |w| {
            let days = w.calendar.longest_streak.as_ref()?.days;
            Some((f64::from(days), 21.0, format!("You committed {days} days in a row.")))
        },
    },
    Rule {
        id: "fix-whisperer",
        name: "The Fix Whisperer",
        tagline: "Bugs fear this keyboard.",
        measure: |w| {
            let s = w.words.fix_share;
            Some((s, 0.30, format!("{} of your commits were fixes.", pct(s))))
        },
    },
    Rule {
        id: "polyglot",
        name: "The Polyglot",
        tagline: "Fluent in whatever the repo speaks.",
        measure: |w| {
            let n = w.languages.top.iter().filter(|l| l.share >= 0.05).count();
            Some((n as f64, 5.0, format!("You wrote real code in {n} languages.")))
        },
    },
    Rule {
        id: "repo-hopper",
        name: "The Repo Hopper",
        tagline: "One repo is never enough.",
        measure: |w| {
            let n = w.totals.repos_active;
            Some((f64::from(n), 8.0, format!("You committed to {n} different repos.")))
        },
    },
    Rule {
        id: "founder",
        name: "The Founder",
        tagline: "Every idea gets a git init.",
        measure: |w| {
            let n = w.shipping.new_projects;
            Some((f64::from(n), 5.0, format!("You started {n} new projects from the first commit.")))
        },
    },
    Rule {
        id: "release-captain",
        name: "The Release Captain",
        tagline: "Tags it, ships it, repeats.",
        measure: |w| {
            let n = w.shipping.releases;
            Some((f64::from(n), 10.0, format!("You tagged {n} releases on your own commits.")))
        },
    },
    Rule {
        id: "marathoner",
        name: "The Marathoner",
        tagline: "Shows up. Every. Single. Day.",
        measure: |w| {
            let n = w.totals.active_days;
            Some((f64::from(n), 200.0, format!("You committed on {n} different days.")))
        },
    },
    Rule {
        id: "nine-to-fiver",
        name: "The Nine-to-Fiver",
        tagline: "Clocks in, ships, clocks out.",
        measure: |w| {
            let s = w.habits.office_share;
            // Weighted down: being reasonable is less of a story.
            Some((s * 0.9, 0.75, format!("{} of your commits happened on weekdays, 9 to 6.", pct(s))))
        },
    },
];

/// Used when no rule passes or there is too little data.
pub fn fallback() -> Archetype {
    Archetype {
        id: "steady-builder",
        name: "The Steady Builder",
        tagline: "Brick by brick, commit by commit.",
        reason: "Your year had no extremes, just steady progress.".into(),
        extra_fact: None,
    }
}

/// Pick the archetype with the strongest passing rule.
pub fn pick(w: &Wrapped) -> Archetype {
    if w.totals.commits < MIN_COMMITS {
        return fallback();
    }
    let mut passing: Vec<(f64, &Rule, String)> = RULES
        .iter()
        .filter_map(|rule| {
            let (value, threshold, reason) = (rule.measure)(w)?;
            (value >= threshold).then(|| (value / threshold, rule, reason))
        })
        .collect();
    passing.sort_by(|a, b| b.0.total_cmp(&a.0));

    let mut iter = passing.into_iter();
    let Some((_, rule, reason)) = iter.next() else {
        let mut a = fallback();
        a.extra_fact = w.calendar.busiest_day.as_ref().map(|d| format!("Your biggest day had {} commits.", d.commits));
        return a;
    };
    let extra_fact = iter
        .next()
        .map(|(_, _, r)| r)
        .or_else(|| w.calendar.busiest_day.as_ref().map(|d| format!("Your biggest day had {} commits.", d.commits)));
    Archetype { id: rule.id, name: rule.name, tagline: rule.tagline, reason, extra_fact }
}

/// All archetype ids and names, for docs and `--help` output.
pub fn catalog() -> Vec<(&'static str, &'static str, &'static str)> {
    RULES
        .iter()
        .map(|r| (r.id, r.name, r.tagline))
        .chain(std::iter::once({
            let f = fallback();
            (f.id, f.name, f.tagline)
        }))
        .collect()
}
