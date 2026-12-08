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
use dialoguer::Confirm;
use dialoguer::theme::ColorfulTheme;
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
    size_kb: u64,
}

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
    let mb = missing.iter().map(|r| r.size_kb).sum::<u64>().div_ceil(1024);
    let names: Vec<&str> = missing.iter().map(|r| r.full_name.as_str()).collect();
    let shown = names.iter().take(8).copied().collect::<Vec<_>>().join(", ");
    let more = names.len().saturating_sub(8);
    let more = if more > 0 { format!(" and {more} more") } else { String::new() };
    preview::status(&format!("{} repos are only on GitHub: {shown}{more}.", names.len()));
    let place = match std::env::home_dir().and_then(|home| cache.strip_prefix(home).ok().map(Path::to_path_buf)) {
        Some(rest) => format!("~/{}", rest.display()),
        None => cache.display().to_string(),
    };
    let prompt = format!("Download them (about {mb} MB) to {place}?");
    if ask && !Confirm::with_theme(&ColorfulTheme::default()).with_prompt(prompt).default(true).interact()? {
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
    let mut add = |line: &str| {
        if let Some((name, size)) = line.split_once('\t') {
            let size_kb = size.trim().parse().unwrap_or(0);
            out.entry(name.to_lowercase()).or_insert(Remote { full_name: name.to_string(), size_kb });
        }
    };

    let since = format!("{year}-01-01T00:00:00Z");
    let jq = format!(r#".[] | select(.pushed_at >= "{since}") | "\(.full_name)\t\(.size)""#);
    let url = "user/repos?affiliation=owner,collaborator,organization_member&per_page=100";
    gh(&["api", "--paginate", url, "--jq", &jq])?.lines().for_each(&mut add);

    let query = "query($from: DateTime!, $to: DateTime!) { viewer { contributionsCollection(from: $from, to: $to) { \
                 commitContributionsByRepository(maxRepositories: 100) { repository { nameWithOwner diskUsage } } } } }";
    let jq = r#".data.viewer.contributionsCollection.commitContributionsByRepository[].repository | "\(.nameWithOwner)\t\(.diskUsage // 0)""#;
    let (query, from, to) = (format!("query={query}"), format!("from={since}"), format!("to={year}-12-31T23:59:59Z"));
    gh(&["api", "graphql", "-f", &query, "-f", &from, "-f", &to, "--jq", jq])?.lines().for_each(&mut add);
    Ok(out)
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
        git.args(["clone", "--bare", "--quiet", &format!("https://github.com/{full_name}.git")]).arg(path);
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
