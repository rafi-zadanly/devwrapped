//! GitHub through `gh`.

use std::path::Path;

use anyhow::{Context, Result};

use super::{Account, Remotes, add_remote, cli, git_command, run_git};

fn gh(args: &[&str]) -> Result<String> {
    cli("gh", args)
}

pub(super) fn account() -> Result<Account> {
    let user = gh(&["api", "user", "--jq", r#".login + " " + (.id | tostring)"#])?;
    let (login, id) = user.trim().split_once(' ').context("unexpected answer from `gh api user`")?;
    let emails = vec![format!("{id}+{login}@users.noreply.github.com"), format!("{login}@users.noreply.github.com")];
    Ok(Account { login: login.to_string(), emails })
}

pub(super) fn remotes(year: i32) -> Result<Remotes> {
    let mut out = Remotes::new();
    let mut add = |text: String, credited: bool| {
        for (name, size) in text.lines().filter_map(|l| l.split_once('\t')) {
            add_remote(&mut out, name, size.trim().parse().unwrap_or(0), credited);
        }
    };

    let since = format!("{year}-01-01T00:00:00Z");
    let jq = format!(r#".[] | select(.pushed_at >= "{since}") | "\(.full_name)\t\(.size)""#);
    let url = "user/repos?affiliation=owner,collaborator,organization_member&per_page=100";
    add(gh(&["api", "--paginate", url, "--jq", &jq])?, false);

    let query = "query($from: DateTime!, $to: DateTime!) { viewer { contributionsCollection(from: $from, to: $to) { \
                 commitContributionsByRepository(maxRepositories: 100) { repository { nameWithOwner diskUsage } } } } }";
    let jq = r#".data.viewer.contributionsCollection.commitContributionsByRepository[].repository | "\(.nameWithOwner)\t\(.diskUsage // 0)""#;
    let (query, from, to) = (format!("query={query}"), format!("from={since}"), format!("to={year}-12-31T23:59:59Z"));
    add(gh(&["api", "graphql", "-f", &query, "-f", &from, "-f", &to, "--jq", jq])?, true);
    Ok(out)
}

/// `gh` answers git's credential questions, so private repos work over
/// HTTPS whatever protocol the user picked for gh.
pub(super) fn clone(full_name: &str, path: &Path, filter: &str, progress: &dyn Fn(&str)) -> Result<()> {
    let mut git = git_command(&super::Forge::GitHub);
    git.args(["clone", "--bare", "--progress", filter, &format!("https://github.com/{full_name}.git")]).arg(path);
    run_git(git, progress)
}
