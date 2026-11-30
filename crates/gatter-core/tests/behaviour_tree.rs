//! The behaviour-tree atoms (rules `status`, `behaviour-tree`, `sequence`, `fallback`,
//! `parallel`, `decorator`, `condition` and `action` of `spec/meta/semantics.yaml`): each is
//! compiled to an `fsm`, and an `fsm` document whose table is written here from those rules,
//! independently of the kernel, has the same table and gives the same outputs on every
//! scenario of the atom's file; the sizes of the tables, counted in entries; latency 0; the
//! parameter sort `count` and the parameter keys `min`, `max` and `only_for`.

use gatter_core::{
    Catalog, Circuit, Document, Fsm, KindScenario, Node, RefusalWord, State, Value, check,
    check_document, kind_circuits, read, step,
};

use crate::support::{composite, spec_document};

const STATUS: &str = "{enum: [success, failure, running]}";

fn eq(port: &str, value: &str) -> String {
    format!("{{eq: [{port}, {value}]}}")
}

fn ne(port: &str, value: &str) -> String {
    format!("{{ne: [{port}, {value}]}}")
}

fn all(items: &[String]) -> String {
    format!("{{all: [{}]}}", items.join(", "))
}

fn any(items: &[String]) -> String {
    format!("{{any: [{}]}}", items.join(", "))
}

/// One transition of a hand-written table.
fn row(from: usize, when: Option<String>, to: usize, out: &str) -> String {
    match when {
        Some(guard) => {
            format!("{{from: s{from}, when: {guard}, to: s{to}, out: {{status: {out}}}}}")
        }
        None => format!("{{from: s{from}, to: s{to}, out: {{status: {out}}}}}"),
    }
}

/// A hand-written table: its number of states and its transitions in order.
struct Table {
    states: usize,
    rows: Vec<String>,
}

/// Rules `sequence` and `fallback`: `pass` is the status that lets the walk go on (`success`
/// for a sequence), `stop` the other outcome.
fn walk(children: &[String], pass: &str, stop: &str) -> Table {
    let mut rows = Vec::new();
    for (i, child) in children.iter().enumerate() {
        for value in [stop, "running"] {
            let guard = if i == 0 {
                eq(child, value)
            } else {
                let mut terms: Vec<String> = children
                    .iter()
                    .take(i)
                    .map(|before| eq(before, pass))
                    .collect();
                terms.push(eq(child, value));
                all(&terms)
            };
            rows.push(row(0, Some(guard), 0, value));
        }
    }
    let last = match children {
        [only] => eq(only, pass),
        _ => all(&children
            .iter()
            .map(|child| eq(child, pass))
            .collect::<Vec<_>>()),
    };
    rows.push(row(0, Some(last), 0, pass));
    Table { states: 1, rows }
}

/// Every set of `size` of `items`, in lexicographic order of their positions.
fn subsets(items: &[String], size: usize) -> Vec<Vec<String>> {
    if size == 0 {
        return vec![Vec::new()];
    }
    let mut found = Vec::new();
    for (index, first) in items.iter().enumerate() {
        for mut rest in subsets(&items[index + 1..], size - 1) {
            rest.insert(0, first.clone());
            found.push(rest);
        }
    }
    found
}

/// Rule `parallel`.
fn parallel(children: &[String], k: usize) -> Table {
    let n = children.len();
    let quorum = |size: usize, value: &str| {
        any(&subsets(children, size)
            .iter()
            .map(|set| all(&set.iter().map(|child| eq(child, value)).collect::<Vec<_>>()))
            .collect::<Vec<_>>())
    };
    let present = all(&children
        .iter()
        .map(|child| ne(child, "absent"))
        .collect::<Vec<_>>());
    Table {
        states: 1,
        rows: vec![
            row(0, Some(quorum(k, "success")), 0, "success"),
            row(0, Some(quorum(n - k + 1, "failure")), 0, "failure"),
            row(0, Some(present), 0, "running"),
        ],
    }
}

