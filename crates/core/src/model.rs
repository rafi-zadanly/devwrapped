//! Data types shared by the scanner, the metrics and the renderers.

use serde::Serialize;

use crate::date::{Date, LocalTime, Weekday};
use crate::period::Period;

/// One commit by the user, reduced to what the metrics need.
#[derive(Debug, Clone)]
pub struct CommitRecord {
    /// Hex object id. Used to deduplicate forks and duplicate clones.
    pub id: String,
    /// Index into the scanned repo list.
    pub repo: usize,
    /// Author time in the author's own UTC offset.
    pub time: LocalTime,
    /// Author time as seconds since the UNIX epoch.
    pub timestamp: i64,
    /// The author's UTC offset in seconds.
    pub offset: i32,
    /// First line of the message.
    pub subject: String,
    /// Names from `Co-authored-by:` trailers.
    pub co_authors: Vec<String>,
    pub lines_added: u64,
    pub lines_deleted: u64,
    /// Lines added per language, for the language journey.
    pub languages: Vec<(&'static str, u64)>,
    /// Paths changed (excluded files left out). Empty when diffs are skipped.
    pub files: Vec<String>,
    /// A root commit: the first commit of a repo.
    pub is_root: bool,
    /// Author name after `.mailmap`, for `gitreel team`.
    pub author: String,
}

impl CommitRecord {
    /// A record with only the identifying fields set; the rest is empty.
    pub fn new(id: impl Into<String>, repo: usize, timestamp: i64, offset: i32, subject: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            repo,
            time: LocalTime::from_timestamp(timestamp, offset),
            timestamp,
            offset,
            subject: subject.into(),
            co_authors: Vec::new(),
            lines_added: 0,
            lines_deleted: 0,
            languages: Vec::new(),
            files: Vec::new(),
            is_root: false,
            author: String::new(),
        }
    }
}

/// A repo that was scanned.
#[derive(Debug, Clone, Serialize)]
pub struct RepoInfo {
    pub name: String,
    #[serde(skip)]
    pub path: std::path::PathBuf,
    pub shallow: bool,
}

