//! Small builders for unit tests.

use crate::date::Date;
use crate::model::{CommitRecord, RepoInfo, ScanResult};

/// A commit at `hour:07` UTC on `date` in repo `repo`, with 10 lines added
/// and 4 deleted in Rust.
pub fn commit(repo: usize, date: Date, hour: u8, subject: &str) -> CommitRecord {
    let timestamp = date.days_since_epoch() * 86_400 + i64::from(hour) * 3600 + 7 * 60;
    let mut c = CommitRecord::new(format!("{date}{hour}{subject}"), repo, timestamp, 0, subject);
    c.lines_added = 10;
    c.lines_deleted = 4;
    c.languages = vec![("Rust", 10)];
    c.files = vec!["src/lib.rs".into()];
    c
}

/// A 2026 scan of three repos (`api`, `web`, `old`).
pub fn scan(commits: Vec<CommitRecord>) -> ScanResult {
    ScanResult {
        period: crate::period::Period::year(2026),
        repos: ["api", "web", "old"]
            .iter()
            .map(|n| RepoInfo { name: n.to_string(), path: n.into(), shallow: false })
            .collect(),
        commits,
        ..Default::default()
    }
}
