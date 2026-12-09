//! Export: pick slides, confirm private details, then write images.

use std::collections::HashMap;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};

use anstream::println;
use anstyle::Style;
use anyhow::{Context, Result, bail};
use dialoguer::theme::ColorfulTheme;
use dialoguer::{Confirm, MultiSelect, Select};
use gitreel_core::model::Wrapped;
use gitreel_core::privacy::{self, Scanner};
use gitreel_core::slides::Sensitive;
use gitreel_core::{SlideKind, slides};
use gitreel_render::{RenderOptions, SummaryShape, Theme};
use rayon::prelude::*;

use crate::{ExportArgs, Format};

const DIM: Style = Style::new().dimmed();
const BOLD: Style = Style::new().bold();

pub fn run(w: &Wrapped, args: &ExportArgs) -> Result<()> {
    let themes = resolve_themes(&args.theme)?;
    let interactive = !args.yes && std::io::stdin().is_terminal() && std::io::stderr().is_terminal();
    let ui = ColorfulTheme::default();

    // Automatic scanner first: secrets never reach an image, whatever the user picks.
    let mut base = w.clone();
    let scanner = Scanner::new(&blocklist(args)?);
    let masked = scanner.scrub(&mut base);
    if args.redact {
        privacy::redact(&mut base);
    } else if args.mask_names {
        privacy::mask_names(&mut base);
    }

    let chosen = choose_slides(&base, args, interactive, &ui)?;

    if interactive && !args.redact && chosen.contains(&SlideKind::Words) {
        pick_desperate(&mut base, &ui)?;
    }

    let consent = ask_consent(&base, &chosen, args, interactive, &ui)?;

    // Apply each slide's privacy choice. A slide whose story is a hidden name
    // (repos, collaborators) has nothing left to show and is skipped.
    let mut prepared: Vec<(SlideKind, Wrapped)> = Vec::new();
    let mut skipped = Vec::new();
    for kind in &chosen {
        let mut data = base.clone();
        if !consent.get(kind).copied().unwrap_or(true) {
            hide_private(&mut data, args.mask_names);
        }
        if kind.is_available(&data) {
            prepared.push((*kind, data));
        } else {
            skipped.push(kind.title(w.period.span));
        }
    }
    if !skipped.is_empty() {
        let verb = if skipped.len() == 1 { "it only shows" } else { "they only show" };
        eprintln!("Skipped {} because {verb} private names.", skipped.join(", "));
    }
    if prepared.is_empty() {
        bail!("no slides left to export");
    }

    let out = args.out.clone().unwrap_or_else(|| PathBuf::from(format!("gitreel-{}", w.period.slug())));
    let handle = args.handle.as_deref().map(normalize_handle).filter(|h| h.len() > 1);
    let mut jobs: Vec<(PathBuf, String)> = Vec::new();
    let mut gifs: Vec<(PathBuf, Vec<String>)> = Vec::new();
    let mut videos: Vec<(PathBuf, Vec<String>)> = Vec::new();
    for theme in &themes {
        let dir = if themes.len() > 1 { out.join(theme.id) } else { out.clone() };
        let opts = RenderOptions { tagline: !args.no_tagline, handle: handle.as_deref(), ..RenderOptions::new(theme) };
        let mut story = Vec::new();
        for (i, (kind, data)) in prepared.iter().enumerate() {
            let svg = gitreel_render::slide_svg(data, *kind, i, prepared.len(), opts);
            if args.gif || args.video {
                story.push(svg.clone());
            }
            jobs.push((dir.join(format!("{:02}-{}", i + 1, kind.id())), svg));
        }
        if args.video {
            videos.push((dir.join("story.mp4"), story.clone()));
        }
        if args.gif {
            gifs.push((dir.join("story.gif"), story));
        }
        if !args.no_summary {
            let mut data = base.clone();
            let names_ok = args.show_private || args.mask_names;
            if !consent.get(&SlideKind::Repos).copied().unwrap_or(names_ok) {
                privacy::hide_repo_names(&mut data);
            }
            for (shape, name) in [(SummaryShape::Portrait, "summary"), (SummaryShape::Wide, "summary-wide")] {
                jobs.push((dir.join(name), gitreel_render::summary_svg(&data, shape, opts)));
            }
        }
    }

    for dir in jobs.iter().filter_map(|(p, _)| p.parent()) {
        std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    }
    let mut written: Vec<PathBuf> = jobs
        .par_iter()
        .map(|(stem, svg)| write(stem, svg, args.format))
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .flatten()
        .collect();
    // The song uses counts only (commits per week, peak hour, mood), never names or messages.
    let music = (!args.no_music).then(|| gitreel_render::Soundtrack::compose(&base));
    if !videos.is_empty() {
        crate::preview::status(if music.is_some() {
            "Encoding story.mp4 with its soundtrack…"
        } else {
            "Encoding story.mp4…"
        });
    }
    let stories = gifs.iter().map(|g| (g, false)).chain(videos.iter().map(|v| (v, true))).collect::<Vec<_>>();
    let story_paths = stories
        .par_iter()
        .map(|((path, story), video)| {
            let bytes = if *video {
                gitreel_render::story_mp4(story, music.as_ref())?
            } else {
                gitreel_render::story_gif(story)?
            };
            std::fs::write(path, bytes).with_context(|| format!("cannot write {}", path.display()))?;
            Ok(path.clone())
        })
        .collect::<Result<Vec<_>>>()?;
    written.extend(story_paths);
    if args.save_json {
        let mut data = base.clone();
        if consent.values().any(|ok| !ok) {
            hide_private(&mut data, args.mask_names);
        }
        std::fs::create_dir_all(&out).with_context(|| format!("cannot create {}", out.display()))?;
        let path = out.join("gitreel.json");
        std::fs::write(&path, serde_json::to_string_pretty(&data)? + "\n")
            .with_context(|| format!("cannot write {}", path.display()))?;
        written.push(path);
    }

    println!();
    println!("{BOLD}Wrote {} file(s) to {}{BOLD:#}", written.len(), out.display());
    for path in written.iter().take(12) {
        println!("  {DIM}{}{DIM:#}", path.display());
    }
    if written.len() > 12 {
        println!("  {DIM}… and {} more{DIM:#}", written.len() - 12);
    }
    if masked > 0 {
        println!("{DIM}Masked {masked} risky detail(s): URLs, emails, tokens, ticket ids or blocked words.{DIM:#}");
    }
    if args.redact {
        println!("{DIM}Redacted: no repo names, file paths, commit messages, people or dates on the cards.{DIM:#}");
    } else if args.mask_names {
        println!("{DIM}Masked names: repos and files as z•••o, people as initials.{DIM:#}");
    }
    println!("{DIM}Share them and tag #gitreel.{DIM:#}");
    Ok(())
}

