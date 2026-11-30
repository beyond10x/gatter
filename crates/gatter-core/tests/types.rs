//! The types of `spec/meta/types.yaml`: their forms, values, rule 1 per constructor, and a
//! record read as a value of the `to` type when it crosses a connection (rule `rule-1`).

use gatter_core::{Literal, Name, RecordField, RefusalWord, Type, Value, check, read, step};

use crate::support::composite;

fn ty(text: &str) -> Type {
    let document = format!(
        "format: gatter/1\ncomposite:\n  name: c\n  summary: S.\n  inputs: [{{name: x, type: {text}}}]\n  outputs: []\n  instances: []\n  connections: []\n"
    );
    match read(&document) {
        Ok(gatter_core::Document::Composite(document)) => document
            .composite
            .inputs
            .first()
            .map(|port| port.ty.clone())
            .expect("a port"),
        other => panic!("{text}: {other:?}"),
    }
}

fn not_a_type(text: &str) {
    let document = format!(
        "format: gatter/1\ncomposite:\n  name: c\n  summary: S.\n  inputs: [{{name: x, type: {text}}}]\n  outputs: []\n  instances: []\n  connections: []\n"
    );
    match read(&document) {
        Err(refusal) => assert_eq!(refusal.word, RefusalWord::MalformedDocument, "{text}"),
        Ok(_) => panic!("{text} is read as a type"),
    }
}

#[test]
fn every_form_of_types_yaml_is_read() {
    assert_eq!(ty("{int: [-3, 4]}"), Type::Int { lo: -3, hi: 4 });
    assert_eq!(ty("{bits: 64}"), Type::Bits(64));
    assert_eq!(ty("{option: tri}"), Type::Option(Box::new(Type::Tri)));
    assert_eq!(ty("{list: [bool, 3]}"), Type::List(Box::new(Type::Bool), 3));
    assert_eq!(ty("bytes"), Type::Bytes);
    assert_eq!(
        ty("{record: [{name: a, type: bool}]}"),
        Type::Record(vec![RecordField {
            name: Name::new("a").expect("a name"),
            ty: Type::Bool
        }])
    );
}

#[test]
fn a_form_outside_types_yaml_is_malformed() {
    for text in [
        "{int: [4, 3]}",
        "{int: [0, 9223372036854775808]}",
        "{bits: 0}",
        "{bits: 65}",
        "{option: {option: bool}}",
        "{option: {enum: [none, some]}}",
        "{list: [bool, 0]}",
        "{record: []}",
        "{record: [{name: a, type: bool}, {name: a, type: tri}]}",
        "{record: [{name: a}]}",
        "{param: t}",
    ] {
        not_a_type(text);
    }
}

#[test]
fn rule_1_holds_per_constructor() {
    let cases = [
        ("{int: [1, 2]}", "{int: [0, 3]}", true),
        ("{int: [0, 4]}", "{int: [0, 3]}", false),
        ("{enum: [a]}", "{enum: [b, a]}", true),
        ("{bits: 4}", "{bits: 4}", true),
        ("{bits: 4}", "{bits: 8}", false),
        ("bool", "{option: tri}", true),
        ("{option: bool}", "{option: tri}", true),
        ("{option: bool}", "bool", false),
        ("{list: [bool, 2]}", "{list: [tri, 3]}", true),
        ("{list: [bool, 3]}", "{list: [bool, 2]}", false),
        ("text", "bytes", false),
        ("{int: [0, 1]}", "bool", false),
        (
            "{record: [{name: a, type: bool}, {name: b, type: tri}]}",
            "{record: [{name: a, type: tri}, {name: o, type: {option: bool}}]}",
            true,
        ),
        (
            "{record: [{name: a, type: tri}]}",
            "{record: [{name: a, type: bool}]}",
            false,
        ),
        (
            "{record: [{name: o, type: {option: bool}}]}",
            "{record: [{name: a, type: bool}, {name: o, type: {option: bool}}]}",
            false,
        ),
    ];
    for (narrow, wide, expected) in cases {
        assert_eq!(
            ty(narrow).is_subtype_of(&ty(wide)),
            expected,
            "{narrow} into {wide}"
        );
    }
}

