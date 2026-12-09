//! The guided run's last answers, offered as the defaults next time. They stay
//! in the config folder on this machine.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Answers {
    pub roots: Vec<String>,
    pub span: String,
    pub emails: Vec<String>,
    pub github: bool,
    pub gitlab: Vec<String>,
    pub make: Vec<String>,
    pub themes: Vec<String>,
    pub privacy: String,
    pub blocklist: Vec<String>,
    pub handle: String,
    pub gif: Option<bool>,
    pub video: Option<bool>,
    pub save_json: Option<bool>,
    pub open: Option<bool>,
}

/// `$XDG_CONFIG_HOME/gitreel/answers.json`, `%APPDATA%\gitreel\answers.json`
/// or `~/.config/gitreel/answers.json`.
pub fn path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))
        .or_else(|| std::env::home_dir().map(|h| h.join(".config")))?;
    Some(base.join("gitreel").join("answers.json"))
}

/// A missing or unreadable file means no defaults, never an error.
pub fn load(path: &Path) -> Answers {
    std::fs::read_to_string(path).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

pub fn save(path: &Path, answers: &Answers) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    }
    std::fs::write(path, serde_json::to_string_pretty(answers)? + "\n")
        .with_context(|| format!("cannot write {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_round_trip_and_survive_a_broken_file() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("gitreel").join("answers.json");
        assert_eq!(load(&file), Answers::default());
        let answers = Answers { emails: vec!["a@x.com".into()], gif: Some(false), ..Answers::default() };
        save(&file, &answers).unwrap();
        assert_eq!(load(&file), answers);
        std::fs::write(&file, "{ not json").unwrap();
        assert_eq!(load(&file), Answers::default());
        std::fs::write(&file, r#"{"handle":"@ada","future_field":1}"#).unwrap();
        assert_eq!(load(&file).handle, "@ada");
    }
}
