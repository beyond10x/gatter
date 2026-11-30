//! `spec/examples/confirm.yaml`: `check` admits it with the obligations it states, and every
//! scenario passes through `step`.

use gatter_core::{check, run_scenario};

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
