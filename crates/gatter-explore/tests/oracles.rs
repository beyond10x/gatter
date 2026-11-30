//! Oracles in exploration (rule `explore`, rule `oracle`): every declared outcome of every
//! opaque instance is one more input dimension of a tick, never `absent`, under
//! `explore_input_limit`; a trace tick names the answers as `<path>.oracle`.

use std::collections::BTreeMap;

use gatter_core::{Command, Literal, PropertyVerdict, Value, check_document, evaluate, step};
use gatter_explore::{ExploreError, explore};

use crate::support::{circuit, spec_composite};

const LLM_ROUTE: &str = "examples/llm-route.yaml";

#[test]
fn exploring_llm_route_gives_what_the_file_states() {
    let document = spec_composite(LLM_ROUTE);
    let section = document.explore.clone().expect("llm-route.yaml explores");
    let expected = section
        .expect
        .expect("llm-route.yaml states what explore gives");
    let circuit = check_document(&document).unwrap_or_else(|refusal| panic!("{refusal}"));
    let exploration =
        explore(&circuit, section.bound).unwrap_or_else(|refusal| panic!("{refusal}"));
    let expect = exploration.expect();
    assert_eq!(expect, expected);
    assert_eq!(expect.combinations, Some(120));
    assert_eq!(exploration.combinations(), 120);
}

/// The failing trace of `routed_request_is_served` names the inputs, then each answer under
/// `<path>.oracle` in the order of rule `nest`, and replays through `step` to the failure.
#[test]
fn the_llm_route_trace_names_the_answers_and_replays() {
    let document = spec_composite(LLM_ROUTE);
    let bound = document.explore.as_ref().expect("explores").bound;
    let circuit = check_document(&document).unwrap_or_else(|refusal| panic!("{refusal}"));
    let exploration = explore(&circuit, bound).unwrap_or_else(|refusal| panic!("{refusal}"));
    let expect = exploration.expect();
    let trace = expect
        .properties
        .iter()
        .find(|result| result.name == "routed_request_is_served")
        .and_then(|result| result.trace.clone())
        .expect("routed_request_is_served fails");
    for tick in &trace {
        let keys: Vec<&str> = tick.iter().map(|(key, _)| key.as_str()).collect();
        assert_eq!(keys, ["client", "account", "harness.oracle", "llm.oracle"]);
    }
    let outcome = exploration
        .properties()
        .iter()
        .find(|outcome| outcome.name == "routed_request_is_served")
        .expect("a verdict");
    let values = outcome.failure.clone().expect("a failing trace");
    let property = circuit
        .properties()
        .iter()
        .find(|property| property.name == "routed_request_is_served")
        .expect("the property");
    let (last, prefix) = values.split_last().expect("a trace has a tick");
    let mut state = circuit.initial_state();
    for inputs in prefix {
        assert!(property.holds(&evaluate(&circuit, &state, inputs), &state));
        state = step(&circuit, &state, inputs)
            .expect("no learned node faults")
            .1;
    }
    assert!(!property.holds(&evaluate(&circuit, &state, last), &state));
}

/// One harness run and one model call, each outcome of each a property that fails exactly when
/// the instance gives it, and one property that fails when either output is `absent`.
const TWO_ORACLES: &str = "\
format: gatter/1
composite:
  name: two
  summary: A harness run and a model call side by side.
  inputs:
    - {name: go, type: bool}
  outputs:
    - {name: run, type: {enum: [completed, budget, killed, error, steer-halt]}}
    - {name: call, type: {enum: [answer, tool_call, refusal, error]}}
  instances:
    - name: route
      kind: map
      params:
        from: bool
        to: {enum: [pass_through, translate]}
        table:
          - {in: false, out: translate}
          - {in: true, out: pass_through}
    - name: key
      kind: map
      params:
        from: bool
        to: {enum: [api_key, keyless, subscription]}
        table:
          - {in: false, out: api_key}
          - {in: true, out: subscription}
    - name: plain
      kind: map
      params:
        from: bool
        to: {enum: [api_key, keyless]}
        table:
          - {in: false, out: api_key}
          - {in: true, out: keyless}
    - {name: h, kind: harness_node}
    - {name: l, kind: llm_node}
  connections:
    - {from: go, to: route.a}
    - {from: go, to: key.a}
    - {from: go, to: plain.a}
    - {from: route.z, to: h.route}
    - {from: key.z, to: h.account}
    - {from: plain.z, to: l.account}
    - {from: h.outcome, to: run}
    - {from: l.outcome, to: call}
  properties:
    - {name: h-completed, summary: Never completed., invariant: {ne: [run, completed]}}
    - {name: h-budget, summary: Never budget., invariant: {ne: [run, budget]}}
    - {name: h-killed, summary: Never killed., invariant: {ne: [run, killed]}}
    - {name: h-error, summary: Never error., invariant: {ne: [run, error]}}
    - {name: h-steer-halt, summary: Never steer-halt., invariant: {ne: [run, steer-halt]}}
    - {name: l-answer, summary: Never answer., invariant: {ne: [call, answer]}}
    - {name: l-tool_call, summary: Never tool_call., invariant: {ne: [call, tool_call]}}
    - {name: l-refusal, summary: Never refusal., invariant: {ne: [call, refusal]}}
    - {name: l-error, summary: Never error., invariant: {ne: [call, error]}}
    - name: never-absent
      summary: Exploration never answers absent.
      invariant: {all: [{ne: [run, absent]}, {ne: [call, absent]}]}
