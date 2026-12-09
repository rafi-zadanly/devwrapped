//! End-to-end scan of real repositories built with the `git` binary.
//! The scanner itself never calls `git`; the tests only use it to set up fixtures.

use std::path::Path;
use std::process::Command;

use gitreel_core::discover::{DiscoverOptions, find_repos};
use gitreel_core::scan::{ScanOptions, scan};
use gitreel_core::{Date, metrics};

const ME: &str = "me@example.com";

fn git(dir: &Path, args: &[&str], env: &[(&str, &str)]) {
    let status = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .envs(env.iter().copied())
        .status()
        .expect("git is installed");
    assert!(status.success(), "git {args:?} failed");
}

fn commit(dir: &Path, file: &str, content: &str, msg: &str, date: &str, email: &str, name: &str) {
    std::fs::write(dir.join(file), content).unwrap();
    git(dir, &["add", "-A"], &[]);
    git(
        dir,
        &["commit", "-q", "-m", msg],
        &[
            ("GIT_AUTHOR_DATE", date),
            ("GIT_COMMITTER_DATE", date),
            ("GIT_AUTHOR_EMAIL", email),
            ("GIT_AUTHOR_NAME", name),
            ("GIT_COMMITTER_EMAIL", email),
            ("GIT_COMMITTER_NAME", name),
        ],
    );
}

fn lines(n: usize) -> String {
    (0..n).map(|i| format!("line {i}\n")).collect()
}

#[test]
fn scans_real_repositories() {
    let tmp = tempfile::tempdir().unwrap();
    let a = tmp.path().join("app");
    std::fs::create_dir_all(&a).unwrap();
    git(&a, &["init", "-q", "-b", "main"], &[]);
    git(&a, &["config", "user.email", ME], &[]);
    git(&a, &["config", "user.name", "Me"], &[]);
    git(&a, &["config", "commit.gpgsign", "false"], &[]);

    // Last year: must not count.
    commit(&a, "old.rs", &lines(3), "old work", "2025-12-31T23:00:00+00:00", ME, "Me");
    // Jakarta, 01:30 local on Jan 1 2026 (still Dec 31 in UTC): must count as 2026.
    commit(&a, "main.rs", &lines(10), "feat: start app", "2026-01-01T01:30:00+07:00", ME, "Me");
    // Lockfile lines are excluded from the line counts.
    std::fs::write(a.join("Cargo.lock"), lines(500)).unwrap();
    commit(&a, "main.rs", &lines(14), "fix fix fix", "2026-01-02T03:00:00+07:00", ME, "Me");
    // A release tag on my commit. The clone below copies it; it must count once.
    git(&a, &["tag", "v0.1.0"], &[]);
    commit(
        &a,
        "lib.rs",
        &lines(5),
        "pair on parser\n\nCo-authored-by: Ada Lovelace <ada@example.com>",
        "2026-01-03T10:00:00+07:00",
        ME,
        "Me",
    );
    // Someone else.
    commit(&a, "other.rs", &lines(2), "their work", "2026-01-04T10:00:00+00:00", "ada@example.com", "Ada Lovelace");
    // An old email of mine, mapped by .mailmap.
    std::fs::write(a.join(".mailmap"), format!("Me <{ME}> <old@example.com>\n")).unwrap();
    commit(&a, "more.rs", &lines(1), "old laptop", "2026-02-01T10:00:00+00:00", "old@example.com", "Me");

    // A merge commit carries no work of its own.
    git(&a, &["checkout", "-q", "-b", "side"], &[]);
    commit(&a, "side.rs", &lines(1), "side work", "2026-02-02T10:00:00+00:00", ME, "Me");
    git(&a, &["checkout", "-q", "main"], &[]);
    commit(&a, "main2.rs", &lines(1), "main work", "2026-02-03T10:00:00+00:00", ME, "Me");
    git(
        &a,
        &["merge", "-q", "--no-ff", "side", "-m", "Merge branch side"],
        &[("GIT_AUTHOR_EMAIL", ME), ("GIT_COMMITTER_EMAIL", ME), ("GIT_AUTHOR_DATE", "2026-02-04T10:00:00+00:00")],
    );

    // A duplicate clone must not double count.
    git(tmp.path(), &["clone", "-q", "app", "app-copy"], &[]);

    let repos = find_repos(&[tmp.path()], &DiscoverOptions::default());
    assert_eq!(repos.len(), 2);
    let result = scan(
        &repos,
        &ScanOptions {
            period: gitreel_core::Period::year(2026),
            extra_emails: vec![ME.into()],
            skip_diffs: false,
            ..Default::default()
        },
    )
    .unwrap();
    let w = metrics::compute(&result, Date::new(2026, 12, 31));

    // start, fix, pair, old laptop, side, main work = 6 (no merge, no 2025, no Ada).
    assert_eq!(w.totals.commits, 6, "{:#?}", result.commits.iter().map(|c| &c.subject).collect::<Vec<_>>());
    assert_eq!(w.calendar.days[0], 1, "Jakarta local date is Jan 1");
    assert_eq!(w.words.fix_commits, 1);
    assert_eq!(w.words.desperate.as_ref().map(|d| d.subject.as_str()), Some("fix fix fix"));
    // 10 + (14 - 10 = 4) + 5 + 1 + 1 + 1 (+ .mailmap line) and no lockfile.
    assert!(w.churn.total.added < 100, "lockfile was counted: {}", w.churn.total.added);
    assert!(w.churn.total.added >= 22);
    assert_eq!(w.collaborators.co_authors.first().map(|p| p.name.as_str()), Some("Ada Lovelace"));
    assert_eq!(w.collaborators.teammates.first().map(|p| (p.name.as_str(), p.commits)), Some(("Ada Lovelace", 1)));
    assert_eq!(w.languages.top.first().map(|l| l.language.as_str()), Some("Rust"));

    assert_eq!(w.shipping.releases, 1);
    // The root commit is from 2025, so the repo is not new this year.
    assert_eq!(w.shipping.new_projects, 0);
    assert_eq!(w.previous.as_ref().map(|p| (p.year, p.commits)), Some((2025, 1)));
    let hot = &w.moments.hot_file;
    assert!(hot.is_none(), "no file reaches the hot-file threshold: {hot:?}");
}

