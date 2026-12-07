//! Every theme renders every slide to a valid PNG, for normal, redacted and edge-case data.

use devwrapped_core::model::{CommitRecord, Identity, RepoInfo, ScanResult};
use devwrapped_core::{Date, SlideKind, demo, metrics, privacy, slides};
use devwrapped_render::{RenderOptions, SLIDE_SIZE, SUMMARY_SIZE, SummaryShape, Theme, WIDE_SUMMARY_SIZE};

fn png_size(png: &[u8]) -> (u32, u32) {
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    let w = u32::from_be_bytes(png[16..20].try_into().unwrap());
    let h = u32::from_be_bytes(png[20..24].try_into().unwrap());
    (w, h)
}

fn render_all(w: &devwrapped_core::Wrapped) {
    let kinds = slides::available(w);
    for theme in Theme::all() {
        let opts = RenderOptions { handle: Some("@a-very-long-handle-for-a-footer"), ..RenderOptions::new(theme) };
        for (i, kind) in kinds.iter().enumerate() {
            let svg = devwrapped_render::slide_svg(w, *kind, i, kinds.len(), opts);
            let png = devwrapped_render::png(&svg).unwrap_or_else(|e| panic!("{} {:?}: {e}", theme.id, kind));
            assert_eq!(png_size(&png), SLIDE_SIZE);
        }
        for (shape, size) in [(SummaryShape::Portrait, SUMMARY_SIZE), (SummaryShape::Wide, WIDE_SUMMARY_SIZE)] {
            let png = devwrapped_render::png(&devwrapped_render::summary_svg(w, shape, opts)).unwrap();
            assert_eq!(png_size(&png), size);
        }
    }
}

#[test]
fn renders_demo_and_redacted() {
    let mut w = metrics::compute(&demo::sample_scan(2026), Date::new(2026, 12, 31));
    assert_eq!(slides::available(&w).len(), SlideKind::ALL.len());
    render_all(&w);
    privacy::redact(&mut w);
    render_all(&w);
}

#[test]
fn renders_edge_cases() {
    // Ten commits to the same deeply nested file, so the hot-file panel shows a long path.
    let record = |i: i64| {
        let feb_28 = Date::new(2026, 2, 28).days_since_epoch() * 86_400;
        let subject = "🐛🔥 WHY WHY WHY!!! 日本語 <script>&amp; and a very long tail that never ends";
        let mut c = CommitRecord::new(format!("c{i}"), 0, feb_28 + 3 * 3600 + i * 60, 0, subject);
        c.co_authors = vec!["Bartholomew Maximilian Featherstonehaugh-Worthington".into()];
        c.lines_added = 98_765;
        c.lines_deleted = 12;
        c.files = vec!["packages/some-very-long-package-name/src/components/deeply/nested/Thing.tsx".into()];
        c
    };
    let scan = ScanResult {
        year: 2026,
        repos: vec![RepoInfo {
            name: "an-extremely-long-repository-name-that-keeps-going-and-going".into(),
            path: "x".into(),
            shallow: false,
        }],
        commits: (0..10).map(record).collect(),
        identity: Identity::default(),
        ..Default::default()
    };
    let w = metrics::compute(&scan, Date::new(2026, 3, 1));
    render_all(&w);
}

#[test]
fn story_gif_loops_through_slides() {
    let w = metrics::compute(&demo::sample_scan(2026), Date::new(2026, 12, 31));
    let theme = Theme::by_id("neon").unwrap();
    let svgs: Vec<String> = [SlideKind::Commits, SlideKind::Archetype]
        .iter()
        .enumerate()
        .map(|(i, k)| devwrapped_render::slide_svg(&w, *k, i, 2, RenderOptions::new(theme)))
        .collect();
    let gif = devwrapped_render::story_gif(&svgs).unwrap();
    assert_eq!(&gif[..6], b"GIF89a");
    let (w, h) = (u16::from_le_bytes([gif[6], gif[7]]), u16::from_le_bytes([gif[8], gif[9]]));
    assert_eq!((u32::from(w), u32::from(h)), devwrapped_render::GIF_SIZE);
    assert!(gif.windows(11).any(|b| b == b"NETSCAPE2.0"), "loops forever");
}

#[test]
fn portable_svg_has_no_text_nodes() {
    let w = metrics::compute(&demo::sample_scan(2026), Date::new(2026, 12, 31));
    let theme = Theme::by_id("paper").unwrap();
    let svg = devwrapped_render::slide_svg(&w, SlideKind::Words, 0, 1, RenderOptions::new(theme));
    let portable = devwrapped_render::portable_svg(&svg).unwrap();
    assert!(!portable.contains("<text"), "text should be converted to outlines");
    assert!(portable.contains("<path"));
}
