//! Keep secrets off the cards: automatic masking, name masking and redaction mode.

use std::sync::LazyLock;

use regex::{Regex, RegexBuilder};

use crate::model::{CommitMoment, EraKind, Eras, Mood, MoodPoint, Wrapped};

const MASK: char = '•';

/// Patterns that should never reach an exported image.
static RISKY: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        // URLs and bare domains with a path
        r"(?i)\b(?:https?|ftp|ssh)://\S+",
        r"(?i)\bwww\.\S+",
        // email addresses
        r"(?i)\b[a-z0-9._%+-]+@[a-z0-9.-]+\.[a-z]{2,}\b",
        // well-known token shapes
        r"\b(?:gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,})\b",
        r"\b(?:sk|pk|rk)[-_](?:live|test|proj)?[-_]?[A-Za-z0-9]{16,}\b",
        r"\bAKIA[0-9A-Z]{16}\b",
        r"\bxox[abprs]-[A-Za-z0-9-]{10,}\b",
        r"\beyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{5,}\b",
        // long random-looking strings (hex or base64)
        r"\b[A-Fa-f0-9]{32,}\b",
        r"\b[A-Za-z0-9+/_-]{40,}={0,2}",
        // ticket ids such as ABC-123, and issue refs such as #456
        r"\b[A-Z][A-Z0-9]{1,9}-\d+\b",
        r"#\d+\b",
        // IPv4 addresses
        r"\b(?:\d{1,3}\.){3}\d{1,3}\b",
    ]
    .iter()
    .map(|p| Regex::new(p).expect("valid regex"))
    .collect()
});

/// Masks risky patterns plus a user-defined blocklist (client names and so on).
#[derive(Debug, Default, Clone)]
pub struct Scanner {
    blocklist: Vec<Regex>,
}

impl Scanner {
    pub fn new<S: AsRef<str>>(blocklist: &[S]) -> Self {
        let blocklist = blocklist
            .iter()
            .map(|w| w.as_ref().trim())
            .filter(|w| !w.is_empty())
            .filter_map(|w| RegexBuilder::new(&regex::escape(w)).case_insensitive(true).build().ok())
            .collect();
        Self { blocklist }
    }

    /// Return the text with every match masked, and whether anything matched.
    pub fn mask(&self, text: &str) -> (String, bool) {
        let mut out = text.to_string();
        let mut hit = false;
        for re in RISKY.iter().chain(&self.blocklist) {
            if re.is_match(&out) {
                hit = true;
                out = re.replace_all(&out, |c: &regex::Captures| mask_word(&c[0])).into_owned();
            }
        }
        (out, hit)
    }

    fn mask_in_place(&self, text: &mut String) -> bool {
        let (masked, hit) = self.mask(text);
        *text = masked;
        hit
    }

    fn blocks(&self, text: &str) -> bool {
        self.blocklist.iter().any(|re| re.is_match(text))
    }

    /// Mask risky content everywhere it can appear on a card.
    /// Returns how many fields were changed.
    pub fn scrub(&self, w: &mut Wrapped) -> usize {
        let mut changed = 0;
        for m in commit_moments(w) {
            changed += usize::from(self.mask_in_place(&mut m.subject));
            if let Some(repo) = &mut m.repo {
                changed += usize::from(self.mask_in_place(repo));
            }
        }
        for repo in w.repos.favorite.iter_mut().chain(w.repos.abandoned.iter_mut()).chain(w.repos.all.iter_mut()) {
            changed += usize::from(self.mask_in_place(&mut repo.name));
        }
        let before = w.words.top.len();
        w.words.top.retain(|wc| !self.blocks(&wc.word) && !self.mask(&wc.word).1);
        changed += before - w.words.top.len();
        w.words.favorite = w.words.top.first().cloned();
        for p in w.collaborators.co_authors.iter_mut().chain(w.collaborators.teammates.iter_mut()) {
            changed += usize::from(self.mask_in_place(&mut p.name));
        }
        for big in w.moments.big_bang.iter_mut().chain(w.moments.purge.iter_mut()) {
            for text in big.subject.iter_mut().chain(big.repo.iter_mut()) {
                changed += usize::from(self.mask_in_place(text));
            }
        }
        if let Some(hot) = &mut w.moments.hot_file {
            changed += usize::from(self.mask_in_place(&mut hot.path));
            if let Some(repo) = &mut hot.repo {
                changed += usize::from(self.mask_in_place(repo));
            }
        }
        for name in &mut w.shipping.new_project_names {
            changed += usize::from(self.mask_in_place(name));
        }
        for era in repo_eras(&mut w.eras) {
            changed += usize::from(self.mask_in_place(&mut era.name));
        }
        changed
    }
}

