//! `check` beyond the refusal documents of `spec/`: every word of rule `check-order` with its
//! path, the order between words, rule 1 in both directions, the Mealy loop and rule 2.

use gatter_core::{Catalog, Obligation, Predicate, RefusalWord, check, check_with};

use crate::reader::INVERTER;
use crate::support::composite;

fn refused(text: &str, word: RefusalWord, at: &str) {
    let refusal = check(&composite(text)).expect_err("check must refuse this composite");
    assert_eq!((refusal.word, refusal.at.as_str()), (word, at), "{refusal}");
}

const GATES: &str = "\
format: gatter/1
composite:
  name: c
  summary: Two gates.
  inputs: [{name: x, type: bool}, {name: w, type: tri}]
  outputs: [{name: y, type: bool}]
  instances:
    - {name: g, kind: and, params: {t: bool}}
    - {name: h, kind: not, params: {t: bool}}
  connections:
    - {from: x, to: g.a}
    - {from: x, to: g.b}
    - {from: g.z, to: h.a}
    - {from: h.z, to: y}
";

#[test]
fn the_two_gates_are_admitted() {
    let circuit = check(&composite(GATES)).expect("admitted");
    assert!(circuit.obligations().is_empty());
}

#[test]
fn an_undriven_input_or_output_is_refused_where_it_is() {
    refused(
        &GATES.replace("    - {from: x, to: g.b}\n", ""),
        RefusalWord::UndrivenInput,
        "c/g.b",
    );
    refused(
        &GATES.replace("    - {from: h.z, to: y}\n", ""),
        RefusalWord::UndrivenInput,
        "c.y",
    );
}

#[test]
fn an_unknown_instance_is_refused_as_written() {
    refused(
        &GATES.replace("{from: g.z, to: h.a}", "{from: k.z, to: h.a}"),
        RefusalWord::UnknownInstance,
        "c/k",
    );
}

#[test]
fn an_unknown_exposed_port_is_refused_on_the_composite() {
    refused(
        &GATES.replace("{from: x, to: g.a}", "{from: v, to: g.a}"),
        RefusalWord::UnknownPort,
        "c.v",
    );
    refused(
        &GATES.replace("{from: h.z, to: y}", "{from: h.z, to: x}"),
        RefusalWord::UnknownPort,
        "c.x",
    );
    refused(
        &GATES.replace("{from: g.z, to: h.a}", "{from: g.a, to: h.a}"),
        RefusalWord::UnknownPort,
        "c/g.a",
    );
}

#[test]
fn parameters_are_checked_against_their_sort() {
    refused(
        &GATES.replace(
            "kind: not, params: {t: bool}",
            "kind: not, params: {t: text}",
        ),
        RefusalWord::InvalidParameter,
        "c/h",
    );
    refused(
        &GATES.replace("kind: not, params: {t: bool}", "kind: not, params: {}"),
        RefusalWord::InvalidParameter,
        "c/h",
    );
    refused(
        &GATES.replace(
            "kind: not, params: {t: bool}",
            "kind: not, params: {t: bool, u: bool}",
        ),
        RefusalWord::InvalidParameter,
        "c/h",
    );
    let register = GATES.replace(
        "kind: not, params: {t: bool}",
        "kind: register, params: {t: bool, init: unknown}",
    );
    refused(
        &register.replace("h.a", "h.d").replace("h.z", "h.q"),
        RefusalWord::InvalidParameter,
        "c/h",
    );
}

#[test]
fn rule_1_admits_bool_into_tri_and_refuses_tri_into_bool() {
    let tri_gate = GATES.replace(
        "kind: and, params: {t: bool}",
        "kind: and, params: {t: tri}",
    );
    refused(&tri_gate, RefusalWord::TypeMismatch, "c/h.a");
    let widened = tri_gate
        .replace(
            "kind: not, params: {t: bool}",
            "kind: not, params: {t: tri}",
        )
        .replace(
            "outputs: [{name: y, type: bool}]",
            "outputs: [{name: y, type: tri}]",
        );
    check(&composite(&widened)).expect("bool into tri is admitted");
    refused(
        &GATES.replace("{from: x, to: g.b}", "{from: w, to: g.b}"),
        RefusalWord::TypeMismatch,
        "c/g.b",
    );
}

