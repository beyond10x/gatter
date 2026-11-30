//! `check` is linear in the size of a circuit: a chain declared against its signal flow, the
//! worst order for a search that places one ready instance at a time, checks fast.

use std::time::{Duration, Instant};

use gatter_core::{RefusalWord, Value, check, step};

use crate::support::composite;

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

#[test]
fn checking_400_gates_declared_against_the_signal_takes_under_half_a_second() {
    let chain = composite(&reversed_chain(400));
    let start = Instant::now();
    let circuit = check(&chain).expect("a chain is admitted");
    let elapsed = start.elapsed();
    assert!(
        elapsed < Duration::from_millis(500),
        "check of 400 gates took {elapsed:?}"
    );
    let order: Vec<&str> = circuit
        .instances()
        .iter()
        .map(|unit| unit.name.as_str())
        .collect();
    assert_eq!(
        order.first().copied(),
        Some("g399"),
        "declaration order is kept"
    );
    let (outputs, _) = step(&circuit, &circuit.initial_state(), &[Value::True]);
    assert_eq!(
        outputs,
        [Value::True],
        "an even chain passes its input, so g0 ran first"
    );
}

#[test]
fn a_loop_closing_a_long_chain_names_the_first_declared_gate_on_it() {
    let looped = reversed_chain(400).replace("{from: x, to: g0.a}", "{from: g399.z, to: g0.a}");
    let start = Instant::now();
    let refusal = check(&composite(&looped)).expect_err("the chain is closed into a loop");
    assert!(start.elapsed() < Duration::from_millis(500));
    assert_eq!(
        (refusal.word, refusal.at.as_str()),
        (RefusalWord::CombinationalLoop, "c/g399.a"),
        "{refusal}"
    );
}
