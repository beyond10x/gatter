//! Adversarial cases against `gatter-core`, each driven from a line of `spec/` or of the design:
//! the reader, `check`, `step`, the scenario runner and the IO-free boundary.

use gatter_core::{
    Catalog, Composite, Connection, RefusalWord, ScenarioFailure, State, Value, check,
    check_counted, read, run_scenarios, step,
};

use crate::boundary::io_uses;
use crate::support::{composite, spec_composite};

fn refused_by_check(text: &str, word: RefusalWord, at: &str) {
    let refusal = check(&composite(text)).expect_err("check must refuse this composite");
    assert_eq!((refusal.word, refusal.at.as_str()), (word, at), "{refusal}");
}

const INVERTERS: &str = "\
format: gatter/1
composite:
  name: c
  summary: Two inverters.
  inputs: [{name: x, type: bool}]
  outputs: [{name: y, type: bool}]
  instances:
    - {name: n1, kind: not, params: {t: bool}}
    - {name: n2, kind: not, params: {t: bool}}
  connections:
    - {from: x, to: n1.a}
    - {from: n1.z, to: n2.a}
    - {from: n2.z, to: y}
";

// ---------------------------------------------------------------- the reader

/// `spec/meta/documents.yaml`: "Every key is listed here; a key not listed is refused
/// (`MalformedDocument`)." The YAML 1.1 merge key `<<` is no key of shape `instance`; and
/// merged, it gives `name` twice with no refusal, which the reader refuses for a written key.
#[test]
fn a_yaml_merge_key_is_an_unlisted_key() {
    for merged in [
        "    - {<<: {kind: not, params: {t: bool}}, name: n2}",
        "    - {<<: {name: n9}, name: n2, kind: not, params: {t: bool}}",
    ] {
        let text = INVERTERS.replace("    - {name: n2, kind: not, params: {t: bool}}", merged);
        match read(&text) {
            Ok(_) => panic!("the reader admits the merge key `<<`, which no shape lists: {merged}"),
            Err(refusal) => assert_eq!(refusal.word, RefusalWord::MalformedDocument, "{refusal}"),
        }
    }
}

/// Rule `read`: "A document is read whole before anything else." A second YAML document after
/// `---` is part of the text and fits no shape; it is not dropped unread.
#[test]
fn a_second_yaml_document_is_not_dropped_unread() {
    let text = format!("{INVERTERS}---\nformat: gatter/2\ncolour: red\n");
    match read(&text) {
        Ok(_) => panic!("the reader admits a text whose second YAML document it never read"),
        Err(refusal) => assert!(
            matches!(
                refusal.word,
                RefusalWord::MalformedDocument | RefusalWord::UnsupportedFormat
            ),
            "{refusal}"
        ),
    }
}

/// Deep nesting is refused, not a stack overflow (no unbounded recursion on input).
#[test]
fn a_deeply_nested_predicate_is_refused_without_overflow() {
    let depth = 20_000;
    let invariant = "{not: ".repeat(depth) + "{eq: [x, true]}" + &"}".repeat(depth);
    let text = format!(
        "{INVERTERS}  properties:\n    - name: p\n      summary: Deep.\n      invariant: {invariant}\n"
    );
    let refusal = read(&text).expect_err("a predicate nested 20,000 deep is refused");
    assert_eq!(refusal.word, RefusalWord::MalformedDocument, "{refusal}");
    let block: String = (0..depth)
        .map(|level| format!("{}- \n", "  ".repeat(level)))
        .collect();
    let text = format!("format: gatter/1\nmeta:\n  name: m\n  summary: s\n  rules:\n{block}");
    let refusal = read(&text).expect_err("a block sequence nested 20,000 deep is refused");
    assert_eq!(refusal.word, RefusalWord::MalformedDocument, "{refusal}");
}

// ---------------------------------------------------------------- check

#[test]
fn a_self_loop_through_one_gate_is_a_combinational_loop() {
    refused_by_check(
        &INVERTERS
            .replace("{from: n1.z, to: n2.a}", "{from: n2.z, to: n2.a}")
            .replace("    - {from: n2.z, to: y}\n", "    - {from: n1.z, to: y}\n"),
        RefusalWord::CombinationalLoop,
        "c/n2.a",
    );
}

#[test]
fn a_loop_behind_fan_out_names_the_first_instance_on_it() {
    let text = "\
format: gatter/1
composite:
  name: c
  summary: g1 fans out to g2 and g3; g3 feeds g1 back.
  inputs: [{name: x, type: bool}]
  outputs: [{name: y, type: bool}]
  instances:
    - {name: g0, kind: not, params: {t: bool}}
    - {name: g1, kind: and, params: {t: bool}}
    - {name: g2, kind: not, params: {t: bool}}
    - {name: g3, kind: not, params: {t: bool}}
  connections:
    - {from: x, to: g0.a}
    - {from: g0.z, to: g1.a}
    - {from: g3.z, to: g1.b}
    - {from: g1.z, to: g2.a}
    - {from: g1.z, to: g3.a}
    - {from: g2.z, to: y}
";
    refused_by_check(text, RefusalWord::CombinationalLoop, "c/g1.b");
}

