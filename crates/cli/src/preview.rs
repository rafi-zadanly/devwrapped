//! Terminal preview. Shows every detail; nothing here leaves the machine.

use std::time::Duration;

use anstream::{eprintln, println};
use anstyle::{AnsiColor, Color, RgbColor, Style};
use gitreel_core::date::long_month_name;
use gitreel_core::model::Wrapped;
use gitreel_core::period::Span;
use gitreel_core::text::thousands as int;
use gitreel_core::{SlideKind, archetype, slides};
use gitreel_render::Theme;

const ACCENT: Style = Style::new().fg_color(Some(Color::Rgb(RgbColor(200, 255, 46)))).bold();
const PINK: Style = Style::new().fg_color(Some(Color::Rgb(RgbColor(255, 79, 163)))).bold();
const BOLD: Style = Style::new().bold();
const DIM: Style = Style::new().dimmed();
const WARN: Style = Style::new().fg_color(Some(Color::Ansi(AnsiColor::Yellow))).bold();

pub fn status(msg: &str) {
    eprintln!("{DIM}{msg}{DIM:#}");
}

fn pct(x: f64) -> String {
    format!("{:.0}%", x * 100.0)
}

fn heading(n: usize, kind: SlideKind, span: Span) {
    println!();
    println!("{DIM}{n:02}{DIM:#} {BOLD}{}{BOLD:#}  {DIM}[{}]{DIM:#}", kind.title(span).to_uppercase(), kind.id());
}

