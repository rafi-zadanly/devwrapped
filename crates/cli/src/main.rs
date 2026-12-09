//! `gitreel`: your year in git, as shareable story cards.

mod answers;
mod export;
mod forge;
mod interview;
mod preview;
mod social;
mod update;

use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Context, Result, bail};
use clap::parser::ValueSource;
use clap::{Args, CommandFactory, FromArgMatches, Parser, Subcommand, ValueEnum};
use gitreel_core::model::Wrapped;
use gitreel_core::{Date, Period, demo, discover, metrics, scan};

#[derive(Parser)]
#[command(
    name = "gitreel",
    version,
    about = "Your year (or month, or quarter) in git, as shareable story cards. Local by default.",
    long_about = "Reads the git history of repos on this machine and turns your year, quarter \
                  or month into vertical story slides. Nothing leaves your computer: no network, no account, \
                  no telemetry. Only --github, --gitlab and `update` go online: the first two download your \
                  repos through the GitHub or GitLab CLI, the last the latest gitreel release. Run without a subcommand to preview in the terminal; in an \
                  interactive terminal it then asks a few questions and makes the cards, badge, versus, share \
                  or team card you pick, remembering your answers for next time. Before the first question it \
                  asks GitHub for the latest version number and offers to update; set GITREEL_NO_UPDATE_CHECK=1 \
                  to skip that.",
    after_help = "Examples:\n  gitreel                         answer a few questions, get your cards\n  gitreel --root ~/code,~/work --year 2026\n  gitreel --month 2026-11         just one month (or --quarter 2026-Q4)\n  gitreel --github                also read repos that are only on GitHub (needs gh)\n  gitreel --gitlab=git.corp.com   also read repos on your GitLab (needs glab; repeat for more hosts)\n  gitreel export --theme poster   write PNG cards\n  gitreel export --video          plus story.mp4 for Reels and TikTok\n  gitreel export --redact         hide repo names, messages and dates\n  gitreel export --mask-names     show repos as z•••o, people as initials\n  gitreel share                   a small file a friend can compare with\n  gitreel versus                  compare with a friend's share file (found in ., Downloads or Desktop)\n  gitreel badge                   an SVG card for your GitHub README\n  gitreel team                    one card for everyone in the repo\n  gitreel demo                    try it with made-up data\n  gitreel update                  get the latest release"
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
    /// Write your counts to a small file a friend can compare with.
    Share {
        /// Your name on their versus card. Defaults to your git user.name.
        #[arg(long)]
        name: Option<String>,
        /// Where to write the file, or a folder for it. Defaults to ./gitreel-<period>-<name>.json.
        #[arg(long, short, value_name = "FILE")]
        out: Option<PathBuf>,
    },
    /// Compare your numbers with a friend's share file, as one card.
    Versus {
        /// The file your friend made with `gitreel share`. Without it, gitreel
        /// looks in this folder, Downloads and Desktop.
        file: Option<PathBuf>,
        /// Your name on the card. Defaults to your git user.name.
        #[arg(long)]
        name: Option<String>,
        #[command(flatten)]
        card: CardArgs,
    },
    /// A small SVG card for your GitHub profile README.
    Badge {
        #[command(flatten)]
        card: CardArgs,
    },
    /// One card for everyone who committed to the scanned repos.
    Team {
        #[command(flatten)]
        card: CardArgs,
        /// Show people as initials without asking.
        #[arg(long)]
        mask_names: bool,
        /// Show people's names without asking.
        #[arg(long, conflicts_with = "mask_names")]
        show_private: bool,
        /// Do not ask anything. Names are initials unless --show-private.
        #[arg(long, short = 'y')]
        yes: bool,
    },
    /// Update gitreel to the latest release from GitHub.
    Update,
}

/// Output options for the single cards (versus, badge, team).
#[derive(Args, Clone)]
pub struct CardArgs {
    /// Output folder. Defaults to ./gitreel-<period>, such as gitreel-2026 or gitreel-2026-11.
    #[arg(long, short, value_name = "DIR")]
    out: Option<PathBuf>,
    /// Card theme(s), comma separated: poster, paper, neon, terminal, or all.
    #[arg(long, short, default_value = "poster", value_delimiter = ',')]
    theme: Vec<String>,
    /// Your handle, such as @ada, shown in the footer.
    #[arg(long, value_name = "HANDLE")]
    handle: Option<String>,
    /// Hide the small "made with gitreel" line.
    #[arg(long)]
    no_tagline: bool,
}

