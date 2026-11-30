//! Adversarial cases against rule `explore` of `spec/meta/semantics.yaml` and the shapes of
//! `spec/meta/documents.yaml`: what the exploration gives where the example and the unit's own
//! tests do not look.

use gatter_core::{Value, check};
use gatter_explore::{Exploration, explore};

use crate::support::{circuit, spec_composite};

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

/// `explore-expect.states` is "the reached states as a set" (`spec/meta/documents.yaml`). A
/// document that lists the same five reached states of `confirm` in another order states the
/// same result, and the exploration must equal it.
#[test]
fn reached_states_are_compared_as_a_set() {
    let document = spec_composite("examples/confirm.yaml");
    let section = document.explore.expect("confirm.yaml explores");
    let mut expected = section
        .expect
        .expect("confirm.yaml states what explore gives");
    expected.states.reverse();
    let circuit = check(&document.composite).unwrap_or_else(|refusal| panic!("{refusal}"));
    let exploration =
        explore(&circuit, section.bound).unwrap_or_else(|refusal| panic!("{refusal}"));
    assert_eq!(
        exploration.expect(),
        expected,
        "the same set of reached states, listed in another order, is a different result"
    );
}

/// A register over `tri` fed by a `tri` input: level 1 holds `unknown` (reached first) and
/// `true`. The property fails from `unknown` only on the last combination and from `true` on
/// the first. Rule `explore` orders the states before the combinations, so the failing tick is
/// the one from `unknown`.
const TRI_REGISTER: &str = r"
format: gatter/1
composite:
  name: hold
  summary: One tri register.
  inputs:
    - {name: a, type: tri}
  outputs:
    - {name: z, type: tri}
  instances:
    - {name: r, kind: register, params: {t: tri, init: false}}
  connections:
    - {from: a, to: r.d}
    - {from: r.q, to: z}
  properties:
    - name: split
      summary: Fails from unknown on true, and from true on false.
      invariant:
        not:
          any:
            - {all: [{eq: [r.state, unknown]}, {eq: [a, true]}]}
            - {all: [{eq: [r.state, true]}, {eq: [a, false]}]}
    - name: present_out
      summary: Never fails; the register starts present and stores only present values.
      invariant: {ne: [z, absent]}
";

#[test]
fn the_tie_break_takes_the_state_first_reached_before_the_first_combination() {
    let exploration = explored(TRI_REGISTER, 4);
    assert_eq!(
        failure(&exploration, "split"),
        Some(vec![vec![Value::Unknown], vec![Value::True]])
    );
    assert_eq!(failure(&exploration, "present_out"), None);
    let expect = exploration.expect();
    assert_eq!((expect.complete, expect.reachable), (true, 3));
}

/// A circuit with no state at the bound's edges: bound 0 takes no tick and is not complete
/// (the initial state is first reached at level 0); bound 1 takes the ticks of level 0 and
/// reaches nothing new at level 1.
const STATELESS: &str = r"
format: gatter/1
composite:
  name: wire
  summary: An input straight to an output, and a not beside it.
  inputs:
    - {name: a, type: bool}
  outputs:
    - {name: z, type: bool}
    - {name: n, type: bool}
  instances:
    - {name: g, kind: not, params: {t: bool}}
  connections:
    - {from: a, to: z}
    - {from: a, to: g.a}
    - {from: g.z, to: n}
  properties:
    - name: out_false
      summary: Fails on the input true, read through the exposed output.
      invariant: {eq: [z, false]}
";

#[test]
fn a_circuit_without_state_at_bound_zero_and_one() {
    let zero = explored(STATELESS, 0);
    let expect = zero.expect();
    assert_eq!(
        (expect.complete, expect.reachable, expect.states.len()),
        (false, 1, 1)
    );
    assert_eq!(failure(&zero, "out_false"), None);
    let one = explored(STATELESS, 1);
    let expect = one.expect();
    assert_eq!((expect.complete, expect.reachable), (true, 1));
    assert_eq!(failure(&one, "out_false"), Some(vec![vec![Value::True]]));
    assert_eq!(expect.states.first().map(|state| state.len()), Some(0));
}

/// An absent initial register value is a state and an output value; exploration never
/// enumerates `absent` as an input, so the absent state is never reached again.
const ABSENT_INIT: &str = r"
format: gatter/1
composite:
  name: late
  summary: A register that starts absent.
  inputs:
    - {name: a, type: bool}
  outputs:
    - {name: z, type: bool}
  instances:
    - {name: r, kind: register, params: {t: bool, init: absent}}
  connections:
    - {from: a, to: r.d}
    - {from: r.q, to: z}
  properties:
    - name: present_out
      summary: Fails on the first tick, whose output is the absent initial state.
      invariant: {ne: [z, absent]}
    - name: present_state
      summary: Fails on the first tick, read from the state at its start.
      invariant: {ne: [r.state, absent]}
";

#[test]
fn an_absent_initial_state_fails_at_the_first_tick_and_is_not_reached_again() {
    let exploration = explored(ABSENT_INIT, 3);
    assert_eq!(
        failure(&exploration, "present_out"),
        Some(vec![vec![Value::False]])
    );
    assert_eq!(
        failure(&exploration, "present_state"),
        Some(vec![vec![Value::False]])
    );
    let expect = exploration.expect();
    assert_eq!((expect.complete, expect.reachable), (true, 3));
    assert_eq!(
        exploration
            .states()
            .iter()
            .map(|state| state.values().to_vec())
            .collect::<Vec<_>>(),
        vec![vec![Value::Absent], vec![Value::False], vec![Value::True]]
    );
}
