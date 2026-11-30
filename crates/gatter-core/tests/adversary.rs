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
    crate::support::failed(run_scenarios(
        &check(composite).expect("the variant is admitted"),
    ))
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
    let (outputs, next) =
        step(&circuit, &circuit.initial_state(), &[Value::True]).expect("no learned node faults");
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
    let (outputs, _) =
        step(&circuit, &circuit.initial_state(), &[Value::True]).expect("no learned node faults");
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
            let (outputs, next) = step(&circuit, &state, &row).expect("no learned node faults");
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
            let (outputs, _) = step(&circuit, &state, &row).expect("no learned node faults");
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
        let (outputs, next) =
            step(&circuit, &state, std::slice::from_ref(child)).expect("no learned node faults");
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
        let (outputs, _) = step(&holds, &holds.initial_state(), std::slice::from_ref(&input))
            .expect("no learned node faults");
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
            )
            .expect("no learned node faults");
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
    let (outputs, _) = step(&across, &across.initial_state(), &[bt_word("success")])
        .expect("no learned node faults");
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
        let (outputs, next) = step(&inside, &state, &[]).expect("no learned node faults");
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
            let (outputs, _) = step(&circuit, &State::new(state.clone()), &[child])
                .expect("no learned node faults");
            assert_eq!(outputs.len(), 1, "{state:?}");
        }
    }
}

// ------------------------------------------------- opaque kinds, oracles and rule `account`

/// Adversarial cases against rules `opaque`, `oracle` and `account` of
/// `spec/meta/semantics.yaml`, the shapes `kind-tick` and `composite-tick` of
/// `spec/meta/documents.yaml`, and `spec/examples/llm-route.yaml`.
mod llm_route {
    use gatter_core::{
        Catalog, Document, Name, RefusalWord, RunError, State, TraceKey, Value, check,
        check_document, read, run, run_scenarios, step,
    };

    use crate::support::{composite, spec_text};

    const WIDE: &str = "{enum: [api_key, keyless, subscription]}";
    const NARROW: &str = "{enum: [api_key, keyless]}";

    /// A model call whose `account` is fed through `instances` and `connections`; the
    /// composite exposes a credential that may be a subscription (`account`), the same as an
    /// option (`opt`), and a selector (`sel`).
    fn leak(instances: &str, connections: &str) -> String {
        format!(
            "\
format: gatter/1
composite:
  name: leak
  summary: A credential on its way to a model call.
  inputs:
    - {{name: account, type: {WIDE}}}
    - {{name: opt, type: {{option: {WIDE}}}}}
    - {{name: sel, type: {{enum: [p, q]}}}}
  outputs:
    - {{name: outcome, type: {{enum: [answer, tool_call, refusal, error]}}}}
  instances:
    - {{name: llm, kind: llm_node}}
{instances}  connections:
    - {{from: llm.outcome, to: outcome}}
{connections}"
        )
    }

    fn refusal_of(text: &str) -> gatter_core::Refusal {
        match read(text) {
            Ok(Document::Composite(document)) => match check_document(&document) {
                Ok(_) => panic!("check admits the composite:\n{text}"),
                Err(refusal) => refusal,
            },
            Ok(other) => panic!("no composite document: {other:?}"),
            Err(refusal) => refusal,
        }
    }

    /// Rule `account`: "rule 1 follows the value through every `map`, `mux` and `merge` on
    /// the way" and "value-set inclusion is exactly the claim that no subscription value can
    /// reach the input, wherever it is wired, selected or mapped on the way". Every wrapping
    /// that carries a subscription is `TypeMismatch` at the first connection whose `to` has
    /// no `subscription`, by its full path.
    #[test]
    fn no_wrapping_carries_a_subscription_into_an_llm_node() {
        let cases: Vec<(&str, String, String, &[&str])> = vec![
            (
                "a register of the wide type",
                format!("    - {{name: r, kind: register, params: {{t: {WIDE}, init: absent}}}}\n"),
                "    - {from: account, to: r.d}\n    - {from: r.q, to: llm.account}\n".to_owned(),
                &["leak/llm.account"],
            ),
            (
                "a register of the narrow type",
                format!(
                    "    - {{name: r, kind: register, params: {{t: {NARROW}, init: absent}}}}\n"
                ),
                "    - {from: account, to: r.d}\n    - {from: r.q, to: llm.account}\n".to_owned(),
                &["leak/r.d"],
            ),
            (
                "a mux of the wide type",
                format!(
                    "    - {{name: m, kind: mux, params: {{cases: {{enum: [p, q]}}, t: {WIDE}}}}}\n"
                ),
                "    - {from: sel, to: m.sel}\n    - {from: account, to: m.p}\n    - {from: account, to: m.q}\n    - {from: m.z, to: llm.account}\n".to_owned(),
                &["leak/llm.account"],
            ),
            (
                "a mux of the narrow type",
                format!(
                    "    - {{name: m, kind: mux, params: {{cases: {{enum: [p, q]}}, t: {NARROW}}}}}\n"
                ),
                "    - {from: sel, to: m.sel}\n    - {from: account, to: m.p}\n    - {from: account, to: m.q}\n    - {from: m.z, to: llm.account}\n".to_owned(),
                &["leak/m.p", "leak/m.q"],
            ),
            (
                "a merge of the wide type",
                format!(
                    "    - {{name: g, kind: merge, params: {{t: {WIDE}, priority: [p, q]}}}}\n"
                ),
                "    - {from: account, to: g.p}\n    - {from: account, to: g.q}\n    - {from: g.z, to: llm.account}\n".to_owned(),
                &["leak/llm.account"],
            ),
            (
                "a merge of the narrow type",
                format!(
                    "    - {{name: g, kind: merge, params: {{t: {NARROW}, priority: [p, q]}}}}\n"
                ),
                "    - {from: account, to: g.p}\n    - {from: account, to: g.q}\n    - {from: g.z, to: llm.account}\n".to_owned(),
                &["leak/g.p", "leak/g.q"],
            ),
            (
                "a record packed wide and unpacked wide",
                format!(
                    "    - {{name: pk, kind: pack, params: {{t: {{record: [{{name: account, type: {WIDE}}}]}}}}}}\n    - {{name: up, kind: unpack, params: {{t: {{record: [{{name: account, type: {WIDE}}}]}}}}}}\n"
                ),
                "    - {from: account, to: pk.account}\n    - {from: pk.z, to: up.a}\n    - {from: up.account, to: llm.account}\n".to_owned(),
                &["leak/llm.account"],
            ),
            (
                "a record packed wide and unpacked narrow",
                format!(
                    "    - {{name: pk, kind: pack, params: {{t: {{record: [{{name: account, type: {WIDE}}}]}}}}}}\n    - {{name: up, kind: unpack, params: {{t: {{record: [{{name: account, type: {NARROW}}}]}}}}}}\n"
                ),
                "    - {from: account, to: pk.account}\n    - {from: pk.z, to: up.a}\n    - {from: up.account, to: llm.account}\n".to_owned(),
                &["leak/up.a"],
            ),
            (
                "an option of the wide type",
                String::new(),
                "    - {from: opt, to: llm.account}\n".to_owned(),
                &["leak/llm.account"],
            ),
        ];
        for (what, instances, connections, at) in cases {
            let refusal = refusal_of(&leak(&instances, &connections));
            assert!(
                refusal.word == RefusalWord::TypeMismatch && at.contains(&refusal.at.as_str()),
                "{what}: expected TypeMismatch at one of {at:?}, got {refusal}"
            );
        }
    }

