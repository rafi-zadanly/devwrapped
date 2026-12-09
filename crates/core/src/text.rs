//! Commit message analysis: tokens, the "fix" counter and the desperation score.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

static CONVENTIONAL_PREFIX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^\s*([a-z]+)(\([^)]*\))?!?:\s*").expect("valid regex"));

const CONVENTIONAL_TYPES: &[&str] = &[
    "feat", "feature", "fix", "chore", "refactor", "docs", "doc", "style", "test", "tests", "perf", "build", "ci",
    "revert", "release", "deps", "wip", "hotfix",
];

/// Words that say nothing about the person. English and Indonesian, plus git noise.
const STOPWORDS: &[&str] = &[
    // English
    "the",
    "and",
    "for",
    "with",
    "from",
    "into",
    "onto",
    "that",
    "this",
    "these",
    "those",
    "are",
    "was",
    "were",
    "has",
    "have",
    "had",
    "not",
    "but",
    "you",
    "your",
    "our",
    "its",
    "his",
    "her",
    "their",
    "them",
    "they",
    "all",
    "any",
    "can",
    "will",
    "would",
    "should",
    "could",
    "when",
    "then",
    "than",
    "also",
    "more",
    "some",
    "use",
    "used",
    "uses",
    "using",
    "via",
    "out",
    "off",
    "now",
    "new",
    "add",
    "adds",
    "added",
    "adding",
    "update",
    "updates",
    "updated",
    "updating",
    "remove",
    "removes",
    "removed",
    "removing",
    "change",
    "changes",
    "changed",
    "make",
    "makes",
    "made",
    "set",
    "get",
    "just",
    "only",
    "too",
    "very",
    "one",
    "two",
    "about",
    "after",
    "before",
    "over",
    "under",
    "per",
    "what",
    "which",
    "who",
    "how",
    "why",
    "where",
    "there",
    "here",
    "been",
    "being",
    "does",
    "did",
    "doing",
    "done",
    "each",
    "other",
    "same",
    "own",
    "file",
    "files",
    "code",
    "version",
    "bump",
    "initial",
    "commit",
    // Indonesian
    "dan",
    "yang",
    "untuk",
    "dengan",
    "dari",
    "pada",
    "ini",
    "itu",
    "ada",
    "tidak",
    "bisa",
    "akan",
    "sudah",
    "juga",
    "atau",
    "karena",
    "jadi",
    "agar",
    "supaya",
    "dalam",
    "oleh",
    "saat",
    "biar",
    "aja",
    "saja",
    "lagi",
    "nya",
    "kalau",
    "kalo",
    "buat",
    "udah",
    "sama",
    "tambah",
    "menambahkan",
    "tambahkan",
    "ubah",
    "perbaiki",
    "hapus",
    "update",
    "baru",
    // git noise
    "merge",
    "merged",
    "branch",
    "pull",
    "request",
    "origin",
    "main",
    "master",
    "develop",
    "head",
    "into",
    "remote",
    "tracking",
    "signed",
    "co-authored-by",
];

static STOPWORD_SET: LazyLock<HashSet<&'static str>> =
    LazyLock::new(|| STOPWORDS.iter().chain(CONVENTIONAL_TYPES).copied().collect());

const FIX_WORDS: &[&str] =
    &["fix", "fixes", "fixed", "fixing", "fixup", "hotfix", "bugfix", "quickfix", "perbaiki", "perbaikan"];

const DESPERATE_WORDS: &[&str] = &[
    "please", "pls", "plz", "why", "again", "finally", "ugh", "wtf", "help", "hope", "maybe", "works", "work", "try",
    "trying", "attempt", "asdf", "final", "real", "really", "actually", "idk", "oops", "argh", "damn", "dammit",
    "kenapa", "tolong", "coba", "akhirnya", "semoga",
];

/// Words that sound like a win: shipping, finishing, making things better.
const WIN_WORDS: &[&str] = &[
    "feat",
    "feature",
    "finally",
    "works",
    "working",
    "done",
    "ship",
    "shipped",
    "ships",
    "release",
    "released",
    "launch",
    "launched",
    "clean",
    "cleanup",
    "polish",
    "improve",
    "improved",
    "faster",
    "perf",
    "simplify",
    "simplified",
    "stable",
    "complete",
    "completed",
    "yay",
    "nice",
    "great",
    "love",
    "akhirnya",
    "beres",
    "selesai",
    "berhasil",
    "rapi",
    "mantap",
];

