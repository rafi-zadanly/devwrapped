//! Card templates. A theme sets fonts, one palette per slide, the background
//! and the frame (header and footer). The slide layouts are shared; each
//! style also draws its own labels, panels, tags and archetype emblem
//! (see `Ctx` in `slides`).

use crate::fonts::Font;
use crate::svg::{Anchor, Face, Svg, esc};
use gitreel_core::Period;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Neon,
    Paper,
    Terminal,
    Poster,
}

/// Colors for one slide. Each slide gets one dominant `accent`.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg: &'static str,
    /// Cards, empty heatmap cells, tracks.
    pub surface: &'static str,
    pub fg: &'static str,
    pub muted: &'static str,
    pub accent: &'static str,
    /// Text drawn on top of `accent`.
    pub on_accent: &'static str,
    /// A second color for comparisons (deleted vs added).
    pub accent2: &'static str,
}

pub struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub style: Style,
    /// Huge numbers and words.
    pub display: Face,
    /// Sentences.
    pub body: Face,
    /// Small labels above sections.
    pub label: Face,
    /// Commit messages, clock times, code-ish details.
    pub mono: Face,
    /// Display size multiplier: condensed fonts can go bigger.
    pub display_scale: f32,
    palettes: &'static [Palette],
}

impl Theme {
    pub fn palette(&self, index: usize) -> Palette {
        self.palettes[index % self.palettes.len()]
    }

    pub fn all() -> &'static [Theme] {
        THEMES
    }

    pub fn by_id(id: &str) -> Option<&'static Theme> {
        THEMES.iter().find(|t| t.id.eq_ignore_ascii_case(id))
    }

    pub fn is_dark(&self) -> bool {
        matches!(self.style, Style::Neon | Style::Terminal)
    }
}

const fn neon(accent: &'static str, accent2: &'static str) -> Palette {
    Palette {
        bg: "#0A0A10",
        surface: "#1A1A24",
        fg: "#F5F5F7",
        muted: "#8C8C9E",
        accent,
        on_accent: "#0A0A10",
        accent2,
    }
}

const fn paper(accent: &'static str, accent2: &'static str) -> Palette {
    Palette {
        bg: "#F3EDE1",
        surface: "#E4DCCB",
        fg: "#1B1A17",
        muted: "#6E675B",
        accent,
        on_accent: "#F3EDE1",
        accent2,
    }
}

const fn term(accent: &'static str, muted: &'static str, accent2: &'static str) -> Palette {
    Palette { bg: "#050807", surface: "#101915", fg: "#E8FFF0", muted, accent, on_accent: "#050807", accent2 }
}

const fn poster(
    bg: &'static str,
    surface: &'static str,
    fg: &'static str,
    muted: &'static str,
    accent: &'static str,
    on_accent: &'static str,
    accent2: &'static str,
) -> Palette {
    Palette { bg, surface, fg, muted, accent, on_accent, accent2 }
}

