//! Highlight slides: write and delete, shipping and fun facts.
//!
//! Layouts follow the same frame as the core slides: an eyebrow at y = 430,
//! a hero below it, and content that ends above y = 1700.

use gitreel_core::model::{BigCommit, HotFile};
use gitreel_core::slides::fun_fact_count;

use super::{BOTTOM, Ctx, int, pct, plural};
use crate::svg::Anchor;
use crate::theme::{CONTENT_W, MARGIN, Style, W};

// ── Big moments ────────────────────────────────────────────────────────────

pub(super) fn moments(c: &mut Ctx) {
    let w = c.w;
    c.eyebrow(430.0, "Write, delete, repeat");
    let mut y = c.floor;
    let ch = &w.churn;
    if ch.total.added + ch.total.deleted > 0 {
        y = totals(c, y);
    }
    let m = &w.moments;
    let add_color = c.hero_color();
    let del_color = if c.t.style == Style::Poster { c.p.fg } else { c.p.accent2 };
    let rows = [
        m.big_bang.as_ref().map(|b| (b, format!("+{}", int(b.added)), add_color, "added in one commit")),
        m.purge.as_ref().map(|b| (b, format!("−{}", int(b.deleted)), del_color, "deleted in one commit")),
    ];
    let floor = if m.hot_file.is_some() { BOTTOM - HOT_FILE_H - 30.0 } else { BOTTOM };
    for (big, number, color, caption) in rows.into_iter().flatten() {
        if y + BIG_ROW_H > floor {
            break;
        }
        big_commit(c, y, big, &number, caption, color);
        y += BIG_ROW_H;
    }
    if let Some(hot) = &m.hot_file {
        hot_file(c, (y + 40.0).max(BOTTOM - HOT_FILE_H), hot);
    }
}

const HOT_FILE_H: f32 = 270.0;
/// Height of one biggest-commit row.
const BIG_ROW_H: f32 = 130.0;

fn commits(n: u32) -> String {
    plural(u64::from(n), "commit", "commits")
}

/// Lines written and deleted all year, and the ratio between them.
/// Returns the y where the next block may start.
fn totals(c: &mut Ctx, top: f32) -> f32 {
    let ch = &c.w.churn;
    let face = c.t.display;
    let add_color = c.hero_color();
    let del_color = if c.t.style == Style::Poster { c.p.fg } else { c.p.accent2 };
    let (fg, muted) = (c.p.fg, c.p.muted);

    let added = format!("+{}", int(ch.total.added));
    let deleted = format!("−{}", int(ch.total.deleted));
    let max = 150.0 * c.t.display_scale;
    let size = face.fit(&added, CONTENT_W, max, 60.0).min(face.fit(&deleted, CONTENT_W, max, 60.0));
    let first = top + 30.0 + face.font.cap_height(size);
    let size = c.display_size(size, first);
    let extra = c.glow_attr();
    c.svg.text_with(MARGIN - 6.0, first, face, size, add_color, Anchor::Start, &added, &extra);
    c.svg.text(MARGIN, first + 52.0, c.t.body, 32.0, muted, Anchor::Start, "lines written");
    let second = first + 84.0 + face.font.cap_height(size);
    c.svg.text_with(MARGIN - 6.0, second, face, size, del_color, Anchor::Start, &deleted, &extra);
    c.svg.text(MARGIN, second + 52.0, c.t.body, 32.0, muted, Anchor::Start, "lines deleted");

    let ratio = (ch.delete_ratio * 100.0).round();
    let line = if ch.total.added == 0 {
        "Pure deletion. The best code is no code.".to_string()
    } else if ratio >= 100.0 {
        format!("You deleted more than you wrote: {ratio:.0} lines gone for every 100 added.")
    } else {
        format!("You deleted {ratio:.0} lines for every 100 you wrote.")
    };
    let after = c.para(MARGIN, second + 124.0, &line, 40.0, fg, CONTENT_W, 2, Anchor::Start);
    c.svg.line(MARGIN, after + 10.0, W - MARGIN, after + 10.0, fg, 2.0, 0.25);
    after + 40.0
}