/// Words that sound like a struggle: bugs, failures, pleading. The fix family counts too.
const STRUGGLE_WORDS: &[&str] = &[
    "bug",
    "bugs",
    "broken",
    "break",
    "breaks",
    "crash",
    "crashes",
    "crashed",
    "error",
    "errors",
    "fail",
    "fails",
    "failed",
    "failing",
    "failure",
    "flaky",
    "wrong",
    "typo",
    "stuck",
    "hack",
    "hacky",
    "workaround",
    "revert",
    "again",
    "why",
    "please",
    "pls",
    "plz",
    "help",
    "oops",
    "ugh",
    "wtf",
    "argh",
    "damn",
    "dammit",
    "kenapa",
    "tolong",
    "rusak",
    "gagal",
    "salah",
];

/// Remove `feat(scope)!: ` style prefixes.
pub fn strip_conventional_prefix(subject: &str) -> &str {
    if let Some(caps) = CONVENTIONAL_PREFIX.captures(subject) {
        let kind = caps[1].to_ascii_lowercase();
        if CONVENTIONAL_TYPES.contains(&kind.as_str()) {
            return &subject[caps[0].len()..];
        }
    }
    subject
}

/// The conventional commit type, if the subject has one.
pub fn conventional_type(subject: &str) -> Option<String> {
    CONVENTIONAL_PREFIX
        .captures(subject)
        .map(|c| c[1].to_ascii_lowercase())
        .filter(|k| CONVENTIONAL_TYPES.contains(&k.as_str()))
}

fn raw_tokens(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '-'))
        .map(|t| t.trim_matches(|c| c == '\'' || c == '-').to_lowercase())
        .filter(|t| !t.is_empty())
}

fn looks_like_noise(token: &str) -> bool {
    let len = token.chars().count();
    !(3..=24).contains(&len)
        || token.chars().all(|c| c.is_ascii_digit())
        // commit hashes and other hex blobs
        || (len >= 7 && token.chars().all(|c| c.is_ascii_hexdigit()))
        || token.starts_with("v") && token[1..].chars().all(|c| c.is_ascii_digit() || c == '.')
}

/// Words that count toward the favorite word.
pub fn meaningful_words(subject: &str) -> Vec<String> {
    raw_tokens(strip_conventional_prefix(subject))
        .filter(|t| !looks_like_noise(t))
        .filter(|t| !STOPWORD_SET.contains(t.as_str()))
        .filter(|t| !FIX_WORDS.contains(&t.as_str()))
        .collect()
}

/// True if the subject talks about fixing something.
pub fn is_fix(subject: &str) -> bool {
    conventional_type(subject).is_some_and(|k| k == "fix" || k == "hotfix")
        || raw_tokens(subject).any(|t| FIX_WORDS.contains(&t.as_str()))
}

/// True for `git revert` subjects and `revert:` conventional commits.
pub fn is_revert(subject: &str) -> bool {
    let lower = subject.trim_start().to_ascii_lowercase();
    lower.strip_prefix("revert").is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_alphanumeric()))
}

/// True when the subject says the work is still in progress.
pub fn is_wip(subject: &str) -> bool {
    raw_tokens(subject).any(|t| t == "wip")
}

/// Score how desperate a commit looks. Higher is more desperate.
///
/// Signals: a very short subject, shouting, exclamation or question marks,
/// a repeated word, desperate vocabulary, and a commit between 00:00 and 04:59.
pub fn desperation_score(subject: &str, hour: u8) -> u32 {
    let text = subject.trim();
    if text.is_empty() {
        return 0;
    }
    let mut score = 0;

    let len = text.chars().count();
    if len <= 12 {
        score += 2;
    } else if len <= 25 {
        score += 1;
    } else if len > 50 {
        // Long, careful messages are the opposite of desperate.
        return 0;
    }

    let letters: Vec<char> = text.chars().filter(|c| c.is_alphabetic()).collect();
    if letters.len() >= 3 && letters.iter().all(|c| !c.is_lowercase()) {
        score += 2;
    }

    score += text.matches('!').count().min(3) as u32;
    if text.contains('?') {
        score += 1;
    }

    let tokens: Vec<String> = raw_tokens(strip_conventional_prefix(text)).collect();
    let mut seen = HashSet::new();
    let repeated = tokens
        .iter()
        .filter(|t| t.chars().count() >= 2 && !STOPWORD_SET.contains(t.as_str()) || FIX_WORDS.contains(&t.as_str()))
        .any(|t| !seen.insert(t.as_str()));
    if repeated {
        score += 2;
    }
    let vocab = tokens.iter().filter(|t| DESPERATE_WORDS.contains(&t.as_str())).count();
    score += vocab.min(3) as u32;

    if hour < 5 {
        score += 2;
    }
    score
}