/// Rule `decorator`.
fn decorator(mode: &str, n: usize) -> Table {
    let child = |value: &str| Some(eq("child", value));
    match mode {
        "invert" => Table {
            states: 1,
            rows: vec![
                row(0, child("success"), 0, "failure"),
                row(0, child("failure"), 0, "success"),
                row(0, child("running"), 0, "running"),
            ],
        },
        "retry" => {
            let mut rows = Vec::new();
            for i in 0..n {
                rows.push(row(i, child("success"), 0, "success"));
                rows.push(if i < n - 1 {
                    row(i, child("failure"), i + 1, "running")
                } else {
                    row(i, child("failure"), 0, "failure")
                });
                rows.push(row(i, child("running"), i, "running"));
            }
            Table { states: n, rows }
        }
        "timeout" => {
            let mut rows = Vec::new();
            for i in 0..=n {
                rows.push(row(i, child("success"), 0, "success"));
                rows.push(row(i, child("failure"), 0, "failure"));
                rows.push(if i < n {
                    row(i, child("running"), i + 1, "running")
                } else {
                    row(i, child("running"), 0, "failure")
                });
            }
            Table {
                states: n + 1,
                rows,
            }
        }
        other => panic!("no mode `{other}`"),
    }
}

/// Rule `condition`.
fn condition() -> Table {
    Table {
        states: 1,
        rows: vec![
            row(0, Some(eq("holds", "true")), 0, "success"),
            row(0, Some(eq("holds", "false")), 0, "failure"),
        ],
    }
}

/// Rule `action`.
fn action() -> Table {
    Table {
        states: 1,
        rows: vec![
            row(0, Some(eq("failed", "true")), 0, "failure"),
            row(0, Some(eq("done", "true")), 0, "success"),
            row(0, None, 0, "running"),
        ],
    }
}

fn names(node: Option<&Node>) -> Vec<String> {
    match node {
        Some(Node::Seq(items)) => items
            .iter()
            .map(|item| item.as_str().expect("a name").to_owned())
            .collect(),
        other => panic!("no list of names: {other:?}"),
    }
}

fn count(node: Option<&Node>) -> usize {
    match node {
        Some(Node::Int(value)) => usize::try_from(*value).expect("a count"),
        other => panic!("no count: {other:?}"),
    }
}

