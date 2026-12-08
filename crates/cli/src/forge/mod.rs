//! `--github`: also read repos that live only on GitHub.
//!
//! This is the one part of gitreel that uses the network, and only when asked.
//! It talks to GitHub through the user's own `gh` login and never sees a token:
//! `gh` lists the repos, and `git` clones them with `gh` as credential helper.
//! The clones go to a cache folder and are scanned like any local repo.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use dialoguer::theme::ColorfulTheme;
use dialoguer::{Confirm, MultiSelect};
use gitreel_core::discover::FoundRepo;

use crate::preview;

/// What GitHub adds to a scan.
pub struct Extra {
    pub repos: Vec<FoundRepo>,
    /// The account's noreply addresses, which commits made on github.com use.
    pub emails: Vec<String>,
}

/// A repo on GitHub with activity in the year.
struct Remote {
    full_name: String,
    /// What GitHub reports, which is the most a download can take: files
    /// over [`BLOB_LIMIT`] are left out, so it is usually much less.
    size_kb: u64,
    /// GitHub counts the user's commits in it, so it surely has some.
    credited: bool,
}

/// Files bigger than this are not downloaded. They are images, videos and
/// other binaries, which have no lines to count anyway.
const BLOB_LIMIT: &str = "1m";

/// Without a terminal to ask, repos bigger than this are skipped, unless
/// GitHub credits the user's commits to them.
const UNATTENDED_MAX_MB: u64 = 200;

