//! The acceptance of the slice: `gatter check`, `run`, `explore` and `search` over
//! `spec/examples/confirm.yaml` exit 0 and print what the file states.

use gatter_core::{CheckExpect, Document, ExploreExpect, SearchExpect, read};

use crate::support::{Passed, gatter_on, spec_composite, spec_files, spec_text};

const CONFIRM: &str = "examples/confirm.yaml";

#[test]
fn check_prints_the_obligations_the_file_states() {
    let expected = spec_composite(CONFIRM)
        .check
        .expect("confirm.yaml states what check gives")
        .expect;
    let printed: CheckExpect = gatter_on("check", CONFIRM, &[]).parsed("gatter check");
    assert_eq!(printed, expected);
}

#[test]
fn run_passes_every_scenario_of_the_file_in_order() {
    let expected: Vec<String> = spec_composite(CONFIRM)
        .composite
        .scenarios
        .iter()
        .map(|scenario| scenario.name.to_string())
        .collect();
    assert_eq!(expected.len(), 3);
    let printed: Passed = gatter_on("run", CONFIRM, &[]).parsed("gatter run");
    assert_eq!(printed.scenarios, expected);
}

#[test]
fn run_passes_the_scenarios_of_every_atom() {
    let atoms = spec_files("atoms");
    assert_eq!(atoms.len(), 5, "{atoms:?}");
    for atom in &atoms {
        let expected: Vec<String> = match read(&spec_text(atom)) {
            Ok(Document::Kind(kind)) => kind
                .scenarios
                .iter()
                .map(|scenario| scenario.name.to_string())
                .collect(),
            other => panic!("spec/{atom} is no kind declaration: {other:?}"),
        };
        assert!(!expected.is_empty(), "spec/{atom} has no scenario");
        let printed: Passed = gatter_on("run", atom, &[]).parsed(&format!("gatter run {atom}"));
        assert_eq!(printed.scenarios, expected, "spec/{atom}");
    }
}

#[test]
fn explore_prints_the_exploration_the_file_states() {
    let expected = spec_composite(CONFIRM)
        .explore
        .expect("confirm.yaml explores")
        .expect
        .expect("confirm.yaml states what explore gives");
    let printed: ExploreExpect = gatter_on("explore", CONFIRM, &[]).parsed("gatter explore");
    assert_eq!(printed, expected);
}

#[test]
fn search_prints_the_table_the_file_states() {
    let expected = spec_composite(CONFIRM)
        .search
        .expect("confirm.yaml searches")
        .expect
        .expect("confirm.yaml states what search gives");
    let printed: SearchExpect = gatter_on("search", CONFIRM, &[]).parsed("gatter search");
    assert_eq!(printed, expected);
}
