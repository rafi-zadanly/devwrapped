//! `--github` and `--gitlab`: also read repos that live only on a forge.
//!
//! This is the one part of gitreel that uses the network, and only when asked.
//! It talks to the forge through the user's own CLI login (`gh` or `glab`)
//! and never sees a token: the CLI lists the repos, and the clones use the
//! CLI's credentials. The clones go to a cache folder and are scanned like
//! any local repo.

mod github;
mod gitlab;

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use dialoguer::theme::ColorfulTheme;
use dialoguer::{Confirm, MultiSelect};
use gitreel_core::discover::FoundRepo;

use crate::preview;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Forge {
    GitHub,
    GitLab(String),
}

impl Forge {
    /// GitLab at `host`, or at `$GITLAB_HOST`, or gitlab.com.
    pub fn gitlab(host: Option<&str>) -> Self {
        let env = std::env::var("GITLAB_HOST").ok().filter(|h| !h.trim().is_empty());
        let host = host.filter(|h| !h.trim().is_empty()).or(env.as_deref()).unwrap_or("gitlab.com");
        let host = host.trim().trim_start_matches("https://").trim_start_matches("http://").trim_end_matches('/');
        Forge::GitLab(host.to_lowercase())
    }

    pub fn host(&self) -> &str {
        match self {
            Forge::GitHub => "github.com",
            Forge::GitLab(host) => host,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Forge::GitHub => "GitHub",
            Forge::GitLab(_) => "GitLab",
        }
    }

    pub fn tool(&self) -> &'static str {
        match self {
            Forge::GitHub => "gh",
            Forge::GitLab(_) => "glab",
        }
    }

    fn flag(&self) -> &'static str {
        match self {
            Forge::GitHub => "--github",
            Forge::GitLab(_) => "--gitlab",
        }
    }

    pub fn installed(&self) -> bool {
        Command::new(self.tool())
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    fn install_url(&self) -> &'static str {
        match self {
            Forge::GitHub => "https://cli.github.com",
            Forge::GitLab(_) => "https://gitlab.com/gitlab-org/cli",
        }
    }

    /// `owner/name` paths are one level on GitHub; GitLab has subgroups.
    fn nested(&self) -> bool {
        matches!(self, Forge::GitLab(_))
    }

    fn auth_args(&self, action: &'static str) -> Vec<String> {
        let mut args = vec!["auth".to_string(), action.to_string()];
        if let Forge::GitLab(host) = self {
            args.extend(["--hostname".to_string(), host.clone()]);
        }
        args
    }
}

pub struct Extra {
    pub repos: Vec<FoundRepo>,
    pub emails: Vec<String>,
}

struct Account {
    login: String,
    emails: Vec<String>,
}

struct Remote {
    full_name: String,
    /// What the forge reports, which is the most a download can take: files
    /// over [`BLOB_LIMIT`] are left out, so it is usually much less.
    size_kb: u64,
    credited: bool,
}

type Remotes = BTreeMap<String, Remote>;

fn add_remote(out: &mut Remotes, full_name: &str, size_kb: u64, credited: bool) {
    let remote =
        out.entry(full_name.to_lowercase()).or_insert(Remote { full_name: full_name.to_string(), size_kb, credited });
    remote.credited |= credited;
    remote.size_kb = remote.size_kb.max(size_kb);
}

/// Files bigger than this are not downloaded. They are images, videos and
/// other binaries, which have no lines to count anyway.
const BLOB_LIMIT: &str = "1m";

/// Without a terminal to ask, repos bigger than this are skipped, unless
/// the forge credits the user's commits to them.
const UNATTENDED_MAX_MB: u64 = 200;

