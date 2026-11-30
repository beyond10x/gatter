//! `NonFiniteType`: exploration refuses a circuit with a port or state of a type that is not
//! finite, at the first such port in the order of rule `explore`.

use gatter_core::{Command, RefusalWord, check};
use gatter_explore::{ExploreError, explore};

use crate::support::{circuit, spec_composite};

fn refusal_at(text: &str) -> (RefusalWord, String) {
    match explore(&circuit(text), 4) {
        Ok(exploration) => panic!("explored: {exploration:?}"),
        Err(ExploreError::Broken(error)) => panic!("{error}"),
        Err(ExploreError::Refused(refusal)) => (refusal.word, refusal.at),
    }
}

#[test]
fn refusals_non_finite_is_refused_with_its_word_and_path() {
    let document = spec_composite("refusals/non-finite.yaml");
    let expected = document
        .refuse
        .clone()
        .expect("a refusal document names its refusal");
    assert_eq!(expected.command, Command::Explore);
    let bound = document.explore.expect("the document explores").bound;
    let circuit = check(&document.composite).unwrap_or_else(|refusal| panic!("{refusal}"));
    match explore(&circuit, bound) {
        Ok(exploration) => panic!("explore admits spec/refusals/non-finite.yaml: {exploration:?}"),
        Err(ExploreError::Broken(error)) => panic!("{error}"),
        Err(ExploreError::Refused(refusal)) => assert_eq!(
            (refusal.word, refusal.at),
            (expected.word, expected.at),
            "{}",
            refusal.detail
        ),
    }
}

/// Two text registers that feed each other: no exposed port, so the first port of the order is
/// the first instance's input.
const RING: &str = r"
format: gatter/1
composite:
  name: ring
  summary: Two text registers feeding each other.
  inputs: []
  outputs: []
  instances:
    - {name: a, kind: register, params: {t: text, init: absent}}
    - {name: b, kind: register, params: {t: text, init: absent}}
  connections:
    - {from: b.q, to: a.d}
    - {from: a.q, to: b.d}
";

#[test]
fn an_instance_input_is_named_as_an_instance_port() {
    assert_eq!(
        refusal_at(RING),
        (RefusalWord::NonFiniteType, "ring/a.d".to_owned())
    );
}

#[test]
fn an_exposed_output_comes_before_every_instance_port() {
    let text = RING
        .replace(
            "inputs: []",
            "inputs:\n    - {name: tick, type: bool}",
        )
        .replace(
            "outputs: []",
            "outputs:\n    - {name: flag, type: bool}\n    - {name: last, type: text}",
        )
        .replace(
            "    - {name: b, kind: register",
            "    - {name: n, kind: not, params: {t: bool}}\n    - {name: b, kind: register",
        )
        .replace(
            "    - {from: a.q, to: b.d}",
            "    - {from: a.q, to: b.d}\n    - {from: tick, to: n.a}\n    - {from: n.z, to: flag}\n    - {from: a.q, to: last}",
        );
    assert_eq!(
        refusal_at(&text),
        (RefusalWord::NonFiniteType, "ring.last".to_owned())
    );
}

#[test]
fn a_finite_circuit_is_not_refused() {
    let text = RING.replace("t: text", "t: bool");
    assert!(explore(&circuit(&text), 4).is_ok());
}