    /// A subscription spelled as a parameter value of a narrow type is no value of it, so no
    /// constant can put one on the wire either.
    #[test]
    fn no_parameter_spells_a_subscription_into_a_narrow_credential() {
        let register = leak(
            &format!(
                "    - {{name: r, kind: register, params: {{t: {NARROW}, init: subscription}}}}\n"
            ),
            "    - {from: r.q, to: r.d}\n    - {from: r.q, to: llm.account}\n",
        );
        let map = leak(
            &format!(
                "    - name: m\n      kind: map\n      params:\n        from: {WIDE}\n        to: {NARROW}\n        table:\n          - {{in: api_key, out: api_key}}\n          - {{in: keyless, out: keyless}}\n          - {{in: subscription, out: subscription}}\n"
            ),
            "    - {from: account, to: m.a}\n    - {from: m.z, to: llm.account}\n",
        );
        for text in [register, map] {
            let refusal = refusal_of(&text);
            assert!(
                matches!(
                    refusal.word,
                    RefusalWord::InvalidParameter | RefusalWord::MalformedDocument
                ),
                "{refusal}\n{text}"
            );
        }
    }

    /// An entry that holds a model call, at one and two levels of nesting.
    fn nested(top_input: &str, mid: bool, inner_input: &str) -> String {
        let (top_kind, mid_entry) = if mid {
            (
                "mid",
                format!(
                    "  - name: mid
    summary: One more level.
    inputs:
      - {{name: account, type: {top_input}}}
    outputs:
      - {{name: outcome, type: {{enum: [answer, tool_call, refusal, error]}}}}
    instances:
      - {{name: j, kind: inner}}
    connections:
      - {{from: account, to: j.account}}
      - {{from: j.outcome, to: outcome}}
"
                ),
            )
        } else {
            ("inner", String::new())
        };
        format!(
            "\
format: gatter/1
composites:
  - name: inner
    summary: One model call.
    inputs:
      - {{name: account, type: {inner_input}}}
    outputs:
      - {{name: outcome, type: {{enum: [answer, tool_call, refusal, error]}}}}
    instances:
      - {{name: llm, kind: llm_node}}
    connections:
      - {{from: account, to: llm.account}}
      - {{from: llm.outcome, to: outcome}}
{mid_entry}composite:
  name: top
  summary: A credential of any kind handed down.
  inputs:
    - {{name: account, type: {WIDE}}}
  outputs:
    - {{name: outcome, type: {{enum: [answer, tool_call, refusal, error]}}}}
  instances:
    - {{name: i, kind: {top_kind}}}
  connections:
    - {{from: account, to: i.account}}
    - {{from: i.outcome, to: outcome}}
"
        )
    }

    /// Rule `account` and rule `nest`: the refusal names the input at fault by its full
    /// instance path, at every depth.
    #[test]
    fn a_nested_subscription_is_refused_at_its_full_path() {
        for (text, at) in [
            (nested(WIDE, false, WIDE), "top/i/llm.account"),
            (nested(WIDE, false, NARROW), "top/i.account"),
            (nested(WIDE, true, WIDE), "top/i/j/llm.account"),
            (nested(WIDE, true, NARROW), "top/i/j.account"),
            (nested(NARROW, true, NARROW), "top/i.account"),
        ] {
            let refusal = refusal_of(&text);
            assert_eq!(
                (refusal.word, refusal.at.as_str()),
                (RefusalWord::TypeMismatch, at),
                "{refusal}\n{text}"
            );
        }
    }

