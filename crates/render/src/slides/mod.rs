//! Slide layouts. One moment per slide: a label, a hero, and one visual.
//!
//! This file holds the shared drawing context and the core slides. The
//! highlight slides (moments, shipping, fun facts) are in [`highlights`], the
//! slides that follow the whole period (mood, eras) in [`arcs`].

mod arcs;
mod highlights;
mod social;

pub(crate) use social::{team, versus};

use gitreel_core::model::{CommitMoment, Wrapped};
use gitreel_core::period::Span;
pub use gitreel_core::text::thousands as int;
use gitreel_core::{Date, SlideKind};

use crate::fonts::Font;
use crate::icons;
use crate::svg::{Anchor, Face, Svg};
use crate::theme::{CONTENT_W, MARGIN, Palette, Style, Theme, W};

/// Lowest baseline any slide content may use; the frame footer sits below.
const BOTTOM: f32 = 1700.0;

pub(crate) struct Ctx<'a> {
    pub svg: Svg,
    /// Lowest y already used by text above; heroes must stay below it.
    pub floor: f32,
    pub t: &'a Theme,
    pub p: Palette,
    pub w: &'a Wrapped,
}

impl Ctx<'_> {
    /// Section label, in each theme's own voice: a mono caption on the
    /// poster, an italic kicker in the paper, a comment in the terminal.
    fn eyebrow(&mut self, y: f32, text: &str) {
        self.kicker(MARGIN, y, text, Anchor::Start);
        self.floor = y + 56.0;
    }

    fn eyebrow_center(&mut self, y: f32, text: &str) {
        self.kicker(W / 2.0, y, text, Anchor::Middle);
    }

    fn kicker(&mut self, x: f32, y: f32, text: &str, anchor: Anchor) {
        let color = self.label_color();
        let (face, size, text) = match self.t.style {
            Style::Terminal => (self.t.label, 30.0, format!("# {}", text.to_lowercase())),
            Style::Paper => (Face::new(Font::SerifItalic), 46.0, text.to_string()),
            Style::Neon => (self.t.label, 36.0, text.to_string()),
            Style::Poster => (self.t.label, 30.0, text.to_string()),
        };
        self.svg.text(x, y, face, size, color, anchor, &text);
    }

    /// A small line of body text above a hero.
    fn lead(&mut self, y: f32, text: &str) {
        let muted = self.p.muted;
        self.svg.text(MARGIN, y, self.t.body, 36.0, muted, Anchor::Start, text);
        self.floor = y + 44.0;
    }

    /// Fit a display size to the floor above `baseline`.
    fn display_size(&self, size: f32, baseline: f32) -> f32 {
        self.t.display.below(size, baseline, self.floor)
    }

    fn label_color(&self) -> &'static str {
        if self.t.style == Style::Poster { self.p.fg } else { self.p.accent }
    }

    /// The color for the one thing the slide is about.
    fn hero_color(&self) -> &'static str {
        if self.t.style == Style::Poster { self.p.fg } else { self.p.accent }
    }

    /// Hero text fitted to `width`. Returns the size used.
    fn hero(&mut self, x: f32, y: f32, text: &str, max: f32, width: f32, color: &str, anchor: Anchor) -> f32 {
        let face = self.t.display;
        let max = max * self.t.display_scale;
        let size = self.display_size(face.fit(text, width, max, 48.0), y);
        let extra = self.glow_attr();
        self.floor = y + 20.0;
        self.svg.text_with(x, y, face, size, color, anchor, text, &extra);
        size
    }

    /// Phosphor glow for the terminal theme.
    fn glow_attr(&mut self) -> String {
        if self.t.style != Style::Terminal {
            return String::new();
        }
        let id = self.svg.id("glowf");
        self.svg.def(format!(
            r#"<filter id="{id}" x="-20%" y="-40%" width="140%" height="180%"><feGaussianBlur stdDeviation="9" result="b"/><feMerge><feMergeNode in="b"/><feMergeNode in="SourceGraphic"/></feMerge></filter>"#
        ));
        format!(r#"filter="url(#{id})""#)
    }

    /// Wrapped sentence. Returns the baseline after the last line.
    fn para(
        &mut self,
        x: f32,
        y: f32,
        text: &str,
        size: f32,
        color: &str,
        width: f32,
        max_lines: usize,
        anchor: Anchor,
    ) -> f32 {
        let face = self.t.body;
        let lh = size * 1.3;
        let lines = face.wrap(text, size, width, max_lines);
        for (i, line) in lines.iter().enumerate() {
            self.svg.text(x, y + i as f32 * lh, face, size, color, anchor, line);
        }
        y + lines.len().max(1) as f32 * lh
    }

    /// A small stat: value on top, label below.
    fn stat(&mut self, x: f32, y: f32, value: &str, label: &str, width: f32) {
        let face = self.t.display;
        let size = face.fit(value, width, 104.0 * self.t.display_scale, 40.0);
        let color = self.p.fg;
        self.svg.text(x, y, face, size, color, Anchor::Start, value);
        let muted = self.p.muted;
        let lines = self.t.body.wrap(label, 28.0, width, 2);
        for (i, l) in lines.iter().enumerate() {
            self.svg.text(x, y + 48.0 + i as f32 * 36.0, self.t.body, 28.0, muted, Anchor::Start, l);
        }
    }

    /// Sets grouped content apart: a hard-shadow box on the poster, rules
    /// above and below in the paper, a pane in the terminal, an accent bar in neon.
    fn panel(&mut self, x: f32, y: f32, w: f32, h: f32) {
        match self.t.style {
            Style::Paper => {
                self.svg.line(x, y, x + w, y, self.p.fg, 3.0, 1.0);
                self.svg.line(x, y + h, x + w, y + h, self.p.fg, 1.0, 1.0);
            }
            Style::Terminal => {
                self.svg.rect(x, y, w, h, 6.0, self.p.surface, 0.9);
                self.svg.stroke_rect(x, y, w, h, 6.0, self.p.accent, 2.0, 0.6);
            }
            Style::Poster => {
                self.svg.rect(x + 12.0, y + 12.0, w, h, 0.0, self.p.fg, 1.0);
                self.svg.rect(x, y, w, h, 0.0, self.p.surface, 1.0);
                self.svg.stroke_rect(x, y, w, h, 0.0, self.p.fg, 4.0, 1.0);
            }
            Style::Neon => {
                self.svg.rect(x, y, 6.0, h, 3.0, self.p.accent, 1.0);
            }
        }
    }

    fn mono(&self) -> Face {
        self.t.mono
    }

    /// A small rounded tag with `text`, starting at `x` and centered on `cy`.
    /// Returns its width.
    fn pill(&mut self, x: f32, cy: f32, text: &str, size: f32) -> f32 {
        pill(&mut self.svg, self.t, self.p, x, cy, text, size)
    }
}

