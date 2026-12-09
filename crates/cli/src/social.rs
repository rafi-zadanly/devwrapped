//! Cards to compare and show off: `share`, `versus`, `badge` and `team`.

use std::path::{Path, PathBuf};

use anstream::println;
use anstyle::Style;
use anyhow::{Context, Result, bail};
use dialoguer::theme::ColorfulTheme;
use dialoguer::{Confirm, Input, Select};
use gitreel_core::model::Wrapped;
use gitreel_core::team::{LEADERBOARD, TeamYear};
use gitreel_core::versus::{self, Side, Stats};
use gitreel_core::{Period, privacy};
use gitreel_render::{RenderOptions, Theme};

use crate::CardArgs;
use crate::export::{normalize_handle, resolve_themes};
use crate::interview::{expand_home, tilde};

const DIM: Style = Style::new().dimmed();
const BOLD: Style = Style::new().bold();

/// `out` is the file to write, or a folder to write it in.
pub fn share(w: &Wrapped, name: Option<&str>, out: Option<&Path>) -> Result<()> {
    let Some(name) = my_name(w, name) else { bail!("no name found in your git config; pass --name") };
    let stats = Stats::new(w, &name);
    let file = PathBuf::from(format!("gitreel-{}-{}.json", w.period.slug(), slug(&stats.name)));
    let path = match out {
        Some(dir) if dir.is_dir() => dir.join(file),
        Some(path) => path.to_path_buf(),
        None => file,
    };
    std::fs::write(&path, serde_json::to_string_pretty(&stats)? + "\n")
        .with_context(|| format!("cannot write {}", path.display()))?;
    println!("{BOLD}Wrote {}{BOLD:#}", path.display());
    println!(
        "{DIM}It holds your name ({}) and counts for {} only: no repo names, commit messages, emails or dates.{DIM:#}",
        stats.name,
        w.period.label()
    );
    println!("Send it to a friend. They run: gitreel versus {} {}", path.display(), w.period.flag());
    Ok(())
}

fn my_name(w: &Wrapped, name: Option<&str>) -> Option<String> {
    name.map(String::from).or_else(|| w.identity.name.clone()).filter(|n| !n.trim().is_empty())
}

/// Where a friend's share file usually lands: here, Downloads and Desktop.
fn share_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::current_dir().into_iter().collect();
    if let Some(home) = std::env::home_dir() {
        dirs.extend(["Downloads", "Desktop"].map(|d| home.join(d)));
    }
    dirs
}

/// Friends' share files for `period` in `dirs`, newest first. `me` leaves out your own.
fn find_share_files(dirs: &[PathBuf], period: &Period, me: Option<&str>) -> Vec<(PathBuf, Stats)> {
    let mut found: Vec<(std::time::SystemTime, PathBuf, Stats)> = dirs
        .iter()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_str().is_some_and(|n| n.starts_with("gitreel-") && n.ends_with(".json")))
        .filter(|e| e.metadata().is_ok_and(|m| m.is_file() && m.len() < 64 * 1024))
        .filter_map(|e| {
            let stats = Stats::parse(&std::fs::read_to_string(e.path()).ok()?).ok()?;
            let modified = e.metadata().and_then(|m| m.modified()).ok()?;
            Some((modified, e.path(), stats))
        })
        .filter(|(_, _, s)| s.covers() == period.slug() && me.is_none_or(|me| !s.name.eq_ignore_ascii_case(me.trim())))
        .collect();
    found.sort_by_key(|(modified, _, _)| std::cmp::Reverse(*modified));
    let mut seen = std::collections::HashSet::new();
    found.into_iter().filter(|(_, path, _)| seen.insert(path.clone())).map(|(_, path, stats)| (path, stats)).collect()
}

