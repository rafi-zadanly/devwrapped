# Changelog

Notable changes to devwrapped. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/).

## [Unreleased]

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

[Unreleased]: https://github.com/rafi-zadanly/devwrapped/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/rafi-zadanly/devwrapped/releases/tag/v0.1.0