/// A small tag in the second accent color: a square block on the poster, a
/// rounded tag in the paper and the terminal, bare colored text in neon.
/// Shared with the summary.
pub(crate) fn pill(svg: &mut Svg, t: &Theme, p: Palette, x: f32, cy: f32, text: &str, size: f32) -> f32 {
    let face = t.label;
    if t.style == Style::Neon {
        let size = size * 1.2;
        return svg.text(x, cy + face.font.cap_height(size) / 2.0, face, size, p.accent2, Anchor::Start, text);
    }
    let (pad, h) = (size * 0.8, size * 1.9);
    let width = face.measure(text, size) + 2.0 * pad;
    let poster = t.style == Style::Poster;
    let fill = if poster { p.fg } else { p.accent2 };
    let radius = if poster { 0.0 } else { h / 2.0 };
    svg.rect(x, cy - h / 2.0, width, h, radius, fill, 1.0);
    svg.text(x + pad, cy + face.font.cap_height(size) / 2.0, face, size, p.bg, Anchor::Start, text);
    width
}

/// `+38% vs 2025`, or `None` when there is no period to compare with.
pub(crate) fn vs_last_year(w: &Wrapped) -> Option<String> {
    let prev = w.previous.as_ref()?;
    let change = f64::from(w.totals.commits) / f64::from(prev.commits.max(1)) - 1.0;
    let sign = if change >= 0.0 { "+" } else { "−" };
    Some(format!("{sign}{:.0}% vs {}", change.abs() * 100.0, prev.label))
}

pub(crate) fn render(ctx: &mut Ctx, kind: SlideKind) {
    match kind {
        SlideKind::Commits => commits(ctx),
        SlideKind::Moments => highlights::moments(ctx),
        SlideKind::Shipping => highlights::shipping(ctx),
        SlideKind::FunFacts => highlights::fun_facts(ctx),
        SlideKind::Words => words(ctx),
        SlideKind::Mood => arcs::mood(ctx),
        SlideKind::Heatmap => heatmap(ctx),
        SlideKind::Habits => habits(ctx),
        SlideKind::Repos => repos(ctx),
        SlideKind::Languages => languages(ctx),
        SlideKind::Collaborators => collaborators(ctx),
        SlideKind::Eras => arcs::eras(ctx),
        SlideKind::Archetype => archetype(ctx),
    }
}

fn pct(x: f64) -> String {
    format!("{:.0}%", x * 100.0)
}

fn plural(n: u64, one: &str, many: &str) -> String {
    format!("{} {}", int(n), if n == 1 { one } else { many })
}

fn moment_meta(m: &CommitMoment) -> String {
    let mut parts = vec![m.clock.clone()];
    match m.date {
        Some(d) => parts.push(format!("{} {}", m.weekday.short(), d.short())),
        None => parts.push(m.weekday.name().to_string()),
    }
    if let Some(r) = &m.repo {
        parts.push(r.clone());
    }
    parts.join("  ·  ")
}

fn date_range(a: Option<Date>, b: Option<Date>) -> Option<String> {
    Some(match (a?, b?) {
        (a, b) if a == b => a.short(),
        (a, b) => format!("{} – {}", a.short(), b.short()),
    })
}

// ── 1. Year in commits ─────────────────────────────────────────────────────

fn commits(c: &mut Ctx) {
    let w = c.w;
    let t = &w.totals;
    c.eyebrow(430.0, &format!("In {} you made", w.period.label()));
    let hero = c.hero_color();
    let size = c.hero(MARGIN - 6.0, 800.0, &int(u64::from(t.commits)), 420.0, CONTENT_W, hero, Anchor::Start);
    let word_size = (size * 0.36).clamp(72.0, 130.0);
    let fg = c.p.fg;
    let face = c.t.display;
    let word_y = 800.0 + word_size * 1.3;
    let word_w = c.svg.text(MARGIN, word_y, face, word_size, fg, Anchor::Start, "commits");
    if let Some(delta) = vs_last_year(w) {
        let cy = word_y - face.font.cap_height(word_size) / 2.0;
        c.pill(MARGIN + word_w + 32.0, cy, &delta, 30.0);
    }

    let y = 800.0 + word_size * 1.3 + 100.0;
    let muted = c.p.muted;
    let sentence = format!(
        "across {} on {} of the {}.",
        plural(u64::from(t.repos_active), "repo", "repos"),
        plural(u64::from(t.active_days), "day", "days"),
        w.period.noun(),
    );
    c.para(MARGIN, y, &sentence, 44.0, muted, CONTENT_W, 2, Anchor::Start);

    // Three stats across.
    let col = CONTENT_W / 3.0;
    let sy = 1390.0;
    let line_color = c.p.fg;
    c.svg.line(MARGIN, sy - 150.0, W - MARGIN, sy - 150.0, line_color, 2.0, 0.25);
    let per_day = if t.per_day >= 10.0 { format!("{:.0}", t.per_day) } else { format!("{:.1}", t.per_day) };
    c.stat(MARGIN, sy, &per_day, "commits a day on average", col - 24.0);
    c.stat(MARGIN + col, sy, &int(u64::from(t.active_days)), "days with at least one commit", col - 24.0);
    if let Some(b) = &w.calendar.busiest_day {
        let label = match b.date {
            Some(d) => format!("on your biggest day, {}", d.short()),
            None => format!("on your biggest {}", b.weekday.name()),
        };
        c.stat(MARGIN + 2.0 * col, sy, &int(u64::from(b.commits)), &label, col - 24.0);
    }

    bookends(c, sy + 110.0);
}