/// How a commit message feels, from −2 (struggle) to 2 (win): one point per
/// win word, minus one per struggle word. Most messages score 0.
pub fn mood_score(subject: &str) -> i32 {
    raw_tokens(subject)
        .map(|t| {
            if WIN_WORDS.contains(&t.as_str()) {
                1
            } else if STRUGGLE_WORDS.contains(&t.as_str()) || FIX_WORDS.contains(&t.as_str()) {
                -1
            } else {
                0
            }
        })
        .sum::<i32>()
        .clamp(-2, 2)
}

/// `1546` → `1,546`.
pub fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Names from `Co-authored-by: Name <email>` trailers.
pub fn co_authors(message: &str) -> Vec<String> {
    message
        .lines()
        .filter_map(|line| {
            let (key, value) = line.split_once(':')?;
            if !key.trim().eq_ignore_ascii_case("co-authored-by") {
                return None;
            }
            let name = value.split('<').next()?.trim();
            (!name.is_empty()).then(|| name.to_string())
        })
        .collect()
}

/// Bots and coding agents should never show up as collaborators.
pub fn is_bot(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    const NAMES: &[&str] = &[
        "dependabot",
        "renovate",
        "github-actions",
        "github action",
        "greenkeeper",
        "snyk",
        "claude",
        "copilot",
        "cursor agent",
        "cursoragent",
        "codex",
        "devin",
        "aider",
        "sisyphus",
        "opencode",
        "gemini",
        "openhands",
        "sweep",
        "jules",
        "chatgpt",
        "amp",
    ];
    n.contains("[bot]")
        || n.ends_with("bot")
        || n.ends_with("-agent")
        || NAMES.iter().any(|b| n == *b || n.contains(b) && b.len() > 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reverts_are_git_reverts_or_revert_commits() {
        assert!(is_revert("Revert \"feat: login\""));
        assert!(is_revert("revert(api): drop cache"));
        assert!(!is_revert("reverted the flag by hand"));
        assert!(!is_revert("revertible migrations"));
    }

    #[test]
    fn formats_thousands() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_546), "1,546");
        assert_eq!(thousands(1_407_546), "1,407,546");
    }

    #[test]
    fn strips_prefixes() {
        assert_eq!(strip_conventional_prefix("feat(api)!: add login"), "add login");
        assert_eq!(strip_conventional_prefix("Fix: typo"), "typo");
        assert_eq!(strip_conventional_prefix("note: keep me"), "note: keep me");
    }

    #[test]
    fn words_skip_noise_and_stopwords() {
        let words = meaningful_words("feat: add the dashboard for dashboard v1.2.3 abc1234f 42");
        assert_eq!(words, vec!["dashboard", "dashboard"]);
        assert!(meaningful_words("fix fix fix").is_empty());
    }

    #[test]
    fn detects_fixes() {
        assert!(is_fix("fix(ui): button"));
        assert!(is_fix("Hotfix for prod"));
        assert!(is_fix("perbaiki bug login"));
        assert!(!is_fix("prefix handling"));
    }

    #[test]
    fn desperate_beats_calm() {
        let calm = desperation_score("Refactor payment service to use the new client", 14);
        let desperate = desperation_score("FIX FIX FIX PLEASE!!!", 2);
        assert!(desperate > calm + 8, "{desperate} vs {calm}");
        // Night alone plus a repeated "and" is not desperation.
        assert!(desperation_score("feat(reports): filter Finance and Analytics by Client and Project", 2) < 4);
        assert_eq!(desperation_score("fix fix fix", 14), 4);
    }

    #[test]
    fn scores_the_mood_of_a_message() {
        assert_eq!(mood_score("feat: dark mode"), 1);
        assert_eq!(mood_score("finally works, shipped"), 2);
        assert_eq!(mood_score("fix fix fix PLEASE"), -2);
        assert_eq!(mood_score("fix: flaky test"), -2);
        assert_eq!(mood_score("feat: fix the login bug"), -1);
        assert_eq!(mood_score("update readme"), 0);
        assert_eq!(mood_score("akhirnya beres"), 2);
    }

    #[test]
    fn parses_co_authors() {
        let msg = "subject\n\nbody\n\nCo-authored-by: Ada Lovelace <ada@x.io>\nco-authored-by: Linus <l@x>";
        assert_eq!(co_authors(msg), vec!["Ada Lovelace", "Linus"]);
    }

    #[test]
    fn spots_bots() {
        assert!(is_bot("dependabot[bot]"));
        assert!(is_bot("renovate-bot"));
        assert!(!is_bot("Robot Builder Ann"));
        assert!(is_bot("Claude"));
        assert!(is_bot("Sisyphus"));
        assert!(!is_bot("Ampera Wijaya"));
    }
}
