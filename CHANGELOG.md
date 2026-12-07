# Changelog

## Unreleased

- Four new slides: month by month (with your comeback after the longest break),
  big moments (biggest addition, biggest deletion, the file you edited most),
  shipped (new projects, release tags, commit types) and fun facts (rapid fire,
  time zones, holidays, reverts, WIP).
- Year-over-year change on the commits slide and the summary.
- Redesigned summary with the archetype as the headline, plus a wide 1200×630
  version (`summary-wide.png`) for X and link previews.
- `--gif` writes `story.gif`, an animated story of the chosen slides.
- `--handle @you` puts your handle in the footer of every card.
- Two new archetypes: The Founder and The Release Captain.
- Poster is the default theme. Neon drops its gradient glows: the background
  is now your year, one dot per day. Each theme has its own labels, callouts,
  tags and archetype emblem.
- The poster archetype slide no longer runs into the footer ticker.
- Plain `devwrapped` in a terminal is now a guided interview that ends with
  the cards. Piped output and `--json` still only print.
- `--mask-names` shows repos as `z•••o` and people as initials instead of
  hiding them.
- One-line installers (`install.sh`, `install.ps1`) that fetch the latest
  GitHub release and check its checksum. Linux builds are now static (musl),
  and release archives no longer carry the version in their name.

## 0.1.0

First release.

- Scan every git repo below a folder with `gix`, in parallel, read-only.
- Nine slides: year in commits, favorite word, heatmap, time habits,
  deleted vs written, repos, language journey, collaborators, archetype.
- Combined 1080×1350 summary image.
- Four themes: neon, paper, terminal, poster. PNG and outline SVG output.
- Terminal preview with a heatmap and hour sparkline; `--json` output.
- Privacy: slide-by-slide consent, automatic secret scanner, `--redact`, blocklists.
- `.mailmap` support, duplicate-clone deduplication, commit time zones,
  warnings for shallow clones and unmatched emails.
- `devwrapped demo` with a made-up year.