/// Find GitHub repos with activity in `year` that are not in `local`, then
/// clone or update them in the cache. `ask` allows prompts at the terminal.
pub fn fetch(year: i32, local: &[FoundRepo], ask: bool) -> Result<Extra> {
    ensure_login(ask)?;
    let user = gh(&["api", "user", "--jq", r#".login + " " + (.id | tostring)"#])?;
    let (login, id) = user.trim().split_once(' ').context("unexpected answer from `gh api user`")?;
    let emails = vec![format!("{id}+{login}@users.noreply.github.com"), format!("{login}@users.noreply.github.com")];

    preview::status(&format!("Looking for your {year} repos on GitHub as {login}…"));
    let on_disk = local_github_repos(local);
    let missing: Vec<Remote> =
        remotes(year)?.into_values().filter(|r| !on_disk.contains(&r.full_name.to_lowercase())).collect();
    if missing.is_empty() {
        preview::status("Every GitHub repo with activity this year is already on this machine.");
        return Ok(Extra { repos: Vec::new(), emails });
    }

    let cache = cache_dir()?;
    let place = match std::env::home_dir().and_then(|home| cache.strip_prefix(home).ok().map(Path::to_path_buf)) {
        Some(rest) => format!("~/{}", rest.display()),
        None => cache.display().to_string(),
    };
    let missing = if ask { pick(missing, &place)? } else { unattended(missing) };
    if missing.is_empty() {
        return Ok(Extra { repos: Vec::new(), emails });
    }

    let local_names: HashSet<&str> = local.iter().map(|r| r.name.as_str()).collect();
    let mut repos = Vec::new();
    let mut failed = Vec::new();
    for (i, remote) in missing.iter().enumerate() {
        preview::status(&format!("  [{}/{}] {}", i + 1, missing.len(), remote.full_name));
        let path = cache.join(format!("{}.git", remote.full_name));
        match sync(&remote.full_name, &path) {
            Ok(()) => {
                let short = remote.full_name.rsplit('/').next().unwrap_or(&remote.full_name);
                let name = if local_names.contains(short) { remote.full_name.clone() } else { short.to_string() };
                repos.push(FoundRepo { name, path });
            }
            Err(err) => failed.push(format!("{} ({err:#})", remote.full_name)),
        }
    }
    if !failed.is_empty() {
        preview::status(&format!("Could not download {} repo(s): {}", failed.len(), failed.join("; ")));
    }
    Ok(Extra { repos, emails })
}

/// True when the GitHub CLI can run.
pub fn gh_installed() -> bool {
    Command::new("gh").arg("--version").stdout(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// Make sure `gh` is installed and logged in, offering to log in at a terminal.
fn ensure_login(ask: bool) -> Result<()> {
    if !gh_installed() {
        bail!("--github needs the GitHub CLI. Install it from https://cli.github.com, then run `gh auth login`.");
    }
    let logged_in = || Command::new("gh").args(["auth", "status"]).stdout(Stdio::null()).stderr(Stdio::null()).status();
    if logged_in()?.success() {
        return Ok(());
    }
    let prompt = "You are not logged in to the GitHub CLI. Log in now?";
    if !ask || !Confirm::with_theme(&ColorfulTheme::default()).with_prompt(prompt).default(true).interact()? {
        bail!("--github needs a GitHub login. Run `gh auth login`, then try again.");
    }
    Command::new("gh").args(["auth", "login"]).status()?;
    if !logged_in()?.success() {
        bail!("GitHub login did not finish. Run `gh auth login`, then try again.");
    }
    Ok(())
}

/// Repos with activity in `year`: the ones the user has access to that were
/// pushed during the year, plus the ones GitHub credits the user's commits to
/// (which include other people's projects). Keyed by lowercase full name.
fn remotes(year: i32) -> Result<BTreeMap<String, Remote>> {
    let mut out = BTreeMap::new();
    // Lines are `owner/name<TAB>size in KB`.
    fn add(out: &mut BTreeMap<String, Remote>, line: &str, credited: bool) {
        if let Some((name, size)) = line.split_once('\t') {
            let size_kb = size.trim().parse().unwrap_or(0);
            let remote =
                out.entry(name.to_lowercase()).or_insert(Remote { full_name: name.to_string(), size_kb, credited });
            remote.credited |= credited;
        }
    }

    let since = format!("{year}-01-01T00:00:00Z");
    let jq = format!(r#".[] | select(.pushed_at >= "{since}") | "\(.full_name)\t\(.size)""#);
    let url = "user/repos?affiliation=owner,collaborator,organization_member&per_page=100";
    for line in gh(&["api", "--paginate", url, "--jq", &jq])?.lines() {
        add(&mut out, line, false);
    }

    let query = "query($from: DateTime!, $to: DateTime!) { viewer { contributionsCollection(from: $from, to: $to) { \
                 commitContributionsByRepository(maxRepositories: 100) { repository { nameWithOwner diskUsage } } } } }";
    let jq = r#".data.viewer.contributionsCollection.commitContributionsByRepository[].repository | "\(.nameWithOwner)\t\(.diskUsage // 0)""#;
    let (query, from, to) = (format!("query={query}"), format!("from={since}"), format!("to={year}-12-31T23:59:59Z"));
    for line in gh(&["api", "graphql", "-f", &query, "-f", &from, "-f", &to, "--jq", jq])?.lines() {
        add(&mut out, line, true);
    }
    Ok(out)
}

/// Let the user tick the repos to download. Repos with the user's commits on
/// GitHub, and small repos, start ticked; big ones do not.
fn pick(mut missing: Vec<Remote>, place: &str) -> Result<Vec<Remote>> {
    missing.sort_by(|a, b| b.credited.cmp(&a.credited).then_with(|| a.size_kb.cmp(&b.size_kb)));
    let width = missing.iter().map(|r| r.full_name.chars().count()).max().unwrap_or(0);
    let items: Vec<String> = missing
        .iter()
        .map(|r| {
            let mark = if r.credited { "  · has your commits" } else { "" };
            format!("{:<width$}  {:>6}{mark}", r.full_name, size(r.size_kb))
        })
        .collect();
    let defaults: Vec<bool> = missing.iter().map(|r| r.credited || mb(r.size_kb) <= UNATTENDED_MAX_MB).collect();
    preview::status(&format!(
        "{} repos with activity this year are only on GitHub. They go to {place}; sizes are the most each can take.",
        missing.len()
    ));
    let chosen = MultiSelect::with_theme(&ColorfulTheme::default())
        .with_prompt("Repos to download (space toggles, a toggles all, enter confirms)")
        .items(&items)
        .defaults(&defaults)
        .max_length(15)
        .report(false)
        .interact()?;
    let mut keep = vec![false; missing.len()];
    for i in chosen {
        keep[i] = true;
    }
    let picked: Vec<Remote> = missing.into_iter().zip(keep).filter_map(|(r, k)| k.then_some(r)).collect();
    let total = picked.iter().map(|r| r.size_kb).sum::<u64>();
    preview::status(&format!("Downloading {} repos, at most {}.", picked.len(), size(total)));
    Ok(picked)
}

/// Without a terminal: everything except big repos that may not even hold
/// the user's commits, and say what was skipped.
fn unattended(missing: Vec<Remote>) -> Vec<Remote> {
    let (keep, skip): (Vec<Remote>, Vec<Remote>) =
        missing.into_iter().partition(|r| r.credited || mb(r.size_kb) <= UNATTENDED_MAX_MB);
    if !skip.is_empty() {
        let names: Vec<String> = skip.iter().map(|r| format!("{} ({})", r.full_name, size(r.size_kb))).collect();
        preview::status(&format!(
            "Skipped {} repo(s) over {UNATTENDED_MAX_MB} MB: {}. Run in a terminal to pick them.",
            skip.len(),
            names.join(", ")
        ));
    }
    keep
}

fn mb(kb: u64) -> u64 {
    kb.div_ceil(1024)
}

/// `840 KB`, `12 MB`, `14.2 GB`.
fn size(kb: u64) -> String {
    match kb {
        0..1024 => format!("{kb} KB"),
        1024..1_048_576 => format!("{} MB", mb(kb)),
        _ => format!("{:.1} GB", kb as f64 / 1_048_576.0),
    }
}

/// Clone `full_name` as a bare repo at `path`, or fetch it when it is there.
fn sync(full_name: &str, path: &Path) -> Result<()> {
    let mut git = Command::new("git");
    // `gh` answers git's credential questions, so private repos work over
    // HTTPS whatever protocol the user picked for gh.
    git.args(["-c", "credential.helper=", "-c", "credential.helper=!gh auth git-credential"])
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdout(Stdio::null());
    if path.exists() {
        // A bare clone has no fetch refspec of its own.
        git.arg("--git-dir").arg(path).args([
            "fetch",
            "--quiet",
            "--prune",
            "origin",
            "+refs/heads/*:refs/heads/*",
            "+refs/tags/*:refs/tags/*",
        ]);
    } else {
        let parent = path.parent().context("cache path has no parent")?;
        std::fs::create_dir_all(parent).with_context(|| format!("cannot create {}", parent.display()))?;
        let filter = format!("--filter=blob:limit={BLOB_LIMIT}");
        git.args(["clone", "--bare", "--quiet", &filter, &format!("https://github.com/{full_name}.git")]).arg(path);
    }
    let output = git.output().context("cannot run git")?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        bail!("{}", err.lines().last().unwrap_or("git failed").trim());
    }
    Ok(())
}

/// Run `gh` and return its output.
fn gh(args: &[&str]) -> Result<String> {
    let output = Command::new("gh").args(args).output().context("cannot run gh")?;
    if !output.status.success() {
        bail!("gh {} failed: {}", args[..2].join(" "), String::from_utf8_lossy(&output.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Lowercase `owner/name` of every local repo with a GitHub remote.
fn local_github_repos(local: &[FoundRepo]) -> HashSet<String> {
    local
        .iter()
        .filter_map(|r| std::fs::read_to_string(r.path.join(".git").join("config")).ok())
        .flat_map(|config| config.lines().filter_map(github_name).collect::<Vec<_>>())
        .collect()
}

/// `owner/name` from a git config `url = …` line that points at github.com.
fn github_name(line: &str) -> Option<String> {
    let url = line.trim().strip_prefix("url")?.trim_start().strip_prefix('=')?.trim();
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    // `user@host/path` for URLs, `user@host:path` for scp-style remotes.
    let (authority, path) = rest.split_once(['/', ':'])?;
    let host = authority.rsplit('@').next()?;
    if !host.eq_ignore_ascii_case("github.com") {
        return None;
    }
    let path = path.trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let (owner, name) = path.split_once('/')?;
    (!owner.is_empty() && !name.is_empty() && !name.contains('/')).then(|| format!("{owner}/{name}").to_lowercase())
}

/// `$XDG_CACHE_HOME/gitreel/github`, or the platform's usual cache folder.
fn cache_dir() -> Result<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .context("cannot find a cache folder; set XDG_CACHE_HOME")?;
    Ok(base.join("gitreel").join("github"))
}

#[cfg(test)]
mod tests {
    use super::github_name;

    #[test]
    fn sizes_read_well() {
        assert_eq!(super::size(840), "840 KB");
        assert_eq!(super::size(12 * 1024), "12 MB");
        assert_eq!(super::size(14_900_000), "14.2 GB");
    }

    #[test]
    fn reads_github_remotes() {
        let name = |line: &str| github_name(line);
        assert_eq!(name("\turl = git@github.com:Rafi/GitReel.git").as_deref(), Some("rafi/gitreel"));
        assert_eq!(name("url = https://github.com/a/b").as_deref(), Some("a/b"));
        assert_eq!(name("url = https://token@github.com/a/b.git/").as_deref(), Some("a/b"));
        assert_eq!(name("url = ssh://git@github.com/a/b.git").as_deref(), Some("a/b"));
        assert_eq!(name("url = https://gitlab.com/a/b.git"), None);
        assert_eq!(name("url = https://example.com/github.com/a/b"), None);
        assert_eq!(name("fetch = +refs/heads/*:refs/remotes/origin/*"), None);
    }
}
