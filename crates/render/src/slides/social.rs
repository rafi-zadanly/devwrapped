//! Cards made to compare: you against a friend, and a whole team.

use gitreel_core::team::{LEADERBOARD, TeamYear};
use gitreel_core::versus::{self, Side, Stats};

use super::{Ctx, int, person_row, plural};
use crate::svg::Anchor;
use crate::theme::{CONTENT_W, MARGIN, W};

/// Two names, the score, then one row per number: contests with a split
/// bar first, plain facts below.
pub(crate) fn versus(c: &mut Ctx, a: &Stats, b: &Stats) {
    let rows = versus::compare(a, b);
    let (left_won, right_won) = versus::score(&rows);
    let (left_color, right_color) = (c.hero_color(), c.p.accent2);
    let (fg, muted) = (c.p.fg, c.p.muted);
    let half = CONTENT_W / 2.0 - 60.0;

    // Names, with "vs" between them and each archetype below.
    let face = c.t.display;
    for (stats, x, anchor, color) in [(a, MARGIN, Anchor::Start, left_color), (b, W - MARGIN, Anchor::End, right_color)]
    {
        let size = face.fit(&stats.name, half, 84.0 * c.t.display_scale, 36.0);
        c.svg.text(x, 470.0, face, size, color, anchor, &stats.name);
        let archetype = c.t.body.truncate(&stats.archetype, 28.0, half);
        c.svg.text(x, 525.0, c.t.body, 28.0, muted, anchor, &archetype);
    }
    c.svg.text(W / 2.0, 462.0, c.t.label, 30.0, muted, Anchor::Middle, "vs");

    c.floor = 560.0;
    let score = format!("{left_won} – {right_won}");
    c.hero(W / 2.0, 740.0, &score, 170.0, CONTENT_W, fg, Anchor::Middle);
    let verdict = match left_won.cmp(&right_won) {
        std::cmp::Ordering::Greater => format!("{} takes {}.", a.name, a.year),
        std::cmp::Ordering::Less => format!("{} takes {}.", b.name, b.year),
        std::cmp::Ordering::Equal => "A tie. Rematch next year.".into(),
    };
    c.para(W / 2.0, 815.0, &verdict, 36.0, muted, CONTENT_W, 1, Anchor::Middle);

    let mut y = 920.0;
    for row in rows.iter().filter(|r| r.amounts.is_some()) {
        c.svg.text(W / 2.0, y, c.t.label, 24.0, muted, Anchor::Middle, row.label);
        let dim = |side| if row.winner.is_some_and(|w| w != side) { r#"fill-opacity="0.45""# } else { "" };
        // Values stay clear of the label in the middle.
        let room = CONTENT_W / 2.0 - 140.0;
        let size = |v: &str| face.fit(v, room, 56.0 * c.t.display_scale.min(1.1), 28.0);
        let (ls, rs) = (size(&row.left), size(&row.right));
        c.svg.text_with(MARGIN, y + 8.0, face, ls, left_color, Anchor::Start, &row.left, dim(Side::Left));
        c.svg.text_with(W - MARGIN, y + 8.0, face, rs, right_color, Anchor::End, &row.right, dim(Side::Right));
        let (l, r) = row.amounts.unwrap_or_default();
        let split = if l + r > 0.0 { (l / (l + r)) as f32 } else { 0.5 };
        let bar_y = y + 34.0;
        c.svg.rect(MARGIN, bar_y, CONTENT_W * split, 10.0, 0.0, left_color, 1.0);
        c.svg.rect(MARGIN + CONTENT_W * split, bar_y, CONTENT_W * (1.0 - split), 10.0, 0.0, right_color, 1.0);
        y += 118.0;
    }

    c.svg.line(MARGIN, y - 30.0, W - MARGIN, y - 30.0, muted, 2.0, 0.5);
    y += 20.0;
    for row in rows.iter().filter(|r| r.amounts.is_none()) {
        c.svg.text(W / 2.0, y, c.t.label, 22.0, muted, Anchor::Middle, row.label);
        let value = |v: &str| c.t.body.truncate(v, 32.0, half - 120.0);
        let (left, right) = (value(&row.left), value(&row.right));
        c.svg.text(MARGIN, y, c.t.body, 32.0, fg, Anchor::Start, &left);
        c.svg.text(W - MARGIN, y, c.t.body, 32.0, fg, Anchor::End, &right);
        y += 52.0;
    }
}

/// The team's commit count, the people with the most commits, and awards.
pub(crate) fn team(c: &mut Ctx, team: &TeamYear) {
    let w = c.w;
    c.eyebrow(430.0, &format!("Your team's {}", w.year));
    let hero = c.hero_color();
    let (fg, muted, label) = (c.p.fg, c.p.muted, c.label_color());
    let s = c.hero(MARGIN - 4.0, 640.0, &int(u64::from(w.totals.commits)), 200.0, CONTENT_W, hero, Anchor::Start);
    let people = plural(team.members.len() as u64, "person", "people");
    let repos = plural(u64::from(w.totals.repos_active), "repo", "repos");
    c.para(
        MARGIN,
        640.0 + s * 0.3 + 40.0,
        &format!("commits by {people} in {repos}."),
        40.0,
        fg,
        CONTENT_W,
        2,
        Anchor::Start,
    );

    let mut y = 880.0;
    for m in team.members.iter().take(LEADERBOARD) {
        person_row(c, y, &m.name, m.commits);
        y += 100.0;
    }

    // Two columns of awards.
    let col_w = CONTENT_W / 2.0 - 20.0;
    let top = y + 30.0;
    for (i, award) in team.awards.iter().take(6).enumerate() {
        let x = MARGIN + (i % 2) as f32 * (col_w + 40.0);
        let ay = top + (i / 2) as f32 * 128.0;
        c.svg.text(x, ay, c.t.label, 24.0, label, Anchor::Start, award.title);
        let name = c.t.body.truncate(&award.name, 40.0, col_w);
        c.svg.text(x, ay + 48.0, c.t.body, 40.0, fg, Anchor::Start, &name);
        let value = c.t.mono.truncate(&award.value, 26.0, col_w);
        c.svg.text(x, ay + 76.0, c.t.mono, 22.0, muted, Anchor::Start, &value);
    }
}
