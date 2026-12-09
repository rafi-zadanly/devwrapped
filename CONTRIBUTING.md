# Contributing

Thanks for helping. gitreel stays small on purpose: local only, one
command, one moment per slide, honest numbers.

## Setup

```bash
cargo test --workspace          # unit tests, a real-git scan test, render smoke tests
cargo run -- demo --preview     # preview the made-up demo year
cargo run -- demo --theme all   # write demo cards for every theme
```

The integration test in `crates/core/tests/scan.rs` builds small repos with
the `git` binary. The scanner itself never calls `git`.

## Where things live

The pipeline runs left to right; each step is a pure function of the last one,
except the scan.

```
discover::find_repos → scan::scan → metrics::compute → privacy → render → files
     (folders)        (ScanResult)      (Wrapped)      (Wrapped)   (SVG/PNG/GIF)
```

| Path | What |
| --- | --- |
| `crates/core/src/discover.rs` | Finding repos below a folder |
| `crates/core/src/scan.rs` | Reading commits with `gix` into a `ScanResult` |
| `crates/core/src/model.rs` | Every data type: `CommitRecord`, `ScanResult`, `Wrapped` |
| `crates/core/src/metrics/mod.rs` | Core numbers: totals, words, calendar, habits, churn, repos, languages, people |
| `crates/core/src/metrics/highlights.rs` | Story extras: biggest month and longest break, big moments, shipping, fun facts |
| `crates/core/src/metrics/eras.rs` | Splitting the year into eras |
| `crates/core/src/metrics/mood.rs` | The commit mood arc and its forecast |
| `crates/core/src/archetype.rs` | Archetype rules and thresholds |
| `crates/core/src/privacy.rs` | Secret scanner, `mask_names`, and the `hide_*` / `redact` functions |
| `crates/core/src/slides.rs` | Which slides exist, when each has data, what each reveals |
| `crates/core/src/demo.rs` | The made-up year behind `gitreel demo` and the tests |
| `crates/render/src/theme.rs` | Themes: palettes, fonts, backgrounds, frames |
| `crates/render/src/slides/mod.rs` | Drawing context (`Ctx`) and the core slide layouts |
| `crates/render/src/slides/highlights.rs` | Layouts for the highlight slides |
| `crates/render/src/slides/arcs.rs` | Layouts for the slides that follow the whole period (mood, eras) |
| `crates/render/src/summary.rs` | The portrait and wide summary images |
| `crates/render/src/video.rs`, `mp4.rs` | The story video and the MP4 file around it |
| `crates/render/src/music.rs`, `aac.rs` | The soundtrack: writing the song from the numbers, and encoding it |
| `crates/cli/src/` | Arguments, the guided interview, terminal preview, export |

## Rules of thumb

- **Change a metric, change `docs/METRICS.md`** in the same pull request.
- **No network code.** No HTTP clients, no telemetry, not even optional.
- **Hide, don't fake.** When a detail is private, remove it (`None`, empty list).
  Never draw placeholders like "repo A"; a slide with nothing left is skipped.
- Slide layouts use a 1080×1920 canvas. Keep content between the eyebrow at
  y = 430 and y = 1700, and size display text with its cap height (see
  `Face::below` and `display_size`): condensed fonts are much taller than wide.
- Fonts must be OFL or similarly permissive and live in
  `crates/render/assets/fonts` with their license.
- `cargo fmt`, `cargo clippy --all-targets -- -D warnings` and `cargo test` must pass.

### Adding a slide

1. Compute the data in `crates/core/src/metrics/` and add its type to
   `model.rs`. Add a unit test with `crate::testing::{commit, scan}`.
2. If it holds names, paths, messages or dates, clear them in the matching
   `hide_*` function in `privacy.rs` and mask them in `Scanner::scrub` and
   `mask_names`. The tests `redaction_removes_name_slides` and
   `masking_keeps_name_slides` fail if the JSON still leaks a demo name.
3. Add a `SlideKind` in `slides.rs`: its place in `ALL`, id, title,
   availability rule and `sensitive_details`.
4. Draw it in `crates/render/src/slides/` and print it in
   `crates/cli/src/preview.rs`.
5. Give the demo in `demo.rs` enough data for it: the render test checks that
   the demo shows every slide.
6. Look at it in every theme with the gallery example, then update
   `docs/METRICS.md`, the README slide table and `CHANGELOG.md`.

### Adding a theme

Add a `Theme` and a `Style` in `crates/render/src/theme.rs`. Its palettes
cycle through the slides, so neighbors always differ. The compiler then points
at every `match` on `Style`: the background and frame in `theme.rs`, and the
kicker, panel, tag and archetype emblem in `slides/mod.rs` and `summary.rs`.
Give the theme its own answer for each instead of copying another one. Run
`cargo run --release -p gitreel-render --example gallery -- out <theme-id>`
and check every card with long names, redacted data and tiny years. Without a
theme id, the gallery also writes `demo.gif`, the README's animated story.

## Tuning archetypes

The thresholds are guesses. The most useful contribution is data: run
`gitreel --json`, and share the shares and counts (not names or messages)
in an issue, together with which archetype you expected.

## Releasing

1. Set the version in `Cargo.toml` (`[workspace.package]` and the two
   `workspace.dependencies`), then run `cargo build` to update `Cargo.lock`.
2. In `CHANGELOG.md`, rename `[Unreleased]` to `[X.Y.Z] - YYYY-MM-DD`, start
   a new empty `[Unreleased]` above it and update the links at the bottom.
3. Commit as `chore: release vX.Y.Z`, then `git tag vX.Y.Z && git push --tags`.

The release workflow builds every target, writes `SHA256SUMS` and uses the
version's CHANGELOG section as the release notes. It fails if that section
is missing.
