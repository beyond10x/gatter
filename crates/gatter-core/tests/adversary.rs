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

// ---------------------------------------------------------------- behaviour-tree atoms
//
// Each case below reads the rule text of `spec/meta/semantics.yaml` (rules `behaviour-tree`,
// `sequence`, `fallback`, `parallel`, `decorator`, `condition`, `action`, `loop`) as a function
// of its own, written here from the prose ("the status of the first child that is not
// `success`", "at least k children succeed"), not from the transition lists the kernel
// compiles, and drives every row of the input space through `step`.

const BT_STATUS: &str = "{enum: [success, failure, running]}";

/// The four values a status input can carry: the three statuses and `absent` (rule T2).
fn bt_values() -> [Value; 4] {
    [
        bt_word("success"),
        bt_word("failure"),
        bt_word("running"),
        Value::Absent,
    ]
}

fn bt_word(word: &str) -> Value {
    Value::Variant(gatter_core::Name::new(word).expect("a name"))
}

/// A circuit of the one instance `i` of `kind` with `params`, every input exposed under its
/// own name and type, the output `status` exposed.
fn bt_node(kind: &str, params: &str, inputs: &[(String, &str)]) -> gatter_core::Circuit {
    let ports: Vec<String> = inputs
        .iter()
        .map(|(name, ty)| format!("{{name: {name}, type: {ty}}}"))
        .collect();
    let params = if params.is_empty() {
        String::new()
    } else {
        format!(", params: {params}")
    };
    let mut text = format!(
        "format: gatter/1\ncomposite:\n  name: c\n  summary: S.\n  inputs: [{}]\n  \
         outputs: [{{name: status, type: {BT_STATUS}}}]\n  \
         instances: [{{name: i, kind: {kind}{params}}}]\n  connections:\n",
        ports.join(", ")
    );
    for (name, _) in inputs {
        text.push_str(&format!("    - {{from: {name}, to: i.{name}}}\n"));
    }
    text.push_str("    - {from: i.status, to: status}\n");
    check(&composite(&text)).unwrap_or_else(|refusal| panic!("{kind} {params}: {refusal}"))
}

fn bt_children(n: usize) -> Vec<String> {
    (1..=n).map(|i| format!("c{i}")).collect()
}

fn bt_status_inputs(children: &[String]) -> Vec<(String, &'static str)> {
    children
        .iter()
        .map(|child| (child.clone(), BT_STATUS))
        .collect()
}

/// Every row over `values` of `n` inputs, the first input the most significant.
fn bt_rows(values: &[Value], n: usize) -> Vec<Vec<Value>> {
    let mut rows = vec![Vec::new()];
    for _ in 0..n {
        rows = rows
            .into_iter()
            .flat_map(|row| {
                values.iter().map(move |value| {
                    let mut next = row.clone();
                    next.push(value.clone());
                    next
                })
            })
            .collect();
    }
    rows
}

/// Rules `sequence` (`pass` is `success`) and `fallback` (`pass` is `failure`) read as prose:
/// the status of the first child, in order, that is not `pass`; `pass` when every child is;
/// an absent child that the walk reaches leaves the status open.
fn bt_walk(row: &[Value], pass: &Value) -> Value {
    for child in row {
        if *child == Value::Absent {
            return Value::Absent;
        }
        if child != pass {
            return child.clone();
        }
    }
    pass.clone()
}

/// Rule `parallel` read as prose: `success` when at least k children succeed, `failure` when
/// n - k + 1 fail, `running` otherwise; an absent child counts for neither side, and when the
/// others do not decide the status is `absent`.
fn bt_parallel(row: &[Value], k: usize) -> Value {
    let n = row.len();
    let successes = row.iter().filter(|v| **v == bt_word("success")).count();
    let failures = row.iter().filter(|v| **v == bt_word("failure")).count();
    if successes >= k {
        bt_word("success")
    } else if failures > n - k {
        bt_word("failure")
    } else if row.contains(&Value::Absent) {
        Value::Absent
    } else {
        bt_word("running")
    }
}

