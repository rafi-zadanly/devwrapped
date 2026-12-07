//! Archetype emblems, drawn in a 100×100 box.

/// SVG markup for an archetype icon, centered at `(cx, cy)` and `size` px wide.
pub fn archetype(id: &str, cx: f32, cy: f32, size: f32, color: &str) -> String {
    let s = size / 100.0;
    let body = match id {
        "night-shipper" => format!(
            r#"<path d="M60 12 A38 38 0 1 0 88 68 A30 30 0 1 1 60 12 Z" fill="{color}"/><circle cx="78" cy="26" r="4" fill="{color}"/><circle cx="88" cy="44" r="2.5" fill="{color}"/>"#
        ),
        "early-bird" => {
            let mut rays = String::new();
            for i in 0..8 {
                let a = (i as f32) * std::f32::consts::PI / 4.0;
                let (x1, y1) = (50.0 + a.cos() * 30.0, 50.0 + a.sin() * 30.0);
                let (x2, y2) = (50.0 + a.cos() * 44.0, 50.0 + a.sin() * 44.0);
                rays.push_str(&format!(
                    r#"<line x1="{x1:.1}" y1="{y1:.1}" x2="{x2:.1}" y2="{y2:.1}" stroke="{color}" stroke-width="7" stroke-linecap="round"/>"#
                ));
            }
            format!(r#"<circle cx="50" cy="50" r="20" fill="{color}"/>{rays}"#)
        }
        "refactor-monk" => format!(
            r#"<path d="M34 22 H88 V78 H34 L10 50 Z" fill="none" stroke="{color}" stroke-width="7" stroke-linejoin="round"/><path d="M50 38 L72 62 M72 38 L50 62" stroke="{color}" stroke-width="7" stroke-linecap="round"/>"#
        ),
        "weekend-warrior" => format!(
            r#"<rect x="12" y="20" width="76" height="66" rx="8" fill="none" stroke="{color}" stroke-width="7"/><line x1="12" y1="38" x2="88" y2="38" stroke="{color}" stroke-width="7"/><rect x="56" y="50" width="12" height="12" rx="2" fill="{color}"/><rect x="72" y="50" width="10" height="12" rx="2" fill="{color}"/><rect x="56" y="66" width="12" height="12" rx="2" fill="{color}"/><rect x="72" y="66" width="10" height="12" rx="2" fill="{color}"/><line x1="32" y1="12" x2="32" y2="26" stroke="{color}" stroke-width="7" stroke-linecap="round"/><line x1="68" y1="12" x2="68" y2="26" stroke="{color}" stroke-width="7" stroke-linecap="round"/>"#
        ),
        "streak-machine" => format!(
            r#"<path d="M50 6 C62 28 82 40 78 64 C75 84 60 94 50 94 C36 94 22 84 22 64 C22 50 32 42 37 32 C40 44 44 50 49 52 C46 36 45 22 50 6 Z" fill="{color}"/>"#
        ),
        "fix-whisperer" => format!(r#"<path d="M58 4 L20 56 H46 L38 96 L80 40 H54 Z" fill="{color}"/>"#),
        "polyglot" => format!(
            r#"<circle cx="50" cy="50" r="40" fill="none" stroke="{color}" stroke-width="7"/><ellipse cx="50" cy="50" rx="17" ry="40" fill="none" stroke="{color}" stroke-width="6"/><line x1="10" y1="50" x2="90" y2="50" stroke="{color}" stroke-width="6"/><path d="M18 30 H82 M18 70 H82" stroke="{color}" stroke-width="5"/>"#
        ),
        "repo-hopper" => format!(
            r#"<rect x="8" y="40" width="54" height="44" rx="7" fill="{color}" fill-opacity="0.45"/><rect x="22" y="28" width="54" height="44" rx="7" fill="{color}" fill-opacity="0.7"/><rect x="36" y="16" width="54" height="44" rx="7" fill="{color}"/>"#
        ),
        // A sprout: a new project growing from the ground.
        "founder" => format!(
            r#"<path d="M50 90 V44" stroke="{color}" stroke-width="7" stroke-linecap="round"/><path d="M50 56 C28 58 14 44 14 24 C36 22 50 36 50 56 Z" fill="{color}"/><path d="M50 46 C56 26 72 16 90 18 C90 38 74 50 50 46 Z" fill="{color}"/><line x1="22" y1="92" x2="78" y2="92" stroke="{color}" stroke-width="7" stroke-linecap="round"/>"#
        ),
        // A rocket on its way up.
        "release-captain" => format!(
            r#"<path d="M50 6 C66 18 72 38 68 64 H32 C28 38 34 18 50 6 Z" fill="{color}"/><path d="M32 52 L16 72 L32 70 Z M68 52 L84 72 L68 70 Z" fill="{color}"/><path d="M40 72 L50 96 L60 72 Z" fill="{color}" fill-opacity="0.55"/>"#
        ),
        "marathoner" => format!(
            r#"<path d="M4 84 L38 28 L54 52 L66 36 L96 84 Z" fill="{color}"/><path d="M38 28 L30 41 L38 38 L44 44 Z" fill="{color}" fill-opacity="0.5"/>"#
        ),
        "nine-to-fiver" => format!(
            r#"<circle cx="50" cy="50" r="40" fill="none" stroke="{color}" stroke-width="7"/><path d="M50 24 V50 L68 62" fill="none" stroke="{color}" stroke-width="7" stroke-linecap="round" stroke-linejoin="round"/>"#
        ),
        _ => format!(
            r#"<rect x="8" y="64" width="40" height="22" rx="3" fill="{color}"/><rect x="52" y="64" width="40" height="22" rx="3" fill="{color}"/><rect x="28" y="38" width="44" height="22" rx="3" fill="{color}"/><rect x="40" y="12" width="20" height="22" rx="3" fill="{color}" fill-opacity="0.6"/>"#
        ),
    };
    format!(r#"<g transform="translate({:.1} {:.1}) scale({s:.3})">{body}</g>"#, cx - size / 2.0, cy - size / 2.0)
}
