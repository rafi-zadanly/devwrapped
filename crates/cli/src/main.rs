//! `gitreel`: your year in git, as shareable story cards.

mod export;
mod github;
mod interview;
mod preview;
mod update;

use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Context, Result, bail};
use clap::parser::ValueSource;
use clap::{Args, CommandFactory, FromArgMatches, Parser, Subcommand, ValueEnum};
use gitreel_core::model::Wrapped;
use gitreel_core::{Date, demo, discover, metrics, scan};

#[derive(Parser)]
#[command(
    name = "gitreel",
    version,
    about = "Your year in git, as shareable story cards. Local by default.",
    long_about = "Reads the git history of repos on this machine and turns your year into \
                  vertical story slides. Nothing leaves your computer: no network, no account, \
                  no telemetry. Only --github and `update` go online: one downloads your GitHub repos \
                  through the GitHub CLI, the other the latest gitreel release. Run without a subcommand to preview in the terminal; in an \
                  interactive terminal it then asks a few questions and makes the cards.",
    after_help = "Examples:\n  gitreel                         answer a few questions, get your cards\n  gitreel --root ~/code,~/work --year 2026\n  gitreel --github                also read repos that are only on GitHub (needs gh)\n  gitreel export --theme poster   write PNG cards\n  gitreel export --redact         hide repo names, messages and dates\n  gitreel export --mask-names     show repos as z•••o, people as initials\n  gitreel demo                    try it with made-up data\n  gitreel update                  get the latest release"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    #[command(flatten)]
    scan: ScanArgs,
    /// Print the computed numbers as JSON instead of the preview.
    #[arg(long, global = true)]
    json: bool,
}

#[derive(Subcommand)]
enum Command {
    /// Write the slides as images.
    Export(ExportArgs),
    /// Preview or export cards for a made-up developer. Good for trying themes.
    Demo {
        #[command(flatten)]
        export: ExportArgs,
        /// Only preview in the terminal, write no files.
        #[arg(long)]
        preview: bool,
    },
    /// List the card themes.
    Themes,
    /// List the archetypes and the rule behind each one.
    Archetypes,
    /// Update gitreel to the latest release from GitHub.
    Update,
}

#[derive(Args, Clone)]
struct ScanArgs {
    /// Folders to search for git repos, comma separated or repeated.
    #[arg(long, short, global = true, default_value = ".", value_delimiter = ',', value_name = "DIR")]
    root: Vec<PathBuf>,
    /// Year to wrap. Defaults to this year (last year during January).
    #[arg(long, global = true)]
    year: Option<i32>,
    /// Another email you commit with. Repeat for more.
    #[arg(long = "email", short = 'e', global = true, value_name = "EMAIL")]
    emails: Vec<String>,
    /// How many folders deep to look for repos.
    #[arg(long, global = true, default_value_t = 4)]
    depth: usize,
    /// Folder names to skip, in addition to node_modules, target, vendor, ….
    #[arg(long, global = true, value_name = "NAME")]
    skip: Vec<String>,
    /// Skip line counting for a faster scan (no line counts or language slide).
    #[arg(long, global = true)]
    fast: bool,
    /// Also download and read your GitHub repos that are not on this machine.
    /// Uses your `gh` login; the clones are cached on this machine.
    #[arg(long, global = true)]
    github: bool,
}

