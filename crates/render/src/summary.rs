//! The one-image recap, in two shapes:
//!
//! - portrait 1080×1350 (4:5) for an Instagram or LinkedIn post,
//! - wide 1200×630 for X, link previews and READMEs,
//! - badge 900×300 for a GitHub profile README.
//!
//! Both are built from the same pieces: the archetype badge, the commit count
//! with the year-over-year change, a few stat tiles, month bars and the year strip.

use gitreel_core::date::{long_month_name, short_month_name};
use gitreel_core::model::Wrapped;
use gitreel_core::period::Span;

use crate::icons;
use crate::slides::{int, pill, vs_last_year};
use crate::svg::{Anchor, Svg};
use crate::theme::{self, Palette, Style, Theme};

pub const PORTRAIT: (f32, f32) = (1080.0, 1350.0);
pub const WIDE: (f32, f32) = (1200.0, 630.0);
pub const BADGE: (f32, f32) = (900.0, 300.0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Portrait,
    Wide,
    /// A small card for a GitHub profile README (`gitreel badge`).
    Badge,
}

/// What every summary shape needs to draw.
struct Card<'a> {
    svg: Svg,
    t: &'a Theme,
    p: Palette,
    w: &'a Wrapped,
}

pub(crate) fn render(w: &Wrapped, t: &Theme, footer: Option<&str>, shape: Shape) -> String {
    let (width, height) = match shape {
        Shape::Portrait => PORTRAIT,
        Shape::Wide => WIDE,
        Shape::Badge => BADGE,
    };
    let p = t.palette(0);
    let mut svg = Svg::new(width, height);
    theme::title(&mut svg, &format!("gitreel {} summary", w.period.label()));
    theme::background(&mut svg, t, p, &w.calendar.days);
    let mut card = Card { svg, t, p, w };
    match shape {
        Shape::Portrait => portrait(&mut card, footer),
        Shape::Wide => wide(&mut card, footer),
        Shape::Badge => badge(&mut card, footer),
    }
    card.svg.finish()
}

// Margins clear the paper theme's double frame, which sits 46 px inside the edge.

fn portrait(c: &mut Card, footer: Option<&str>) {
    let (w, h) = PORTRAIT;
    let m = 72.0;
    let inner = w - 2.0 * m;
    let (t, p) = (c.t, c.p);

    c.svg.text(m, 120.0, t.label, 26.0, p.muted, Anchor::Start, &format!("gitreel · {}", c.w.period.short()));
    let title = format!("My {} in code", c.w.period.short());
    let size = display_size(t, &title, inner, 88.0, 64.0);
    c.svg.text(m, 150.0 + t.display.font.cap_height(size), t.display, size, p.fg, Anchor::Start, &title);

    // The archetype is the headline.
    let (band_top, band_h) = (260.0, 180.0);
    tile(c, m, band_top, inner, band_h);
    archetype(c, m + 40.0, band_top + band_h / 2.0, 60.0, inner - 80.0);

    // Commits, the change since last year, and twelve month bars.
    let row = band_top + band_h + 50.0;
    commit_count(c, m, row, inner * 0.55, 104.0);
    month_bars(c, m + inner * 0.6, row, inner * 0.4, 156.0);

    // Six stat tiles, 3 × 2.
    let top = row + 210.0;
    let (gap, th) = (20.0, 150.0);
    let tw = (inner - 2.0 * gap) / 3.0;
    for (i, (value, label)) in stats(c.w).iter().take(6).enumerate() {
        let (x, y) = (m + (i % 3) as f32 * (tw + gap), top + (i / 3) as f32 * (th + gap));
        stat_tile(c, x, y, tw, th, value, label);
    }

    year_strip(c, w / 2.0, top + 2.0 * th + gap + 50.0, inner, 18.0);
    strip_label(c, m, h - 72.0, 22.0);

    if let Some(text) = footer {
        c.svg.text(w - m, h - 72.0, t.label, 22.0, p.muted, Anchor::End, text);
    }
}

