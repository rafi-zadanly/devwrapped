//! The guided run: running `gitreel` in a terminal asks a few questions,
//! previews the year, then walks through making the cards.

use std::io::IsTerminal;
use std::path::{Path, PathBuf};

use anyhow::Result;
use dialoguer::theme::ColorfulTheme;
use dialoguer::{Completion, Confirm, Input, MultiSelect, Select};
use gitreel_core::{Date, Period};
use gitreel_render::Theme;

use crate::forge::Forge;
use crate::{ExportArgs, Format, ScanArgs, export, preview};

/// Scan options the user already gave as flags, so the interview skips them.
#[derive(Debug, Clone, Copy, Default)]
pub struct Given {
    pub root: bool,
    pub year: bool,
    pub emails: bool,
}

/// How private details reach the cards, in the order the question lists them.
const PRIVACY: [(&str, Privacy); 4] = [
    ("Ask me slide by slide", Privacy::Ask),
    ("Mask names: repos as z•••o, people as initials", Privacy::MaskNames),
    ("Redact: no names, messages or dates at all", Privacy::Redact),
    ("Show everything", Privacy::ShowAll),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Privacy {
    Ask,
    MaskNames,
    Redact,
    ShowAll,
}

/// True when both ends of the conversation are a person at a terminal.
pub fn can_ask() -> bool {
    std::io::stdin().is_terminal() && std::io::stderr().is_terminal()
}

pub fn run(scan: &ScanArgs, period: Period, given: Given) -> Result<()> {
    let ui = ColorfulTheme::default();
    preview::status("A few questions, then your cards. Nothing leaves this computer.\n");

    let mut scan = scan.clone();
    let mut period = period;
    if !given.root {
        let current = scan.root.iter().map(|r| r.display().to_string()).collect::<Vec<_>>().join(", ");
        let roots: String = Input::with_theme(&ui)
            .with_prompt("Folders with your repos (comma separated, Tab completes)")
            .default(current)
            .completion_with(&FolderCompletion)
            .validate_with(|text: &String| -> Result<(), String> {
                let roots = split_list(text);
                if roots.is_empty() {
                    return Err("Name at least one folder.".into());
                }
                match roots.iter().find(|r| !expand_home(r).is_dir()) {
                    Some(missing) => Err(format!("{missing} is not a folder.")),
                    None => Ok(()),
                }
            })
            .interact_text()?;
        scan.root = split_list(&roots).iter().map(|r| expand_home(r)).collect();
    }
    if !given.year {
        let today = Date::today_utc();
        let this_year = today.year;
        let year = Input::with_theme(&ui)
            .with_prompt("Year")
            .default(period.year_number())
            .validate_with(|y: &i32| -> Result<(), String> {
                // Git itself is from 2005.
                if (2005..=this_year).contains(y) {
                    Ok(())
                } else {
                    Err(format!("Pick a year from 2005 to {this_year}."))
                }
            })
            .interact_text()?;
        period = pick_period(&ui, year, today)?;
    }
    if !given.emails {
        let emails: String = Input::with_theme(&ui)
            .with_prompt("Other emails you commit with (comma separated, optional)")
            .allow_empty(true)
            .validate_with(|text: &String| -> Result<(), String> {
                match split_list(text).into_iter().find(|e| !e.contains('@')) {
                    Some(bad) => Err(format!("{bad} is not an email.")),
                    None => Ok(()),
                }
            })
            .interact_text()?;
        scan.emails.extend(split_list(&emails));
    }
    // Offered only when gh or glab is there to do it; --github and --gitlab
    // say how without them. The download is confirmed later, with sizes.
    if !scan.github && Forge::GitHub.installed() {
        scan.github = Confirm::with_theme(&ui)
            .with_prompt("Also look for your repos that are only on GitHub? (uses your gh login)")
            .default(false)
            .interact()?;
    }
    let gitlab = Forge::gitlab(None);
    if scan.gitlab.is_empty()
        && gitlab.installed()
        && Confirm::with_theme(&ui)
            .with_prompt("Also look for your repos that are only on GitLab? (uses your glab login)")
            .default(false)
            .interact()?
    {
        let hosts: String = Input::with_theme(&ui)
            .with_prompt("GitLab hosts (comma-separated)")
            .default(gitlab.host().to_string())
            .validate_with(|text: &String| -> Result<(), String> {
                let hosts = split_list(text);
                if hosts.is_empty() || hosts.iter().any(|h| h.contains(char::is_whitespace)) {
                    Err("Type hosts such as gitlab.com, gitlab.example.com.".into())
                } else {
                    Ok(())
                }
            })
            .interact_text()?;
        scan.gitlab = split_list(&hosts);
    }

    let (w, elapsed) = crate::scan_year(&scan, period)?;
    preview::print(&w, Some(elapsed));

    if !Confirm::with_theme(&ui).with_prompt("Make shareable cards?").default(true).interact()? {
        return Ok(());
    }

    let themes = Theme::all();
    let items: Vec<String> = themes.iter().map(|t| format!("{:<9} {}", t.id, t.description)).collect();
    let defaults: Vec<bool> = (0..themes.len()).map(|i| i == 0).collect();
    let picked = MultiSelect::with_theme(&ui)
        .with_prompt("Themes (space toggles, enter confirms)")
        .items(&items)
        .defaults(&defaults)
        .interact()?;
    let theme = if picked.is_empty() {
        vec![themes[0].id.to_string()]
    } else {
        picked.into_iter().map(|i| themes[i].id.to_string()).collect()
    };

    let labels: Vec<&str> = PRIVACY.iter().map(|(label, _)| *label).collect();
    let pick = Select::with_theme(&ui).with_prompt("Private details").items(&labels).default(0).interact()?;
    let privacy = PRIVACY[pick].1;

    let blocklist: String = Input::with_theme(&ui)
        .with_prompt("Words to always hide, like client names (comma separated, optional)")
        .allow_empty(true)
        .interact_text()?;
    let handle: String = Input::with_theme(&ui)
        .with_prompt("Your handle for the footer, like @ada (optional)")
        .allow_empty(true)
        .interact_text()?;
    let gif = Confirm::with_theme(&ui).with_prompt("Also make an animated story.gif?").default(true).interact()?;
    let video = Confirm::with_theme(&ui)
        .with_prompt("Also make story.mp4, a video for Reels, Stories or TikTok?")
        .default(true)
        .interact()?;
    let save_json =
        Confirm::with_theme(&ui).with_prompt("Also save every number as gitreel.json?").default(false).interact()?;
    let out: String = Input::with_theme(&ui)
        .with_prompt("Save to")
        .default(format!("gitreel-{}", w.period.slug()))
        .interact_text()?;

    let args = ExportArgs {
        out: Some(expand_home(&out)),
        theme,
        format: Format::Png,
        slides: Vec::new(),
        no_summary: false,
        gif,
        video,
        save_json,
        handle: Some(handle).filter(|h| !h.trim().is_empty()),
        redact: privacy == Privacy::Redact,
        mask_names: privacy == Privacy::MaskNames,
        blocklist: split_list(&blocklist),
        blocklist_file: None,
        show_private: privacy == Privacy::ShowAll,
        yes: false,
        no_tagline: false,
    };
    // The export asks the rest: which slides, and, slide by slide, consent.
    export::run(&w, &args)
}

/// The whole year, one quarter or one month of it. Defaults to the latest one that has begun.
fn pick_period(ui: &ColorfulTheme, year: i32, today: Date) -> Result<Period> {
    let span = Select::with_theme(ui)
        .with_prompt("How much of it")
        .items(["The whole year", "One quarter", "One month"])
        .default(0)
        .interact()?;
    let latest = if year == today.year { today.month } else { 12 };
    Ok(match span {
        1 => {
            let quarters: Vec<String> = (1..=latest.div_ceil(3)).map(|q| format!("Q{q} {year}")).collect();
            let q = Select::with_theme(ui)
                .with_prompt("Quarter")
                .items(&quarters)
                .default(quarters.len() - 1)
                .interact()?;
            Period::quarter(year, q as u8 + 1)
        }
        2 => {
            let months: Vec<String> = (0..usize::from(latest))
                .map(|m| format!("{} {year}", gitreel_core::date::long_month_name(m)))
                .collect();
            let m = Select::with_theme(ui).with_prompt("Month").items(&months).default(months.len() - 1).interact()?;
            Period::month(year, m as u8 + 1)
        }
        _ => Period::year(year),
    })
}

/// Typed paths do not go through a shell, so expand `~` here.
/// `home_dir` reads `HOME`, or the user profile on Windows.
pub(crate) fn expand_home(path: &str) -> PathBuf {
    let path = path.trim();
    let rest = match path.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with(['/', '\\']) => rest.trim_start_matches(['/', '\\']),
        _ => return PathBuf::from(path),
    };
    match std::env::home_dir() {
        Some(home) => home.join(rest),
        None => PathBuf::from(path),
    }
}