static THEMES: &[Theme] = &[
    // The first theme is the default.
    Theme {
        id: "poster",
        name: "Poster",
        description: "Loud flat colors and condensed type",
        style: Style::Poster,
        display: Face::new(Font::Anton).upper().tracking(-0.01),
        body: Face::new(Font::GroteskBold),
        label: Face::new(Font::MonoBold).upper().tracking(0.1),
        mono: Face::new(Font::MonoBold),
        display_scale: 1.25,
        palettes: &[
            poster("#FF4A1C", "#E23A0E", "#111111", "#5E1A06", "#FFFFFF", "#111111", "#FFD400"),
            poster("#2340FF", "#1830D8", "#FFFFFF", "#B5C2FF", "#FFE14D", "#111111", "#FF6FB1"),
            poster("#FFD400", "#EBC200", "#111111", "#6B5A00", "#FF3D00", "#FFFFFF", "#2340FF"),
            poster("#111111", "#262626", "#F5F0E6", "#8C877C", "#FFD400", "#111111", "#FF4A1C"),
            poster("#00B39A", "#00A08A", "#0B0B0B", "#0D4F45", "#FFFFFF", "#0B0B0B", "#FFD400"),
            poster("#FF6FB1", "#F2559E", "#111111", "#7A1F4C", "#FFFFFF", "#111111", "#2340FF"),
            poster("#B69CFF", "#A386F7", "#111111", "#46368A", "#FFFFFF", "#111111", "#FFD400"),
            poster("#2BD964", "#1FC556", "#0B0B0B", "#0E5A28", "#FFFFFF", "#0B0B0B", "#2340FF"),
            poster("#F5F0E6", "#E6DFD0", "#111111", "#7A746A", "#FF4A1C", "#FFFFFF", "#2340FF"),
        ],
    },
    Theme {
        id: "paper",
        name: "Paper",
        description: "Light editorial print with serif headlines",
        style: Style::Paper,
        display: Face::new(Font::SerifRegular).tracking(-0.02),
        body: Face::new(Font::GroteskMedium),
        label: Face::new(Font::MonoBold).upper().tracking(0.16),
        mono: Face::new(Font::MonoRegular),
        display_scale: 1.12,
        palettes: &[
            paper("#D9480F", "#2B4ACB"),
            paper("#2B4ACB", "#D9480F"),
            paper("#1F7A4D", "#C98A0B"),
            paper("#7B3F72", "#1F7A4D"),
            paper("#A33B2B", "#1F7A4D"),
            paper("#0F7C80", "#D9480F"),
            paper("#C98A0B", "#2B4ACB"),
            paper("#22336B", "#D9480F"),
            paper("#D9480F", "#1B1A17"),
        ],
    },
    Theme {
        id: "neon",
        name: "Neon",
        description: "Black, with every day of your year as a point of light",
        style: Style::Neon,
        display: Face::new(Font::GroteskBold).tracking(-0.04),
        body: Face::new(Font::GroteskMedium),
        label: Face::new(Font::GroteskMedium),
        mono: Face::new(Font::MonoRegular),
        display_scale: 1.0,
        palettes: &[
            neon("#C8FF2E", "#FF4FA3"),
            neon("#FF4FA3", "#33E1FF"),
            neon("#3DFFB5", "#C8FF2E"),
            neon("#A98BFF", "#FF4FA3"),
            neon("#FF8A3D", "#33E1FF"),
            neon("#33E1FF", "#FF8A3D"),
            neon("#FFE45C", "#A98BFF"),
            neon("#FF6B6B", "#FFE45C"),
            neon("#C8FF2E", "#A98BFF"),
        ],
    },
    Theme {
        id: "terminal",
        name: "Terminal",
        description: "Phosphor glow on a black CRT",
        style: Style::Terminal,
        display: Face::new(Font::MonoBold).tracking(-0.03),
        body: Face::new(Font::MonoRegular),
        label: Face::new(Font::MonoBold).tracking(0.02),
        mono: Face::new(Font::MonoRegular),
        display_scale: 0.92,
        palettes: &[
            term("#48FF7B", "#3E7A52", "#FFB224"),
            term("#FFB224", "#8A6A2E", "#48FF7B"),
            term("#48FF7B", "#3E7A52", "#3FE6FF"),
            term("#3FE6FF", "#2E6E7A", "#FF5CE1"),
            term("#FF5CE1", "#7A3570", "#48FF7B"),
            term("#FFB224", "#8A6A2E", "#3FE6FF"),
            term("#3FE6FF", "#2E6E7A", "#FFB224"),
            term("#48FF7B", "#3E7A52", "#FF5CE1"),
            term("#FFB224", "#8A6A2E", "#48FF7B"),
        ],
    },
];

/// Card geometry shared by all slides.
pub const W: f32 = 1080.0;
pub const H: f32 = 1920.0;
pub const MARGIN: f32 = 96.0;
pub const CONTENT_W: f32 = W - 2.0 * MARGIN;

