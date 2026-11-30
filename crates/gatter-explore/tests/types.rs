//! Exploration over the finite types of `spec/meta/types.yaml` beyond `bool`, `tri` and
//! `enum`: their present values are enumerated in the order of the field `values`, and `list`,
//! `text` and `bytes`, at any depth of a type or of nesting, are refused as `NonFiniteType`.

use gatter_core::{Literal, RefusalWord, Value};
use gatter_explore::{ExploreError, explore};

use crate::support::circuit;

/// A register over `ty`, its input exposed as `x`, with one property.
fn held(ty: &str, invariant: &str) -> String {
    format!(
        "format: gatter/1\ncomposite:\n  name: h\n  summary: A register.\n  \
         inputs: [{{name: x, type: {ty}}}]\n  outputs: [{{name: y, type: {ty}}}]\n  \
         instances: [{{name: r, kind: register, params: {{t: {ty}, init: absent}}}}]\n  \
         connections: [{{from: x, to: r.d}}, {{from: r.q, to: y}}]\n  \
         properties: [{{name: p, summary: S., invariant: {invariant}}}]\n"
    )
}

/// The input of the one tick of the failing trace of `p`, and the number of states reached.
fn first_failure(text: &str) -> (Literal, u64) {
    let exploration = explore(&circuit(text), 1).unwrap_or_else(|refusal| panic!("{refusal}"));
    let expect = exploration.expect();
    let trace = expect
        .properties
        .first()
        .and_then(|result| result.trace.clone())
        .expect("p fails");
    assert_eq!(trace.len(), 1, "p fails on the first tick");
    let tick = trace.first().expect("a tick");
    (tick.get("x").expect("x").clone(), expect.reachable)
}

fn word(text: &str) -> Literal {
    Literal::Word(text.to_owned())
}

#[test]
fn an_int_input_is_enumerated_from_lo_to_hi() {
    let text = held("{int: [-1, 2]}", "{ne: [x, 1]}");
    assert_eq!(first_failure(&text), (Literal::Int(1), 5));
}

#[test]
fn a_bits_input_is_enumerated_by_counting() {
    let text = held("{bits: 2}", "{any: [{eq: [x, \"00\"]}, {eq: [x, \"10\"]}]}");
    assert_eq!(first_failure(&text), (word("01"), 5));
}

#[test]
fn an_option_input_is_none_first_then_the_held_values() {
    let none_first = held("{option: bool}", "{ne: [x, none]}");
    assert_eq!(first_failure(&none_first), (word("none"), 4));
    let then_false = held("{option: bool}", "{eq: [x, none]}");
    assert_eq!(first_failure(&then_false).0, Literal::Bool(false));
}

#[test]
fn a_record_input_is_enumerated_with_the_first_field_most_significant() {
    let ty = "{record: [{name: on, type: bool}, {name: n, type: {int: [0, 1]}}]}";
    let text = held(ty, "{ne: [x, {n: 0, on: true}]}");
    let record = Literal::Record(vec![
        ("on".to_owned(), Literal::Bool(true)),
        ("n".to_owned(), Literal::Int(0)),
    ]);
    assert_eq!(first_failure(&text), (record, 5));
    let exploration =
        explore(&circuit(&held(ty, "{all: []}")), 1).unwrap_or_else(|refusal| panic!("{refusal}"));
    let values: Vec<String> = exploration
        .states()
        .iter()
        .map(|state| state.get(0).to_string())
        .collect();
    assert_eq!(
        values,
        [
            "absent",
            "{on: false, n: 0}",
            "{on: false, n: 1}",
            "{on: true, n: 0}",
            "{on: true, n: 1}"
        ]
    );
}

/// A counter's states are the ints it reaches; a timer's the ints from n down to 0.
#[test]
fn counter_and_timer_states_are_explored() {
    let text = "format: gatter/1\ncomposite:\n  name: ct\n  summary: S.\n  \
        inputs: [{name: go, type: bool}]\n  outputs: [{name: q, type: {int: [0, 2]}}, {name: due, type: bool}]\n  \
        instances:\n    - {name: c, kind: counter, params: {t: {int: [0, 2]}}}\n    \
        - {name: t, kind: timer, params: {t: {int: [0, 2]}}}\n    \
        - {name: n, kind: not, params: {t: bool}}\n  \
        connections:\n    - {from: go, to: c.inc}\n    - {from: go, to: n.a}\n    \
        - {from: n.z, to: c.reset}\n    - {from: go, to: t.start}\n    \
        - {from: c.q, to: q}\n    - {from: t.due, to: due}\n";
    let exploration = explore(&circuit(text), 4).unwrap_or_else(|refusal| panic!("{refusal}"));
    let states: Vec<Vec<Value>> = exploration
        .states()
        .iter()
        .map(|state| state.values().to_vec())
        .collect();
    let int = |c: i64, t: i64| vec![Value::Int(c), Value::Int(t)];
    assert_eq!(
        states,
        [int(0, 0), int(1, 2), int(0, 1), int(2, 2), int(0, 2)],
        "(c, t): the counter wraps from 2 to 0, the timer counts down from 2"
    );
    assert!(exploration.complete());
}