/// Replace letters and digits with a mask dot, keeping spaces and punctuation
/// so the shape of the message survives: `fix fix fix!!` becomes `••• ••• •••!!`.
pub fn mask_word(text: &str) -> String {
    text.chars().map(|c| if c.is_alphanumeric() { MASK } else { c }).collect()
}

/// Eras named after repos; eras named after languages hold no names.
fn repo_eras(eras: &mut Option<Eras>) -> impl Iterator<Item = &mut crate::model::Era> {
    eras.iter_mut().filter(|e| e.kind == EraKind::Repo).flat_map(|e| e.list.iter_mut())
}

/// Every single commit a card can quote.
fn commit_moments(w: &mut Wrapped) -> impl Iterator<Item = &mut CommitMoment> {
    let single = [&mut w.words.desperate, &mut w.habits.latest_night, &mut w.first_commit, &mut w.last_commit];
    single
        .into_iter()
        .chain(mood_points(&mut w.mood).map(|p| &mut p.commit))
        .flatten()
        .chain(w.words.desperate_candidates.iter_mut())
}

/// The mood's low and high points.
fn mood_points(mood: &mut Option<Mood>) -> impl Iterator<Item = &mut MoodPoint> {
    mood.iter_mut().flat_map(|m| m.low.iter_mut().chain(m.high.iter_mut()))
}

// Hidden details are removed, not replaced with placeholders: a card that says
// "repo A" or "••••" tells no story. Slides that only exist to show a name
// (repos, collaborators) then have no data and are skipped.

/// Remove commit subjects (desperate commit, latest night commit, big commits).
pub fn hide_messages(w: &mut Wrapped) {
    w.words.desperate = None;
    w.words.desperate_candidates.clear();
    w.habits.latest_night = None;
    w.first_commit = None;
    w.last_commit = None;
    for point in mood_points(&mut w.mood) {
        point.commit = None;
    }
    for big in w.moments.big_bang.iter_mut().chain(w.moments.purge.iter_mut()) {
        big.subject = None;
    }
}

/// Remove repo and file names. The repos slide has no data afterwards;
/// counts such as "2 new projects" stay.
pub fn hide_repo_names(w: &mut Wrapped) {
    w.repos.favorite = None;
    w.repos.abandoned = None;
    w.repos.all.clear();
    for m in commit_moments(w) {
        m.repo = None;
    }
    for big in w.moments.big_bang.iter_mut().chain(w.moments.purge.iter_mut()) {
        big.repo = None;
    }
    w.moments.hot_file = None;
    w.shipping.new_project_names.clear();
    if w.eras.as_ref().is_some_and(|e| e.kind == EraKind::Repo) {
        w.eras = None;
    }
}

/// Remove people's names. The collaborators slide has no data afterwards.
pub fn hide_people(w: &mut Wrapped) {
    w.collaborators.co_authors.clear();
    w.collaborators.teammates.clear();
}

/// Remove specific calendar dates. Weekdays and counts stay.
pub fn hide_dates(w: &mut Wrapped) {
    if let Some(s) = &mut w.calendar.longest_streak {
        s.start = None;
        s.end = None;
    }
    if let Some(d) = &mut w.calendar.busiest_day {
        d.date = None;
    }
    for m in commit_moments(w) {
        m.date = None;
    }
    for r in w.repos.all.iter_mut().chain(w.repos.favorite.iter_mut()).chain(w.repos.abandoned.iter_mut()) {
        r.first = None;
        r.last = None;
    }
    if let Some(c) = &mut w.rhythm.comeback {
        c.last_before = None;
        c.back_on = None;
    }
    for big in w.moments.big_bang.iter_mut().chain(w.moments.purge.iter_mut()) {
        big.date = None;
    }
    if let Some(r) = &mut w.fun.rapid_fire {
        r.date = None;
    }
    for point in mood_points(&mut w.mood) {
        point.start = None;
        point.end = None;
    }
}

