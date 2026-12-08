//! A made-up developer, for `gitreel demo`, the README and tests.
//!
//! The data goes through the real metrics pipeline, so demo cards look
//! exactly like real ones. Every slide has enough data to show.

use crate::date::Date;
use crate::model::{CommitRecord, Identity, RepoInfo, ScanResult};

/// Small deterministic PRNG (xorshift64*), so the demo is identical on every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    fn chance(&mut self, p: f64) -> bool {
        (self.next() % 10_000) as f64 / 10_000.0 < p
    }
    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len() as u64) as usize]
    }
}

struct DemoRepo {
    name: &'static str,
    /// Languages with a weight for how many lines a commit adds.
    languages: &'static [(&'static str, u64)],
    /// Files commits touch; the first one is touched most.
    files: &'static [&'static str],
}

const REPOS: &[DemoRepo] = &[
    DemoRepo {
        name: "checkout-api",
        languages: &[("TypeScript", 70), ("SQL", 10), ("Docker", 2)],
        files: &["src/cart/cart.service.ts", "src/orders/orders.ts", "migrations/schema.sql"],
    },
    DemoRepo {
        name: "gitreel",
        languages: &[("Rust", 90), ("Shell", 4)],
        files: &["src/slides.rs", "src/scan.rs", "README.md"],
    },
    DemoRepo { name: "dotfiles", languages: &[("Shell", 40), ("Lua", 30), ("Nix", 10)], files: &["nvim/init.lua"] },
    DemoRepo {
        name: "design-system",
        languages: &[("TypeScript", 50), ("CSS", 40)],
        files: &["src/Button.tsx", "src/tokens.css"],
    },
    DemoRepo { name: "ml-playground", languages: &[("Python", 85)], files: &["train.py", "notebooks/explore.py"] },
    DemoRepo { name: "mobile-app", languages: &[("Kotlin", 50), ("Swift", 40)], files: &["app/Home.kt"] },
];

const SUBJECTS: &[&str] = &[
    "feat: add cart summary",
    "refactor: split payment service",
    "fix: flaky checkout test",
    "fix: cart total rounding",
    "feat: cache product queries",
    "feat(api): pagination for orders",
    "chore: tidy up deploy script",
    "feat: dashboard skeleton",
    "feat: dashboard charts",
    "feat: dashboard dark mode",
    "fix: dashboard tooltip",
    "refactor: remove legacy cart code",
    "improve error messages",
    "migrate to new router",
    "docs: webhooks guide",
    "tune retry backoff",
    "fix typo",
    "fix fix fix",
    "parser handles emoji",
    "perf: faster startup",
    "feat: dashboard filters",
    "feat: export as csv",
    "chore: bump deps and fix lint",
    "style: cleanup unused styles",
    "wip: checkout flow",
    "Revert \"feat: cache product queries\"",
];

const NIGHT_SUBJECTS: &[&str] = &[
    "please work",
    "WHY",
    "fix again",
    "ok this time for real",
    "final final v2",
    "it works?? dont touch",
    "PLEASE BUILD!!!",
];

const JAKARTA: i32 = 7 * 3600;
const TOKYO: i32 = 9 * 3600;

/// Builds commits with increasing ids.
struct Builder {
    next_id: u64,
    commits: Vec<CommitRecord>,
}

impl Builder {
    #[allow(clippy::too_many_arguments)]
    fn push(&mut self, repo: usize, date: Date, hour: u8, minute: u8, offset: i32, subject: &str) -> &mut CommitRecord {
        self.next_id += 1;
        let local = date.days_since_epoch() * 86_400 + i64::from(hour) * 3600 + i64::from(minute) * 60;
        let record =
            CommitRecord::new(format!("{:040x}", self.next_id), repo, local - i64::from(offset), offset, subject);
        self.commits.push(record);
        self.commits.last_mut().expect("just pushed")
    }
}