#[derive(Args, Clone)]
pub struct ScanArgs {
    /// Folders to search for git repos, comma separated or repeated.
    #[arg(long, short, global = true, default_value = ".", value_delimiter = ',', value_name = "DIR")]
    root: Vec<PathBuf>,
    /// Year to wrap. Defaults to this year (last year during January).
    #[arg(long, global = true)]
    year: Option<i32>,
    /// Wrap one month instead of a year: 2026-11, or 11 for a month of --year.
    #[arg(long, global = true, value_name = "MONTH", conflicts_with = "quarter")]
    month: Option<String>,
    /// Wrap one quarter instead of a year: 2026-Q4, or Q4 for a quarter of --year.
    #[arg(long, global = true, value_name = "QUARTER")]
    quarter: Option<String>,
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
    /// Also download and read your GitLab repos that are not on this machine.
    /// Uses your `glab` login. `--gitlab` means gitlab.com (or $GITLAB_HOST);
    /// `--gitlab=gitlab.example.com` picks your own GitLab. Repeat it, or
    /// separate hosts with commas, to read several.
    #[arg(
        long,
        global = true,
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "",
        value_delimiter = ',',
        value_name = "HOST"
    )]
    gitlab: Vec<String>,
}

#[derive(Args, Clone)]
pub struct ExportArgs {
    /// Output folder. Defaults to ./gitreel-<period>, such as gitreel-2026 or gitreel-2026-11.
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
    /// Also write story.mp4, the slides as a video for Reels, Stories and TikTok,
    /// with a soundtrack written from your year.
    #[arg(long)]
    video: bool,
    /// Make story.mp4 without the soundtrack.
    #[arg(long, requires = "video")]
    no_music: bool,
    /// Also write gitreel.json with every number, with private details hidden like on the cards.
    #[arg(long)]
    save_json: bool,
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
    // A prompt hides the cursor while it waits; Ctrl+C there would leave the
    // terminal without one.
    let _ = ctrlc::set_handler(interrupted);
    if let Err(err) = run() {
        // The prompt reports Ctrl+C as an error too, racing the handler.
        let ctrl_c = err.chain().any(|e| {
            e.downcast_ref::<std::io::Error>().is_some_and(|e| e.kind() == std::io::ErrorKind::Interrupted)
                || e.downcast_ref::<dialoguer::Error>()
                    .is_some_and(|dialoguer::Error::IO(e)| e.kind() == std::io::ErrorKind::Interrupted)
        });
        if ctrl_c {
            interrupted();
        }
        let style = anstyle::Style::new().bold().fg_color(Some(anstyle::AnsiColor::Red.into()));
        anstream::eprintln!("{style}error:{style:#} {err:#}");
        std::process::exit(1);
    }
}

/// Runs from the Ctrl+C handler and from `main`, which can both see the same Ctrl+C.
fn interrupted() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let term = dialoguer::console::Term::stderr();
        if term.is_term() {
            let _ = term.show_cursor();
            eprintln!();
            preview::status("Stopped.");
        }
    });
    std::process::exit(130);
}

fn run() -> Result<()> {
    let matches = Cli::command().get_matches();
    let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|err| err.exit());
    let period = period(&cli.scan)?;
    match cli.command {
        None if !cli.json && interview::can_ask() => {
            let typed = |id: &str| matches.value_source(id) == Some(ValueSource::CommandLine);
            let given = interview::Given {
                root: typed("root"),
                year: typed("year") || typed("month") || typed("quarter"),
                emails: typed("emails"),
            };
            update::offer(&dialoguer::theme::ColorfulTheme::default())?;
            interview::run(&cli.scan, period, given)?;
        }
        None => {
            let (w, elapsed) = scan_year(&cli.scan, period)?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&w)?);
            } else {
                preview::print(&w, Some(elapsed));
            }
        }
        Some(Command::Export(args)) => {
            let (w, _) = scan_year(&cli.scan, period)?;
            export::run(&w, &args)?;
        }
        Some(Command::Demo { export, preview: only_preview }) => {
            let scan = gitreel_core::model::ScanResult { period, ..demo::sample_scan(period.year_number()) };
            let w = metrics::compute(&scan, period.end);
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
        Some(Command::Share { name, out }) => {
            let (w, _) = scan_year(&cli.scan, period)?;
            social::share(&w, name.as_deref(), out.as_deref())?;
        }
        Some(Command::Versus { file, name, card }) => {
            let (w, _) = scan_year(&cli.scan, period)?;
            let file = match file {
                Some(file) => file,
                None => match social::pick_share_file(&w, name.as_deref(), interview::can_ask())? {
                    Some(file) => file,
                    None => return Ok(()),
                },
            };
            social::versus(&w, &file, name.as_deref(), &card)?;
        }
        Some(Command::Badge { card }) => {
            let (w, _) = scan_year(&cli.scan, period)?;
            social::badge(&w, &card)?;
        }
        Some(Command::Team { card, mask_names, show_private, yes }) => {
            let found = find(&cli.scan, period, false)?;
            team_card(&cli.scan, period, &found, &card, mask_names, show_private, !yes && interview::can_ask())?;
        }
        Some(Command::Update) => update::run()?,
    }
    Ok(())
}