/// `zaldo` becomes `z•••o`. The dots are always three, so the length of the
/// name stays private. Names of three letters or fewer keep only the first.
pub fn mask_name(name: &str) -> String {
    let chars: Vec<char> = name.trim().chars().collect();
    match chars.as_slice() {
        [] => String::new(),
        [first, .., last] if chars.len() > 3 => format!("{first}{MASK}{MASK}{MASK}{last}"),
        [first, ..] => format!("{first}{MASK}{MASK}{MASK}"),
    }
}

/// `Devon Gasselyno` becomes `D. G.`.
pub fn initials(name: &str) -> String {
    let letters = name.split_whitespace().filter_map(|word| word.chars().find(|c| c.is_alphanumeric()));
    letters.flat_map(char::to_uppercase).map(|c| format!("{c}.")).collect::<Vec<_>>().join(" ")
}

/// `docs/web-foundation.md` becomes `w•••n.md`: the folders go, the extension stays.
fn mask_path(path: &str) -> String {
    let file = path.rsplit('/').next().unwrap_or(path);
    match file.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => format!("{}.{ext}", mask_name(stem)),
        _ => mask_name(file),
    }
}

/// Name masking mode (`--mask-names`): repo and file names keep their first and
/// last letter, people become initials. Unlike the `hide_*` functions, the
/// repos and collaborators slides stay, because each masked name is still one
/// real repo or person.
pub fn mask_names(w: &mut Wrapped) {
    for repo in commit_moments(w).filter_map(|m| m.repo.as_mut()) {
        *repo = mask_name(repo);
    }
    let repos = w.repos.favorite.iter_mut().chain(w.repos.abandoned.iter_mut()).chain(w.repos.all.iter_mut());
    let big_repos = w.moments.big_bang.iter_mut().chain(w.moments.purge.iter_mut()).filter_map(|b| b.repo.as_mut());
    let hot_repo = w.moments.hot_file.iter_mut().filter_map(|h| h.repo.as_mut());
    let names =
        repos.map(|r| &mut r.name).chain(big_repos).chain(hot_repo).chain(w.shipping.new_project_names.iter_mut());
    for name in names {
        *name = mask_name(name);
    }
    for era in repo_eras(&mut w.eras) {
        era.name = mask_name(&era.name);
    }
    if let Some(hot) = &mut w.moments.hot_file {
        hot.path = mask_path(&hot.path);
    }
    for p in w.collaborators.co_authors.iter_mut().chain(w.collaborators.teammates.iter_mut()) {
        p.name = initials(&p.name);
    }
    // Warnings name repos; they are for the terminal, not for files.
    w.warnings.clear();
}