#[test]
fn root_commit_this_year_is_a_new_project() {
    let tmp = tempfile::tempdir().unwrap();
    let a = tmp.path().join("fresh");
    std::fs::create_dir_all(&a).unwrap();
    git(&a, &["init", "-q", "-b", "main"], &[]);
    git(&a, &["config", "user.email", ME], &[]);
    git(&a, &["config", "commit.gpgsign", "false"], &[]);
    commit(&a, "a.rs", &lines(3), "initial commit", "2026-03-01T10:00:00+00:00", ME, "Me");
    commit(&a, "a.rs", &lines(4), "second", "2026-03-02T10:00:00+00:00", ME, "Me");

    let repos = find_repos(&[tmp.path()], &DiscoverOptions::default());
    let result = scan(&repos, &ScanOptions { period: gitreel_core::Period::year(2026), ..Default::default() }).unwrap();
    let w = metrics::compute(&result, Date::new(2026, 12, 31));
    assert_eq!(w.shipping.new_project_names, vec!["fresh"]);
    assert!(w.previous.is_none());
}

#[test]
fn reports_missing_repos() {
    let tmp = tempfile::tempdir().unwrap();
    let repos = find_repos(&[tmp.path()], &DiscoverOptions::default());
    assert!(scan(&repos, &ScanOptions { period: gitreel_core::Period::year(2026), ..Default::default() }).is_err());
}

#[test]
fn a_pull_request_to_someone_elses_project_is_not_a_team() {
    let tmp = tempfile::tempdir().unwrap();
    let a = tmp.path().join("fork");
    std::fs::create_dir_all(&a).unwrap();
    git(&a, &["init", "-q", "-b", "main"], &[]);
    git(&a, &["config", "user.email", ME], &[]);
    git(&a, &["config", "commit.gpgsign", "false"], &[]);
    let maintainer = ("lead@example.com", "Project Lead");
    for day in 1..=20 {
        let date = format!("2026-03-{day:02}T10:00:00+00:00");
        commit(&a, "lib.rs", &lines(day), "upstream work", &date, maintainer.0, maintainer.1);
    }
    commit(&a, "fix.rs", &lines(2), "fix: typo", "2026-04-01T10:00:00+00:00", ME, "Me");
    commit(&a, "fix.rs", &lines(3), "fix: review", "2026-04-02T10:00:00+00:00", ME, "Me");

    let repos = find_repos(&[tmp.path()], &DiscoverOptions::default());
    let result = scan(&repos, &ScanOptions { period: gitreel_core::Period::year(2026), ..Default::default() }).unwrap();
    let w = metrics::compute(&result, Date::new(2026, 12, 31));
    assert_eq!(w.totals.commits, 2);
    assert!(w.collaborators.teammates.is_empty(), "{:?}", w.collaborators.teammates);
}

#[test]
fn many_commits_to_a_fork_are_still_not_a_team() {
    let tmp = tempfile::tempdir().unwrap();
    let a = tmp.path().join("tool");
    std::fs::create_dir_all(&a).unwrap();
    git(&a, &["init", "-q", "-b", "main"], &[]);
    git(&a, &["config", "user.email", ME], &[]);
    git(&a, &["config", "commit.gpgsign", "false"], &[]);
    git(&a, &["remote", "add", "upstream", "https://github.com/someone/tool.git"], &[]);
    for day in 1..=28 {
        for hour in [9, 11] {
            let date = format!("2026-02-{day:02}T{hour}:00:00+00:00");
            commit(&a, "core.rs", &lines(day * hour), "upstream work", &date, "lead@example.com", "Project Lead");
        }
        if day % 4 == 0 {
            let date = format!("2026-02-{day:02}T15:00:00+00:00");
            commit(&a, "mine.rs", &lines(day), "feat: my part", &date, ME, "Me");
        }
    }

    let repos = find_repos(&[tmp.path()], &DiscoverOptions::default());
    let result = scan(&repos, &ScanOptions { period: gitreel_core::Period::year(2026), ..Default::default() }).unwrap();
    let w = metrics::compute(&result, Date::new(2026, 12, 31));
    assert_eq!(w.totals.commits, 7);
    assert!(w.collaborators.teammates.is_empty(), "{:?}", w.collaborators.teammates);
}

