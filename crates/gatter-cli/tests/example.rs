//! The acceptance of the slice and of nesting: `gatter check`, `run`, `explore` and `search` over
//! `spec/examples/confirm.yaml`, and `check`, `run` and `explore` over
//! `spec/examples/nested.yaml`, exit 0 and print what the file states; `run` passes every atom.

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
    assert_eq!(atoms.len(), 25, "{atoms:?}");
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

/// The behaviour tree of every behaviour-tree atom: `gatter check` prints the obligations the
/// file states and `gatter run` exits 0 with every scenario passed in order.
#[test]
fn check_and_run_pass_the_behaviour_tree_example() {
    const TREE: &str = "examples/behaviour-tree.yaml";
    let document = spec_composite(TREE);
    let check = document
        .check
        .expect("behaviour-tree.yaml states what check gives")
        .expect;
    let printed: CheckExpect = gatter_on("check", TREE, &[]).parsed("gatter check tree");
    assert_eq!(printed, check);
    let expected: Vec<String> = document
        .composite
        .scenarios
        .iter()
        .map(|scenario| scenario.name.to_string())
        .collect();
    assert_eq!(expected.len(), 5);
    let printed: Passed = gatter_on("run", TREE, &[]).parsed("gatter run tree");
    assert_eq!(printed.scenarios, expected);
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

const NESTED: &str = "examples/nested.yaml";

/// Composites nested two levels: `gatter check`, `run` and `explore` exit 0 and print what
/// the file states.
#[test]
fn every_command_prints_what_the_nested_example_states() {
    let document = spec_composite(NESTED);
    let check = document
        .check
        .clone()
        .expect("nested.yaml states what check gives")
        .expect;
    let printed: CheckExpect = gatter_on("check", NESTED, &[]).parsed("gatter check nested");
    assert_eq!(printed, check);
    let scenarios: Vec<String> = document
        .composite
        .scenarios
        .iter()
        .map(|scenario| scenario.name.to_string())
        .collect();
    assert_eq!(scenarios.len(), 3);
    let printed: Passed = gatter_on("run", NESTED, &[]).parsed("gatter run nested");
    assert_eq!(printed.scenarios, scenarios);
    let explore = document
        .explore
        .and_then(|section| section.expect)
        .expect("nested.yaml states what explore gives");
    let printed: ExploreExpect = gatter_on("explore", NESTED, &[]).parsed("gatter explore nested");
    assert_eq!(printed, explore);
}

const LLM_ROUTE: &str = "examples/llm-route.yaml";

/// The acceptance of `story:llm-route-selection-circuit`: `gatter check`, `run` and `explore`
/// over the route choice exit 0 and print what the file states, `combinations` and the
/// `<path>.oracle` keys of the trace included.
#[test]
fn every_command_prints_what_the_llm_route_example_states() {
    let document = spec_composite(LLM_ROUTE);
    let check = document
        .check
        .clone()
        .expect("llm-route.yaml states what check gives")
        .expect;
    let printed: CheckExpect = gatter_on("check", LLM_ROUTE, &[]).parsed("gatter check llm-route");
    assert_eq!(printed, check);
    let scenarios: Vec<String> = document
        .composite
        .scenarios
        .iter()
        .map(|scenario| scenario.name.to_string())
        .collect();
    assert_eq!(scenarios.len(), 5);
    let printed: Passed = gatter_on("run", LLM_ROUTE, &[]).parsed("gatter run llm-route");
    assert_eq!(printed.scenarios, scenarios);
    let explore = document
        .explore
        .and_then(|section| section.expect)
        .expect("llm-route.yaml states what explore gives");
    let run = gatter_on("explore", LLM_ROUTE, &[]);
    let printed: ExploreExpect = run.parsed("gatter explore llm-route");
    assert_eq!(printed, explore);
    assert_eq!(printed.combinations, Some(120));
    assert!(
        run.stdout.contains("harness.oracle: budget") && run.stdout.contains("llm.oracle: answer"),
        "{}",
        run.stdout
    );
}