pub(crate) fn resolve_themes(ids: &[String]) -> Result<Vec<&'static Theme>> {
    if ids.iter().any(|t| t.eq_ignore_ascii_case("all")) {
        return Ok(Theme::all().iter().collect());
    }
    let mut out = Vec::new();
    for id in ids {
        let Some(theme) = Theme::by_id(id.trim()) else {
            let known: Vec<&str> = Theme::all().iter().map(|t| t.id).collect();
            bail!("unknown theme `{id}`. Choose from: {}, all", known.join(", "));
        };
        if !out.iter().any(|t: &&Theme| t.id == theme.id) {
            out.push(theme);
        }
    }
    Ok(out)
}

fn choose_slides(w: &Wrapped, args: &ExportArgs, interactive: bool, ui: &ColorfulTheme) -> Result<Vec<SlideKind>> {
    let available = slides::available(w);
    if !args.slides.is_empty() {
        let mut chosen = Vec::new();
        for id in &args.slides {
            let Some(kind) = SlideKind::from_id(id.trim()) else {
                let ids: Vec<&str> = SlideKind::ALL.iter().map(|k| k.id()).collect();
                bail!("unknown slide `{id}`. Choose from: {}", ids.join(", "));
            };
            if !available.contains(&kind) {
                eprintln!("skipping `{id}`: not enough data for this slide");
            } else if !chosen.contains(&kind) {
                chosen.push(kind);
            }
        }
        // Keep story order regardless of how they were typed.
        chosen.sort_by_key(|k| SlideKind::ALL.iter().position(|x| x == k));
        if chosen.is_empty() {
            bail!("none of the requested slides have data");
        }
        return Ok(chosen);
    }
    if !interactive {
        return Ok(available);
    }
    let items: Vec<String> = available.iter().map(|k| k.title(w.period.span).to_string()).collect();
    let picked = MultiSelect::with_theme(ui)
        .with_prompt("Slides to export (space toggles, enter confirms)")
        .items(&items)
        .defaults(&vec![true; items.len()])
        .interact()?;
    if picked.is_empty() {
        bail!("no slides selected");
    }
    Ok(picked.into_iter().map(|i| available[i]).collect())
}