/// The hand-written table of `atom` for the parameters of `scenario`, and the atom's inputs as
/// `(name, type)`.
fn hand_table(atom: &str, scenario: &KindScenario) -> (Table, Vec<(String, &'static str)>) {
    let param = |name: &str| {
        scenario
            .params
            .iter()
            .find(|(key, _)| key.as_str() == name)
            .map(|(_, value)| value)
    };
    let status_inputs = |children: &[String]| {
        children
            .iter()
            .map(|child| (child.clone(), STATUS))
            .collect::<Vec<_>>()
    };
    match atom {
        "sequence" | "fallback" => {
            let children = names(param("children"));
            let (pass, stop) = if atom == "sequence" {
                ("success", "failure")
            } else {
                ("failure", "success")
            };
            (walk(&children, pass, stop), status_inputs(&children))
        }
        "parallel" => {
            let children = names(param("children"));
            let k = count(param("k"));
            (parallel(&children, k), status_inputs(&children))
        }
        "decorator" => {
            let mode = param("mode")
                .and_then(Node::as_str)
                .expect("a mode")
                .to_owned();
            let n = if mode == "invert" {
                0
            } else {
                count(param("n"))
            };
            (decorator(&mode, n), vec![("child".to_owned(), STATUS)])
        }
        "condition" => (condition(), vec![("holds".to_owned(), "bool")]),
        "action" => (
            action(),
            vec![("done".to_owned(), "bool"), ("failed".to_owned(), "bool")],
        ),
        other => panic!("no behaviour-tree atom `{other}`"),
    }
}

/// An `fsm` document of the table, its ports exposed under their own names.
fn hand_document(table: &Table, inputs: &[(String, &str)]) -> String {
    let ports: Vec<String> = inputs
        .iter()
        .map(|(name, ty)| format!("{{name: {name}, type: {ty}}}"))
        .collect();
    let ports = ports.join(", ");
    let states: Vec<String> = (0..table.states).map(|i| format!("s{i}")).collect();
    let mut text = format!(
        "format: gatter/1\ncomposite:\n  name: hand\n  summary: A table written by hand.\n  \
         inputs: [{ports}]\n  outputs: [{{name: status, type: {STATUS}}}]\n  instances:\n    \
         - name: m\n      kind: fsm\n      params:\n        inputs: [{ports}]\n        \
         outputs: [{{name: status, type: {STATUS}}}]\n        states: [{}]\n        \
         initial: s0\n        transitions:\n",
        states.join(", ")
    );
    for row in &table.rows {
        text.push_str(&format!("          - {row}\n"));
    }
    text.push_str("  connections:\n");
    for (name, _) in inputs {
        text.push_str(&format!("    - {{from: {name}, to: m.{name}}}\n"));
    }
    text.push_str("    - {from: m.status, to: status}\n");
    text
}

fn hand_circuit(text: &str) -> Circuit {
    match read(text) {
        Ok(Document::Composite(document)) => check_document(&document)
            .unwrap_or_else(|refusal| panic!("the hand-written fsm is refused: {refusal}\n{text}")),
        other => panic!("the hand-written fsm does not read: {other:?}\n{text}"),
    }
}

/// The one table of a circuit of one atom instance.
fn table_of(circuit: &Circuit) -> &Fsm {
    circuit
        .units()
        .first()
        .and_then(|unit| unit.fsm())
        .expect("an instance with an fsm table")
}

/// Done when: for every scenario of `spec/atoms/<atom>.yaml`, the compiled fsm and the
/// hand-written one have the same table and give the same outputs at every tick, which are
/// the outputs the scenario states; for a `decorator`, the state `i` is the fsm's `s<i>`.
fn agrees_with_hand_written_fsm(atom: &str) {
    let path = format!("atoms/{atom}.yaml");
    let Document::Kind(kind) = spec_document(&path) else {
        panic!("spec/{path} is no kind declaration");
    };
    let compiled = kind_circuits(&kind, &Catalog::atoms())
        .unwrap_or_else(|refusal| panic!("spec/{path}: {refusal}"));
    assert_eq!(compiled.len(), kind.scenarios.len());
    let mut ticks = 0;
    for (circuit, scenario) in compiled.iter().zip(&kind.scenarios) {
        let (table, inputs) = hand_table(atom, scenario);
        let hand = hand_circuit(&hand_document(&table, &inputs));
        assert_eq!(
            table_of(circuit),
            table_of(&hand),
            "{atom} {}: the compiled table is not the hand-written one",
            scenario.name
        );
        let bound = circuit.scenarios().first().expect("one scenario");
        let mut atom_state = circuit.initial_state();
        let mut hand_state = hand.initial_state();
        for (tick, expected) in bound.ticks.iter().enumerate() {
            let (atom_out, atom_next) =
                step(circuit, &atom_state, &expected.inputs).expect("no learned node faults");
            let (hand_out, hand_next) =
                step(&hand, &hand_state, &expected.inputs).expect("no learned node faults");
            let at = format!("{atom} {} tick {tick}", scenario.name);
            assert_eq!(atom_out, hand_out, "{at}: outputs");
            assert_eq!(atom_out, expected.outputs, "{at}: the scenario's outputs");
            if atom == "decorator" {
                assert_eq!(numbered(&hand_next), atom_next, "{at}: state");
            }
            atom_state = atom_next;
            hand_state = hand_next;
            ticks += 1;
        }
    }
    assert!(ticks > 0, "spec/{path} has no tick");
}

/// The fsm state `s<i>` as the number `i`.
fn numbered(state: &State) -> State {
    State::new(
        state
            .values()
            .iter()
            .map(|value| match value {
                Value::Variant(name) => Value::Int(
                    name.as_str()
                        .strip_prefix('s')
                        .and_then(|number| number.parse().ok())
                        .expect("a state s<i>"),
                ),
                other => other.clone(),
            })
            .collect(),
    )
}

#[test]
fn sequence_compiles_to_the_hand_written_fsm() {
    agrees_with_hand_written_fsm("sequence");
}

#[test]
fn fallback_compiles_to_the_hand_written_fsm() {
    agrees_with_hand_written_fsm("fallback");
}

#[test]
fn parallel_compiles_to_the_hand_written_fsm() {
    agrees_with_hand_written_fsm("parallel");
}

#[test]
fn decorator_compiles_to_the_hand_written_fsm() {
    agrees_with_hand_written_fsm("decorator");
}

#[test]
fn condition_compiles_to_the_hand_written_fsm() {
    agrees_with_hand_written_fsm("condition");
}

#[test]
fn action_compiles_to_the_hand_written_fsm() {
    agrees_with_hand_written_fsm("action");
}

/// A composite of the one instance `i` of `kind` with `params`, no port wired.
fn one_instance(kind: &str, params: &str) -> String {
    format!(
        "format: gatter/1\ncomposite:\n  name: c\n  summary: S.\n  inputs: []\n  outputs: []\n  \
         instances: [{{name: i, kind: {kind}, params: {params}}}]\n  connections: []\n"
    )
}

/// The table of the one instance of `kind` with `params`; its inputs are undriven, so `check`
/// refuses the composite after it resolved the instance, and the table is read from a
/// circuit that drives them.
fn compiled(kind: &str, params: &str, inputs: &[String]) -> Fsm {
    let ports: Vec<String> = inputs
        .iter()
        .map(|name| format!("{{name: {name}, type: {STATUS}}}"))
        .collect();
    let mut text = format!(
        "format: gatter/1\ncomposite:\n  name: c\n  summary: S.\n  inputs: [{}]\n  \
         outputs: [{{name: status, type: {STATUS}}}]\n  \
         instances: [{{name: i, kind: {kind}, params: {params}}}]\n  connections:\n",
        ports.join(", ")
    );
    for name in inputs {
        text.push_str(&format!("    - {{from: {name}, to: i.{name}}}\n"));
    }
    text.push_str("    - {from: i.status, to: status}\n");
    let circuit =
        check(&composite(&text)).unwrap_or_else(|refusal| panic!("{kind} {params}: {refusal}"));
    table_of(&circuit).clone()
}

fn binomial(n: usize, k: usize) -> usize {
    (0..k).fold(1, |acc, i| acc * (n - i) / (i + 1))
}

/// The tests (`eq` and `ne`) of every guard of a table.
fn entries(table: &Fsm) -> usize {
    table
        .transitions()
        .iter()
        .filter_map(|transition| transition.when())
        .map(gatter_core::BoundPredicate::tests)
        .sum()
}

/// Rule `parallel`: the table has three transitions and one test per child of each set of
/// k and of n - k + 1, and one per child for `running`; over every n up to the limit of 8
/// and every k, the most is 568 tests in 126 sets, at n = 8 with k = 4 or 5.
#[test]
fn a_parallel_table_is_bounded_by_its_eight_children() {
    let mut most = 0;
    for n in 1..=8 {
        let children: Vec<String> = (1..=n).map(|i| format!("c{i}")).collect();
        for k in 1..=n {
            let params = format!("{{children: [{}], k: {k}}}", children.join(", "));
            let table = compiled("parallel", &params, &children);
            assert_eq!(table.states().len(), 1);
            assert_eq!(table.transitions().len(), 3);
            let expected = binomial(n, k) * k + binomial(n, n - k + 1) * (n - k + 1) + n;
            assert_eq!(entries(&table), expected, "n = {n}, k = {k}");
            most = most.max(expected);
        }
    }
    assert_eq!(most, 568);
    assert_eq!(binomial(8, 4) + binomial(8, 5), 126);
}

/// Rule `decorator`: `retry` n has n states and `timeout` n has n + 1, three transitions each,
/// one test each; at the most n of 1024 that is 3,075 transitions.
#[test]
fn a_decorator_table_is_bounded_by_its_count() {
    let child = ["child".to_owned()];
    for (mode, n, states) in [
        ("retry", 1, 1),
        ("retry", 1024, 1024),
        ("timeout", 1, 2),
        ("timeout", 1024, 1025),
    ] {
        let table = compiled("decorator", &format!("{{mode: {mode}, n: {n}}}"), &child);
        assert_eq!(table.states().len(), states, "{mode} {n}");
        assert_eq!(table.transitions().len(), 3 * states, "{mode} {n}");
        assert_eq!(entries(&table), 3 * states, "{mode} {n}");
    }
    let invert = compiled("decorator", "{mode: invert}", &child);
    assert_eq!((invert.states().len(), invert.transitions().len()), (1, 3));
}

fn refused(kind: &str, params: &str) {
    match check(&composite(&one_instance(kind, params))) {
        Ok(_) => panic!("{kind} {params} is admitted"),
        Err(refusal) => assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (RefusalWord::InvalidParameter, "c/i"),
            "{kind} {params}: {refusal}"
        ),
    }
}

