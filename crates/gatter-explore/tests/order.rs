//! Rule `explore`: levels, the bound, `complete`, the order of input combinations and what a
//! property reads.

use gatter_core::{PropertyVerdict, Value};
use gatter_explore::{Exploration, explore};

use crate::support::{circuit, spec_text, variant};

fn explored(text: &str, bound: u32) -> Exploration {
    explore(&circuit(text), bound).unwrap_or_else(|refusal| panic!("{refusal}"))
}

fn failure(exploration: &Exploration, name: &str) -> Option<Vec<Vec<Value>>> {
    exploration
        .properties()
        .iter()
        .find(|outcome| outcome.name == name)
        .unwrap_or_else(|| panic!("no verdict for {name}"))
        .failure
        .clone()
}

/// The confirm example with more properties.
fn confirm_with(properties: &str) -> String {
    spec_text("examples/confirm.yaml").replacen(
        "  properties:\n",
        &format!("  properties:\n{properties}"),
        1,
    )
}

#[test]
fn the_bound_cuts_the_levels_and_decides_complete() {
    let text = spec_text("examples/confirm.yaml");
    let cases = [
        (0, false, 1, PropertyVerdict::Holds),
        (1, false, 2, PropertyVerdict::Holds),
        (2, false, 4, PropertyVerdict::Fails),
        (3, false, 5, PropertyVerdict::Fails),
        (4, true, 5, PropertyVerdict::Fails),
        (8, true, 5, PropertyVerdict::Fails),
    ];
    for (bound, complete, reachable, fire_needs_req) in cases {
        let exploration = explored(&text, bound);
        let expect = exploration.expect();
        let verdict = exploration
            .properties()
            .iter()
            .find(|outcome| outcome.name == "fire_needs_req")
            .map(gatter_explore::PropertyOutcome::verdict);
        assert_eq!(
            (expect.complete, expect.reachable, verdict),
            (complete, reachable, Some(fire_needs_req)),
            "bound {bound}"
        );
    }
}

/// Two bool inputs into an `and`, with no state.
const PAIR: &str = r"
format: gatter/1
composite:
  name: pair
  summary: Two inputs into an and.
  inputs:
    - {name: a, type: bool}
    - {name: b, type: bool}
  outputs:
    - {name: z, type: bool}
  instances:
    - {name: g, kind: and, params: {t: bool}}
  connections:
    - {from: a, to: g.a}
    - {from: b, to: g.b}
    - {from: g.z, to: z}
  properties:
    - name: both_false
      summary: Fails on every combination but false false.
      invariant: {all: [{eq: [a, false]}, {eq: [b, false]}]}
    - name: never_true
      summary: Fails only on true true.
      invariant: {eq: [z, false]}
";

#[test]
fn the_first_declared_input_is_the_most_significant() {
    let exploration = explored(PAIR, 3);
    assert_eq!(
        failure(&exploration, "both_false"),
        Some(vec![vec![Value::False, Value::True]])
    );
    assert_eq!(
        failure(&exploration, "never_true"),
        Some(vec![vec![Value::True, Value::True]])
    );
    let expect = exploration.expect();
    assert_eq!((expect.complete, expect.reachable), (true, 1));
}

#[test]
fn tri_values_are_enumerated_false_unknown_true_and_never_absent() {
    let text = r"
format: gatter/1
composite:
  name: one
  summary: One tri input through a not.
  inputs:
    - {name: a, type: tri}
  outputs:
    - {name: z, type: tri}
  instances:
    - {name: n, kind: not, params: {t: tri}}
  connections:
    - {from: a, to: n.a}
    - {from: n.z, to: z}
  properties:
    - name: only_false
      summary: Fails first on unknown.
      invariant: {eq: [a, false]}
    - name: present
      summary: Absent is never enumerated.
      invariant: {ne: [a, absent]}
";
    let exploration = explored(text, 1);
    assert_eq!(
        failure(&exploration, "only_false"),
        Some(vec![vec![Value::Unknown]])
    );
    assert_eq!(failure(&exploration, "present"), None);
}

#[test]
fn a_property_reads_instance_ports_and_the_state_at_the_start_of_the_tick() {
    let text = confirm_with(concat!(
        "    - name: never_fired\n",
        "      summary: Fails on the first tick that starts in fired.\n",
        "      invariant: {ne: [ctl.state, fired]}\n",
        "    - name: gate_low\n",
        "      summary: Fails on the first tick the and gives true.\n",
        "      invariant: {eq: [both.z, false]}\n",
    ));
    let exploration = explored(&text, 8);
    let tick = |req: bool, ack: bool| vec![Value::from(req), Value::from(ack)];
    assert_eq!(
        failure(&exploration, "never_fired"),
        Some(vec![
            tick(true, false),
            tick(false, true),
            tick(false, false)
        ]),
        "the state is read at the start of the tick, from the first state with ctl fired"
    );
    assert_eq!(
        failure(&exploration, "gate_low"),
        Some(vec![tick(true, false), tick(false, true)])
    );
    assert_eq!(
        exploration
            .states()
            .get(2)
            .map(|state| state.values().to_vec()),
        Some(vec![Value::False, variant("fired")])
    );
}
