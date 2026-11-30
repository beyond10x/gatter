//! Adversarial cases against rule `explore` of `spec/meta/semantics.yaml` and the shapes of
//! `spec/meta/documents.yaml`: what the exploration gives where the example and the unit's own
//! tests do not look.

use gatter_core::{Value, check};
use gatter_explore::{Exploration, explore};

use crate::support::{circuit, spec_composite};

fn explored(text: &str, bound: u32) -> Exploration {
    explore(&circuit(text), bound).unwrap_or_else(|refusal| panic!("{refusal}"))
}

fn failure(exploration: &Exploration, name: &str) -> Option<Vec<Vec<Value>>> {
    exploration
        .properties()
        .iter()
        .find(|outcome| outcome.name == name)
        .unwrap_or_else(|| panic!("no verdict for {name}"))
        .failure
        .clone()
}

/// `explore-expect.states` is "the reached states as a set" (`spec/meta/documents.yaml`). A
/// document that lists the same five reached states of `confirm` in another order states the
/// same result, and the exploration must equal it.
#[test]
fn reached_states_are_compared_as_a_set() {
    let document = spec_composite("examples/confirm.yaml");
    let section = document.explore.expect("confirm.yaml explores");
    let mut expected = section
        .expect
        .expect("confirm.yaml states what explore gives");
    expected.states.reverse();
    let circuit = check(&document.composite).unwrap_or_else(|refusal| panic!("{refusal}"));
    let exploration =
        explore(&circuit, section.bound).unwrap_or_else(|refusal| panic!("{refusal}"));
    assert_eq!(
        exploration.expect(),
        expected,
        "the same set of reached states, listed in another order, is a different result"
    );
}

/// A register over `tri` fed by a `tri` input: level 1 holds `unknown` (reached first) and
/// `true`. The property fails from `unknown` only on the last combination and from `true` on
/// the first. Rule `explore` orders the states before the combinations, so the failing tick is
/// the one from `unknown`.
const TRI_REGISTER: &str = r"
format: gatter/1
composite:
  name: hold
  summary: One tri register.
  inputs:
    - {name: a, type: tri}
  outputs:
    - {name: z, type: tri}
  instances:
    - {name: r, kind: register, params: {t: tri, init: false}}
  connections:
    - {from: a, to: r.d}
    - {from: r.q, to: z}
  properties:
    - name: split
      summary: Fails from unknown on true, and from true on false.
      invariant:
        not:
          any:
            - {all: [{eq: [r.state, unknown]}, {eq: [a, true]}]}
            - {all: [{eq: [r.state, true]}, {eq: [a, false]}]}
    - name: present_out
      summary: Never fails; the register starts present and stores only present values.
      invariant: {ne: [z, absent]}
";

#[test]
fn the_tie_break_takes_the_state_first_reached_before_the_first_combination() {
    let exploration = explored(TRI_REGISTER, 4);
    assert_eq!(
        failure(&exploration, "split"),
        Some(vec![vec![Value::Unknown], vec![Value::True]])
    );
    assert_eq!(failure(&exploration, "present_out"), None);
    let expect = exploration.expect();
    assert_eq!((expect.complete, expect.reachable), (true, 3));
}

/// A circuit with no state at the bound's edges: bound 0 takes no tick and is not complete
/// (the initial state is first reached at level 0); bound 1 takes the ticks of level 0 and
/// reaches nothing new at level 1.
const STATELESS: &str = r"
format: gatter/1
composite:
  name: wire
  summary: An input straight to an output, and a not beside it.
  inputs:
    - {name: a, type: bool}
  outputs:
    - {name: z, type: bool}
    - {name: n, type: bool}
  instances:
    - {name: g, kind: not, params: {t: bool}}
  connections:
    - {from: a, to: z}
    - {from: a, to: g.a}
    - {from: g.z, to: n}
  properties:
    - name: out_false
      summary: Fails on the input true, read through the exposed output.
      invariant: {eq: [z, false]}
";

#[test]
fn a_circuit_without_state_at_bound_zero_and_one() {
    let zero = explored(STATELESS, 0);
    let expect = zero.expect();
    assert_eq!(
        (expect.complete, expect.reachable, expect.states.len()),
        (false, 1, 1)
    );
    assert_eq!(failure(&zero, "out_false"), None);
    let one = explored(STATELESS, 1);
    let expect = one.expect();
    assert_eq!((expect.complete, expect.reachable), (true, 1));
    assert_eq!(failure(&one, "out_false"), Some(vec![vec![Value::True]]));
    assert_eq!(expect.states.first().map(|state| state.len()), Some(0));
}