/// Everything the scanner learned, before metrics are computed.
#[derive(Debug, Clone, Default)]
pub struct ScanResult {
    pub period: Period,
    pub repos: Vec<RepoInfo>,
    pub commits: Vec<CommitRecord>,
    /// The user's commits in the period before, without line counts, for the comparison.
    pub previous: Vec<CommitRecord>,
    /// Tags pointing at one of the user's commits of the year.
    pub releases: u32,
    /// Commit counts of other people in repos the user committed to, by name.
    pub teammates: Vec<(String, u32)>,
    pub identity: Identity,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Identity {
    pub name: Option<String>,
    pub emails: Vec<String>,
}

/// The finished year in review. Every field can be traced back to git data
/// through the rules in `docs/METRICS.md`.
#[derive(Debug, Clone, Serialize)]
pub struct Wrapped {
    pub year: i32,
    pub period: Period,
    /// Last day counted: the period's end, or today while it is still running.
    pub as_of: Date,
    pub identity: Identity,
    pub totals: Totals,
    pub words: Words,
    pub calendar: Calendar,
    pub habits: Habits,
    pub churn: Churn,
    pub repos: Repos,
    pub languages: Languages,
    pub collaborators: Collaborators,
    pub rhythm: Rhythm,
    pub moments: Moments,
    /// The first commit of the year, which opens the story.
    pub first_commit: Option<CommitMoment>,
    /// The last commit counted: Dec 31's, or the latest one while the year runs.
    pub last_commit: Option<CommitMoment>,
    pub shipping: Shipping,
    pub fun: FunFacts,
    /// The year in two to four eras. `None` for a month or quarter, or a year without clear phases.
    pub eras: Option<Eras>,
    /// The mood of the commit messages over time. `None` when too few messages say anything.
    pub mood: Option<Mood>,
    /// The same numbers for the period before, when there were commits.
    pub previous: Option<LastYear>,
    pub archetype: Archetype,
    pub warnings: Vec<String>,
    /// True after [`crate::privacy::redact`] ran.
    pub redacted: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Totals {
    pub commits: u32,
    pub active_days: u32,
    /// Days from the period's start up to `as_of`.
    pub days_elapsed: u32,
    pub per_day: f64,
    pub per_active_day: f64,
    pub repos_active: u32,
    pub repos_scanned: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct WordCount {
    pub word: String,
    pub count: u32,
}

/// A single commit worth telling a story about.
#[derive(Debug, Clone, Serialize)]
pub struct CommitMoment {
    pub subject: String,
    /// `None` once redacted.
    pub repo: Option<String>,
    pub date: Option<Date>,
    pub clock: String,
    pub weekday: Weekday,
}

#[derive(Debug, Clone, Serialize)]
pub struct Words {
    pub favorite: Option<WordCount>,
    pub top: Vec<WordCount>,
    /// Commits whose subject contains a fix-family word.
    pub fix_commits: u32,
    pub fix_share: f64,
    pub desperate: Option<CommitMoment>,
    /// Runner-up desperate commits, so the user can pick a different one.
    pub desperate_candidates: Vec<CommitMoment>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Streak {
    pub days: u32,
    /// `None` once redacted.
    pub start: Option<Date>,
    pub end: Option<Date>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Calendar {
    /// Commits per day, index 0 = Jan 1.
    pub days: Vec<u32>,
    /// Weekday of Jan 1 (Monday = 0).
    pub first_weekday: usize,
    pub longest_streak: Option<Streak>,
    pub busiest_day: Option<BusiestDay>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BusiestDay {
    pub date: Option<Date>,
    pub weekday: Weekday,
    pub commits: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct Habits {
    pub by_hour: [u32; 24],
    /// Monday = 0.
    pub by_weekday: [u32; 7],
    pub peak_hour: u8,
    pub peak_weekday: Weekday,
    /// Share of commits between 22:00 and 04:59.
    pub night_share: f64,
    /// Share of commits between 05:00 and 08:59.
    pub early_share: f64,
    pub weekend_share: f64,
    /// Share of commits Monday–Friday, 09:00–17:59.
    pub office_share: f64,
    /// The commit closest to 05:00 counting forward from 22:00.
    pub latest_night: Option<CommitMoment>,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct LineCounts {
    pub added: u64,
    pub deleted: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Churn {
    pub total: LineCounts,
    pub by_quarter: [LineCounts; 4],
    /// `deleted / added`, 0 when nothing was added.
    pub delete_ratio: f64,
    /// Quarter with the highest delete ratio (0-based), if any lines changed.
    pub cleanup_quarter: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RepoStat {
    pub name: String,
    pub commits: u32,
    pub share: f64,
    pub first: Option<Date>,
    pub last: Option<Date>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Repos {
    pub favorite: Option<RepoStat>,
    /// A repo that had real activity and then went quiet for 60+ days.
    pub abandoned: Option<RepoStat>,
    pub all: Vec<RepoStat>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LanguageShare {
    pub language: String,
    pub share: f64,
    pub lines: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Languages {
    pub top: Vec<LanguageShare>,
    /// Top languages per quarter, most used first.
    pub by_quarter: [Vec<LanguageShare>; 4],
}

#[derive(Debug, Clone, Serialize)]
pub struct Person {
    pub name: String,
    pub commits: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct Collaborators {
    /// People named in `Co-authored-by:` trailers of the user's commits.
    pub co_authors: Vec<Person>,
    /// Other people committing to the same repos in the same year.
    pub teammates: Vec<Person>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Archetype {
    pub id: &'static str,
    pub name: &'static str,
    pub tagline: &'static str,
    /// The data point that earned the title.
    pub reason: String,
    pub extra_fact: Option<String>,
}

/// Month by month, and the longest break.
#[derive(Debug, Clone, Serialize)]
pub struct Rhythm {
    pub by_month: [u32; 12],
    /// 0-based month with the most commits.
    pub best_month: Option<usize>,
    pub comeback: Option<Comeback>,
}

/// The longest break of 14+ days, and how the user came back.
#[derive(Debug, Clone, Serialize)]
pub struct Comeback {
    pub days_off: u32,
    /// Last active day before the break. `None` once redacted.
    pub last_before: Option<Date>,
    /// First active day after it. `None` once redacted.
    pub back_on: Option<Date>,
    /// Commits in the 7 days starting with the return.
    pub commits_first_week: u32,
}

/// One commit with a big diff.
#[derive(Debug, Clone, Serialize)]
pub struct BigCommit {
    pub added: u64,
    pub deleted: u64,
    pub subject: Option<String>,
    pub repo: Option<String>,
    pub date: Option<Date>,
}

/// The file edited in the most commits.
#[derive(Debug, Clone, Serialize)]
pub struct HotFile {
    pub path: String,
    pub repo: Option<String>,
    pub commits: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct Moments {
    /// The commit that added the most lines.
    pub big_bang: Option<BigCommit>,
    /// The commit that deleted the most lines.
    pub purge: Option<BigCommit>,
    pub hot_file: Option<HotFile>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TypeShare {
    pub kind: String,
    pub commits: u32,
    pub share: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Shipping {
    /// Repos whose first commit is the user's, made this year.
    pub new_projects: u32,
    pub new_project_names: Vec<String>,
    /// Tags pointing at the user's commits of the year.
    pub releases: u32,
    /// Conventional commit types, when at least 30% of commits use them.
    pub types: Vec<TypeShare>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RapidFire {
    pub commits: u32,
    pub date: Option<Date>,
    /// Local clock time of the first commit in the hour.
    pub clock: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct FunFacts {
    /// Most commits inside any 60-minute window.
    pub rapid_fire: Option<RapidFire>,
    /// Distinct UTC offsets the user committed from.
    pub time_zones: u32,
    pub reverts: u32,
    pub wips: u32,
    /// Named days with a commit, such as New Year's Day.
    pub special_days: Vec<&'static str>,
}

/// What the eras are named after.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum EraKind {
    Language,
    Repo,
}

#[derive(Debug, Clone, Serialize)]
pub struct Eras {
    pub kind: EraKind,
    /// In time order, without gaps.
    pub list: Vec<Era>,
}

/// A run of months spent mostly in one language or repo.
#[derive(Debug, Clone, Serialize)]
pub struct Era {
    /// First and last month, 1-based.
    pub first_month: u8,
    pub last_month: u8,
    /// The language or repo the era is named after.
    pub name: String,
    /// Share of the era's commits that went to `name`.
    pub share: f64,
    /// All commits in the era's months.
    pub commits: u32,
    pub vibe: Option<EraVibe>,
}

impl Era {
    /// `Jan – Sep`. Eras last at least two months, so this is always a range.
    pub fn months(&self) -> String {
        let name = |m: u8| crate::date::short_month_name(usize::from(m - 1));
        format!("{} – {}", name(self.first_month), name(self.last_month))
    }
}

/// The one thing that set an era apart, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum EraVibe {
    /// Most late-night commits.
    AfterDark,
    /// More lines deleted than written.
    Cleanup,
    /// The most commits per month.
    Peak,
}

impl EraVibe {
    pub fn label(self) -> &'static str {
        match self {
            EraVibe::AfterDark => "after dark",
            EraVibe::Cleanup => "the cleanup",
            EraVibe::Peak => "your busiest stretch",
        }
    }
}

/// How the commit messages felt, week by week (day by day for a month).
#[derive(Debug, Clone, Serialize)]
pub struct Mood {
    /// Days per point: 7 for a year or quarter, 1 for a month.
    pub bucket_days: u32,
    /// Rolling mood per point, from −2 (struggle) to 2 (win). `None` without commits.
    pub arc: Vec<Option<f64>>,
    /// Commits whose message sounds like a win.
    pub wins: u32,
    /// Commits whose message sounds like a struggle.
    pub struggles: u32,
    pub forecast: Forecast,
    /// The lowest point, when the arc ever dips below zero.
    pub low: Option<MoodPoint>,
    /// The highest point, when the arc ever rises above zero.
    pub high: Option<MoodPoint>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MoodPoint {
    /// Index into [`Mood::arc`].
    pub bucket: usize,
    pub value: f64,
    /// First and last day of the point. `None` once redacted.
    pub start: Option<Date>,
    pub end: Option<Date>,
    /// The commit that sounds most like the point. `None` once messages are hidden.
    pub commit: Option<CommitMoment>,
}

/// The overall mood, as a weather report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Forecast {
    Sunny,
    Stormy,
    Mixed,
}

impl Forecast {
    pub fn name(self) -> &'static str {
        match self {
            Forecast::Sunny => "Mostly sunny",
            Forecast::Stormy => "Stormy",
            Forecast::Mixed => "Sun and storms",
        }
    }

    pub fn tagline(self) -> &'static str {
        match self {
            Forecast::Sunny => "More wins than bug fights.",
            Forecast::Stormy => "More bug fights than wins.",
            Forecast::Mixed => "Wins and bug fights, taking turns.",
        }
    }
}

/// The period before, for "compared to last year".
#[derive(Debug, Clone, Serialize)]
pub struct LastYear {
    pub year: i32,
    /// `2025`, `Q3 2026` or `Oct 2026`.
    pub label: String,
    pub commits: u32,
    pub active_days: u32,
    pub longest_streak: u32,
    pub repos: u32,
}