fn wide(c: &mut Card, footer: Option<&str>) {
    let (w, _) = WIDE;
    let m = 72.0;
    let inner = w - 2.0 * m;
    let (t, p) = (c.t, c.p);

    c.svg.text(m, 98.0, t.label, 22.0, p.muted, Anchor::Start, &format!("gitreel · {}", c.w.period.short()));
    if let Some(text) = footer {
        let text = t.label.truncate(text, 22.0, inner * 0.55);
        c.svg.text(w - m, 98.0, t.label, 22.0, p.muted, Anchor::End, &text);
    }

    // Left: commits and the archetype.
    let left = 490.0;
    commit_count(c, m, 132.0, left, 92.0);
    archetype(c, m, 372.0, 40.0, left);

    // Right: four stat tiles, 2 × 2.
    let (gap, th) = (16.0, 128.0);
    let x0 = m + left + 30.0;
    let tw = (inner - left - 30.0 - gap) / 2.0;
    for (i, (value, label)) in stats(c.w).iter().take(4).enumerate() {
        let (x, y) = (x0 + (i % 2) as f32 * (tw + gap), 124.0 + (i / 2) as f32 * (th + gap));
        stat_tile(c, x, y, tw, th, value, label);
    }

    // The paper frame sits 46 px from the bottom edge; the label stays above it.
    year_strip(c, w / 2.0, 434.0, inner, 16.0);
    strip_label(c, m, 572.0, 16.0);
}

/// Commits and archetype on the left; the year strip and three stats on the right.
fn badge(c: &mut Card, footer: Option<&str>) {
    let (w, _) = BADGE;
    let m = 68.0;
    let (t, p) = (c.t, c.p);
    let hero = if t.style == Style::Poster { p.fg } else { p.accent };

    c.svg.text(m, 92.0, t.label, 18.0, p.muted, Anchor::Start, &format!("gitreel · {}", c.w.period.short()));
    let left = 280.0;
    let n = int(u64::from(c.w.totals.commits));
    let size = display_size(t, &n, left, 120.0, 56.0);
    c.svg.text(m - 2.0, 112.0 + t.display.font.cap_height(size), t.display, size, hero, Anchor::Start, &n);
    let mut line = "commits".to_string();
    if let Some(delta) = vs_last_year(c.w) {
        line.push_str(&format!("  ·  {delta}"));
    }
    c.svg.text(m, 204.0, t.body, 22.0, p.fg, Anchor::Start, &t.body.truncate(&line, 22.0, left));
    let archetype = t.body.truncate(c.w.archetype.name, 24.0, left);
    c.svg.text(m, 240.0, t.body, 24.0, hero, Anchor::Start, &archetype);

    let x0 = m + left + 40.0;
    let width = w - m - x0;
    year_strip(c, x0 + width / 2.0, 74.0, width, 12.0);
    let mut stats = Vec::new();
    if let Some(s) = &c.w.calendar.longest_streak {
        stats.push((s.days.to_string(), "day streak"));
    }
    stats.push((int(u64::from(c.w.totals.active_days)), "active days"));
    match c.w.languages.top.first() {
        Some(l) => stats.push((l.language.clone(), "top language")),
        None => stats.push((format!("{:02}:00", c.w.habits.peak_hour), "peak hour")),
    }
    let col = width / 3.0;
    for (i, (value, label)) in stats.iter().enumerate() {
        let x = x0 + i as f32 * col;
        let size = display_size(t, value, col - 16.0, 44.0, 30.0);
        c.svg.text(x, 152.0 + t.display.font.cap_height(size), t.display, size, p.fg, Anchor::Start, value);
        c.svg.text(x, 212.0, t.body, 18.0, p.muted, Anchor::Start, label);
    }
    if let Some(text) = footer {
        let text = t.label.truncate(text, 16.0, width);
        c.svg.text(w - m, 240.0, t.label, 16.0, p.muted, Anchor::End, &text);
    }
}

/// Says what the year strip is, since it has no axis.
fn strip_label(c: &mut Card, x: f32, y: f32, size: f32) {
    let text = format!("Every day of {}  ·  {} active", c.w.period.short(), int(u64::from(c.w.totals.active_days)));
    c.svg.text(x, y, c.t.label, size, c.p.muted, Anchor::Start, &text);
}

/// A display size that fits `width` and whose capital letters stay under `max_cap` px.
/// Condensed faces like Anton are much taller than wide, so width alone is not enough.
fn display_size(t: &Theme, text: &str, width: f32, max: f32, max_cap: f32) -> f32 {
    let by_width = t.display.fit(text, width, max * t.display_scale, 20.0);
    by_width.min(max_cap / t.display.font.cap_height(1.0))
}