pub fn fetch(forge: &Forge, year: i32, local: &[FoundRepo], ask: bool) -> Result<Extra> {
    ensure_login(forge, ask)?;
    let account = match forge {
        Forge::GitHub => github::account()?,
        Forge::GitLab(host) => gitlab::account(host)?,
    };
    let emails = account.emails;

    preview::status(&format!("Looking for your {year} repos on {} as {}…", forge.host(), account.login));
    let remotes = match forge {
        Forge::GitHub => github::remotes(year)?,
        Forge::GitLab(host) => gitlab::remotes(host, year)?,
    };
    let on_disk = local_remote_names(local, forge);
    let missing: Vec<Remote> =
        remotes.into_values().filter(|r| !on_disk.contains(&r.full_name.to_lowercase())).collect();
    if missing.is_empty() {
        preview::status(&format!("Every {} repo with activity this year is already on this machine.", forge.name()));
        return Ok(Extra { repos: Vec::new(), emails });
    }

    let cache = cache_dir(forge)?;
    let place = match std::env::home_dir().and_then(|home| cache.strip_prefix(home).ok().map(Path::to_path_buf)) {
        Some(rest) => format!("~/{}", rest.display()),
        None => cache.display().to_string(),
    };
    let missing = if ask { pick(forge, missing, &place)? } else { unattended(missing) };
    if missing.is_empty() {
        return Ok(Extra { repos: Vec::new(), emails });
    }

    let local_names: HashSet<&str> = local.iter().map(|r| r.name.as_str()).collect();
    let mut repos = Vec::new();
    let mut failed = Vec::new();
    for (i, remote) in missing.iter().enumerate() {
        preview::status(&format!("  [{}/{}] {}", i + 1, missing.len(), remote.full_name));
        let path = cache.join(format!("{}.git", remote.full_name));
        match sync(forge, &remote.full_name, &path) {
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

fn ensure_login(forge: &Forge, ask: bool) -> Result<()> {
    let (name, tool, flag) = (forge.name(), forge.tool(), forge.flag());
    if !forge.installed() {
        bail!("{flag} needs the {name} CLI. Install it from {}, then run `{tool} auth login`.", forge.install_url());
    }
    let status = forge.auth_args("status");
    let logged_in = || Command::new(tool).args(&status).stdout(Stdio::null()).stderr(Stdio::null()).status();
    if logged_in()?.success() {
        return Ok(());
    }
    let login = forge.auth_args("login");
    let command = format!("{tool} {}", login.join(" "));
    let prompt = format!("You are not logged in to {} with {tool}. Log in now?", forge.host());
    if !ask || !Confirm::with_theme(&ColorfulTheme::default()).with_prompt(prompt).default(true).interact()? {
        bail!("{flag} needs a {name} login. Run `{command}`, then try again.");
    }
    Command::new(tool).args(&login).status()?;
    if !logged_in()?.success() {
        bail!("{name} login did not finish. Run `{command}`, then try again.");
    }
    Ok(())
}

fn pick(forge: &Forge, mut missing: Vec<Remote>, place: &str) -> Result<Vec<Remote>> {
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
        "{} repos with activity this year are only on {}. They go to {place}; sizes are the most each can take.",
        missing.len(),
        forge.name()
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

fn sync(forge: &Forge, full_name: &str, path: &Path) -> Result<()> {
    if !path.exists() {
        let parent = path.parent().context("cache path has no parent")?;
        std::fs::create_dir_all(parent).with_context(|| format!("cannot create {}", parent.display()))?;
        let filter = format!("--filter=blob:limit={BLOB_LIMIT}");
        return match forge {
            Forge::GitHub => github::clone(full_name, path, &filter),
            Forge::GitLab(host) => gitlab::clone(host, full_name, path, &filter),
        };
    }
    let mut git = git_command(forge);
    // A bare clone has no fetch refspec of its own.
    git.arg("--git-dir").arg(path).args([
        "fetch",
        "--quiet",
        "--prune",
        "origin",
        "+refs/heads/*:refs/heads/*",
        "+refs/tags/*:refs/tags/*",
    ]);
    run_git(git)
}

/// On GitLab the clone keeps the remote glab set up (SSH or glab's HTTPS helper).
fn git_command(forge: &Forge) -> Command {
    let mut git = Command::new("git");
    if *forge == Forge::GitHub {
        git.args(["-c", "credential.helper=", "-c", "credential.helper=!gh auth git-credential"]);
    }
    git.env("GIT_TERMINAL_PROMPT", "0").stdin(Stdio::null()).stdout(Stdio::null());
    git
}

fn run_git(mut command: Command) -> Result<()> {
    let output = command.output().context("cannot run git")?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        bail!("{}", err.lines().rfind(|l| !l.trim().is_empty()).unwrap_or("git failed").trim());
    }
    Ok(())
}

fn cli(tool: &str, args: &[&str]) -> Result<String> {
    let output =
        Command::new(tool).args(args).stdin(Stdio::null()).output().with_context(|| format!("cannot run {tool}"))?;
    if !output.status.success() {
        bail!(
            "{tool} {} failed: {}",
            args[..2.min(args.len())].join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Paginated output can be one array, several arrays, or one object per line.
fn json_items(text: &str) -> Result<Vec<serde_json::Value>> {
    let mut items = Vec::new();
    for value in serde_json::Deserializer::from_str(text).into_iter::<serde_json::Value>() {
        match value.context("unexpected API answer")? {
            serde_json::Value::Array(values) => items.extend(values),
            other => items.push(other),
        }
    }
    Ok(items)
}

fn local_remote_names(local: &[FoundRepo], forge: &Forge) -> HashSet<String> {
    local
        .iter()
        .filter_map(|r| std::fs::read_to_string(r.path.join(".git").join("config")).ok())
        .flat_map(|config| {
            config.lines().filter_map(|l| remote_name(l, forge.host(), forge.nested())).collect::<Vec<_>>()
        })
        .collect()
}

fn remote_name(line: &str, host: &str, nested: bool) -> Option<String> {
    let url = line.trim().strip_prefix("url")?.trim_start().strip_prefix('=')?.trim();
    let (authority, path) = match url.split_once("://") {
        Some((_, rest)) => rest.split_once('/')?,
        None => url.split_once(':')?,
    };
    let found = authority.rsplit('@').next()?.split(':').next()?;
    if !found.eq_ignore_ascii_case(host.split(':').next().unwrap_or(host)) {
        return None;
    }
    let path = path.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let parts: Vec<&str> = path.split('/').collect();
    let ok = parts.len() >= 2 && (nested || parts.len() == 2) && parts.iter().all(|p| !p.is_empty());
    ok.then(|| path.to_lowercase())
}

/// `$XDG_CACHE_HOME/gitreel/github` (or `gitlab/<host>`), or the platform's usual cache folder.
fn cache_dir(forge: &Forge) -> Result<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .context("cannot find a cache folder; set XDG_CACHE_HOME")?;
    let base = base.join("gitreel");
    Ok(match forge {
        Forge::GitHub => base.join("github"),
        Forge::GitLab(host) => base.join("gitlab").join(host.replace(':', "_")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_well() {
        assert_eq!(size(840), "840 KB");
        assert_eq!(size(12 * 1024), "12 MB");
        assert_eq!(size(14_900_000), "14.2 GB");
    }

    #[test]
    fn reads_github_remotes() {
        let name = |line: &str| remote_name(line, "github.com", false);
        assert_eq!(name("\turl = git@github.com:Rafi/GitReel.git").as_deref(), Some("rafi/gitreel"));
        assert_eq!(name("url = https://github.com/a/b").as_deref(), Some("a/b"));
        assert_eq!(name("url = https://token@github.com/a/b.git/").as_deref(), Some("a/b"));
        assert_eq!(name("url = ssh://git@github.com/a/b.git").as_deref(), Some("a/b"));
        assert_eq!(name("url = https://github.com/a/b/c"), None);
        assert_eq!(name("url = https://gitlab.com/a/b.git"), None);
        assert_eq!(name("url = https://example.com/github.com/a/b"), None);
        assert_eq!(name("fetch = +refs/heads/*:refs/remotes/origin/*"), None);
    }

    #[test]
    fn reads_gitlab_remotes_with_subgroups() {
        let name = |line: &str| remote_name(line, "gitlab.example.com", true);
        assert_eq!(name("url = git@gitlab.example.com:Team/Sub/App.git").as_deref(), Some("team/sub/app"));
        assert_eq!(name("url = https://gitlab.example.com/a/b").as_deref(), Some("a/b"));
        assert_eq!(name("url = ssh://git@gitlab.example.com:2222/a/b/c.git").as_deref(), Some("a/b/c"));
        assert_eq!(name("url = https://gitlab.com/a/b"), None);
        assert_eq!(name("url = https://gitlab.example.com/a"), None);
        let with_port = remote_name("url = https://gitlab.example.com:8443/a/b.git", "gitlab.example.com:8443", true);
        assert_eq!(with_port.as_deref(), Some("a/b"));
    }

    #[test]
    fn gitlab_host_comes_from_the_flag_or_the_default() {
        assert_eq!(Forge::gitlab(Some("https://GitLab.Example.com/")), Forge::GitLab("gitlab.example.com".into()));
        if std::env::var_os("GITLAB_HOST").is_none() {
            assert_eq!(Forge::gitlab(None), Forge::GitLab("gitlab.com".into()));
            assert_eq!(Forge::gitlab(Some("")), Forge::GitLab("gitlab.com".into()));
        }
    }

    #[test]
    fn paginated_json_opens_up() {
        let items = json_items("[{\"a\":1},{\"a\":2}]\n[{\"a\":3}]").unwrap();
        assert_eq!(items.len(), 3);
        assert_eq!(json_items("{\"a\":1}\n{\"a\":2}\n").unwrap().len(), 2);
        assert!(json_items("").unwrap().is_empty());
    }
}
