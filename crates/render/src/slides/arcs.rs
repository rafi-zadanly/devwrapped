//! Slides that follow the whole period as one line: the commit mood and the eras.
//!
//! Same frame as the other slides: an eyebrow at y = 430, a hero below it,
//! and content that ends above y = 1700.

use gitreel_core::date::short_month_name;
use gitreel_core::model::{EraKind, Eras, Mood, MoodPoint};
use gitreel_core::period::Span;

use super::{BOTTOM, Ctx, date_range, int, pct, series_colors};
use crate::svg::Anchor;
use crate::theme::{CONTENT_W, MARGIN, Style, W};

// ── Commit mood ────────────────────────────────────────────────────────────

/// The chart's zero line and how far the arc may swing from it.
const MOOD_ZERO: f32 = 1050.0;
const MOOD_SWING: f32 = 170.0;
/// Points without commits in a row that break the line.
const MOOD_BREAK: usize = 3;

pub(super) fn mood(c: &mut Ctx) {
    let w = c.w;
    let Some(mood) = &w.mood else { return };
    c.eyebrow(430.0, "Your commit mood");
    c.lead(540.0, &format!("The forecast for your {}:", w.period.noun()));
    let hero = c.hero_color();
    c.hero(MARGIN - 4.0, 690.0, mood.forecast.name(), 170.0, CONTENT_W, hero, Anchor::Start);
    let fg = c.p.fg;
    c.svg.text(MARGIN, 770.0, c.t.body, 38.0, fg, Anchor::Start, mood.forecast.tagline());

    mood_chart(c, mood);

    let muted = c.p.muted;
    let counts = format!(
        "{} commits sounded like a win, {} like a struggle.",
        int(u64::from(mood.wins)),
        int(u64::from(mood.struggles))
    );
    let size = c.t.body.fit(&counts, CONTENT_W, 32.0, 24.0);
    c.svg.text(MARGIN, 1370.0, c.t.body, size, muted, Anchor::Start, &counts);

    let unit = if mood.bucket_days == 1 { "day" } else { "week" };
    let rows = [(format!("Best {unit}"), &mood.high), ("Rock bottom".to_string(), &mood.low)];
    let mut y = 1450.0;
    for (label, point) in rows {
        if let Some(point) = point.as_ref().filter(|p| p.start.is_some() || p.commit.is_some()) {
            mood_row(c, y, &label, point);
            y += 130.0;
        }
    }
}

/// The arc over the period: wins above the zero line, struggles below.
fn mood_chart(c: &mut Ctx, mood: &Mood) {
    let colors = series_colors(c.p, c.t.style);
    let ((up, up_opacity), (down, down_opacity)) = (colors[0], colors[1]);
    let (fg, muted) = (c.p.fg, c.p.muted);
    let points = mood.arc.len();
    let x_of = |p: usize| MARGIN + CONTENT_W * p as f32 / (points.max(2) - 1) as f32;
    // Scale to the biggest swing, so a calm year still shows its shape.
    let max = mood.arc.iter().flatten().fold(0.0f64, |m, v| m.max(v.abs())).max(0.1);
    let y_of = |v: f64| MOOD_ZERO - (v / max) as f32 * MOOD_SWING;

    // One stretch of line per run of points with commits. Short gaps (a
    // weekend) are bridged; a long break gets no line, so no mood is made up.
    let mut runs: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut gap = MOOD_BREAK;
    for (p, value) in mood.arc.iter().enumerate() {
        let Some(v) = value else {
            gap += 1;
            continue;
        };
        if gap >= MOOD_BREAK {
            runs.push(Vec::new());
        }
        runs.last_mut().expect("a run was just started").push((x_of(p), y_of(*v)));
        gap = 0;
    }

    let above = c.svg.id("moodup");
    let below = c.svg.id("mooddown");
    let (left, top) = (MARGIN - 20.0, MOOD_ZERO - MOOD_SWING - 20.0);
    let (width, half) = (CONTENT_W + 40.0, MOOD_SWING + 20.0);
    c.svg.def(format!(
        r#"<clipPath id="{above}"><rect x="{left}" y="{top}" width="{width}" height="{half}"/></clipPath><clipPath id="{below}"><rect x="{left}" y="{MOOD_ZERO}" width="{width}" height="{half}"/></clipPath>"#
    ));
    for run in &runs {
        let line: Vec<String> = run.iter().map(|(x, y)| format!("{x:.1} {y:.1}")).collect();
        let (first_x, last_x) = (run[0].0, run[run.len() - 1].0);
        let area = format!("M{first_x:.1} {MOOD_ZERO} L{} L{last_x:.1} {MOOD_ZERO} Z", line.join(" L"));
        for (clip, color, opacity) in [(&above, up, up_opacity), (&below, down, down_opacity)] {
            c.svg.push(format!(
                r#"<path d="{area}" fill="{color}" fill-opacity="{:.3}" clip-path="url(#{clip})"/>"#,
                opacity * 0.85
            ));
        }
        if run.len() > 1 {
            c.svg.push(format!(
                r#"<path d="M{}" fill="none" stroke="{fg}" stroke-width="5" stroke-linejoin="round" stroke-linecap="round"/>"#,
                line.join(" L")
            ));
        } else {
            c.svg.circle(run[0].0, run[0].1, 5.0, fg, 1.0);
        }
    }
    c.svg.line(MARGIN, MOOD_ZERO, W - MARGIN, MOOD_ZERO, fg, 2.0, 0.35);
    let label = c.t.label;
    c.svg.text(MARGIN, MOOD_ZERO - MOOD_SWING - 30.0, label, 22.0, muted, Anchor::Start, "wins");
    c.svg.text(MARGIN, MOOD_ZERO + MOOD_SWING + 44.0, label, 22.0, muted, Anchor::Start, "struggles");

    for (point, color) in [(&mood.high, up), (&mood.low, down)] {
        if let Some(p) = point {
            let (x, y) = (x_of(p.bucket), y_of(p.value));
            c.svg.circle(x, y, 16.0, fg, 1.0);
            c.svg.circle(x, y, 10.0, color, 1.0);
        }
    }
    ticks(c, mood, x_of);
}

