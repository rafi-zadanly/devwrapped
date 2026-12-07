# devwrapped

[![CI](https://github.com/rafi-zadanly/devwrapped/actions/workflows/ci.yml/badge.svg)](https://github.com/rafi-zadanly/devwrapped/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/rafi-zadanly/devwrapped)](https://github.com/rafi-zadanly/devwrapped/releases/latest)
[![License: MIT or Apache-2.0](https://img.shields.io/badge/license-MIT%20or%20Apache--2.0-blue)](#license)

**Your year in git, as story cards you actually want to share.**

One command reads the git history on your machine and turns your year into
vertical slides: your 2 a.m. commits, the word you typed 300 times, the streak
you never broke. Local only. No login, no token, no upload.

![Five devwrapped story cards in different themes](docs/assets/hero.jpg)

## Install

**macOS and Linux**

```bash
curl -fsSL https://raw.githubusercontent.com/rafi-zadanly/devwrapped/main/install.sh | sh
```

**Windows** (PowerShell)

```powershell
irm https://raw.githubusercontent.com/rafi-zadanly/devwrapped/main/install.ps1 | iex
```

The script downloads the latest build from
[GitHub Releases](https://github.com/rafi-zadanly/devwrapped/releases), checks
its SHA-256 checksum and puts one binary in `~/.local/bin` (Windows:
`%LOCALAPPDATA%\Programs\devwrapped`, added to your PATH). Set
`DEVWRAPPED_INSTALL_DIR` to pick another folder.

<details>
<summary>Other ways: with Rust, by hand, or from source</summary>

With Rust 1.95 or newer:

```bash
cargo install --git https://github.com/rafi-zadanly/devwrapped devwrapped
```

By hand: download the archive for your system from
[Releases](https://github.com/rafi-zadanly/devwrapped/releases/latest), unpack
it and put `devwrapped` somewhere on your PATH.

| System | Archive |
| --- | --- |
| macOS, Apple silicon | `devwrapped-aarch64-apple-darwin.tar.gz` |
| macOS, Intel | `devwrapped-x86_64-apple-darwin.tar.gz` |
| Linux, x86-64 (any distro) | `devwrapped-x86_64-unknown-linux-musl.tar.gz` |
| Linux, ARM64 (any distro) | `devwrapped-aarch64-unknown-linux-musl.tar.gz` |
| Windows, x86-64 | `devwrapped-x86_64-pc-windows-msvc.zip` |

From source:

```bash
git clone https://github.com/rafi-zadanly/devwrapped
cd devwrapped
cargo build --release
./target/release/devwrapped demo
```

To uninstall, delete the `devwrapped` binary.

</details>

## Quick start

```bash
devwrapped                        # a few questions, a preview, then your cards
devwrapped demo --theme all       # try every theme with made-up data first
devwrapped export --root ~/code   # or skip the questions: write 1080×1920 PNG cards
```

## Why

Your contribution graph is a grid of green squares. Your git history is a
story: the side project you abandoned in March, the week you deleted more than
you wrote, the commit message that just says `PLEASE WORK`. devwrapped tells
that story, one moment per slide.

- **Local first.** The binary has no HTTP client. It opens repos read-only and
  writes nothing but the images you ask for.
- **One command.** No config file, no API token. From install to first card in
  under 30 seconds.
- **Moments, not numbers.** Each slide tells one specific, personal thing.
- **Honest.** Every number follows [documented rules](docs/METRICS.md) and can
  be checked with `devwrapped --json`.

## The slides

| # | Slide | What it shows |
| --- | --- | --- |
| 1 | Year in commits | Total commits, the change since last year, your biggest day |
| 2 | Month by month | Your biggest month, and your comeback after the longest break |
| 3 | Favorite word | The word you used most, how often you wrote “fix”, your most desperate commit |
| 4 | Heatmap | Every day of the year, with your longest streak outlined |
| 5 | Time habits | Your peak hour and weekday on a 24-hour clock, and your share of late-night commits |
| 6 | Big moments | Your biggest addition, your biggest deletion, the file you couldn't leave alone |
| 7 | Deleted vs written | Lines added and deleted per quarter, and your cleanup season |
| 8 | Shipped | New projects, release tags, and your commits by type |
| 9 | Repos | Your ride-or-die repo and the one that went quiet |
| 10 | Language journey | The language you started the year in and the one you ended in |
| 11 | Collaborators | Co-authors and the people committing next to you |
| 12 | Fun facts | Rapid-fire hours, time zones, holiday commits, reverts, WIPs |
| 13 | Archetype | One nickname, earned by an explainable rule |

Slides without enough data are skipped. There are also two summary images: a
1080×1350 card for Instagram or LinkedIn and a 1200×630 card for X and link
previews. Add `--gif` for an animated story you can drop in a chat.

<img src="docs/assets/summary.jpg" width="320" alt="Portrait summary card"> <img src="docs/assets/summary-wide.jpg" width="480" alt="Wide summary card">

## Themes

Four templates, each with its own voice: labels, panels, tags and the
archetype emblem change with the theme, not just the colors.

![The archetype slide in the four themes](docs/assets/themes.jpg)

| Theme | Look |
| --- | --- |
| `poster` | Loud flat colors, condensed type, hard shadows (default) |
| `paper` | An editorial print: serif headlines, italic kickers, ruled callouts |
| `neon` | Black, with every day of your year as a point of light behind the card |
| `terminal` | Phosphor glow on a black CRT |

```bash
devwrapped export --theme paper
devwrapped export --theme poster,neon   # several at once, one folder each
devwrapped export --theme all
```

<details>
<summary>See every slide in every theme</summary>

![Poster](docs/assets/poster-all.jpg)
![Paper](docs/assets/paper-all.jpg)
![Neon](docs/assets/neon-all.jpg)
![Terminal](docs/assets/terminal-all.jpg)

</details>

## Usage

In a terminal, plain `devwrapped` is a short interview: which folder, which
year, other emails you commit with. It shows the preview, then asks for
themes, how to handle private details, your handle, a GIF and where to save,
and finishes with the slide picker. Any flag you pass (`--root`, `--year`,
`--email`) skips its question. Piped or with `--json`, it only prints.

```bash
devwrapped                              # guided: asks folder, year, themes, privacy
devwrapped --root ~/code --year 2026    # pick the folder and the year
devwrapped --email me@work.com          # add an identity you commit with
devwrapped --json                       # every computed number, as JSON

devwrapped export                       # PNGs in ./devwrapped-<year>
devwrapped export --out ~/Desktop/wrapped --theme poster
devwrapped export --format svg          # vector files with text as outlines
devwrapped export --slides commits,heatmap,archetype
devwrapped export --handle @you --gif   # your handle on every card, plus story.gif
devwrapped export --mask-names          # repos as z•••o, people as initials
devwrapped export --redact              # safe for work repos

devwrapped demo                         # try every theme with made-up data
devwrapped themes                       # list themes
devwrapped archetypes                   # list archetypes
```

Without `--year`, devwrapped wraps the current year, or last year during January.

### Who is "you"?

devwrapped matches commit **author** emails, after applying `.mailmap`. It
reads `user.email` from the git config of every repo it scans, so a work email
set only in work repos is picked up too. If it finds commits under your name
with another email, it tells you the exact `--email` flags to add.

### Repo discovery

The scan walks `--root` (default: the current folder) up to `--depth 4`
folders deep. It skips hidden folders and `node_modules`, `target`, `vendor`,
`dist`, `build` and similar; add more with `--skip`. Run it inside a repo and
it scans just that repo.

## Privacy

Nothing leaves your machine. Cards contain private details only when you say so.

1. **Preview first.** The terminal preview shows everything. Images come later.
2. **Slide-by-slide consent.** When a slide would show a repo name, a file
   path, a commit message or a person's name, `export` asks before including it. The default
   is no. In scripts (`--yes` or no terminal), these details are left out
   unless you pass `--show-private`.
3. **Automatic scanner.** Before any export, commit messages, repo names and
   words are checked for URLs, emails, tokens (GitHub, AWS, Slack, JWT, long
   hex or base64 strings), ticket ids such as `ABC-123`, issue refs such as
   `#42`, IP addresses and your own blocklist. Matches are masked as `•••`.
4. **Redaction mode.** `--redact` leaves out every repo name, file path,
   commit message, person and calendar date. Nothing is replaced with placeholders like
   "repo A": slides whose story is a name (repos, collaborators) are skipped,
   and the rest show only counts, shares and times.
5. **Name masking.** `--mask-names` is the middle ground: repo and file names
   keep their first and last letter (`zaldo` → `z•••o`, always three dots, so
   the length stays private), people become initials (`D. G.`), and the repos
   and collaborators slides stay. Commit messages still need your yes.
   Close friends may still guess a name from two letters; use `--redact` for
   client work.
6. **Blocklist.** `--blocklist acme,globex` or `--blocklist-file words.txt`
   masks client or company names everywhere.

```bash
devwrapped export --redact --blocklist "acme,project-x"
```

## How the numbers work

The short version: non-merge commits you authored, in the year, by the time
zone recorded in each commit, deduplicated across clones. Lockfiles, build
output, vendored code and single-file changes over 5,000 lines are left out of
line counts. Bots and coding agents are not collaborators.

The full rules, including every archetype threshold, are in
[docs/METRICS.md](docs/METRICS.md).

**Known limits:** squashed commits count once; shallow clones miss older
history (devwrapped warns you); only repos on this machine are scanned.

## How it is built

A Cargo workspace with three crates:

| Crate | Job |
| --- | --- |
| `devwrapped-core` | Finds repos, reads git with [`gix`](https://github.com/GitoxideLabs/gitoxide) (no `git` binary), computes metrics, privacy. No visual I/O. |
| `devwrapped-render` | Builds each card as SVG and rasterizes it with [`resvg`](https://github.com/linebender/resvg). Fonts are embedded, so output is identical on every machine. |
| `devwrapped` | The CLI: preview, prompts and export. |

Repos are scanned in parallel with `rayon`. On a laptop, 40+ repos with full
line counts take about 3 seconds.

## Contributing

Ideas for slides, themes and archetype thresholds are welcome. See
[CONTRIBUTING.md](CONTRIBUTING.md). Found a card that shows something it
should not? See [SECURITY.md](SECURITY.md). Changes are listed in
[CHANGELOG.md](CHANGELOG.md).

## License

Code: MIT or Apache-2.0, at your option.
Fonts in `crates/render/assets/fonts`: SIL Open Font License 1.1 (Space Grotesk,
JetBrains Mono, Instrument Serif, Anton).

---

Made with devwrapped? Share your cards with **#devwrapped**.