fn bt_walk_every_row(kind: &str, pass: &str) {
    let pass = bt_word(pass);
    for n in 1..=8 {
        let children = bt_children(n);
        let params = format!("{{children: [{}]}}", children.join(", "));
        let circuit = bt_node(kind, &params, &bt_status_inputs(&children));
        let state = circuit.initial_state();
        for row in bt_rows(&bt_values(), n) {
            let (outputs, next) = step(&circuit, &state, &row);
            assert_eq!(
                outputs,
                [bt_walk(&row, &pass)],
                "{kind} of {n} children on {row:?}"
            );
            assert_eq!(next, state, "{kind} keeps no state");
        }
    }
}

/// Rule `sequence` on every row of 1 to 8 children over the three statuses and `absent`:
/// 87,380 rows, with an absent child in every position, a `running` child after a deciding
/// `failure`, and the last child deciding.
#[test]
fn a_sequence_gives_its_rule_on_every_row_up_to_eight_children() {
    bt_walk_every_row("sequence", "success");
}

/// Rule `fallback` likewise, with `success` and `failure` exchanged.
#[test]
fn a_fallback_gives_its_rule_on_every_row_up_to_eight_children() {
    bt_walk_every_row("fallback", "failure");
}

/// Rule `parallel` on every row with `absent` for every n up to 6 and every k; at n = 8, every
/// row with `absent` for k = 4 (568 tests), and every present row for k = 1, 5 and 8.
#[test]
fn a_parallel_gives_its_rule_on_every_row_and_every_k() {
    let all = &bt_values()[..];
    let present = &all[..3];
    let mut cases: Vec<(usize, usize, &[Value])> = (1..=6)
        .flat_map(|n| (1..=n).map(move |k| (n, k, all)))
        .collect();
    cases.extend([
        (8, 4, all),
        (8, 1, present),
        (8, 5, present),
        (8, 8, present),
    ]);
    for (n, k, values) in cases {
        let children = bt_children(n);
        let params = format!("{{children: [{}], k: {k}}}", children.join(", "));
        let circuit = bt_node("parallel", &params, &bt_status_inputs(&children));
        let state = circuit.initial_state();
        for row in bt_rows(values, n) {
            let (outputs, _) = step(&circuit, &state, &row);
            assert_eq!(
                outputs,
                [bt_parallel(&row, k)],
                "parallel k = {k} of {n} on {row:?}"
            );
        }
    }
}

/// Rule `decorator` read as prose, one tick from the counter `state`: the status and the next
/// counter. `retry` n: a failure that is not the n-th is `running` and counts; the n-th is
/// `failure` and returns to 0; a success returns to 0; `running` counts nothing. `timeout` n:
/// `running` for n ticks in a row, the n + 1-th fires `failure` and returns to 0; an outcome
/// passes through and returns to 0. `absent` gives `absent` and keeps the counter.
fn bt_decorator(mode: &str, n: i64, state: i64, child: &Value) -> (Value, i64) {
    let success = bt_word("success");
    let failure = bt_word("failure");
    let running = bt_word("running");
    if *child == Value::Absent {
        return (Value::Absent, state);
    }
    match mode {
        "invert" if *child == success => (failure, 0),
        "invert" if *child == failure => (success, 0),
        "invert" => (running, 0),
        "retry" if *child == success => (success, 0),
        "retry" if *child == failure && state + 1 < n => (running, state + 1),
        "retry" if *child == failure => (failure, 0),
        "retry" => (running, state),
        "timeout" if *child == running && state < n => (running, state + 1),
        "timeout" if *child == running => (failure, 0),
        "timeout" => (child.clone(), 0),
        other => panic!("no mode {other}"),
    }
}

/// Drives one decorator through `ticks` and holds every output and every counter to the rule.
fn bt_drive(mode: &str, n: i64, ticks: &[Value]) {
    let params = if mode == "invert" {
        "{mode: invert}".to_owned()
    } else {
        format!("{{mode: {mode}, n: {n}}}")
    };
    let circuit = bt_node("decorator", &params, &[("child".to_owned(), BT_STATUS)]);
    let mut state = circuit.initial_state();
    assert_eq!(state.values(), [Value::Int(0)], "{params}: reset state");
    let mut counter = 0;
    for (tick, child) in ticks.iter().enumerate() {
        let (outputs, next) = step(&circuit, &state, std::slice::from_ref(child));
        let (status, after) = bt_decorator(mode, n, counter, child);
        assert_eq!(
            outputs,
            [status],
            "{params} tick {tick} from {counter} on {child:?}"
        );
        assert_eq!(
            next.values(),
            [Value::Int(after)],
            "{params} tick {tick} from {counter} on {child:?}: next"
        );
        counter = after;
        state = next;
    }
}

