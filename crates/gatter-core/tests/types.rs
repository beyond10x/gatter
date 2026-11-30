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
    let (_, next) =
        step(&circuit, &circuit.initial_state(), &[tagged]).expect("no learned node faults");
    assert_eq!(next.get(0).to_string(), "{active: true, note: none}");
}

/// A composite `c` with `inputs`, `outputs`, `instances` and `connections` written in flow
/// style.
fn flow(inputs: &str, outputs: &str, instances: &str, connections: &str) -> String {
    format!(
        "format: gatter/1\ncomposite:\n  name: c\n  summary: S.\n  inputs: {inputs}\n  \
         outputs: {outputs}\n  instances: {instances}\n  connections: {connections}\n"
    )
}

/// The outputs of each tick of `ticks`, from the initial state.
fn ticks(text: &str, ticks: &[Vec<Value>]) -> Vec<Vec<Value>> {
    let circuit = check(&composite(text)).unwrap_or_else(|refusal| panic!("{refusal}"));
    let mut state = circuit.initial_state();
    ticks
        .iter()
        .map(|inputs| {
            let (outputs, next) = step(&circuit, &state, inputs).expect("no learned node faults");
            state = next;
            outputs
        })
        .collect()
}

const I64_TOP: &str = "{int: [9223372036854775806, 9223372036854775807]}";

/// Rule `counter`: over int<lo..hi> with hi = 2^63 - 1 the count reaches hi and wraps to lo,
/// without an overflow.
#[test]
fn a_counter_at_the_top_of_i64_wraps_to_lo() {
    let text = flow(
        "[{name: inc, type: bool}, {name: reset, type: bool}]",
        &format!("[{{name: q, type: {I64_TOP}}}]"),
        &format!("[{{name: k, kind: counter, params: {{t: {I64_TOP}}}}}]"),
        "[{from: inc, to: k.inc}, {from: reset, to: k.reset}, {from: k.q, to: q}]",
    );
    let on = vec![Value::True, Value::False];
    assert_eq!(
        ticks(&text, &[on.clone(), on.clone(), on]),
        [
            [Value::Int(i64::MAX - 1)],
            [Value::Int(i64::MAX)],
            [Value::Int(i64::MAX - 1)]
        ]
    );
}

/// Rule `timer`: n = 2^63 - 1 is a timer; a start loads n and the count goes down from there.
#[test]
fn a_timer_of_the_largest_n_counts_down_without_overflow() {
    let text = flow(
        "[{name: start, type: bool}]",
        "[{name: due, type: bool}]",
        "[{name: t, kind: timer, params: {t: {int: [0, 9223372036854775807]}}}]",
        "[{from: start, to: t.start}, {from: t.due, to: due}]",
    );
    let circuit = check(&composite(&text)).expect("admitted");
    let (due, next) =
        step(&circuit, &circuit.initial_state(), &[Value::True]).expect("no learned node faults");
    assert_eq!(
        (due, next.get(0)),
        (vec![Value::False], &Value::Int(i64::MAX))
    );
    let (due, next) = step(&circuit, &next, &[Value::False]).expect("no learned node faults");
    assert_eq!(
        (due, next.get(0)),
        (vec![Value::False], &Value::Int(i64::MAX - 1))
    );
}

/// Rule `compare`: integers by value over the whole of i64.
#[test]
fn compare_orders_the_ends_of_i64() {
    let whole = "{int: [-9223372036854775808, 9223372036854775807]}";
    let text = flow(
        &format!("[{{name: a, type: {whole}}}, {{name: b, type: {whole}}}]"),
        "[{name: z, type: bool}]",
        &format!("[{{name: k, kind: compare, params: {{t: {whole}, op: lt}}}}]"),
        "[{from: a, to: k.a}, {from: b, to: k.b}, {from: k.z, to: z}]",
    );
    assert_eq!(
        ticks(
            &text,
            &[
                vec![Value::Int(i64::MIN), Value::Int(i64::MAX)],
                vec![Value::Int(i64::MAX), Value::Int(i64::MIN)],
                vec![Value::Int(i64::MIN), Value::Int(i64::MIN)],
            ]
        ),
        [[Value::True], [Value::False], [Value::False]]
    );
}