/// Tab in the folders question: completes the folder after the last comma,
/// like a shell. One match gets a trailing `/`; several get their common start.
struct FolderCompletion;

impl Completion for FolderCompletion {
    fn get(&self, input: &str) -> Option<String> {
        complete_folder(input, &std::env::current_dir().ok()?)
    }
}

fn complete_folder(input: &str, cwd: &Path) -> Option<String> {
    let start = input.rfind(',').map_or(0, |i| i + 1);
    let (done, typed) = input.split_at(start);
    let lead = &typed[..typed.len() - typed.trim_start().len()];
    let typed = typed.trim_start();
    let (dir, prefix) = match typed.rfind(['/', '\\']) {
        Some(i) => (&typed[..=i], &typed[i + 1..]),
        None => ("", typed),
    };
    let base = if dir.is_empty() { cwd.to_path_buf() } else { cwd.join(expand_home(dir)) };
    let mut names: Vec<String> = std::fs::read_dir(base)
        .ok()?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| e.file_name().into_string().ok())
        // Hidden folders only when asked for, as shells do.
        .filter(|name| name.starts_with(prefix) && (prefix.starts_with('.') || !name.starts_with('.')))
        .collect();
    names.sort();
    let first = names.first()?;
    let common = names.iter().fold(first.as_str(), |acc, name| {
        let len = acc.chars().zip(name.chars()).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum();
        &acc[..len]
    });
    let completed = if names.len() == 1 { format!("{common}/") } else { common.to_string() };
    (completed != prefix).then(|| format!("{done}{lead}{dir}{completed}"))
}