    /// An entry whose exposed output is narrow but driven by a wide input: rule 1 holds on the
    /// connection into the exposed output too, so a narrow-typed port never carries one.
    #[test]
    fn an_entry_output_cannot_launder_a_subscription() {
        let text = format!(
            "\
format: gatter/1
composites:
  - name: launder
    summary: Claims a narrow credential.
    inputs:
      - {{name: account, type: {WIDE}}}
    outputs:
      - {{name: acct, type: {NARROW}}}
    instances: []
    connections:
      - {{from: account, to: acct}}
composite:
  name: top
  summary: A laundered credential into a model call.
  inputs:
    - {{name: account, type: {WIDE}}}
  outputs:
    - {{name: outcome, type: {{enum: [answer, tool_call, refusal, error]}}}}
  instances:
    - {{name: s, kind: launder}}
    - {{name: llm, kind: llm_node}}
  connections:
    - {{from: account, to: s.account}}
    - {{from: s.acct, to: llm.account}}
    - {{from: llm.outcome, to: outcome}}
"
        );
        let refusal = refusal_of(&text);
        assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (RefusalWord::TypeMismatch, "top/s.acct"),
            "{refusal}"
        );
    }

    /// One model call, its scenario tick `tick`.
    fn ask(tick: &str) -> String {
        format!(
            "\
format: gatter/1
composite:
  name: ask
  summary: One model call.
  inputs:
    - {{name: account, type: {NARROW}}}
  outputs:
    - {{name: outcome, type: {{enum: [answer, tool_call, refusal, error]}}}}
  instances:
    - {{name: llm, kind: llm_node}}
  connections:
    - {{from: account, to: llm.account}}
    - {{from: llm.outcome, to: outcome}}
  scenarios:
    - name: one
      ticks:
        - {tick}
"
        )
    }

    const INVERTER: &str = "\
format: gatter/1
composite:
  name: inv
  summary: An inverter.
  inputs: [{name: x, type: bool}]
  outputs: [{name: y, type: bool}]
  instances:
    - {name: n, kind: not, params: {t: bool}}
  connections:
    - {from: x, to: n.a}
    - {from: n.z, to: y}
  scenarios:
    - name: one
      ticks:
        - {in: {x: true}, oracle: null, out: {y: false}}
";

    /// `spec/meta/documents.yaml`, `composite-tick.oracle`: "refused when it has none", of
    /// shape `map<name, value>`. A written `oracle: null` on a composite without an opaque
    /// instance is a key the tick may not have and no map.
    #[test]
    fn a_null_oracle_on_a_composite_without_an_opaque_instance_is_refused() {
        let refusal = refusal_of(INVERTER);
        assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (
                RefusalWord::MalformedDocument,
                "composite.scenarios[0].ticks[0].oracle"
            ),
            "{refusal}"
        );
    }

    /// `kind-tick.oracle`: "refused when it is not [opaque]". A written `oracle: null` on a
    /// tick of `not` is that key.
    #[test]
    fn a_null_oracle_on_a_kind_that_is_not_opaque_is_refused() {
        let not = spec_text("atoms/not.yaml");
        let first = not.find("out:").expect("a tick");
        let mut answered = not.clone();
        answered.insert_str(first, "oracle: null, ");
        match read(&answered) {
            Ok(_) => panic!("the reader admits `oracle: null` on a tick of `not`"),
            Err(refusal) => assert_eq!(
                (refusal.word, refusal.at.as_str()),
                (
                    RefusalWord::MalformedDocument,
                    "kind.scenarios[0].ticks[0].oracle"
                ),
                "{refusal}"
            ),
        }
    }

    /// Rule `oracle`: one answer per instance; the same instance answered twice in one tick is
    /// a name twice where it must be unique (`MalformedDocument`).
    #[test]
    fn an_instance_answered_twice_in_one_tick_is_refused() {
        let refusal = refusal_of(&ask(
            "{in: {account: api_key}, oracle: {llm: answer, llm: error}, out: {outcome: error}}",
        ));
        assert!(
            refusal.word == RefusalWord::MalformedDocument
                && refusal
                    .at
                    .starts_with("composite.scenarios[0].ticks[0].oracle"),
            "{refusal}"
        );
    }

    /// Rule `oracle`: "a key that is no opaque instance ... is `MalformedDocument` at
    /// `composite.scenarios[i].ticks[j].oracle.<key>`", also for a key that is no path at all.
    #[test]
    fn an_oracle_key_that_is_no_path_is_refused_at_its_key() {
        for key in ["llm.oracle", "Llm"] {
            let refusal = refusal_of(&ask(&format!(
                "{{in: {{account: api_key}}, oracle: {{llm: answer, {key}: answer}}, out: {{outcome: answer}}}}"
            )));
            assert_eq!(
                (refusal.word, refusal.at.as_str()),
                (
                    RefusalWord::MalformedDocument,
                    format!("composite.scenarios[0].ticks[0].oracle.{key}").as_str()
                ),
                "{refusal}"
            );
        }
    }

    /// Rule `oracle`: an answer is "the name of one of the kind's outcomes, or `absent`";
    /// every other value, an outcome of the other opaque kind included, is refused at the key.
    #[test]
    fn an_answer_that_is_no_outcome_of_its_kind_is_refused_at_its_key() {
        for answer in [
            "none",
            "unknown",
            "true",
            "1",
            "[answer]",
            "{answer: answer}",
            "Answer",
            "completed",
            "'answer '",
        ] {
            let refusal = refusal_of(&ask(&format!(
                "{{in: {{account: api_key}}, oracle: {{llm: {answer}}}, out: {{outcome: answer}}}}"
            )));
            assert_eq!(
                (refusal.word, refusal.at.as_str()),
                (
                    RefusalWord::MalformedDocument,
                    "composite.scenarios[0].ticks[0].oracle.llm"
                ),
                "{answer}: {refusal}"
            );
        }
    }

    /// Rule `oracle`: `absent` is an answer, and it makes every output absent.
    #[test]
    fn an_absent_answer_makes_the_outcome_absent() {
        let text = ask("{in: {account: api_key}, oracle: {llm: absent}, out: {outcome: absent}}");
        let circuit = check(&composite(&text)).expect("admitted");
        run_scenarios(&circuit).expect("absent answer, absent outcome");
        let wrong = ask("{in: {account: api_key}, oracle: {llm: absent}, out: {outcome: answer}}");
        let circuit = check(&composite(&wrong)).expect("admitted");
        assert!(
            run_scenarios(&circuit).is_err(),
            "an absent answer is no answer"
        );
    }

    const NESTED_ASK: &str = "\
format: gatter/1
composites:
  - name: inner
    summary: One model call.
    inputs:
      - {name: account, type: {enum: [api_key, keyless]}}
    outputs:
      - {name: outcome, type: {enum: [answer, tool_call, refusal, error]}}
    instances:
      - {name: llm, kind: llm_node}
    connections:
      - {from: account, to: llm.account}
      - {from: llm.outcome, to: outcome}