/// A fixed-seed walk over the four child values (a linear congruential generator, so the
/// sequence is the same on every machine).
fn bt_walk_values(seed: u64, ticks: usize, weights: [u64; 4]) -> Vec<Value> {
    let total: u64 = weights.iter().sum();
    let mut x = seed;
    (0..ticks)
        .map(|_| {
            x = x
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let mut pick = (x >> 33) % total;
            let values = bt_values();
            for (value, weight) in values.iter().zip(weights) {
                if pick < weight {
                    return value.clone();
                }
                pick -= weight;
            }
            Value::Absent
        })
        .collect()
}

/// Rule `decorator` over 3,000 fixed-seed ticks per mode and n: the counter resets on
/// success, on the failure that ends a retry run and on an outcome under a timeout, and the
/// tick after the node decides starts a new run from 0.
#[test]
fn a_decorator_gives_its_rule_over_long_fixed_seed_runs() {
    bt_drive("invert", 0, &bt_walk_values(7, 3000, [1, 1, 1, 1]));
    for n in [1, 2, 3, 7] {
        bt_drive(
            "retry",
            n,
            &bt_walk_values(11 + n as u64, 3000, [1, 4, 2, 1]),
        );
        bt_drive(
            "timeout",
            n,
            &bt_walk_values(23 + n as u64, 3000, [1, 1, 6, 1]),
        );
    }
}

/// The edge n = 1024: a retry run of 1,023 failures is `running` with the counter up to 1023,
/// the 1,024-th fails and returns to 0, and the next failure is the first of a new run. A
/// timeout runs 1,024 ticks of `running` up to 1024; the 1,025-th fires, and the next
/// `running` is `running` again with the counter 1; an absent tick at 1024 keeps it there.
#[test]
fn a_decorator_of_1024_wraps_where_its_rule_says() {
    let failure = bt_word("failure");
    let running = bt_word("running");
    let mut retry = vec![failure.clone(); 1024];
    retry.extend([failure.clone(), bt_word("success"), failure.clone()]);
    bt_drive("retry", 1024, &retry);
    let mut timeout = vec![running.clone(); 1024];
    timeout.extend([
        Value::Absent,
        running.clone(),
        running.clone(),
        bt_word("success"),
    ]);
    bt_drive("timeout", 1024, &timeout);
    let mut outcome = vec![running.clone(); 1024];
    outcome.extend([failure, running.clone()]);
    bt_drive("timeout", 1024, &outcome);
}

/// Rules `condition` and `action` on every row of `true`, `false` and `absent`, the expected
/// status written out from the rule text.
#[test]
fn condition_and_action_give_their_rule_on_every_row_with_absent() {
    let holds = bt_node("condition", "", &[("holds".to_owned(), "bool")]);
    for (input, expected) in [
        (Value::True, bt_word("success")),
        (Value::False, bt_word("failure")),
        (Value::Absent, Value::Absent),
    ] {
        let (outputs, _) = step(&holds, &holds.initial_state(), std::slice::from_ref(&input));
        assert_eq!(outputs, [expected], "condition on {input:?}");
    }
    let action = bt_node(
        "action",
        "",
        &[("done".to_owned(), "bool"), ("failed".to_owned(), "bool")],
    );
    let flags = [Value::True, Value::False, Value::Absent];
    for done in &flags {
        for failed in &flags {
            let expected = if *failed == Value::True {
                bt_word("failure")
            } else if *done == Value::True {
                bt_word("success")
            } else {
                bt_word("running")
            };
            let (outputs, _) = step(
                &action,
                &action.initial_state(),
                &[done.clone(), failed.clone()],
            );
            assert_eq!(
                outputs,
                [expected],
                "action on done {done:?}, failed {failed:?}"
            );
        }
    }
}

const BT_TRY: &str = "  - name: try
    summary: A retry between child and status.
    inputs: [{name: child, type: {enum: [success, failure, running]}}]
    outputs: [{name: status, type: {enum: [success, failure, running]}}]
    instances: [{name: d, kind: decorator, params: {mode: retry, n: 2}}]
    connections: [{from: child, to: d.child}, {from: d.status, to: status}]
";

