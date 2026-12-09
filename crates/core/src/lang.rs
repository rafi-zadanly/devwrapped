//! File classification for line counts and the language journey.

/// Lockfiles and generated files that would drown out real work.
const EXCLUDED_FILES: &[&str] = &[
    "cargo.lock",
    "package-lock.json",
    "npm-shrinkwrap.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "bun.lockb",
    "bun.lock",
    "composer.lock",
    "gemfile.lock",
    "poetry.lock",
    "pipfile.lock",
    "uv.lock",
    "go.sum",
    "mix.lock",
    "pubspec.lock",
    "podfile.lock",
    "flake.lock",
    "packages.lock.json",
    "deno.lock",
];

const EXCLUDED_SUFFIXES: &[&str] = &[
    ".min.js",
    ".min.css",
    ".map",
    ".snap",
    ".svg",
    ".lock",
    ".po",
    ".pot",
    ".csv",
    ".tsv",
    ".ipynb",
    ".pbxproj",
    ".pb.go",
    "_pb2.py",
    ".g.dart",
    ".freezed.dart",
    ".designer.cs",
];

/// Folders that hold build output or third-party code when they get committed.
const EXCLUDED_DIRS: &[&str] = &[
    "node_modules",
    "vendor",
    "dist",
    "build",
    "out",
    "coverage",
    "target",
    "__generated__",
    "generated",
    "third_party",
    "bower_components",
    "venv",
    "site-packages",
    "pods",
];

/// Hidden folders hold tool state and copied-in files (`.yarn`, `.next`,
/// agent skill packs); CI config is the exception people write by hand.
const KEPT_HIDDEN_DIRS: &[&str] = &[".github", ".gitlab", ".circleci"];

/// A single file changing by more lines than this in one commit is almost
/// always generated, vendored or a data dump, not something a person typed.
pub const MAX_LINES_PER_FILE: u64 = 5_000;
/// A commit changing more lines than this is an import, a scaffold or a mass
/// move, so its line counts are left out.
pub const MAX_LINES_PER_COMMIT: u64 = 10_000;

/// True if a path should not count toward lines added or deleted.
pub fn is_excluded(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    let mut parts = lower.rsplit('/');
    let file = parts.next().unwrap_or(&lower);
    EXCLUDED_FILES.contains(&file)
        || EXCLUDED_SUFFIXES.iter().any(|s| file.ends_with(s))
        || parts.any(|dir| EXCLUDED_DIRS.contains(&dir) || (dir.starts_with('.') && !KEPT_HIDDEN_DIRS.contains(&dir)))
}

/// Map a path to a language name by its extension or well-known file name.
pub fn language_of(path: &str) -> Option<&'static str> {
    let file = path.rsplit('/').next().unwrap_or(path);
    match file {
        "Dockerfile" | "Containerfile" => return Some("Docker"),
        "Makefile" | "makefile" | "GNUmakefile" => return Some("Make"),
        _ => {}
    }
    let ext = file.rsplit_once('.')?.1.to_ascii_lowercase();
    Some(match ext.as_str() {
        "rs" => "Rust",
        "ts" | "tsx" | "mts" | "cts" => "TypeScript",
        "js" | "jsx" | "mjs" | "cjs" => "JavaScript",
        "py" | "pyi" => "Python",
        "go" => "Go",
        "java" => "Java",
        "kt" | "kts" => "Kotlin",
        "swift" => "Swift",
        "c" | "h" => "C",
        "cc" | "cpp" | "cxx" | "hpp" | "hh" | "hxx" => "C++",
        "cs" => "C#",
        "rb" => "Ruby",
        "php" => "PHP",
        "dart" => "Dart",
        "ex" | "exs" => "Elixir",
        "erl" | "hrl" => "Erlang",
        "hs" => "Haskell",
        "ml" | "mli" => "OCaml",
        "scala" | "sc" => "Scala",
        "clj" | "cljs" | "cljc" | "edn" => "Clojure",
        "lua" => "Lua",
        "zig" => "Zig",
        "nim" => "Nim",
        "r" => "R",
        "jl" => "Julia",
        "sh" | "bash" | "zsh" | "fish" => "Shell",
        "ps1" => "PowerShell",
        "sql" => "SQL",
        "html" | "htm" => "HTML",
        "css" | "scss" | "sass" | "less" => "CSS",
        "vue" => "Vue",
        "svelte" => "Svelte",
        "astro" => "Astro",
        "md" | "mdx" | "markdown" => "Markdown",
        "tf" | "hcl" => "Terraform",
        "nix" => "Nix",
        "sol" => "Solidity",
        "proto" => "Protobuf",
        "graphql" | "gql" => "GraphQL",
        "yml" | "yaml" => "YAML",
        "toml" => "TOML",
        "json" => "JSON",
        _ => return None,
    })
}

/// Config and data formats count toward lines but not toward the language story.
pub fn is_programming_language(language: &str) -> bool {
    !matches!(language, "YAML" | "TOML" | "JSON" | "Markdown")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excludes_lockfiles() {
        assert!(is_excluded("Cargo.lock"));
        assert!(is_excluded("web/package-lock.json"));
        assert!(is_excluded("dist/app.min.js"));
        assert!(!is_excluded("src/lock.rs"));
        assert!(is_excluded("web/dist/app.js"));
        assert!(!is_excluded("src/distance.rs"));
        assert!(!is_excluded("dist.rs"));
    }

    #[test]
    fn excludes_hidden_folders_and_generated_files_but_not_ci() {
        assert!(is_excluded(".agents/skills/seo/SKILL.md"));
        assert!(is_excluded("web/.next/server/page.js"));
        assert!(!is_excluded(".github/workflows/ci.yml"));
        assert!(!is_excluded(".gitignore"));
        assert!(is_excluded("addons/sale/i18n/id.po"));
        assert!(is_excluded("api/user.pb.go"));
        assert!(is_excluded("data/cities.csv"));
    }

    #[test]
    fn detects_languages() {
        assert_eq!(language_of("src/main.rs"), Some("Rust"));
        assert_eq!(language_of("app/Page.TSX"), Some("TypeScript"));
        assert_eq!(language_of("Dockerfile"), Some("Docker"));
        assert_eq!(language_of("LICENSE"), None);
    }
}