composite:
  name: top
  summary: A model call one level down.
  inputs:
    - {name: account, type: {enum: [api_key, keyless]}}
  outputs:
    - {name: outcome, type: {enum: [answer, tool_call, refusal, error]}}
  instances:
    - {name: t, kind: inner}
  connections:
    - {from: account, to: t.account}
    - {from: t.outcome, to: outcome}
  scenarios:
    - name: one
      ticks:
        - {in: {account: keyless}, ORACLE, out: {outcome: refusal}}
";

    /// Rule `oracle` in a nested entry: the answer is keyed by its path below the composite;
    /// the bare instance name and the composite instance are no opaque instance, and a missing
    /// answer names the path in the detail.
    #[test]
    fn a_nested_answer_is_keyed_by_its_full_path_and_nothing_else() {
        let at = "composite.scenarios[0].ticks[0].oracle";
        for (oracle, expected) in [
            ("oracle: {llm: refusal}", format!("{at}.llm")),
            ("oracle: {t: refusal}", format!("{at}.t")),
            (
                "oracle: {t/llm: refusal, t/llm/x: refusal}",
                format!("{at}.t/llm/x"),
            ),
            ("oracle: {}", at.to_owned()),
        ] {
            let refusal = refusal_of(&NESTED_ASK.replace("ORACLE", oracle));
            assert_eq!(
                (refusal.word, refusal.at.as_str()),
                (RefusalWord::MalformedDocument, expected.as_str()),
                "{oracle}: {refusal}"
            );
            if oracle == "oracle: {}" {
                assert!(refusal.detail.contains("`t/llm`"), "{}", refusal.detail);
            }
        }
        let refusal = refusal_of(&NESTED_ASK.replace("ORACLE, ", ""));
        assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (RefusalWord::MalformedDocument, at),
            "{refusal}"
        );
    }

    /// Rule `opaque`: an opaque instance has no state, so `next` naming it is refused.
    #[test]
    fn a_next_naming_an_opaque_instance_is_refused() {
        let text = ask(
            "{in: {account: api_key}, oracle: {llm: answer}, out: {outcome: answer}, next: {llm: answer}}",
        );
        let refusal = refusal_of(&text);
        assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (
                RefusalWord::MalformedDocument,
                "composite.scenarios[0].ticks[0].next.llm"
            ),
            "{refusal}"
        );
    }

    /// Rule `opaque`: "the kernel checks that the declaration agrees with them, that is that
    /// each tick's `out` is the `out` of the outcome its `oracle` names". A declaration of
    /// `llm_node` whose outcome `answer` gives `refusal`, with scenarios that still answer
    /// `answer` and expect `answer`, disagrees with them: `run` must not pass it.
    #[test]
    fn a_kind_declaration_that_disagrees_with_its_scenarios_is_not_passed() {
        let text = spec_text("atoms/llm_node.yaml");
        let from = "      - {name: answer, out: {outcome: answer}}\n";
        assert_eq!(text.matches(from).count(), 1);
        let disagreeing = text.replace(from, "      - {name: answer, out: {outcome: refusal}}\n");
        let document = read(&disagreeing).unwrap_or_else(|refusal| {
            panic!("the reader refuses it, which also holds the rule: {refusal}")
        });
        match run(&document, &Catalog::atoms()) {
            Err(RunError::Refused(_) | RunError::Failed(_)) => {}
            Err(RunError::Broken(error)) => panic!("{error}"),
            Ok(count) => panic!(
                "`run` passes {count} scenarios of a declaration whose outcome `answer` gives \
                 `refusal` while its scenarios answer `answer` and expect `answer`"
            ),
        }
    }

    fn variant(text: &str) -> Value {
        Value::Variant(Name::new(text).expect("a name"))
    }

    /// The kernel does not panic on input data: `step` given answers of the wrong form, too
    /// few or too many, gives `absent` for an answer it cannot read.
    #[test]
    fn step_reads_a_foreign_answer_as_absent_without_a_panic() {
        let circuit = check(&composite(&ask(
            "{in: {account: api_key}, oracle: {llm: answer}, out: {outcome: answer}}",
        )))
        .expect("admitted");
        let state = State::new(Vec::new());
        for answer in [
            Value::Int(3),
            Value::True,
            Value::None,
            Value::Unknown,
            variant("completed"),
            Value::Record(Vec::new()),
            Value::List(vec![variant("answer")]),
        ] {
            let (outputs, _) = step(&circuit, &state, &[variant("api_key"), answer.clone()])
                .expect("no learned node faults");
            assert_eq!(outputs, [Value::Absent], "{answer:?}");
        }
        let (outputs, _) = step(
            &circuit,
            &state,
            &[variant("subscription"), variant("error"), variant("answer")],
        )
        .expect("no learned node faults");
        assert_eq!(outputs, [variant("error")]);
        let (outputs, _) = step(&circuit, &state, &[]).expect("no learned node faults");
        assert_eq!(outputs, [Value::Absent]);
    }

    /// Rule `explore`: a trace key is an instance path or `<path>.oracle`; names have no dot,
    /// so a key parses one way only, also for an instance or input named `oracle`.
    #[test]
    fn a_trace_key_is_a_path_or_a_path_and_oracle_only() {
        for good in [
            "llm",
            "llm.oracle",
            "t/e/llm.oracle",
            "oracle",
            "oracle.oracle",
            "oracle/oracle.oracle",
        ] {
            let key = TraceKey::new(good).unwrap_or_else(|detail| panic!("{good}: {detail}"));
            assert_eq!(key.as_str(), good);
        }
        for bad in [
            "",
            ".oracle",
            "llm.",
            "llm.oracle.oracle",
            "llm.Oracle",
            "llm.state",
            "llm/.oracle",
            "llm.oracle/t",
            "t//llm.oracle",
            "llm .oracle",
        ] {
            assert!(TraceKey::new(bad).is_err(), "`{bad}` is admitted as a key");
        }
    }
}

