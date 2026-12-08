//! Find git repositories below a root directory.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Directory names that never contain the user's own repos but can be huge.
const SKIP_DIRS: &[&str] =
    &["node_modules", "target", "vendor", "dist", "build", "Library", "Pods", "DerivedData", "__pycache__", "venv"];

#[derive(Debug, Clone)]
pub struct DiscoverOptions {
    pub max_depth: usize,
    /// Extra directory names to skip.
    pub skip: Vec<String>,
}

impl Default for DiscoverOptions {
    fn default() -> Self {
        Self { max_depth: 4, skip: Vec::new() }
    }
}

/// A repo found on disk with a human-friendly, unique name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundRepo {
    pub name: String,
    pub path: PathBuf,
}

/// Walk every root to `max_depth` and return every git work tree found.
///
/// A root counts when it is inside a repo. The walk does not descend into
/// repos it found, skips hidden folders, and follows no symlinks, so it
/// cannot loop. A repo reached from two roots is listed once.
pub fn find_repos<P: AsRef<Path>>(roots: &[P], opts: &DiscoverOptions) -> Vec<FoundRepo> {
    let mut found = Vec::new();
    let mut seen = HashSet::new();

    for root in roots {
        let root = root.as_ref();
        let before = found.len();
        walk(root, 0, opts, &mut found, &mut seen);
        // Run from a subfolder of a repo, use that repo. Only as a fallback, so a
        // dotfiles repo in $HOME does not swallow everything below it.
        if found.len() == before
            && let Some(top) = enclosing_repo(root)
            && seen.insert(canonical(&top))
        {
            found.push(top);
        }
    }

    found.sort();
    name_repos(found)
}

fn walk(dir: &Path, depth: usize, opts: &DiscoverOptions, found: &mut Vec<PathBuf>, seen: &mut HashSet<PathBuf>) {
    if is_repo(dir) {
        if seen.insert(canonical(dir)) {
            found.push(dir.to_path_buf());
        }
        return;
    }
    if depth >= opts.max_depth {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else { continue };
        if !kind.is_dir() {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') || SKIP_DIRS.contains(&name.as_ref()) || opts.skip.iter().any(|s| s == name.as_ref()) {
            continue;
        }
        walk(&entry.path(), depth + 1, opts, found, seen);
    }
}

fn is_repo(dir: &Path) -> bool {
    // `.git` is a folder in normal clones and a file in worktrees and submodules.
    dir.join(".git").exists()
}

fn enclosing_repo(dir: &Path) -> Option<PathBuf> {
    let dir = canonical(dir);
    dir.ancestors().find(|d| is_repo(d)).map(Path::to_path_buf)
}

fn canonical(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

/// Use the folder name, and add the parent folder when two repos share a name.
fn name_repos(paths: Vec<PathBuf>) -> Vec<FoundRepo> {
    let base = |p: &Path| p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned());
    let mut counts: HashMap<String, usize> = HashMap::new();
    for p in &paths {
        *counts.entry(base(p)).or_default() += 1;
    }
    paths
        .into_iter()
        .map(|path| {
            let name = base(&path);
            let name = if counts[&name] > 1 {
                match path.parent().and_then(Path::file_name) {
                    Some(parent) => format!("{}/{name}", parent.to_string_lossy()),
                    None => name,
                }
            } else {
                name
            };
            FoundRepo { name, path }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(root: &Path, rel: &str) {
        std::fs::create_dir_all(root.join(rel).join(".git")).unwrap();
    }

    #[test]
    fn finds_repos_and_skips_noise() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        mk(root, "a");
        mk(root, "work/b");
        mk(root, "other/b");
        mk(root, "node_modules/pkg");
        mk(root, ".hidden/c");
        mk(root, "a/nested");
        mk(root, "1/2/3/4/too-deep");

        let found = find_repos(&[root], &DiscoverOptions::default());
        let names: Vec<_> = found.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, vec!["a", "other/b", "work/b"]);
    }

    #[test]
    fn root_inside_repo_returns_that_repo() {
        let tmp = tempfile::tempdir().unwrap();
        mk(tmp.path(), "proj");
        std::fs::create_dir_all(tmp.path().join("proj/src/deep")).unwrap();
        let found = find_repos(&[tmp.path().join("proj/src/deep")], &DiscoverOptions::default());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "proj");
    }

    #[test]
    fn several_roots_share_one_list() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        mk(root, "work/api");
        mk(root, "side/api");
        mk(root, "side/blog");
        let roots = [root.join("work"), root.join("side"), root.join("side")];
        let found = find_repos(&roots, &DiscoverOptions::default());
        let names: Vec<_> = found.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, vec!["side/api", "blog", "work/api"]);
    }
}
