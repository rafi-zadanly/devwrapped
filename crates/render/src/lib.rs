//! Turn a [`Wrapped`] into story cards: SVG first, PNG through resvg.
//!
//! No browser, no system fonts, no network. The same input always renders
//! the same pixels.

// Drawing primitives take coordinates, sizes and colors; grouping them into
// structs would only rename the arguments.
#![allow(clippy::too_many_arguments)]

mod fonts;
mod icons;
mod mp4;
mod slides;
mod summary;
mod svg;
pub mod theme;
mod video;

use gitreel_core::SlideKind;
use gitreel_core::model::Wrapped;
use gitreel_core::period::Span;
use gitreel_core::team::TeamYear;
use gitreel_core::versus::Stats;
use resvg::{tiny_skia, usvg};

pub use theme::Theme;
pub use video::story_mp4;

/// Story card size (9:16).
pub const SLIDE_SIZE: (u32, u32) = (1080, 1920);
/// Combined summary size (4:5).
pub const SUMMARY_SIZE: (u32, u32) = (summary::PORTRAIT.0 as u32, summary::PORTRAIT.1 as u32);
/// Wide summary size (1.91:1), the link-preview shape.
pub const WIDE_SUMMARY_SIZE: (u32, u32) = (summary::WIDE.0 as u32, summary::WIDE.1 as u32);
/// README badge size (3:1).
pub const BADGE_SIZE: (u32, u32) = (summary::BADGE.0 as u32, summary::BADGE.1 as u32);

/// Animated story size: half a story card, small enough for chat apps.
pub const GIF_SIZE: (u32, u32) = (SLIDE_SIZE.0 / 2, SLIDE_SIZE.1 / 2);
/// How long each slide stays up in the animated story, in hundredths of a second.
const GIF_FRAME_DELAY: u16 = 250;

pub use summary::Shape as SummaryShape;

#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("invalid SVG: {0}")]
    Svg(#[from] usvg::Error),
    #[error("could not allocate a {0}×{1} image")]
    Pixmap(u32, u32),
    #[error("could not encode PNG: {0}")]
    Png(String),
    #[error("could not encode GIF: {0}")]
    Gif(#[from] gif::EncodingError),
    #[error("could not encode video: {0}")]
    Video(String),
}

#[derive(Clone, Copy)]
pub struct RenderOptions<'a> {
    pub theme: &'a Theme,
    /// Show the small "made with gitreel" line.
    pub tagline: bool,
    /// A social handle such as `@ada`, shown in the footer.
    pub handle: Option<&'a str>,
}

impl<'a> RenderOptions<'a> {
    /// Defaults: tagline on, no handle.
    pub fn new(theme: &'a Theme) -> Self {
        Self { theme, tagline: true, handle: None }
    }

    /// The footer line, if anything should be shown there.
    fn footer(&self) -> Option<String> {
        match (self.handle, self.tagline) {
            (Some(h), true) => Some(format!("{h}  ·  made with gitreel")),
            (Some(h), false) => Some(h.to_string()),
            (None, true) => Some("made with gitreel".into()),
            (None, false) => None,
        }
    }
}

/// Render one story slide as SVG. `index` and `total` drive the progress marks.
pub fn slide_svg(w: &Wrapped, kind: SlideKind, index: usize, total: usize, opts: RenderOptions) -> String {
    // Colors follow the slide, not its position, so a slide looks the same
    // whichever others are picked.
    let color_slot = SlideKind::ALL.iter().position(|k| *k == kind).unwrap_or(index);
    let title = match (kind, w.period.span) {
        (SlideKind::Commits, Span::Quarter) => "Quarter in commits",
        (SlideKind::Commits, Span::Month) => "Month in commits",
        _ => kind.title(),
    };
    card(w, title, color_slot, (index, total), opts, |ctx| slides::render(ctx, kind))
}

