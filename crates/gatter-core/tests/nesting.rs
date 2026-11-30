//! Rule `nest` and rule `check-order` with nesting: the reader's rules for `composites`, the
//! order of refusals across levels, and full instance paths.

use gatter_core::{CompositeDocument, Document, RefusalWord, Value, check_document, read, step};

/// `inner` negates x; `outer` holds `inner` as `i`; the top holds `outer` as `o` and a gate.
fn document(edit: impl Fn(String) -> String) -> String {
    edit(
        "format: gatter/1
composites:
  - name: inner
    summary: Negates x.
    inputs: [{name: x, type: bool}]
    outputs: [{name: y, type: bool}]
    instances: [{name: n, kind: not, params: {t: bool}}]
    connections: [{from: x, to: n.a}, {from: n.z, to: y}]
  - name: outer
    summary: Holds inner.
    inputs: [{name: x, type: bool}]
    outputs: [{name: y, type: bool}]
    instances: [{name: i, kind: inner}]
    connections: [{from: x, to: i.x}, {from: i.y, to: y}]
composite:
  name: top
  summary: Holds outer and a gate.
  inputs: [{name: x, type: bool}]
  outputs: [{name: y, type: bool}]
  instances:
    - {name: o, kind: outer}
    - {name: g, kind: not, params: {t: bool}}
  connections: [{from: x, to: o.x}, {from: o.y, to: g.a}, {from: g.z, to: y}]
"
        .to_owned(),
    )
}

fn parsed(text: &str) -> CompositeDocument {
    match read(text) {
        Ok(Document::Composite(document)) => *document,
        other => panic!("not read: {other:?}"),
    }
}

fn read_refusal(text: &str) -> (RefusalWord, String) {
    match read(text) {
        Ok(document) => panic!("read: {document:?}"),
        Err(refusal) => (refusal.word, refusal.at),
    }
}

fn check_refusal(text: &str) -> (RefusalWord, String) {
    match check_document(&parsed(text)) {
        Ok(_) => panic!("check admits it"),
        Err(refusal) => (refusal.word, refusal.at),
    }
}

fn malformed(at: &str) -> (RefusalWord, String) {
    (RefusalWord::MalformedDocument, at.to_owned())
}

#[test]
fn a_nested_circuit_steps_through_every_level() {
    let circuit = check_document(&parsed(&document(|text| text))).expect("admitted");
    let (outputs, _) =
        step(&circuit, &circuit.initial_state(), &[Value::True]).expect("no learned node faults");
    assert_eq!(outputs, [Value::True], "two inverters, one two levels down");
    let paths: Vec<&str> = circuit
        .instances()
        .iter()
        .map(|instance| instance.path.as_str())
        .collect();
    assert_eq!(paths, ["o", "o/i", "o/i/n", "g"]);
}

#[test]
fn an_entry_with_scenarios_or_properties_is_malformed() {
    let scenarios = document(|text| {
        text.replace(
            "    connections: [{from: x, to: n.a}, {from: n.z, to: y}]\n",
            "    connections: [{from: x, to: n.a}, {from: n.z, to: y}]\n    scenarios: [{name: s, ticks: []}]\n",
        )
    });
    assert_eq!(
        read_refusal(&scenarios),
        malformed("composites[0].scenarios")
    );
    let properties = document(|text| {
        text.replace(
            "    connections: [{from: x, to: i.x}, {from: i.y, to: y}]\n",
            "    connections: [{from: x, to: i.x}, {from: i.y, to: y}]\n    properties: [{name: p, summary: S., invariant: {all: []}}]\n",
        )
    });
    assert_eq!(
        read_refusal(&properties),
        malformed("composites[1].properties")
    );
}

/// Rule `entries`: a key counts by being written, so an empty list is refused like a full one.
#[test]
fn an_entry_with_an_empty_scenarios_or_properties_key_is_malformed() {
    for key in ["scenarios", "properties"] {
        let empty = document(|text| {
            text.replace(
                "    connections: [{from: x, to: i.x}, {from: i.y, to: y}]\n",
                &format!(
                    "    connections: [{{from: x, to: i.x}}, {{from: i.y, to: y}}]\n    {key}: []\n"
                ),
            )
        });
        assert_eq!(
            read_refusal(&empty),
            malformed(&format!("composites[1].{key}"))
        );
    }
}

