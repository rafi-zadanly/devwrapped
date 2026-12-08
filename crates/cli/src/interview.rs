//! The guided run: running `gitreel` in a terminal asks a few questions,
//! previews the year, then walks through making the cards.

use std::io::IsTerminal;
use std::path::PathBuf;

use anyhow::Result;
use dialoguer::theme::ColorfulTheme;
use dialoguer::{Confirm, Input, MultiSelect, Select};
use gitreel_core::Date;
use gitreel_render::Theme;

use crate::{ExportArgs, Format, ScanArgs, export, github, preview};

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

pub fn run(scan: &ScanArgs, year: i32, given: Given) -> Result<()> {
    let ui = ColorfulTheme::default();
    preview::status("A few questions, then your cards. Nothing leaves this computer.\n");

    let mut scan = scan.clone();
    let mut year = year;
    if !given.root {
        let current = scan.root.iter().map(|r| r.display().to_string()).collect::<Vec<_>>().join(", ");
        let roots: String = Input::with_theme(&ui)
            .with_prompt("Folders with your repos (comma separated)")
            .default(current)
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
        let this_year = Date::today_utc().year;
        year = Input::with_theme(&ui)
            .with_prompt("Year")
            .default(year)
            .validate_with(|y: &i32| -> Result<(), String> {
                // Git itself is from 2005.
                if (2005..=this_year).contains(y) {
                    Ok(())
                } else {
                    Err(format!("Pick a year from 2005 to {this_year}."))
                }
            })
            .interact_text()?;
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
    // Offered only when gh is there to do it; --github says how without it.
    // The download itself is confirmed later, with the list and the size.
    if !scan.github && github::gh_installed() {
        scan.github = Confirm::with_theme(&ui)
            .with_prompt("Also look for your repos that are only on GitHub? (uses your gh login)")
            .default(false)
            .interact()?;
    }

    let (w, elapsed) = crate::scan_year(&scan, year)?;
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
    let out: String =
        Input::with_theme(&ui).with_prompt("Save to").default(format!("gitreel-{}", w.year)).interact_text()?;

    let args = ExportArgs {
        out: Some(expand_home(&out)),
        theme,
        format: Format::Png,
        slides: Vec::new(),
        no_summary: false,
        gif,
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
    fn lists_drop_blanks() {
        assert_eq!(split_list(" a@x.com, ,b@y.com "), ["a@x.com", "b@y.com"]);
        assert!(split_list("").is_empty());
    }
}