/// Month initials below a year or quarter, day numbers below a month.
fn ticks(c: &mut Ctx, mood: &Mood, x_of: impl Fn(usize) -> f32) {
    let period = c.w.period;
    let muted = c.p.muted;
    let y = MOOD_ZERO + MOOD_SWING + 84.0;
    let days = period.start.days_until(period.end) as usize + 1;
    let mut day = 0;
    while day < days {
        let date = period.start.add_days(day as i64);
        let point = day / mood.bucket_days as usize;
        if point < mood.arc.len() {
            let text = match period.span {
                Span::Year => short_month_name(usize::from(date.month - 1))[..1].to_string(),
                Span::Quarter => short_month_name(usize::from(date.month - 1)).to_string(),
                Span::Month => date.day.to_string(),
            };
            c.svg.text(x_of(point), y, c.t.mono, 22.0, muted, Anchor::Middle, &text);
        }
        // The first of each month, or every week inside a month.
        day = match period.span {
            Span::Month => day + 7,
            _ => (day + 1..days).find(|&d| period.start.add_days(d as i64).day == 1).unwrap_or(days),
        };
    }
}

/// `Best week · Aug 20 – Aug 26` above the commit that sounds most like it.
fn mood_row(c: &mut Ctx, y: f32, label: &str, point: &MoodPoint) {
    let lc = c.label_color();
    let header = match date_range(point.start, point.end) {
        Some(range) => format!("{label}  ·  {range}"),
        None => label.to_string(),
    };
    c.svg.text(MARGIN, y, c.t.label, 24.0, lc, Anchor::Start, &header);
    if let Some(m) = &point.commit {
        let mono = c.mono();
        let quote =
            if c.t.style == Style::Terminal { format!("\"{}\"", m.subject) } else { format!("“{}”", m.subject) };
        let quote = mono.truncate(&quote, 32.0, CONTENT_W);
        let fg = c.p.fg;
        c.svg.text(MARGIN, y + 52.0, mono, 32.0, fg, Anchor::Start, &quote);
    }
}

// ── Eras ───────────────────────────────────────────────────────────────────

/// Height of an era row besides the title's capitals: the month label above,
/// the detail line below and the gap to the next row.
const ROW_CHROME: f32 = 124.0;