/// One big commit as a row: the number on the left, what it was on the right.
fn big_commit(c: &mut Ctx, top: f32, big: &BigCommit, number: &str, caption: &str, color: &'static str) {
    let face = c.t.display;
    let value_w = 330.0;
    let size = face.fit(number, value_w - 30.0, 96.0 * c.t.display_scale, 40.0);
    let baseline = top + 20.0 + face.font.cap_height(size);
    c.svg.text(MARGIN - 4.0, baseline, face, size, color, Anchor::Start, number);
    let (fg, muted, mono) = (c.p.fg, c.p.muted, c.mono());
    let x = MARGIN + value_w;
    let width = CONTENT_W - value_w;
    let mut y = top + 34.0;
    c.svg.text(x, y, c.t.body, 32.0, fg, Anchor::Start, caption);
    if let Some(subject) = &big.subject {
        y += 42.0;
        let subject = mono.truncate(&format!("“{subject}”"), 26.0, width);
        c.svg.text(x, y, mono, 26.0, muted, Anchor::Start, &subject);
    }
    let meta: Vec<String> = big.date.map(|d| d.short()).into_iter().chain(big.repo.clone()).collect();
    if !meta.is_empty() {
        y += 36.0;
        let line = mono.truncate(&meta.join("  ·  "), 24.0, width);
        c.svg.text(x, y, mono, 24.0, muted, Anchor::Start, &line);
    }
}

/// The file edited in the most commits, in a panel from `top` to the content floor.
fn hot_file(c: &mut Ctx, top: f32, hot: &HotFile) {
    let pad = 48.0;
    let inner = CONTENT_W - 2.0 * pad;
    c.panel(MARGIN, top, CONTENT_W, BOTTOM - top);
    let lc = c.label_color();
    c.svg.text(MARGIN + pad, top + 66.0, c.t.label, 26.0, lc, Anchor::Start, "The file you couldn't leave alone");
    let mono = c.mono();
    let fg = c.p.fg;
    let muted = c.p.muted;
    // Long paths keep their end: the file name is the interesting part.
    let size = mono.fit(&hot.path, inner, 52.0, 30.0);
    let path = tail(&hot.path, |p| mono.measure(p, size) <= inner);
    c.svg.text(MARGIN + pad, top + 160.0, mono, size, fg, Anchor::Start, &path);
    let mut meta = format!("edited in {}", commits(hot.commits));
    if let Some(repo) = &hot.repo {
        meta.push_str(&format!("  ·  {repo}"));
    }
    let meta = c.t.body.truncate(&meta, 32.0, inner);
    c.svg.text(MARGIN + pad, top + 222.0, c.t.body, 32.0, muted, Anchor::Start, &meta);
}

/// The longest end of `path` that `fits`, starting at a folder boundary, with `…/` in front.
fn tail(path: &str, fits: impl Fn(&str) -> bool) -> String {
    if fits(path) {
        return path.to_string();
    }
    let mut rest = path;
    while let Some((_, after)) = rest.split_once('/') {
        rest = after;
        let candidate = format!("…/{rest}");
        if fits(&candidate) {
            return candidate;
        }
    }
    format!("…/{rest}")
}

// ── Shipped ────────────────────────────────────────────────────────────────

pub(super) fn shipping(c: &mut Ctx) {
    let s = &c.w.shipping;
    c.eyebrow(430.0, "What you shipped");
    let fg = c.p.fg;
    let muted = c.p.muted;

    // Up to two big counts side by side.
    let counts: Vec<(u32, &str)> =
        [(s.new_projects, "new projects", "new project"), (s.releases, "releases", "release")]
            .into_iter()
            .filter(|(n, _, _)| *n > 0)
            .map(|(n, many, one)| (n, if n == 1 { one } else { many }))
            .collect();
    let mut y = 430.0;
    if !counts.is_empty() {
        let colw = CONTENT_W / counts.len() as f32;
        let face = c.t.display;
        let base = 720.0;
        let size = c.display_size(240.0 * c.t.display_scale, base);
        let colors = [c.hero_color(), if c.t.style == Style::Poster { c.p.fg } else { c.p.accent2 }];
        let extra = c.glow_attr();
        for (i, (n, label)) in counts.iter().enumerate() {
            let x = MARGIN + i as f32 * colw;
            let text = int(u64::from(*n));
            let fitted = size.min(face.fit(&text, colw - 32.0, size, 48.0));
            c.svg.text_with(x - 6.0, base, face, fitted, colors[i], Anchor::Start, &text, &extra);
            c.svg.text(x, base + 64.0, c.t.body, 38.0, fg, Anchor::Start, label);
        }
        y = base + 64.0;
        if !s.new_project_names.is_empty() {
            let names = s.new_project_names.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
            let more = s.new_project_names.len().saturating_sub(3);
            let line = if more > 0 {
                format!("Born this {}: {names} and {more} more.", c.w.period.noun())
            } else {
                format!("Born this {}: {names}.", c.w.period.noun())
            };
            y = c.para(MARGIN, y + 70.0, &line, 32.0, muted, CONTENT_W, 2, Anchor::Start) - 30.0;
        }
    }

    // Commit types, when the user writes conventional commits.
    if s.types.is_empty() {
        return;
    }
    let top = (y + 120.0).max(1000.0);
    let lc = c.label_color();
    c.svg.text(MARGIN, top, c.t.label, 26.0, lc, Anchor::Start, "Your commits, by type");
    let bar = if c.t.style == Style::Poster { c.p.fg } else { c.p.accent };
    let surface = c.p.surface;
    let max = s.types.first().map_or(1.0, |t| t.share.max(0.01));
    let rows = (((BOTTOM - 120.0 - top) / 92.0) as usize).clamp(1, 5);
    let mut ry = top + 80.0;
    for t in s.types.iter().take(rows) {
        c.svg.text(MARGIN, ry, c.mono(), 36.0, fg, Anchor::Start, &t.kind);
        let value = format!("{}  ·  {}", int(u64::from(t.commits)), pct(t.share));
        c.svg.text(W - MARGIN, ry, c.mono(), 28.0, muted, Anchor::End, &value);
        c.svg.rect(MARGIN, ry + 18.0, CONTENT_W, 12.0, 6.0, surface, 1.0);
        c.svg.rect(MARGIN, ry + 18.0, (CONTENT_W as f64 * t.share / max) as f32, 12.0, 6.0, bar, 1.0);
        ry += 92.0;
    }

    let count = |kind: &str| s.types.iter().find(|t| t.kind == kind).map_or(0, |t| t.commits);
    let (feat, fix) = (count("feat"), count("fix"));
    if feat > 0 && fix > 0 && ry + 40.0 < BOTTOM {
        let ratio = f64::from(feat) / f64::from(fix);
        let line = if ratio >= 1.0 {
            format!("{ratio:.1} features for every fix.")
        } else {
            format!("{:.1} fixes for every feature.", 1.0 / ratio)
        };
        c.para(MARGIN, (ry + 40.0).max(BOTTOM - 20.0), &line, 40.0, fg, CONTENT_W, 1, Anchor::Start);
    }
}