fn blocklist(args: &ExportArgs) -> Result<Vec<String>> {
    let mut words = args.blocklist.clone();
    if let Some(path) = &args.blocklist_file {
        let text = std::fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
        words.extend(text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(String::from));
    }
    Ok(words)
}

fn pick_desperate(w: &mut Wrapped, ui: &ColorfulTheme) -> Result<()> {
    let candidates = &w.words.desperate_candidates;
    if candidates.len() < 2 {
        return Ok(());
    }
    let items: Vec<String> = candidates.iter().map(|m| format!("“{}”  ({})", m.subject, m.clock)).collect();
    let pick = Select::with_theme(ui)
        .with_prompt("Most desperate commit (pick the one to feature)")
        .items(&items)
        .default(0)
        .interact()?;
    w.words.desperate = Some(candidates[pick].clone());
    Ok(())
}

/// Ask, slide by slide, whether private details may appear on the image.
fn ask_consent(
    w: &Wrapped,
    chosen: &[SlideKind],
    args: &ExportArgs,
    interactive: bool,
    ui: &ColorfulTheme,
) -> Result<HashMap<SlideKind, bool>> {
    let mut consent = HashMap::new();
    let mut masked_slides = Vec::new();
    for kind in chosen {
        let mut details = kind.sensitive_details(w);
        if args.mask_names {
            // Names are already masked; only commit messages still need a yes.
            details.retain(|d| matches!(d, Sensitive::Message(_)));
        }
        if details.is_empty() || args.redact {
            continue;
        }
        let allow = if args.show_private {
            true
        } else if interactive {
            let list: Vec<String> = details.iter().map(ToString::to_string).collect();
            Confirm::with_theme(ui)
                .with_prompt(format!(
                    "“{}” shows {}. Include on the image?",
                    kind.title(w.period.span),
                    list.join(", ")
                ))
                .default(false)
                .interact()?
        } else {
            false
        };
        if !allow {
            masked_slides.push(kind.title(w.period.span));
        }
        consent.insert(*kind, allow);
    }
    if !interactive && !masked_slides.is_empty() {
        eprintln!("Private details left out of: {}. Use --show-private to include them.", masked_slides.join(", "));
    }
    Ok(consent)
}

/// `ada` and ` @ada ` both become `@ada`.
pub(crate) fn normalize_handle(raw: &str) -> String {
    format!("@{}", raw.trim().trim_start_matches('@'))
}

/// Hide what a slide's "no" covers. Masked names were already made safe, so
/// with `names_masked` only the commit messages go.
fn hide_private(w: &mut Wrapped, names_masked: bool) {
    privacy::hide_messages(w);
    if !names_masked {
        privacy::hide_repo_names(w);
        privacy::hide_people(w);
    }
}

fn write(stem: &Path, svg: &str, format: Format) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    if matches!(format, Format::Png | Format::Both) {
        let path = stem.with_extension("png");
        let png = gitreel_render::png(svg)?;
        std::fs::write(&path, png).with_context(|| format!("cannot write {}", path.display()))?;
        out.push(path);
    }
    if matches!(format, Format::Svg | Format::Both) {
        let path = stem.with_extension("svg");
        let portable = gitreel_render::portable_svg(svg)?;
        std::fs::write(&path, portable).with_context(|| format!("cannot write {}", path.display()))?;
        out.push(path);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::normalize_handle;

    #[test]
    fn handles_get_one_at_sign() {
        assert_eq!(normalize_handle("ada"), "@ada");
        assert_eq!(normalize_handle(" @ada "), "@ada");
        assert_eq!(normalize_handle("@@ada"), "@ada");
    }
}