/// An absent initial register value is a state and an output value; exploration never
/// enumerates `absent` as an input, so the absent state is never reached again.
const ABSENT_INIT: &str = r"
format: gatter/1
composite:
  name: late
  summary: A register that starts absent.
  inputs:
    - {name: a, type: bool}
  outputs:
    - {name: z, type: bool}
  instances:
    - {name: r, kind: register, params: {t: bool, init: absent}}
  connections:
    - {from: a, to: r.d}
    - {from: r.q, to: z}
  properties:
    - name: present_out
      summary: Fails on the first tick, whose output is the absent initial state.
      invariant: {ne: [z, absent]}
    - name: present_state
      summary: Fails on the first tick, read from the state at its start.
      invariant: {ne: [r.state, absent]}
";

#[test]
fn an_absent_initial_state_fails_at_the_first_tick_and_is_not_reached_again() {
    let exploration = explored(ABSENT_INIT, 3);
    assert_eq!(
        failure(&exploration, "present_out"),
        Some(vec![vec![Value::False]])
    );
    assert_eq!(
        failure(&exploration, "present_state"),
        Some(vec![vec![Value::False]])
    );
    let expect = exploration.expect();
    assert_eq!((expect.complete, expect.reachable), (true, 3));
    assert_eq!(
        exploration
            .states()
            .iter()
            .map(|state| state.values().to_vec())
            .collect::<Vec<_>>(),
        vec![vec![Value::Absent], vec![Value::False], vec![Value::True]]
    );
}

// ---------------------------------------------------------------- behaviour-tree atoms

/// An action `act` over `done` and `failed`, and three decorators over its status: `r` retry
/// 3, `t` timeout 3 and `v` invert. Rule `decorator`: the counter of `r` is the failures of the
/// run (0 to 2), of `t` the ticks of `running` in a row (0 to 3), of `v` always 0; rule
/// `explore`: a state maps every atom instance with state, in the order of rule `nest`.
const DECORATED: &str = r"
format: gatter/1
composite:
  name: deco
  summary: Three decorators over one action.
  inputs:
    - {name: done, type: bool}
    - {name: failed, type: bool}
  outputs:
    - {name: retried, type: {enum: [success, failure, running]}}
    - {name: timed, type: {enum: [success, failure, running]}}
    - {name: inverted, type: {enum: [success, failure, running]}}
  instances:
    - {name: act, kind: action}
    - {name: r, kind: decorator, params: {mode: retry, n: 3}}
    - {name: t, kind: decorator, params: {mode: timeout, n: 3}}
    - {name: v, kind: decorator, params: {mode: invert}}
  connections:
    - {from: done, to: act.done}
    - {from: failed, to: act.failed}
    - {from: act.status, to: r.child}
    - {from: act.status, to: t.child}
    - {from: act.status, to: v.child}
    - {from: r.status, to: retried}
    - {from: t.status, to: timed}
    - {from: v.status, to: inverted}
  properties:
    - name: retry_counts_below_n
      summary: The retry counter never reaches 3.
      invariant: {ne: [r.state, 3]}
    - name: timeout_reaches_n
      summary: Fails first when the timeout counter is 3, after three ticks of running.
      invariant: {ne: [t.state, 3]}
";

/// Rule `explore` over the decorator counters: the state is the three counters, every pair of
/// a retry count 0..2 and a timeout count 0..3 is reached and nothing else, the invert counter
/// stays 0, and the timeout reaches 3 by the shortest trace of three ticks of `running`.
#[test]
fn exploration_reaches_every_decorator_counter_once() {
    let exploration = explored(DECORATED, 12);
    let expect = exploration.expect();
    assert_eq!((expect.complete, expect.reachable), (true, 12));
    let mut reached: Vec<Vec<Value>> = exploration
        .states()
        .iter()
        .map(|state| state.values().to_vec())
        .collect();
    reached.sort_by_key(|values| format!("{values:?}"));
    let mut expected: Vec<Vec<Value>> = (0..3)
        .flat_map(|r| (0..4).map(move |t| vec![Value::Int(r), Value::Int(t), Value::Int(0)]))
        .collect();
    expected.sort_by_key(|values| format!("{values:?}"));
    assert_eq!(reached, expected);
    assert_eq!(failure(&exploration, "retry_counts_below_n"), None);
    let idle = vec![Value::False, Value::False];
    assert_eq!(
        failure(&exploration, "timeout_reaches_n"),
        Some(vec![idle.clone(), idle.clone(), idle.clone(), idle])
    );
}

