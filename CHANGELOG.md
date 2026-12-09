# Changelog

Notable changes to gitreel. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.5.14] - 2026-12-09

### Changed

- Just looking is now a clear way out of the guided run: press Esc (or `q`)
  when it asks what to make, or pick nothing. It says nothing was made and
  prints the command that makes your story cards later, with your answers.
  Before, picking nothing ended the run without a word.
- Ctrl+C now ends with a short "Stopped." instead of a blank line, and shows
  the cursor again the same way on macOS, Linux and Windows.

## [0.5.13] - 2026-12-09

### Added

- The guided run checks for a new gitreel release before its first question
  and offers to update. Say yes and it installs the release, then starts it
  with the same arguments; say no, or have no network, and the run goes on as
  usual. The check sends nothing about you or your repos, waits at most two
  seconds, and `GITREEL_NO_UPDATE_CHECK=1` turns it off.

### Changed

- The `story.mp4` soundtrack is now a quiet lo-fi song instead of a
  chiptune: soft seventh chords, a sine bass and a bell melody with a little
  echo, and no drums. The melody walks through your year once and moves in
  small steps, so it sounds like a tune rather than raw data, and the song is
  quiet enough (about −20 LUFS) to sit under a song you add in your app.

## [0.5.12] - 2026-12-09

### Added

- An eras slide: your year in two to four eras, each named after the language
  that led it ("The Rust era"), or after the repo when you wrote one language
  all year. Bars show the commits per month in each era's color, and each era
  can carry one vibe: your busiest stretch, after dark or the cleanup. The
  rules are in `docs/METRICS.md`.
- A commit mood slide: your messages as a weather report ("Mostly sunny",
  "Stormy" or "Sun and storms"), with the mood week by week (day by day for
  a month) as a line: wins above, struggles below. It names your best week
  and your rock bottom, with the commit that sounds most like each. The
  quotes are commit messages, so `export` asks before showing them.
- `story.mp4` has a soundtrack: a short chiptune written from your year. The
  commits per week are the melody, the peak hour sets the key, late nights or
  a stormy mood make it minor, and busy days make it faster. It is encoded in
  gitreel like the video, so there is still no ffmpeg to install. Add
  `--no-music` for a silent video.

### Changed

- `story.gif` is now full size, 1080×1920 like the cards and the video,
  instead of half size. The file is bigger (about 1 MB per slide).

## [0.5.11] - 2026-12-09

### Fixed

- Ctrl+C at a prompt left the terminal without a cursor. gitreel now shows it
  again and exits quietly with code 130.
- A remembered folder that no longer exists made the folders question refuse
  its own default; missing folders now drop out of the default.
- The GitLab hosts question can be left empty to skip GitLab after all.
- In the guided run, a GitHub or GitLab download that fails (no login, no
  network) is skipped with a note, and the run goes on with the local repos.

## [0.5.10] - 2026-12-09

### Fixed

- For a month or a quarter, the slide picker, the privacy questions and the
  terminal preview said "Year in commits"; they now say "Month in commits" or
  "Quarter in commits", like the card.
- Picking the versus card in the guided run without a friend's share file
  left no way past the path question. Leave it empty, or pick "Skip the
  versus card" from the list, to go on without it.

## [0.5.9] - 2026-12-09

### Added

- The guided run asks what to make: story cards, badge, versus card, share
  file or team card, any mix. It asks only what those need, and one that fails
  (such as a team card for a repo with one author) does not stop the rest.
- The guided run remembers your answers in your config folder
  (`~/.config/gitreel/answers.json`) and offers them as the defaults next time.
- After the guided run, gitreel prints the commands that make the same things
  without the questions, and offers to open the output folder.
- `gitreel versus` without a file finds your friend's share file for the same
  period in this folder, `~/Downloads` or `~/Desktop`, and asks which when
  there are several.
- `gitreel share --out` takes a folder as well as a file.
- `--github` and `--gitlab` downloads show live progress for each repo, the
  time each took and the total.

### Fixed

- `gitreel update` could say the old version was the latest for a while after
  a release; it now asks the GitHub API first.
- A failed download shows git's actual error, not its last line of advice.
- Help text said "year" where a month or quarter works too.

## [0.5.8] - 2026-12-09

### Fixed

- Lines written were far too high. Moved files now count only what changed
  (rename detection), a commit changing more than 10,000 lines (an import, a
  scaffold or a mass move) keeps its commit but not its lines, and hidden
  folders such as `.agents` or `.next`, translations (`.po`), data files
  (`.csv`) and code generators' output no longer count. On one real year this
  took 1.43 million added lines down to 0.76 million.
- A rebased or cherry-picked copy of a commit counted twice; it now counts once.
- Daylight saving no longer makes one place look like two time zones.
- "reverted …" or "revertible …" in a subject no longer counts as a revert.

