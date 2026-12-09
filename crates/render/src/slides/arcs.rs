//! Slides that follow the whole period as one line: the eras.
//!
//! Same frame as the other slides: an eyebrow at y = 430, a hero below it,
//! and content that ends above y = 1700.

use gitreel_core::date::short_month_name;
use gitreel_core::model::{EraKind, Eras};

use super::{BOTTOM, Ctx, int, pct, series_colors};
use crate::svg::Anchor;
use crate::theme::{CONTENT_W, MARGIN};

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