/// Adversarial cases against the rules `kpi`, `kpi-compose`, `kpi-measure` and `genetic` (the
/// reader's half) of `spec/meta/semantics.yaml`, each with its expected value worked out by hand
/// from the rule text.
mod kpi_rules {
    use gatter_core::{
        CompositeDocument, Document, FindingKind, KpiExpect, Number, Refusal, RefusalWord,
        RunError, kpi_document, read,
    };

    /// `x` and `y` into `g` (and), `h` (or) and `m` (xor), `m` driven by `g` and `h`, out as `z`.
    fn flat(structure: &str, kpis: &str, scenarios: &str) -> String {
        format!(
            "\
format: gatter/1
composite:
  name: tri
  summary: Three gates.
  inputs:
    - {{name: x, type: bool}}
    - {{name: y, type: bool}}
  outputs:
    - {{name: z, type: bool}}
  instances:
    - {{name: g, kind: and, params: {{t: bool}}}}
    - {{name: h, kind: or, params: {{t: bool}}}}
    - {{name: m, kind: xor, params: {{t: bool}}}}
  connections:
    - {{from: x, to: g.a}}
    - {{from: y, to: g.b}}
    - {{from: x, to: h.a}}
    - {{from: y, to: h.b}}
    - {{from: g.z, to: m.a}}
    - {{from: h.z, to: m.b}}
    - {{from: m.z, to: z}}
{scenarios}{structure}  kpis:
{kpis}"
        )
    }

    /// g.z is true on the first tick only; z is false, true, false.
    const TICKS: &str = "  scenarios:
    - name: walk
      ticks:
        - {in: {x: true, y: true}, out: {z: false}}
        - {in: {x: true, y: false}, out: {z: true}}
        - {in: {x: false, y: false}, out: {z: false}}
";

    /// `inner` (u: and, v: or) inside `outer` (f: inner, w: xor) inside `top` (e: outer, g: and);
    /// `{inner}`, `{outer}` and `{top}` are each composite's `structure` lines.
    fn nested(inner: &str, outer: &str, top: &str, kpis: &str) -> String {
        format!(
            "\
format: gatter/1
composites:
  - name: inner
    summary: An and into an or.
    inputs: [{{name: p, type: bool}}, {{name: r, type: bool}}]
    outputs: [{{name: z, type: bool}}]
    instances:
      - {{name: u, kind: and, params: {{t: bool}}}}
      - {{name: v, kind: or, params: {{t: bool}}}}
    connections:
      - {{from: p, to: u.a}}
      - {{from: r, to: u.b}}
      - {{from: u.z, to: v.a}}
      - {{from: r, to: v.b}}
      - {{from: v.z, to: z}}
{inner}  - name: outer
    summary: An inner into a xor.
    inputs: [{{name: p, type: bool}}, {{name: r, type: bool}}]
    outputs: [{{name: z, type: bool}}]
    instances:
      - {{name: f, kind: inner}}
      - {{name: w, kind: xor, params: {{t: bool}}}}
    connections:
      - {{from: p, to: f.p}}
      - {{from: r, to: f.r}}
      - {{from: f.z, to: w.a}}
      - {{from: r, to: w.b}}
      - {{from: w.z, to: z}}
{outer}composite:
  name: top
  summary: An outer into an and.
  inputs: [{{name: x, type: bool}}, {{name: y, type: bool}}]
  outputs: [{{name: z, type: bool}}]
  instances:
    - {{name: e, kind: outer}}
    - {{name: g, kind: and, params: {{t: bool}}}}
  connections:
    - {{from: x, to: e.p}}
    - {{from: y, to: e.r}}
    - {{from: e.z, to: g.a}}
    - {{from: y, to: g.b}}
    - {{from: g.z, to: z}}
  scenarios:
    - name: walk
      ticks:
        - {{in: {{x: true, y: true}}, out: {{z: false}}}}
        - {{in: {{x: true, y: false}}, out: {{z: false}}}}
        - {{in: {{x: false, y: false}}, out: {{z: false}}}}
{top}  kpis:
{kpis}"
        )
    }

    const INNER: &str = "    structure:\n      series: [u, v]\n";
    const OUTER: &str = "    structure:\n      parallel: [f, w]\n";
    const TOP: &str = "  structure:\n    series: [e, g]\n";

    fn parsed(text: &str) -> Result<CompositeDocument, Refusal> {
        match read(text)? {
            Document::Composite(document) => Ok(*document),
            other => panic!("not a composite document: {other:?}"),
        }
    }

    fn report(text: &str) -> KpiExpect {
        let document = parsed(text).unwrap_or_else(|refusal| panic!("refused: {refusal}"));
        kpi_document(&document).unwrap_or_else(|error| panic!("kpi: {error:?}"))
    }

    fn values(text: &str) -> Vec<(Option<f64>, Option<f64>)> {
        report(text)
            .kpis
            .iter()
            .map(|reading| {
                (
                    reading.derived.map(Number::get),
                    reading.measured.map(Number::get),
                )
            })
            .collect()
    }

    fn kpi_refusal(text: &str) -> (RefusalWord, String) {
        let document = parsed(text).unwrap_or_else(|refusal| panic!("reader refused: {refusal}"));
        match kpi_document(&document) {
            Err(RunError::Refused(refusal)) => (refusal.word, refusal.at),
            other => panic!("kpi must refuse: {other:?}"),
        }
    }

    fn reader_refusal(text: &str) -> (RefusalWord, String) {
        match parsed(text) {
            Ok(_) => panic!("the reader admits a document it must refuse:\n{text}"),
            Err(refusal) => (refusal.word, refusal.at),
        }
    }

    fn malformed(at: &str) -> (RefusalWord, String) {
        (RefusalWord::MalformedDocument, at.to_owned())
    }