#[derive(Args, Clone)]
pub struct ExportArgs {
    /// Output folder. Defaults to ./gitreel-<year>.
    #[arg(long, short, value_name = "DIR")]
    out: Option<PathBuf>,
    /// Card theme(s), comma separated: poster, paper, neon, terminal, or all.
    #[arg(long, short, default_value = "poster", value_delimiter = ',')]
    theme: Vec<String>,
    /// Image format.
    #[arg(long, short, value_enum, default_value_t = Format::Png)]
    format: Format,
    /// Slides to export, comma separated (see `gitreel` output for ids).
    #[arg(long, value_delimiter = ',', value_name = "IDS")]
    slides: Vec<String>,
    /// Do not write the summary images (1080×1350 and 1200×630).
    #[arg(long)]
    no_summary: bool,
    /// Also write story.gif, an animated story of the chosen slides.
    #[arg(long)]
    gif: bool,
    /// Your handle, such as @ada, shown in the footer of every card.
    #[arg(long, value_name = "HANDLE")]
    handle: Option<String>,
    /// Leave out repo names, commit messages, people and dates.
    #[arg(long)]
    redact: bool,
    /// Shorten names instead of hiding them: repos as z•••o, people as initials.
    #[arg(long, conflicts_with = "redact")]
    mask_names: bool,
    /// Words to always mask, such as client names. Repeat or comma separate.
    #[arg(long, value_delimiter = ',', value_name = "WORD")]
    blocklist: Vec<String>,
    /// File with one blocked word per line.
    #[arg(long, value_name = "FILE")]
    blocklist_file: Option<PathBuf>,
    /// Include repo names, commit messages and people's names without asking.
    /// With --mask-names, names stay masked and only messages are included.
    #[arg(long, conflicts_with = "redact")]
    show_private: bool,
    /// Do not ask anything. Private details are masked unless --show-private.
    #[arg(long, short = 'y')]
    yes: bool,
    /// Hide the small "made with gitreel" line.
    #[arg(long)]
    no_tagline: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Format {
    Png,
    Svg,
    Both,
}

fn default_year() -> i32 {
    let today = Date::today_utc();
    // Wrapped season runs into January; then last year is what people want.
    if today.month == 1 { today.year - 1 } else { today.year }
}

fn main() {
    if let Err(err) = run() {
        let style = anstyle::Style::new().bold().fg_color(Some(anstyle::AnsiColor::Red.into()));
        anstream::eprintln!("{style}error:{style:#} {err:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let matches = Cli::command().get_matches();
    let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|err| err.exit());
    let year = cli.scan.year.unwrap_or_else(default_year);
    match cli.command {
        None if !cli.json && interview::can_ask() => {
            let typed = |id: &str| matches.value_source(id) == Some(ValueSource::CommandLine);
            let given = interview::Given { root: typed("root"), year: typed("year"), emails: typed("emails") };
            interview::run(&cli.scan, year, given)?;
        }
        None => {
            let (w, elapsed) = scan_year(&cli.scan, year)?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&w)?);
            } else {
                preview::print(&w, Some(elapsed));
            }
        }
        Some(Command::Export(args)) => {
            let (w, _) = scan_year(&cli.scan, year)?;
            export::run(&w, &args)?;
        }
        Some(Command::Demo { export, preview: only_preview }) => {
            let w = metrics::compute(&demo::sample_scan(year), Date::last_of_year(year));
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&w)?);
            } else if only_preview {
                preview::print(&w, None);
            } else {
                export::run(&w, &export)?;
            }
        }
        Some(Command::Themes) => preview::themes(),
        Some(Command::Archetypes) => preview::archetypes(),
        Some(Command::Update) => update::run()?,
    }
    Ok(())
}

fn scan_year(args: &ScanArgs, year: i32) -> Result<(Wrapped, std::time::Duration)> {
    let started = Instant::now();
    let roots = args
        .root
        .iter()
        // `~` after a comma reaches us unexpanded.
        .map(|r| interview::expand_home(&r.to_string_lossy()))
        .map(|r| r.canonicalize().with_context(|| format!("cannot open {}", r.display())))
        .collect::<Result<Vec<_>>>()?;
    let opts = discover::DiscoverOptions { max_depth: args.depth, skip: args.skip.clone() };
    let mut repos = discover::find_repos(&roots, &opts);
    let mut emails = args.emails.clone();
    if args.github {
        let extra = github::fetch(year, &repos, interview::can_ask())?;
        repos.extend(extra.repos);
        emails.extend(extra.emails);
    }
    if repos.is_empty() {
        bail!(
            "no git repos found in {} (searched {} levels deep). Try --root ~/code or --depth 6",
            roots.iter().map(|r| r.display().to_string()).collect::<Vec<_>>().join(", "),
            args.depth
        );
    }
    preview::status(&format!("Scanning {} repo{} for {year}…", repos.len(), if repos.len() == 1 { "" } else { "s" }));
    let result = scan::scan(&repos, &scan::ScanOptions { year, extra_emails: emails, skip_diffs: args.fast })?;
    let w = metrics::compute(&result, Date::today_utc());
    if w.totals.commits == 0 {
        let who = if w.identity.emails.is_empty() { "you".to_string() } else { w.identity.emails.join(", ") };
        let mut msg = format!("found no commits by {who} in {year}.");
        if let Some(hint) = w.warnings.iter().find(|m| m.contains("--email")) {
            msg.push_str(&format!("\n  {hint}"));
        } else {
            msg.push_str(" Add the email you commit with using --email, or pick another --year.");
        }
        bail!(msg);
    }
    Ok((w, started.elapsed()))
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    #[test]
    fn cli_definition_is_valid() {
        super::Cli::command().debug_assert();
    }

    /// The interview pre-selects the first theme; `export` must default to the same one.
    #[test]
    fn default_theme_is_the_first_theme() {
        use clap::Parser;
        let cli = super::Cli::parse_from(["gitreel", "export"]);
        let Some(super::Command::Export(args)) = cli.command else { panic!("expected export") };
        assert_eq!(args.theme, [gitreel_render::Theme::all()[0].id]);
    }
}