/// `gitreel versus` without a file: the friend's file nearby, or one the user
/// names. `None` when the user skips it.
pub fn pick_share_file(w: &Wrapped, name: Option<&str>, ask: bool) -> Result<Option<PathBuf>> {
    let found = find_share_files(&share_dirs(), &w.period, my_name(w, name).as_deref());
    let when = w.period.label();
    if !ask {
        return match found.as_slice() {
            [(path, _)] => Ok(Some(path.clone())),
            [] => bail!("found no share file for {when} here, in Downloads or on the Desktop; pass the file"),
            _ => {
                let paths: Vec<String> = found.iter().map(|(p, _)| tilde(p)).collect();
                bail!("found {} share files for {when}; pass one of: {}", found.len(), paths.join(", "))
            }
        };
    }
    let ui = ColorfulTheme::default();
    if !found.is_empty() {
        let mut items: Vec<String> = found.iter().map(|(p, s)| format!("{}  ({})", s.name, tilde(p))).collect();
        items.extend(["Another file…".into(), "Skip the versus card".into()]);
        let pick =
            Select::with_theme(&ui).with_prompt("Your friend's share file").items(&items).default(0).interact()?;
        if let Some((path, _)) = found.get(pick) {
            return Ok(Some(path.clone()));
        }
        if pick > found.len() {
            return Ok(None);
        }
    } else {
        crate::preview::status(&format!(
            "No share file for {when} here, in Downloads or on the Desktop. Your friend makes one with: gitreel share {}",
            w.period.flag()
        ));
    }
    let typed: String = Input::with_theme(&ui)
        .with_prompt("Path to your friend's share file (empty skips the versus card)")
        .allow_empty(true)
        .validate_with(|text: &String| -> Result<(), String> {
            if text.trim().is_empty() || expand_home(text).is_file() {
                Ok(())
            } else {
                Err(format!("{} is not a file. Leave it empty to skip.", text.trim()))
            }
        })
        .interact_text()?;
    Ok((!typed.trim().is_empty()).then(|| expand_home(&typed)))
}

pub fn versus(me: &Wrapped, file: &Path, name: Option<&str>, args: &CardArgs) -> Result<()> {
    let text = std::fs::read_to_string(file).with_context(|| format!("cannot read {}", file.display()))?;
    let friend = Stats::parse(&text).map_err(anyhow::Error::msg).with_context(|| file.display().to_string())?;
    let covers = friend.covers();
    if covers != me.period.slug() {
        let flag = if covers.contains("-q") {
            format!("--quarter {}", covers.to_uppercase())
        } else if covers.contains('-') {
            format!("--month {covers}")
        } else {
            format!("--year {covers}")
        };
        bail!(
            "{} is for {covers}; compare the same period with: gitreel versus {} {flag}",
            file.display(),
            file.display()
        );
    }
    let name = my_name(me, name).unwrap_or_else(|| "You".into());
    let mine = Stats::new(me, &name);

    let rows = versus::compare(&mine, &friend);
    println!();
    println!("{BOLD}{}{BOLD:#} vs {BOLD}{}{BOLD:#}  {DIM}{}{DIM:#}", mine.name, friend.name, me.period.label());
    for row in &rows {
        let mark = |side| if row.winner == Some(side) { "◀" } else { " " };
        println!(
            "  {:<16} {:>12} {} {} {:<12}",
            row.label,
            row.left,
            mark(Side::Left),
            mark(Side::Right).replace('◀', "▶"),
            row.right
        );
    }
    let (l, r) = versus::score(&rows);
    println!("  {BOLD}{l} – {r}{BOLD:#}");

    let stem = format!("versus-{}", slug(&friend.name));
    write_cards(&me.period, args, &stem, "png", |opts| gitreel_render::versus_svg(me, &mine, &friend, opts))
}

pub fn badge(w: &Wrapped, args: &CardArgs) -> Result<()> {
    write_cards(&w.period, args, "badge", "svg", |opts| gitreel_render::badge_svg(w, opts))?;
    println!(
        "{DIM}Copy badge.svg into your profile repo (github.com/<you>/<you>), then add to its README:{DIM:#}  ![My {} in git](badge.svg)",
        w.period.label()
    );
    Ok(())
}

