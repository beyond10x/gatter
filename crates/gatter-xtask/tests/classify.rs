//! Both sides of the path list CI uses to skip the build for planning and prose changes.

use gatter_xtask::classify::{Class, classify, is_docs_site_path, is_planning_path};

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
fn docs_site_paths() {
    for path in [
        "website/docs/concepts.md",
        "website/docs/examples/confirm.mdx",
        "website/src/components/CircuitPlayer.tsx",
        "website/data/examples/confirm/circuit.json",
        "website/package.json",
    ] {
        assert!(is_docs_site_path(path), "{path} must be a docs-site path");
        assert!(
            !is_planning_path(path),
            "{path} must not be a planning or prose path"
        );
    }
    for path in [
        "README.md",
        ".engineering/planning/story/x.md",
        "crates/gatter-docs/src/lib.rs",
        "websites/x.md",
        "website",
    ] {
        assert!(
            !is_docs_site_path(path),
            "{path} must not be a docs-site path"
        );
    }
}

#[test]
fn a_set_with_a_docs_site_path_and_no_code_is_docs_site() {
    let paths = [
        ".engineering/planning/story/x.md",
        "README.md",
        "website/docs/index.md",
    ];
    assert_eq!(classify(paths), Class::DocsSite);
    assert_eq!(classify(paths).as_str(), "docs-site");
    assert_eq!(classify(["website/src/pages/index.tsx"]), Class::DocsSite);
}

#[test]
fn a_set_with_a_docs_site_path_and_code_is_code() {
    let paths = ["website/docs/index.md", "crates/gatter-docs/src/site.rs"];
    assert_eq!(classify(paths), Class::Code);
    let paths = [
        "spec/examples/confirm.yaml",
        "website/data/examples/confirm/circuit.json",
    ];
    assert_eq!(classify(paths), Class::Code);
}

#[test]
fn an_empty_set_is_code() {
    assert_eq!(classify(["", "  "]), Class::Code);
    assert_eq!(classify(std::iter::empty()), Class::Code);
}