/// The first and last commit of the year, one row each, below `top`.
fn bookends(c: &mut Ctx, top: f32) {
    let w = c.w;
    let last_label = if w.as_of == w.period.end { "Last commit" } else { "Latest commit" };
    let rows: Vec<(&str, &CommitMoment)> = [("First commit", &w.first_commit), (last_label, &w.last_commit)]
        .into_iter()
        .filter_map(|(label, m)| m.as_ref().map(|m| (label, m)))
        .collect();
    if rows.is_empty() {
        return;
    }
    let fg = c.p.fg;
    c.svg.line(MARGIN, top, W - MARGIN, top, fg, 2.0, 0.25);
    let (mono, muted, lc) = (c.mono(), c.p.muted, c.label_color());
    let label_w = 250.0;
    let text_w = CONTENT_W - label_w;
    let mut y = top + 60.0;
    for (label, m) in rows {
        c.svg.text(MARGIN, y, c.t.label, 24.0, lc, Anchor::Start, label);
        let subject = mono.truncate(&format!("“{}”", m.subject), 28.0, text_w);
        c.svg.text(MARGIN + label_w, y, mono, 28.0, fg, Anchor::Start, &subject);
        let meta = mono.truncate(&moment_meta(m), 24.0, text_w);
        c.svg.text(MARGIN + label_w, y + 34.0, mono, 24.0, muted, Anchor::Start, &meta);
        y += 92.0;
    }
}

// ── 2. Favorite word ───────────────────────────────────────────────────────

fn words(c: &mut Ctx) {
    let w = c.w;
    c.eyebrow(430.0, "Your favorite word");
    let mut y = 430.0;
    if let Some(fav) = &w.words.favorite {
        let quoted =
            if c.t.style == Style::Terminal { format!("\"{}\"", fav.word) } else { format!("“{}”", fav.word) };
        let hero = c.hero_color();
        let size = c.hero(MARGIN - 4.0, 700.0, &quoted, 260.0, CONTENT_W, hero, Anchor::Start);
        let muted = c.p.muted;
        y = 700.0 + (size * 0.25).max(40.0) + 30.0;
        y = c.para(
            MARGIN,
            y,
            &format!("showed up in {} commit messages.", plural(u64::from(fav.count), "", "").trim()),
            40.0,
            muted,
            CONTENT_W,
            1,
            Anchor::Start,
        );
    }

    // The fix counter.
    if w.words.fix_commits > 0 {
        let fy = y + 150.0;
        let n = int(u64::from(w.words.fix_commits));
        let face = c.t.display;
        let size = 150.0 * c.t.display_scale;
        let color = if c.t.style == Style::Poster { c.p.fg } else { c.p.accent2 };
        let used = c.svg.text(MARGIN - 4.0, fy, face, size, color, Anchor::Start, &n);
        let x = MARGIN + used + 28.0;
        let width = W - MARGIN - x;
        let fg = c.p.fg;
        let muted = c.p.muted;
        c.svg.text(
            x,
            fy - 62.0,
            c.t.body,
            40.0,
            fg,
            Anchor::Start,
            &c.t.body.truncate("commits said “fix”", 40.0, width),
        );
        c.svg.text(
            x,
            fy - 12.0,
            c.t.body,
            32.0,
            muted,
            Anchor::Start,
            &format!("{} of everything you shipped", pct(w.words.fix_share)),
        );
        y = fy + 40.0;
    }

    // The most desperate commit, or the word cloud if there is none.
    let top = (y + 110.0).max(1180.0);
    if let Some(d) = &w.words.desperate {
        let pad = 48.0;
        let mono = c.mono();
        let inner = CONTENT_W - 2.0 * pad;
        let size = mono.fit(&d.subject, inner, 64.0, 40.0);
        let lines = mono.wrap(&d.subject, size, inner, 3);
        let bottom = (top + 170.0 + lines.len() as f32 * size * 1.25 + 70.0).min(1700.0);
        c.panel(MARGIN, top, CONTENT_W, bottom - top);
        let lc = c.label_color();
        c.svg.text(MARGIN + pad, top + 74.0, c.t.label, 26.0, lc, Anchor::Start, "Most desperate commit");
        let fg = c.p.fg;
        let mut ly = top + 170.0;
        for line in &lines {
            c.svg.text(MARGIN + pad, ly, mono, size, fg, Anchor::Start, line);
            ly += size * 1.25;
        }
        let muted = c.p.muted;
        let meta = moment_meta(d);
        let meta = mono.truncate(&meta, 28.0, inner);
        c.svg.text(MARGIN + pad, bottom - 48.0, mono, 28.0, muted, Anchor::Start, &meta);
        if 1700.0 - bottom > 170.0 {
            chips(c, bottom + 110.0);
        }
    } else if w.words.top.len() > 1 {
        ranked_words(c, top);
    }
}

/// The runner-up words as a row of pills.
fn chips(c: &mut Ctx, y: f32) {
    let words: Vec<String> = c.w.words.top.iter().skip(1).take(6).map(|w| w.word.clone()).collect();
    if words.is_empty() {
        return;
    }
    let lc = c.label_color();
    c.svg.text(MARGIN, y, c.t.label, 24.0, lc, Anchor::Start, "Also on repeat");
    let (size, pad_x, h) = (34.0, 26.0, 64.0);
    let mut x = MARGIN;
    let cy = y + 36.0;
    let fg = c.p.fg;
    for word in words {
        let width = c.t.body.measure(&word, size) + 2.0 * pad_x;
        if x + width > W - MARGIN {
            break;
        }
        match c.t.style {
            Style::Paper | Style::Poster => c.svg.stroke_rect(x, cy, width, h, h / 2.0, fg, 2.5, 1.0),
            _ => {
                let surface = c.p.surface;
                c.svg.rect(x, cy, width, h, h / 2.0, surface, 1.0);
            }
        }
        c.svg.text(x + pad_x, cy + h / 2.0 + size * 0.35, c.t.body, size, fg, Anchor::Start, &word);
        x += width + 16.0;
    }
}

