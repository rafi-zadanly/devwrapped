# gitreel

[![CI](https://github.com/rafi-zadanly/gitreel/actions/workflows/ci.yml/badge.svg)](https://github.com/rafi-zadanly/gitreel/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/rafi-zadanly/gitreel)](https://github.com/rafi-zadanly/gitreel/releases/latest)
[![License: MIT or Apache-2.0](https://img.shields.io/badge/license-MIT%20or%20Apache--2.0-blue)](#license)

**Your year in git, as story cards you actually want to share.**

One command reads the git history on your machine and turns your year into
vertical slides: your 2 a.m. commits, the word you typed 300 times, the streak
you never broke. Local by default. No login, no token, no upload.

![Five gitreel story cards in different themes](docs/assets/hero.jpg)

<p align="center"><img src="docs/assets/demo.gif" width="300" alt="An animated gitreel story, one slide per theme"></p>

## Install

**macOS and Linux**

```bash
curl -fsSL https://raw.githubusercontent.com/rafi-zadanly/gitreel/main/install.sh | sh
```

**Windows** (PowerShell)

```powershell
irm https://raw.githubusercontent.com/rafi-zadanly/gitreel/main/install.ps1 | iex
```

The script downloads the latest build from
[GitHub Releases](https://github.com/rafi-zadanly/gitreel/releases), checks
its SHA-256 checksum and puts one binary in `~/.local/bin` (Windows:
`%LOCALAPPDATA%\Programs\gitreel`, added to your PATH). Set
`GITREEL_INSTALL_DIR` to pick another folder.

To update later, run `gitreel update`, or say yes when the guided run offers
a new version. Both run the same script into the folder gitreel is in, and
do nothing when you already have the latest release.

<details>
<summary>Other ways: with Rust, by hand, or from source</summary>

With Rust 1.95 or newer:

```bash
cargo install --git https://github.com/rafi-zadanly/gitreel gitreel
```

By hand: download the archive for your system from
[Releases](https://github.com/rafi-zadanly/gitreel/releases/latest), unpack
it and put `gitreel` somewhere on your PATH.

| System | Archive |
| --- | --- |
| macOS, Apple silicon | `gitreel-aarch64-apple-darwin.tar.gz` |
| macOS, Intel | `gitreel-x86_64-apple-darwin.tar.gz` |
| Linux, x86-64 (any distro) | `gitreel-x86_64-unknown-linux-musl.tar.gz` |
| Linux, ARM64 (any distro) | `gitreel-aarch64-unknown-linux-musl.tar.gz` |
| Windows, x86-64 | `gitreel-x86_64-pc-windows-msvc.zip` |

From source:

```bash
git clone https://github.com/rafi-zadanly/gitreel
cd gitreel
cargo build --release
./target/release/gitreel demo
```

To uninstall, delete the `gitreel` binary.

</details>

## Quick start

```bash
gitreel                        # a few questions, a preview, then your cards
gitreel demo --theme all       # try every theme with made-up data first
gitreel export --root ~/code   # or skip the questions: write 1080×1920 PNG cards
gitreel export --video         # plus story.mp4 for Reels, Stories and TikTok
```

Only want a look? Press Esc when `gitreel` asks what to make: it stops there
and prints the command that makes the cards later.

## Why

Your contribution graph is a grid of green squares. Your git history is a
story: the side project you abandoned in March, the week you deleted more than
you wrote, the commit message that just says `PLEASE WORK`. gitreel tells
that story, one moment per slide.

- **Local first.** The binary has no HTTP client. It opens repos read-only and
  writes nothing but the images you ask for.
- **One command.** No config file, no API token. From install to first card in
  under 30 seconds.
- **Moments, not numbers.** Each slide tells one specific, personal thing.
- **Honest.** Every number follows [documented rules](docs/METRICS.md) and can
  be checked with `gitreel --json`.

## The slides

| # | Slide | What it shows |
| --- | --- | --- |
| 1 | Year in commits | Total commits, the change since last year, your biggest day, your first and last commit |
| 2 | Favorite word | The word you used most, how often you wrote “fix”, your most desperate commit |
| 3 | Commit mood | A weather report for your messages: wins above the line, struggles below, your best week and rock bottom |
| 4 | Heatmap | Every day of the year, your longest streak, your biggest month and your longest break |
| 5 | Time habits | Your peak hour and weekday on a 24-hour clock, late-night and weekend shares |
| 6 | Write, delete, repeat | Lines written and deleted, your biggest single commits, the file you couldn't leave alone |
| 7 | Shipped | New projects, release tags, and your commits by type |
| 8 | Repos | Your ride-or-die repo and the one that went quiet |
| 9 | Language journey | The language you started the year in and the one you ended in |
| 10 | Collaborators | Co-authors and the people committing next to you |
| 11 | Fun facts | Rapid-fire hours, time zones, holiday commits, reverts, WIPs |
| 12 | Eras | Your year in two to four eras, each named after the language (or repo) that led it |
| 13 | Archetype | One nickname, earned by an explainable rule, and how you compare with last year |

Slides without enough data are skipped. There are also two summary images: a
1080×1350 card for Instagram or LinkedIn and a 1200×630 card for X and link
previews. Add `--gif` for an animated story you can drop in a chat, and
`--video` for `story.mp4`: 1080×1920 H.264, each slide for 2.5 seconds with a
crossfade, ready for Reels, Stories and TikTok. It plays a quiet lo-fi song
written from your year: your commits per week are the melody, your peak hour
picks the key, and late nights or a stormy mood turn it minor. It has no
drums and stays soft, so it still fits when you add a song in your app
([the rules](docs/METRICS.md#soundtrack)). Add `--no-music` for a silent
video. The video and its music are encoded by gitreel itself, so you need no
ffmpeg.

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
gitreel export --theme paper
gitreel export --theme poster,neon   # several at once, one folder each
gitreel export --theme all
```

<details>
<summary>See every slide in every theme</summary>

![Poster](docs/assets/poster-all.jpg)
![Paper](docs/assets/paper-all.jpg)
![Neon](docs/assets/neon-all.jpg)
![Terminal](docs/assets/terminal-all.jpg)

</details>

## Usage

In a terminal, plain `gitreel` is a short interview: which folder, which
year (and whether the whole year, a quarter or a month), other emails you
commit with. It shows the preview, then asks what to make: the story cards,
the badge, a versus card, a share file for a friend or the team card, any
mix of them. Then it asks only what those need: themes, how to handle
private details, your handle, a GIF, a video, a JSON file and where to save.
At the end it prints the commands that make the same things without the
questions, and offers to open the folder.

Your answers are the defaults next time. They stay on this machine, in
`~/.config/gitreel/answers.json` (`$XDG_CONFIG_HOME/gitreel` when set,
`%APPDATA%\gitreel` on Windows); delete the file to start fresh. Any flag
you pass (`--root`, `--year`, `--month`, `--quarter`, `--email`) skips its
question. Piped or with `--json`, it only prints.

```bash
gitreel                              # guided: asks folders, period, what to make, themes, privacy
gitreel --root ~/code,~/work --year 2026  # pick the folders and the year
gitreel --month 2026-11              # just one month (or --month 11 for this year's)
gitreel --quarter 2026-Q4            # just one quarter (or --quarter Q4)
gitreel --email me@work.com          # add an identity you commit with
gitreel --json                       # every computed number, as JSON
gitreel --github                     # also read repos that are only on GitHub
gitreel --gitlab=gitlab.example.com  # or on GitLab (gitlab.com with plain --gitlab)
gitreel --gitlab --gitlab=git.work.com  # several GitLab hosts at once

gitreel export                       # PNGs in ./gitreel-2026 (or ./gitreel-2026-11 for a month)
gitreel export --out ~/Desktop/cards --theme poster
gitreel export --format svg          # vector files with text as outlines
gitreel export --slides commits,heatmap,archetype
gitreel export --handle @you --gif   # your handle on every card, plus story.gif
gitreel export --video               # plus story.mp4 with music from your year, no ffmpeg needed
gitreel export --save-json           # plus gitreel.json, every number behind the cards
gitreel export --mask-names          # repos as z•••o, people as initials
gitreel export --redact              # safe for work repos

gitreel share                        # your counts in a small file for a friend
gitreel versus friend.json           # one card: you against them
gitreel versus                       # finds the file in ., ~/Downloads or ~/Desktop
gitreel badge                        # an SVG card for your GitHub profile README
gitreel team --root ~/code/our-app   # one card for everyone in a repo

gitreel demo                         # try every theme with made-up data
gitreel themes                       # list themes
gitreel archetypes                   # list archetypes
gitreel update                       # install the latest release
```

Without `--year`, gitreel wraps the current year, or last year during January.
With `--month` or `--quarter`, every slide covers just that stretch and
compares it with the month or quarter before; the cards go to
`./gitreel-2026-11` or `./gitreel-2026-q4`. `share`, `versus`, `badge` and
`team` take the same flags, and `versus` only compares files for the same
period.

### Who is "you"?

gitreel matches commit **author** emails, after applying `.mailmap`. It
reads `user.email` from the git config of every repo it scans, so a work email
set only in work repos is picked up too. If it finds commits under your name
with another email, it tells you the exact `--email` flags to add.

### Repo discovery

The scan walks each `--root` folder (default: the current folder; separate
several with commas, such as `--root ~/code,~/work`) up to `--depth 4` folders
deep. It skips hidden folders and `node_modules`, `target`, `vendor`, `dist`,
`build` and similar; add more with `--skip`. Run it inside a repo and it scans
just that repo. A repo reached from two folders counts once.

### Repos that are only on GitHub

A repo you deleted from your laptop still has your year in it. `--github`
finds them through the [GitHub CLI](https://cli.github.com). The guided run
asks about it when `gh` is installed.

1. It checks that `gh` is installed and logged in. At a terminal it offers to
   run `gh auth login` for you.
2. It lists the repos you have access to that were pushed during the year, plus
   the repos GitHub credits your commits to, and leaves out the ones already
   on this machine (matched by their GitHub remote).
3. It lets you tick the repos to download, with the size of each. Repos
   with your commits on GitHub and repos up to 200 MB start ticked. Without a
   terminal it skips bigger repos that GitHub does not credit to you, and says
   which.
4. It clones them as bare repos into `~/.cache/gitreel/github`
   (`$XDG_CACHE_HOME` or `%LOCALAPPDATA%` when set), without files over 1 MB:
   images, videos and other binaries have no lines to count, so a download is
   usually far smaller than the size GitHub shows. It then scans them like
   local repos. The next run only fetches what changed. Delete the folder to
   remove them.

gitreel never sees your token: `gh` lists the repos and answers git's
credential questions. Your GitHub noreply addresses count as your email, so
commits made on github.com are yours too. Commits still count once, even when
a repo is both on disk and on GitHub.

### Repos on GitLab

`--gitlab` does the same through the [GitLab CLI](https://gitlab.com/gitlab-org/cli)
(`glab`), on gitlab.com or your own GitLab: `--gitlab=gitlab.example.com`
(plain `--gitlab` uses `$GITLAB_HOST`, or gitlab.com). Any host works, with
or without a port. Repeat the flag, or separate hosts with commas, to read
several: `--gitlab --gitlab=git.work.com` or `--gitlab=gitlab.com,git.work.com`.
The guided run asks when `glab` is installed, then asks for the hosts.

- Log in once per host: `glab auth login --hostname git.work.com`. A host
  that fails (no login, unreachable) is skipped and the others still count.

- It lists the projects you are a member of with activity in the year, plus
  the projects you pushed to, subgroups included, and leaves out the ones
  already on this machine.
- `glab repo clone` downloads them with the protocol and login you set up for
  `glab` (SSH, or HTTPS with glab's credential helper), so gitreel never sees
  a token. The cache is `~/.cache/gitreel/gitlab/<host>`.
- Your GitLab noreply address and the emails on your GitLab profile count as
  your email.
- Sizes show only on projects where you have Reporter access or more.

`--github` and `--gitlab` can be used together.

### Versus, badge and team

Three single cards made to be shown next to other people. Each takes
`--theme`, `--out`, `--handle` and `--no-tagline`, and writes into
`./gitreel-2026` (or the month or quarter) like `export`. The guided run
makes them too.

- **Versus.** `gitreel share` writes `gitreel-2026-<name>.json` with your
  name and counts only: no repo names, commit messages, emails or dates
  (`--out` takes a file or a folder). Send it to a friend; they run
  `gitreel versus <file>` and get a card with both names, the score and a bar
  per number. Without a file, `versus` looks for one for the same period in
  this folder, `~/Downloads` and `~/Desktop`, and asks which when there are
  several. Use `--name` to pick the name shown.
- **Badge.** `gitreel badge` writes `badge.svg`, a 900×300 card with your
  commits, archetype, the year strip, streak, active days and top language.
  Text is drawn as outlines, so it looks the same on GitHub. Commit it to your
  profile repo and add `![My 2026 in git](badge.svg)` to the README.
- **Team.** `gitreel team` counts every author in the scanned repos: the
  team's commits, the top five people and awards such as longest streak,
  night owl and the cleaner. Run it on a repo you share. People's names need
  a yes; otherwise they show as initials (`--mask-names` without asking,
  `--show-private` to include names).

The rules are in [docs/METRICS.md](docs/METRICS.md#versus).

## Privacy

Nothing leaves your machine. Cards contain private details only when you say
so. The only network access is `--github` and `--gitlab`, which download your
own repos from GitHub or GitLab, and `gitreel update`, which downloads the
latest release. The guided run (`gitreel` in a terminal) also asks GitHub for
the latest version number before its first question and offers the update;
the request says nothing about you or your repos, and
`GITREEL_NO_UPDATE_CHECK=1` turns it off. None of these
uploads anything. The guided run remembers your answers (folders, emails,
themes, handle, blocked words) in a file in your config folder on this
machine. The file `gitreel share` writes holds your name and
counts only, and goes nowhere unless you send it. `export --save-json` writes
every number to `gitreel.json` next to the cards, with private details hidden
the same way as on the cards.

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
   "repo A": slides whose story is a name (repos, collaborators, eras named
   after repos) are skipped,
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
gitreel export --redact --blocklist "acme,project-x"
```

## How the numbers work

The short version: non-merge commits you authored, in the year, by the time
zone recorded in each commit, deduplicated across clones. Lockfiles, build
output, vendored code and single-file changes over 5,000 lines are left out of
line counts. Bots and coding agents are not collaborators.

The full rules, including every archetype threshold, are in
[docs/METRICS.md](docs/METRICS.md).

**Known limits:** squashed commits count once; shallow clones miss older
history (gitreel warns you); only repos on this machine are scanned.

## How it is built

A Cargo workspace with three crates:

| Crate | Job |
| --- | --- |
| `gitreel-core` | Finds repos, reads git with [`gix`](https://github.com/GitoxideLabs/gitoxide) (no `git` binary), computes metrics, privacy. No visual I/O. |
| `gitreel-render` | Builds each card as SVG and rasterizes it with [`resvg`](https://github.com/linebender/resvg). Fonts are embedded, so output is identical on every machine. Writes the GIF, and the MP4 with its soundtrack (H.264 and AAC, both encoded in Rust). |
| `gitreel` | The CLI: preview, prompts and export. |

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

Made with gitreel? Share your cards with **#gitreel**.
