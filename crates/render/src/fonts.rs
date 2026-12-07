//! Embedded fonts and text measurement.
//!
//! Cards render only with these fonts, never system fonts, so the output is
//! identical on every machine. Widths come from the same font files resvg
//! draws with, which lets the layout fit long words and wrap sentences.

use std::sync::{Arc, LazyLock};

use skrifa::instance::{LocationRef, Size};
use skrifa::{FontRef, MetadataProvider};

/// All fonts are licensed under the SIL Open Font License; see `assets/fonts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Font {
    GroteskMedium,
    GroteskBold,
    MonoRegular,
    MonoBold,
    SerifRegular,
    SerifItalic,
    Anton,
}

impl Font {
    const ALL: [Font; 7] = [
        Font::GroteskMedium,
        Font::GroteskBold,
        Font::MonoRegular,
        Font::MonoBold,
        Font::SerifRegular,
        Font::SerifItalic,
        Font::Anton,
    ];

    fn data(self) -> &'static [u8] {
        match self {
            Font::GroteskMedium => include_bytes!("../assets/fonts/SpaceGrotesk-Medium.ttf"),
            Font::GroteskBold => include_bytes!("../assets/fonts/SpaceGrotesk-Bold.ttf"),
            Font::MonoRegular => include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"),
            Font::MonoBold => include_bytes!("../assets/fonts/JetBrainsMono-Bold.ttf"),
            Font::SerifRegular => include_bytes!("../assets/fonts/InstrumentSerif-Regular.ttf"),
            Font::SerifItalic => include_bytes!("../assets/fonts/InstrumentSerif-Italic.ttf"),
            Font::Anton => include_bytes!("../assets/fonts/Anton-Regular.ttf"),
        }
    }

    pub fn family(self) -> &'static str {
        match self {
            Font::GroteskMedium | Font::GroteskBold => "Space Grotesk",
            Font::MonoRegular | Font::MonoBold => "JetBrains Mono",
            Font::SerifRegular | Font::SerifItalic => "Instrument Serif",
            Font::Anton => "Anton",
        }
    }

    pub fn weight(self) -> u16 {
        match self {
            Font::GroteskMedium => 500,
            Font::GroteskBold | Font::MonoBold => 700,
            Font::MonoRegular | Font::SerifRegular | Font::SerifItalic | Font::Anton => 400,
        }
    }

    pub fn italic(self) -> bool {
        self == Font::SerifItalic
    }

    /// SVG attributes that select this font.
    pub fn svg_attrs(self) -> String {
        format!(
            r#"font-family="{}" font-weight="{}"{}"#,
            self.family(),
            self.weight(),
            if self.italic() { r#" font-style="italic""# } else { "" }
        )
    }

    fn font_ref(self) -> FontRef<'static> {
        FontRef::new(self.data()).expect("embedded font is valid")
    }

    /// Height of capital letters at `size`, in pixels.
    pub fn cap_height(self, size: f32) -> f32 {
        self.font_ref().metrics(Size::new(size), LocationRef::default()).cap_height.unwrap_or(size * 0.7)
    }

    /// True if the font can draw this character.
    pub fn has_glyph(self, c: char) -> bool {
        c.is_whitespace() || self.font_ref().charmap().map(c).is_some()
    }

    /// Width in pixels of `text` at `size`, including letter spacing in px.
    pub fn measure(self, text: &str, size: f32, letter_spacing: f32) -> f32 {
        let font = self.font_ref();
        let charmap = font.charmap();
        let metrics = font.glyph_metrics(Size::new(size), LocationRef::default());
        let fallback = size * 0.5;
        let mut width = 0.0;
        let mut count = 0usize;
        for c in text.chars() {
            width += charmap.map(c).and_then(|g| metrics.advance_width(g)).unwrap_or(fallback);
            count += 1;
        }
        width + letter_spacing * count.saturating_sub(1) as f32
    }
}