/// Rule `entries`: of one entry, `scenarios`, then `properties`, then its name, then whether
/// it is reached; entries in declaration order, so a fault of the first entry wins.
#[test]
fn the_faults_of_an_entry_are_found_in_a_fixed_order() {
    let all = document(|text| {
        text.replace("  - name: inner\n", "  - name: register\n")
            .replace("{name: i, kind: inner}", "{name: i, kind: not, params: {t: bool}}")
            .replace(
                "    connections: [{from: x, to: n.a}, {from: n.z, to: y}]\n",
                "    connections: [{from: x, to: n.a}, {from: n.z, to: y}]\n    properties: []\n    scenarios: []\n",
            )
    });
    assert_eq!(read_refusal(&all), malformed("composites[0].scenarios"));
    let no_scenarios = all.replace("    scenarios: []\n", "");
    assert_eq!(
        read_refusal(&no_scenarios),
        malformed("composites[0].properties")
    );
    let no_keys = no_scenarios.replace("    properties: []\n", "");
    assert_eq!(read_refusal(&no_keys), malformed("composites[0]"));
}

/// Rule `entries`: a value of a `kind` point of the search reaches the entry it names, and
/// the entries that entry instantiates.
#[test]
fn a_kind_point_value_reaches_an_entry_and_what_it_holds() {
    let only_by_point = document(|text| {
        text.replace(
            "    - {name: o, kind: outer}\n",
            "    - {name: o, kind: not, params: {t: bool}}\n",
        )
        .replace(
            "{from: x, to: o.x}, {from: o.y, to: g.a}",
            "{from: x, to: o.a}, {from: o.z, to: g.a}",
        )
    });
    assert_eq!(read_refusal(&only_by_point), malformed("composites[0]"));
    let searched = format!(
        "{only_by_point}search:\n  mode: exhaustive\n  require: []\n  points:\n    \
         - {{name: k, point: kind, at: o, values: [not, outer]}}\n"
    );
    assert!(read(&searched).is_ok(), "{:?}", read(&searched));
}

#[test]
fn an_entry_named_after_an_atom_an_earlier_entry_or_the_top_is_malformed() {
    let atom = document(|text| text.replace("  - name: inner\n", "  - name: register\n"));
    assert_eq!(read_refusal(&atom), malformed("composites[0]"));
    let twice = document(|text| {
        text.replace("  - name: outer\n", "  - name: inner\n")
            .replace("{name: o, kind: outer}", "{name: o, kind: inner}")
    });
    assert_eq!(read_refusal(&twice), malformed("composites[1]"));
    let top = document(|text| {
        text.replace("  - name: outer\n", "  - name: top\n")
            .replace("{name: o, kind: outer}", "{name: o, kind: top}")
    });
    assert_eq!(read_refusal(&top), malformed("composites[1]"));
}

#[test]
fn an_entry_the_top_does_not_reach_is_malformed() {
    let unreached = document(|text| {
        text.replace(
            "{name: o, kind: outer}",
            "{name: o, kind: not, params: {t: bool}}",
        )
    });
    let unreached = unreached.replace(
        "{from: x, to: o.x}, {from: o.y, to: g.a}",
        "{from: x, to: o.a}, {from: o.z, to: g.a}",
    );
    assert_eq!(read_refusal(&unreached), malformed("composites[0]"));
}

#[test]
fn only_a_composite_document_has_composites() {
    let text = "format: gatter/1\ncomposites: []\nmeta: {name: m, summary: S.}\n";
    assert_eq!(read_refusal(text), malformed("composites"));
}

#[test]
fn an_entry_may_not_name_a_later_entry() {
    let later = document(|text| {
        text.replace(
            "instances: [{name: n, kind: not, params: {t: bool}}]",
            "instances: [{name: n, kind: outer}]",
        )
    });
    assert_eq!(
        check_refusal(&later),
        (RefusalWord::UnknownKind, "top/o/i/n".to_owned())
    );
}

#[test]
fn the_top_unknown_kind_comes_before_a_fault_inside_a_nested_composite() {
    let both = document(|text| {
        text.replace("{from: x, to: n.a}", "{from: x, to: n.b}")
            .replace(
                "{name: g, kind: not, params: {t: bool}}",
                "{name: g, kind: nand}",
            )
    });
    assert_eq!(
        check_refusal(&both),
        (RefusalWord::UnknownKind, "top/g".to_owned())
    );
}