/// Rule `compare`: enum variants by the declared order of `t`, also when `a` is driven by a
/// narrower enum (rule 1) that declares its names in another order.
#[test]
fn compare_orders_enums_by_t_when_driven_by_a_narrower_enum() {
    let text = flow(
        "[{name: a, type: {enum: [high, low]}}, {name: b, type: {enum: [low, mid, high]}}]",
        "[{name: z, type: bool}]",
        "[{name: k, kind: compare, params: {t: {enum: [low, mid, high]}, op: gt}}]",
        "[{from: a, to: k.a}, {from: b, to: k.b}, {from: k.z, to: z}]",
    );
    let name = |text: &str| Value::Variant(Name::new(text).expect("a name"));
    assert_eq!(
        ticks(
            &text,
            &[
                vec![name("high"), name("mid")],
                vec![name("low"), name("mid")],
            ]
        ),
        [[Value::True], [Value::False]]
    );
}

/// A `bits` word of the widest width is read, stored by a register and written back as 64
/// characters; a word of 65 characters is no value of it.
#[test]
fn a_word_of_64_bits_is_read_stored_and_written_back() {
    let ones = "1".repeat(64);
    let word = ty("{bits: 64}")
        .read(&Literal::Word(ones.clone()))
        .expect("64 ones");
    assert_eq!(
        word,
        Value::Bits {
            width: 64,
            word: u64::MAX
        }
    );
    assert_eq!(word.to_string(), ones);
    assert!(
        ty("{bits: 64}")
            .read(&Literal::Word("1".repeat(65)))
            .is_err()
    );
    let zeros = "0".repeat(64);
    let text = flow(
        "[{name: x, type: {bits: 64}}]",
        "[{name: y, type: {bits: 64}}]",
        &format!("[{{name: r, kind: register, params: {{t: {{bits: 64}}, init: \"{zeros}\"}}}}]"),
        "[{from: x, to: r.d}, {from: r.q, to: y}]",
    );
    let outputs = ticks(&text, &[vec![word.clone()], vec![Value::Absent]]);
    assert_eq!(outputs, [[Value::Bits { width: 64, word: 0 }], [word]]);
}

/// Rule 1 and rule `gates`: a `bool` driver into a `tri` gate is the tri value of the same
/// name; a `tri` driver into a `bool` input is `TypeMismatch`.
#[test]
fn bool_drives_tri_and_tri_never_drives_bool() {
    let gate = |t: &str| {
        flow(
            "[{name: a, type: bool}, {name: b, type: tri}]",
            &format!("[{{name: z, type: {t}}}]"),
            &format!("[{{name: g, kind: xor, params: {{t: {t}}}}}]"),
            "[{from: a, to: g.a}, {from: b, to: g.b}, {from: g.z, to: z}]",
        )
    };
    assert_eq!(
        ticks(
            &gate("tri"),
            &[
                vec![Value::True, Value::Unknown],
                vec![Value::True, Value::False],
                vec![Value::True, Value::True],
            ]
        ),
        [[Value::Unknown], [Value::True], [Value::False]]
    );
    let refusal = check(&composite(&gate("bool"))).expect_err("tri into bool");
    assert_eq!(
        (refusal.word, refusal.at.as_str()),
        (RefusalWord::TypeMismatch, "c/g.b")
    );
}

/// Rule `map` with rule `rule-1`: a record with a field more, in another order, crosses into
/// the map's input as a value of `from` and finds its row.
#[test]
fn a_map_over_a_record_finds_the_row_of_a_wider_record() {
    let text = flow(
        "[{name: r, type: {record: [{name: extra, type: tri}, {name: on, type: bool}]}}]",
        "[{name: z, type: {enum: [lit, dark]}}]",
        "[{name: m, kind: map, params: {from: {record: [{name: on, type: bool}]}, \
         to: {enum: [lit, dark]}, table: [{in: {on: false}, out: dark}, {in: {on: true}, out: lit}]}}]",
        "[{from: r, to: m.a}, {from: m.z, to: z}]",
    );
    let record = |on: Value| {
        Value::Record(vec![
            (Name::new("extra").expect("a name"), Value::Unknown),
            (Name::new("on").expect("a name"), on),
        ])
    };
    let name = |text: &str| Value::Variant(Name::new(text).expect("a name"));
    assert_eq!(
        ticks(
            &text,
            &[vec![record(Value::True)], vec![record(Value::False)]]
        ),
        [[name("lit")], [name("dark")]]
    );
}