/// The runner-up words as bars, scaled to the favorite.
fn ranked_words(c: &mut Ctx, top: f32) {
    let words = &c.w.words.top;
    let lc = c.label_color();
    c.svg.text(MARGIN, top + 40.0, c.t.label, 26.0, lc, Anchor::Start, "Also on repeat");
    let max = f64::from(words.first().map_or(1, |w| w.count.max(1)));
    let (fg, muted, surface) = (c.p.fg, c.p.muted, c.p.surface);
    let bar = if c.t.style == Style::Poster { c.p.fg } else { c.p.accent };
    let mut y = top + 120.0;
    for wc in words.iter().skip(1).take(5) {
        let name = c.t.body.truncate(&wc.word, 44.0, CONTENT_W - 160.0);
        c.svg.text(MARGIN, y, c.t.body, 44.0, fg, Anchor::Start, &name);
        c.svg.text(W - MARGIN, y, c.mono(), 32.0, muted, Anchor::End, &format!("×{}", wc.count));
        c.svg.rect(MARGIN, y + 20.0, CONTENT_W, 12.0, 6.0, surface, 1.0);
        c.svg.rect(MARGIN, y + 20.0, (CONTENT_W as f64 * f64::from(wc.count) / max) as f32, 12.0, 6.0, bar, 1.0);
        y += 96.0;
    }
}

// ── 3. Heatmap ─────────────────────────────────────────────────────────────

fn heatmap(c: &mut Ctx) {
    let w = c.w;
    c.eyebrow(430.0, &format!("Your {}, day by day", w.period.noun()));

    let streak = w.calendar.longest_streak.as_ref();
    let days = streak.map_or(0, |s| s.days);
    let hero = c.hero_color();
    let num = int(u64::from(days));
    let size = c.display_size(250.0 * c.t.display_scale, 680.0);
    let face = c.t.display;
    let extra = c.glow_attr();
    let used = c.svg.text_with(MARGIN - 6.0, 680.0, face, size, hero, Anchor::Start, &num, &extra);
    let fg = c.p.fg;
    let x = MARGIN + used + 30.0;
    let unit = if days == 1 { "day" } else { "days" };
    c.svg.text(x, 680.0 - size * 0.42, face, 72.0 * c.t.display_scale.min(1.1), fg, Anchor::Start, unit);
    c.svg.text(x, 680.0 - size * 0.42 + 76.0, c.t.body, 36.0, fg, Anchor::Start, "in a row");
    let muted = c.p.muted;
    let sub = match streak.and_then(|s| date_range(s.start, s.end)) {
        Some(r) => format!("Your longest streak: {r}"),
        None => "Your longest streak".to_string(),
    };
    c.svg.text(MARGIN, 760.0, c.mono(), 32.0, muted, Anchor::Start, &sub);

    let counts = &w.calendar.days;
    let thresholds = level_thresholds(counts);
    let in_streak = |d: Date| match streak {
        Some(s) => match (s.start, s.end) {
            (Some(a), Some(b)) => d >= a && d <= b,
            _ => false,
        },
        None => false,
    };
    let surface = c.p.surface;
    let accent = c.p.accent;
    let label = c.t.label;
    let top = 850.0;
    let paint = |c: &mut Ctx, d: Date, x: f32, y: f32, cell: f32| {
        let n = w.period.index(d).and_then(|i| counts.get(i)).copied().unwrap_or(0);
        if in_streak(d) {
            c.svg.rect(x, y, cell, cell, cell * 0.22, fg, 1.0);
        } else if n == 0 {
            c.svg.rect(x, y, cell, cell, cell * 0.22, surface, if d > w.as_of { 0.35 } else { 1.0 });
        } else {
            let level = thresholds.iter().filter(|&&t| n > t).count();
            let op = [0.35, 0.58, 0.8, 1.0][level.min(3)];
            c.svg.rect(x, y, cell, cell, cell * 0.22, accent, op);
        }
    };
    let month_label = |c: &mut Ctx, x: f32, y: f32, first: Date| {
        let i = usize::from(first.month - 1);
        if w.rhythm.best_month == Some(i) {
            let text = format!("{} · {}", first.month_name(), int(u64::from(w.rhythm.by_month[i])));
            c.svg.text(x, y, label, 22.0, fg, Anchor::Start, &text);
        } else {
            c.svg.text(x, y, label, 22.0, muted, Anchor::Start, first.month_name());
        }
    };

    let bottom = if w.period.span == Span::Quarter {
        let offset = w.period.start.weekday().index();
        let weeks = (offset + counts.len()).div_ceil(7);
        let pitch = (CONTENT_W / weeks as f32).min(72.0);
        let cell = pitch - 6.0;
        let mut d = w.period.start;
        while d <= w.period.end {
            let slot = offset + w.period.start.days_until(d) as usize;
            let x = MARGIN + (slot / 7) as f32 * pitch;
            if d.day == 1 {
                month_label(c, x, top + 22.0, d);
            }
            paint(c, d, x, top + 44.0 + (slot % 7) as f32 * pitch, cell);
            d = d.add_days(1);
        }
        top + 44.0 + 7.0 * pitch
    } else {
        let months: Vec<u8> = w.period.months().collect();
        let cols = months.len().min(4);
        let gap_x = 36.0;
        let col_w = (CONTENT_W - (cols - 1) as f32 * gap_x) / cols as f32;
        let pitch = (col_w / 7.0).min(96.0);
        let cell = pitch - 5.0;
        let month_h = 40.0 + 6.0 * pitch;
        let gap_y = 44.0;
        let year = w.period.year_number();
        for (slot_i, &month) in months.iter().enumerate() {
            let (mx, my) =
                (MARGIN + (slot_i % cols) as f32 * (col_w + gap_x), top + (slot_i / cols) as f32 * (month_h + gap_y));
            let first = Date::new(year, month, 1);
            month_label(c, mx, my + 22.0, first);
            let offset = first.weekday().index();
            let mut d = first;
            while d.month == month && d.year == year {
                let slot = offset + usize::from(d.day) - 1;
                paint(c, d, mx + (slot % 7) as f32 * pitch, my + 40.0 + (slot / 7) as f32 * pitch, cell);
                d = d.add_days(1);
            }
        }
        let rows = months.len().div_ceil(cols) as f32;
        top + rows * month_h + (rows - 1.0) * gap_y
    };
    let ly = bottom + 40.0;
    c.svg.text(MARGIN, ly + 22.0, c.mono(), 26.0, muted, Anchor::Start, "less");
    let lx = MARGIN + 80.0;
    c.svg.rect(lx, ly, 26.0, 26.0, 6.0, surface, 1.0);
    for (i, op) in [0.35, 0.58, 0.8, 1.0].iter().enumerate() {
        c.svg.rect(lx + (i + 1) as f32 * 34.0, ly, 26.0, 26.0, 6.0, accent, *op);
    }
    c.svg.text(lx + 5.0 * 34.0 + 12.0, ly + 22.0, c.mono(), 26.0, muted, Anchor::Start, "more");
    if streak.is_some_and(|s| s.start.is_some()) {
        let sx = lx + 5.0 * 34.0 + 110.0;
        c.svg.rect(sx, ly, 26.0, 26.0, 6.0, fg, 1.0);
        c.svg.text(sx + 38.0, ly + 22.0, c.mono(), 26.0, muted, Anchor::Start, "streak");
    }

    // The longest break, or the lack of one.
    let line = match &w.rhythm.comeback {
        Some(cb) => {
            let back = cb.back_on.map(|d| format!(", back on {}", d.short())).unwrap_or_default();
            format!("Longest break: {} days off{back}.", int(u64::from(cb.days_off)))
        }
        None => "You never took more than two weeks off.".to_string(),
    };
    let size = c.t.body.fit(&line, CONTENT_W, 34.0, 24.0);
    c.svg.text(MARGIN, BOTTOM - 10.0, c.t.body, size, fg, Anchor::Start, &line);
}

