//! `check` is linear in the size of a circuit. Its work is counted in graph steps
//! ([`check_counted`]), not timed, so the bound holds on a loaded host: the steps stay under a
//! constant per gate, and doubling a circuit at most doubles them. A chain declared against
//! its signal flow is the worst order for a search that places one ready instance at a time.
//! The fsm tables a circuit holds grow with the distinct (kind, parameters) of its atoms, not
//! with its instances: they are counted in transitions held, not timed.

use gatter_core::{
    Catalog, Document, RefusalWord, Value, check, check_counted, check_document, read, step,
};

use crate::support::composite;

const STATUS: &str = "{enum: [success, failure, running]}";

/// A composite `name` with the input `c` and the output `o`, holding one instance per entry of
/// `kinds` (`(kind, params)`), each named `i<index>` and reading `c` on `port`; `o` reads the
/// output `out` of the first.
fn fan(name: &str, kinds: &[(&str, &str)], (port, out): (&str, &str)) -> String {
    let mut text = format!(
        "  name: {name}\n  summary: A fan.\n  inputs: [{{name: c, type: {STATUS}}}]\n  \
         outputs: [{{name: o, type: {STATUS}}}]\n  instances:\n"
    );
    for (index, (kind, params)) in kinds.iter().enumerate() {
        text += &format!("    - {{name: i{index}, kind: {kind}, params: {params}}}\n");
    }
    text += &format!("  connections:\n    - {{from: i0.{out}, to: o}}\n");
    for index in 0..kinds.len() {
        text += &format!("    - {{from: c, to: i{index}.{port}}}\n");
    }
    text
}

/// The transitions held by the circuit of a top composite of `kinds`, all reading `c` on
/// `child` and giving `status`, and its number of units.
fn held(kinds: &[(&str, &str)]) -> (usize, usize) {
    let text = format!(
        "format: gatter/1\ncomposite:\n{}",
        fan("top", kinds, ("child", "status"))
    );
    let circuit = check(&composite(&text)).unwrap_or_else(|refusal| panic!("{refusal}"));
    (circuit.held_transitions(), circuit.units().len())
}

/// 1,024 `decorator`s of mode `timeout` and `n` 1024 hold the transitions of one table, and
/// so do 1,024 of them placed through 256 instances of an entry of four; two distinct
/// parameter sets hold two tables, and an `fsm` given the same parameters twice holds one.
#[test]
fn identical_atoms_hold_one_compiled_table() {
    let timeout = ("decorator", "{mode: timeout, n: 1024}");
    let retry = ("decorator", "{mode: retry, n: 1024}");
    let (one, units) = held(&[timeout]);
    assert_eq!(units, 1);
    assert!(one > 3_000, "a timeout 1024 holds {one} transitions");
    assert_eq!(held(&vec![timeout; 1024]), (one, 1024));

    let (one_retry, _) = held(&[retry]);
    let mut mixed = vec![timeout; 512];
    mixed.extend(vec![retry; 512]);
    assert_eq!(held(&mixed), (one + one_retry, 1024));

    let entry: String = fan("four", &[timeout; 4], ("child", "status"))
        .lines()
        .map(|line| format!("  {line}\n"))
        .collect();
    let nested = format!(
        "format: gatter/1\ncomposites:\n  - {}composite:\n{}",
        entry.trim_start(),
        fan("top", &vec![("four", "{}"); 256], ("c", "o"))
    );
    let document = match read(&nested) {
        Ok(Document::Composite(document)) => document,
        other => panic!("{other:?}"),
    };
    let circuit = check_document(&document).unwrap_or_else(|refusal| panic!("{refusal}"));
    assert_eq!(
        (circuit.held_transitions(), circuit.units().len()),
        (one, 1024)
    );

    let fsm = "{inputs: [{name: child, type: {enum: [success, failure, running]}}], \
               outputs: [{name: status, type: {enum: [success, failure, running]}}], \
               states: [a, b], initial: a, transitions: [\
               {from: a, when: {eq: [child, success]}, to: b, out: {status: success}}, \
               {from: a, to: a, out: {status: running}}, \
               {from: b, to: b, out: {status: failure}}]}";
    assert_eq!(held(&vec![("fsm", fsm); 64]), (3, 64));
}