/// Font database for resvg with only the embedded fonts loaded.
pub fn database() -> Arc<resvg::usvg::fontdb::Database> {
    static DB: LazyLock<Arc<resvg::usvg::fontdb::Database>> = LazyLock::new(|| {
        let mut db = resvg::usvg::fontdb::Database::new();
        for f in Font::ALL {
            db.load_font_data(f.data().to_vec());
        }
        db.set_sans_serif_family("Space Grotesk");
        db.set_monospace_family("JetBrains Mono");
        db.set_serif_family("Instrument Serif");
        Arc::new(db)
    });
    DB.clone()
}

/// Drop characters the font cannot draw (emoji, CJK in a Latin font) and tidy spaces.
pub fn sanitize(font: Font, text: &str) -> String {
    let kept: String = text.chars().filter(|&c| font.has_glyph(c) && !c.is_control()).collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Largest size in `[min, max]` at which `text` fits in `width`.
pub fn fit(font: Font, text: &str, width: f32, max: f32, min: f32, tracking_em: f32) -> f32 {
    let at_max = font.measure(text, max, tracking_em * max);
    if at_max <= width {
        return max;
    }
    // Width scales linearly with size, so one division gets the answer.
    (max * width / at_max * 0.985).max(min)
}

/// Greedy word wrap. Words longer than the line are cut with an ellipsis.
pub fn wrap(font: Font, text: &str, size: f32, width: f32, tracking: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if font.measure(&candidate, size, tracking) <= width {
            line = candidate;
        } else {
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            line = if font.measure(word, size, tracking) <= width {
                word.to_string()
            } else {
                truncate(font, word, size, width, tracking)
            };
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// Wrap, then cap at `max_lines`, ending the last line with an ellipsis if cut.
pub fn wrap_lines(font: Font, text: &str, size: f32, width: f32, tracking: f32, max_lines: usize) -> Vec<String> {
    let mut lines = wrap(font, text, size, width, tracking);
    if lines.len() > max_lines {
        lines.truncate(max_lines);
        if let Some(last) = lines.last_mut() {
            *last = truncate(font, &format!("{last}…"), size, width, tracking);
            if !last.ends_with('…') {
                last.push('…');
            }
        }
    }
    lines
}

/// Cut `text` so it fits `width`, adding an ellipsis when something was cut.
pub fn truncate(font: Font, text: &str, size: f32, width: f32, tracking: f32) -> String {
    if font.measure(text, size, tracking) <= width {
        return text.to_string();
    }
    let mut out: String = text.chars().collect();
    while !out.is_empty() && font.measure(&format!("{out}…"), size, tracking) > width {
        out.pop();
    }
    format!("{}…", out.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_and_fits() {
        let w = Font::GroteskBold.measure("hello", 100.0, 0.0);
        assert!(w > 150.0 && w < 400.0, "{w}");
        let size = fit(Font::GroteskBold, "a-very-long-repository-name", 800.0, 300.0, 40.0, 0.0);
        assert!(Font::GroteskBold.measure("a-very-long-repository-name", size, 0.0) <= 800.0);
    }

    #[test]
    fn wraps_and_truncates() {
        let lines = wrap_lines(Font::GroteskMedium, "one two three four five six seven", 60.0, 300.0, 0.0, 2);
        assert_eq!(lines.len(), 2);
        assert!(lines[1].ends_with('…'));
    }

    #[test]
    fn sanitizes_unknown_glyphs() {
        assert_eq!(sanitize(Font::MonoRegular, "🐛 fix   bug"), "fix bug");
    }
}

#[cfg(test)]
mod coverage {
    use super::*;

    /// Characters the layouts use. A missing one would silently vanish.
    #[test]
    fn layout_characters_exist() {
        for font in Font::ALL {
            let missing: String = "“”–—·…×•’0123456789%+".chars().filter(|&c| !font.has_glyph(c)).collect();
            assert!(missing.is_empty(), "{font:?} lacks {missing}");
        }
    }
}
