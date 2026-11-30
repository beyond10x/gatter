//! Opaque kinds and oracles beyond the files of `spec/`: the reader holds a declaration to rule
//! `opaque`, the binding of the scenarios holds every answer to rule `oracle`, `step` takes the
//! answer of each opaque instance after the exposed inputs, and rule `account` is rule 1.

use gatter_core::{
    Name, RefusalWord, State, Value, check, check_document, read, run_scenarios, step,
};

use crate::support::{composite, spec_text};

/// `read` refuses `text` as `MalformedDocument` at `at`.
fn refused_by_reader(text: &str, at: &str) {
    match read(text) {
        Ok(_) => panic!("the reader admits the document; expected a refusal at {at}"),
        Err(refusal) => assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (RefusalWord::MalformedDocument, at),
            "{refusal}"
        ),
    }
}

/// `spec/atoms/llm_node.yaml` with `from` replaced by `to`, which must occur once.
fn llm_node_with(from: &str, to: &str) -> String {
    let text = spec_text("atoms/llm_node.yaml");
    assert_eq!(text.matches(from).count(), 1, "`{from}` occurs once");
    text.replace(from, to)
}

const LAST_OUTCOME: &str = "      - {name: error, out: {outcome: error}}\n";

#[test]
fn an_opaque_kind_declares_at_least_one_outcome() {
    let text = spec_text("atoms/llm_node.yaml");
    let start = text.find("    outcomes:\n").expect("the outcomes");
    let end = text.find("  scenarios:\n").expect("the scenarios");
    let mut emptied = text.clone();
    emptied.replace_range(start..end, "    outcomes: []\n");
    refused_by_reader(&emptied, "kind.opaque.outcomes");
}

#[test]
fn an_outcome_name_is_never_absent_and_never_twice() {
    for name in ["absent", "answer"] {
        refused_by_reader(
            &llm_node_with(
                LAST_OUTCOME,
                &format!("      - {{name: {name}, out: {{outcome: error}}}}\n"),
            ),
            "kind.opaque.outcomes[3].name",
        );
    }
}

#[test]
fn an_outcome_gives_every_output_one_present_value_of_its_type() {
    for out in [
        "{}",
        "{outcome: absent}",
        "{outcome: maybe}",
        "{outcome: error, other: error}",
    ] {
        refused_by_reader(
            &llm_node_with(
                LAST_OUTCOME,
                &format!("      - {{name: error, out: {out}}}\n"),
            ),
            "kind.opaque.outcomes[3].out",
        );
    }
}

#[test]
fn an_opaque_kind_has_no_parameters_absent_value_latency_zero_and_no_state() {
    refused_by_reader(
        &llm_node_with(
            "  inputs:\n",
            "  parameters: [{name: t, sort: type}]\n  inputs:\n",
        ),
        "kind.parameters",
    );
    refused_by_reader(
        &llm_node_with("  absent: value\n", "  absent: strict\n"),
        "kind.absent",
    );
    refused_by_reader(
        &llm_node_with("    latency: 0\n", "    latency: 1\n"),
        "kind.contract.latency",
    );
    refused_by_reader(
        &llm_node_with("    latency: 0\n", "    latency: 0\n    state: bool\n"),
        "kind.contract.state",
    );
}

#[test]
fn a_kind_tick_gives_an_answer_exactly_when_the_kind_is_opaque() {
    refused_by_reader(
        &llm_node_with(
            "{in: {account: api_key}, oracle: answer, out: {outcome: answer}}",
            "{in: {account: api_key}, out: {outcome: answer}}",
        ),
        "kind.scenarios[0].ticks[0].oracle",
    );
    refused_by_reader(
        &llm_node_with(
            "{in: {account: api_key}, oracle: answer, out: {outcome: answer}}",
            "{in: {account: api_key}, oracle: maybe, out: {outcome: answer}}",
        ),
        "kind.scenarios[0].ticks[0].oracle",
    );
    let not = spec_text("atoms/not.yaml");
    let first = not.find("out:").expect("a tick");
    let mut answered = not.clone();
    answered.insert_str(first, "oracle: absent, ");
    refused_by_reader(&answered, "kind.scenarios[0].ticks[0].oracle");
}

