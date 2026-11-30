//! Both sides of the path list CI uses to skip the build for planning and prose changes.

use gatter_xtask::classify::{Class, classify, is_planning_path};

#[test]
fn a_planning_only_set_classifies_as_planning_only() {
    let paths = ["", ".engineering/planning/story/x.md", "README.md"];
    assert_eq!(classify(paths), Class::PlanningOnly);
    assert_eq!(classify(paths).as_str(), "planning-only");
}

#[test]
fn planning_and_prose_paths() {
    for path in [
        ".engineering/planning/story/x.md",
        ".engineering/project.yaml",
        ".engineering/evidence/story/x/run.json",
        "README.md",
        "AGENTS.md",
        "docs/design/gatter-v0.1.md",
    ] {
        assert!(
            is_planning_path(path),
            "{path} must be a planning or prose path"
        );
    }
}

#[test]
fn one_code_or_spec_path_makes_the_set_code() {
    for code in [
        "crates/x/src/lib.rs",
        "spec/x.yaml",
        "Taskfile.yml",
        ".github/workflows/check.yml",
    ] {
        let paths = [".engineering/planning/story/x.md", "README.md", code];
        assert_eq!(
            classify(paths),
            Class::Code,
            "{code} must make the set code"
        );
        assert_eq!(classify(paths).as_str(), "code");
    }
}

#[test]
fn paths_that_are_not_planning_or_prose() {
    for path in [
        "crates/x/src/lib.rs",
        "crates/x/README.md",
        "spec/x.yaml",
        "Taskfile.yml",
        ".github/workflows/check.yml",
        "Cargo.toml",
        "Cargo.lock",
        "rust-toolchain.toml",
        ".config/nextest.toml",
        "notes.MD",
        "x.md.rs",
        ".engineering",
        "\"docs/caf\\303\\251.md\"",
    ] {
        assert!(
            !is_planning_path(path),
            "{path} must not be a planning or prose path"
        );
    }
}

#[test]
fn an_empty_set_is_code() {
    assert_eq!(classify(["", "  "]), Class::Code);
    assert_eq!(classify(std::iter::empty()), Class::Code);
}