/// People's names need a yes; otherwise the card shows initials.
pub fn team(mut team: TeamYear, args: &CardArgs, mask_names: bool, show_private: bool, ask: bool) -> Result<()> {
    let names_ok = if mask_names {
        false
    } else if show_private {
        true
    } else if ask {
        let mut shown: Vec<&str> = team.members.iter().take(LEADERBOARD).map(|m| m.name.as_str()).collect();
        shown.extend(team.awards.iter().map(|a| a.name.as_str()));
        shown.sort_unstable();
        shown.dedup();
        let n = shown.len();
        Confirm::with_theme(&ColorfulTheme::default())
            .with_prompt(format!("The team card shows the names of {n} people. Include them? (no shows initials)"))
            .default(false)
            .interact()?
    } else {
        eprintln!("Names shown as initials. Use --show-private to include them.");
        false
    };
    if !names_ok {
        team.rename(privacy::initials);
    }

    println!();
    let w = &team.wrapped;
    println!(
        "{BOLD}Team {}{BOLD:#}  {DIM}{} commits by {} people{DIM:#}",
        w.period.label(),
        w.totals.commits,
        team.members.len()
    );
    for m in team.members.iter().take(LEADERBOARD) {
        println!("  {:>6}  {}  {DIM}{}{DIM:#}", m.commits, m.name, m.archetype);
    }
    for a in &team.awards {
        println!("  {DIM}{}:{DIM:#} {}  {DIM}{}{DIM:#}", a.title, a.name, a.value);
    }
    write_cards(&w.period, args, "team", "png", |opts| gitreel_render::team_svg(&team, opts))
}

fn write_cards(
    period: &Period,
    args: &CardArgs,
    stem: &str,
    ext: &str,
    render: impl Fn(RenderOptions) -> String,
) -> Result<()> {
    let themes: Vec<&Theme> = resolve_themes(&args.theme)?;
    let out = args.out.clone().unwrap_or_else(|| PathBuf::from(format!("gitreel-{}", period.slug())));
    let handle = args.handle.as_deref().map(normalize_handle).filter(|h| h.len() > 1);
    let mut written = Vec::new();
    for theme in &themes {
        let dir = if themes.len() > 1 { out.join(theme.id) } else { out.clone() };
        std::fs::create_dir_all(&dir).with_context(|| format!("cannot create {}", dir.display()))?;
        let opts = RenderOptions { tagline: !args.no_tagline, handle: handle.as_deref(), ..RenderOptions::new(theme) };
        let svg = render(opts);
        let bytes = match ext {
            "svg" => gitreel_render::portable_svg(&svg)?.into_bytes(),
            _ => gitreel_render::png(&svg)?,
        };
        let path = dir.join(format!("{stem}.{ext}"));
        std::fs::write(&path, bytes).with_context(|| format!("cannot write {}", path.display()))?;
        written.push(path);
    }
    println!();
    for path in &written {
        println!("{BOLD}Wrote {}{BOLD:#}", path.display());
    }
    Ok(())
}

fn slug(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let s = s.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
    if s.is_empty() { "friend".into() } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_friends_share_files_for_the_same_period() {
        let tmp = tempfile::tempdir().unwrap();
        let write = |file: &str, name: &str, period: &str| {
            let json = format!(
                r#"{{"format":"gitreel-share/1","name":"{name}","year":2026,"period":"{period}","commits":1,"active_days":1,"longest_streak":1,"lines_added":1,"repos":1,"night_share":0,"weekend_share":0,"peak_hour":1,"top_language":null,"archetype_id":"x","archetype":"X"}}"#
            );
            std::fs::write(tmp.path().join(file), json).unwrap();
        };
        write("gitreel-2026-11-grace.json", "Grace", "2026-11");
        write("gitreel-2026-11-ada.json", "Ada", "2026-11");
        write("gitreel-2026-linus.json", "Linus", "");
        write("notes.json", "Ken", "2026-11");
        std::fs::write(tmp.path().join("gitreel-2026-11-broken.json"), "{").unwrap();
        let dirs = [tmp.path().to_path_buf()];
        let names = |period: Period, me| -> Vec<String> {
            find_share_files(&dirs, &period, me).into_iter().map(|(_, s)| s.name).collect()
        };
        let mut month = names(Period::month(2026, 11), Some("ada"));
        month.sort();
        assert_eq!(month, ["Grace"], "own file, other periods, other names and broken files are left out");
        assert_eq!(names(Period::year(2026), None), ["Linus"]);
    }

    #[test]
    fn names_become_file_names() {
        assert_eq!(slug("Ada Lovelace"), "ada-lovelace");
        assert_eq!(slug("../../etc"), "etc");
        assert_eq!(slug("✨"), "friend");
    }
}