/// Quartile cut points over the days that had commits.
fn level_thresholds(counts: &[u32]) -> [u32; 3] {
    let mut nonzero: Vec<u32> = counts.iter().copied().filter(|&n| n > 0).collect();
    if nonzero.is_empty() {
        return [0, 0, 0];
    }
    nonzero.sort_unstable();
    let q = |f: f64| nonzero[((nonzero.len() - 1) as f64 * f).round() as usize];
    [q(0.25), q(0.5), q(0.75)]
}

// ── 4. Time habits ─────────────────────────────────────────────────────────

fn habits(c: &mut Ctx) {
    let h = &c.w.habits;
    c.eyebrow(430.0, "When you code");
    let hero = c.hero_color();
    let clock = format!("{:02}:00", h.peak_hour);
    c.hero(MARGIN - 6.0, 660.0, &clock, 250.0, CONTENT_W, hero, Anchor::Start);
    let fg = c.p.fg;
    let muted = c.p.muted;
    let sentence = format!("is your hour. {}s are your day.", h.peak_weekday.name());
    let size = c.t.body.fit(&sentence, CONTENT_W, 44.0, 28.0);
    c.svg.text(MARGIN, 750.0, c.t.body, size, fg, Anchor::Start, &sentence);
    // Short, so it ends before the clock's "00" label.
    let weekend = if h.weekend_share == 0.0 {
        "No weekend commits.".to_string()
    } else {
        format!("{} on weekends.", pct(h.weekend_share))
    };
    c.svg.text(MARGIN, 806.0, c.t.body, 30.0, muted, Anchor::Start, &weekend);

    // 24-hour radial clock.
    let (cx, cy) = (W / 2.0, 1135.0);
    let (inner, outer) = (112.0, 250.0);
    let max = h.by_hour.iter().copied().max().unwrap_or(0).max(1);
    let accent = c.p.accent;
    let quiet = c.p.fg;
    c.svg.circle(cx, cy, outer + 26.0, c.p.surface, if c.t.style == Style::Paper { 0.6 } else { 0.5 });
    for (hour, &n) in h.by_hour.iter().enumerate() {
        let a = (hour as f32 / 24.0) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let len = 10.0 + (outer - inner - 10.0) * (n as f32 / max as f32);
        let (x1, y1) = (cx + a.cos() * inner, cy + a.sin() * inner);
        let (x2, y2) = (cx + a.cos() * (inner + len), cy + a.sin() * (inner + len));
        let night = !(5..22).contains(&hour);
        let (color, op) = if night { (accent, 1.0) } else { (quiet, 0.32) };
        c.svg.line(x1, y1, x2, y2, color, 30.0, op);
    }
    for (hour, label) in [(0, "00"), (6, "06"), (12, "12"), (18, "18")] {
        let a = (hour as f32 / 24.0) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let r = outer + 56.0;
        c.svg.text(cx + a.cos() * r, cy + a.sin() * r + 10.0, c.t.mono, 28.0, muted, Anchor::Middle, label);
    }
    let face = c.t.display;
    c.svg.text(cx, cy + 14.0, face, 92.0 * c.t.display_scale.min(1.1), fg, Anchor::Middle, &pct(h.night_share));
    c.svg.text(cx, cy + 62.0, c.t.label, 20.0, muted, Anchor::Middle, "after 10 p.m.");

    // Weekday bars.
    let by = 1640.0;
    let max_wd = h.by_weekday.iter().copied().max().unwrap_or(0).max(1);
    let colw = CONTENT_W / 7.0;
    for (i, &n) in h.by_weekday.iter().enumerate() {
        let x = MARGIN + i as f32 * colw + colw * 0.2;
        let bh = 8.0 + 92.0 * (n as f32 / max_wd as f32);
        let peak = i == h.peak_weekday.index();
        c.svg.rect(x, by - bh, colw * 0.6, bh, 8.0, if peak { accent } else { quiet }, if peak { 1.0 } else { 0.3 });
        let day = gitreel_core::date::Weekday::from_index(i).short();
        c.svg.text(x + colw * 0.3, by + 40.0, c.t.mono, 24.0, if peak { fg } else { muted }, Anchor::Middle, day);
    }
    if let Some(m) = &h.latest_night {
        let mono = c.mono();
        let line = format!("latest: {} — {}", m.clock, m.subject);
        let line = mono.truncate(&line, 28.0, CONTENT_W);
        c.svg.text(MARGIN, 1530.0, mono, 28.0, muted, Anchor::Start, &line);
    }
}

