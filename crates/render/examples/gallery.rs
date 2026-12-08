//! Render the demo year in every theme: `cargo run -p gitreel-render --example gallery -- <out-dir> [theme]`
//!
//! Also writes `demo.gif`, the README's animated story: each slide in another theme.

use gitreel_core::{Date, SlideKind, demo, metrics, slides};
use gitreel_render::{RenderOptions, SummaryShape, Theme};

fn main() {
    let mut args = std::env::args().skip(1);
    let out = std::path::PathBuf::from(args.next().unwrap_or_else(|| "gallery".into()));
    let only = args.next();
    std::fs::create_dir_all(&out).expect("create output dir");
    let w = metrics::compute(&demo::sample_scan(2026), Date::new(2026, 12, 31));
    let kinds = slides::available(&w);
    for theme in Theme::all().iter().filter(|t| only.as_deref().is_none_or(|o| o == t.id)) {
        let opts = RenderOptions { handle: Some("@demodev"), ..RenderOptions::new(theme) };
        for (i, kind) in kinds.iter().enumerate() {
            let svg = gitreel_render::slide_svg(&w, *kind, i, kinds.len(), opts);
            let png = gitreel_render::png(&svg).expect("render");
            std::fs::write(out.join(format!("{}-{:02}-{}.png", theme.id, i + 1, kind.id())), png).unwrap();
        }
        for (shape, name) in [(SummaryShape::Portrait, "summary"), (SummaryShape::Wide, "summary-wide")] {
            let svg = gitreel_render::summary_svg(&w, shape, opts);
            std::fs::write(out.join(format!("{}-{name}.png", theme.id)), gitreel_render::png(&svg).unwrap()).unwrap();
        }
    }

    if only.is_none() {
        let story = [
            (SlideKind::Commits, "poster"),
            (SlideKind::Heatmap, "neon"),
            (SlideKind::Words, "paper"),
            (SlideKind::Habits, "terminal"),
            (SlideKind::Languages, "poster"),
            (SlideKind::Archetype, "neon"),
        ];
        let svgs: Vec<String> = story
            .iter()
            .enumerate()
            .map(|(i, (kind, theme))| {
                let opts =
                    RenderOptions { handle: Some("@demodev"), ..RenderOptions::new(Theme::by_id(theme).unwrap()) };
                gitreel_render::slide_svg(&w, *kind, i, story.len(), opts)
            })
            .collect();
        std::fs::write(out.join("demo.gif"), gitreel_render::story_gif(&svgs).unwrap()).unwrap();
    }
}