/// Eight conditions under one `parallel` of 8 children: k = 4 and k = 5 have the largest
/// tables (rule `parallel`), 256 input rows. With every child a condition no child is
/// `running`, and k successes or n - k + 1 failures always decide, so `running` is never the
/// status; all `false` is the first row and fails `success`.
#[test]
fn exploring_a_parallel_of_eight_conditions_decides_every_row() {
    for k in [4, 5] {
        let mut text = format!(
            "format: gatter/1\ncomposite:\n  name: quorum\n  summary: S.\n  inputs: [{}]\n  \
             outputs: [{{name: status, type: {{enum: [success, failure, running]}}}}]\n  \
             instances:\n",
            (1..=8)
                .map(|i| format!("{{name: x{i}, type: bool}}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        for i in 1..=8 {
            text.push_str(&format!("    - {{name: q{i}, kind: condition}}\n"));
        }
        text.push_str(&format!(
            "    - {{name: p, kind: parallel, params: {{children: [c1, c2, c3, c4, c5, c6, c7, c8], k: {k}}}}}\n  connections:\n"
        ));
        for i in 1..=8 {
            text.push_str(&format!(
                "    - {{from: x{i}, to: q{i}.holds}}\n    - {{from: q{i}.status, to: p.c{i}}}\n"
            ));
        }
        text.push_str(
            "    - {from: p.status, to: status}\n  properties:\n    \
             - {name: decided, summary: S., invariant: {ne: [status, running]}}\n    \
             - {name: succeeds, summary: S., invariant: {eq: [status, success]}}\n",
        );
        let exploration = explored(&text, 2);
        assert_eq!(exploration.expect().reachable, 1, "k = {k}");
        assert_eq!(failure(&exploration, "decided"), None, "k = {k}");
        assert_eq!(
            failure(&exploration, "succeeds"),
            Some(vec![vec![Value::False; 8]]),
            "k = {k}"
        );
    }
}

// ------------------------------------------------- oracles in exploration

/// Adversarial cases against rule `explore` with opaque instances (rule `oracle`): nested
/// answers, their keys and order, the limit, and the identity of a state.
mod llm_route {
    use gatter_core::{Assignment, Literal, RefusalWord, check_document};
    use gatter_explore::explore;

    use crate::support::{circuit, composite_document};

    use super::explored;

    /// Five harness runs inside one entry: the limit is passed at the fifth, named by its
    /// full path, `fleet/t/h5.oracle` (rule `explore`: "the answer, as
    /// `<composite>/<instance>.oracle` with the instance's full path").
    #[test]
    fn the_limit_names_a_nested_answer_by_its_full_path() {
        let text = "\
format: gatter/1
composites:
  - name: five
    summary: Five harness runs.
    inputs:
      - {name: route, type: {enum: [pass_through, translate]}}
      - {name: account, type: {enum: [api_key, keyless, subscription]}}
    outputs:
      - {name: outcome, type: {enum: [completed, budget, killed, error, steer-halt]}}
    instances:
      - {name: h1, kind: harness_node}
      - {name: h2, kind: harness_node}
      - {name: h3, kind: harness_node}
      - {name: h4, kind: harness_node}
      - {name: h5, kind: harness_node}
    connections:
      - {from: route, to: h1.route}
      - {from: account, to: h1.account}
      - {from: route, to: h2.route}
      - {from: account, to: h2.account}
      - {from: route, to: h3.route}
      - {from: account, to: h3.account}
      - {from: route, to: h4.route}
      - {from: account, to: h4.account}
      - {from: route, to: h5.route}
      - {from: account, to: h5.account}
      - {from: h5.outcome, to: outcome}
composite:
  name: fleet
  summary: Five harness runs one level down.
  inputs:
    - {name: route, type: {enum: [pass_through, translate]}}
    - {name: account, type: {enum: [api_key, keyless, subscription]}}
  outputs:
    - {name: outcome, type: {enum: [completed, budget, killed, error, steer-halt]}}
  instances:
    - {name: t, kind: five}
  connections:
    - {from: route, to: t.route}
    - {from: account, to: t.account}
    - {from: t.outcome, to: outcome}
";
        let Err(gatter_explore::ExploreError::Refused(refusal)) = explore(&circuit(text), 1) else {
            panic!("not refused");
        };
        assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (RefusalWord::ExplorationTooLarge, "fleet")
        );
        assert!(
            refusal.detail.contains("`fleet/t/h5.oracle`"),
            "{}",
            refusal.detail
        );
    }

    /// Opaque instances at two depths: `a` (a harness), `t/llm` (inside an entry) and `z` (a
    /// model call), in the order of rule `nest`. A property that every answer breaks fails at
    /// the first combination; its trace tick names the inputs, then `a.oracle`,
    /// `t/llm.oracle`, `z.oracle`, each with the first outcome of its kind.
    const LAYERED: &str = "\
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
  name: layered
  summary: Three oracles at two depths.
  inputs:
    - {name: route, type: {enum: [pass_through, translate]}}
    - {name: account, type: {enum: [api_key, keyless]}}
  outputs:
    - {name: run, type: {enum: [completed, budget, killed, error, steer-halt]}}
    - {name: call, type: {enum: [answer, tool_call, refusal, error]}}
    - {name: direct, type: {enum: [answer, tool_call, refusal, error]}}
  instances:
    - {name: a, kind: harness_node}
    - {name: t, kind: inner}
    - {name: z, kind: llm_node}
  connections:
    - {from: route, to: a.route}
    - {from: account, to: a.account}
    - {from: account, to: t.account}
    - {from: account, to: z.account}
    - {from: a.outcome, to: run}
    - {from: t.outcome, to: call}
    - {from: z.outcome, to: direct}
  properties:
    - name: never-answered
      summary: Fails at once.
      invariant: {eq: [direct, absent]}
    - name: account-crosses
      summary: The model call's input, which it never reads, still carries the exposed account.
      invariant: {ne: [z.account, absent]}
";

    #[test]
    fn nested_answers_are_traced_in_nest_order_under_their_full_paths() {
        let exploration = explored(LAYERED, 1);
        assert_eq!(exploration.combinations(), 2 * 2 * 5 * 4 * 4);
        let expect = exploration.expect();
        assert_eq!(expect.combinations, Some(320));
        let never = expect
            .properties
            .iter()
            .find(|result| result.name == "never-answered")
            .expect("a verdict");
        let trace = never.trace.clone().expect("fails");
        let tick: Vec<(&str, String)> = trace
            .first()
            .expect("one tick")
            .iter()
            .map(|(key, value)| (key.as_str(), value.to_string()))
            .collect();
        assert_eq!(
            tick,
            [
                ("route", "pass_through".to_owned()),
                ("account", "api_key".to_owned()),
                ("a.oracle", "completed".to_owned()),
                ("t/llm.oracle", "answer".to_owned()),
                ("z.oracle", "answer".to_owned()),
            ]
        );
        let crosses = expect
            .properties
            .iter()
            .find(|result| result.name == "account-crosses")
            .expect("a verdict");
        assert!(crosses.trace.is_none(), "{crosses:?}");
    }

    /// The trace a document states, `<path>.oracle` keys at depth included, reads back equal
    /// to the exploration's, so `gatter explore` can compare it.
    #[test]
    fn a_stated_nested_trace_reads_back_equal() {
        let text = format!(
            "{LAYERED}explore:
  bound: 1
  expect:
    complete: true
    combinations: 320
    reachable: 1
    states: [{{}}]
    properties:
      - name: never-answered
        verdict: fails
        trace:
          - {{route: pass_through, account: api_key, a.oracle: completed, t/llm.oracle: answer, z.oracle: answer}}
      - name: account-crosses
        verdict: holds
"
        );
        let document = composite_document(&text);
        let stated = document
            .explore
            .clone()
            .and_then(|section| section.expect)
            .expect("stated");
        let circuit = check_document(&document).unwrap_or_else(|refusal| panic!("{refusal}"));
        let exploration = explore(&circuit, 1).unwrap_or_else(|refusal| panic!("{refusal}"));
        assert_eq!(exploration.expect(), stated);
    }

    /// Rule `opaque`: "an opaque instance has no entry in `next` and none in an explored
    /// state". A model call alone reaches one state whatever it answers; its outcome kept in
    /// a register reaches one state per outcome and the initial one, each naming only `r`.
    #[test]
    fn a_state_holds_no_answer() {
        let bare = "\
format: gatter/1
composite:
  name: bare
  summary: A model call and nothing kept.
  inputs: []
  outputs:
    - {name: outcome, type: {enum: [answer, tool_call, refusal, error]}}
  instances:
    - {name: llm, kind: llm_node}
    - name: key
      kind: map
      params:
        from: {enum: [answer, tool_call, refusal, error]}
        to: {enum: [api_key, keyless]}
        table:
          - {in: answer, out: api_key}
          - {in: tool_call, out: api_key}
          - {in: refusal, out: api_key}
          - {in: error, out: api_key}
    - {name: r, kind: register, params: {t: {enum: [api_key, keyless]}, init: api_key}}
  connections:
    - {from: r.q, to: llm.account}
    - {from: llm.outcome, to: key.a}
    - {from: key.z, to: r.d}
    - {from: llm.outcome, to: outcome}
";
        let exploration = explored(bare, 3);
        assert_eq!(exploration.combinations(), 4);
        let expect = exploration.expect();
        assert_eq!((expect.reachable, expect.complete), (1, true));
        let kept = "\
format: gatter/1
composite:
  name: kept
  summary: A model call whose outcome is kept.
  inputs:
    - {name: account, type: {enum: [api_key, keyless]}}
  outputs:
    - {name: outcome, type: {enum: [answer, tool_call, refusal, error]}}
  instances:
    - {name: llm, kind: llm_node}
    - {name: r, kind: register, params: {t: {enum: [answer, tool_call, refusal, error]}, init: absent}}
  connections:
    - {from: account, to: llm.account}
    - {from: llm.outcome, to: r.d}
    - {from: r.q, to: outcome}
";
        let exploration = explored(kept, 3);
        let expect = exploration.expect();
        assert_eq!(expect.combinations, Some(8));
        assert_eq!((expect.reachable, expect.complete), (5, true));
        for state in &expect.states {
            let keys: Vec<&str> = state.iter().map(|(key, _)| key.as_str()).collect();
            assert_eq!(keys, ["r"], "{state:?}");
        }
    }

    /// An exposed input named `oracle` and an opaque instance named `oracle`: the trace keys
    /// are `oracle` and `oracle.oracle`, distinct, and read back as written.
    #[test]
    fn an_input_and_an_instance_named_oracle_keep_their_keys_apart() {
        let text = "\
format: gatter/1
composite:
  name: named
  summary: Names that look like the key suffix.
  inputs:
    - {name: oracle, type: {enum: [api_key, keyless]}}
  outputs:
    - {name: outcome, type: {enum: [answer, tool_call, refusal, error]}}
  instances:
    - {name: llm, kind: llm_node}
  connections:
    - {from: oracle, to: llm.account}
    - {from: llm.outcome, to: outcome}
  properties:
    - {name: fails, summary: Fails at once., invariant: {eq: [outcome, absent]}}
";
        let exploration = explored(text, 1);
        let trace = exploration
            .expect()
            .properties
            .first()
            .and_then(|result| result.trace.clone())
            .expect("fails");
        let tick = trace.first().expect("a tick");
        let keys: Vec<&str> = tick.iter().map(|(key, _)| key.as_str()).collect();
        assert_eq!(keys, ["oracle", "llm.oracle"]);
        let written: Assignment = [
            ("oracle", Literal::Word("api_key".to_owned())),
            ("llm.oracle", Literal::Word("answer".to_owned())),
        ]
        .into_iter()
        .map(|(key, value)| (gatter_core::TraceKey::new(key).expect("a key"), value))
        .collect();
        assert_eq!(tick, &written);
        let renamed = text
            .replace("{name: oracle, type", "{name: x, type")
            .replace("{from: oracle, to", "{from: x, to")
            .replace("{name: llm, kind", "{name: oracle, kind")
            .replace("llm.account", "oracle.account")
            .replace("llm.outcome", "oracle.outcome");
        let exploration = explored(&renamed, 1);
        let trace = exploration
            .expect()
            .properties
            .first()
            .and_then(|result| result.trace.clone())
            .expect("fails");
        let keys: Vec<String> = trace
            .first()
            .expect("a tick")
            .iter()
            .map(|(key, _)| key.to_string())
            .collect();
        assert_eq!(keys, ["x", "oracle.oracle"]);
    }
}
