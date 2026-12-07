//! A tiny SVG string builder. Every card is plain SVG first, PNG second.

use std::fmt::Write as _;

use crate::fonts::{self, Font};

/// Escape text for XML content and attribute values.
pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

/// How a text role looks: font, case and tracking (in em).
#[derive(Debug, Clone, Copy)]
pub struct Face {
    pub font: Font,
    pub upper: bool,
    pub tracking: f32,
}

impl Face {
    pub const fn new(font: Font) -> Self {
        Self { font, upper: false, tracking: 0.0 }
    }
    pub const fn upper(mut self) -> Self {
        self.upper = true;
        self
    }
    pub const fn tracking(mut self, em: f32) -> Self {
        self.tracking = em;
        self
    }

    /// Apply case and drop characters the font cannot draw.
    pub fn prepare(&self, text: &str) -> String {
        let t = fonts::sanitize(self.font, text);
        if self.upper { t.to_uppercase() } else { t }
    }

    pub fn measure(&self, text: &str, size: f32) -> f32 {
        self.font.measure(&self.prepare(text), size, self.tracking * size)
    }

    /// Largest size that fits `width`, between `min` and `max`.
    pub fn fit(&self, text: &str, width: f32, max: f32, min: f32) -> f32 {
        fonts::fit(self.font, &self.prepare(text), width, max, min, self.tracking)
    }

    /// Cap the size so capitals drawn at `baseline` stay below `floor`.
    pub fn below(&self, size: f32, baseline: f32, floor: f32) -> f32 {
        let ratio = self.font.cap_height(100.0) / 100.0;
        size.min(((baseline - floor) / ratio).max(1.0))
    }

    pub fn wrap(&self, text: &str, size: f32, width: f32, max_lines: usize) -> Vec<String> {
        fonts::wrap_lines(self.font, &self.prepare(text), size, width, self.tracking * size, max_lines)
    }

    pub fn truncate(&self, text: &str, size: f32, width: f32) -> String {
        fonts::truncate(self.font, &self.prepare(text), size, width, self.tracking * size)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    Start,
    Middle,
    End,
}

impl Anchor {
    fn attr(self) -> &'static str {
        match self {
            Anchor::Start => "start",
            Anchor::Middle => "middle",
            Anchor::End => "end",
        }
    }
}

pub struct Svg {
    pub width: f32,
    pub height: f32,
    defs: String,
    body: String,
    ids: usize,
}

impl Svg {
    pub fn new(width: f32, height: f32) -> Self {
        Self { width, height, defs: String::new(), body: String::new(), ids: 0 }
    }

    pub fn id(&mut self, prefix: &str) -> String {
        self.ids += 1;
        format!("{prefix}{}", self.ids)
    }

    pub fn def(&mut self, s: impl AsRef<str>) {
        self.defs.push_str(s.as_ref());
        self.defs.push('\n');
    }

    pub fn push(&mut self, s: impl AsRef<str>) {
        self.body.push_str(s.as_ref());
        self.body.push('\n');
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, rx: f32, fill: &str, opacity: f32) {
        self.push(format!(
            r#"<rect x="{x:.1}" y="{y:.1}" width="{:.1}" height="{:.1}" rx="{rx:.1}" fill="{fill}" fill-opacity="{opacity:.3}"/>"#,
            w.max(0.0),
            h.max(0.0)
        ));
    }

    pub fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32, rx: f32, stroke: &str, width: f32, opacity: f32) {
        self.push(format!(
            r#"<rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" rx="{rx:.1}" fill="none" stroke="{stroke}" stroke-width="{width:.1}" stroke-opacity="{opacity:.3}"/>"#
        ));
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, fill: &str, opacity: f32) {
        self.push(format!(
            r#"<circle cx="{cx:.1}" cy="{cy:.1}" r="{r:.1}" fill="{fill}" fill-opacity="{opacity:.3}"/>"#
        ));
    }

    pub fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, stroke: &str, width: f32, opacity: f32) {
        self.push(format!(
            r#"<line x1="{x1:.1}" y1="{y1:.1}" x2="{x2:.1}" y2="{y2:.1}" stroke="{stroke}" stroke-width="{width:.1}" stroke-opacity="{opacity:.3}" stroke-linecap="round"/>"#
        ));
    }

    /// Draw one line of text. `y` is the baseline. Returns the drawn width.
    pub fn text(&mut self, x: f32, y: f32, face: Face, size: f32, fill: &str, anchor: Anchor, content: &str) -> f32 {
        self.text_with(x, y, face, size, fill, anchor, content, "")
    }

    /// Like [`Svg::text`] with extra raw attributes (opacity, filter, …).
    pub fn text_with(
        &mut self,
        x: f32,
        y: f32,
        face: Face,
        size: f32,
        fill: &str,
        anchor: Anchor,
        content: &str,
        extra: &str,
    ) -> f32 {
        let text = face.prepare(content);
        if text.is_empty() {
            return 0.0;
        }
        let spacing = face.tracking * size;
        let mut s = String::new();
        let _ = write!(
            s,
            r#"<text x="{x:.1}" y="{y:.1}" {} font-size="{size:.1}" fill="{fill}" text-anchor="{}""#,
            face.font.svg_attrs(),
            anchor.attr()
        );
        if spacing.abs() > 0.01 {
            let _ = write!(s, r#" letter-spacing="{spacing:.2}""#);
        }
        if !extra.is_empty() {
            s.push(' ');
            s.push_str(extra);
        }
        let _ = write!(s, ">{}</text>", esc(&text));
        self.push(s);
        face.font.measure(&text, size, spacing)
    }

    pub fn finish(self) -> String {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">
<defs>
{defs}</defs>
{body}</svg>
"#,
            w = self.width,
            h = self.height,
            defs = self.defs,
            body = self.body
        )
    }
}
