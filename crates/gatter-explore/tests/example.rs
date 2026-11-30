//! `spec/examples/confirm.yaml`: its exploration gives what the file's `explore.expect` states,
//! and the shortest failing trace replays through `step` to the property failure.

use gatter_core::{BoundProperty, Circuit, PropertyVerdict, State, Value, check, evaluate, step};
use gatter_explore::explore;

use crate::support::spec_composite;

fn confirm() -> (Circuit, u32) {
    let document = spec_composite("examples/confirm.yaml");
    let circuit = check(&document.composite).unwrap_or_else(|refusal| panic!("{refusal}"));
    let bound = document.explore.expect("confirm.yaml explores").bound;
    (circuit, bound)
}

fn property<'a>(circuit: &'a Circuit, name: &str) -> &'a BoundProperty {
    circuit
        .properties()
        .iter()
        .find(|property| property.name == name)
        .unwrap_or_else(|| panic!("confirm has no property {name}"))
}

/// Every combination of the exposed inputs' present values.
fn combinations(circuit: &Circuit) -> Vec<Vec<Value>> {
    circuit
        .inputs()
        .iter()
        .fold(vec![Vec::new()], |partial, port| {
            let values = port.ty.values().expect("a finite input");
            partial
                .iter()
                .flat_map(|prefix| {
                    values.iter().map(move |value| {
                        let mut next = prefix.clone();
                        next.push(value.clone());
                        next
                    })
                })
                .collect()
        })
}

/// Whether `property` holds at every tick of every input sequence of `length` ticks from
/// `state`.
fn holds_for_every_sequence(
    circuit: &Circuit,
    property: &BoundProperty,
    state: &State,
    length: usize,
) -> bool {
    length == 0
        || combinations(circuit).iter().all(|inputs| {
            property.holds(&evaluate(circuit, state, inputs), state) && {
                let (_, next) = step(circuit, state, inputs);
                holds_for_every_sequence(circuit, property, &next, length - 1)
            }
        })
}

#[test]
fn exploring_confirm_gives_what_the_file_states() {
    let document = spec_composite("examples/confirm.yaml");
    let section = document.explore.expect("confirm.yaml explores");
    let expected = section
        .expect
        .expect("confirm.yaml states what explore gives");
    let circuit = check(&document.composite).unwrap_or_else(|refusal| panic!("{refusal}"));
    let exploration =
        explore(&circuit, section.bound).unwrap_or_else(|refusal| panic!("{refusal}"));
    assert_eq!(exploration.expect(), expected);
    assert_eq!(exploration.states().len(), 5);
    assert_eq!(exploration.states().first(), Some(&circuit.initial_state()));
}

#[test]
fn the_shortest_failing_trace_replays_through_step_to_the_failure() {
    let (circuit, bound) = confirm();
    let exploration = explore(&circuit, bound).unwrap_or_else(|refusal| panic!("{refusal}"));
    let outcome = exploration
        .properties()
        .iter()
        .find(|outcome| outcome.name == "fire_needs_req")
        .expect("a verdict for fire_needs_req");
    assert_eq!(outcome.verdict(), PropertyVerdict::Fails);
    let trace = outcome.failure.clone().expect("a failing trace");
    let fire_needs_req = property(&circuit, "fire_needs_req");
    let (last, prefix) = trace.split_last().expect("a trace has a tick");
    let mut state = circuit.initial_state();
    for (tick, inputs) in prefix.iter().enumerate() {
        assert!(
            fire_needs_req.holds(&evaluate(&circuit, &state, inputs), &state),
            "fails before the last tick, at {tick}"
        );
        let (_, next) = step(&circuit, &state, inputs);
        state = next;
    }
    assert!(!fire_needs_req.holds(&evaluate(&circuit, &state, last), &state));
    let (outputs, _) = step(&circuit, &state, last);
    assert_eq!(
        (last.first(), outputs.get(1)),
        (Some(&Value::False), Some(&Value::True)),
        "fire is true on a tick without req"
    );
    assert!(
        holds_for_every_sequence(
            &circuit,
            fire_needs_req,
            &circuit.initial_state(),
            trace.len() - 1
        ),
        "a shorter trace fails"
    );
}

#[test]
fn a_property_that_holds_has_no_trace() {
    let (circuit, bound) = confirm();
    let exploration = explore(&circuit, bound).unwrap_or_else(|refusal| panic!("{refusal}"));
    let outcome = exploration
        .properties()
        .iter()
        .find(|outcome| outcome.name == "fire_needs_ack")
        .expect("a verdict for fire_needs_ack");
    assert_eq!(
        (outcome.verdict(), outcome.failure.clone()),
        (PropertyVerdict::Holds, None)
    );
}

#[test]
fn exploration_is_a_function_of_circuit_and_bound() {
    let (circuit, bound) = confirm();
    let first = explore(&circuit, bound).unwrap_or_else(|refusal| panic!("{refusal}"));
    let second = explore(&circuit, bound).unwrap_or_else(|refusal| panic!("{refusal}"));
    assert_eq!(first, second);
}