const BT_HELD: &str = "  - name: held
    summary: A timeout and a register between child and status.
    inputs: [{name: child, type: {enum: [success, failure, running]}}]
    outputs: [{name: status, type: {enum: [success, failure, running]}}]
    instances:
      - {name: d, kind: decorator, params: {mode: timeout, n: 3}}
      - {name: r, kind: register, params: {t: {enum: [success, failure, running]}, init: running}}
    connections: [{from: child, to: d.child}, {from: d.status, to: r.d}, {from: r.q, to: status}]
";

const BT_DEEP: &str = "  - name: deep
    summary: try, one level further down.
    inputs: [{name: child, type: {enum: [success, failure, running]}}]
    outputs: [{name: status, type: {enum: [success, failure, running]}}]
    instances: [{name: t, kind: try}]
    connections: [{from: child, to: t.child}, {from: t.status, to: status}]
";

const BT_SPIN: &str = "  - name: spin
    summary: A decorator fed by its own status.
    inputs: []
    outputs: [{name: status, type: {enum: [success, failure, running]}}]
    instances: [{name: d, kind: decorator, params: {mode: timeout, n: 2}}]
    connections: [{from: d.status, to: d.child}, {from: d.status, to: status}]
";

const BT_LATCH: &str = "  - name: latch
    summary: A decorator fed by its own status through a register.
    inputs: []
    outputs: [{name: status, type: {enum: [success, failure, running]}}]
    instances:
      - {name: d, kind: decorator, params: {mode: timeout, n: 2}}
      - {name: r, kind: register, params: {t: {enum: [success, failure, running]}, init: running}}
    connections: [{from: d.status, to: r.d}, {from: r.q, to: d.child}, {from: d.status, to: status}]
";

/// The entries `entry` reaches, in declaration order, under `composites:` (rule `nest`
/// refuses an entry the top composite does not reach).
fn bt_entries(entry: &str) -> String {
    let entries = match entry {
        "try" => vec![BT_TRY],
        "held" => vec![BT_HELD],
        "deep" => vec![BT_TRY, BT_DEEP],
        "spin" => vec![BT_SPIN],
        "latch" => vec![BT_LATCH],
        other => panic!("no entry {other}"),
    };
    format!("format: gatter/1\ncomposites:\n{}", entries.concat())
}

/// The top `top` holds `e` of `entry` and a sequence `s` whose second child is `e`'s status
/// and whose status drives `e`'s child: a cycle through `e` across the nesting.
fn bt_cycle_through(entry: &str) -> String {
    format!(
        "{}composite:
  name: top
  summary: A sequence fed back through an entry.
  inputs: [{{name: a, type: {BT_STATUS}}}]
  outputs: [{{name: status, type: {BT_STATUS}}}]
  instances:
    - {{name: e, kind: {entry}}}
    - {{name: s, kind: sequence, params: {{children: [first, second]}}}}
  connections:
    - {{from: a, to: s.first}}
    - {{from: e.status, to: s.second}}
    - {{from: s.status, to: e.child}}
    - {{from: s.status, to: status}}
",
        bt_entries(entry)
    )
}

fn bt_holding(entry: &str) -> String {
    format!(
        "{}composite:
  name: top
  summary: Holds one entry.
  inputs: []
  outputs: [{{name: status, type: {BT_STATUS}}}]
  instances: [{{name: e, kind: {entry}}}]
  connections: [{{from: e.status, to: status}}]
",
        bt_entries(entry)
    )
}

fn bt_check_document(text: &str) -> Result<gatter_core::Circuit, gatter_core::Refusal> {
    match read(text) {
        Ok(gatter_core::Document::Composite(document)) => gatter_core::check_document(&document),
        other => panic!("not read: {other:?}"),
    }
}

/// Rule `loop`: the counter of a decorator is state and no delay, so a cycle through a
/// decorator inside a nested entry, one or two levels down, is a `CombinationalLoop`, named at
/// the first instance on it and its first input on it; a cycle wholly inside an entry is named
/// at its full path.
#[test]
fn a_decorator_inside_a_nested_entry_does_not_break_a_loop() {
    for entry in ["try", "deep"] {
        match bt_check_document(&bt_cycle_through(entry)) {
            Ok(_) => panic!("a cycle through a decorator in `{entry}` is admitted"),
            Err(refusal) => assert_eq!(
                (refusal.word, refusal.at.as_str()),
                (RefusalWord::CombinationalLoop, "top/e.child"),
                "{entry}: {refusal}"
            ),
        }
    }
    match bt_check_document(&bt_holding("spin")) {
        Ok(_) => panic!("a decorator fed by its own status inside an entry is admitted"),
        Err(refusal) => assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (RefusalWord::CombinationalLoop, "top/e/d.child"),
            "{refusal}"
        ),
    }
}