## [0.5.7] - 2026-12-09

### Added

- `export --save-json`, and a question in the guided run, write
  `gitreel.json` next to the cards: every number, with private details hidden
  the same way as on the cards.

## [0.5.6] - 2026-12-08

### Added

- `--video` (and a question in the guided run) writes `story.mp4`: the slides
  at 1080×1920, 2.5 seconds each with a crossfade, for Reels, Stories and
  TikTok. gitreel encodes the H.264 itself, so no ffmpeg is needed.
- `--month 2026-11` and `--quarter 2026-Q4` wrap one month or quarter instead
  of a year, compared with the one before. The guided run asks for the whole
  year, a quarter or a month. The heatmap shows one big calendar for a month
  and a week strip for a quarter; the summary shows weekly bars.
- An animated demo in the README.

## [0.5.5] - 2026-12-08

### Added

- `--gitlab` takes several hosts: repeat it (`--gitlab --gitlab=git.work.com`)
  or separate hosts with commas. The guided run asks for comma-separated
  hosts. When one host fails, gitreel skips it and reads the others.

## [0.5.4] - 2026-12-08

### Added

- `--gitlab` reads your repos that are only on GitLab, through the GitLab CLI
  (`glab`): gitlab.com, or your own GitLab with `--gitlab=HOST`. Same picker,
  sizes and cache as `--github`, subgroups included. The guided run asks when
  `glab` is installed, and for the host.

## [0.5.3] - 2026-12-08

### Added

- `gitreel share` and `gitreel versus FILE`: a friend sends a small file with
  their yearly counts (no repo names, messages, emails or dates) and you get
  one card comparing both years, with a score.
- `gitreel badge`: a 900×300 SVG card for a GitHub profile README.
- `gitreel team`: one card for everyone who committed to the scanned repos,
  with a leaderboard and awards. Names need a yes; otherwise initials.

### Changed

- A card made on its own shows no `01 / 01` counter.

## [0.5.2] - 2026-12-08

### Changed

- `--github` lets you tick which repos to download, with the size of each.
  Repos with your commits on GitHub and repos up to 200 MB start ticked.
  Without a terminal, bigger repos that GitHub does not credit to you are
  skipped and named.
- GitHub downloads leave out files over 1 MB (images, videos, binaries),
  which have no lines to count. The numbers stay the same; downloads get much
  smaller.

## [0.5.1] - 2026-12-08

### Added

- Tab completes folder names in the guided run's folders question, like a
  shell: relative to the current folder, with `~`, one folder at a time after
  each comma.

## [0.5.0] - 2026-12-08

### Added

- `gitreel update` installs the latest release into the folder gitreel is
  in, with the same checksum check as the install script. It does nothing
  when you are already up to date.

## [0.4.0] - 2026-12-08

### Added

- Scan several folders at once: `--root ~/code,~/work`. The guided run asks
  for folders the same way. A repo reached from two folders counts once.

### Changed

- The guided run checks answers as you type: folders must exist, the year
  must be from 2005 to this year, and extra emails must look like emails.
- The GitHub question in the guided run asks to look for your repos first;
  the download is confirmed afterwards, with the list, the size and the
  folder.

## [0.3.2] - 2026-12-08

### Fixed

- Contributing many commits to an open source project from a fork no longer
  makes its maintainers your collaborators. In a repo with an `upstream`
  remote, people count only when you made 20% or more of the year's commits.

## [0.3.1] - 2026-12-08

### Fixed

- The guided run (plain `gitreel` in a terminal) now asks whether to include
  your repos that are only on GitHub, when the GitHub CLI is installed. The
  default answer is no.

## [0.3.0] - 2026-12-08

### Added

- `--github` also reads your repos that are only on GitHub, such as ones you
  deleted from this machine. It uses the GitHub CLI (`gh`), offers to log you
  in, asks before downloading, and keeps the clones in
  `~/.cache/gitreel/github`. Your GitHub noreply addresses count as your
  emails. Without the flag, gitreel still never touches the network.

## [0.2.2] - 2026-12-08

### Fixed