// ── 6. Favorite and abandoned repos ────────────────────────────────────────

fn repos(c: &mut Ctx) {
    let r = &c.w.repos;
    c.eyebrow(430.0, "Your ride-or-die repo");
    let Some(fav) = &r.favorite else { return };
    let hero = c.hero_color();
    let size = c.hero(MARGIN - 4.0, 640.0, &fav.name, 170.0, CONTENT_W, hero, Anchor::Start);
    let muted = c.p.muted;
    let fg = c.p.fg;
    let y = 640.0 + (size * 0.3).max(50.0) + 20.0;
    c.para(
        MARGIN,
        y,
        &format!(
            "{} — {} of your {}.",
            plural(u64::from(fav.commits), "commit", "commits"),
            pct(fav.share),
            c.w.period.noun()
        ),
        40.0,
        fg,
        CONTENT_W,
        1,
        Anchor::Start,
    );

    // Top repos as bars.
    let mut ry = y + 140.0;
    let max = f64::from(fav.commits.max(1));
    let accent = if c.t.style == Style::Poster { c.p.fg } else { c.p.accent };
    let surface = c.p.surface;
    for repo in r.all.iter().take(5) {
        let name = c.t.body.truncate(&repo.name, 34.0, CONTENT_W - 160.0);
        c.svg.text(MARGIN, ry, c.t.body, 34.0, fg, Anchor::Start, &name);
        c.svg.text(W - MARGIN, ry, c.t.mono, 30.0, muted, Anchor::End, &int(u64::from(repo.commits)));
        c.svg.rect(MARGIN, ry + 18.0, CONTENT_W, 14.0, 7.0, surface, 1.0);
        c.svg.rect(
            MARGIN,
            ry + 18.0,
            (CONTENT_W as f64 * f64::from(repo.commits) / max) as f32,
            14.0,
            7.0,
            accent,
            1.0,
        );
        ry += 88.0;
    }

    let top = ry + 40.0;
    let bottom = 1700.0;
    if bottom - top < 200.0 {
        return;
    }
    if let Some(ab) = &r.abandoned {
        c.panel(MARGIN, top, CONTENT_W, bottom - top);
        let pad = 48.0;
        let a2 = if c.t.style == Style::Poster { c.p.fg } else { c.p.accent2 };
        c.svg.text(MARGIN + pad, top + 70.0, c.t.label, 26.0, a2, Anchor::Start, "Gone quiet");
        let face = c.t.display;
        let s = face.fit(&ab.name, CONTENT_W - 2.0 * pad, 96.0 * c.t.display_scale, 40.0);
        c.svg.text(MARGIN + pad, top + 70.0 + s * 1.05, face, s, fg, Anchor::Start, &ab.name);
        let since = match ab.last {
            Some(d) => format!("{} commits, then silence since {}.", int(u64::from(ab.commits)), d.short()),
            None => format!("{} commits, then silence.", int(u64::from(ab.commits))),
        };
        c.para(
            MARGIN + pad,
            top + 70.0 + s * 1.05 + 70.0,
            &since,
            32.0,
            muted,
            CONTENT_W - 2.0 * pad,
            2,
            Anchor::Start,
        );
    } else {
        c.para(
            MARGIN,
            top + 80.0,
            "No repo left behind. Every project you touched stayed alive.",
            36.0,
            muted,
            CONTENT_W,
            2,
            Anchor::Start,
        );
    }
}

// ── 7. Language journey ────────────────────────────────────────────────────