/// A believable, slightly chaotic year.
pub fn sample_scan(year: i32) -> ScanResult {
    let mut rng = Rng(0x00C0_FFEE_D00D_2026 ^ year as u64);
    let repos: Vec<RepoInfo> =
        REPOS.iter().map(|r| RepoInfo { name: r.name.into(), path: r.name.into(), shallow: false }).collect();
    let mut b = Builder { next_id: 0, commits: Vec::new() };

    let first = Date::first_of_year(year);
    for day in 0..Date::days_in_year(year) as i64 {
        let date = first.add_days(day);
        let quarter = date.quarter0();
        // A 26-day spring streak, a three-week August break, busier weekdays.
        let in_streak = (95..121).contains(&day);
        let on_break = date.month == 8 && (3..=24).contains(&date.day);
        let p = if in_streak {
            1.0
        } else if on_break {
            0.0
        } else if date.weekday().is_weekend() {
            0.35
        } else {
            0.7
        };
        if !rng.chance(p) {
            continue;
        }
        // A trip to Tokyo in May.
        let offset = if date.month == 5 && (10..=17).contains(&date.day) { TOKYO } else { JAKARTA };
        let count = 1 + rng.below(if in_streak { 6 } else { 5 });
        for _ in 0..count {
            // ml-playground starts in October and takes over Q4.
            let repo = match quarter {
                0 => *rng.pick(&[0, 0, 1, 3, 2, 5, 5]),
                1 | 2 => *rng.pick(&[0, 0, 0, 1, 1, 3, 2]),
                _ if date.month >= 10 && date.day >= 2 || date.month >= 11 => *rng.pick(&[0, 1, 1, 4, 4, 2]),
                _ => *rng.pick(&[0, 1, 1, 2]),
            };
            let late = rng.chance(0.42);
            let hour = if late {
                *rng.pick(&[22u8, 22, 23, 23, 23, 0, 0, 1, 1, 2, 3])
            } else {
                *rng.pick(&[9u8, 10, 10, 11, 13, 14, 14, 15, 16, 17, 19, 20])
            };
            let subject = if late && rng.chance(0.25) { *rng.pick(NIGHT_SUBJECTS) } else { *rng.pick(SUBJECTS) };
            let info = &REPOS[repo];
            let (lang, weight) = *rng.pick(info.languages);
            let added = rng.below(weight * 3) + 3;
            // Q3 is the big cleanup quarter.
            let deleted = if quarter == 2 { added + rng.below(weight * 2) } else { rng.below(added) };
            let file = if rng.chance(0.6) { info.files[0] } else { *rng.pick(info.files) };
            let co_author = (repo == 0 && rng.chance(0.15)).then(|| *rng.pick(&["Ayu Lestari", "Sam Rivera"]));
            let minute = rng.below(60) as u8;

            let c = b.push(repo, date, hour, minute, offset, subject);
            c.lines_added = added;
            c.lines_deleted = deleted;
            c.languages = vec![(lang, added)];
            c.files = vec![file.to_string()];
            c.co_authors = co_author.map(|n| vec![n.to_string()]).unwrap_or_default();
        }
    }

    add_story_moments(&mut b, year);

    ScanResult {
        period: crate::period::Period::year(year),
        repos,
        commits: b.commits,
        previous: previous_year(year - 1),
        releases: 14,
        teammates: vec![("Ayu Lestari".into(), 212), ("Sam Rivera".into(), 140), ("Mika Tanaka".into(), 61)],
        identity: Identity { name: Some("Demo Dev".into()), emails: vec!["demo@example.com".into()] },
        warnings: vec![],
    }
}

/// Hand-placed commits that make the highlight slides tell a story.
fn add_story_moments(b: &mut Builder, year: i32) {
    let d = |m, day| Date::new(year, m, day);

    // Two projects born this year.
    for (repo, date, subject) in [(1, d(1, 12), "initial commit"), (4, d(10, 2), "init: notebook experiments")] {
        let c = b.push(repo, date, 21, 4, JAKARTA, subject);
        c.is_root = true;
        c.lines_added = 120;
        c.files = vec!["README.md".into()];
    }

    // The Big Bang and the Purge.
    let c = b.push(1, d(2, 20), 23, 41, JAKARTA, "feat: render engine with four themes");
    c.lines_added = 4_820;
    c.lines_deleted = 37;
    c.languages = vec![("Rust", 4_820)];
    c.files = vec!["src/slides.rs".into()];
    let c = b.push(0, d(7, 9), 16, 12, JAKARTA, "refactor: remove legacy cart");
    c.lines_added = 210;
    c.lines_deleted = 3_904;
    c.languages = vec![("TypeScript", 210)];
    c.files = vec!["src/cart/cart.service.ts".into()];

    // Rapid fire: nine commits in under an hour before a deadline.
    for i in 0..9u8 {
        b.push(0, d(11, 20), 22, i * 6, JAKARTA, "fix: release blocker");
    }

    // Holidays and the commit everyone remembers.
    b.push(2, d(1, 1), 10, 30, JAKARTA, "nvim: new year, new config");
    b.push(1, d(12, 25), 20, 15, JAKARTA, "docs: holiday polish");
    let c = b.push(0, d(3, 14), 3, 47, JAKARTA, "PLEASE WORK!!! fix fix fix");
    c.lines_added = 1;
    c.lines_deleted = 1;
    c.languages = vec![("TypeScript", 1)];
}

/// A quieter year before, for the comparison.
fn previous_year(year: i32) -> Vec<CommitRecord> {
    let mut rng = Rng(0x0BAD_C0DE ^ year as u64);
    let mut b = Builder { next_id: 1 << 40, commits: Vec::new() };
    let first = Date::first_of_year(year);
    for day in 0..Date::days_in_year(year) as i64 {
        let date = first.add_days(day);
        if (150..162).contains(&day) || rng.chance(0.45) {
            for _ in 0..1 + rng.below(3) {
                b.push(0, date, 14, 0, JAKARTA, "work");
            }
        }
    }
    b.commits
}