/// Full redaction mode (`--redact`).
pub fn redact(w: &mut Wrapped) {
    hide_messages(w);
    hide_repo_names(w);
    hide_people(w);
    hide_dates(w);
    w.identity.emails.clear();
    w.identity.name = None;
    // Warnings name repos and emails; they are for the terminal, not for files.
    w.warnings.clear();
    w.redacted = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_risky_patterns() {
        let s = Scanner::new(&["Acme"]);
        let cases = [
            ("see https://internal.acme.io/x", true),
            ("ping bob@corp.com", true),
            ("rotate ghp_abcdefghijklmnopqrstuvwxyz0123", true),
            ("close JIRA-1234", true),
            ("fixes #42", true),
            ("acme checkout flow", true),
            ("fix the login button", false),
        ];
        for (text, risky) in cases {
            let (masked, hit) = s.mask(text);
            assert_eq!(hit, risky, "{text} -> {masked}");
            if risky {
                assert!(masked.contains('•'), "{masked}");
            }
        }
    }

    #[test]
    fn redaction_removes_name_slides() {
        use crate::slides::{SlideKind, available};
        let mut w = crate::metrics::compute(&crate::demo::sample_scan(2026), crate::Date::new(2026, 12, 31));
        assert!(available(&w).contains(&SlideKind::Repos));
        redact(&mut w);
        let after = available(&w);
        assert!(!after.contains(&SlideKind::Repos));
        assert!(!after.contains(&SlideKind::Collaborators));
        assert!(after.contains(&SlideKind::Words), "favorite word survives redaction");
        assert!(w.words.desperate.is_none() && w.habits.latest_night.is_none());
        assert!(w.calendar.longest_streak.as_ref().is_some_and(|s| s.start.is_none()));
        assert!(after.contains(&SlideKind::Moments), "big moments keep their line counts");
        let low = w.mood.as_ref().and_then(|m| m.low.as_ref()).expect("the demo has a low point");
        assert!(low.commit.is_none() && low.start.is_none(), "no quote or week once redacted");
        assert!(after.contains(&SlideKind::Mood), "the mood arc survives redaction");
        let json = serde_json::to_string(&w).unwrap();
        let secrets = [
            "checkout-api",
            "ml-playground",
            "Ayu Lestari",
            "PLEASE",
            "render engine",
            "cart.service",
            "demo@example.com",
            "nvim: new year",
            "dotfiles",
        ];
        for secret in secrets {
            assert!(!json.contains(secret), "{secret} leaked");
        }
    }

    #[test]
    fn names_keep_first_and_last_letter() {
        assert_eq!(mask_name("zaldo"), "z•••o");
        assert_eq!(mask_name("stoic-path"), "s•••h");
        assert_eq!(mask_name("api"), "a•••");
        assert_eq!(mask_name(""), "");
        assert_eq!(initials("Devon Gasselyno"), "D. G.");
        assert_eq!(initials("ayu"), "A.");
        assert_eq!(mask_path("docs/web-foundation.md"), "w•••n.md");
        assert_eq!(mask_path(".gitignore"), ".•••e");
    }

    #[test]
    fn masking_keeps_name_slides() {
        use crate::slides::{SlideKind, available};
        let mut w = crate::metrics::compute(&crate::demo::sample_scan(2026), crate::Date::new(2026, 12, 31));
        mask_names(&mut w);
        let after = available(&w);
        assert!(after.contains(&SlideKind::Repos) && after.contains(&SlideKind::Collaborators));
        assert!(w.repos.favorite.as_ref().is_some_and(|r| r.name.contains("•••")));
        let json = serde_json::to_string(&w).unwrap();
        for secret in ["checkout-api", "ml-playground", "Ayu Lestari", "cart.service"] {
            assert!(!json.contains(secret), "{secret} leaked");
        }
    }

    #[test]
    fn repo_eras_are_masked_or_hidden() {
        use crate::model::EraKind;
        use crate::testing::{commit, scan};
        // All Rust, so the eras are named after the repos: api, then web.
        let commits = (1..=12u8)
            .flat_map(|m| (1..=10u8).map(move |d| commit(usize::from(m > 6), crate::Date::new(2026, m, d), 14, "work")))
            .collect();
        let w = crate::metrics::compute(&scan(commits), crate::Date::new(2026, 12, 31));
        assert_eq!(w.eras.as_ref().map(|e| e.kind), Some(EraKind::Repo));

        let mut masked = w.clone();
        mask_names(&mut masked);
        let names: Vec<String> = masked.eras.iter().flat_map(|e| &e.list).map(|e| e.name.clone()).collect();
        assert_eq!(names, ["a•••", "w•••"]);

        let mut hidden = w.clone();
        hide_repo_names(&mut hidden);
        assert!(hidden.eras.is_none(), "eras named after repos have nothing left to show");

        let mut scrubbed = w;
        Scanner::new(&["web"]).scrub(&mut scrubbed);
        let names: Vec<String> = scrubbed.eras.iter().flat_map(|e| &e.list).map(|e| e.name.clone()).collect();
        assert_eq!(names, ["api", "•••"], "blocked words leave the era names too");
    }

    #[test]
    fn mask_keeps_shape() {
        assert_eq!(mask_word("fix fix!!"), "••• •••!!");
    }
}
