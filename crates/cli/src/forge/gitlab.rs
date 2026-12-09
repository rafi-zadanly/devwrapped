//! GitLab through `glab`, on gitlab.com or a company's own host.

use std::collections::HashSet;
use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, Result};
use serde_json::Value;

use super::{Account, Remotes, add_remote, cli, json_items, run_git};

/// Pushed-to projects the user is not a member of cost one request each.
const MAX_LOOKUPS: usize = 30;

fn api(host: &str, endpoint: &str, paginate: bool) -> Result<Vec<Value>> {
    let mut args = vec!["api", endpoint, "--hostname", host];
    if paginate {
        args.push("--paginate");
    }
    json_items(&cli("glab", &args)?)
}

pub(super) fn account(host: &str) -> Result<Account> {
    let user = api(host, "user", false)?.into_iter().next().context("unexpected answer from `glab api user`")?;
    let login = user["username"].as_str().context("unexpected answer from `glab api user`")?.to_string();
    let mut emails = Vec::new();
    if let Some(id) = user["id"].as_u64() {
        let domain = host.split(':').next().unwrap_or(host);
        emails.push(format!("{id}-{login}@users.noreply.{domain}"));
    }
    for key in ["commit_email", "public_email", "email"] {
        if let Some(email) = user[key].as_str().filter(|e| e.contains('@')) {
            emails.push(email.to_string());
        }
    }
    Ok(Account { login, emails })
}

pub(super) fn remotes(host: &str, year: i32) -> Result<Remotes> {
    let since = format!("{year}-01-01T00:00:00Z");
    let projects =
        api(host, &format!("projects?membership=true&last_activity_after={since}&statistics=true&per_page=100"), true)?;
    // `after` and `before` are dates and leave the day itself out.
    let events = api(
        host,
        &format!("events?action=pushed&after={}-12-31&before={}-01-01&per_page=100", year - 1, year + 1),
        true,
    )?;
    let pushed: HashSet<u64> = events.iter().filter_map(|e| e["project_id"].as_u64()).collect();

    let mut out = Remotes::new();
    let mut seen = HashSet::new();
    for p in &projects {
        if let Some(id) = p["id"].as_u64() {
            seen.insert(id);
            add_project(&mut out, p, pushed.contains(&id));
        }
    }
    for id in pushed.iter().filter(|id| !seen.contains(id)).take(MAX_LOOKUPS) {
        if let Ok(found) = api(host, &format!("projects/{id}?statistics=true"), false) {
            found.iter().for_each(|p| add_project(&mut out, p, true));
        }
    }
    Ok(out)
}

fn add_project(out: &mut Remotes, project: &Value, credited: bool) {
    let Some(name) = project["path_with_namespace"].as_str() else { return };
    // Only members with Reporter access or more see statistics.
    let bytes = project["statistics"]["repository_size"].as_u64().unwrap_or(0);
    add_remote(out, name, bytes / 1024, credited);
}

/// `glab` clones with the protocol and credentials the user set up for it
/// (SSH, or HTTPS with glab's helper), so gitreel never handles a token.
pub(super) fn clone(host: &str, full_name: &str, path: &Path, filter: &str, progress: &dyn Fn(&str)) -> Result<()> {
    let mut glab = Command::new("glab");
    glab.args(["repo", "clone", full_name])
        .arg(path)
        .args(["--", "--bare", "--progress", filter])
        .env("GITLAB_HOST", host)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    run_git(glab, progress)
}
