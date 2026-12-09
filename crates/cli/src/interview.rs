//! The guided run: running `gitreel` in a terminal asks a few questions,
//! previews the year, then makes the cards the user picks.

use std::io::IsTerminal;
use std::path::{Path, PathBuf};

use anyhow::Result;
use dialoguer::theme::ColorfulTheme;
use dialoguer::{Completion, Confirm, Input, MultiSelect, Select};
use gitreel_core::model::Wrapped;
use gitreel_core::period::Span;
use gitreel_core::{Date, Period};
use gitreel_render::Theme;

use crate::answers::{self, Answers};
use crate::forge::Forge;
use crate::{CardArgs, ExportArgs, Format, ScanArgs, export, preview, social};

/// Scan options the user already gave as flags, so the interview skips them.
#[derive(Debug, Clone, Copy, Default)]
pub struct Given {
    pub root: bool,
    pub year: bool,
    pub emails: bool,
}

/// How private details reach the cards, in the order the question lists them.
const PRIVACY: [(&str, &str, Privacy); 4] = [
    ("ask", "Ask me slide by slide", Privacy::Ask),
    ("mask-names", "Mask names: repos as z•••o, people as initials", Privacy::MaskNames),
    ("redact", "Redact: no names, messages or dates at all", Privacy::Redact),
    ("show-all", "Show everything", Privacy::ShowAll),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Privacy {
    Ask,
    MaskNames,
    Redact,
    ShowAll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Make {
    Story,
    Badge,
    Versus,
    Share,
    Team,
}

const MAKE: [(&str, &str, Make); 5] = [
    ("story", "Story cards: slides and summary, with GIF and video if you like", Make::Story),
    ("badge", "Badge for your GitHub profile README", Make::Badge),
    ("versus", "Versus card against a friend's share file", Make::Versus),
    ("share", "Share file, so a friend can make a versus card with you", Make::Share),
    ("team", "Team card for everyone who committed to these repos", Make::Team),
];

/// Everything the answers decided: what the run makes, and the command that makes it again.
struct Plan {
    scan: ScanArgs,
    period: Period,
    make: Vec<Make>,
    export: ExportArgs,
    versus: Option<PathBuf>,
}

/// True when both ends of the conversation are a person at a terminal.
pub fn can_ask() -> bool {
    std::io::stdin().is_terminal() && std::io::stderr().is_terminal()
}

pub fn run(scan: &ScanArgs, period: Period, given: Given) -> Result<()> {
    let ui = ColorfulTheme::default();
    let memory = answers::path();
    let saved = memory.as_deref().map(answers::load).unwrap_or_default();
    let mut next = saved.clone();
    preview::status("A few questions, then your cards. Nothing leaves this computer.\n");

    let mut scan = scan.clone();
    let mut period = period;
    if !given.root {
        // A remembered folder may be gone; a default that fails the check could not be accepted.
        let remembered: Vec<&String> = saved.roots.iter().filter(|r| expand_home(r).is_dir()).collect();
        let current = if remembered.is_empty() {
            scan.root.iter().map(|r| r.display().to_string()).collect::<Vec<_>>().join(", ")
        } else {
            remembered.iter().map(|r| r.as_str()).collect::<Vec<_>>().join(", ")
        };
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
        next.roots = split_list(&roots);
        scan.root = next.roots.iter().map(|r| expand_home(r)).collect();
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
        period = pick_period(&ui, year, today, &saved.span)?;
        next.span = period.noun().to_string();
    }
    if !given.emails {
        let emails: String = Input::with_theme(&ui)
            .with_prompt("Other emails you commit with (comma separated, optional)")
            .with_initial_text(saved.emails.join(", "))
            .allow_empty(true)
            .validate_with(|text: &String| -> Result<(), String> {
                match split_list(text).into_iter().find(|e| !e.contains('@')) {
                    Some(bad) => Err(format!("{bad} is not an email.")),
                    None => Ok(()),
                }
            })
            .interact_text()?;
        next.emails = split_list(&emails);
        scan.emails.extend(next.emails.iter().cloned());
    }
    // Offered only when gh or glab is there to do it; --github and --gitlab
    // say how without them. The download is confirmed later, with sizes.
    if !scan.github && Forge::GitHub.installed() {
        scan.github = Confirm::with_theme(&ui)
            .with_prompt("Also look for your repos that are only on GitHub? (uses your gh login)")
            .default(saved.github)
            .interact()?;
        next.github = scan.github;
    }
    let gitlab = Forge::gitlab(None);
    if scan.gitlab.is_empty() && gitlab.installed() {
        let wanted = Confirm::with_theme(&ui)
            .with_prompt("Also look for your repos that are only on GitLab? (uses your glab login)")
            .default(!saved.gitlab.is_empty())
            .interact()?;
        if wanted {
            let default = if saved.gitlab.is_empty() { gitlab.host().to_string() } else { saved.gitlab.join(", ") };
            let hosts: String = Input::with_theme(&ui)
                .with_prompt("GitLab hosts (comma-separated, empty skips GitLab)")
                .with_initial_text(default)
                .allow_empty(true)
                .validate_with(|text: &String| -> Result<(), String> {
                    if split_list(text).iter().any(|h| h.contains(char::is_whitespace)) {
                        Err("Type hosts such as gitlab.com, gitlab.example.com, or leave it empty.".into())
                    } else {
                        Ok(())
                    }
                })
                .interact_text()?;
            scan.gitlab = split_list(&hosts);
        }
        next.gitlab = scan.gitlab.clone();
    }

    let found = crate::find(&scan, period, true)?;
    let (w, elapsed) = crate::wrap(&scan, period, &found)?;
    preview::print(&w, Some(elapsed));

    let mut plan = ask_plan(&ui, scan, &w, &saved, &mut next)?;
    if let Some(path) = &memory
        && let Err(e) = answers::save(path, &next)
    {
        preview::status(&format!("Could not remember these answers: {e:#}"));
    }
    if plan.make.is_empty() {
        plan.make = vec![Make::Story];
        println!();
        preview::status("Nothing made; your year is above. Make the story cards any time with:");
        for command in commands(&plan) {
            println!("  {command}");
        }
        return Ok(());
    }

    plan.make = make(&plan, &w, &found);
    let made = !plan.make.is_empty();
    let commands = commands(&plan);
    if !commands.is_empty() {
        println!();
        preview::status("Next time, skip the questions:");
        for command in &commands {
            println!("  {command}");
        }
    }
    if let Some(path) = memory.filter(|_| saved == Answers::default()) {
        preview::status(&format!("Your answers are the defaults next time; they are kept in {}.", tilde(&path)));
    }
    let out = plan.export.out.clone().unwrap_or_default();
    if made && out.is_dir() {
        let open = Confirm::with_theme(&ui)
            .with_prompt(format!("Open {}?", out.display()))
            .default(saved.open.unwrap_or(true))
            .interact()?;
        if open != saved.open.unwrap_or(true) {
            next.open = Some(open);
            if let Some(path) = answers::path() {
                let _ = answers::save(&path, &next);
            }
        }
        if open {
            open_folder(&out);
        }
    }
    Ok(())
}

fn ask_plan(ui: &ColorfulTheme, scan: ScanArgs, w: &Wrapped, saved: &Answers, next: &mut Answers) -> Result<Plan> {
    let labels: Vec<&str> = MAKE.iter().map(|(_, label, _)| *label).collect();
    let defaults: Vec<bool> = MAKE
        .iter()
        .map(
            |(id, _, make)| {
                if saved.make.is_empty() { *make == Make::Story } else { saved.make.iter().any(|m| m == id) }
            },
        )
        .collect();
    let picked = MultiSelect::with_theme(ui)
        .with_prompt("What should I make? (space toggles, enter makes them, esc to just look)")
        .items(&labels)
        .defaults(&defaults)
        .interact_opt()?
        .unwrap_or_default();
    let mut make: Vec<Make> = picked.iter().map(|&i| MAKE[i].2).collect();
    let versus = if make.contains(&Make::Versus) { social::pick_share_file(w, None, true)? } else { None };
    if versus.is_none() {
        make.retain(|m| *m != Make::Versus);
    }
    next.make = MAKE.iter().filter(|(_, _, m)| make.contains(m)).map(|(id, _, _)| id.to_string()).collect();
    let wants = |m: Make| make.contains(&m);

    let cards = wants(Make::Story) || wants(Make::Badge) || wants(Make::Versus) || wants(Make::Team);

    let mut theme = vec![Theme::all()[0].id.to_string()];
    if cards {
        let themes = Theme::all();
        let items: Vec<String> = themes.iter().map(|t| format!("{:<9} {}", t.id, t.description)).collect();
        let defaults: Vec<bool> = themes
            .iter()
            .enumerate()
            .map(|(i, t)| if saved.themes.is_empty() { i == 0 } else { saved.themes.iter().any(|s| s == t.id) })
            .collect();
        let picked = MultiSelect::with_theme(ui)
            .with_prompt("Themes (space toggles, enter confirms)")
            .items(&items)
            .defaults(&defaults)
            .interact()?;
        if !picked.is_empty() {
            theme = picked.into_iter().map(|i| themes[i].id.to_string()).collect();
        }
        next.themes = theme.clone();
    }

    let mut privacy = Privacy::Ask;
    if wants(Make::Story) || wants(Make::Team) {
        let labels: Vec<&str> = PRIVACY.iter().map(|(_, label, _)| *label).collect();
        let default = PRIVACY.iter().position(|(id, _, _)| *id == saved.privacy).unwrap_or(0);
        let pick = Select::with_theme(ui).with_prompt("Private details").items(&labels).default(default).interact()?;
        privacy = PRIVACY[pick].2;
        next.privacy = PRIVACY[pick].0.to_string();
    }

    let mut blocklist = Vec::new();
    let (mut gif, mut video, mut save_json) = (false, false, false);
    if wants(Make::Story) {
        let words: String = Input::with_theme(ui)
            .with_prompt("Words to always hide, like client names (comma separated, optional)")
            .with_initial_text(saved.blocklist.join(", "))
            .allow_empty(true)
            .interact_text()?;
        blocklist = split_list(&words);
        next.blocklist = blocklist.clone();
    }
    let mut handle = None;
    if cards {
        let typed: String = Input::with_theme(ui)
            .with_prompt("Your handle for the footer, like @ada (optional)")
            .with_initial_text(&saved.handle)
            .allow_empty(true)
            .interact_text()?;
        next.handle = typed.trim().to_string();
        handle = Some(next.handle.clone()).filter(|h| !h.is_empty());
    }
    if wants(Make::Story) {
        gif = Confirm::with_theme(ui)
            .with_prompt("Also make an animated story.gif?")
            .default(saved.gif.unwrap_or(true))
            .interact()?;
        video = Confirm::with_theme(ui)
            .with_prompt("Also make story.mp4, a video with music from your year, for Reels, Stories or TikTok?")
            .default(saved.video.unwrap_or(true))
            .interact()?;
        save_json = Confirm::with_theme(ui)
            .with_prompt("Also save every number as gitreel.json?")
            .default(saved.save_json.unwrap_or(false))
            .interact()?;
        (next.gif, next.video, next.save_json) = (Some(gif), Some(video), Some(save_json));
    }
    let mut out = None;
    if !make.is_empty() {
        let typed: String = Input::with_theme(ui)
            .with_prompt("Save to")
            .default(format!("gitreel-{}", w.period.slug()))
            .interact_text()?;
        out = Some(expand_home(&typed));
    }

    let export = ExportArgs {
        out,
        theme,
        format: Format::Png,
        slides: Vec::new(),
        no_summary: false,
        gif,
        video,
        no_music: false,
        save_json,
        handle,
        redact: privacy == Privacy::Redact,
        mask_names: privacy == Privacy::MaskNames,
        blocklist,
        blocklist_file: None,
        show_private: privacy == Privacy::ShowAll,
        yes: false,
        no_tagline: false,
    };
    Ok(Plan { scan, period: w.period, make, export, versus })
}

/// Makes each picked thing; one failing does not stop the rest. Returns what was made.
fn make(plan: &Plan, w: &Wrapped, found: &crate::Found) -> Vec<Make> {
    let e = &plan.export;
    let card = CardArgs { out: e.out.clone(), theme: e.theme.clone(), handle: e.handle.clone(), no_tagline: false };
    let mut made = Vec::new();
    for m in &plan.make {
        let (what, result) = match m {
            // The export asks the rest: which slides, and, slide by slide, consent.
            Make::Story => ("the story cards", export::run(w, e)),
            Make::Badge => ("the badge", social::badge(w, &card)),
            Make::Versus => match &plan.versus {
                Some(file) => ("the versus card", social::versus(w, file, None, &card)),
                None => continue,
            },
            Make::Share => {
                let dir = e.out.clone().unwrap_or_default();
                let result = std::fs::create_dir_all(&dir)
                    .map_err(anyhow::Error::from)
                    .and_then(|()| social::share(w, None, Some(&dir)));
                ("the share file", result)
            }
            Make::Team => {
                let names = (e.mask_names || e.redact, e.show_private);
                ("the team card", crate::team_card(&plan.scan, plan.period, found, &card, names.0, names.1, true))
            }
        };
        match result {
            Ok(()) => made.push(*m),
            Err(err) => eprintln!("Could not make {what}: {err:#}"),
        }
    }
    made
}

/// The commands that make the same things without the questions.
fn commands(plan: &Plan) -> Vec<String> {
    let s = &plan.scan;
    let mut scan = Vec::new();
    if s.root.iter().any(|r| r != Path::new(".")) {
        scan.push(format!("--root {}", quote(&s.root.iter().map(|r| tilde(r)).collect::<Vec<_>>().join(","))));
    }
    if plan.period.span != Span::Year || plan.period.year_number() != crate::default_year() {
        scan.push(plan.period.flag());
    }
    scan.extend(s.emails.iter().map(|e| format!("-e {}", quote(e))));
    if s.depth != 4 {
        scan.push(format!("--depth {}", s.depth));
    }
    scan.extend(s.skip.iter().map(|n| format!("--skip {}", quote(n))));
    if s.fast {
        scan.push("--fast".into());
    }
    if s.github {
        scan.push("--github".into());
    }
    scan.extend(
        s.gitlab.iter().map(|h| if h.is_empty() { "--gitlab".into() } else { format!("--gitlab={}", quote(h)) }),
    );

    let e = &plan.export;
    let mut card = Vec::new();
    if e.theme != [Theme::all()[0].id] {
        card.push(format!("-t {}", e.theme.join(",")));
    }
    if let Some(handle) = &e.handle {
        card.push(format!("--handle {}", quote(handle)));
    }
    let default_out = PathBuf::from(format!("gitreel-{}", plan.period.slug()));
    let out = e.out.as_ref().filter(|o| **o != default_out).map(|o| format!("-o {}", quote(&tilde(o))));
    card.extend(out.clone());
    let privacy = if e.redact {
        Some("--redact")
    } else if e.mask_names {
        Some("--mask-names")
    } else if e.show_private {
        Some("--show-private")
    } else {
        None
    };

    let line = |parts: Vec<String>| parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
    let mut lines = Vec::new();
    for m in &plan.make {
        let mut parts = vec!["gitreel".to_string()];
        match m {
            Make::Story => {
                parts.push("export".into());
                parts.extend(scan.iter().cloned());
                parts.extend(card.iter().cloned());
                parts.extend(privacy.map(String::from));
                if !e.blocklist.is_empty() {
                    parts.push(format!("--blocklist {}", quote(&e.blocklist.join(","))));
                }
                for (on, flag) in [(e.gif, "--gif"), (e.video, "--video"), (e.save_json, "--save-json")] {
                    if on {
                        parts.push(flag.into());
                    }
                }
            }
            Make::Badge => {
                parts.push("badge".into());
                parts.extend(scan.iter().cloned());
                parts.extend(card.iter().cloned());
            }
            Make::Versus => {
                let Some(file) = &plan.versus else { continue };
                parts.extend(["versus".into(), quote(&tilde(file))]);
                parts.extend(scan.iter().cloned());
                parts.extend(card.iter().cloned());
            }
            Make::Share => {
                parts.push("share".into());
                parts.extend(scan.iter().cloned());
                parts.push(format!("-o {}", quote(&tilde(e.out.as_deref().unwrap_or(&default_out)))));
            }
            Make::Team => {
                parts.push("team".into());
                parts.extend(scan.iter().cloned());
                parts.extend(card.iter().cloned());
                if e.mask_names || e.redact {
                    parts.push("--mask-names".into());
                } else if e.show_private {
                    parts.push("--show-private".into());
                }
            }
        }
        lines.push(line(parts));
    }
    lines
}

/// Quotes a word for a POSIX shell when it needs it. A leading `~/` stays bare
/// so the shell expands it; gitreel expands the ones after a comma itself.
fn quote(word: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "@%+=:,./_~-".contains(c);
    let (home, rest) = match word.strip_prefix("~/") {
        Some(rest) => ("~/", rest),
        None => ("", word),
    };
    if !rest.is_empty() && rest.chars().all(plain) {
        format!("{home}{rest}")
    } else {
        format!("{home}'{}'", rest.replace('\'', r"'\''"))
    }
}

fn open_folder(path: &Path) {
    let tool = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    let spawned = std::process::Command::new(tool)
        .arg(path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
    if spawned.is_err() {
        preview::status(&format!("Could not open {}; it is at {}", path.display(), tilde(path)));
    }
}

/// The whole year, one quarter or one month of it. Defaults to the latest one that has begun.
fn pick_period(ui: &ColorfulTheme, year: i32, today: Date, last: &str) -> Result<Period> {
    let spans = ["year", "quarter", "month"];
    let span = Select::with_theme(ui)
        .with_prompt("How much of it")
        .items(["The whole year", "One quarter", "One month"])
        .default(spans.iter().position(|s| *s == last).unwrap_or(0))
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

/// `~/code` for a path in the home folder, as people type it.
pub(crate) fn tilde(path: &Path) -> String {
    match std::env::home_dir().and_then(|home| path.strip_prefix(home).ok().map(Path::to_path_buf)) {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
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
    fn words_are_quoted_for_the_shell_only_when_needed() {
        assert_eq!(quote("ada@x.com"), "ada@x.com");
        assert_eq!(quote("~/code"), "~/code");
        assert_eq!(quote("~/my code"), "~/'my code'");
        assert_eq!(quote("Acme Corp,it's"), r"'Acme Corp,it'\''s'");
        assert_eq!(quote(""), "''");
    }

    #[test]
    fn the_command_repeats_the_answers() {
        use clap::Parser;
        let home = std::env::home_dir().unwrap();
        let cli = crate::Cli::parse_from(["gitreel", "--gitlab=git.corp.com", "-e", "a@x.com"]);
        let mut scan = cli.scan;
        scan.root = vec![home.join("code"), home.join("work")];
        let Some(crate::Command::Export(mut export)) =
            crate::Cli::parse_from(["gitreel", "export", "-t", "neon,paper", "--video", "--mask-names"]).command
        else {
            panic!("expected export")
        };
        export.out = Some(PathBuf::from("gitreel-2026-11"));
        export.handle = Some("@ada".into());
        let plan = Plan {
            scan,
            period: Period::month(2026, 11),
            make: vec![Make::Story, Make::Share, Make::Team],
            export,
            versus: None,
        };
        let scan = "--root ~/code,~/work --month 2026-11 -e a@x.com --gitlab=git.corp.com";
        assert_eq!(
            commands(&plan),
            [
                format!("gitreel export {scan} -t neon,paper --handle @ada --mask-names --video"),
                format!("gitreel share {scan} -o gitreel-2026-11"),
                format!("gitreel team {scan} -t neon,paper --handle @ada --mask-names"),
            ]
        );
    }

    #[test]
    fn lists_drop_blanks() {
        assert_eq!(split_list(" a@x.com, ,b@y.com "), ["a@x.com", "b@y.com"]);
        assert!(split_list("").is_empty());
    }
}