fn languages(c: &mut Ctx) {
    let l = &c.w.languages;
    c.eyebrow(430.0, "Language journey");
    let first = l.by_quarter.iter().find(|q| !q.is_empty()).and_then(|q| q.first());
    let last = l.by_quarter.iter().rev().find(|q| !q.is_empty()).and_then(|q| q.first());
    let hero = c.hero_color();
    let fg = c.p.fg;
    let muted = c.p.muted;
    let mut y = 640.0;
    match (first, last) {
        (Some(a), Some(b)) if a.language != b.language => {
            c.lead(520.0, &format!("You started the {} in", c.w.period.noun()));
            let s = c.hero(MARGIN - 4.0, 640.0, &a.language, 140.0, CONTENT_W, fg, Anchor::Start);
            c.lead(640.0 + s * 0.4 + 30.0, "and ended it in");
            y = 640.0 + s * 0.4 + 30.0 + 150.0;
            c.hero(MARGIN - 4.0, y, &b.language, 140.0, CONTENT_W, hero, Anchor::Start);
        }
        (Some(a), _) => {
            c.hero(MARGIN - 4.0, 660.0, &a.language, 200.0, CONTENT_W, hero, Anchor::Start);
            c.svg.text(MARGIN, 740.0, c.t.body, 40.0, fg, Anchor::Start, "from January to December.");
            y = 760.0;
        }
        _ => {}
    }

    // One 100% bar per quarter.
    let names: Vec<&str> = l.top.iter().map(|s| s.language.as_str()).collect();
    let colors = series_colors(c.p, c.t.style);
    let color_of =
        |lang: &str| names.iter().position(|n| *n == lang).map_or((c.p.muted, 0.6), |i| colors[i % colors.len()]);
    let top = (y + 120.0).max(1000.0);
    let label_w = 90.0;
    let bar_w = CONTENT_W - label_w;
    for (qi, q) in l.by_quarter.iter().enumerate() {
        let qy = top + qi as f32 * 96.0;
        c.svg.text(MARGIN, qy + 40.0, c.t.label, 26.0, muted, Anchor::Start, &format!("Q{}", qi + 1));
        let total: u64 = q.iter().map(|s| s.lines).sum();
        if total == 0 {
            c.svg.rect(MARGIN + label_w, qy, bar_w, 56.0, 10.0, c.p.surface, 1.0);
            continue;
        }
        let mut x = MARGIN + label_w;
        for s in q {
            let seg = bar_w * s.lines as f32 / total as f32;
            let (col, op) = color_of(&s.language);
            c.svg.rect(x, qy, (seg - 4.0).max(2.0), 56.0, 10.0, col, op);
            x += seg;
        }
    }

    // Legend with shares.
    let ly = top + 4.0 * 96.0 + 60.0;
    let colw = CONTENT_W / 2.0;
    for (i, s) in l.top.iter().take(6).enumerate() {
        let (x, yy) = (MARGIN + (i % 2) as f32 * colw, ly + (i / 2) as f32 * 64.0);
        let (col, op) = colors[i % colors.len()];
        c.svg.rect(x, yy - 26.0, 30.0, 30.0, 8.0, col, op);
        let name = c.t.body.truncate(&s.language, 34.0, colw - 170.0);
        c.svg.text(x + 48.0, yy, c.t.body, 34.0, fg, Anchor::Start, &name);
        c.svg.text(x + colw - 40.0, yy, c.t.mono, 28.0, muted, Anchor::End, &pct(s.share));
    }
}

