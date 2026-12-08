//! Cards to compare and show off: `share`, `versus`, `badge` and `team`.

use std::path::{Path, PathBuf};

use anstream::println;
use anstyle::Style;
use anyhow::{Context, Result, bail};
use dialoguer::Confirm;
use dialoguer::theme::ColorfulTheme;
use gitreel_core::model::Wrapped;
use gitreel_core::privacy;
use gitreel_core::team::{LEADERBOARD, TeamYear};
use gitreel_core::versus::{self, Side, Stats};
use gitreel_render::{RenderOptions, Theme};

use crate::CardArgs;
use crate::export::{normalize_handle, resolve_themes};

const DIM: Style = Style::new().dimmed();
const BOLD: Style = Style::new().bold();

/// `gitreel share`: write the numbers a friend needs for `gitreel versus`.
pub fn share(w: &Wrapped, name: Option<&str>, out: Option<&Path>) -> Result<()> {
    let name = name.map(String::from).or_else(|| w.identity.name.clone()).filter(|n| !n.trim().is_empty());
    let Some(name) = name else { bail!("no name found in your git config; pass --name") };
    let stats = Stats::new(w, &name);
    let path = out
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from(format!("gitreel-{}-{}.json", w.year, slug(&stats.name))));
    std::fs::write(&path, serde_json::to_string_pretty(&stats)? + "\n")
        .with_context(|| format!("cannot write {}", path.display()))?;
    println!("{BOLD}Wrote {}{BOLD:#}", path.display());
    println!(
        "{DIM}It holds your name ({}) and yearly counts only: no repo names, commit messages, emails or dates.{DIM:#}",
        stats.name
    );
    println!("Send it to a friend. They run: gitreel versus {}", path.display());
    Ok(())
}

/// `gitreel versus FILE`: one card, you against the friend who sent FILE.
pub fn versus(me: &Wrapped, file: &Path, name: Option<&str>, args: &CardArgs) -> Result<()> {
    let text = std::fs::read_to_string(file).with_context(|| format!("cannot read {}", file.display()))?;
    let friend = Stats::parse(&text).map_err(anyhow::Error::msg).with_context(|| file.display().to_string())?;
    if friend.year != me.year {
        bail!(
            "{} is for {}; compare the same year with: gitreel versus {} --year {}",
            file.display(),
            friend.year,
            file.display(),
            friend.year
        );
    }
    let name = name.map(String::from).or_else(|| me.identity.name.clone()).unwrap_or_else(|| "You".into());
    let mine = Stats::new(me, &name);

    let rows = versus::compare(&mine, &friend);
    println!();
    println!("{BOLD}{}{BOLD:#} vs {BOLD}{}{BOLD:#}  {DIM}{}{DIM:#}", mine.name, friend.name, me.year);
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
    write_cards(me.year, args, &stem, "png", |opts| gitreel_render::versus_svg(me, &mine, &friend, opts))
}

/// `gitreel badge`: a small SVG for a GitHub profile README.
pub fn badge(w: &Wrapped, args: &CardArgs) -> Result<()> {
    write_cards(w.year, args, "badge", "svg", |opts| gitreel_render::badge_svg(w, opts))?;
    println!("{DIM}Add it to your profile README:{DIM:#}  ![My {} in git](badge.svg)", w.year);
    Ok(())
}

/// `gitreel team`: everyone in the scanned repos. Names are people's own, so
/// they need a yes; otherwise the card shows initials.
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
        w.year,
        w.totals.commits,
        team.members.len()
    );
    for m in team.members.iter().take(LEADERBOARD) {
        println!("  {:>6}  {}  {DIM}{}{DIM:#}", m.commits, m.name, m.archetype);
    }
    for a in &team.awards {
        println!("  {DIM}{}:{DIM:#} {}  {DIM}{}{DIM:#}", a.title, a.name, a.value);
    }
    write_cards(w.year, args, "team", "png", |opts| gitreel_render::team_svg(&team, opts))
}

/// Render one card per theme and write it as `<stem>.<ext>` (png or svg).
fn write_cards(
    year: i32,
    args: &CardArgs,
    stem: &str,
    ext: &str,
    render: impl Fn(RenderOptions) -> String,
) -> Result<()> {
    let themes: Vec<&Theme> = resolve_themes(&args.theme)?;
    let out = args.out.clone().unwrap_or_else(|| PathBuf::from(format!("gitreel-{year}")));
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

/// `Ada Lovelace` becomes `ada-lovelace`, for file names.
fn slug(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let s = s.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
    if s.is_empty() { "friend".into() } else { s }
}

#[cfg(test)]
mod tests {
    use super::slug;

    #[test]
    fn names_become_file_names() {
        assert_eq!(slug("Ada Lovelace"), "ada-lovelace");
        assert_eq!(slug("../../etc"), "etc");
        assert_eq!(slug("✨"), "friend");
    }
}