#[test]
fn a_nested_fault_comes_before_the_top_invalid_parameter() {
    let both = document(|text| {
        text.replace("{from: x, to: n.a}", "{from: x, to: n.b}")
            .replace(
                "{name: g, kind: not, params: {t: bool}}",
                "{name: g, kind: not, params: {t: int}}",
            )
    });
    assert_eq!(
        check_refusal(&both),
        (RefusalWord::UnknownPort, "top/o/i/n.b".to_owned())
    );
}

#[test]
fn an_instance_of_a_composite_has_no_parameters() {
    let params = document(|text| {
        text.replace(
            "{name: o, kind: outer}",
            "{name: o, kind: outer, params: {t: bool}}",
        )
    });
    assert_eq!(
        check_refusal(&params),
        (RefusalWord::InvalidParameter, "top/o".to_owned())
    );
}

#[test]
fn a_composite_instantiated_twice_is_named_through_the_first_instance() {
    let twice = document(|text| {
        text.replace("{from: x, to: n.a}, {from: n.z, to: y}", "{from: n.z, to: y}")
            .replace(
                "    instances: [{name: i, kind: inner}]\n    connections: [{from: x, to: i.x}, {from: i.y, to: y}]\n",
                "    instances: [{name: i, kind: inner}, {name: j, kind: inner}]\n    connections: [{from: x, to: i.x}, {from: x, to: j.x}, {from: i.y, to: y}]\n",
            )
    });
    assert_eq!(
        check_refusal(&twice),
        (RefusalWord::UndrivenInput, "top/o/i/n.a".to_owned())
    );
}

#[test]
fn an_undriven_exposed_output_inside_is_named_by_its_full_path() {
    let undriven = document(|text| {
        text.replace(
            "{from: x, to: n.a}, {from: n.z, to: y}",
            "{from: x, to: n.a}",
        )
    });
    assert_eq!(
        check_refusal(&undriven),
        (RefusalWord::UndrivenInput, "top/o/i.y".to_owned())
    );
}

/// Rule `loop`: a cycle through a nested composite that holds a register inside is no loop;
/// one through a nested composite that is combinational inside is.
#[test]
fn a_cycle_through_a_nested_register_is_admitted() {
    let ring = |inside: &str| {
        format!(
            "format: gatter/1
composites:
  - name: hold
    summary: S.
    inputs: [{{name: x, type: bool}}]
    outputs: [{{name: y, type: bool}}]
    instances: [{inside}]
    connections: [{{from: x, to: r.{}}}, {{from: r.{}, to: y}}]
composite:
  name: ring
  summary: S.
  inputs: [{{name: go, type: bool}}]
  outputs: [{{name: z, type: bool}}]
  instances: [{{name: h, kind: hold}}, {{name: g, kind: and, params: {{t: bool}}}}]
  connections: [{{from: go, to: g.a}}, {{from: h.y, to: g.b}}, {{from: g.z, to: h.x}}, {{from: g.z, to: z}}]
",
            if inside.contains("register") { "d" } else { "a" },
            if inside.contains("register") { "q" } else { "z" },
        )
    };
    let registered = ring("{name: r, kind: register, params: {t: bool, init: true}}");
    let circuit = check_document(&parsed(&registered)).expect("a register inside breaks the cycle");
    let (outputs, next) =
        step(&circuit, &circuit.initial_state(), &[Value::True]).expect("no learned node faults");
    assert_eq!(
        (outputs, next.values().to_vec()),
        (vec![Value::True], vec![Value::True])
    );
    let combinational = ring("{name: r, kind: not, params: {t: bool}}");
    assert_eq!(
        check_refusal(&combinational),
        (RefusalWord::CombinationalLoop, "ring/h.x".to_owned())
    );
}