    fn one(name: &str, rest: &str) -> String {
        format!("    - {{name: {name}, {rest}}}\n")
    }

    /// Rule `kpi-compose`, each word over a structure nested three levels: inner is series
    /// [u, v], outer parallel [f, w], top series [e, g]; figures and 2, or 5, xor 3, and the
    /// probabilities and 0.5, or 0.25, xor 0.75.
    #[test]
    fn every_word_composes_through_entries_two_levels_deep() {
        let kpis = [
            one(
                "cost",
                "unit: units, better: lower, compose: additive, figures: {and: 2, or: 5, xor: 3}",
            ),
            one(
                "depth",
                "unit: ticks, better: lower, compose: critical, figures: {and: 2, or: 5, xor: 3}",
            ),
            one(
                "rate",
                "unit: probability, better: higher, compose: reliability, \
                 figures: {and: 0.5, or: 0.25, xor: 0.75}",
            ),
        ]
        .concat();
        // cost: inner 2 + 5 = 7; outer 7 + 3 = 10; top 10 + 2 = 12.
        // depth: inner 7; outer max(7, 3) = 7; top 7 + 2 = 9.
        // rate: inner 0.5 x 0.25 = 0.125; outer 0.125 x 0.75 = 0.09375; top x 0.5 = 0.046875.
        assert_eq!(
            values(&nested(INNER, OUTER, TOP, &kpis)),
            [
                (Some(12.0), None),
                (Some(9.0), None),
                (Some(0.046_875), None)
            ]
        );
        // The outer as a fallback: reliability 1 - (1 - 0.125)(1 - 0.75) = 1 - 0.21875.
        let fallback = "    structure:\n      fallback: [f, w]\n";
        assert_eq!(
            values(&nested(INNER, fallback, TOP, &kpis)),
            [
                (Some(12.0), None),
                (Some(9.0), None),
                (Some(0.781_25 * 0.5), None)
            ]
        );
    }

    /// Rule `kpi-compose`: `mux` is (w1 v1 + ... + wn vn) / (w1 + ... + wn) for every word,
    /// the weights at both ends of their range, a branch a term of its own.
    #[test]
    fn mux_is_the_weighted_expectation_for_every_word_and_any_branch() {
        let structure = "  structure:\n    mux:\n      - {weight: 1000, of: g}\n      - {weight: 1, of: {parallel: [h, m]}}\n";
        let kpis = [
            one(
                "cost",
                "unit: units, better: lower, compose: additive, figures: {and: 2, or: 5, xor: 3}",
            ),
            one(
                "depth",
                "unit: ticks, better: lower, compose: critical, figures: {and: 2, or: 5, xor: 3}",
            ),
            one(
                "rate",
                "unit: probability, better: higher, compose: reliability, \
                 figures: {and: 0.5, or: 0.25, xor: 0.75}",
            ),
        ]
        .concat();
        let expected = [
            (1000.0 * 2.0 + 1.0 * 8.0) / 1001.0,
            (1000.0 * 2.0 + 1.0 * 5.0) / 1001.0,
            (1000.0 * 0.5 + 1.0 * (0.25 * 0.75)) / 1001.0,
        ];
        let got: Vec<f64> = values(&flat(structure, &kpis, ""))
            .into_iter()
            .map(|(derived, _)| derived.expect("a derived value"))
            .collect();
        assert_eq!(got, expected);
        for weight in ["0", "1001", "-1", "1.5"] {
            let structure = format!(
                "  structure:\n    mux:\n      - {{weight: {weight}, of: g}}\n      - {{weight: 1, of: h}}\n"
            );
            assert_eq!(
                reader_refusal(&flat(&structure, &kpis, "")),
                malformed("composite.structure"),
                "weight {weight}"
            );
        }
    }

    /// Rule `kpi-compose`: an empty list of operands is no term (shape `term`).
    #[test]
    fn an_empty_operand_list_is_refused_at_the_structure() {
        let kpis = one(
            "cost",
            "unit: units, better: lower, compose: additive, figures: {and: 2, or: 5, xor: 3}",
        );
        for structure in [
            "  structure:\n    series: []\n",
            "  structure:\n    series: [g, {fallback: []}]\n",
            "  structure:\n    mux: []\n",
            "  structure:\n    series: [g]\n    parallel: [h]\n",
        ] {
            assert_eq!(
                reader_refusal(&flat(structure, &kpis, "")),
                malformed("composite.structure"),
                "{structure}"
            );
        }
    }

    /// Rule `kpi-compose`, step 2 of rule `kpi`: each fault inside an entry two levels down is
    /// named at `<path>/<name>`, the path through the instances.
    #[test]
    fn a_fault_inside_a_nested_entry_is_named_at_its_full_path() {
        let cost = one(
            "cost",
            "unit: units, better: lower, compose: additive, figures: {and: 2, or: 5, xor: 3}",
        );
        let invalid = |at: &str| (RefusalWord::InvalidKpi, at.to_owned());
        let twice = "    structure:\n      series: [u, v, u]\n";
        assert_eq!(
            kpi_refusal(&nested(twice, OUTER, TOP, &cost)),
            invalid("top/e/f/u")
        );
        let unknown = "    structure:\n      series: [u, q]\n";
        assert_eq!(
            kpi_refusal(&nested(unknown, OUTER, TOP, &cost)),
            (RefusalWord::UnknownInstance, "top/e/f/q".to_owned())
        );
        // A composite with no structure beside a `kpis` key is the reader's refusal at
        // `composite.kpis` (shape `composite`, key `structure`), at every depth.
        for missing in [
            nested("", OUTER, TOP, &cost),
            nested(INNER, "", TOP, &cost),
            nested(INNER, OUTER, "", &cost),
        ] {
            assert_eq!(reader_refusal(&missing), malformed("composite.kpis"));
        }
        let no_or = one(
            "cost",
            "unit: units, better: lower, compose: additive, figures: {and: 2, xor: 3}",
        );
        assert_eq!(
            kpi_refusal(&nested(INNER, OUTER, TOP, &no_or)),
            invalid("top/e/f/v")
        );
    }