/// A 1080×1920 card comparing two years. `me` gives the background.
pub fn versus_svg(me: &Wrapped, left: &Stats, right: &Stats, opts: RenderOptions) -> String {
    card(me, "Versus", 1, (0, 1), opts, |ctx| slides::versus(ctx, left, right))
}

/// A 1080×1920 card for everyone in the scanned repos.
pub fn team_svg(team: &TeamYear, opts: RenderOptions) -> String {
    card(&team.wrapped, "Team", 4, (0, 1), opts, |ctx| slides::team(ctx, team))
}

/// A small card for a GitHub profile README.
pub fn badge_svg(w: &Wrapped, opts: RenderOptions) -> String {
    summary::render(w, opts.theme, opts.footer().as_deref(), SummaryShape::Badge)
}

fn card(
    w: &Wrapped,
    title: &str,
    color_slot: usize,
    (index, total): (usize, usize),
    opts: RenderOptions,
    draw: impl FnOnce(&mut slides::Ctx),
) -> String {
    let p = opts.theme.palette(color_slot);
    let mut canvas = svg::Svg::new(theme::W, theme::H);
    theme::title(&mut canvas, &format!("gitreel {} — {title}", w.period.label()));
    theme::background(&mut canvas, opts.theme, p, &w.calendar.days);
    theme::frame(
        &mut canvas,
        opts.theme,
        p,
        &theme::Frame { period: w.period, index, total, title, footer: opts.footer().as_deref() },
    );
    let mut ctx = slides::Ctx { svg: canvas, floor: 0.0, t: opts.theme, p, w };
    draw(&mut ctx);
    ctx.svg.finish()
}

/// Render the one-image recap as SVG.
pub fn summary_svg(w: &Wrapped, shape: SummaryShape, opts: RenderOptions) -> String {
    summary::render(w, opts.theme, opts.footer().as_deref(), shape)
}

fn parse(svg: &str) -> Result<usvg::Tree, RenderError> {
    let options =
        usvg::Options { fontdb: fonts::database(), font_family: "Space Grotesk".into(), ..Default::default() };
    Ok(usvg::Tree::from_str(svg, &options)?)
}

fn rasterize(svg: &str, scale: f32) -> Result<tiny_skia::Pixmap, RenderError> {
    let tree = parse(svg)?;
    let size = tree.size().to_int_size().scale_by(scale).ok_or(RenderError::Pixmap(0, 0))?;
    let mut pixmap =
        tiny_skia::Pixmap::new(size.width(), size.height()).ok_or(RenderError::Pixmap(size.width(), size.height()))?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    Ok(pixmap)
}

/// Rasterize SVG to PNG bytes at its own size.
pub fn png(svg: &str) -> Result<Vec<u8>, RenderError> {
    rasterize(svg, 1.0)?.encode_png().map_err(|e| RenderError::Png(e.to_string()))
}

/// An animated GIF that plays the slides in order and loops, at [`GIF_SIZE`].
pub fn story_gif(slides: &[String]) -> Result<Vec<u8>, RenderError> {
    let (width, height) = (GIF_SIZE.0 as u16, GIF_SIZE.1 as u16);
    let scale = f32::from(width) / SLIDE_SIZE.0 as f32;
    let mut out = Vec::new();
    {
        let mut encoder = gif::Encoder::new(&mut out, width, height, &[])?;
        encoder.set_repeat(gif::Repeat::Infinite)?;
        for svg in slides {
            // Cards are fully opaque, so premultiplied pixels equal plain RGBA.
            let mut rgba = rasterize(svg, scale)?.take();
            let mut frame = gif::Frame::from_rgba_speed(width, height, &mut rgba, 10);
            frame.delay = GIF_FRAME_DELAY;
            encoder.write_frame(&frame)?;
        }
    }
    Ok(out)
}

/// SVG with all text turned into outlines, so it looks right without our fonts installed.
pub fn portable_svg(svg: &str) -> Result<String, RenderError> {
    let tree = parse(svg)?;
    Ok(tree.to_string(&usvg::WriteOptions::default()))
}