pub fn print(w: &Wrapped, elapsed: Option<Duration>) {
    let t = &w.totals;
    println!();
    print!("{ACCENT}gitreel {}{ACCENT:#}", w.period.label());
    match elapsed {
        Some(d) => println!(
            "  {DIM}· {} repos scanned in {:.1}s · data stays on this machine{DIM:#}",
            t.repos_scanned,
            d.as_secs_f64()
        ),
        None => println!("  {DIM}· demo data{DIM:#}"),
    }

    for (i, kind) in slides::available(w).into_iter().enumerate() {
        heading(i + 1, kind, w.period.span);
        match kind {
            SlideKind::Commits => {
                println!(
                    "   {ACCENT}{}{ACCENT:#} commits across {} repos on {} days",
                    int(u64::from(t.commits)),
                    t.repos_active,
                    t.active_days
                );
                let busiest = w.calendar.busiest_day.as_ref().map(|b| {
                    let when = b.date.map_or_else(|| b.weekday.name().to_string(), |d| d.short());
                    format!(" · biggest day {when} ({} commits)", b.commits)
                });
                println!("   {:.1} a day on average{}", t.per_day, busiest.unwrap_or_default());
                if let Some(p) = &w.previous {
                    println!(
                        "   {DIM}{}: {} commits, {} active days, {}-day streak{DIM:#}",
                        p.label,
                        int(u64::from(p.commits)),
                        p.active_days,
                        p.longest_streak
                    );
                }
                for (label, m) in [("first", &w.first_commit), ("last", &w.last_commit)] {
                    if let Some(m) = m {
                        let when = m.date.map_or_else(|| m.weekday.name().to_string(), |d| d.short());
                        println!("   {DIM}{label} commit {when} “{}”{DIM:#}", m.subject);
                    }
                }
            }
            SlideKind::Moments => {
                let c = &w.churn;
                if c.total.added + c.total.deleted > 0 {
                    println!(
                        "   {ACCENT}+{}{ACCENT:#} / {PINK}−{}{PINK:#} lines · deleted {:.0} per 100 written",
                        int(c.total.added),
                        int(c.total.deleted),
                        c.delete_ratio * 100.0
                    );
                }
                let m = &w.moments;
                for (label, big, n) in [("big bang", &m.big_bang, '+'), ("purge", &m.purge, '−')] {
                    if let Some(b) = big {
                        let lines = if n == '+' { b.added } else { b.deleted };
                        let subject = b.subject.as_deref().map(|s| format!(" “{s}”")).unwrap_or_default();
                        println!("   {label} {ACCENT}{n}{}{ACCENT:#}{DIM}{subject}{DIM:#}", int(lines));
                    }
                }
                if let Some(h) = &m.hot_file {
                    println!("   hot file {PINK}{}{PINK:#} ({} commits)", h.path, h.commits);
                }
            }
            SlideKind::Shipping => {
                let s = &w.shipping;
                println!(
                    "   {ACCENT}{}{ACCENT:#} new projects · {ACCENT}{}{ACCENT:#} releases",
                    s.new_projects, s.releases
                );
                if !s.new_project_names.is_empty() {
                    println!("   {DIM}born this {}: {}{DIM:#}", w.period.noun(), s.new_project_names.join(", "));
                }
                if !s.types.is_empty() {
                    let types: Vec<String> =
                        s.types.iter().take(6).map(|t| format!("{} {}", t.kind, pct(t.share))).collect();
                    println!("   {}", types.join(" · "));
                }
            }
            SlideKind::FunFacts => {
                let f = &w.fun;
                if let Some(r) = &f.rapid_fire {
                    let day = r.date.map(|d| format!(" on {}", d.short())).unwrap_or_default();
                    println!("   {ACCENT}{}{ACCENT:#} commits in one hour{day}, from {}", r.commits, r.clock);
                }
                println!(
                    "   {} · {} · {}",
                    plural(f.time_zones, "time zone", "time zones"),
                    plural(f.reverts, "revert", "reverts"),
                    plural(f.wips, "WIP commit", "WIP commits")
                );
                if !f.special_days.is_empty() {
                    println!("   {DIM}committed on {}{DIM:#}", f.special_days.join(", "));
                }
            }
            SlideKind::Words => {
                if let Some(f) = &w.words.favorite {
                    println!("   favorite word {PINK}“{}”{PINK:#} ×{}", f.word, f.count);
                }
                let others: Vec<String> =
                    w.words.top.iter().skip(1).take(5).map(|w| format!("{} ×{}", w.word, w.count)).collect();
                if !others.is_empty() {
                    println!("   {DIM}also: {}{DIM:#}", others.join(", "));
                }
                println!("   “fix” in {} commits ({})", int(u64::from(w.words.fix_commits)), pct(w.words.fix_share));
                if let Some(d) = &w.words.desperate {
                    println!(
                        "   most desperate: {PINK}“{}”{PINK:#} {DIM}{} {}{DIM:#}",
                        d.subject,
                        d.clock,
                        d.repo.as_deref().unwrap_or("")
                    );
                }
            }
            SlideKind::Mood => {
                let Some(m) = &w.mood else { continue };
                println!("   {ACCENT}{}{ACCENT:#} — {}", m.forecast.name(), m.forecast.tagline());
                println!("   {}", mood_line(&m.arc));
                println!("   {} wins · {} struggles", int(u64::from(m.wins)), int(u64::from(m.struggles)));
                let unit = if m.bucket_days == 1 { "day" } else { "week" };
                for (label, point) in [(format!("best {unit}"), &m.high), ("rock bottom".to_string(), &m.low)] {
                    let Some(p) = point else { continue };
                    let when = match (p.start, p.end) {
                        (Some(a), Some(b)) if a == b => format!(" {}", a.short()),
                        (Some(a), Some(b)) => format!(" {} – {}", a.short(), b.short()),
                        _ => String::new(),
                    };
                    let quote = p.commit.as_ref().map(|c| format!(" “{}”", c.subject)).unwrap_or_default();
                    println!("   {DIM}{label}{when}{quote}{DIM:#}");
                }
            }
            SlideKind::Heatmap => {
                heatmap(w);
                if let Some(s) = &w.calendar.longest_streak {
                    let range = match (s.start, s.end) {
                        (Some(a), Some(b)) => format!(" ({} – {})", a.short(), b.short()),
                        _ => String::new(),
                    };
                    println!("   longest streak {ACCENT}{} days{ACCENT:#}{range}", s.days);
                }
                let r = &w.rhythm;
                if let Some(best) = r.best_month {
                    println!(
                        "   best month {ACCENT}{}{ACCENT:#} ({} commits)",
                        long_month_name(best),
                        r.by_month[best]
                    );
                }
                if let Some(cb) = &r.comeback {
                    let back = cb.back_on.map(|d| format!(", back on {}", d.short())).unwrap_or_default();
                    println!("   longest break {} days{back}", cb.days_off);
                }
            }
            SlideKind::Habits => {
                let h = &w.habits;
                println!(
                    "   peak hour {ACCENT}{:02}:00{ACCENT:#} · {}s · {} after 10 p.m. · {} on weekends",
                    h.peak_hour,
                    h.peak_weekday.name(),
                    pct(h.night_share),
                    pct(h.weekend_share)
                );
                println!("   {}  {DIM}00 → 23{DIM:#}", sparkline(&h.by_hour));
                if let Some(m) = &h.latest_night {
                    println!("   {DIM}latest night commit {} “{}”{DIM:#}", m.clock, m.subject);
                }
            }
            SlideKind::Repos => {
                if let Some(f) = &w.repos.favorite {
                    println!("   favorite {ACCENT}{}{ACCENT:#} ({} commits, {})", f.name, f.commits, pct(f.share));
                }
                if let Some(a) = &w.repos.abandoned {
                    let since = a.last.map(|d| format!(", quiet since {}", d.short())).unwrap_or_default();
                    println!("   gone quiet {PINK}{}{PINK:#} ({} commits{since})", a.name, a.commits);
                }
            }
            SlideKind::Languages => {
                let l: Vec<String> =
                    w.languages.top.iter().map(|l| format!("{} {}", l.language, pct(l.share))).collect();
                println!("   {}", l.join(" · "));
                let journey: Vec<String> = w
                    .languages
                    .by_quarter
                    .iter()
                    .enumerate()
                    .filter_map(|(i, q)| q.first().map(|l| format!("Q{} {}", i + 1, l.language)))
                    .collect();
                println!("   {DIM}{}{DIM:#}", journey.join(" → "));
            }
            SlideKind::Collaborators => {
                let c = &w.collaborators;
                if !c.co_authors.is_empty() {
                    let n: Vec<String> = c.co_authors.iter().map(|p| format!("{} ({})", p.name, p.commits)).collect();
                    println!("   co-authors: {}", n.join(", "));
                }
                if !c.teammates.is_empty() {
                    let n: Vec<String> = c.teammates.iter().map(|p| format!("{} ({})", p.name, p.commits)).collect();
                    println!("   {DIM}same repos: {}{DIM:#}", n.join(", "));
                }
            }
            SlideKind::Eras => {
                for era in w.eras.iter().flat_map(|e| &e.list) {
                    let months = era.months();
                    let vibe = era.vibe.map(|v| format!(" · {}", v.label())).unwrap_or_default();
                    println!(
                        "   {months:<10} {ACCENT}The {} era{ACCENT:#} {DIM}{} commits, {} in {}{vibe}{DIM:#}",
                        era.name,
                        int(u64::from(era.commits)),
                        pct(era.share),
                        era.name
                    );
                }
            }
            SlideKind::Archetype => {
                let a = &w.archetype;
                println!("   {ACCENT}{}{ACCENT:#} — {}", a.name, a.tagline);
                println!("   {DIM}{}{DIM:#}", a.reason);
                if let Some(e) = &a.extra_fact {
                    println!("   {DIM}also: {e}{DIM:#}");
                }
            }
        }
    }

    if !w.warnings.is_empty() {
        println!();
        for warning in &w.warnings {
            println!("{WARN}!{WARN:#} {warning}");
        }
    }
    println!();
    let themes: Vec<&str> = Theme::all().iter().map(|t| t.id).collect();
    println!(
        "{DIM}Next:{DIM:#} {BOLD}gitreel export{BOLD:#} {DIM}--theme {} · add --redact for work repos{DIM:#}",
        themes.join("|")
    );
}

