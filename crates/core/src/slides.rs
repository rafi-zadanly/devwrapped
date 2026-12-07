//! The story: which slides exist, which have enough data, and what each one reveals.

use serde::Serialize;

use crate::model::Wrapped;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SlideKind {
    Commits,
    Rhythm,
    Words,
    Heatmap,
    Habits,
    Moments,
    Churn,
    Shipping,
    Repos,
    Languages,
    Collaborators,
    FunFacts,
    Archetype,
}

impl SlideKind {
    /// Story order. The archetype is the finale.
    pub const ALL: [SlideKind; 13] = [
        SlideKind::Commits,
        SlideKind::Rhythm,
        SlideKind::Words,
        SlideKind::Heatmap,
        SlideKind::Habits,
        SlideKind::Moments,
        SlideKind::Churn,
        SlideKind::Shipping,
        SlideKind::Repos,
        SlideKind::Languages,
        SlideKind::Collaborators,
        SlideKind::FunFacts,
        SlideKind::Archetype,
    ];

    pub fn id(self) -> &'static str {
        match self {
            SlideKind::Commits => "commits",
            SlideKind::Rhythm => "rhythm",
            SlideKind::Moments => "moments",
            SlideKind::Shipping => "shipping",
            SlideKind::FunFacts => "fun-facts",
            SlideKind::Words => "words",
            SlideKind::Heatmap => "heatmap",
            SlideKind::Habits => "habits",
            SlideKind::Churn => "churn",
            SlideKind::Repos => "repos",
            SlideKind::Languages => "languages",
            SlideKind::Collaborators => "collaborators",
            SlideKind::Archetype => "archetype",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            SlideKind::Commits => "Year in commits",
            SlideKind::Rhythm => "Month by month",
            SlideKind::Moments => "Big moments",
            SlideKind::Shipping => "Shipped",
            SlideKind::FunFacts => "Fun facts",
            SlideKind::Words => "Favorite word",
            SlideKind::Heatmap => "Heatmap",
            SlideKind::Habits => "Time habits",
            SlideKind::Churn => "Deleted vs written",
            SlideKind::Repos => "Favorite & abandoned repos",
            SlideKind::Languages => "Language journey",
            SlideKind::Collaborators => "Collaborators",
            SlideKind::Archetype => "Archetype",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.id() == id)
    }

    /// True when the data can tell this slide's story.
    pub fn is_available(self, w: &Wrapped) -> bool {
        if w.totals.commits == 0 {
            return false;
        }
        match self {
            SlideKind::Commits | SlideKind::Heatmap | SlideKind::Habits | SlideKind::Archetype => true,
            SlideKind::Words => w.words.favorite.is_some() || w.words.fix_commits > 0,
            SlideKind::Churn => w.churn.total.added + w.churn.total.deleted > 0,
            SlideKind::Repos => w.repos.favorite.is_some(),
            SlideKind::Languages => !w.languages.top.is_empty(),
            SlideKind::Collaborators => !w.collaborators.co_authors.is_empty() || !w.collaborators.teammates.is_empty(),
            SlideKind::Rhythm => w.rhythm.by_month.iter().filter(|&&n| n > 0).count() >= 2,
            SlideKind::Moments => {
                let m = &w.moments;
                m.big_bang.is_some() || m.purge.is_some() || m.hot_file.is_some()
            }
            SlideKind::Shipping => {
                let s = &w.shipping;
                s.new_projects > 0 || s.releases > 0 || !s.types.is_empty()
            }
            // One odd fact is trivia; two make a slide.
            SlideKind::FunFacts => fun_fact_count(w) >= 2,
        }
    }

    /// Private details this slide would show, for the export confirmation.
    pub fn sensitive_details(self, w: &Wrapped) -> Vec<Sensitive> {
        let mut out = Vec::new();
        let mut moment = |m: &Option<crate::model::CommitMoment>| {
            if let Some(m) = m {
                out.push(Sensitive::Message(m.subject.clone()));
                if let Some(r) = &m.repo {
                    out.push(Sensitive::RepoName(r.clone()));
                }
            }
        };
        match self {
            SlideKind::Words => moment(&w.words.desperate),
            SlideKind::Habits => moment(&w.habits.latest_night),
            SlideKind::Repos => {
                for r in w.repos.favorite.iter().chain(w.repos.abandoned.iter()) {
                    out.push(Sensitive::RepoName(r.name.clone()));
                }
            }
            SlideKind::Collaborators => {
                for p in w.collaborators.co_authors.iter().chain(w.collaborators.teammates.iter()).take(3) {
                    out.push(Sensitive::Person(p.name.clone()));
                }
            }
            SlideKind::Moments => {
                for big in w.moments.big_bang.iter().chain(w.moments.purge.iter()) {
                    out.extend(big.subject.clone().map(Sensitive::Message));
                    out.extend(big.repo.clone().map(Sensitive::RepoName));
                }
                if let Some(hot) = &w.moments.hot_file {
                    out.push(Sensitive::File(hot.path.clone()));
                }
            }
            SlideKind::Shipping => {
                out.extend(w.shipping.new_project_names.iter().take(3).cloned().map(Sensitive::RepoName));
            }
            SlideKind::Commits
            | SlideKind::Rhythm
            | SlideKind::Heatmap
            | SlideKind::Churn
            | SlideKind::Languages
            | SlideKind::FunFacts
            | SlideKind::Archetype => {}
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sensitive {
    Message(String),
    RepoName(String),
    Person(String),
    File(String),
}

impl std::fmt::Display for Sensitive {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Sensitive::Message(m) => write!(f, "commit message “{m}”"),
            Sensitive::RepoName(r) => write!(f, "repo name “{r}”"),
            Sensitive::Person(p) => write!(f, "name “{p}”"),
            Sensitive::File(p) => write!(f, "file path “{p}”"),
        }
    }
}

/// How many fun facts are worth showing.
pub fn fun_fact_count(w: &Wrapped) -> usize {
    let f = &w.fun;
    [f.rapid_fire.is_some(), f.time_zones >= 2, f.reverts > 0, f.wips > 0, !f.special_days.is_empty()]
        .into_iter()
        .filter(|&shown| shown)
        .count()
}

/// Slides with enough data, in story order.
pub fn available(w: &Wrapped) -> Vec<SlideKind> {
    SlideKind::ALL.into_iter().filter(|k| k.is_available(w)).collect()
}