fn split_list(text: &str) -> Vec<String> {
    text.split(',').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_is_expanded_only_at_the_start() {
        let home = std::env::home_dir().expect("tests run with a home folder");
        assert_eq!(expand_home("~"), home);
        assert_eq!(expand_home(" ~/code "), home.join("code"));
        assert_eq!(expand_home("~\\code"), home.join("code"));
        assert_eq!(expand_home("~bob/code"), PathBuf::from("~bob/code"));
        assert_eq!(expand_home("./a~b"), PathBuf::from("./a~b"));
    }

    #[test]
    fn tab_completes_the_last_folder() {
        let tmp = tempfile::tempdir().unwrap();
        for dir in ["code", "codex", "work/api", ".hidden"] {
            std::fs::create_dir_all(tmp.path().join(dir)).unwrap();
        }
        std::fs::write(tmp.path().join("coffee.txt"), "").unwrap();
        let tab = |input: &str| complete_folder(input, tmp.path());
        assert_eq!(tab("c").as_deref(), Some("code"), "common start of code and codex; files are ignored");
        assert_eq!(tab("code"), None, "nothing more to add");
        assert_eq!(tab("w").as_deref(), Some("work/"));
        assert_eq!(tab("work/").as_deref(), Some("work/api/"));
        assert_eq!(tab("code, w").as_deref(), Some("code, work/"));
        assert_eq!(tab(".h").as_deref(), Some(".hidden/"));
        assert_eq!(tab("x"), None);
        let abs = format!("{}/wo", tmp.path().display());
        assert_eq!(tab(&abs), Some(format!("{}/work/", tmp.path().display())));
    }

    #[test]
    fn lists_drop_blanks() {
        assert_eq!(split_list(" a@x.com, ,b@y.com "), ["a@x.com", "b@y.com"]);
        assert!(split_list("").is_empty());
    }
}