    /// Rule `kpi-measure`: a measure reads the ports of instances at any depth, by the path
    /// without the top composite's name. `e/f/u.z` (and of x, y) is true on the first tick.
    #[test]
    fn a_measure_reads_a_port_two_levels_deep() {
        let kpis = [
            one(
                "highs",
                "unit: ticks, better: lower, compose: measured, measure: {count: {eq: [e/f/u.z, true]}}",
            ),
            one(
                "share",
                "unit: probability, better: lower, compose: measured, measure: {share: {eq: [e/f/u.z, true]}}",
            ),
        ]
        .concat();
        assert_eq!(
            values(&nested(INNER, OUTER, TOP, &kpis)),
            [(None, Some(1.0)), (None, Some(1.0 / 3.0))]
        );
    }

    /// Rule `kpi`: a gap equal to the tolerance is no finding, one binary64 above it is, in
    /// both directions (derived above and below measured), and either way the result is no
    /// refusal. Derived `cost` is the figure of `g`; measured is the count of ticks with g.z
    /// true, 1.
    #[test]
    fn the_tolerance_edge_holds_in_both_directions() {
        let kpis = |figure: &str, tolerance: &str| {
            one(
                "cost",
                &format!(
                    "unit: units, better: lower, compose: additive, \
                     figures: {{and: {figure}, or: 0, xor: 0}}, \
                     measure: {{count: {{eq: [g.z, true]}}}}, tolerance: {tolerance}"
                ),
            )
        };
        let structure = "  structure: g\n";
        let gaps = |figure: &str, tolerance: &str| -> Vec<(FindingKind, Option<f64>)> {
            report(&flat(structure, &kpis(figure, tolerance), TICKS))
                .findings
                .iter()
                .map(|finding| (finding.finding, finding.gap.map(Number::get)))
                .collect()
        };
        assert_eq!(gaps("3", "2"), [], "a gap of 2 at a tolerance of 2");
        assert_eq!(
            gaps("3", "1.9999999999999998"),
            [(FindingKind::Gap, Some(2.0))],
            "a gap of 2 one binary64 above the tolerance"
        );
        assert_eq!(
            gaps("0", "1"),
            [],
            "measured above derived, at the tolerance"
        );
        assert_eq!(
            gaps("0", "0.9999999999999999"),
            [(FindingKind::Gap, Some(1.0))]
        );
        assert_eq!(gaps("1", "0"), [], "no gap at a tolerance of 0");
        assert_eq!(
            reader_refusal(&flat(structure, &kpis("1", "-0.5"), TICKS)),
            malformed("composite.kpis[0].tolerance")
        );
    }

    /// Rule `kpi`: a value equal to a bound is inside it; one binary64 past it is a finding.
    #[test]
    fn a_value_at_its_bound_is_no_finding_and_one_past_it_is() {
        let findings = |bounds: &str| -> Vec<FindingKind> {
            let kpis = one(
                "cost",
                &format!(
                    "unit: units, better: lower, {bounds}compose: additive, \
                     figures: {{and: 2, or: 5, xor: 3}}"
                ),
            );
            report(&flat("  structure:\n    series: [g, h, m]\n", &kpis, ""))
                .findings
                .iter()
                .map(|finding| finding.finding)
                .collect()
        };
        assert_eq!(findings("min: 10, max: 10, "), []);
        assert_eq!(
            findings("max: 9.999999999999998, "),
            [FindingKind::OutOfBounds]
        );
        assert_eq!(
            findings("min: 10.000000000000002, "),
            [FindingKind::OutOfBounds]
        );
    }

    /// Constant `kpi_value_limit`: a figure, bound or tolerance of exactly 10^9 in absolute
    /// value is admitted; the next binary64 above it is `MalformedDocument` at its key.
    #[test]
    fn the_value_limit_admits_its_own_value_and_refuses_the_next() {
        let kpi = |rest: &str| {
            flat(
                "  structure: g\n",
                &one("cost", &format!("unit: units, better: lower, {rest}")),
                TICKS,
            )
        };
        for good in [
            "min: -1000000000, max: 1000000000, compose: additive, figures: {and: 1000000000}",
            "compose: additive, figures: {and: -1000000000}",
            "compose: additive, figures: {and: 1}, measure: {count: {eq: [z, true]}}, tolerance: 1000000000",
        ] {
            parsed(&kpi(good)).unwrap_or_else(|refusal| panic!("{good}: {refusal}"));
        }
        for (bad, at) in [
            (
                "min: -1000000000.0000001, compose: additive, figures: {and: 1}",
                "min",
            ),
            (
                "max: 1000000000.0000001, compose: additive, figures: {and: 1}",
                "max",
            ),
            (
                "compose: additive, figures: {and: 1000000000.0000001}",
                "figures.and",
            ),
            (
                "compose: additive, figures: {and: 1}, measure: {count: {eq: [z, true]}}, tolerance: 1000000001",
                "tolerance",
            ),
        ] {
            assert_eq!(
                reader_refusal(&kpi(bad)),
                malformed(&format!("composite.kpis[0].{at}")),
                "{bad}"
            );
        }
    }

    /// Shape `number`: a finite YAML integer or decimal. A quoted string is no number, whatever
    /// it spells.
    #[test]
    fn a_quoted_number_is_no_number() {
        for (rest, at) in [
            ("compose: additive, figures: {and: '2'}", "figures.and"),
            ("max: \"9\", compose: additive, figures: {and: 2}", "max"),
        ] {
            let text = flat(
                "  structure: g\n",
                &one("cost", &format!("unit: units, better: lower, {rest}")),
                "",
            );
            assert_eq!(
                reader_refusal(&text),
                malformed(&format!("composite.kpis[0].{at}")),
                "{rest}"
            );
        }
    }