/// Rule `loop`: a register breaks the same cycles, inside the entry and across it, and the
/// admitted circuit steps by the rules: the register gives its `init` first.
#[test]
fn a_register_inside_a_nested_entry_breaks_the_loop() {
    let across = bt_check_document(&bt_cycle_through("held"))
        .unwrap_or_else(|refusal| panic!("a register on the cycle across `held`: {refusal}"));
    let (outputs, _) = step(&across, &across.initial_state(), &[bt_word("success")]);
    assert_eq!(
        outputs,
        [bt_word("running")],
        "s: success, then the register's init"
    );
    let inside = bt_check_document(&bt_holding("latch"))
        .unwrap_or_else(|refusal| panic!("a register on the cycle inside `latch`: {refusal}"));
    let mut state = inside.initial_state();
    let mut seen = Vec::new();
    for _ in 0..4 {
        let (outputs, next) = step(&inside, &state, &[]);
        seen.extend(outputs);
        state = next;
    }
    assert_eq!(
        seen,
        [
            bt_word("running"),
            bt_word("running"),
            bt_word("failure"),
            bt_word("failure"),
        ],
        "timeout 2 fed `running`, `running`, `running` (fires), then its own `failure`"
    );
}

/// Parameters that are no integer, out of every range, or of the wrong shape are
/// `InvalidParameter` at the instance and never a panic.
#[test]
fn hostile_behaviour_tree_parameters_are_refused_without_a_panic() {
    for (kind, params) in [
        (
            "decorator",
            "{mode: retry, n: 340282366920938463463374607431768211455}",
        ),
        ("decorator", "{mode: retry, n: -9223372036854775809}"),
        ("decorator", "{mode: timeout, n: 1.5}"),
        ("decorator", "{mode: timeout, n: '2'}"),
        ("decorator", "{mode: [retry], n: 2}"),
        ("decorator", "{mode: retry, n: 2, extra: 1}"),
        ("parallel", "{children: [a, b], k: true}"),
        ("parallel", "{children: [a, b], k: 9223372036854775807}"),
        ("parallel", "{children: {a: b}, k: 1}"),
        ("sequence", "{children: a}"),
        ("fallback", "{children: [a, Bad]}"),
    ] {
        let text = format!(
            "format: gatter/1\ncomposite:\n  name: c\n  summary: S.\n  inputs: []\n  \
             outputs: []\n  instances: [{{name: i, kind: {kind}, params: {params}}}]\n  \
             connections: []\n"
        );
        match read(&text) {
            Err(refusal) => assert_eq!(
                refusal.word,
                RefusalWord::MalformedDocument,
                "{kind} {params}: {refusal}"
            ),
            Ok(gatter_core::Document::Composite(document)) => match check(&document.composite) {
                Ok(_) => panic!("{kind} {params} is admitted"),
                Err(refusal) => assert_eq!(
                    (refusal.word, refusal.at.as_str()),
                    (RefusalWord::InvalidParameter, "c/i"),
                    "{kind} {params}: {refusal}"
                ),
            },
            Ok(other) => panic!("{other:?}"),
        }
    }
}

/// `step` takes the state from its caller: a decorator counter the table does not have, of
/// another type, or a missing slot gives some outputs and no panic.
#[test]
fn a_decorator_stepped_from_a_foreign_state_does_not_panic() {
    let circuit = bt_node(
        "decorator",
        "{mode: retry, n: 2}",
        &[("child".to_owned(), BT_STATUS)],
    );
    for state in [
        vec![Value::Int(5000)],
        vec![Value::Int(-1)],
        vec![Value::Int(i64::MAX)],
        vec![bt_word("success")],
        vec![Value::Absent],
        vec![],
    ] {
        for child in bt_values() {
            let (outputs, _) = step(&circuit, &State::new(state.clone()), &[child]);
            assert_eq!(outputs.len(), 1, "{state:?}");
        }
    }
}