// ── Fun facts ──────────────────────────────────────────────────────────────

pub(super) fn fun_facts(c: &mut Ctx) {
    let f = &c.w.fun;
    c.eyebrow(430.0, "Fun facts");
    let mut facts: Vec<(String, String)> = Vec::new();
    if let Some(r) = &f.rapid_fire {
        let when = match r.date {
            Some(d) => format!(" on {}, starting {}", d.short(), r.clock),
            None => format!(", starting {}", r.clock),
        };
        facts.push((int(u64::from(r.commits)), format!("commits inside one hour{when}.")));
    }
    if f.time_zones >= 2 {
        facts.push((f.time_zones.to_string(), "time zones you committed from.".into()));
    }
    if !f.special_days.is_empty() {
        let days = f.special_days.join(", ");
        let label = if f.special_days.len() == 1 { "holiday" } else { "holidays" };
        facts.push((f.special_days.len().to_string(), format!("{label} with a commit: {days}.")));
    }
    if f.reverts > 0 {
        let what = if f.reverts == 1 { "revert. Even you change your mind." } else { "reverts. Ctrl+Z, but for git." };
        facts.push((int(u64::from(f.reverts)), what.into()));
    }
    if f.wips > 0 {
        let what = if f.wips == 1 { "commit said WIP." } else { "commits said WIP. Some still are." };
        facts.push((int(u64::from(f.wips)), what.into()));
    }
    debug_assert_eq!(facts.len(), fun_fact_count(c.w));

    // Rows share the space below the eyebrow; a short list sits in the middle of it.
    let (area_top, n) = (520.0, facts.len().max(1) as f32);
    let row = ((BOTTOM - area_top) / n).min(250.0);
    let top = area_top + (BOTTOM - area_top - row * n) / 2.0;
    let value_w = 260.0;
    let face = c.t.display;
    let fg = c.p.fg;
    let line_color = c.p.fg;
    let colors = [c.hero_color(), if c.t.style == Style::Poster { c.p.fg } else { c.p.accent2 }];
    for (i, (value, text)) in facts.iter().enumerate() {
        let y = top + i as f32 * row;
        if i > 0 {
            c.svg.line(MARGIN, y, W - MARGIN, y, line_color, 2.0, 0.18);
        }
        let size = face.fit(value, value_w - 30.0, 140.0 * c.t.display_scale, 48.0);
        let baseline = y + row / 2.0 + face.font.cap_height(size) / 2.0;
        c.svg.text(MARGIN - 4.0, baseline, face, size, colors[i % 2], Anchor::Start, value);
        let lines = c.t.body.wrap(text, 36.0, CONTENT_W - value_w, 3);
        let first = y + row / 2.0 - (lines.len() as f32 - 1.0) * 23.0 + 12.0;
        for (j, line) in lines.iter().enumerate() {
            c.svg.text(MARGIN + value_w, first + j as f32 * 46.0, c.t.body, 36.0, fg, Anchor::Start, line);
        }
    }
}