- A pull request to someone else's project no longer makes its maintainers
  your collaborators. People in the same repos count only where you made 5 or
  more commits (or 20% of the year's commits), and only while you worked
  there.

## [0.2.1] - 2026-12-08

### Added

- The first slide shows your first and last commit of the year.
- The time habits slide shows your share of weekend commits.
- The archetype slide compares active days, longest streak and active repos
  with last year.
- The summary cards say what the year strip is.

### Changed

- Fewer, fuller slides: 11 instead of 13. The month-by-month slide moved into
  the heatmap (biggest month and longest break), and the deleted-vs-written
  slide merged with big moments into **Write, delete, repeat** (slide id
  `moments`). The slide ids `rhythm` and `churn` are gone from `--slides`.
- Numbers no longer repeat across slides, such as the commit rate and the
  active-day count.
- The collaborators slide lists people from your repos when you have only one
  or two co-authors.

## [0.2.0] - 2026-12-07

### Changed

- **Renamed from devwrapped to gitreel**, because the old name was shared by
  many similar projects. The command is now `gitreel`, cards go to
  `./gitreel-<year>`, the install folder variable is `GITREEL_INSTALL_DIR` and
  the repo moved to `rafi-zadanly/gitreel`. To switch, delete the old
  `devwrapped` binary and run the installer again.

## [0.1.0] - 2026-12-07

The first release.

### Added

- **Scan.** Finds every git repo below a folder and reads it with `gix`, in
  parallel and read-only. No `git` binary, no network. Applies `.mailmap`,
  reads `user.email` from each repo, deduplicates clones and keeps each
  commit's own time zone.
- **Thirteen slides:** year in commits (with the change since last year), month
  by month, favorite word, heatmap, time habits, big moments, deleted vs
  written, shipped, repos, language journey, collaborators, fun facts and
  archetype. Slides without enough data are skipped.
- **Thirteen archetypes**, each earned by a documented rule in
  [docs/METRICS.md](docs/METRICS.md).
- **Summary cards:** a 1080×1350 portrait and a 1200×630 wide card for X and
  link previews.
- **Four themes,** each with its own labels, callouts, tags and archetype
  emblem: `poster` (default), `paper`, `neon` (your year as a field of dots)
  and `terminal`.
- **Output:** PNG, or SVG with text as outlines. `--gif` adds `story.gif`, and
  `--handle @you` puts your handle in every footer.
- **Guided run.** Plain `devwrapped` in a terminal asks for the folder, year
  and emails, shows a preview and walks you to the cards. Flags skip their
  question; piped output and `--json` only print.
- **Privacy:** a terminal preview first, slide-by-slide consent, an automatic
  scanner for secrets, ticket ids and links, `--mask-names` (repos as
  `z•••o`, people as initials), `--redact` and blocklists.
- **Warnings** for shallow clones and for commits under your name with an
  email devwrapped does not know.
- `devwrapped demo` with a made-up year, plus `themes` and `archetypes`
  listings.
- **Install:** prebuilt, static binaries for macOS, Linux and Windows on GitHub
  Releases, one-line installers that check SHA-256 checksums, and
  `cargo install --git`.

[Unreleased]: https://github.com/rafi-zadanly/gitreel/compare/v0.5.14...HEAD
[0.5.14]: https://github.com/rafi-zadanly/gitreel/compare/v0.5.13...v0.5.14
[0.5.13]: https://github.com/rafi-zadanly/gitreel/compare/v0.5.12...v0.5.13
[0.5.12]: https://github.com/rafi-zadanly/gitreel/compare/v0.5.11...v0.5.12
[0.5.11]: https://github.com/rafi-zadanly/gitreel/compare/v0.5.10...v0.5.11
[0.5.10]: https://github.com/rafi-zadanly/gitreel/compare/v0.5.9...v0.5.10
[0.5.9]: https://github.com/rafi-zadanly/gitreel/compare/v0.5.8...v0.5.9
[0.5.8]: https://github.com/rafi-zadanly/gitreel/compare/v0.5.7...v0.5.8
[0.5.7]: https://github.com/rafi-zadanly/gitreel/compare/v0.5.6...v0.5.7
[0.5.6]: https://github.com/rafi-zadanly/gitreel/compare/v0.5.5...v0.5.6
[0.5.5]: https://github.com/rafi-zadanly/gitreel/compare/v0.5.4...v0.5.5
[0.5.4]: https://github.com/rafi-zadanly/gitreel/compare/v0.5.3...v0.5.4
[0.5.3]: https://github.com/rafi-zadanly/gitreel/compare/v0.5.2...v0.5.3
[0.5.2]: https://github.com/rafi-zadanly/gitreel/compare/v0.5.1...v0.5.2
[0.5.1]: https://github.com/rafi-zadanly/gitreel/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/rafi-zadanly/gitreel/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/rafi-zadanly/gitreel/compare/v0.3.2...v0.4.0
[0.3.2]: https://github.com/rafi-zadanly/gitreel/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/rafi-zadanly/gitreel/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/rafi-zadanly/gitreel/compare/v0.2.2...v0.3.0
[0.2.2]: https://github.com/rafi-zadanly/gitreel/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/rafi-zadanly/gitreel/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/rafi-zadanly/gitreel/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/rafi-zadanly/gitreel/releases/tag/v0.1.0