#[test]
fn an_exposed_output_driven_twice_is_unmerged_fan_in_at_the_output() {
    refused_by_check(
        &INVERTERS.replace(
            "    - {from: n2.z, to: y}\n",
            "    - {from: n2.z, to: y}\n    - {from: n1.z, to: y}\n",
        ),
        RefusalWord::UnmergedFanIn,
        "c.y",
    );
}

#[test]
fn the_same_connection_twice_is_unmerged_fan_in() {
    refused_by_check(
        &INVERTERS.replace(
            "    - {from: x, to: n1.a}\n",
            "    - {from: x, to: n1.a}\n    - {from: x, to: n1.a}\n",
        ),
        RefusalWord::UnmergedFanIn,
        "c/n1.a",
    );
}

#[test]
fn an_exposed_input_that_drives_nothing_is_admitted() {
    let text = INVERTERS.replace(
        "inputs: [{name: x, type: bool}]",
        "inputs: [{name: x, type: bool}, {name: spare, type: tri}]",
    );
    check(&composite(&text)).expect("rule-3: an exposed input may drive no input");
}

#[test]
fn a_tri_gate_into_a_bool_output_is_a_type_mismatch_at_the_output() {
    let text = INVERTERS.replace(
        "{name: n2, kind: not, params: {t: bool}}",
        "{name: n2, kind: not, params: {t: tri}}",
    );
    refused_by_check(&text, RefusalWord::TypeMismatch, "c.y");
}

#[test]
fn an_unknown_instance_later_beats_an_unknown_port_earlier() {
    let text = INVERTERS
        .replace("{from: x, to: n1.a}", "{from: x, to: n1.q}")
        .replace("{from: n2.z, to: y}", "{from: ghost.z, to: y}");
    refused_by_check(&text, RefusalWord::UnknownInstance, "c/ghost");
}

/// `spec/examples/confirm.yaml`, rows 3 and 6 of its search: with `both.a` driven by
/// `ctl.fire`, `check` refuses `CombinationalLoop` at `confirm/both.a`, whichever gate `both` is.
#[test]
fn the_stillborn_rows_of_confirm_are_refused_where_the_spec_says() {
    for kind in ["and", "or"] {
        let mut variant = spec_composite("examples/confirm.yaml").composite;
        set_kind(&mut variant, "both", kind);
        set_source(&mut variant, "both.a", "ctl.fire");
        let refusal = check(&variant).expect_err("a loop through both and ctl");
        assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (RefusalWord::CombinationalLoop, "confirm/both.a"),
            "{kind}: {refusal}"
        );
    }
}

// ---------------------------------------------------------------- step and the runner

fn set_kind(composite: &mut Composite, instance: &str, kind: &str) {
    let found = composite
        .instances
        .iter_mut()
        .find(|candidate| candidate.name == instance)
        .expect("the instance is there");
    found.kind = gatter_core::Name::new(kind).expect("a name");
}

fn set_source(composite: &mut Composite, input: &str, from: &str) {
    let found = composite
        .connections
        .iter_mut()
        .find(|connection| connection.to == input)
        .expect("the input is driven");
    *found = Connection {
        from: from.to_owned(),
        to: input.to_owned(),
    };
}

fn failure(composite: &Composite) -> Result<(), ScenarioFailure> {
    run_scenarios(&check(composite).expect("the variant is admitted"))
}

/// `spec/examples/confirm.yaml`, rows 2, 4 and 5 of its search, run through `step` by the
/// scenario runner: the first failure is the one each row states, and row 5 passes its
/// scenarios (its verdict is `fails-property`, which applies only after `fails-scenarios`).
#[test]
fn the_scenario_rows_of_confirm_fail_where_the_spec_says() {
    let base = spec_composite("examples/confirm.yaml").composite;
    let word = |text: &str| Value::Variant(gatter_core::Name::new(text).expect("a name"));

    let mut row2 = base.clone();
    set_source(&mut row2, "both.a", "req");
    let found = failure(&row2).expect_err("row 2 fails its scenarios");
    assert_eq!(
        (
            found.name.as_str(),
            found.tick,
            found.port.as_str(),
            &found.expected,
            &found.actual
        ),
        (
            "request-then-ack-fires",
            1,
            "mode",
            &word("fired"),
            &word("idle")
        )
    );

    let mut row4 = base.clone();
    set_kind(&mut row4, "both", "or");
    let found = failure(&row4).expect_err("row 4 fails its scenarios");
    assert_eq!(
        (
            found.name.as_str(),
            found.tick,
            found.port.as_str(),
            &found.expected,
            &found.actual
        ),
        (
            "dropped-request-disarms",
            1,
            "mode",
            &word("idle"),
            &word("fired")
        )
    );

    let mut row5 = base;
    set_kind(&mut row5, "both", "or");
    set_source(&mut row5, "both.a", "req");
    failure(&row5).expect("row 5 passes every scenario");
}