/// The most graph steps `check` may take per gate of a chain.
const STEPS_PER_GATE: u64 = 64;

/// A chain of `count` inverters from `x` to `y`, its instances and connections declared from
/// the last gate to the first.
fn reversed_chain(count: usize) -> String {
    let mut text = String::from(
        "format: gatter/1\ncomposite:\n  name: c\n  summary: A chain, declared backwards.\n  \
         inputs: [{name: x, type: bool}]\n  outputs: [{name: y, type: bool}]\n  instances:\n",
    );
    for index in (0..count).rev() {
        text += &format!("    - {{name: g{index}, kind: not, params: {{t: bool}}}}\n");
    }
    text += &format!("  connections:\n    - {{from: g{}.z, to: y}}\n", count - 1);
    for index in (1..count).rev() {
        text += &format!("    - {{from: g{}.z, to: g{index}.a}}\n", index - 1);
    }
    text += "    - {from: x, to: g0.a}\n";
    text
}

/// The steps `check` takes over the composite of `text`, and whether it admitted it.
fn steps(text: &str) -> (u64, bool) {
    let (result, steps) = check_counted(&Catalog::atoms(), &composite(text));
    (steps, result.is_ok())
}

/// Linear work: under `STEPS_PER_GATE` per gate, and twice the gates at most twice the steps
/// (work of the form a·n + b with b >= 0; a quadratic term breaks it).
fn assert_linear(small: (u64, u64), large: (u64, u64)) {
    let ((gates, work), (more_gates, more_work)) = (small, large);
    assert_eq!(more_gates, 2 * gates);
    assert!(
        more_work <= STEPS_PER_GATE * more_gates,
        "{more_work} steps for {more_gates} gates"
    );
    assert!(
        more_work <= 2 * work,
        "{work} steps for {gates} gates, {more_work} for {more_gates}"
    );
}

#[test]
fn checking_gates_declared_against_the_signal_is_linear() {
    let (small, admitted) = steps(&reversed_chain(200));
    assert!(admitted);
    let (large, admitted) = steps(&reversed_chain(400));
    assert!(admitted);
    assert_linear((200, small), (400, large));
    let (result, _) = check_counted(&Catalog::atoms(), &composite(&reversed_chain(400)));
    let circuit = result.expect("a chain is admitted");
    let order: Vec<&str> = circuit
        .instances()
        .iter()
        .map(|instance| instance.path.as_str())
        .collect();
    assert_eq!(
        order.first().copied(),
        Some("g399"),
        "declaration order is kept"
    );
    let (outputs, _) =
        step(&circuit, &circuit.initial_state(), &[Value::True]).expect("no learned node faults");
    assert_eq!(
        outputs,
        [Value::True],
        "an even chain passes its input, so g0 ran first"
    );
}

#[test]
fn a_loop_closing_a_long_chain_names_the_first_declared_gate_on_it() {
    let looped = |count: usize| {
        reversed_chain(count).replace(
            "{from: x, to: g0.a}",
            &format!("{{from: g{}.z, to: g0.a}}", count - 1),
        )
    };
    let (small, _) = steps(&looped(200));
    let (large, _) = steps(&looped(400));
    assert_linear((200, small), (400, large));
    let (result, _) = check_counted(&Catalog::atoms(), &composite(&looped(400)));
    let refusal = result.expect_err("the chain is closed into a loop");
    assert_eq!(
        (refusal.word, refusal.at.as_str()),
        (RefusalWord::CombinationalLoop, "c/g399.a"),
        "{refusal}"
    );
}

