//! The path list of CI: a change whose every path is a planning or prose path passes without a
//! build or a test.

/// What a set of changed paths asks of CI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// Every path is a planning or prose path: CI passes without building or testing.
    PlanningOnly,
    /// At least one path is something else, or the set is empty: CI runs the full gate.
    Code,
}

impl Class {
    /// The word `gatter-xtask classify-paths` prints.
    pub fn as_str(self) -> &'static str {
        match self {
            Class::PlanningOnly => "planning-only",
            Class::Code => "code",
        }
    }
}

/// A planning path (under `.engineering/`) or a prose path (`*.md`). The repository has no built
/// docs site. A `.md` file under `crates/` counts as code, since a crate can include it in its
/// build (`include_str!`, `#[doc = include_str!(..)]`).
pub fn is_planning_path(path: &str) -> bool {
    if path.starts_with(".engineering/") {
        return true;
    }
    path.ends_with(".md") && !path.starts_with("crates/")
}

/// The class of a set of changed paths, one per item as `git diff --name-only` prints them. Blank
/// items are skipped; an empty set is code, so a failed listing never skips the gate.
pub fn classify<'a, I: IntoIterator<Item = &'a str>>(paths: I) -> Class {
    let mut any = false;
    for path in paths.into_iter().map(str::trim).filter(|p| !p.is_empty()) {
        if !is_planning_path(path) {
            return Class::Code;
        }
        any = true;
    }
    if any {
        Class::PlanningOnly
    } else {
        Class::Code
    }
}
