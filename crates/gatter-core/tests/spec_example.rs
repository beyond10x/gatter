//! The examples of `spec/examples/`: `check` admits each with the obligations it states, and
//! every scenario passes through `step`.

use gatter_core::{check, check_document, run_scenario};

use crate::support::spec_composite;

#[test]
fn examples_confirm() {
    let document = spec_composite("examples/confirm.yaml");
    let circuit = check(&document.composite)
        .unwrap_or_else(|refusal| panic!("check refuses confirm: {refusal}"));
    let expected = document
        .check
        .expect("confirm.yaml states what check gives")
        .expect
        .obligations;
    assert_eq!(circuit.obligations(), expected.as_slice());
    let names: Vec<&str> = circuit
        .scenarios()
        .iter()
        .map(|scenario| scenario.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "ack-without-request-stays-idle",
            "request-then-ack-fires",
            "dropped-request-disarms"
        ]
    );
    for scenario in circuit.scenarios() {
        if let Err(failure) = run_scenario(&circuit, scenario) {
            panic!("confirm: {failure:?}");
        }
    }
    let properties: Vec<&str> = circuit
        .properties()
        .iter()
        .map(|property| property.name.as_str())
        .collect();
    assert_eq!(properties, ["fire_needs_ack", "fire_needs_req"]);
}

/// Composites nested two levels: `check` admits `meter` with the obligations it states, every
/// scenario passes through `step` with states keyed by path, and the properties read ports and
/// states two levels down.
#[test]
fn examples_nested() {
    let document = spec_composite("examples/nested.yaml");
    let circuit = check_document(&document)
        .unwrap_or_else(|refusal| panic!("check refuses meter: {refusal}"));
    let expected = document
        .check
        .as_ref()
        .expect("nested.yaml states what check gives")
        .expect
        .obligations
        .clone();
    assert_eq!(circuit.obligations(), expected.as_slice());
    let paths: Vec<&str> = circuit
        .instances()
        .iter()
        .map(|instance| instance.path.as_str())
        .collect();
    assert_eq!(
        paths,
        [
            "t",
            "t/e",
            "t/e/last",
            "t/e/was_low",
            "t/e/both",
            "t/c",
            "lvl",
            "is_full",
            "done"
        ],
        "rule `nest`: depth first, in declaration order"
    );
    let stateful: Vec<&str> = circuit.stateful().map(|unit| unit.path.as_str()).collect();
    assert_eq!(stateful, ["t/e/last", "t/c"]);
    let names: Vec<&str> = circuit
        .scenarios()
        .iter()
        .map(|scenario| scenario.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "counts-rising-edges",
            "ack-clears-only-when-full",
            "clear-beats-a-rise"
        ]
    );
    for scenario in circuit.scenarios() {
        if let Err(failure) = run_scenario(&circuit, scenario) {
            panic!("meter: {failure:?}");
        }
    }
    let properties: Vec<&str> = circuit
        .properties()
        .iter()
        .map(|property| property.name.as_str())
        .collect();
    assert_eq!(
        properties,
        ["rise_only_with_x", "empty_means_zero", "never_full"]
    );
}