#[test]
fn the_words_come_in_the_order_of_rule_check_order() {
    let unknown_after_invalid = GATES
        .replace(
            "kind: and, params: {t: bool}",
            "kind: and, params: {t: text}",
        )
        .replace("kind: not", "kind: nand");
    refused(&unknown_after_invalid, RefusalWord::UnknownKind, "c/h");
    let port_before_instance = GATES
        .replace("{from: x, to: g.a}", "{from: v, to: g.a}")
        .replace("{from: g.z, to: h.a}", "{from: k.z, to: h.a}");
    refused(&port_before_instance, RefusalWord::UnknownInstance, "c/k");
    let fan_in_before_mismatch = GATES
        .replace("{from: x, to: g.b}", "{from: w, to: g.b}")
        .replace(
            "    - {from: h.z, to: y}\n",
            "    - {from: h.z, to: y}\n    - {from: g.z, to: y}\n",
        );
    refused(&fan_in_before_mismatch, RefusalWord::UnmergedFanIn, "c.y");
    let undriven_and_loop = GATES
        .replace("    - {from: x, to: g.b}\n", "")
        .replace("{from: x, to: g.a}", "{from: h.z, to: g.a}");
    refused(&undriven_and_loop, RefusalWord::UndrivenInput, "c/g.b");
}

const MEALY_LOOP: &str = "\
format: gatter/1
composite:
  name: m
  summary: A Mealy machine whose output feeds its input through a gate.
  inputs: [{name: x, type: bool}]
  outputs: [{name: y, type: bool}]
  instances:
    - name: f
      kind: fsm
      params:
        inputs: [{name: go, type: bool}]
        outputs: [{name: on, type: bool}]
        states: [s]
        initial: s
        transitions:
          - {from: s, when: {eq: [go, true]}, to: s, out: {on: true}}
    - {name: n, kind: not, params: {t: bool}}
  connections:
    - {from: n.z, to: f.go}
    - {from: f.on, to: n.a}
    - {from: f.on, to: y}
";

#[test]
fn a_cycle_through_a_mealy_fsm_is_a_combinational_loop() {
    refused(
        &MEALY_LOOP.replace("[{name: x, type: bool}]", "[]"),
        RefusalWord::CombinationalLoop,
        "m/f.go",
    );
}

#[test]
fn a_register_breaks_a_cycle() {
    let broken = MEALY_LOOP
        .replace("[{name: x, type: bool}]", "[]")
        .replace(
            "    - {name: n, kind: not, params: {t: bool}}\n",
            "    - {name: n, kind: not, params: {t: bool}}\n    - {name: r, kind: register, params: {t: bool, init: false}}\n",
        )
        .replace("{from: f.on, to: n.a}", "{from: f.on, to: r.d}\n    - {from: r.q, to: n.a}");
    let circuit = check(&composite(&broken)).expect("a register breaks the cycle");
    assert_eq!(circuit.stateful().count(), 2);
}

#[test]
fn an_fsm_transition_must_name_every_output() {
    let missing = MEALY_LOOP.replace("out: {on: true}", "out: {}");
    refused(&missing, RefusalWord::InvalidParameter, "m/f");
    let unknown_state = MEALY_LOOP.replace("initial: s", "initial: t");
    refused(&unknown_state, RefusalWord::InvalidParameter, "m/f");
}

#[test]
fn a_connection_into_an_assumed_input_is_admitted_with_an_obligation() {
    let mut catalog = Catalog::atoms();
    let mut not = catalog.get("not").expect("the kernel knows not").clone();
    not.signature.contract.assume = vec![Predicate::Ne(
        "a".to_owned(),
        gatter_core::Literal::Word("absent".to_owned()),
    )];
    catalog.insert(not);
    let circuit =
        check_with(&catalog, &composite(INVERTER)).expect("rule 2 is not decided: admitted");
    assert_eq!(
        circuit.obligations(),
        [Obligation {
            at: "inv/n.a".to_owned()
        }]
    );
    let plain = check(&composite(INVERTER)).expect("admitted");
    assert!(plain.obligations().is_empty());
}

#[test]
fn a_property_reference_must_name_a_place() {
    let text = INVERTER.to_owned()
        + "  properties:\n    - {name: p, summary: S., invariant: {eq: [n.q, true]}}\n";
    refused(
        &text,
        RefusalWord::MalformedDocument,
        "composite.properties[0].invariant",
    );
    let wrong_value = INVERTER.to_owned()
        + "  properties:\n    - {name: p, summary: S., invariant: {ne: [n.z, unknown]}}\n";
    refused(
        &wrong_value,
        RefusalWord::MalformedDocument,
        "composite.properties[0].invariant",
    );
    let word_for_bool = INVERTER.to_owned()
        + "  properties:\n    - {name: p, summary: S., invariant: {any: [{eq: [n.a, x]}, {eq: [y, false]}]}}\n";
    refused(
        &word_for_bool,
        RefusalWord::MalformedDocument,
        "composite.properties[0].invariant",
    );
    let admitted = INVERTER.to_owned()
        + "  properties:\n    - {name: p, summary: S., invariant: {any: [{eq: [n.a, true]}, {eq: [y, true]}]}}\n";
    check(&composite(&admitted)).expect("a property over an instance input and an exposed output");
}