fn series_colors(p: Palette, style: Style) -> [(&'static str, f32); 6] {
    if style == Style::Poster {
        return [(p.fg, 1.0), (p.accent, 1.0), (p.accent2, 1.0), (p.muted, 1.0), (p.surface, 1.0), (p.fg, 0.4)];
    }
    [(p.accent, 1.0), (p.accent2, 1.0), (p.fg, 0.85), (p.accent, 0.45), (p.accent2, 0.45), (p.muted, 0.7)]
}

// ── 8. Collaborators ───────────────────────────────────────────────────────

fn collaborators(c: &mut Ctx) {
    let col = &c.w.collaborators;
    c.eyebrow(430.0, "You didn't ship alone");
    let (people, verb) = if col.co_authors.is_empty() {
        (&col.teammates, "commits in the same repos")
    } else {
        (&col.co_authors, "commits co-authored with you")
    };
    let Some(top) = people.first() else { return };
    let hero = c.hero_color();
    let fg = c.p.fg;
    let muted = c.p.muted;
    c.lead(540.0, "Your partner in crime:");
    let s = c.hero(MARGIN - 4.0, 700.0, &top.name, 150.0, CONTENT_W, hero, Anchor::Start);
    c.para(
        MARGIN,
        700.0 + s * 0.3 + 40.0,
        &format!("{} {verb}.", int(u64::from(top.commits))),
        40.0,
        fg,
        CONTENT_W,
        2,
        Anchor::Start,
    );

    // The rest of the list. With one co-author, the people in the same repos fill the space.
    let mut y = 1060.0;
    for p in people.iter().skip(1).take(4) {
        person_row(c, y, &p.name, p.commits);
        y += 130.0;
    }
    // Teammates who are not on the list already.
    let others: Vec<_> = col.teammates.iter().filter(|t| !people.iter().any(|p| p.name == t.name)).collect();
    let teammates_listed = people.len() < 3 && !col.co_authors.is_empty() && !others.is_empty();
    if teammates_listed {
        let lc = c.label_color();
        y += 10.0;
        c.svg.text(MARGIN, y, c.t.label, 26.0, lc, Anchor::Start, "Also in your repos");
        y += 110.0;
        for p in others.iter().take(if people.len() == 1 { 3 } else { 2 }) {
            person_row(c, y, &p.name, p.commits);
            y += 130.0;
        }
    } else if people.len() == 1 && !col.co_authors.is_empty() {
        let share = f64::from(top.commits) / f64::from(c.w.totals.commits.max(1));
        let size = 150.0 * c.t.display_scale;
        let face = c.t.display;
        c.svg.text(MARGIN - 4.0, 1200.0, face, size, fg, Anchor::Start, &pct(share));
        let line = "of your commits were co-authored with them.";
        c.para(MARGIN, 1270.0, line, 36.0, muted, CONTENT_W, 2, Anchor::Start);
    }
    if !col.co_authors.is_empty() && !col.teammates.is_empty() && !teammates_listed && y < 1500.0 {
        let n = col.teammates.len();
        c.para(
            MARGIN,
            1640.0,
            &format!(
                "Plus {} {} committing next to you this {}.",
                n,
                if n == 1 { "person" } else { "people" },
                c.w.period.noun()
            ),
            34.0,
            muted,
            CONTENT_W,
            2,
            Anchor::Start,
        );
    } else {
        c.para(MARGIN, 1640.0, "Software is a team sport.", 40.0, muted, CONTENT_W, 1, Anchor::Start);
    }
}

/// A person with initials in a circle, the name, and a commit count.
fn person_row(c: &mut Ctx, y: f32, name: &str, commits: u32) {
    let (accent, on, fg, muted) = (c.p.accent, c.p.on_accent, c.p.fg, c.p.muted);
    c.svg.circle(MARGIN + 44.0, y - 12.0, 44.0, accent, 0.9);
    let initials: String = name.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect();
    c.svg.text(MARGIN + 44.0, y + 2.0, c.t.label, 30.0, on, Anchor::Middle, &initials);
    let name = c.t.body.truncate(name, 40.0, CONTENT_W - 260.0);
    c.svg.text(MARGIN + 120.0, y + 2.0, c.t.body, 40.0, fg, Anchor::Start, &name);
    c.svg.text(W - MARGIN, y + 2.0, c.t.mono, 30.0, muted, Anchor::End, &int(u64::from(commits)));
}

// ── 9. Archetype ───────────────────────────────────────────────────────────

fn archetype(c: &mut Ctx) {
    let w = c.w;
    let a = &w.archetype;
    c.eyebrow_center(430.0, &format!("Your {} archetype", w.period.label()));
    let (cx, cy) = (W / 2.0, 720.0);
    let accent = c.p.accent;
    match c.t.style {
        Style::Poster => {
            c.svg.rect(cx - 200.0 + 14.0, cy - 200.0 + 14.0, 400.0, 400.0, 0.0, c.p.fg, 1.0);
            c.svg.rect(cx - 200.0, cy - 200.0, 400.0, 400.0, 0.0, accent, 1.0);
            c.svg.stroke_rect(cx - 200.0, cy - 200.0, 400.0, 400.0, 0.0, c.p.fg, 5.0, 1.0);
        }
        Style::Paper => {
            // An engraved seal: two rules and the emblem in ink, no fill.
            c.svg.push(format!(
                r#"<circle cx="{cx}" cy="{cy}" r="214" fill="none" stroke="{fg}" stroke-width="3"/><circle cx="{cx}" cy="{cy}" r="198" fill="none" stroke="{fg}" stroke-width="1"/>"#,
                fg = c.p.fg
            ));
        }
        Style::Terminal => {
            c.svg.stroke_rect(cx - 200.0, cy - 200.0, 400.0, 400.0, 10.0, accent, 4.0, 1.0);
            let id = c.svg.id("glowi");
            c.svg.def(format!(r#"<filter id="{id}" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="10" result="b"/><feMerge><feMergeNode in="b"/><feMergeNode in="SourceGraphic"/></feMerge></filter>"#));
            c.svg.push(format!(r#"<g filter="url(#{id})">{}</g>"#, icons::archetype(a.id, cx, cy, 220.0, accent)));
        }
        // The emblem alone, large, in the slide's light.
        Style::Neon => {}
    }
    let emblem = match c.t.style {
        Style::Poster => Some((210.0, c.p.on_accent)),
        Style::Paper => Some((230.0, accent)),
        Style::Neon => Some((340.0, accent)),
        Style::Terminal => None,
    };
    if let Some((size, color)) = emblem {
        c.svg.push(icons::archetype(a.id, cx, cy, size, color));
    }

    // The title, up to two lines, centered.
    let face = c.t.display;
    let max = 130.0 * c.t.display_scale;
    let one_line = face.fit(a.name, CONTENT_W, max, 40.0);
    let fg = c.p.fg;
    let mut y = 1080.0;
    if one_line >= max * 0.8 {
        c.svg.text(W / 2.0, y + one_line * 0.4, face, one_line, fg, Anchor::Middle, a.name);
        y += one_line * 0.4 + 90.0;
    } else {
        let lines = face.wrap(a.name, max * 0.9, CONTENT_W, 2);
        let size = lines.iter().map(|l| face.fit(l, CONTENT_W, max * 0.9, 40.0)).fold(f32::MAX, f32::min);
        for line in &lines {
            c.svg.text(W / 2.0, y + size * 0.4, face, size, fg, Anchor::Middle, line);
            y += size * 0.95;
        }
        y += 50.0;
    }
    let muted = c.p.muted;
    let tagline_face = if c.t.style == Style::Paper { Face::new(crate::fonts::Font::SerifItalic) } else { c.t.body };
    c.svg.text(
        W / 2.0,
        y,
        tagline_face,
        if c.t.style == Style::Paper { 52.0 } else { 38.0 },
        muted,
        Anchor::Middle,
        a.tagline,
    );

    // Why.
    let top = y + 70.0;
    let reason_lines = c.t.body.wrap(&a.reason, 36.0, CONTENT_W - 96.0, 3);
    let box_h = 70.0 + reason_lines.len() as f32 * 48.0;
    // Neon's accent bar marks left-aligned groups; this one is centered.
    if c.t.style != Style::Neon {
        c.panel(MARGIN, top, CONTENT_W, box_h);
    }
    for (i, line) in reason_lines.iter().enumerate() {
        c.svg.text(W / 2.0, top + 70.0 + i as f32 * 48.0, c.t.body, 36.0, fg, Anchor::Middle, line);
    }
    // The last-year line sits on the content floor; the extra fact only shows
    // when it fits above it (tall display faces leave less room).
    let recap_y = BOTTOM;
    let extra_y = top + box_h + 70.0;
    if let Some(extra) = &a.extra_fact {
        let text = format!("Also: {extra}");
        let lines = c.t.body.wrap(&text, 32.0, CONTENT_W, 2).len() as f32;
        if extra_y + (lines - 1.0) * 32.0 * 1.3 <= recap_y - 60.0 {
            c.para(W / 2.0, extra_y, &text, 32.0, muted, CONTENT_W, 2, Anchor::Middle);
        }
    }

    // Last year, for scale. The commit change already sits on the first slide.
    let Some(prev) = &w.previous else { return };
    let t = &w.totals;
    let streak = w.calendar.longest_streak.as_ref().map_or(0, |s| s.days);
    let delta = |now: u32, then: u32| {
        let d = i64::from(now) - i64::from(then);
        if d < 0 { format!("−{}", -d) } else { format!("+{d}") }
    };
    let line = format!(
        "vs {}:  {} active days  ·  {} streak days  ·  {} repos",
        prev.label,
        delta(t.active_days, prev.active_days),
        delta(streak, prev.longest_streak),
        delta(t.repos_active, prev.repos),
    );
    let mono = c.mono();
    let line = mono.truncate(&line, 26.0, CONTENT_W);
    c.svg.text(W / 2.0, recap_y, mono, 26.0, muted, Anchor::Middle, &line);
}