/// Paint the background for a card of `w × h`. `days` holds the commits
/// per day of the period; the neon theme draws them.
pub fn background(svg: &mut Svg, theme: &Theme, p: Palette, days: &[u32]) {
    let (w, h) = (svg.width, svg.height);
    svg.rect(0.0, 0.0, w, h, 0.0, p.bg, 1.0);
    match theme.style {
        Style::Neon => day_field(svg, p, days),
        Style::Paper => {
            grain(svg, 0.10);
            svg.stroke_rect(36.0, 36.0, w - 72.0, h - 72.0, 0.0, p.fg, 2.0, 0.85);
            svg.stroke_rect(46.0, 46.0, w - 92.0, h - 92.0, 0.0, p.fg, 1.0, 0.5);
        }
        Style::Terminal => {
            let glow = svg.id("crt");
            let vig = svg.id("vig");
            let lines = svg.id("scan");
            svg.def(format!(
                r##"<radialGradient id="{glow}" cx="0.5" cy="0.45" r="0.6"><stop offset="0" stop-color="{a}" stop-opacity="0.10"/><stop offset="1" stop-color="{a}" stop-opacity="0"/></radialGradient>
<radialGradient id="{vig}" cx="0.5" cy="0.5" r="0.75"><stop offset="0.6" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity="0.75"/></radialGradient>
<pattern id="{lines}" width="6" height="6" patternUnits="userSpaceOnUse"><rect width="6" height="2" fill="#000" fill-opacity="0.55"/></pattern>"##,
                a = p.accent
            ));
            svg.push(format!(r#"<rect width="{w}" height="{h}" fill="url(#{glow})"/>"#));
            svg.push(format!(r#"<rect width="{w}" height="{h}" fill="url(#{lines})"/>"#));
            svg.push(format!(r#"<rect width="{w}" height="{h}" fill="url(#{vig})"/>"#));
        }
        Style::Poster => {
            // A giant outlined word bleeding off the edge.
            let size = h * 0.42;
            svg.push(format!(
                r#"<text x="{x:.0}" y="{y:.0}" {attrs} font-size="{size:.0}" fill="none" stroke="{c}" stroke-width="3" stroke-opacity="0.13" transform="rotate(-90 {x:.0} {y:.0})">DEV</text>"#,
                x = w + size * 0.18,
                y = h * 0.98,
                attrs = Font::Anton.svg_attrs(),
                c = p.fg
            ));
            grain(svg, 0.09);
        }
    }
}

/// Every day of the period as one dot, the first top left, the last bottom right.
/// Busy days are bigger and lit in the accent color. The field is dimmed
/// behind the content so text stays readable, and shows at the edges.
fn day_field(svg: &mut Svg, p: Palette, days: &[u32]) {
    let (w, h) = (svg.width, svg.height);
    let n = days.len().max(1);
    // Square cells: pick the column count from the card's aspect ratio.
    let cols = ((n as f32 * w / h).sqrt().ceil() as usize).max(1);
    let rows = n.div_ceil(cols);
    let (pitch_x, pitch_y) = (w / cols as f32, h / rows as f32);
    let max = days.iter().copied().max().unwrap_or(0).max(1) as f32;
    let reach = pitch_x.min(pitch_y) * 0.10;
    let mut dots = String::new();
    for (i, &count) in days.iter().enumerate() {
        let cx = (i % cols) as f32 * pitch_x + pitch_x / 2.0;
        let cy = (i / cols) as f32 * pitch_y + pitch_y / 2.0;
        let (r, fill, opacity) = if count == 0 {
            (1.8, p.fg, 0.10)
        } else {
            let level = (count as f32 / max).sqrt();
            (2.5 + reach * level, p.accent, 0.30 + 0.45 * level)
        };
        dots.push_str(&format!(
            r#"<circle cx="{cx:.1}" cy="{cy:.1}" r="{r:.1}" fill="{fill}" fill-opacity="{opacity:.2}"/>"#
        ));
    }
    svg.push(dots);
    let veil = svg.id("veil");
    svg.def(format!(
        r#"<linearGradient id="{veil}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{bg}" stop-opacity="0.35"/><stop offset="0.16" stop-color="{bg}" stop-opacity="0.85"/><stop offset="0.86" stop-color="{bg}" stop-opacity="0.85"/><stop offset="1" stop-color="{bg}" stop-opacity="0.45"/></linearGradient>"#,
        bg = p.bg
    ));
    svg.push(format!(r#"<rect width="{w}" height="{h}" fill="url(#{veil})"/>"#));
}

/// Film grain. The noise is computed once on a small seamless tile and
/// repeated, which is about 30× faster than filtering the whole card.
fn grain(svg: &mut Svg, opacity: f32) {
    const TILE: u32 = 128;
    let filter = svg.id("grain");
    let tile = svg.id("grainTile");
    svg.def(format!(
        r#"<filter id="{filter}" x="0" y="0" width="{TILE}" height="{TILE}" filterUnits="userSpaceOnUse"><feTurbulence type="fractalNoise" baseFrequency="0.85" numOctaves="2" seed="7" stitchTiles="stitch"/><feColorMatrix type="saturate" values="0"/></filter>
<pattern id="{tile}" width="{TILE}" height="{TILE}" patternUnits="userSpaceOnUse"><rect width="{TILE}" height="{TILE}" filter="url(#{filter})"/></pattern>"#
    ));
    svg.push(format!(
        r#"<rect width="{}" height="{}" fill="url(#{tile})" fill-opacity="{opacity}"/>"#,
        svg.width, svg.height
    ));
}

pub struct Frame<'a> {
    pub period: Period,
    pub index: usize,
    pub total: usize,
    pub title: &'a str,
    /// Footer text, such as "made with gitreel".
    pub footer: Option<&'a str>,
}

/// Header and footer. Kept inside the story safe area where possible.
pub fn frame(svg: &mut Svg, theme: &Theme, p: Palette, f: &Frame) {
    let (w, h) = (svg.width, svg.height);
    let small = theme.label;
    // A card made on its own (versus, team) has no place in a story to show.
    let counter = if f.total > 1 { format!("{:02} / {:02}", f.index + 1, f.total) } else { String::new() };
    match theme.style {
        Style::Neon => {
            // Story progress bars.
            let gap = 10.0;
            let seg = (w - 2.0 * MARGIN - gap * (f.total as f32 - 1.0)) / f.total as f32;
            for i in 0..f.total {
                let x = MARGIN + i as f32 * (seg + gap);
                let (fill, op) = if i <= f.index { (p.fg, 0.9) } else { (p.fg, 0.2) };
                svg.rect(x, 92.0, seg, 6.0, 3.0, fill, op);
            }
            svg.circle(MARGIN + 9.0, 171.0, 9.0, p.accent, 1.0);
            svg.text(MARGIN + 32.0, 182.0, small, 28.0, p.fg, Anchor::Start, &format!("gitreel {}", f.period.short()));
            svg.text(w - MARGIN, 182.0, small, 28.0, p.muted, Anchor::End, &counter);
            if let Some(footer) = f.footer {
                svg.text(w / 2.0, h - 110.0, small, 24.0, p.muted, Anchor::Middle, footer);
            }
        }
        Style::Paper => {
            let serif = Face::new(Font::SerifRegular);
            svg.text(w / 2.0, 168.0, serif.tracking(0.02), 64.0, p.fg, Anchor::Middle, "The Git Reel");
            svg.line(MARGIN, 200.0, w - MARGIN, 200.0, p.fg, 3.0, 1.0);
            svg.line(MARGIN, 210.0, w - MARGIN, 210.0, p.fg, 1.0, 1.0);
            svg.text(MARGIN, 246.0, small, 22.0, p.muted, Anchor::Start, &format!("Vol. {}", f.period.short()));
            svg.text(w / 2.0, 246.0, small, 22.0, p.muted, Anchor::Middle, f.title);
            svg.text(w - MARGIN, 246.0, small, 22.0, p.muted, Anchor::End, &format!("No. {:02}", f.index + 1));
            svg.line(MARGIN, h - 168.0, w - MARGIN, h - 168.0, p.fg, 1.0, 1.0);
            if let Some(footer) = f.footer {
                svg.text(w / 2.0, h - 122.0, small, 22.0, p.muted, Anchor::Middle, footer);
            }
        }
        Style::Terminal => {
            svg.rect(MARGIN - 24.0, 120.0, w - 2.0 * MARGIN + 48.0, 72.0, 14.0, p.surface, 1.0);
            for (i, c) in ["#FF5F57", "#FEBC2E", "#28C840"].iter().enumerate() {
                svg.circle(MARGIN + 6.0 + i as f32 * 34.0, 156.0, 10.0, c, 0.9);
            }
            svg.text(
                w / 2.0,
                166.0,
                theme.mono,
                26.0,
                p.muted,
                Anchor::Middle,
                &format!("~/gitreel {}", f.period.flag()),
            );
            svg.text(
                w - MARGIN,
                166.0,
                theme.mono,
                26.0,
                p.muted,
                Anchor::End,
                &if f.total > 1 { format!("{}/{}", f.index + 1, f.total) } else { String::new() },
            );
            if let Some(footer) = f.footer {
                let x = MARGIN;
                let y = h - 120.0;
                let used = svg.text(x, y, theme.mono, 28.0, p.muted, Anchor::Start, &format!("$ {footer} "));
                svg.rect(x + used, y - 26.0, 16.0, 32.0, 0.0, p.accent, 0.9);
            }
        }
        Style::Poster => {
            let anton = Face::new(Font::Anton).upper();
            svg.text(MARGIN, 190.0, anton, 56.0, p.fg, Anchor::Start, "Gitreel");
            svg.text(w - MARGIN, 190.0, anton, 56.0, p.fg, Anchor::End, &f.period.short());
            svg.rect(MARGIN, 222.0, w - 2.0 * MARGIN, 10.0, 0.0, p.fg, 1.0);
            svg.text(MARGIN, 276.0, small, 24.0, p.fg, Anchor::Start, f.title);
            svg.text(w - MARGIN, 276.0, small, 24.0, p.fg, Anchor::End, &counter);
            if let Some(footer) = f.footer {
                svg.rect(0.0, h - 170.0, w, 64.0, 0.0, p.fg, 1.0);
                let tick = format!("{footer}  /  ").repeat(4);
                svg.text(-20.0, h - 126.0, small, 26.0, p.bg, Anchor::Start, &tick);
            }
        }
    }
}

/// `<title>` for accessibility and file browsers.
pub fn title(svg: &mut Svg, text: &str) {
    svg.push(format!("<title>{}</title>", esc(text)));
}
