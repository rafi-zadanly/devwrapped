//! Read commits from local repos with `gix`. Read-only, no network, no `git` binary.

use std::collections::{HashMap, HashSet};

use gix::bstr::ByteSlice;
use gix::revision::walk::Sorting;
use gix::traverse::commit::simple::CommitTimeOrder;
use rayon::prelude::*;

use crate::date::LocalTime;
use crate::discover::FoundRepo;
use crate::lang;
use crate::model::{CommitRecord, Identity, RepoInfo, ScanResult};
use crate::period::Period;
use crate::text;

/// Slack around the year boundary, so commits made in far-off time zones are
/// not cut off by the committer-time cutoff.
const BOUNDARY_SLACK_SECONDS: i64 = 2 * 86_400;

#[derive(Debug, Clone, Default)]
pub struct ScanOptions {
    pub period: Period,
    /// Extra emails that belong to the user, from `--email`.
    pub extra_emails: Vec<String>,
    /// Skip line counting. Faster, but churn and languages stay empty.
    pub skip_diffs: bool,
    /// Count every author's commits, not only the user's (`gitreel team`).
    pub everyone: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum ScanError {
    #[error("no git repositories found")]
    NoRepos,
    #[error("no author email configured; set `git config --global user.email` or pass --email")]
    NoIdentity,
}

/// Matches commit authors to the user.
struct Matcher {
    emails: HashSet<String>,
    name: Option<String>,
    everyone: bool,
}

impl Matcher {
    fn is_me(&self, email: &str) -> bool {
        self.everyone || self.emails.contains(&email.trim().to_lowercase())
    }

    fn shares_my_name(&self, name: &str) -> bool {
        self.name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(name.trim()))
    }
}

/// What one repo contributed.
#[derive(Default)]
struct RepoScan {
    commits: Vec<CommitRecord>,
    /// The user's commits of the year before, without diffs.
    previous: Vec<CommitRecord>,
    /// Commit ids that carry a tag.
    tagged: Vec<String>,
    /// Other people's commits in the year: (commit id, author name, timestamp).
    others: Vec<(String, String, i64)>,
    /// Emails used under the user's name that are not in the identity set.
    my_name_other_emails: HashMap<String, u32>,
    shallow: bool,
    /// Has an `upstream` remote: a fork of someone else's project.
    fork: bool,
    error: Option<String>,
}

/// Scan the given repos in parallel.
pub fn scan(repos: &[FoundRepo], opts: &ScanOptions) -> Result<ScanResult, ScanError> {
    if repos.is_empty() {
        return Err(ScanError::NoRepos);
    }

    // Open every repo once. Opening also tells us the identity configured for each.
    let opened: Vec<Result<gix::ThreadSafeRepository, String>> =
        repos.par_iter().map(|r| gix::open(&r.path).map(|repo| repo.into_sync()).map_err(|e| e.to_string())).collect();

    let mut matcher = build_matcher(&opened, &opts.extra_emails);
    matcher.everyone = opts.everyone;
    if matcher.emails.is_empty() && !opts.everyone {
        return Err(ScanError::NoIdentity);
    }

    let previous_start = opts.period.previous().start.days_since_epoch() * 86_400;
    let cutoff = previous_start - BOUNDARY_SLACK_SECONDS;

    let scans: Vec<RepoScan> = opened
        .par_iter()
        .enumerate()
        .map(|(idx, repo)| match repo {
            Ok(repo) => scan_repo(idx, &repo.to_thread_local(), opts, &matcher, cutoff)
                .unwrap_or_else(|e| RepoScan { error: Some(e.to_string()), ..Default::default() }),
            Err(e) => RepoScan { error: Some(e.clone()), ..Default::default() },
        })
        .collect();

    Ok(merge(repos, scans, opts.period, matcher))
}

fn build_matcher(opened: &[Result<gix::ThreadSafeRepository, String>], extra: &[String]) -> Matcher {
    let mut emails: HashSet<String> = extra.iter().map(|e| e.trim().to_lowercase()).collect();
    let mut names: HashMap<String, usize> = HashMap::new();
    for repo in opened.iter().flatten() {
        let repo = repo.to_thread_local();
        let config = repo.config_snapshot();
        if let Some(email) = config.string("user.email") {
            emails.insert(email.to_str_lossy().trim().to_lowercase());
        }
        if let Some(name) = config.string("user.name") {
            *names.entry(name.to_str_lossy().trim().to_string()).or_default() += 1;
        }
    }
    emails.retain(|e| !e.is_empty());
    let name = names.into_iter().max_by_key(|(_, n)| *n).map(|(n, _)| n);
    Matcher { emails, name, everyone: false }
}

