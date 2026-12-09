//! `gitreel update`: replace this binary with the latest release.
//!
//! It runs the same install script as the README, which checks the download
//! against the release's SHA256SUMS, into the folder this binary is in.
//!
//! The guided run also asks GitHub for the latest version number before its
//! first question, and offers the update when there is one. That request
//! sends nothing about the user; `GITREEL_NO_UPDATE_CHECK=1` turns it off.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use dialoguer::Confirm;
use dialoguer::theme::ColorfulTheme;

use crate::preview;

const REPO: &str = "rafi-zadanly/gitreel";
const CURRENT: &str = env!("CARGO_PKG_VERSION");
/// Set to anything to skip the check at the start of the guided run.
const SKIP_CHECK: &str = "GITREEL_NO_UPDATE_CHECK";
/// The check must not hold up the guided run on a slow network.
const CHECK_SECONDS: u32 = 2;
const UPDATE_SECONDS: u32 = 15;

pub fn run() -> Result<()> {
    let latest = latest_version()?;
    if !is_newer(&latest) {
        preview::status(&format!("gitreel {CURRENT} is up to date."));
        return Ok(());
    }
    update_to(&latest)?;
    Ok(())
}

/// Before the guided run: offer a newer release, and after updating, start
/// the new binary with the same arguments. Without a network, or when the
/// update fails, the run goes on with this version.
pub fn offer(ui: &ColorfulTheme) -> Result<()> {
    if std::env::var_os(SKIP_CHECK).is_some() {
        return Ok(());
    }
    let Some(latest) = api_version(CHECK_SECONDS).filter(|v| is_newer(v)) else {
        return Ok(());
    };
    let wanted = Confirm::with_theme(ui)
        .with_prompt(format!("gitreel {latest} is out (you have {CURRENT}). Update before you start?"))
        .default(true)
        .interact()?;
    if !wanted {
        return Ok(());
    }
    match update_to(&latest) {
        Ok(exe) => {
            preview::status("Starting the new gitreel…\n");
            let status = Command::new(&exe)
                .args(std::env::args_os().skip(1))
                .env(SKIP_CHECK, "1")
                .status()
                .with_context(|| format!("cannot start {}", exe.display()))?;
            std::process::exit(status.code().unwrap_or(1));
        }
        Err(e) => {
            preview::status(&format!("Could not update: {e:#}. Going on with gitreel {CURRENT}.\n"));
            Ok(())
        }
    }
}

/// Install `latest` over this binary. Returns the binary's path.
fn update_to(latest: &str) -> Result<PathBuf> {
    let exe = std::env::current_exe().and_then(|p| p.canonicalize()).context("cannot find this gitreel binary")?;
    let dir = exe.parent().context("the gitreel binary has no folder")?;
    preview::status(&format!("Updating gitreel {CURRENT} → {latest} in {}…", dir.display()));
    install(&exe, dir)?;
    preview::status(&format!("What changed: https://github.com/{REPO}/releases/tag/v{latest}"));
    Ok(exe)
}

fn is_newer(version: &str) -> bool {
    parse(version) > parse(CURRENT)
}

/// The newest release version. The API answers first: the `releases/latest`
/// redirect can lag a new release by many minutes.
fn latest_version() -> Result<String> {
    if let Some(version) = api_version(UPDATE_SECONDS) {
        return Ok(version);
    }
    let url = format!("https://github.com/{REPO}/releases/latest");
    let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let effective = curl(&["-fsSLI", "-o", null, "-w", "%{url_effective}", &url])
        .context("cannot reach GitHub to check for a new version; gitreel update needs curl")?;
    let tag = effective.rsplit("/tag/").next().filter(|_| effective.contains("/tag/"));
    tag.and_then(|t| t.trim().strip_prefix('v')).map(String::from).context("no gitreel release found")
}

/// The latest release's version from the GitHub API, if it answers in time.
fn api_version(max_seconds: u32) -> Option<String> {
    let api = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let max_time = max_seconds.to_string();
    let accept = "Accept: application/vnd.github+json";
    let body = curl(&["-fsSL", "--max-time", &max_time, "-H", accept, &api])?;
    let json: serde_json::Value = serde_json::from_str(&body).ok()?;
    json["tag_name"].as_str()?.strip_prefix('v').map(String::from)
}

fn curl(args: &[&str]) -> Option<String> {
    let output = Command::new("curl").args(args).output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// `0.4.10` as `(0, 4, 10)`, so versions compare as numbers.
fn parse(version: &str) -> Vec<u64> {
    version.split('.').map(|part| part.parse().unwrap_or(0)).collect()
}

#[cfg(not(windows))]
fn install(_exe: &Path, dir: &Path) -> Result<()> {
    let url = format!("https://raw.githubusercontent.com/{REPO}/main/install.sh");
    let script = Command::new("curl").args(["-fsSL", &url]).output().context("gitreel update needs curl")?;
    if !script.status.success() {
        bail!("cannot download the install script from {url}");
    }
    let mut sh = Command::new("sh").env("GITREEL_INSTALL_DIR", dir).stdin(std::process::Stdio::piped()).spawn()?;
    std::io::Write::write_all(sh.stdin.as_mut().context("cannot start sh")?, &script.stdout)?;
    if !sh.wait()?.success() {
        bail!("the update did not finish; gitreel was not changed");
    }
    Ok(())
}

/// Windows cannot overwrite a running .exe but can rename it, so the old
/// binary moves aside first and comes back if the install fails.
#[cfg(windows)]
fn install(exe: &Path, dir: &Path) -> Result<()> {
    let old = exe.with_extension("exe.old");
    let _ = std::fs::remove_file(&old); // left over from the last update
    std::fs::rename(exe, &old).context("cannot move the running gitreel.exe aside")?;
    let url = format!("https://raw.githubusercontent.com/{REPO}/main/install.ps1");
    let status = Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &format!("irm {url} | iex")])
        .env("GITREEL_INSTALL_DIR", dir)
        .status();
    if !status.is_ok_and(|s| s.success()) || !exe.exists() {
        let _ = std::fs::rename(&old, exe);
        bail!("the update did not finish; gitreel was not changed");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{CURRENT, is_newer, parse};

    #[test]
    fn only_a_later_release_is_offered() {
        assert!(is_newer("999.0.0"));
        assert!(!is_newer(CURRENT));
        assert!(!is_newer("0.1.0"));
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(parse("0.4.10") > parse("0.4.9"));
        assert!(parse("1.0.0") > parse("0.99.0"));
        assert_eq!(parse("0.4.0"), parse("0.4.0"));
    }
}