/// A ring whose feedback passes `outer`, which holds `inner` as `i`, which holds `inside` as
/// `r` between its `x` and `y`: the element that decides the loop lies two levels down.
fn deep_ring(inside: &str, input: &str, output: &str) -> String {
    format!(
        "format: gatter/1
composites:
  - name: inner
    summary: S.
    inputs: [{{name: x, type: bool}}]
    outputs: [{{name: y, type: bool}}]
    instances: [{inside}]
    connections: [{{from: x, to: r.{input}}}, {{from: r.{output}, to: y}}]
  - name: outer
    summary: S.
    inputs: [{{name: x, type: bool}}]
    outputs: [{{name: y, type: bool}}]
    instances: [{{name: i, kind: inner}}]
    connections: [{{from: x, to: i.x}}, {{from: i.y, to: y}}]
composite:
  name: ring
  summary: S.
  inputs: [{{name: go, type: bool}}]
  outputs: [{{name: z, type: bool}}]
  instances: [{{name: o, kind: outer}}, {{name: g, kind: and, params: {{t: bool}}}}]
  connections: [{{from: go, to: g.a}}, {{from: o.y, to: g.b}}, {{from: g.z, to: o.x}}, {{from: g.z, to: z}}]
"
    )
}

/// Rule `loop`: a register two levels down breaks the cycle, and its state is keyed by its
/// full path below the top.
#[test]
fn a_register_two_levels_down_breaks_a_loop() {
    let text = deep_ring(
        "{name: r, kind: register, params: {t: bool, init: true}}",
        "d",
        "q",
    );
    let circuit = check_document(&parsed(&text)).expect("a register two levels down");
    let stateful: Vec<&str> = circuit.stateful().map(|unit| unit.path.as_str()).collect();
    assert_eq!(stateful, ["o/i/r"]);
    let (outputs, next) =
        step(&circuit, &circuit.initial_state(), &[Value::True]).expect("no learned node faults");
    assert_eq!(
        (outputs, next.values().to_vec()),
        (vec![Value::True], vec![Value::True]),
        "z = go and the state of o/i/r, which takes z"
    );
}

/// Rule `loop`: an fsm has latency 0, so a Mealy machine two levels down closes the cycle
/// within the tick; the loop is named at the nested instance on it, at its first input.
#[test]
fn a_mealy_fsm_two_levels_down_does_not_break_a_loop() {
    let fsm = "{name: r, kind: fsm, params: {inputs: [{name: go, type: bool}], \
               outputs: [{name: open, type: bool}], states: [s], initial: s, \
               transitions: [{from: s, when: {eq: [go, true]}, to: s, out: {open: true}}, \
               {from: s, to: s, out: {open: false}}]}}";
    assert_eq!(
        check_refusal(&deep_ring(fsm, "go", "open")),
        (RefusalWord::CombinationalLoop, "ring/o.x".to_owned())
    );
}

/// A loop wholly inside an entry two levels down is named by the full path of the first
/// instance on it, at its first input on it.
#[test]
fn a_loop_two_levels_down_is_named_at_its_full_path() {
    let looped = document(|text| {
        text.replace(
            "    instances: [{name: n, kind: not, params: {t: bool}}]\n    connections: [{from: x, to: n.a}, {from: n.z, to: y}]\n",
            "    instances: [{name: n, kind: and, params: {t: bool}}, {name: m, kind: not, params: {t: bool}}]\n    connections: [{from: x, to: n.a}, {from: m.z, to: n.b}, {from: n.z, to: m.a}, {from: n.z, to: y}]\n",
        )
    });
    assert_ne!(looped, document(|text| text));
    assert_eq!(
        check_refusal(&looped),
        (RefusalWord::CombinationalLoop, "top/o/i/n.b".to_owned())
    );
}

/// A cycle inside an entry through an entry nested in it is a loop of the outer entry, named
/// below the top's instance of it.
#[test]
fn a_loop_through_a_nested_entry_is_named_in_the_entry_that_closes_it() {
    let looped = document(|text| {
        text.replace(
            "    instances: [{name: i, kind: inner}]\n    connections: [{from: x, to: i.x}, {from: i.y, to: y}]\n",
            "    instances: [{name: i, kind: inner}, {name: g, kind: and, params: {t: bool}}]\n    connections: [{from: x, to: g.a}, {from: i.y, to: g.b}, {from: g.z, to: i.x}, {from: g.z, to: y}]\n",
        )
    });
    assert_ne!(looped, document(|text| text));
    assert_eq!(
        check_refusal(&looped),
        (RefusalWord::CombinationalLoop, "top/o/i.x".to_owned())
    );
}