/// `depth` composites, each holding one instance of the one before it, the first one inverter;
/// the top composite holds one instance of the last.
fn nested_chain(depth: usize) -> String {
    let mut text = String::from("format: gatter/1\ncomposites:\n");
    for level in 0..depth {
        let inner = if level == 0 {
            "{name: g, kind: not, params: {t: bool}}".to_owned()
        } else {
            format!("{{name: g, kind: n{}}}", level - 1)
        };
        let input = if level == 0 { "a" } else { "x" };
        let output = if level == 0 { "z" } else { "y" };
        text += &format!(
            "  - name: n{level}\n    summary: Level {level}.\n    \
             inputs: [{{name: x, type: bool}}]\n    outputs: [{{name: y, type: bool}}]\n    \
             instances: [{inner}]\n    \
             connections: [{{from: x, to: g.{input}}}, {{from: g.{output}, to: y}}]\n"
        );
    }
    text += &format!(
        "composite:\n  name: top\n  summary: The deepest level.\n  \
         inputs: [{{name: x, type: bool}}]\n  outputs: [{{name: y, type: bool}}]\n  \
         instances: [{{name: g, kind: n{}}}]\n  \
         connections: [{{from: x, to: g.x}}, {{from: g.y, to: y}}]\n",
        depth - 1
    );
    text
}

fn nested_steps(depth: usize) -> u64 {
    let Ok(gatter_core::Document::Composite(document)) = read(&nested_chain(depth)) else {
        panic!("the nested chain is read");
    };
    let catalog = Catalog::atoms().with_composites(&document.composites);
    let (result, steps) = check_counted(&catalog, &document.composite);
    let circuit = result.unwrap_or_else(|refusal| panic!("{refusal}"));
    assert_eq!(circuit.units().len(), 1);
    let (outputs, _) =
        step(&circuit, &circuit.initial_state(), &[Value::True]).expect("no learned node faults");
    assert_eq!(outputs, [Value::False], "one inverter, {depth} levels down");
    steps
}

/// Each composite is checked once, whatever its depth: the work of nesting is linear in the
/// number of levels.
#[test]
fn checking_composites_nested_deep_is_linear() {
    let small = nested_steps(100);
    let large = nested_steps(200);
    assert_linear((100, small), (200, large));
}

/// `count` exposed inputs folded by a chain of `and` gates into one output: each input joins
/// the chain one gate further down. Flat, no nesting.
fn folded(count: usize) -> String {
    let mut text = String::from(
        "format: gatter/1\ncomposite:\n  name: c\n  summary: A wide fold.\n  inputs:\n",
    );
    for index in 0..count {
        text += &format!("    - {{name: x{index}, type: bool}}\n");
    }
    text += "  outputs: [{name: y, type: bool}]\n  instances:\n";
    for index in 1..count {
        text += &format!("    - {{name: g{index}, kind: and, params: {{t: bool}}}}\n");
    }
    text += "  connections:\n    - {from: x0, to: g1.a}\n";
    for index in 1..count {
        text += &format!("    - {{from: x{index}, to: g{index}.b}}\n");
        if index > 1 {
            text += &format!("    - {{from: g{}.z, to: g{index}.a}}\n", index - 1);
        }
    }
    text += &format!("    - {{from: g{}.z, to: y}}\n", count - 1);
    text
}

/// `check` of a flat composite is linear in its size (the module's claim): twice the inputs
/// and gates, at most twice the steps. The per-input search of the pairs an instance of the
/// composite would connect (rule `loop`) walks the rest of the chain from every input, so
/// the work grows with the square of the inputs.
///
/// `folded(n)` has n - 1 gates, so twice the gates is `folded(201)` against `folded(401)`:
/// with n inputs the work of a linear `check` is a·(n - 1) + b, which is a·n + b - a in the
/// inputs, and twice n then gives a little more than twice the steps although no term grows
/// faster than the gates.
#[test]
fn checking_a_wide_fold_of_inputs_is_linear() {
    let (small, admitted) = steps(&folded(201));
    assert!(admitted);
    let (large, admitted) = steps(&folded(401));
    assert!(admitted);
    assert_linear((200, small), (400, large));
}