fn admitted(kind: &str, params: &str) {
    if let Err(refusal) = check(&composite(&one_instance(kind, params)))
        && refusal.word == RefusalWord::InvalidParameter
    {
        panic!("{kind} {params}: {refusal}");
    }
}

/// The parameter sort `count` within its `min` and `max`, `names` within its `max`, and
/// `only_for`: a parameter given exactly under the words it names.
#[test]
fn the_parameters_of_the_behaviour_tree_atoms_are_held_to_their_ranges() {
    let eight = "[c1, c2, c3, c4, c5, c6, c7, c8]";
    admitted("sequence", &format!("{{children: {eight}}}"));
    refused(
        "sequence",
        "{children: [c1, c2, c3, c4, c5, c6, c7, c8, c9]}",
    );
    refused("fallback", "{children: []}");
    refused("fallback", "{children: [a, a]}");
    admitted("parallel", &format!("{{children: {eight}, k: 8}}"));
    refused("parallel", "{children: [a], k: 2}");
    refused("parallel", "{children: [a], k: -1}");
    refused("parallel", "{children: [a], k: one}");
    refused("parallel", "{children: [a]}");
    admitted("decorator", "{mode: timeout, n: 1024}");
    admitted("decorator", "{mode: retry, n: 1}");
    refused("decorator", "{mode: timeout, n: 0}");
    refused("decorator", "{mode: retry, n: 1025}");
    refused("decorator", "{mode: timeout}");
    refused("decorator", "{mode: invert, n: 1}");
    refused("decorator", "{n: 2}");
    admitted("decorator", "{mode: invert}");
    refused("condition", "{holds: true}");
    refused("action", "{mode: invert}");
    refused("sequence", "{children: [status]}");
    refused("sequence", "{children: [state]}");
}