/// Rule `scenario`: the outputs first, then `next` in the order of rule `nest`, a state named
/// `<path>.state` with its full path below the top.
#[test]
fn a_nested_state_that_differs_is_named_by_its_path() {
    let text = crate::support::spec_text("examples/nested.yaml").replacen(
        "next: {t/e/last: true, t/c: 1}",
        "next: {t/e/last: false, t/c: 2}",
        1,
    );
    let circuit = check_document(&parsed(&text)).expect("admitted");
    let scenario = circuit.scenarios().first().expect("a scenario");
    let failure = crate::support::failed(gatter_core::run_scenario(&circuit, scenario))
        .expect_err("tick 0 differs");
    assert_eq!(
        (
            failure.name.as_str(),
            failure.tick,
            failure.port.as_str(),
            failure.expected,
            failure.actual
        ),
        (
            "counts-rising-edges",
            0,
            "t/e/last.state",
            Value::False,
            Value::True
        )
    );
}

/// Rule `loop`: `split` has one input and two outputs, `p` its input negated within the tick and
/// `q` its input a tick later; `join` has two inputs and one output, `z` the conjunction of `a`
/// a tick later and `b` within the tick. The top closes `feedback` (an output of the entry)
/// into `into` (an input of it) through an `or`.
fn pairs_ring(entry: &str, feedback: &str, into: &str) -> String {
    let body = if entry == "split" {
        "  - name: split
    summary: S.
    inputs: [{name: x, type: bool}]
    outputs: [{name: p, type: bool}, {name: q, type: bool}]
    instances: [{name: n, kind: not, params: {t: bool}}, {name: r, kind: register, params: {t: bool, init: false}}]
    connections: [{from: x, to: n.a}, {from: x, to: r.d}, {from: n.z, to: p}, {from: r.q, to: q}]
"
    } else {
        "  - name: join
    summary: S.
    inputs: [{name: a, type: bool}, {name: b, type: bool}]
    outputs: [{name: z, type: bool}]
    instances: [{name: r, kind: register, params: {t: bool, init: false}}, {name: g, kind: and, params: {t: bool}}]
    connections: [{from: a, to: r.d}, {from: r.q, to: g.a}, {from: b, to: g.b}, {from: g.z, to: z}]
"
    };
    format!(
        "format: gatter/1
composites:
{body}composite:
  name: top
  summary: S.
  inputs: [{{name: go, type: bool}}, {{name: more, type: bool}}]
  outputs: [{{name: out, type: bool}}]
  instances: [{{name: e, kind: {entry}}}, {{name: o, kind: or, params: {{t: bool}}}}]
  connections: [{{from: go, to: o.a}}, {{from: e.{feedback}, to: o.b}}, {{from: o.z, to: e.{into}}}, {{from: e.{feedback}, to: out}}]
"
    )
}

/// The pairs of an entry with more outputs than inputs and of one with more inputs than
/// outputs: a cycle through a pair is a loop, a cycle through a register is not.
#[test]
fn the_pairs_of_an_entry_decide_a_loop_through_it_whichever_side_is_wider() {
    let unused = |text: String, port: &str| {
        text.replace(
            "outputs: [{name: out, type: bool}]",
            "outputs: [{name: out, type: bool}, {name: spare, type: bool}]",
        )
        .replace(
            "{from: o.z, to: e.",
            &format!("{{from: e.{port}, to: spare}}, {{from: o.z, to: e."),
        )
    };
    let split_q = unused(pairs_ring("split", "q", "x"), "p");
    check_document(&parsed(&split_q)).expect("q is x a tick later");
    let split_p = unused(pairs_ring("split", "p", "x"), "q");
    assert_eq!(
        check_refusal(&split_p),
        (RefusalWord::CombinationalLoop, "top/e.x".to_owned())
    );
    let more = |text: String, port: &str| {
        text.replace(
            "{from: go, to: o.a}",
            &format!("{{from: go, to: o.a}}, {{from: more, to: e.{port}}}"),
        )
    };
    let join_a = more(pairs_ring("join", "z", "a"), "b");
    check_document(&parsed(&join_a)).expect("z reads a a tick later");
    let join_b = more(pairs_ring("join", "z", "b"), "a");
    assert_eq!(
        check_refusal(&join_b),
        (RefusalWord::CombinationalLoop, "top/e.b".to_owned())
    );
}