#[test]
fn values_are_read_against_their_type() {
    let record = ty("{record: [{name: on, type: bool}, {name: o, type: {option: {bits: 2}}}]}");
    let literal = |text: &str| -> Literal { serde_saphyr_free_literal(text) };
    let read = record
        .read(&literal("{o: \"01\", on: true}"))
        .expect("a record");
    assert_eq!(read.to_string(), "{on: true, o: 01}");
    assert!(
        record.read(&literal("{on: true}")).is_err(),
        "o has no value"
    );
    assert!(
        record.read(&literal("{on: absent, o: none}")).is_err(),
        "absent inside"
    );
    assert!(
        record.read(&literal("{on: true, o: none, p: 1}")).is_err(),
        "no field p"
    );
    let list = ty("{list: [{int: [0, 3]}, 2]}");
    assert_eq!(
        list.read(&literal("[3, 0]")),
        Ok(Value::List(vec![Value::Int(3), Value::Int(0)]))
    );
    assert!(list.read(&literal("[1, 2, 3]")).is_err(), "more than max");
    assert!(ty("{bits: 3}").read(&literal("\"012\"")).is_err());
    assert!(
        ty("{int: [0, 3]}").read(&literal("\"2\"")).is_err(),
        "a quoted int"
    );
    assert_eq!(ty("text").read(&literal("absent")), Ok(Value::Absent));
    assert!(ty("text").read(&literal("hello")).is_err());
}

/// A literal as a document writes it, read through a scenario's `in` of a test document.
fn serde_saphyr_free_literal(text: &str) -> Literal {
    let document = format!(
        "format: gatter/1\ncomposite:\n  name: c\n  summary: S.\n  inputs: []\n  outputs: []\n  instances: []\n  connections: []\n  scenarios: [{{name: s, ticks: [{{in: {{v: {text}}}, out: {{}}}}]}}]\n"
    );
    match read(&document) {
        Ok(gatter_core::Document::Composite(document)) => document
            .composite
            .scenarios
            .first()
            .and_then(|scenario| scenario.ticks.first())
            .and_then(|tick| tick.inputs.values().next().cloned())
            .expect("a literal"),
        other => panic!("{text}: {other:?}"),
    }
}

/// `spec/refusals/record-field.yaml`'s admitted connection: a record with a field more and an
/// option field less crosses into a register, which stores it without `extra` and with `note`
/// as `none`.
#[test]
fn a_record_crossing_a_connection_is_read_as_the_to_type() {
    let text = "format: gatter/1
composite:
  name: fields
  summary: S.
  inputs:
    - {name: tagged, type: {record: [{name: active, type: bool}, {name: extra, type: tri}]}}
  outputs:
    - {name: kept, type: {record: [{name: active, type: bool}, {name: note, type: {option: bool}}]}}
  instances:
    - {name: r, kind: register, params: {t: {record: [{name: active, type: bool}, {name: note, type: {option: bool}}]}, init: absent}}
  connections:
    - {from: tagged, to: r.d}
    - {from: r.q, to: kept}
  scenarios:
    - name: reshaped
      ticks:
        - {in: {tagged: {active: true, extra: unknown}}, out: {kept: absent}, next: {r: {active: true, note: none}}}
        - {in: {tagged: absent}, out: {kept: {note: none, active: true}}, next: {r: absent}}
";
    let circuit = check(&composite(text)).expect("admitted");
    let first = gatter_core::run_scenarios(&circuit);
    assert_eq!(first, Ok(()));
    let tagged = Value::Record(vec![
        (Name::new("active").expect("a name"), Value::True),
        (Name::new("extra").expect("a name"), Value::Unknown),
    ]);
    let (_, next) = step(&circuit, &circuit.initial_state(), &[tagged]);
    assert_eq!(next.get(0).to_string(), "{active: true, note: none}");
}