/// The values for the stat tiles, most telling first.
fn stats(w: &Wrapped) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Some(s) = &w.calendar.longest_streak {
        out.push((format!("{} days", s.days), "longest streak".into()));
    }
    if let Some(f) = &w.words.favorite {
        out.push((format!("“{}”", f.word), "favorite word".into()));
    }
    out.push((format!("{:02}:00", w.habits.peak_hour), format!("peak hour · {}s", w.habits.peak_weekday.name())));
    if let Some(l) = w.languages.top.first() {
        out.push((l.language.clone(), "top language".into()));
    }
    // Without repo names (redacted), the tile tells another true story.
    match &w.repos.favorite {
        Some(r) => out.push((r.name.clone(), "favorite repo".into())),
        None => out.push((int(u64::from(w.totals.active_days)), "active days".into())),
    }
    if let Some(best) = w.rhythm.best_month {
        out.push((long_month_name(best).to_string(), "biggest month".into()));
    }
    out.push((format!("+{}", int(w.churn.total.added)), "lines written".into()));
    out
}

/// The commit count, the word "commits" and the change since last year, below `top`.
/// The number's capitals are at most `max_cap` px tall.
fn commit_count(c: &mut Card, x: f32, top: f32, width: f32, max_cap: f32) {
    let (t, p) = (c.t, c.p);
    let hero = if t.style == Style::Poster { p.fg } else { p.accent };
    let n = int(u64::from(c.w.totals.commits));
    let size = display_size(t, &n, width, 200.0, max_cap);
    let base = top + t.display.font.cap_height(size);
    c.svg.text(x - 4.0, base, t.display, size, hero, Anchor::Start, &n);
    let line = base + 52.0;
    let used = c.svg.text(x, line, t.body, 34.0, p.fg, Anchor::Start, "commits");
    if let Some(delta) = vs_last_year(c.w) {
        pill(&mut c.svg, t, p, x + used + 20.0, line - 12.0, &delta, 20.0);
    }
}

/// Archetype icon, name and tagline, vertically centered on `cy`.
fn archetype(c: &mut Card, x: f32, cy: f32, radius: f32, width: f32) {
    let (t, p, a) = (c.t, c.p, &c.w.archetype);
    let icx = x + radius;
    // The same emblem treatment as the archetype slide, at badge size.
    let ink = match t.style {
        Style::Poster => {
            c.svg.rect(x, cy - radius, 2.0 * radius, 2.0 * radius, 0.0, p.accent, 1.0);
            c.svg.stroke_rect(x, cy - radius, 2.0 * radius, 2.0 * radius, 0.0, p.fg, 3.0, 1.0);
            p.on_accent
        }
        Style::Paper => {
            c.svg.push(format!(
                r#"<circle cx="{icx}" cy="{cy}" r="{radius}" fill="none" stroke="{}" stroke-width="2"/>"#,
                p.fg
            ));
            p.accent
        }
        Style::Terminal => {
            c.svg.stroke_rect(x, cy - radius, 2.0 * radius, 2.0 * radius, 6.0, p.accent, 2.0, 1.0);
            p.accent
        }
        Style::Neon => p.accent,
    };
    c.svg.push(icons::archetype(a.id, icx, cy, radius * 1.15, ink));
    let tx = x + 2.0 * radius + 28.0;
    let name_w = width - (tx - x);
    let size = display_size(t, a.name, name_w, radius * 1.1, radius * 0.7);
    c.svg.text(tx, cy - 4.0, t.display, size, p.fg, Anchor::Start, a.name);
    let tagline = t.body.truncate(a.tagline, 24.0, name_w);
    c.svg.text(tx, cy + 38.0, t.body, 24.0, p.muted, Anchor::Start, &tagline);
}