    /// Rule `kpi`: a probability's figures and bounds are from 0 to 1, both ends included.
    #[test]
    fn a_probability_holds_its_ends_and_refuses_one_binary64_past_them() {
        let rate = |rest: &str| {
            flat(
                "  structure:\n    series: [g, h]\n",
                &one(
                    "rate",
                    &format!(
                        "unit: probability, better: higher, {rest}compose: reliability, figures: {{and: 1, or: 0}}"
                    ),
                ),
                "",
            )
        };
        assert_eq!(values(&rate("min: 0, max: 1, ")), [(Some(0.0), None)]);
        assert_eq!(
            reader_refusal(&rate("max: 1.0000000000000002, ")),
            malformed("composite.kpis[0].max")
        );
        assert_eq!(
            reader_refusal(&rate("min: -0.0000000000000001, ")),
            malformed("composite.kpis[0].min")
        );
    }

    /// Rule `kpi`: the unit `probability` goes with `reliability` and `measured` only, and
    /// `reliability` with that unit only, refused at the unit before any later key.
    #[test]
    fn units_and_words_that_do_not_go_together_are_refused_at_the_unit() {
        for rest in [
            "unit: probability, compose: additive, figures: {and: 1}",
            "unit: probability, compose: critical, figures: {and: 1}",
            "unit: units, compose: reliability, figures: {and: 0.5}",
            "unit: Probability, compose: reliability, figures: {and: 0.5}",
        ] {
            let text = flat("  structure: g\n", &one("k", rest), "");
            assert_eq!(
                reader_refusal(&text),
                malformed("composite.kpis[0].unit"),
                "{rest}"
            );
        }
        let measured = flat(
            "  structure: g\n",
            &one(
                "k",
                "unit: probability, better: higher, compose: measured, measure: {share: {eq: [z, true]}}",
            ),
            TICKS,
        );
        assert_eq!(values(&measured), [(None, Some(1.0 / 3.0))]);
    }

    /// Rule `kpi`: `gatter kpi` over a document with no KPI is `MalformedDocument` at
    /// `composite.kpis`, given first: before `check` would refuse the composite.
    #[test]
    fn no_kpi_is_refused_before_check() {
        let text = flat("", "", "")
            .replace("  kpis:\n", "")
            .replace("    - {from: m.z, to: z}\n", "");
        let document = parsed(&text).expect("the reader admits it");
        match kpi_document(&document) {
            Err(RunError::Refused(refusal)) => assert_eq!(
                (refusal.word, refusal.at.as_str()),
                (RefusalWord::MalformedDocument, "composite.kpis")
            ),
            other => panic!("{other:?}"),
        }
    }

    /// Rule `kpi`: steps 1 to 3 in order: an unbound `measure` (1) before a missing figure (2)
    /// before a `share` over no tick (3).
    #[test]
    fn the_steps_of_kpi_give_their_faults_in_order() {
        let figure_missing = one(
            "cost",
            "unit: units, better: lower, compose: additive, figures: {or: 1}",
        );
        let unbound = one(
            "seen",
            "unit: ticks, better: lower, compose: measured, measure: {count: {eq: [nowhere.z, true]}}",
        );
        let share = one(
            "part",
            "unit: probability, better: lower, compose: measured, measure: {share: {eq: [z, true]}}",
        );
        assert_eq!(
            kpi_refusal(&flat(
                "  structure: g\n",
                &[share.clone(), figure_missing.clone(), unbound].concat(),
                ""
            )),
            malformed("composite.kpis[2].measure")
        );
        assert_eq!(
            kpi_refusal(&flat(
                "  structure: g\n",
                &[share.clone(), figure_missing].concat(),
                ""
            )),
            (RefusalWord::InvalidKpi, "tri/g".to_owned())
        );
        assert_eq!(
            kpi_refusal(&flat("  structure: g\n", &share, "")),
            (RefusalWord::InvalidKpi, "tri".to_owned())
        );
    }

    /// Shape `genetic` and rule `genetic`: each parameter in its range and `population` x
    /// (`generations` + 1) at most `search_limit` (4,096), refused at the key named; the
    /// largest product is admitted, one more is not, and no product wraps.
    #[test]
    fn the_genetic_parameters_hold_at_and_past_their_limits() {
        let document = |genetic: &str| {
            format!(
                "{}search:\n  mode: exhaustive\n  require: []\n  points:\n    - {{name: k, point: kind, at: g, values: [and, or]}}\n  genetic: {genetic}\n",
                flat(
                    "  structure: g\n",
                    &one(
                        "cost",
                        "unit: units, better: lower, compose: additive, figures: {and: 1, or: 2}"
                    ),
                    ""
                )
            )
        };
        for good in [
            "{population: 64, generations: 63}",
            "{population: 2048, generations: 1}",
            "{population: 2, generations: 2047}",
            "{generations: 255}",
            "{population: 2, generations: 1, crossover: 0, mutation: 0}",
            "{crossover: 100, mutation: 100, seed: 18446744073709551615}",
        ] {
            parsed(&document(good)).unwrap_or_else(|refusal| panic!("{good}: {refusal}"));
        }
        for (bad, at) in [
            ("{population: 64, generations: 64}", "generations"),
            ("{population: 2049, generations: 1}", "generations"),
            ("{generations: 256}", "generations"),
            (
                "{population: 18446744073709551615, generations: 18446744073709551615}",
                "generations",
            ),
            (
                "{population: 4096, generations: 18446744073709551615}",
                "generations",
            ),
            ("{population: 1}", "population"),
            ("{population: 0}", "population"),
            ("{generations: 0}", "generations"),
            ("{crossover: 101}", "crossover"),
            ("{mutation: 101}", "mutation"),
            ("{seed: -1}", "seed"),
            ("{seed: 18446744073709551616}", "seed"),
            ("{population: 2.5}", "population"),
        ] {
            assert_eq!(
                reader_refusal(&document(bad)),
                malformed(&format!("search.genetic.{at}")),
                "{bad}"
            );
        }
    }
}