fn plural(n: u32, one: &str, many: &str) -> String {
    format!("{} {}", int(u64::from(n)), if n == 1 { one } else { many })
}

fn sparkline(values: &[u32]) -> String {
    const BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let max = values.iter().copied().max().unwrap_or(0).max(1);
    values.iter().map(|&v| BARS[(v as usize * 7).div_ceil(max as usize).min(7)]).collect()
}

/// The mood arc as one line of bars: green above zero, pink below, blank without commits.
fn mood_line(arc: &[Option<f64>]) -> String {
    const BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let max = arc.iter().flatten().fold(0.0f64, |m, v| m.max(v.abs())).max(0.1);
    arc.iter()
        .map(|v| match v {
            None => " ".to_string(),
            Some(v) => {
                let bar = BARS[((v + max) / (2.0 * max) * 7.0).round().clamp(0.0, 7.0) as usize];
                let style = if *v < 0.0 { PINK } else { ACCENT };
                format!("{style}{bar}{style:#}")
            }
        })
        .collect()
}

/// GitHub-style heatmap: weeks across, Monday to Sunday down.
fn heatmap(w: &Wrapped) {
    let days = &w.calendar.days;
    let max = days.iter().copied().max().unwrap_or(0).max(1);
    let shades = [
        RgbColor(40, 44, 52),
        RgbColor(46, 92, 40),
        RgbColor(80, 150, 50),
        RgbColor(140, 210, 60),
        RgbColor(200, 255, 46),
    ];
    let weeks = (days.len() + w.calendar.first_weekday).div_ceil(7);
    for row in 0..7 {
        let mut line = String::from("   ");
        for week in 0..weeks {
            let slot = week * 7 + row;
            let Some(i) = slot.checked_sub(w.calendar.first_weekday).filter(|&i| i < days.len()) else {
                line.push(' ');
                continue;
            };
            let n = days[i];
            let level = if n == 0 { 0 } else { 1 + ((n as f64 / max as f64).sqrt() * 3.999) as usize };
            let style = Style::new().fg_color(Some(Color::Rgb(shades[level.min(4)])));
            line.push_str(&format!("{style}■{style:#}"));
        }
        println!("{line}");
    }
}

pub fn themes() {
    for t in Theme::all() {
        let mode = if t.is_dark() { "dark" } else { "light" };
        println!("{BOLD}{:<10}{BOLD:#} {DIM}{mode:<6}{DIM:#} {}", t.id, t.description);
    }
    println!("\n{DIM}Use: gitreel export --theme paper   (or --theme all){DIM:#}");
}

pub fn archetypes() {
    for (id, name, tagline) in archetype::catalog() {
        println!("{BOLD}{name:<22}{BOLD:#} {tagline}  {DIM}[{id}]{DIM:#}");
    }
    println!("\n{DIM}The rules and thresholds are documented in docs/METRICS.md.{DIM:#}");
}