/// Twelve small bars; the best month in the accent color.
fn month_bars(c: &mut Card, x: f32, top: f32, width: f32, height: f32) {
    let (t, p) = (c.t, c.p);
    let bars = bars(c.w);
    let max = bars.iter().map(|b| b.0).max().unwrap_or(0).max(1) as f32;
    let best =
        bars.iter().enumerate().filter(|(_, b)| b.0 > 0).fold(None, |acc: Option<(usize, u32)>, (i, b)| match acc {
            Some((_, m)) if m >= b.0 => acc,
            _ => Some((i, b.0)),
        });
    let colw = width / bars.len().max(1) as f32;
    let bar = colw * 0.62;
    let base = top + height - 34.0;
    let accent = if t.style == Style::Poster { p.fg } else { p.accent };
    for (i, (n, label)) in bars.iter().enumerate() {
        let bx = x + i as f32 * colw;
        let bh = if *n == 0 { 4.0 } else { 8.0 + (height - 50.0) * *n as f32 / max };
        let best = best.is_some_and(|(b, _)| b == i);
        c.svg.rect(bx, base - bh, bar, bh, 4.0, if best { accent } else { p.fg }, if best { 1.0 } else { 0.3 });
        c.svg.text(bx + bar / 2.0, base + 30.0, t.mono, 18.0, p.muted, Anchor::Middle, label);
    }
}

/// Months for a year; weeks for a quarter or a month, which have too few months to chart.
fn bars(w: &Wrapped) -> Vec<(u32, String)> {
    if w.period.span == Span::Year {
        return w.rhythm.by_month.iter().enumerate().map(|(i, &n)| (n, short_month_name(i)[..1].to_string())).collect();
    }
    w.calendar
        .days
        .chunks(7)
        .enumerate()
        .map(|(i, week)| {
            let first = w.period.start.add_days(i as i64 * 7);
            let label = match w.period.span {
                Span::Month => first.day.to_string(),
                _ if i == 0 || first.day <= 7 => first.month_name()[..1].to_string(),
                _ => String::new(),
            };
            (week.iter().sum(), label)
        })
        .collect()
}

fn stat_tile(c: &mut Card, x: f32, y: f32, w: f32, h: f32, value: &str, label: &str) {
    let (t, p) = (c.t, c.p);
    tile(c, x, y, w, h);
    let pad = 24.0;
    // Leave room for the label line under the value.
    let size = display_size(t, value, w - 2.0 * pad, 60.0, h - 2.0 * pad - 48.0);
    c.svg.text(x + pad, y + pad + 8.0 + t.display.font.cap_height(size), t.display, size, p.fg, Anchor::Start, value);
    let label = t.body.truncate(label, 22.0, w - 2.0 * pad);
    c.svg.text(x + pad, y + h - pad, t.body, 22.0, p.muted, Anchor::Start, &label);
}

/// The period as a strip, GitHub style: weeks across, weekdays down, centered on `center_x`.
fn year_strip(c: &mut Card, center_x: f32, top: f32, width: f32, max_pitch: f32) {
    let p = c.p;
    let days = &c.w.calendar.days;
    let weeks = (days.len() + c.w.calendar.first_weekday).div_ceil(7).max(1) as f32;
    let pitch = (width / weeks).min(max_pitch);
    let x = center_x - weeks * pitch / 2.0;
    let cell = pitch - 3.0;
    let first = c.w.period.start;
    let max = days.iter().copied().max().unwrap_or(0).max(1);
    for (i, &n) in days.iter().enumerate() {
        let slot = i + c.w.calendar.first_weekday;
        let (cx, cy) = (x + (slot / 7) as f32 * pitch, top + (slot % 7) as f32 * pitch);
        let future = first.add_days(i as i64) > c.w.as_of;
        if n == 0 {
            c.svg.rect(cx, cy, cell, cell, 3.0, p.surface, if future { 0.35 } else { 1.0 });
        } else {
            let op = 0.35 + 0.65 * (n as f32 / max as f32).sqrt();
            c.svg.rect(cx, cy, cell, cell, 3.0, p.accent, op);
        }
    }
}

fn tile(c: &mut Card, x: f32, y: f32, w: f32, h: f32) {
    let p = c.p;
    match c.t.style {
        Style::Paper => c.svg.line(x, y, x + w, y, p.fg, 3.0, 1.0),
        Style::Terminal => {
            c.svg.rect(x, y, w, h, 6.0, p.surface, 0.9);
            c.svg.stroke_rect(x, y, w, h, 6.0, p.accent, 2.0, 0.5);
        }
        Style::Poster => {
            c.svg.rect(x + 8.0, y + 8.0, w, h, 0.0, p.fg, 1.0);
            c.svg.rect(x, y, w, h, 0.0, p.surface, 1.0);
            c.svg.stroke_rect(x, y, w, h, 0.0, p.fg, 3.0, 1.0);
        }
        Style::Neon => c.svg.rect(x, y, 5.0, h, 2.5, p.accent, 1.0),
    }
}