/// The fold of `folded(count)` as an entry, `fold`, which the top instantiates once with every
/// input wired through: the pairs an instance of `fold` connects (rule `loop`) are computed for
/// it, once.
fn folded_entry(count: usize) -> String {
    let entry = folded(count)
        .replace("format: gatter/1\ncomposite:\n", "")
        .replace("  name: c\n", "  - name: fold\n")
        .lines()
        .map(|line| {
            if line.starts_with("  - name: fold") {
                line.to_owned()
            } else {
                format!("  {line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let mut text = format!("format: gatter/1\ncomposites:\n{entry}\n");
    text += "composite:\n  name: top\n  summary: One fold.\n  inputs:\n";
    for index in 0..count {
        text += &format!("    - {{name: x{index}, type: bool}}\n");
    }
    text += "  outputs: [{name: y, type: bool}]\n  instances: [{name: f, kind: fold}]\n";
    text += "  connections:\n";
    for index in 0..count {
        text += &format!("    - {{from: x{index}, to: f.x{index}}}\n");
    }
    text += "    - {from: f.y, to: y}\n";
    text
}

/// The steps `check` takes over `folded_entry(count)`.
fn entry_steps(count: usize) -> u64 {
    let Ok(gatter_core::Document::Composite(document)) = read(&folded_entry(count)) else {
        panic!("the fold of {count} inputs as an entry is read");
    };
    let catalog = Catalog::atoms().with_composites(&document.composites);
    let (result, steps) = check_counted(&catalog, &document.composite);
    result.unwrap_or_else(|refusal| panic!("{refusal}"));
    steps
}

/// Rule `loop`: the pairs of an entry are found in one pass over its graph, so checking a
/// wide fold held as an entry is linear in its size: its gates and the top's connections into
/// the instance, one per input, so two per gate.
#[test]
fn checking_a_wide_fold_held_as_an_entry_is_linear() {
    let small = entry_steps(201);
    let large = entry_steps(401);
    assert_linear((400, small), (800, large));
}

/// `k` + 1 entries: `d0` holds one inverter, each `d<i>` two instances of `d<i-1>` in a row,
/// and the top holds one `d<k>`. The document grows by one entry per level; the circuit it
/// flattens to holds 2^k inverters in a row.
fn doubling(k: usize) -> String {
    let mut text = String::from(
        "format: gatter/1\ncomposites:\n  - name: d0\n    summary: One inverter.\n    \
         inputs: [{name: x, type: bool}]\n    outputs: [{name: y, type: bool}]\n    \
         instances: [{name: n, kind: not, params: {t: bool}}]\n    \
         connections: [{from: x, to: n.a}, {from: n.z, to: y}]\n",
    );
    for level in 1..=k {
        let below = level - 1;
        text += &format!(
            "  - name: d{level}\n    summary: Two of the level below.\n    \
             inputs: [{{name: x, type: bool}}]\n    outputs: [{{name: y, type: bool}}]\n    \
             instances: [{{name: a, kind: d{below}}}, {{name: b, kind: d{below}}}]\n    \
             connections: [{{from: x, to: a.x}}, {{from: a.y, to: b.x}}, {{from: b.y, to: y}}]\n"
        );
    }
    text += &format!(
        "composite:\n  name: top\n  summary: The top level.\n  \
         inputs: [{{name: x, type: bool}}]\n  outputs: [{{name: y, type: bool}}]\n  \
         instances: [{{name: g, kind: d{k}}}]\n  \
         connections: [{{from: x, to: g.x}}, {{from: g.y, to: y}}]\n"
    );
    text
}

/// The steps `check` takes over `doubling(k)` and the circuit it admits.
fn doubling_check(k: usize) -> (u64, gatter_core::Circuit) {
    let Ok(gatter_core::Document::Composite(document)) = read(&doubling(k)) else {
        panic!("the doubling document of k = {k} is read");
    };
    let catalog = Catalog::atoms().with_composites(&document.composites);
    let (result, steps) = check_counted(&catalog, &document.composite);
    (steps, result.unwrap_or_else(|refusal| panic!("{refusal}")))
}

/// The flattened size is 2^k for a document of k + 1 entries: `check` places every atom, and a
/// tick of `step` (so every tick of `run` and of `explore`) evaluates every one of them. Each
/// level added doubles the work of `check`.
#[test]
fn a_document_that_doubles_per_level_flattens_to_two_to_the_k_atoms() {
    let mut previous = 0;
    for k in [6_usize, 7, 8, 9, 10] {
        let (steps, circuit) = doubling_check(k);
        assert_eq!(circuit.units().len(), 1 << k, "k = {k}");
        let deepest = format!("g/{}n", "b/".repeat(k));
        assert_eq!(
            circuit.units().last().map(|unit| unit.path.as_str()),
            Some(deepest.as_str())
        );
        let (outputs, _) = step(&circuit, &circuit.initial_state(), &[Value::True])
            .expect("no learned node faults");
        assert_eq!(outputs, [Value::True], "2^{k} inverters in a row pass x");
        if previous > 0 {
            assert!(
                steps * 10 > previous * 18,
                "k = {k}: {steps} steps, k - 1: {previous}; each level about doubles the work"
            );
        }
        previous = steps;
    }
}

/// The steps `check` takes over `doubling(k)` and its refusal.
fn doubling_refusal(k: usize) -> (u64, gatter_core::Refusal) {
    let Ok(gatter_core::Document::Composite(document)) = read(&doubling(k)) else {
        panic!("the doubling document of k = {k} is read");
    };
    let catalog = Catalog::atoms().with_composites(&document.composites);
    let (result, steps) = check_counted(&catalog, &document.composite);
    match result {
        Ok(_) => panic!("check admits 2^{k} atoms"),
        Err(refusal) => (steps, refusal),
    }
}

/// The work of `check` over a document that doubles per level, in two parts (rule `flatten`).
/// (a) Past `flatten_limit` (k >= 17, 2^k > 65,536 atoms) the document is refused as
/// `CircuitTooLarge` at the first entry that passes it, `d17`, with work linear in the text of
/// the document: under one step per byte, and twice the text at most twice the steps, up to
/// k = 68, whose circuit would hold 2^68 atoms. (b) Under the limit the circuit is flattened, so
/// the work is linear in its atom count: under `STEPS_PER_GATE` per atom, and twice the atoms
/// at most twice the steps.
#[test]
fn checking_a_document_that_doubles_per_level_is_linear_in_the_document() {
    let mut previous: Option<(usize, u64)> = None;
    for k in [17_usize, 34, 68] {
        let text = doubling(k).len();
        let (steps, refusal) = doubling_refusal(k);
        assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (RefusalWord::CircuitTooLarge, "d17"),
            "k = {k}: {refusal}"
        );
        assert!(
            steps <= u64::try_from(text).expect("a length"),
            "k = {k}: {steps} steps for {text} bytes"
        );
        if let Some((smaller, work)) = previous {
            assert!(text >= smaller, "k = {k}: the text grows");
            assert!(
                u128::from(steps) * (smaller as u128) <= 2 * u128::from(work) * (text as u128),
                "{work} steps for {smaller} bytes, {steps} for {text}"
            );
        }
        previous = Some((text, steps));
    }
    let mut work = Vec::new();
    for k in [10_usize, 11, 12] {
        let (steps, circuit) = doubling_check(k);
        assert_eq!(circuit.units().len(), 1 << k, "k = {k}");
        work.push(((1_u64 << k), steps));
    }
    for pair in work.windows(2) {
        if let [small, large] = pair {
            assert_linear(*small, *large);
        }
    }
}