/// Every node has latency 0, also a `decorator` that holds a counter: a cycle through one of
/// any mode and no register is a loop, and a register on it admits it.
#[test]
fn a_cycle_through_a_decorator_of_any_mode_is_a_loop() {
    for params in [
        "{mode: invert}",
        "{mode: retry, n: 2}",
        "{mode: timeout, n: 2}",
    ] {
        let looped = format!(
            "format: gatter/1\ncomposite:\n  name: c\n  summary: S.\n  inputs: []\n  \
             outputs: [{{name: status, type: {STATUS}}}]\n  instances:\n    \
             - {{name: d, kind: decorator, params: {params}}}\n  connections:\n    \
             - {{from: d.status, to: d.child}}\n    - {{from: d.status, to: status}}\n"
        );
        match check(&composite(&looped)) {
            Ok(_) => panic!("a cycle through a decorator {params} is admitted"),
            Err(refusal) => assert_eq!(
                (refusal.word, refusal.at.as_str()),
                (RefusalWord::CombinationalLoop, "c/d.child"),
                "{refusal}"
            ),
        }
        let broken = format!(
            "format: gatter/1\ncomposite:\n  name: c\n  summary: S.\n  inputs: []\n  \
             outputs: [{{name: status, type: {STATUS}}}]\n  instances:\n    \
             - {{name: d, kind: decorator, params: {params}}}\n    \
             - {{name: r, kind: register, params: {{t: {STATUS}, init: running}}}}\n  \
             connections:\n    - {{from: d.status, to: r.d}}\n    \
             - {{from: r.q, to: d.child}}\n    - {{from: d.status, to: status}}\n"
        );
        if let Err(refusal) = check(&composite(&broken)) {
            panic!("a register on the cycle through a decorator {params}: {refusal}");
        }
    }
}

/// A kind declaration whose parameter keys do not fit their sort: the reader refuses it as
/// `MalformedDocument` at the key at fault.
#[test]
fn count_min_max_and_only_for_are_read_against_their_sort() {
    let kind = |parameters: &str| {
        format!(
            "format: gatter/1\nkind:\n  name: k\n  summary: S.\n  parameters:\n{parameters}  \
             inputs: []\n  outputs: []\n  contract: {{latency: 0}}\n  absent: value\n  \
             scenarios: []\n"
        )
    };
    let malformed = |parameters: &str, at: &str| match read(&kind(parameters)) {
        Ok(document) => panic!("the reader admits {parameters}: {document:?}"),
        Err(refusal) => assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (RefusalWord::MalformedDocument, at),
            "{refusal}"
        ),
    };
    let word = "    - {name: mode, sort: word, words: [a, b]}\n";
    malformed(
        "    - {name: n, sort: count, max: 3}\n",
        "kind.parameters[0].min",
    );
    malformed(
        "    - {name: n, sort: count, min: 1}\n",
        "kind.parameters[0].max",
    );
    malformed(
        "    - {name: n, sort: count, min: 4, max: 3}\n",
        "kind.parameters[0].max",
    );
    malformed(
        "    - {name: t, sort: type, min: 1}\n",
        "kind.parameters[0].min",
    );
    malformed(
        "    - {name: t, sort: word, words: [a], max: 1}\n",
        "kind.parameters[0].max",
    );
    malformed(
        "    - {name: c, sort: names, min: 3, max: 2}\n",
        "kind.parameters[0].max",
    );
    malformed(
        &format!(
            "{word}    - {{name: n, sort: count, min: 1, max: 2, only_for: {{param: n, words: [a]}}}}\n"
        ),
        "kind.parameters[1].only_for",
    );
    malformed(
        &format!(
            "{word}    - {{name: n, sort: count, min: 1, max: 2, only_for: {{param: x, words: [a]}}}}\n"
        ),
        "kind.parameters[1].only_for",
    );
    malformed(
        &format!(
            "{word}    - {{name: n, sort: count, min: 1, max: 2, only_for: {{param: mode, words: [c]}}}}\n"
        ),
        "kind.parameters[1].only_for",
    );
    malformed(
        &format!(
            "{word}    - {{name: n, sort: count, min: 1, max: 2, only_for: {{param: mode, words: []}}}}\n"
        ),
        "kind.parameters[1].only_for",
    );
    let admitted = format!(
        "{word}    - {{name: n, sort: count, min: 1, max: 2, only_for: {{param: mode, words: [b]}}}}\n    \
         - {{name: c, sort: names, min: 2, max: 8}}\n"
    );
    if let Err(refusal) = read(&kind(&admitted)) {
        panic!("{refusal}");
    }
}