#[test]
fn team_mode_counts_every_author_once() {
    let tmp = tempfile::tempdir().unwrap();
    let a = tmp.path().join("shared");
    std::fs::create_dir_all(&a).unwrap();
    git(&a, &["init", "-q", "-b", "main"], &[]);
    git(&a, &["config", "commit.gpgsign", "false"], &[]);
    commit(&a, "a.rs", &lines(3), "start", "2026-03-01T10:00:00+00:00", ME, "Me");
    commit(&a, "b.rs", &lines(3), "theirs", "2026-03-02T23:00:00+00:00", "ada@example.com", "Ada Lovelace");
    commit(&a, "c.rs", &lines(3), "more", "2026-03-03T10:00:00+00:00", "ada@work.com", "Ada Lovelace");
    commit(&a, "d.rs", &lines(1), "bump", "2026-03-04T10:00:00+00:00", "bot@example.com", "dependabot[bot]");
    git(tmp.path(), &["clone", "-q", "shared", "copy"], &[]);

    let repos = find_repos(&[tmp.path()], &DiscoverOptions::default());
    // No identity configured: team mode does not need one.
    let result =
        scan(&repos, &ScanOptions { period: gitreel_core::Period::year(2026), everyone: true, ..Default::default() })
            .unwrap();
    let team = gitreel_core::team::build(result, Date::new(2026, 12, 31)).unwrap();
    let members: Vec<_> = team.members.iter().map(|m| (m.name.as_str(), m.commits)).collect();
    assert_eq!(members, [("Ada Lovelace", 2), ("Me", 1)]);
    assert_eq!(team.wrapped.totals.commits, 3);
}

fn repo(tmp: &Path, name: &str) -> std::path::PathBuf {
    let dir = tmp.join(name);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"], &[]);
    git(&dir, &["config", "user.email", ME], &[]);
    git(&dir, &["config", "user.name", "Me"], &[]);
    git(&dir, &["config", "commit.gpgsign", "false"], &[]);
    dir
}

fn wrap(tmp: &Path) -> gitreel_core::Wrapped {
    let repos = find_repos(&[tmp.to_path_buf()], &DiscoverOptions::default());
    let opts =
        ScanOptions { period: gitreel_core::Period::year(2026), extra_emails: vec![ME.into()], ..Default::default() };
    metrics::compute(&scan(&repos, &opts).unwrap(), Date::new(2026, 12, 31))
}

#[test]
fn moves_imports_and_rebased_copies_add_no_lines() {
    let tmp = tempfile::tempdir().unwrap();
    let a = repo(tmp.path(), "app");
    commit(&a, "main.rs", &lines(40), "feat: start", "2026-02-01T10:00:00+00:00", ME, "Me");

    std::fs::create_dir_all(a.join("src")).unwrap();
    git(&a, &["mv", "main.rs", "src/main.rs"], &[]);
    commit(&a, "src/main.rs", &lines(40), "refactor: move into src", "2026-02-02T10:00:00+00:00", ME, "Me");

    std::fs::create_dir_all(a.join("imported")).unwrap();
    for i in 0..3 {
        std::fs::write(a.join(format!("imported/part{i}.rs")), lines(4_000)).unwrap();
    }
    commit(&a, "imported/part0.rs", &lines(4_000), "chore: import library", "2026-02-03T10:00:00+00:00", ME, "Me");

    std::fs::create_dir_all(a.join(".agents")).unwrap();
    commit(&a, ".agents/skill.md", &lines(300), "chore: add agent skill", "2026-02-04T10:00:00+00:00", ME, "Me");

    git(&a, &["checkout", "-q", "-b", "feature"], &[]);
    commit(&a, "src/extra.rs", &lines(5), "feat: extra", "2026-02-05T10:00:00+00:00", ME, "Me");
    git(&a, &["checkout", "-q", "main"], &[]);
    git(
        &a,
        &["cherry-pick", "feature"],
        &[
            ("GIT_COMMITTER_DATE", "2026-02-06T10:00:00+00:00"),
            ("GIT_COMMITTER_EMAIL", ME),
            ("GIT_COMMITTER_NAME", "Me"),
        ],
    );

    let w = wrap(tmp.path());
    assert_eq!(w.totals.commits, 5, "the cherry-picked copy counts once");
    assert_eq!(w.churn.total.added, 45, "start 40 + extra 5; the move, the import and the skill add nothing");
    assert_eq!(w.churn.total.deleted, 0);
}