fn team_card(
    scan: &ScanArgs,
    period: Period,
    found: &Found,
    card: &CardArgs,
    mask_names: bool,
    show_private: bool,
    ask: bool,
) -> Result<()> {
    let result = scan_found(scan, period, found, true)?;
    let when = period.label();
    let Some(team) = gitreel_core::team::build(result, Date::today_utc()) else {
        bail!("found no commits in {when} in these repos. Try another --year or --root");
    };
    if team.members.len() < 2 {
        bail!("only one person committed in {when} here; run gitreel team in a repo you share");
    }
    social::team(team, card, mask_names, show_private, ask)
}

/// `--month` or `--quarter` when given, else the whole `--year`.
fn period(args: &ScanArgs) -> Result<Period> {
    let year = args.year.unwrap_or_else(default_year);
    Ok(match (&args.month, &args.quarter) {
        (Some(m), _) => Period::parse_month(m, year).map_err(anyhow::Error::msg)?,
        (_, Some(q)) => Period::parse_quarter(q, year).map_err(anyhow::Error::msg)?,
        _ => Period::year(year),
    })
}

fn scan_year(args: &ScanArgs, period: Period) -> Result<(Wrapped, std::time::Duration)> {
    let found = find(args, period, false)?;
    wrap(args, period, &found)
}

fn wrap(args: &ScanArgs, period: Period, found: &Found) -> Result<(Wrapped, std::time::Duration)> {
    let started = Instant::now();
    let result = scan_found(args, period, found, false)?;
    let w = metrics::compute(&result, Date::today_utc());
    if w.totals.commits == 0 {
        let who = if w.identity.emails.is_empty() { "you".to_string() } else { w.identity.emails.join(", ") };
        let mut msg = format!("found no commits by {who} in {}.", period.label());
        if let Some(hint) = w.warnings.iter().find(|m| m.contains("--email")) {
            msg.push_str(&format!("\n  {hint}"));
        } else {
            msg.push_str(" Add the email you commit with using --email, or pick another --year.");
        }
        bail!(msg);
    }
    Ok((w, started.elapsed()))
}

/// The repos to read, with the forge accounts' commit emails.
pub struct Found {
    repos: Vec<discover::FoundRepo>,
    emails: Vec<String>,
}

/// Local repos, plus downloads from the forges when asked. A forge that fails
/// is skipped when there are others, or with `keep_going`.
fn find(args: &ScanArgs, period: Period, keep_going: bool) -> Result<Found> {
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
    let mut forges = Vec::new();
    if args.github {
        forges.push(forge::Forge::GitHub);
    }
    for host in &args.gitlab {
        let f = forge::Forge::gitlab(Some(host));
        if !forges.contains(&f) {
            forges.push(f);
        }
    }
    for f in &forges {
        match forge::fetch(f, period.year_number(), &repos, interview::can_ask()) {
            Ok(extra) => {
                repos.extend(extra.repos);
                emails.extend(extra.emails);
            }
            Err(e) if keep_going || forges.len() > 1 => eprintln!("Skipped {}: {e:#}", f.host()),
            Err(e) => return Err(e),
        }
    }
    if repos.is_empty() {
        bail!(
            "no git repos found in {} (searched {} levels deep). Try --root ~/code or --depth 6",
            roots.iter().map(|r| r.display().to_string()).collect::<Vec<_>>().join(", "),
            args.depth
        );
    }
    Ok(Found { repos, emails })
}

/// The user's commits, or with `everyone` every author's.
fn scan_found(
    args: &ScanArgs,
    period: Period,
    found: &Found,
    everyone: bool,
) -> Result<gitreel_core::model::ScanResult> {
    let n = found.repos.len();
    let s = if n == 1 { "" } else { "s" };
    preview::status(&format!("Scanning {n} repo{s} for {}…", period.label()));
    let opts = scan::ScanOptions { period, extra_emails: found.emails.clone(), skip_diffs: args.fast, everyone };
    Ok(scan::scan(&found.repos, &opts)?)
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

    #[test]
    fn gitlab_takes_several_hosts() {
        use clap::Parser;
        let parse = |args: &[&str]| super::Cli::parse_from(args).scan.gitlab;
        assert!(parse(&["gitreel"]).is_empty());
        assert_eq!(parse(&["gitreel", "--gitlab"]), [""]);
        assert_eq!(parse(&["gitreel", "--gitlab", "--gitlab=git.a.com"]), ["", "git.a.com"]);
        assert_eq!(parse(&["gitreel", "--gitlab=git.a.com,git.b.com:8443"]), ["git.a.com", "git.b.com:8443"]);
        assert_eq!(parse(&["gitreel", "export", "--gitlab=git.a.com"]), ["git.a.com"]);
    }
}
