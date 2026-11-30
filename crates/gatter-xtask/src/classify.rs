//! The path list of CI: a change whose every path is a planning or prose path passes without a
//! build or a test; a change that touches the docs site and no code builds the site only.

/// What a set of changed paths asks of CI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// Every path is a planning or prose path: CI passes without building or testing.
    PlanningOnly,
    /// At least one path is under `website/` and every other path is planning or prose: CI builds
    /// and checks the docs site (`pages.yml`) and skips the build and test of the code.
    DocsSite,
    /// At least one path is something else, or the set is empty: CI runs the full gate.
    Code,
}

impl Class {
    /// The word `gatter-xtask classify-paths` prints.
    pub fn as_str(self) -> &'static str {
        match self {
            Class::PlanningOnly => "planning-only",
            Class::DocsSite => "docs-site",
            Class::Code => "code",
        }
    }
}

/// A path of the built docs site: anything under `website/`, its `.md` and `.mdx` pages included.
pub fn is_docs_site_path(path: &str) -> bool {
    path.starts_with("website/")
}

/// A planning path (under `.engineering/`) or a prose path (`*.md`) outside the docs site. A `.md`
/// file under `crates/` counts as code, since a crate can include it in its build (`include_str!`,
/// `#[doc = include_str!(..)]`), and one under `website/` is a page of the docs site.
pub fn is_planning_path(path: &str) -> bool {
    if path.starts_with(".engineering/") {
        return true;
    }
    path.ends_with(".md") && !path.starts_with("crates/") && !is_docs_site_path(path)
}

/// The class of a set of changed paths, one per item as `git diff --name-only` prints them. Blank
/// items are skipped; an empty set is code, so a failed listing never skips the gate.
pub fn classify<'a, I: IntoIterator<Item = &'a str>>(paths: I) -> Class {
    let mut any = false;
    let mut site = false;
    for path in paths.into_iter().map(str::trim).filter(|p| !p.is_empty()) {
        if is_docs_site_path(path) {
            site = true;
        } else if !is_planning_path(path) {
            return Class::Code;
        }
        any = true;
    }
    match (any, site) {
        (false, _) => Class::Code,
        (true, true) => Class::DocsSite,
        (true, false) => Class::PlanningOnly,
    }
}