fn scan_repo(
    idx: usize,
    repo: &gix::Repository,
    opts: &ScanOptions,
    me: &Matcher,
    cutoff: i64,
) -> gix::Result<RepoScan> {
    let fork = repo.remote_names().iter().any(|name| name.as_slice() == b"upstream");
    let mut out = RepoScan { shallow: repo.is_shallow().unwrap_or(false), fork, ..Default::default() };
    let mut repo = repo.clone();
    repo.object_cache_size_if_unset(16 * 1024 * 1024);
    let mailmap = repo.open_mailmap();

    let mut tips = Vec::new();
    for reference in repo.references()?.all()? {
        let Ok(mut reference) = reference else { continue };
        let is_tag = reference.name().as_bstr().starts_with(b"refs/tags/");
        if let Ok(id) = reference.peel_to_id()
            && let Ok(obj) = id.object()
            && obj.kind == gix::object::Kind::Commit
        {
            if is_tag {
                out.tagged.push(id.to_string());
            }
            tips.push(id.detach());
        }
    }
    if let Ok(head) = repo.head_id() {
        tips.push(head.detach());
    }
    tips.sort();
    tips.dedup();
    if tips.is_empty() {
        return Ok(out);
    }

    let walk = repo
        .rev_walk(tips)
        .sorting(Sorting::ByCommitTimeCutoff { order: CommitTimeOrder::NewestFirst, seconds: cutoff })
        .all()?;

    let mut resource_cache = if opts.skip_diffs { None } else { Some(repo.diff_resource_cache_for_tree_diff()?) };

    for info in walk {
        let Ok(info) = info else { continue };
        let Ok(commit) = info.object() else { continue };
        if commit.parent_ids().count() > 1 {
            continue; // merges carry no work of their own
        }
        let Ok(author) = commit.author() else { continue };
        let Ok(time) = author.time() else { continue };
        let local = LocalTime::from_timestamp(time.seconds, time.offset);
        let this_year = opts.period.contains(local.date);
        if !this_year && !opts.period.previous().contains(local.date) {
            continue;
        }
        let resolved = mailmap.resolve_cow(author);
        let email = resolved.email.to_str_lossy();
        let name = resolved.name.to_str_lossy().trim().to_string();
        let id = commit.id().to_string();

        let mine = me.is_me(&email) || me.is_me(&author.email.to_str_lossy());
        if !this_year {
            if mine {
                let message = commit.message_raw_sloppy().to_str_lossy();
                let subject = message.lines().next().unwrap_or_default().trim().to_string();
                let mut record = CommitRecord::new(id, idx, time.seconds, time.offset, subject);
                record.author = name;
                out.previous.push(record);
            }
            continue;
        }
        if !mine {
            if me.shares_my_name(&name) {
                *out.my_name_other_emails.entry(email.trim().to_lowercase()).or_default() += 1;
            } else {
                out.others.push((id, name, time.seconds));
            }
            continue;
        }

        let message = commit.message_raw_sloppy().to_str_lossy().into_owned();
        let subject = message.lines().next().unwrap_or_default().trim().to_string();
        let mut record = CommitRecord::new(id, idx, time.seconds, time.offset, subject);
        record.co_authors = text::co_authors(&message);
        record.is_root = commit.parent_ids().next().is_none();
        record.author = name;
        if let Some(cache) = resource_cache.as_mut() {
            // A broken object should cost one commit's line counts, not the repo.
            let _ = count_lines(&repo, &commit, cache, &mut record);
        }
        out.commits.push(record);
    }
    Ok(out)
}

/// Diff a commit against its first parent and record lines per language.
fn count_lines(
    repo: &gix::Repository,
    commit: &gix::Commit<'_>,
    cache: &mut gix::diff::blob::Platform,
    record: &mut CommitRecord,
) -> gix::Result<()> {
    let new_tree = commit.tree()?;
    let old_tree = match commit.parent_ids().next() {
        Some(parent) => parent.object()?.into_commit().tree()?,
        None => repo.empty_tree(),
    };
    let mut per_language: HashMap<&'static str, u64> = HashMap::new();
    let (mut added, mut deleted) = (0u64, 0u64);
    let mut files = Vec::new();

    old_tree
        .changes()?
        .options(|o| {
            o.track_path().track_rewrites(Some(gix::diff::Rewrites::default()));
        })
        .for_each_to_obtain_tree(&new_tree, |change| {
            let path = change.location().to_str_lossy();
            if !change.entry_mode().is_blob() || lang::is_excluded(&path) {
                return Ok(std::ops::ControlFlow::Continue(()));
            }
            files.push(path.to_string());
            // Binary files report no line counts and are skipped.
            if let Some(counts) = change.diff(cache).ok().and_then(|mut d| d.line_counts().ok()).flatten() {
                let (ins, del) = (u64::from(counts.insertions), u64::from(counts.removals));
                if ins + del > lang::MAX_LINES_PER_FILE {
                    cache.clear_resource_cache_keep_allocation();
                    return Ok(std::ops::ControlFlow::Continue(()));
                }
                added += ins;
                deleted += del;
                if let Some(language) = lang::language_of(&path) {
                    *per_language.entry(language).or_default() += ins;
                }
            }
            cache.clear_resource_cache_keep_allocation();
            Ok(std::ops::ControlFlow::Continue(()))
        })?;

    if added + deleted <= lang::MAX_LINES_PER_COMMIT {
        record.lines_added = added;
        record.lines_deleted = deleted;
        record.languages = per_language.into_iter().collect();
        record.languages.sort();
    }
    record.files = files;
    Ok(())
}