/// A kind declaration with the parameters `parameters`, read: the reader's refusal word and
/// key, or `None` when it admits the declaration.
fn kind_refusal(parameters: &str) -> Option<(RefusalWord, String)> {
    let text = format!(
        "format: gatter/1\nkind:\n  name: k\n  summary: S.\n  parameters:\n{parameters}  \
         inputs: []\n  outputs: []\n  contract: {{latency: 0}}\n  absent: value\n  \
         scenarios: []\n"
    );
    read(&text).err().map(|refusal| (refusal.word, refusal.at))
}

fn malformed_at(at: &str) -> Option<(RefusalWord, String)> {
    Some((RefusalWord::MalformedDocument, at.to_owned()))
}

/// `min` of a `names` parameter is at least 1, since an empty `names` list is
/// `InvalidParameter`: a lower `min` is `MalformedDocument` at that `min`, before its `max` is
/// read.
#[test]
fn a_names_parameter_with_min_below_one_is_malformed_at_its_min() {
    for min in ["0", "-1", "-9223372036854775808"] {
        for max in ["", ", max: 0", ", max: 8"] {
            assert_eq!(
                kind_refusal(&format!(
                    "    - {{name: c, sort: names, min: {min}{max}}}\n"
                )),
                malformed_at("kind.parameters[0].min"),
                "min {min}{max}"
            );
        }
    }
    assert_eq!(
        kind_refusal("    - {name: c, sort: names, min: 1, max: 1}\n"),
        None
    );
    assert_eq!(kind_refusal("    - {name: c, sort: names}\n"), None);
}

/// `only_for` names a parameter with no `only_for` of its own: a chain, in either order of
/// declaration, and a cycle of two are `MalformedDocument` at the `only_for` that names a
/// decided parameter.
#[test]
fn an_only_for_that_names_a_decided_parameter_is_malformed_at_that_only_for() {
    let mode = "    - {name: mode, sort: word, words: [a, b]}\n";
    let sub = "    - {name: sub, sort: word, words: [x, y], only_for: {param: mode, words: [a]}}\n";
    let n = "    - {name: n, sort: count, min: 1, max: 2, only_for: {param: sub, words: [x]}}\n";
    assert_eq!(
        kind_refusal(&format!("{mode}{sub}{n}")),
        malformed_at("kind.parameters[2].only_for")
    );
    assert_eq!(
        kind_refusal(&format!("{n}{sub}{mode}")),
        malformed_at("kind.parameters[0].only_for")
    );
    let cycle = "    - {name: p, sort: word, words: [a], only_for: {param: q, words: [b]}}\n    \
                 - {name: q, sort: word, words: [b], only_for: {param: p, words: [a]}}\n";
    assert_eq!(
        kind_refusal(cycle),
        malformed_at("kind.parameters[0].only_for")
    );
    let two_decided_by_one = format!(
        "{mode}{sub}    - {{name: n, sort: count, min: 1, max: 2, only_for: {{param: mode, words: [b]}}}}\n"
    );
    assert_eq!(kind_refusal(&two_decided_by_one), None);
}
