//! `step`: a pure function of (circuit, state, inputs) to (outputs, next state), checked over
//! every state and input of the example against the step worked out by hand in its header.

use gatter_core::{Name, State, Value, check, evaluate, step};

use crate::support::spec_composite;

fn variant(text: &str) -> Value {
    Value::Variant(Name::new(text).expect("a name"))
}

/// The header of `spec/examples/confirm.yaml`, with h the state of `held`, s the state of `ctl`,
/// r = req and k = ack: returns (mode, fire, next h, next s).
fn by_hand(h: bool, s: &str, r: bool, k: bool) -> (&'static str, bool, bool, &'static str) {
    let go = h && k;
    let quiet = !r;
    let (mode, fire, next) = match s {
        "idle" if !quiet => ("armed", false, "armed"),
        "idle" => ("idle", false, "idle"),
        "armed" if go => ("fired", true, "fired"),
        "armed" if quiet => ("idle", false, "idle"),
        "armed" => ("armed", false, "armed"),
        _ => ("idle", false, "idle"),
    };
    (mode, fire, r, next)
}

#[test]
fn every_state_and_input_of_confirm_steps_as_its_header_says() {
    let circuit = check(&spec_composite("examples/confirm.yaml").composite).expect("admitted");
    assert_eq!(
        circuit.initial_state(),
        State::new(vec![Value::False, variant("idle")])
    );
    for h in [false, true] {
        for s in ["idle", "armed", "fired"] {
            for r in [false, true] {
                for k in [false, true] {
                    let state = State::new(vec![Value::from(h), variant(s)]);
                    let (outputs, next) = step(&circuit, &state, &[Value::from(r), Value::from(k)])
                        .expect("no learned node faults");
                    let (mode, fire, next_h, next_s) = by_hand(h, s, r, k);
                    assert_eq!(
                        outputs,
                        [variant(mode), Value::from(fire)],
                        "h={h} s={s} r={r} k={k}"
                    );
                    assert_eq!(
                        next,
                        State::new(vec![Value::from(next_h), variant(next_s)]),
                        "h={h} s={s} r={r} k={k}"
                    );
                }
            }
        }
    }
}

#[test]
fn step_reads_only_its_arguments() {
    let circuit = check(&spec_composite("examples/confirm.yaml").composite).expect("admitted");
    let state = State::new(vec![Value::True, variant("armed")]);
    let inputs = [Value::False, Value::True];
    let first = step(&circuit, &state, &inputs).expect("no learned node faults");
    let second = step(&circuit, &state, &inputs).expect("no learned node faults");
    assert_eq!(first, second);
    assert_eq!(
        first,
        (
            vec![variant("fired"), Value::True],
            State::new(vec![Value::False, variant("fired")])
        )
    );
    assert_eq!(evaluate(&circuit, &state, &inputs).into_parts(), first);
}

#[test]
fn a_missing_input_is_absent() {
    let circuit = check(&spec_composite("examples/confirm.yaml").composite).expect("admitted");
    let state = circuit.initial_state();
    let (outputs, next) = step(&circuit, &state, &[Value::True]).expect("no learned node faults");
    assert_eq!(outputs, [variant("armed"), Value::False]);
    assert_eq!(next, State::new(vec![Value::True, variant("armed")]));
    let (outputs, _) = step(
        &circuit,
        &State::new(vec![Value::True, variant("armed")]),
        &[],
    )
    .expect("no learned node faults");
    assert_eq!(
        outputs,
        [variant("armed"), Value::False],
        "absent enables only the guard-free transition"
    );
}