fn non_finite_at(text: &str) -> String {
    match explore(&circuit(text), 1) {
        Ok(exploration) => panic!("explored: {exploration:?}"),
        Err(ExploreError::Broken(error)) => panic!("{error}"),
        Err(ExploreError::Refused(refusal)) => {
            assert_eq!(refusal.word, RefusalWord::NonFiniteType, "{refusal}");
            refusal.at
        }
    }
}

#[test]
fn list_bytes_and_a_record_holding_a_list_are_not_finite() {
    assert_eq!(
        non_finite_at(&held("{list: [bool, 2]}", "{all: []}")),
        "h.x"
    );
    assert_eq!(non_finite_at(&held("bytes", "{all: []}")), "h.x");
    let record = "{record: [{name: on, type: bool}, {name: l, type: {list: [bool, 1]}}]}";
    assert_eq!(non_finite_at(&held(record, "{all: []}")), "h.x");
    let option = "{option: {record: [{name: l, type: {list: [bool, 1]}}]}}";
    assert_eq!(non_finite_at(&held(option, "{all: []}")), "h.x");
}

/// A port inside a nested composite is named by its full instance path, after the ports of the
/// instance that holds it, in the order of rule `nest`.
#[test]
fn a_nested_port_that_is_not_finite_is_named_by_its_full_path() {
    let text = "format: gatter/1\ncomposites:\n  - name: inner\n    summary: S.\n    \
        inputs: [{name: x, type: bool}]\n    outputs: [{name: y, type: bool}]\n    \
        instances:\n      - {name: m, kind: map, params: {from: bool, to: text, table: [{in: false, out: absent}, {in: true, out: absent}]}}\n      \
        - {name: n, kind: not, params: {t: bool}}\n    \
        connections: [{from: x, to: m.a}, {from: x, to: n.a}, {from: n.z, to: y}]\n\
        composite:\n  name: outer\n  summary: S.\n  \
        inputs: [{name: x, type: bool}]\n  outputs: [{name: y, type: bool}]\n  \
        instances: [{name: i, kind: inner}]\n  \
        connections: [{from: x, to: i.x}, {from: i.y, to: y}]\n";
    assert_eq!(non_finite_at(text), "outer/i/m.z");
}

/// Rule `explore` with rule `nest`: a composite instantiated twice has one state per
/// instance, each keyed by its path; a property on a port inside the second instance fails
/// with the shortest trace that reaches it.
#[test]
fn a_composite_instantiated_twice_has_a_state_per_instance() {
    let text = "format: gatter/1\ncomposites:\n  - name: hold\n    summary: S.\n    \
        inputs: [{name: x, type: bool}]\n    outputs: [{name: y, type: bool}]\n    \
        instances: [{name: r, kind: register, params: {t: bool, init: false}}]\n    \
        connections: [{from: x, to: r.d}, {from: r.q, to: y}]\n\
        composite:\n  name: two\n  summary: S.\n  \
        inputs: [{name: x, type: bool}]\n  outputs: [{name: y, type: bool}]\n  \
        instances: [{name: a, kind: hold}, {name: b, kind: hold}]\n  \
        connections: [{from: x, to: a.x}, {from: a.y, to: b.x}, {from: b.y, to: y}]\n  \
        properties: [{name: p, summary: S., invariant: {eq: [b.y, false]}}]\n";
    let exploration = explore(&circuit(text), 4).unwrap_or_else(|refusal| panic!("{refusal}"));
    let expect = exploration.expect();
    let states: Vec<(String, String)> = expect
        .states
        .iter()
        .map(|state| {
            let read = |path: &str| state.get(path).map(ToString::to_string).unwrap_or_default();
            (read("a/r"), read("b/r"))
        })
        .collect();
    let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    assert_eq!(
        states,
        [
            pair("false", "false"),
            pair("true", "false"),
            pair("false", "true"),
            pair("true", "true")
        ]
    );
    assert_eq!((expect.complete, expect.reachable), (true, 4));
    let trace = expect
        .properties
        .first()
        .and_then(|result| result.trace.clone())
        .expect("p fails");
    let xs: Vec<String> = trace
        .iter()
        .map(|tick| tick.get("x").map(ToString::to_string).unwrap_or_default())
        .collect();
    assert_eq!(xs, ["true", "false", "false"], "x reaches b/r in two ticks");
}
