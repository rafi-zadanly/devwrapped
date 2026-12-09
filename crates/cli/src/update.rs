//! `gitreel update`: replace this binary with the latest release.
//!
//! It runs the same install script as the README, which checks the download
//! against the release's SHA256SUMS, into the folder this binary is in. Like
//! `--github`, this goes online only because the user asked for it.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::preview;

const REPO: &str = "rafi-zadanly/gitreel";

pub fn run() -> Result<()> {
    let current = env!("CARGO_PKG_VERSION");
    let latest = latest_version()?;
    if parse(&latest) <= parse(current) {
        preview::status(&format!("gitreel {current} is up to date."));
        return Ok(());
    }
    let exe = std::env::current_exe().and_then(|p| p.canonicalize()).context("cannot find this gitreel binary")?;
    let dir = exe.parent().context("the gitreel binary has no folder")?;
    preview::status(&format!("Updating gitreel {current} → {latest} in {}…", dir.display()));
    install(&exe, dir)?;
    preview::status(&format!("What changed: https://github.com/{REPO}/releases/tag/v{latest}"));
    Ok(())
}

/// The newest release version. The API answers first: the `releases/latest`
/// redirect can lag a new release by many minutes.
fn latest_version() -> Result<String> {
    let api = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let from_api = curl(&["-fsSL", "-H", "Accept: application/vnd.github+json", &api]).and_then(|body| {
        let json: serde_json::Value = serde_json::from_str(&body).ok()?;
        json["tag_name"].as_str()?.strip_prefix('v').map(String::from)
    });
    if let Some(version) = from_api {
        return Ok(version);
    }
    let url = format!("https://github.com/{REPO}/releases/latest");
    let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let effective = curl(&["-fsSLI", "-o", null, "-w", "%{url_effective}", &url])
        .context("cannot reach GitHub to check for a new version; gitreel update needs curl")?;
    let tag = effective.rsplit("/tag/").next().filter(|_| effective.contains("/tag/"));
    tag.and_then(|t| t.trim().strip_prefix('v')).map(String::from).context("no gitreel release found")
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
    use super::parse;

    #[test]
    fn versions_compare_as_numbers() {
        assert!(parse("0.4.10") > parse("0.4.9"));
        assert!(parse("1.0.0") > parse("0.99.0"));
        assert_eq!(parse("0.4.0"), parse("0.4.0"));
    }
}
