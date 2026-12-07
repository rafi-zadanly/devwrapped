//! Highlight slides: month by month, big moments, shipping and fun facts.
//!
//! Layouts follow the same frame as the core slides: an eyebrow at y = 430,
//! a hero below it, and content that ends above y = 1700.

use devwrapped_core::date::{long_month_name, short_month_name};
use devwrapped_core::model::BigCommit;
use devwrapped_core::slides::fun_fact_count;

use super::{Ctx, int, pct, plural};
use crate::svg::Anchor;
use crate::theme::{CONTENT_W, MARGIN, Style, W};

/// Lowest y any slide content may use; the frame footer sits below.
const BOTTOM: f32 = 1700.0;

// ── Month by month ─────────────────────────────────────────────────────────

pub(super) fn rhythm(c: &mut Ctx) {
    let r = &c.w.rhythm;
    c.eyebrow(430.0, "Your biggest month");
    let Some(best) = r.best_month else { return };
    let hero = c.hero_color();
    let size = c.hero(MARGIN - 6.0, 660.0, long_month_name(best), 230.0, CONTENT_W, hero, Anchor::Start);
    let fg = c.p.fg;
    let muted = c.p.muted;
    let line = format!("{} — more than any other month.", plural(u64::from(r.by_month[best]), "commit", "commits"));
    c.para(MARGIN, 660.0 + (size * 0.25).max(40.0) + 30.0, &line, 40.0, fg, CONTENT_W, 2, Anchor::Start);

    // Twelve bars; the best month in the accent color.
    let (top, base) = (930.0, 1290.0);
    let max = r.by_month.iter().copied().max().unwrap_or(0).max(1) as f32;
    let colw = CONTENT_W / 12.0;
    let bar = colw * 0.62;
    let accent = if c.t.style == Style::Poster { c.p.fg } else { c.p.accent };
    let radius = if c.t.style == Style::Poster { 0.0 } else { 8.0 };
    for (i, &n) in r.by_month.iter().enumerate() {
        let x = MARGIN + i as f32 * colw + (colw - bar) / 2.0;
        let h = if n == 0 { 6.0 } else { 12.0 + (base - top - 12.0) * n as f32 / max };
        let (color, op) = if i == best { (accent, 1.0) } else { (fg, 0.28) };
        c.svg.rect(x, base - h, bar, h, radius, color, op);
        let label = &short_month_name(i)[..1];
        c.svg.text(
            x + bar / 2.0,
            base + 44.0,
            c.t.mono,
            26.0,
            if i == best { fg } else { muted },
            Anchor::Middle,
            label,
        );
    }

    // The comeback, or a note about never stopping.
    let top = 1420.0;
    match &r.comeback {
        Some(cb) => {
            c.panel(MARGIN, top, CONTENT_W, BOTTOM - top);
            let pad = 48.0;
            let lc = c.label_color();
            c.svg.text(MARGIN + pad, top + 66.0, c.t.label, 26.0, lc, Anchor::Start, "The comeback");
            let face = c.t.display;
            let s = 76.0 * c.t.display_scale.min(1.1);
            let headline = format!("{} days off", int(u64::from(cb.days_off)));
            c.svg.text(MARGIN + pad, top + 66.0 + s * 1.05, face, s, fg, Anchor::Start, &headline);
            let back = match cb.back_on {
                Some(d) => format!("Back on {}, with {} that first week.", d.short(), commits(cb.commits_first_week)),
                None => format!("Then {} in the first week back.", commits(cb.commits_first_week)),
            };
            let inner = CONTENT_W - 2.0 * pad;
            c.para(MARGIN + pad, top + 66.0 + s * 1.05 + 62.0, &back, 32.0, muted, inner, 2, Anchor::Start);
        }
        None => {
            let line = "You never took more than two weeks off. Not once.";
            c.para(MARGIN, top + 100.0, line, 40.0, muted, CONTENT_W, 2, Anchor::Start);
        }
    }
}

fn commits(n: u32) -> String {
    plural(u64::from(n), "commit", "commits")
}

// ── Big moments ────────────────────────────────────────────────────────────

pub(super) fn moments(c: &mut Ctx) {
    let m = &c.w.moments;
    c.eyebrow(430.0, "Your biggest moments");
    let mut y = c.floor + 40.0;
    if let Some(big) = &m.big_bang {
        let color = c.hero_color();
        y = big_commit(c, y, big, &format!("+{}", int(big.added)), "lines added in a single commit", color);
    }
    if let Some(big) = &m.purge {
        let color = if c.t.style == Style::Poster { c.p.fg } else { c.p.accent2 };
        y = big_commit(c, y + 90.0, big, &format!("−{}", int(big.deleted)), "lines deleted in a single commit", color);
    }

    let Some(hot) = &m.hot_file else {
        // Without the file panel (hidden or no data), close with how big these moments were.
        let churn = &c.w.churn.total;
        let moved: u64 = m.big_bang.iter().chain(m.purge.iter()).map(|b| b.added + b.deleted).sum();
        let total = churn.added + churn.deleted;
        if total > 0 && y + 200.0 < BOTTOM {
            let count = if m.big_bang.is_some() && m.purge.is_some() { "Those two commits" } else { "That one commit" };
            let share = moved as f64 / total as f64;
            let line = format!("{count} alone are {} of every line you changed this year.", pct(share));
            let fg = c.p.fg;
            c.para(MARGIN, BOTTOM - 70.0, &line, 40.0, fg, CONTENT_W, 2, Anchor::Start);
        }
        return;
    };
    const HOT_FILE_H: f32 = 270.0;
    let top = (y + 80.0).max(BOTTOM - HOT_FILE_H);
    if BOTTOM - top < HOT_FILE_H - 10.0 {
        return;
    }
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

/// One big commit, drawn below `top`: the number, what it means, and the commit itself.
/// Returns the baseline of the last line.
fn big_commit(c: &mut Ctx, top: f32, big: &BigCommit, number: &str, caption: &str, color: &'static str) -> f32 {
    let face = c.t.display;
    let size = face.fit(number, CONTENT_W, 150.0 * c.t.display_scale, 60.0);
    let y = top + face.font.cap_height(size);
    let extra = c.glow_attr();
    c.svg.text_with(MARGIN - 6.0, y, face, size, color, Anchor::Start, number, &extra);
    let fg = c.p.fg;
    let muted = c.p.muted;
    let mut y = y + 58.0;
    c.svg.text(MARGIN, y, c.t.body, 34.0, fg, Anchor::Start, caption);
    if let Some(subject) = &big.subject {
        y += 54.0;
        let mono = c.mono();
        let subject = mono.truncate(&format!("“{subject}”"), 32.0, CONTENT_W);
        c.svg.text(MARGIN, y, mono, 32.0, muted, Anchor::Start, &subject);
    }
    let meta: Vec<String> = big.date.map(|d| d.short()).into_iter().chain(big.repo.clone()).collect();
    if !meta.is_empty() {
        y += 44.0;
        let line = c.mono().truncate(&meta.join("  ·  "), 26.0, CONTENT_W);
        c.svg.text(MARGIN, y, c.mono(), 26.0, muted, Anchor::Start, &line);
    }
    y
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
                format!("Born this year: {names} and {more} more.")
            } else {
                format!("Born this year: {names}.")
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