/// A repo where the user made fewer commits than this, and less than
/// [`MIN_SHARED_SHARE`] of the year's commits, is a drive-by contribution
/// (a pull request to someone else's project), not a team.
const MIN_SHARED_COMMITS: usize = 5;
const MIN_SHARED_SHARE: f64 = 0.2;

/// Other people's commits that count as working next to the user: only in
/// repos where the user did real work, and only between the user's first and
/// last commit there. In a fork, many commits are not enough: open source
/// contributors can send dozens of commits to a project they do not run, so
/// only a fifth of the year's commits makes it shared work.
fn shared_work(scan: &RepoScan) -> Vec<(String, String)> {
    let (mine, others) = (&scan.commits, &scan.others);
    let share = mine.len() as f64 / (mine.len() + others.len()).max(1) as f64;
    let enough = share >= MIN_SHARED_SHARE || (!scan.fork && mine.len() >= MIN_SHARED_COMMITS);
    if mine.is_empty() || !enough {
        return Vec::new();
    }
    let first = mine.iter().map(|c| c.timestamp).min().unwrap_or_default();
    let last = mine.iter().map(|c| c.timestamp).max().unwrap_or_default();
    others
        .iter()
        .filter(|(_, _, t)| (first..=last).contains(t))
        .map(|(id, name, _)| (id.clone(), name.clone()))
        .collect()
}

fn merge(repos: &[FoundRepo], scans: Vec<RepoScan>, period: Period, me: Matcher) -> ScanResult {
    let mut seen = HashSet::new();
    let mut copies = HashSet::new();
    let mut commits = Vec::new();
    let mut warnings = Vec::new();
    let mut infos = Vec::new();
    let mut shallow = Vec::new();
    let mut failed = Vec::new();
    let mut other_emails: HashMap<String, u32> = HashMap::new();
    let mut seen_others = HashSet::new();
    let mut teammates: HashMap<String, u32> = HashMap::new();
    let mut previous = Vec::new();
    // Tagged commit ids, so the same tag in two clones counts once.
    let mut tagged: HashSet<String> = HashSet::new();

    for (repo, scan) in repos.iter().zip(scans) {
        let teammates_here = shared_work(&scan);
        infos.push(RepoInfo { name: repo.name.clone(), path: repo.path.clone(), shallow: scan.shallow });
        if scan.shallow {
            shallow.push(repo.name.clone());
        }
        if let Some(err) = scan.error {
            failed.push(format!("{} ({err})", repo.name));
        }
        for (email, n) in scan.my_name_other_emails {
            *other_emails.entry(email).or_default() += n;
        }
        let my_ids: HashSet<&str> = scan.commits.iter().map(|c| c.id.as_str()).collect();
        for id in scan.tagged.iter().filter(|id| my_ids.contains(id.as_str())) {
            tagged.insert(id.clone());
        }
        // Forks and duplicate clones share commit ids; a rebased or
        // cherry-picked copy has a new id but keeps its author, time and subject.
        let mut first_copy = |c: &CommitRecord| {
            seen.insert(c.id.clone()) && copies.insert((c.timestamp, c.author.clone(), c.subject.clone()))
        };
        commits.extend(scan.commits.into_iter().filter(|c| first_copy(c)));
        previous.extend(scan.previous.into_iter().filter(|c| first_copy(c)));
        for (id, name) in teammates_here {
            if seen_others.insert(id) {
                *teammates.entry(name).or_default() += 1;
            }
        }
    }

    if !shallow.is_empty() {
        warnings.push(format!("{} shallow clone(s) are missing older history: {}", shallow.len(), shallow.join(", ")));
    }
    if !failed.is_empty() {
        warnings.push(format!("Could not read {} repo(s): {}", failed.len(), failed.join("; ")));
    }
    if !other_emails.is_empty() {
        let mut list: Vec<_> = other_emails.into_iter().collect();
        list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let total: u32 = list.iter().map(|(_, n)| n).sum();
        let shown: Vec<String> = list.iter().take(3).map(|(e, _)| format!("--email {e}")).collect();
        warnings.push(format!(
            "{total} commit(s) under your name use other emails and were not counted. Add them with: {}",
            shown.join(" ")
        ));
    }

    let mut emails: Vec<String> = me.emails.into_iter().collect();
    emails.sort();
    ScanResult {
        period,
        repos: infos,
        commits,
        previous,
        releases: tagged.len() as u32,
        teammates: teammates.into_iter().collect(),
        identity: Identity { name: me.name, emails },
        warnings,
    }
}