pub(super) fn eras(c: &mut Ctx) {
    let w = c.w;
    let Some(eras) = &w.eras else { return };
    let Some(last) = eras.list.last() else { return };
    c.eyebrow(430.0, &format!("Your {} in eras", w.period.label()));
    let lead = if w.as_of < w.period.end { "You're now in your" } else { "You closed the year in your" };
    c.lead(540.0, lead);
    let hero = c.hero_color();
    // Shorten a long name at the hero's smallest size, so " era" always shows.
    let name = c.t.display.truncate(&last.name, 64.0, CONTENT_W - c.t.display.measure(" era", 64.0));
    c.hero(MARGIN - 4.0, 690.0, &format!("{name} era"), 150.0, CONTENT_W, hero, Anchor::Start);

    // Three or four eras need the room the bars would take.
    let roomy = eras.list.len() <= 2;
    let (bars_bottom, bars_h, top) = if roomy { (960.0, 170.0, 1070.0) } else { (900.0, 110.0, 1000.0) };
    month_bars(c, eras, bars_bottom, bars_h);

    let row_h = ((BOTTOM - 70.0 - top) / eras.list.len() as f32).min(240.0);
    let colors = series_colors(c.p, c.t.style);
    let (fg, muted, lc) = (c.p.fg, c.p.muted, c.label_color());
    let face = c.t.display;
    let (x, width) = (MARGIN + 44.0, CONTENT_W - 44.0);
    for (i, era) in eras.list.iter().enumerate() {
        let y = top + i as f32 * row_h;
        let (color, opacity) = colors[i % colors.len()];
        c.svg.rect(MARGIN, y, 14.0, row_h - 36.0, 7.0, color, opacity);

        let used = c.svg.text(x, y + 26.0, c.t.label, 26.0, lc, Anchor::Start, &era.months());
        if let Some(vibe) = era.vibe {
            c.pill(x + used + 24.0, y + 17.0, vibe.label(), 22.0);
        }

        // The row holds the label, the title's capitals, the detail line and a gap.
        let cap_room = row_h - ROW_CHROME;
        let max = (84.0 * c.t.display_scale).min(cap_room / (face.font.cap_height(100.0) / 100.0));
        let size = face.fit(&format!("The {} era", era.name), width, max, 30.0);
        let frame = face.measure("The  era", size);
        let title = format!("The {} era", face.truncate(&era.name, size, width - frame));
        let title_y = y + 44.0 + face.font.cap_height(size);
        c.svg.text(x, title_y, face, size, fg, Anchor::Start, &title);

        let detail = format!("{} commits, {} in {}", int(u64::from(era.commits)), pct(era.share), era.name);
        let detail = c.t.body.truncate(&detail, 30.0, width);
        c.svg.text(x, title_y + 46.0, c.t.body, 30.0, muted, Anchor::Start, &detail);
    }

    let what = match eras.kind {
        EraKind::Language => "language",
        EraKind::Repo => "repo",
    };
    let line = format!("A new era starts when another {what} takes the lead for months.");
    let size = c.t.body.fit(&line, CONTENT_W, 30.0, 22.0);
    c.svg.text(MARGIN, BOTTOM - 10.0, c.t.body, size, muted, Anchor::Start, &line);
}

/// Commits per month as bars in each era's color, standing on `bottom`,
/// with the month initials below.
fn month_bars(c: &mut Ctx, eras: &Eras, bottom: f32, max_h: f32) {
    let by_month = &c.w.rhythm.by_month;
    let busiest = by_month.iter().copied().max().unwrap_or(0).max(1);
    let colors = series_colors(c.p, c.t.style);
    let (surface, muted) = (c.p.surface, c.p.muted);
    let pitch = CONTENT_W / 12.0;
    let bar_w = pitch - 10.0;
    for (i, &commits) in by_month.iter().enumerate() {
        let month = i as u8 + 1;
        let x = MARGIN + i as f32 * pitch;
        let h = 10.0 + (max_h - 10.0) * commits as f32 / busiest as f32;
        match eras.list.iter().position(|e| (e.first_month..=e.last_month).contains(&month)) {
            Some(era) => {
                let (color, opacity) = colors[era % colors.len()];
                c.svg.rect(x, bottom - h, bar_w, h, 8.0, color, opacity);
            }
            // Months still to come.
            None => c.svg.rect(x, bottom - 10.0, bar_w, 10.0, 5.0, surface, 1.0),
        }
        let initial = &short_month_name(i)[..1];
        c.svg.text(x + bar_w / 2.0, bottom + 44.0, c.t.mono, 24.0, muted, Anchor::Middle, initial);
    }
}