/// Rule `absent`: "The initial value of a register may be `absent`."
#[test]
fn a_register_may_start_absent() {
    let text = INVERTERS
        .replace(
            "{name: n2, kind: not, params: {t: bool}}",
            "{name: n2, kind: register, params: {t: bool, init: absent}}",
        )
        .replace("{from: n1.z, to: n2.a}", "{from: n1.z, to: n2.d}")
        .replace("{from: n2.z, to: y}", "{from: n2.q, to: y}");
    let circuit = check(&composite(&text)).expect("admitted");
    assert_eq!(circuit.initial_state(), State::new(vec![Value::Absent]));
    let (outputs, next) = step(&circuit, &circuit.initial_state(), &[Value::True]);
    assert_eq!(outputs, [Value::Absent]);
    assert_eq!(next, State::new(vec![Value::False]));
}

// ---------------------------------------------------------------- size

/// A chain of `count` inverters from `x` to `y`, declared in the order the signal flows.
fn chain(count: usize) -> String {
    let mut text = String::from(
        "format: gatter/1\ncomposite:\n  name: c\n  summary: A chain.\n  inputs: [{name: x, type: bool}]\n  outputs: [{name: y, type: bool}]\n  instances:\n",
    );
    for index in 0..count {
        text += &format!("    - {{name: g{index}, kind: not, params: {{t: bool}}}}\n");
    }
    text += "  connections:\n    - {from: x, to: g0.a}\n";
    for index in 1..count {
        text += &format!("    - {{from: g{}.z, to: g{index}.a}}\n", index - 1);
    }
    text += &format!("    - {{from: g{}.z, to: y}}\n", count - 1);
    text
}

/// Design § 2 G8 names large circuits as a goal, and rule `tick` asks for "an order where every
/// driver comes first", which a topological sort gives in time linear in the connections. An
/// earlier `check` searched the order in cubic time (measured: 250 gates 0.28 s, 500 gates
/// 1.4 s, 1,000 gates 11.6 s). The work is counted in graph steps, not timed: 600 gates take at
/// most twice the steps of 300.
#[test]
fn checking_a_chain_of_600_gates_is_linear() {
    let count = |gates: usize| {
        let (result, steps) = check_counted(&Catalog::atoms(), &composite(&chain(gates)));
        (result.expect("a chain is admitted"), steps)
    };
    let (_, small) = count(300);
    let (circuit, large) = count(600);
    let (outputs, _) = step(&circuit, &circuit.initial_state(), &[Value::True]);
    assert_eq!(outputs, [Value::True], "an even chain passes its input");
    assert!(
        large <= 2 * small,
        "{small} steps for 300 gates, {large} for 600"
    );
    assert!(large <= 64 * 600, "{large} steps for 600 gates");
}

// ---------------------------------------------------------------- the IO-free boundary

/// Design § 2 G1 and § 8: the source scan finds `std::fs` however a kernel source names it.
/// `use std::*;` brings `fs` into scope and `fs::read_to_string` then reads a file.
#[test]
fn the_source_scan_finds_fs_behind_a_glob_import_of_std() {
    let source =
        "use std::*;\npub fn load(path: &str) -> String { fs::read_to_string(path).unwrap() }\n";
    assert_ne!(io_uses(source), Vec::<String>::new(), "{source}");
}

/// The same through a renamed `std`.
#[test]
fn the_source_scan_finds_fs_behind_a_renamed_std() {
    for source in [
        "use std as s;\npub fn load(p: &str) -> String { s::fs::read_to_string(p).unwrap() }\n",
        "extern crate std as s;\npub fn now() -> s::time::Instant { s::time::Instant::now() }\n",
    ] {
        assert_ne!(io_uses(source), Vec::<String>::new(), "{source}");
    }
}

/// Design § 2 G1: no socket inside the kernel. `std::os::unix::net` opens one, and its path is
/// none of the six modules the scan knows (`std::os::unix::fs` likewise touches files).
#[test]
fn the_source_scan_finds_a_unix_socket() {
    let source = "use std::os::unix::net::UnixStream;\npub fn dial() { UnixStream::connect(\"/s\").ok(); }\n";
    assert_ne!(io_uses(source), Vec::<String>::new(), "{source}");
}

/// Design § 2 G1: no file inside the kernel. `std::io::stdin` reads file descriptor 0 and
/// `println!` writes descriptor 1; neither names one of the six modules the scan knows.
#[test]
fn the_source_scan_finds_the_standard_streams() {
    for source in [
        "pub fn line() -> String { let mut s = String::new(); std::io::stdin().read_line(&mut s).ok(); s }\n",
        "pub fn say(x: u8) { println!(\"{x}\"); }\n",
    ] {
        assert_ne!(io_uses(source), Vec::<String>::new(), "{source}");
    }
}