/// One model call on the account `account`, its outcome exposed, and a scenario tick of `tick`.
fn ask(tick: &str) -> String {
    format!(
        "\
format: gatter/1
composite:
  name: ask
  summary: One model call.
  inputs:
    - {{name: account, type: {{enum: [api_key, keyless]}}}}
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

fn refused_by_check(text: &str, at: &str) -> String {
    let document = match read(text) {
        Ok(gatter_core::Document::Composite(document)) => document,
        other => panic!("not a composite document: {other:?}"),
    };
    match check_document(&document) {
        Ok(_) => panic!("check admits the document; expected a refusal at {at}"),
        Err(refusal) => {
            assert_eq!(
                (refusal.word, refusal.at.as_str()),
                (RefusalWord::MalformedDocument, at),
                "{refusal}"
            );
            refusal.detail
        }
    }
}

#[test]
fn every_tick_names_the_answer_of_every_opaque_instance() {
    let at = "composite.scenarios[0].ticks[0].oracle";
    let detail = refused_by_check(&ask("{in: {account: api_key}, out: {outcome: answer}}"), at);
    assert!(detail.contains("`llm`"), "{detail}");
    refused_by_check(
        &ask(
            "{in: {account: api_key}, oracle: {llm: answer, other: answer}, out: {outcome: answer}}",
        ),
        &format!("{at}.other"),
    );
    refused_by_check(
        &ask("{in: {account: api_key}, oracle: {llm: maybe}, out: {outcome: answer}}"),
        &format!("{at}.llm"),
    );
    let admitted =
        ask("{in: {account: api_key}, oracle: {llm: tool_call}, out: {outcome: tool_call}}");
    let circuit = check(&composite(&admitted)).expect("admitted");
    run_scenarios(&circuit).expect("the answer is the output");
}

#[test]
fn a_tick_without_an_opaque_instance_gives_no_answer() {
    let text = "\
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
        - {in: {x: true}, oracle: {}, out: {y: false}}
";
    refused_by_check(text, "composite.scenarios[0].ticks[0].oracle");
}

#[test]
fn an_answer_inside_a_nested_composite_is_keyed_by_its_path() {
    let text = "\
format: gatter/1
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
        - {in: {account: keyless}, oracle: {t/llm: refusal}, out: {outcome: refusal}}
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
";
    let document = match read(text) {
        Ok(gatter_core::Document::Composite(document)) => document,
        other => panic!("not a composite document: {other:?}"),
    };
    let circuit = check_document(&document).unwrap_or_else(|refusal| panic!("{refusal}"));
    let oracles: Vec<&str> = circuit.oracles().map(|unit| unit.path.as_str()).collect();
    assert_eq!(oracles, ["t/llm"]);
    run_scenarios(&circuit).expect("the nested answer is the output");
}

fn variant(text: &str) -> Value {
    Value::Variant(Name::new(text).expect("a name"))
}

/// `step` takes the answers after the exposed inputs; the instance reads none of its inputs,
/// `absent` makes every output absent, and a missing answer is `absent`.
#[test]
fn step_gives_the_outcome_the_answer_names_and_reads_no_input() {
    let circuit = check(&composite(&ask(
        "{in: {account: api_key}, oracle: {llm: answer}, out: {outcome: answer}}",
    )))
    .expect("admitted");
    let state = State::new(Vec::new());
    for account in [variant("api_key"), variant("keyless"), Value::Absent] {
        for outcome in ["answer", "tool_call", "refusal", "error"] {
            let (outputs, _) = step(&circuit, &state, &[account.clone(), variant(outcome)])
                .expect("no learned node faults");
            assert_eq!(outputs, [variant(outcome)]);
        }
        let (outputs, _) = step(&circuit, &state, &[account.clone(), Value::Absent])
            .expect("no learned node faults");
        assert_eq!(outputs, [Value::Absent]);
        let (outputs, _) =
            step(&circuit, &state, std::slice::from_ref(&account)).expect("no learned node faults");
        assert_eq!(outputs, [Value::Absent]);
    }
}

/// Rule `account`: a source whose enum has `subscription` is no subtype of `llm_node.account`;
/// the same source into a `harness_node` is admitted.
#[test]
fn a_subscription_reaches_a_harness_node_but_never_an_llm_node() {
    let leak = spec_text("refusals/llm-node-subscription.yaml");
    let refusal = check(&composite(&leak)).expect_err("refused");
    assert_eq!(
        (refusal.word, refusal.at.as_str()),
        (RefusalWord::TypeMismatch, "leak/llm.account")
    );
    let harness = "\
format: gatter/1
composite:
  name: run
  summary: A harness on any account.
  inputs:
    - {name: account, type: {enum: [api_key, keyless, subscription]}}
    - {name: route, type: {enum: [pass_through, translate]}}
  outputs:
    - {name: outcome, type: {enum: [completed, budget, killed, error, steer-halt]}}
  instances:
    - {name: h, kind: harness_node}
  connections:
    - {from: account, to: h.account}
    - {from: route, to: h.route}
    - {from: h.outcome, to: outcome}
";
    check(&composite(harness)).expect("a harness takes a subscription");
}

/// Rule `opaque`: an opaque kind is of latency 0, so a cycle through it with no register is a
/// combinational loop.
#[test]
fn a_cycle_through_an_opaque_instance_is_a_combinational_loop() {
    let text = "\
format: gatter/1
composite:
  name: spin
  summary: A model call fed by its own outcome.
  inputs: []
  outputs:
    - {name: outcome, type: {enum: [answer, tool_call, refusal, error]}}
  instances:
    - {name: llm, kind: llm_node}
    - name: back
      kind: map
      params:
        from: {enum: [answer, tool_call, refusal, error]}
        to: {enum: [api_key, keyless]}
        table:
          - {in: answer, out: api_key}
          - {in: tool_call, out: api_key}
          - {in: refusal, out: keyless}
          - {in: error, out: keyless}
  connections:
    - {from: llm.outcome, to: back.a}
    - {from: back.z, to: llm.account}
    - {from: llm.outcome, to: outcome}
";
    let refusal = check(&composite(text)).expect_err("refused");
    assert_eq!(refusal.word, RefusalWord::CombinationalLoop, "{refusal}");
}

/// The `combinations` of an `explore` result are there exactly when the composite has an
/// opaque instance (`spec/meta/documents.yaml`, shape `explore-expect`).
#[test]
fn an_explore_result_states_combinations_exactly_with_an_oracle() {
    let with = ask("{in: {account: api_key}, oracle: {llm: answer}, out: {outcome: answer}}");
    let expect = "explore:\n  bound: 1\n  expect:\n    complete: true\n    reachable: 1\n    states: [{}]\n    properties: []\n";
    refused_by_check(&format!("{with}{expect}"), "explore.expect");
    let counted = expect.replace(
        "    reachable: 1\n",
        "    combinations: 8\n    reachable: 1\n",
    );
    let document = match read(&format!("{with}{counted}")) {
        Ok(gatter_core::Document::Composite(document)) => document,
        other => panic!("not a composite document: {other:?}"),
    };
    check_document(&document).unwrap_or_else(|refusal| panic!("{refusal}"));
    let without = "\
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
";
    refused_by_check(
        &format!("{without}{counted}"),
        "explore.expect.combinations",
    );
}