";

/// The story's count: exploration enumerates every declared outcome of each oracle, 5 of the
/// harness and 4 of the model call, and never `absent`; the combinations of a tick are the
/// input's 2 values times 5 times 4.
#[test]
fn exploration_enumerates_every_declared_outcome_of_each_oracle() {
    let circuit = circuit(TWO_ORACLES);
    let exploration = explore(&circuit, 1).unwrap_or_else(|refusal| panic!("{refusal}"));
    assert_eq!(exploration.combinations(), 2 * 5 * 4);
    let expect = exploration.expect();
    assert_eq!(expect.combinations, Some(40));
    let mut enumerated: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for result in &expect.properties {
        if result.name == "never-absent" {
            assert_eq!(
                result.verdict,
                PropertyVerdict::Holds,
                "no answer is absent"
            );
            continue;
        }
        assert_eq!(result.verdict, PropertyVerdict::Fails, "{}", result.name);
        let (oracle, outcome) = result.name.as_str().split_at(1);
        let last = result
            .trace
            .as_ref()
            .and_then(|trace| trace.last())
            .expect("a failing trace");
        let key = format!("{oracle}.oracle");
        assert_eq!(
            last.get(&key),
            Some(&Literal::Word(outcome.trim_start_matches('-').to_owned())),
            "{}",
            result.name
        );
        enumerated
            .entry(key)
            .or_default()
            .push(outcome.trim_start_matches('-').to_owned());
    }
    let counts: Vec<(&str, usize)> = enumerated
        .iter()
        .map(|(key, outcomes)| (key.as_str(), outcomes.len()))
        .collect();
    assert_eq!(counts, [("h.oracle", 5), ("l.oracle", 4)]);
}

/// Rule `explore`: the answers are the least significant dimensions, the last instance's the
/// least; the first combination is the first value of every input and every oracle.
#[test]
fn the_answers_follow_the_inputs_in_combination_order() {
    let circuit = circuit(TWO_ORACLES);
    let exploration = explore(&circuit, 1).unwrap_or_else(|refusal| panic!("{refusal}"));
    let first = exploration
        .properties()
        .iter()
        .find(|outcome| outcome.name == "h-completed")
        .and_then(|outcome| outcome.failure.clone())
        .expect("fails");
    let variant = |text: &str| Value::Variant(gatter_core::Name::new(text).expect("a name"));
    assert_eq!(
        first,
        [vec![Value::False, variant("completed"), variant("answer")]]
    );
    let second = exploration
        .properties()
        .iter()
        .find(|outcome| outcome.name == "l-tool_call")
        .and_then(|outcome| outcome.failure.clone())
        .expect("fails");
    assert_eq!(
        second,
        [vec![
            Value::False,
            variant("completed"),
            variant("tool_call")
        ]]
    );
}

#[test]
fn refusals_explore_oracles_too_large_names_the_answer_past_the_limit() {
    let document = spec_composite("refusals/explore-oracles-too-large.yaml");
    let expected = document.refuse.clone().expect("a refusal document");
    assert_eq!(expected.command, Command::Explore);
    let bound = document.explore.as_ref().expect("explores").bound;
    let circuit = check_document(&document).unwrap_or_else(|refusal| panic!("{refusal}"));
    let Err(ExploreError::Refused(refusal)) = explore(&circuit, bound) else {
        panic!("not refused");
    };
    assert_eq!((refusal.word, refusal.at), (expected.word, expected.at));
    assert!(
        refusal.detail.contains("more than 4,096") && refusal.detail.contains("`fleet/h5.oracle`"),
        "{}",
        refusal.detail
    );
    let four = spec_composite("refusals/explore-oracles-too-large.yaml");
    let mut four = four;
    four.composite
        .instances
        .retain(|instance| instance.name != "h5");
    four.composite.connections.retain(|connection| {
        !connection.to.starts_with("h5.") && !connection.from.starts_with("h5.")
    });
    four.composite.connections.push(gatter_core::Connection {
        from: "h4.outcome".to_owned(),
        to: "outcome".to_owned(),
    });
    four.refuse = None;
    let circuit = check_document(&four).unwrap_or_else(|refusal| panic!("{refusal}"));
    assert_eq!(
        gatter_explore::require_input_limit(&circuit).expect("at the limit"),
        3750
    );
}
