//! Reading `gatter/1` (rule `read`): `UnsupportedFormat` at `format` for any other format,
//! `MalformedDocument` at the document key at fault for anything the shapes do not list.

use gatter_core::{Document, Refusal, RefusalWord, check, read};

use crate::support::composite;

pub const INVERTER: &str = "\
format: gatter/1
composite:
  name: inv
  summary: One not gate.
  inputs: [{name: x, type: bool}]
  outputs: [{name: y, type: bool}]
  instances:
    - {name: n, kind: not, params: {t: bool}}
  connections:
    - {from: x, to: n.a}
    - {from: n.z, to: y}
";

fn refused(text: &str) -> Refusal {
    match read(text) {
        Ok(document) => panic!("the reader admits a document it must refuse: {document:?}"),
        Err(refusal) => refusal,
    }
}

fn assert_refused(text: &str, word: RefusalWord, at: &str) {
    let refusal = refused(text);
    assert_eq!((refusal.word, refusal.at.as_str()), (word, at), "{refusal}");
}

#[test]
fn the_inverter_reads() {
    assert!(matches!(read(INVERTER), Ok(Document::Composite(_))));
}

#[test]
fn another_format_is_unsupported() {
    let other = INVERTER.replace("gatter/1", "gatter/2");
    assert_refused(&other, RefusalWord::UnsupportedFormat, "format");
}

#[test]
fn format_must_be_the_first_key() {
    let moved = INVERTER.replace("format: gatter/1\n", "") + "format: gatter/1\n";
    assert_refused(&moved, RefusalWord::UnsupportedFormat, "format");
}

#[test]
fn no_format_and_no_mapping_are_unsupported() {
    let missing = INVERTER.replace("format: gatter/1\n", "");
    assert_refused(&missing, RefusalWord::UnsupportedFormat, "format");
    assert_refused("- a list\n", RefusalWord::UnsupportedFormat, "format");
    assert_refused("", RefusalWord::UnsupportedFormat, "format");
}

#[test]
fn an_unknown_key_is_malformed_at_that_key() {
    let extra = INVERTER.replace("{name: n, kind: not,", "{name: n, colour: red, kind: not,");
    let refusal = refused(&extra);
    assert_eq!(
        (refusal.word, refusal.at.as_str()),
        (
            RefusalWord::MalformedDocument,
            "composite.instances[0].colour"
        )
    );
    assert!(refusal.detail.contains("colour"), "{refusal}");
    let top = INVERTER.to_owned() + "colour: red\n";
    assert_refused(&top, RefusalWord::MalformedDocument, "colour");
}

#[test]
fn a_missing_key_is_malformed_at_its_mapping() {
    let missing = INVERTER.replace("  summary: One not gate.\n", "");
    let refusal = refused(&missing);
    assert_eq!(
        (refusal.word, refusal.at.as_str()),
        (RefusalWord::MalformedDocument, "composite")
    );
    assert!(refusal.detail.contains("summary"), "{refusal}");
}

#[test]
fn a_value_of_the_wrong_shape_is_malformed_at_its_key() {
    let bad_name = INVERTER.replace("kind: not", "kind: Not");
    assert_refused(
        &bad_name,
        RefusalWord::MalformedDocument,
        "composite.instances[0].kind",
    );
    let bad_type = INVERTER.replace("{name: x, type: bool}", "{name: x, type: int}");
    assert_refused(
        &bad_type,
        RefusalWord::MalformedDocument,
        "composite.inputs[0].type",
    );
}

#[test]
fn a_document_holds_one_body() {
    let both = INVERTER.to_owned() + "meta: {name: extra, summary: Two bodies.}\n";
    assert_refused(&both, RefusalWord::MalformedDocument, "meta");
    assert_refused("format: gatter/1\n", RefusalWord::MalformedDocument, ".");
}

#[test]
fn sections_belong_to_composites() {
    let text = "format: gatter/1\nmeta: {name: m, summary: S.}\nexplore: {bound: 1}\n";
    assert_refused(text, RefusalWord::MalformedDocument, "explore");
}

#[test]
fn a_refusal_document_carries_no_expect() {
    let text = INVERTER.to_owned()
        + "explore: {bound: 1, expect: {complete: true, reachable: 1, states: [], properties: []}}\n\
           refuse: {command: explore, word: NonFiniteType, at: inv.x}\n";
    assert_refused(&text, RefusalWord::MalformedDocument, "explore.expect");
}

#[test]
fn names_are_unique_and_no_port_is_named_state() {
    let twice = INVERTER.replace(
        "    - {name: n, kind: not, params: {t: bool}}\n",
        "    - {name: n, kind: not, params: {t: bool}}\n    - {name: n, kind: not, params: {t: bool}}\n",
    );
    assert_refused(
        &twice,
        RefusalWord::MalformedDocument,
        "composite.instances[1].name",
    );
    let state = INVERTER.replace("{name: y, type: bool}", "{name: state, type: bool}");
    assert_refused(
        &state,
        RefusalWord::MalformedDocument,
        "composite.outputs[0].name",
    );
    let variant = INVERTER.replace(
        "type: bool}]\n  outputs",
        "type: {enum: [on, absent]}}]\n  outputs",
    );
    assert_refused(
        &variant,
        RefusalWord::MalformedDocument,
        "composite.inputs[0].type",
    );
}

#[test]
fn yaml_1_1_booleans_are_words() {
    let text = INVERTER.to_owned()
        + "  scenarios:\n    - name: s\n      ticks:\n        - {in: {x: yes}, out: {y: false}}\n";
    let refusal = check(&composite(&text)).expect_err("`yes` is no bool value");
    assert_eq!(
        (refusal.word, refusal.at.as_str()),
        (
            RefusalWord::MalformedDocument,
            "composite.scenarios[0].ticks[0].in.x"
        )
    );
}

#[test]
fn a_syntax_error_is_malformed_at_its_key() {
    assert_refused(
        "format: gatter/1\ncomposite: [\n",
        RefusalWord::MalformedDocument,
        "composite",
    );
}
