//! Adversarial cases against rule `search` of `spec/meta/semantics.yaml`: points that share a
//! place, deltas a host hands back, the product past `u64`, and variants whose kind or source
//! does not fit.

use gatter_core::{
    Command, CompositeDocument, Edit, ExpectedRefusal, MutationPoint, Name, PointKind, RefusalWord,
    SearchResultRow, Verdict,
};
use gatter_variant::{Executor, Search, SearchError, Sequential, Variant, VariantResult, search};

use crate::support::{Counting, spec_composite};

fn name(text: &str) -> Name {
    Name::new(text).expect("a name")
}

fn edit(point: &str, value: &str) -> Edit {
    Edit {
        point: name(point),
        value: value.to_owned(),
    }
}

fn point(point_name: &str, kind: PointKind, at: &str, values: &[&str]) -> MutationPoint {
    MutationPoint {
        name: name(point_name),
        point: kind,
        at: at.to_owned(),
        values: values.iter().map(|value| (*value).to_owned()).collect(),
    }
}

fn with_points(mut document: CompositeDocument, points: Vec<MutationPoint>) -> CompositeDocument {
    let section = document.search.as_mut().expect("the document searches");
    section.points = points;
    section.expect = None;
    document
}

/// Whether the composite of `variant` carries every edit of its delta at its point's place.
fn carries_every_edit(document: &CompositeDocument, search: &Search, variant: &Variant) -> bool {
    let points = &document
        .search
        .as_ref()
        .expect("the document searches")
        .points;
    let Ok(composite) = search.apply(variant) else {
        return false;
    };
    variant.delta.iter().all(|edit| {
        let Some(point) = points.iter().find(|point| point.name == edit.point) else {
            return false;
        };
        match point.point {
            PointKind::Kind => composite.instances.iter().any(|instance| {
                instance.name == point.at.as_str() && instance.kind == edit.value.as_str()
            }),
            PointKind::Source => composite
                .connections
                .iter()
                .any(|connection| connection.to == point.at && connection.from == edit.value),
        }
    })
}

/// Rule `search`: "A variant is the base composite with each point set to its value". Two
/// points at the one input `both.a` cannot both be set; the search must refuse them, or every
/// row's circuit must carry every edit its delta names. Here the variant with
/// `gate_a_source: ctl.fire` and `gate_a_again: req` is evaluated with `req` on `both.a`, and
/// its row still names `ctl.fire`.
#[test]
fn two_points_at_one_place_never_give_a_row_whose_circuit_lacks_an_edit() {
    let base = spec_composite("examples/confirm.yaml");
    let document = with_points(
        base,
        vec![
            point("gate_kind", PointKind::Kind, "both", &["and", "or"]),
            point(
                "gate_a_source",
                PointKind::Source,
                "both.a",
                &["held.q", "req", "ctl.fire"],
            ),
            point(
                "gate_a_again",
                PointKind::Source,
                "both.a",
                &["held.q", "req"],
            ),
        ],
    );
    let Ok(search) = Search::new(&document) else {
        return;
    };
    let lacking: Vec<Vec<Edit>> = search
        .variants()
        .into_iter()
        .filter(|variant| !carries_every_edit(&document, &search, variant))
        .map(|variant| variant.delta)
        .collect();
    assert_eq!(
        lacking,
        Vec::<Vec<Edit>>::new(),
        "rows whose delta names an edit their circuit does not carry"
    );
}

/// A delta lists each point once, in point order (`spec/meta/documents.yaml`, `row.delta`).
/// `apply` refuses a delta naming no point of the search; a delta naming one point twice is
/// applied silently, the later edit winning, and `evaluate` writes both edits into the row.
#[test]
fn a_delta_naming_one_point_twice_is_refused() {
    let document = spec_composite("examples/confirm.yaml");
    let search = Search::new(&document).unwrap_or_else(|refusal| panic!("{refusal}"));
    let twice = Variant {
        index: 1,
        delta: vec![
            edit("gate_a_source", "req"),
            edit("gate_a_source", "ctl.fire"),
        ],
    };
    let applied = search.apply(&twice);
    assert!(
        applied.is_err(),
        "a delta naming `gate_a_source` twice was applied: both.a from {:?}",
        applied.ok().and_then(|composite| composite
            .connections
            .iter()
            .find(|connection| connection.to == "both.a")
            .map(|connection| connection.from.clone()))
    );
}

/// A delta's value is one of its point's values: the variants are "every combination of
/// values" of the points (rule `search`). `apply` builds a composite for a value the point does
/// not list, and `evaluate` gives it a row.
#[test]
fn a_delta_value_its_point_does_not_list_is_refused() {
    let document = spec_composite("examples/confirm.yaml");
    let search = Search::new(&document).unwrap_or_else(|refusal| panic!("{refusal}"));
    let outside = Variant {
        index: 3,
        delta: vec![edit("gate_a_source", "ack")],
    };
    assert!(
        search.apply(&outside).is_err(),
        "`ack` is no value of gate_a_source, and the delta was applied"
    );
}

/// 13 points of 40 values: the product 40^13 = 671088640000000000000 is past `u64`. The search
/// is refused before any variant, without overflow: the kernel multiplies in point order and
/// stops once the running product passes the limit (rule `search`, as decided after this case
/// was written: the detail states "more than 4,096" and the point, 40 * 40 * 40 at `k02`). The
/// values are `and` and `or` repeated, since a kind value that is not a kind with the ports of
/// `and` is now refused up front.
#[test]
fn a_product_past_u64_is_refused_and_states_the_true_product() {
    let mut document = spec_composite("refusals/search-too-large.yaml");
    document.refuse = None;
    let values: Vec<String> = (0..40)
        .map(|index| if index % 2 == 0 { "and" } else { "or" }.to_owned())
        .collect();
    if let Some(section) = document.search.as_mut() {
        for point in &mut section.points {
            point.values.clone_from(&values);
        }
    }
    let counting = Counting::default();
    match search(&document, &counting) {
        Err(SearchError::Refused(refusal)) => {
            assert_eq!(
                (refusal.word, refusal.at.as_str(), counting.evaluated.get()),
                (RefusalWord::SearchTooLarge, "wide", 0)
            );
            assert!(
                refusal.detail.contains("more than 4,096") && refusal.detail.contains("`k02`"),
                "the refusal names neither the limit nor the point it passed at: {}",
                refusal.detail
            );
        }
        other => panic!("not refused: {other:?}"),
    }
}

/// One point of 4,097 values is one over `search_limit`; one of 4,096 is at it. The values
/// repeat `and` and `or`, the kinds with the ports of `and`.
#[test]
fn a_product_of_4097_is_refused_and_4096_is_not() {
    let base = spec_composite("refusals/search-too-large.yaml");
    let values = |count: usize| -> Vec<String> {
        (0..count)
            .map(|index| if index % 2 == 0 { "and" } else { "or" }.to_owned())
            .collect()
    };
    let mut over = base.clone();
    over.refuse = None;
    if let Some(section) = over.search.as_mut() {
        section.points.truncate(1);
        if let Some(first) = section.points.first_mut() {
            first.values = values(4097);
        }
    }
    let mut at = over.clone();
    if let Some(first) = at.search.as_mut().and_then(|s| s.points.first_mut()) {
        first.values = values(4096);
    }
    assert_eq!(
        Search::new(&over)
            .err()
            .map(|refusal| (refusal.word, refusal.at)),
        Some((RefusalWord::SearchTooLarge, "wide".to_owned()))
    );
    assert_eq!(Search::new(&at).map(|search| search.product()), Ok(4096));
}

fn stillborn(word: RefusalWord, at: &str) -> (Verdict, Option<ExpectedRefusal>) {
    (
        Verdict::Stillborn,
        Some(ExpectedRefusal {
            command: Command::Check,
            word,
            at: at.to_owned(),
        }),
    )
}

/// A kind swap to a kind with other ports is refused up front (rule `search`, as decided after
/// this case was written: "A kind point therefore never makes a row stillborn"), at the first
/// such value; a source rewired to a port or an instance that is not there is stillborn with
/// `check`'s own refusal.
#[test]
fn kinds_with_other_ports_and_sources_that_are_not_there_are_stillborn() {
    let base = spec_composite("examples/confirm.yaml");
    let sources = point(
        "gate_a_source",
        PointKind::Source,
        "both.a",
        &["held.q", "held.x", "nope.q"],
    );
    let other_ports = with_points(
        base.clone(),
        vec![
            point(
                "gate_kind",
                PointKind::Kind,
                "both",
                &["and", "not", "register"],
            ),
            sources.clone(),
        ],
    );
    let counting = Counting::default();
    match search(&other_ports, &counting) {
        Err(SearchError::Refused(refusal)) => assert_eq!(
            (refusal.word, refusal.at.as_str(), counting.evaluated.get()),
            (
                RefusalWord::MalformedDocument,
                "search.points[0].values[1]",
                0
            )
        ),
        other => panic!("a kind point to `not` was not refused: {other:?}"),
    }
    let document = with_points(
        base,
        vec![
            point("gate_kind", PointKind::Kind, "both", &["and", "or"]),
            sources,
        ],
    );
    let table = search(&document, &Sequential).expect("the search runs");
    let rows: Vec<(Verdict, Option<ExpectedRefusal>)> = table
        .rows
        .iter()
        .map(|row: &SearchResultRow| (row.verdict, row.refusal.clone()))
        .collect();
    assert_eq!(table.product, 6);
    assert_eq!(
        rows,
        vec![
            (Verdict::Passes, None),
            stillborn(RefusalWord::UnknownPort, "confirm/held.x"),
            stillborn(RefusalWord::UnknownInstance, "confirm/nope"),
            (Verdict::FailsScenarios, None),
            stillborn(RefusalWord::UnknownPort, "confirm/held.x"),
            stillborn(RefusalWord::UnknownInstance, "confirm/nope"),
        ]
    );
}

/// A search with no point has one variant, the base circuit.
#[test]
fn no_point_is_one_variant_the_base() {
    let base = spec_composite("examples/confirm.yaml");
    let document = with_points(base, Vec::new());
    let table = search(&document, &Sequential).expect("the search runs");
    assert_eq!(table.product, 1);
    assert_eq!(
        table
            .rows
            .iter()
            .map(|row| (row.delta.clone(), row.verdict))
            .collect::<Vec<_>>(),
        vec![(Vec::new(), Verdict::Passes)]
    );
}

/// Gives every result, and one more for an index past the batch.
struct Stray;

impl Executor for Stray {
    fn execute(
        &self,
        batch: Vec<Variant>,
        evaluate: &(dyn Fn(&Variant) -> VariantResult + Sync),
    ) -> Vec<VariantResult> {
        let mut results: Vec<VariantResult> = batch.iter().map(evaluate).collect();
        if let Some(last) = results.last().cloned() {
            results.push(VariantResult {
                index: batch.len(),
                ..last
            });
        }
        results
    }
}

#[test]
fn a_result_for_a_variant_not_in_the_batch_is_an_executor_error() {
    let document = spec_composite("examples/confirm.yaml");
    assert!(matches!(
        search(&document, &Stray),
        Err(SearchError::Executor { variant: 6, .. })
    ));
}

// ---------------------------------------------------------------- behaviour-tree atoms

const BT_STATUS: &str = "{enum: [success, failure, running]}";

/// Two conditions under the node `n`, a `sequence`; a kind point swaps it for a `fallback`
/// (both take `children`, a `names`, and have the same ports: rule `search`). `scenario`
/// adds a scenario that only the sequence passes; `require` names `both_hold`: `success`
/// only when both conditions hold.
fn bt_swap(scenario: bool, expect: &str) -> String {
    let scenarios = if scenario {
        "  scenarios:
    - name: one-fails
      summary: Success with both, failure with the second false.
      ticks:
        - {in: {x: true, y: true}, out: {status: success}}
        - {in: {x: true, y: false}, out: {status: failure}}
"
    } else {
        ""
    };
    format!(
        "format: gatter/1
composite:
  name: pick
  summary: Two conditions under one node.
  inputs: [{{name: x, type: bool}}, {{name: y, type: bool}}]
  outputs: [{{name: status, type: {BT_STATUS}}}]
  instances:
    - {{name: a, kind: condition}}
    - {{name: b, kind: condition}}
    - {{name: n, kind: sequence, params: {{children: [first, second]}}}}
  connections:
    - {{from: x, to: a.holds}}
    - {{from: y, to: b.holds}}
    - {{from: a.status, to: n.first}}
    - {{from: b.status, to: n.second}}
    - {{from: n.status, to: status}}
{scenarios}  properties:
    - name: both_hold
      summary: Success only when both conditions hold.
      invariant:
        any:
          - {{ne: [status, success]}}
          - {{all: [{{eq: [x, true]}}, {{eq: [y, true]}}]}}
explore:
  bound: 2
search:
  mode: exhaustive
  require: [both_hold]
  points:
    - {{name: node_kind, point: kind, at: n, values: [sequence, fallback]}}
  expect:
{expect}"
    )
}

/// Rule `search` with a kind point that swaps `sequence` and `fallback`: the base passes; the
/// fallback gives `success` on (true, false), so it fails the scenario at tick 1, and without
/// the scenario it fails `both_hold` at the first failing row of exploration order, (false,
/// true).
#[test]
fn a_kind_point_swaps_a_sequence_for_a_fallback() {
    for (scenario, expect) in [
        (
            true,
            "    product: 2
    rows:
      - delta: []
        verdict: passes
      - delta: [{point: node_kind, value: fallback}]
        verdict: fails-scenarios
        scenario: {name: one-fails, tick: 1, port: status, expected: failure, actual: success}
",
        ),
        (
            false,
            "    product: 2
    rows:
      - delta: []
        verdict: passes
      - delta: [{point: node_kind, value: fallback}]
        verdict: fails-property
        property: {name: both_hold, trace: [{x: false, y: true}]}
",
        ),
    ] {
        let document = crate::support::composite_document(&bt_swap(scenario, expect));
        let expected = document
            .search
            .as_ref()
            .and_then(|section| section.expect.clone())
            .expect("the document states its rows");
        let table = search(&document, &Sequential)
            .unwrap_or_else(|error| panic!("scenario {scenario}: {error}"));
        assert_eq!(table, expected, "scenario {scenario}");
    }
}

/// The base instance `base` at `at` and, when a value names it, the entry `pass`, which has a
/// decorator's ports (`child` to `status`) and takes no parameter; `values` are the kind
/// point's values at `at`.
fn bt_point(at: &str, base: &str, values: &str) -> String {
    let entry = if values.contains("pass") {
        format!(
            "composites:
  - name: pass
    summary: A status through a one-child sequence.
    inputs: [{{name: child, type: {BT_STATUS}}}]
    outputs: [{{name: status, type: {BT_STATUS}}}]
    instances: [{{name: s, kind: sequence, params: {{children: [only]}}}}]
    connections: [{{from: child, to: s.only}}, {{from: s.status, to: status}}]
"
        )
    } else {
        String::new()
    };
    format!(
        "format: gatter/1
{entry}composite:
  name: top
  summary: One node.
  inputs: [{{name: child, type: {BT_STATUS}}}]
  outputs: [{{name: status, type: {BT_STATUS}}}]
  instances: [{base}]
  connections: [{{from: child, to: {at}.child}}, {{from: {at}.status, to: status}}]
search:
  mode: exhaustive
  require: []
  points:
    - {{name: swap, point: kind, at: {at}, values: [{values}]}}
"
    )
}

fn bt_refused(text: &str) -> (RefusalWord, String) {
    match search(&crate::support::composite_document(text), &Sequential) {
        Err(SearchError::Refused(refusal)) => (refusal.word, refusal.at),
        other => panic!("not refused: {other:?}"),
    }
}

/// Rule `search`, the parameter rule: a kind point whose base is a `decorator` (`mode`, a
/// `word`; `n`, a `count`) refuses a value with the decorator's ports that takes no parameter
/// (the entry `pass`), and a value with other ports (`sequence`); a `sequence` base refuses
/// `parallel`, which takes `k` beside `children`. Each is `MalformedDocument` at the value.
#[test]
fn a_kind_point_from_a_decorator_or_a_sequence_to_another_parameter_set_is_malformed() {
    let decorator = "{name: d, kind: decorator, params: {mode: retry, n: 2}}";
    let at = |value: usize| {
        (
            RefusalWord::MalformedDocument,
            format!("search.points[0].values[{value}]"),
        )
    };
    assert_eq!(
        bt_refused(&bt_point("d", decorator, "decorator, pass")),
        at(1)
    );
    assert_eq!(
        bt_refused(&bt_point("d", decorator, "decorator, decorator, sequence")),
        at(2)
    );
    let sequence = "{name: q, kind: sequence, params: {children: [child]}}";
    assert_eq!(
        bt_refused(&bt_point("q", sequence, "sequence, fallback, parallel")),
        at(2)
    );
}

// ------------------------------------------------- opaque kinds in a search

/// Adversarial cases against rule `search` with opaque kinds: kind points whose values hold
/// other opaque instances, a source point that offers a subscription to an `llm_node`, and
/// kind points between opaque kinds and kinds that are not.
mod llm_route {
    use gatter_core::{Catalog, Name, RefusalWord, Verdict};
    use gatter_variant::{Search, SearchError, Sequential, search};

    use crate::support::composite_document;

    /// Entries with the ports of `llm_node`: `plain` answers without a model call, `wrapped`
    /// makes one at `llm`, `renamed` makes one at `model`. The top holds `g` of kind `base`
    /// and a scenario tick of `tick`; a kind point varies `g` over `values`.
    fn document(base: &str, values: &str, tick: &str) -> String {
        let reached: String = ENTRIES
            .split_inclusive("\n  - name: ")
            .filter(|chunk| {
                values
                    .split(", ")
                    .any(|value| chunk.starts_with(&format!("{value}\n")))
            })
            .map(|chunk| format!("  - name: {}", chunk.trim_end_matches("  - name: ")))
            .collect();
        format!(
            "\
format: gatter/1
composites:
{reached}composite:
  name: top
  summary: A call served by an entry a point varies.
  inputs:
    - {{name: account, type: {{enum: [api_key, keyless]}}}}
  outputs:
    - {{name: outcome, type: {{enum: [answer, tool_call, refusal, error]}}}}
  instances:
    - {{name: g, kind: {base}}}
  connections:
    - {{from: account, to: g.account}}
    - {{from: g.outcome, to: outcome}}
  scenarios:
    - name: one
      ticks:
        - {tick}
search:
  mode: exhaustive
  require: []
  points:
    - {{name: node, point: kind, at: g, values: [{values}]}}
"
        )
    }

    /// The three entries, each starting at `  - name: `, the first line included.
    const ENTRIES: &str = "\n  - name: plain
    summary: Always an answer, no model call.
    inputs:
      - {name: account, type: {enum: [api_key, keyless]}}
    outputs:
      - {name: outcome, type: {enum: [answer, tool_call, refusal, error]}}
    instances:
      - name: always
        kind: map
        params:
          from: {enum: [api_key, keyless]}
          to: {enum: [answer, tool_call, refusal, error]}
          table:
            - {in: api_key, out: answer}
            - {in: keyless, out: answer}
    connections:
      - {from: account, to: always.a}
      - {from: always.z, to: outcome}
  - name: wrapped
    summary: One model call at `llm`.
    inputs:
      - {name: account, type: {enum: [api_key, keyless]}}
    outputs:
      - {name: outcome, type: {enum: [answer, tool_call, refusal, error]}}
    instances:
      - {name: llm, kind: llm_node}
    connections:
      - {from: account, to: llm.account}
      - {from: llm.outcome, to: outcome}
  - name: renamed
    summary: One model call at `model`.
    inputs:
      - {name: account, type: {enum: [api_key, keyless]}}
    outputs:
      - {name: outcome, type: {enum: [answer, tool_call, refusal, error]}}
    instances:
      - {name: model, kind: llm_node}
    connections:
      - {from: account, to: model.account}
      - {from: model.outcome, to: outcome}
";

    /// Rule `search`: a kind point between kinds whose opaque instances differ (other paths
    /// below the instance, or other outcome names or order at one path) would make a row the
    /// base circuit's `oracle` keys do not fit, which "a kind point therefore never makes a row
    /// stillborn" excludes. So the search is refused up front, as `MalformedDocument` at
    /// `search.points[0].values[1]`, before any variant is evaluated: no row exists to be
    /// stillborn.
    fn refused_up_front(text: &str, atoms: Catalog) {
        let document = composite_document(text);
        match Search::with_atoms(&document, atoms) {
            Err(refusal) => assert_eq!(
                (refusal.word, refusal.at.as_str()),
                (RefusalWord::MalformedDocument, "search.points[0].values[1]"),
                "{refusal}"
            ),
            Ok(admitted) => {
                let rows = admitted.run(&Sequential).map(|table| table.rows);
                panic!("the search is admitted; its rows: {rows:?}");
            }
        }
    }

    /// The base has no opaque instance and so no `oracle`; the value `wrapped` brings one.
    #[test]
    fn a_kind_point_that_brings_an_oracle_is_refused_up_front() {
        refused_up_front(
            &document(
                "plain",
                "plain, wrapped",
                "{in: {account: api_key}, out: {outcome: answer}}",
            ),
            Catalog::atoms(),
        );
    }

    /// The base answers `g/llm`; the value `plain` has no opaque instance.
    #[test]
    fn a_kind_point_that_drops_an_oracle_is_refused_up_front() {
        refused_up_front(
            &document(
                "wrapped",
                "wrapped, plain",
                "{in: {account: api_key}, oracle: {g/llm: answer}, out: {outcome: answer}}",
            ),
            Catalog::atoms(),
        );
    }

    /// The base answers `g/llm`; the value `renamed` has its model call at `g/model`.
    #[test]
    fn a_kind_point_that_moves_an_oracle_is_refused_up_front() {
        refused_up_front(
            &document(
                "wrapped",
                "wrapped, renamed",
                "{in: {account: api_key}, oracle: {g/llm: answer}, out: {outcome: answer}}",
            ),
            Catalog::atoms(),
        );
    }

    /// `renamed` with its model call at `g/llm`, of a host's opaque kind `twin` with the ports
    /// of `llm_node`; `outcomes` gives twin's outcome names from llm_node's.
    fn twinned(outcomes: impl FnOnce(&mut Vec<gatter_core::Outcome>)) -> (String, Catalog) {
        let text = document(
            "wrapped",
            "wrapped, renamed",
            "{in: {account: api_key}, oracle: {g/llm: answer}, out: {outcome: answer}}",
        )
        .replace("{name: model, kind: llm_node}", "{name: llm, kind: twin}")
        .replace("model.account", "llm.account")
        .replace("model.outcome", "llm.outcome");
        let mut catalog = Catalog::atoms();
        let mut twin = catalog.get("llm_node").expect("llm_node").clone();
        twin.signature.name = Name::new("twin").expect("a name");
        if let Some(opaque) = twin.signature.opaque.as_mut() {
            outcomes(&mut opaque.outcomes);
        }
        catalog.insert(twin);
        (text, catalog)
    }

    /// The opaque instance stays at `g/llm` but its outcomes come in another order: the
    /// base's answers would be read against another enum, so the value is refused up front.
    #[test]
    fn a_kind_point_that_reorders_the_outcomes_of_an_oracle_is_refused_up_front() {
        let (text, catalog) = twinned(|outcomes| outcomes.reverse());
        refused_up_front(&text, catalog);
    }

    /// The same at `g/llm` with the same outcomes in the same order, of another kind: admitted,
    /// and both rows pass, so the case above is refused only for the order.
    #[test]
    fn a_kind_point_between_entries_whose_oracles_have_other_kinds_and_the_same_outcomes_runs() {
        let (text, catalog) = twinned(|_| {});
        let search = Search::with_atoms(&composite_document(&text), catalog).expect("admitted");
        let table = search.run(&Sequential).expect("the search runs");
        let verdicts: Vec<Verdict> = table.rows.iter().map(|row| row.verdict).collect();
        assert_eq!(verdicts, [Verdict::Passes, Verdict::Passes]);
    }

    /// The same document with the oracle at the same path in both values: admitted, and both
    /// rows pass, so the cases above fail only for the moved, added or dropped oracle.
    #[test]
    fn a_kind_point_between_entries_with_the_same_oracle_paths_runs() {
        let text = document(
            "wrapped",
            "wrapped, renamed",
            "{in: {account: api_key}, oracle: {g/llm: answer}, out: {outcome: answer}}",
        )
        .replace(
            "{name: model, kind: llm_node}",
            "{name: llm, kind: llm_node}",
        )
        .replace("model.account", "llm.account")
        .replace("model.outcome", "llm.outcome");
        let table = search(&composite_document(&text), &Sequential).expect("the search runs");
        let verdicts: Vec<Verdict> = table.rows.iter().map(|row| row.verdict).collect();
        assert_eq!(verdicts, [Verdict::Passes, Verdict::Passes]);
    }

    /// Rule `account` in a variant: a source point that offers the wide credential to
    /// `llm.account` never gives a passing row; its row is stillborn with `TypeMismatch` at
    /// `ask/llm.account`, or the search is refused with that word.
    #[test]
    fn a_source_point_never_wires_a_subscription_into_an_llm_node() {
        let text = "\
format: gatter/1
composite:
  name: ask
  summary: One model call on a narrowed credential.
  inputs:
    - {name: account, type: {enum: [api_key, keyless, subscription]}}
  outputs:
    - {name: outcome, type: {enum: [answer, tool_call, refusal, error]}}
  instances:
    - name: narrow
      kind: map
      params:
        from: {enum: [api_key, keyless, subscription]}
        to: {enum: [api_key, keyless]}
        table:
          - {in: api_key, out: api_key}
          - {in: keyless, out: keyless}
          - {in: subscription, out: absent}
    - {name: llm, kind: llm_node}
  connections:
    - {from: account, to: narrow.a}
    - {from: narrow.z, to: llm.account}
    - {from: llm.outcome, to: outcome}
search:
  mode: exhaustive
  require: []
  points:
    - {name: feed, point: source, at: llm.account, values: [narrow.z, account]}
";
        match search(&composite_document(text), &Sequential) {
            Err(SearchError::Refused(refusal)) => assert_eq!(
                (refusal.word, refusal.at.as_str()),
                (RefusalWord::TypeMismatch, "ask/llm.account"),
                "{refusal}"
            ),
            Err(other) => panic!("{other}"),
            Ok(table) => {
                let rows: Vec<(Verdict, Option<(RefusalWord, String)>)> = table
                    .rows
                    .iter()
                    .map(|row| {
                        (
                            row.verdict,
                            row.refusal
                                .as_ref()
                                .map(|refusal| (refusal.word, refusal.at.clone())),
                        )
                    })
                    .collect();
                assert_eq!(
                    rows,
                    [
                        (Verdict::Passes, None),
                        (
                            Verdict::Stillborn,
                            Some((RefusalWord::TypeMismatch, "ask/llm.account".to_owned()))
                        ),
                    ]
                );
            }
        }
    }

    /// One model call whose kind a point varies over `values`.
    fn ask(values: &str) -> String {
        format!(
            "\
format: gatter/1
composite:
  name: ask
  summary: One model call.
  inputs:
    - {{name: account, type: {{enum: [api_key, keyless]}}}}
    - {{name: route, type: {{enum: [pass_through, translate]}}}}
  outputs:
    - {{name: outcome, type: {{enum: [answer, tool_call, refusal, error]}}}}
  instances:
    - {{name: llm, kind: llm_node}}
  connections:
    - {{from: account, to: llm.account}}
    - {{from: llm.outcome, to: outcome}}
search:
  mode: exhaustive
  require: []
  points:
    - {{name: node, point: kind, at: llm, values: [{values}]}}
"
        )
    }

    fn refused_at_value(text: &str, catalog: Catalog) {
        match Search::with_atoms(&composite_document(text), catalog) {
            Err(refusal) => assert_eq!(
                (refusal.word, refusal.at.as_str()),
                (RefusalWord::MalformedDocument, "search.points[0].values[1]"),
                "{refusal}"
            ),
            Ok(search) => panic!("admitted with product {}", search.product()),
        }
    }

    /// `harness_node` for `llm_node`: other ports and other outcomes, refused at the value.
    #[test]
    fn a_harness_node_is_no_value_for_an_llm_node() {
        refused_at_value(&ask("llm_node, harness_node"), Catalog::atoms());
    }

    /// A host atom with the ports of `llm_node` that is not opaque, as a value for it.
    #[test]
    fn an_opaque_kind_and_a_host_atom_with_its_ports_are_never_exchanged() {
        let mut catalog = Catalog::atoms();
        let mut host = catalog.get("llm_node").expect("llm_node").clone();
        host.signature.name = Name::new("host").expect("a name");
        host.signature.opaque = None;
        catalog.insert(host);
        refused_at_value(&ask("llm_node, host"), catalog);
    }
}

// ------------------------------------- references below a kind point's instance

/// Rule `search`: a kind value resolves every path the base document references at or below
/// the point's instance, with the same type; else the search is refused up front at the value.
/// Entries with the ports of a one-tick delay (`d` to `q`, both bool) hold their state at
/// different paths or of different types.
mod references {
    use gatter_core::{RefusalWord, Verdict};
    use gatter_variant::{Search, Sequential};

    use crate::support::composite_document;

    /// The register at `r`.
    const ONE: &str = "  - name: one
    summary: A delay at r.
    inputs: [{name: d, type: bool}]
    outputs: [{name: q, type: bool}]
    instances:
      - {name: r, kind: register, params: {t: bool, init: false}}
    connections:
      - {from: d, to: r.d}
      - {from: r.q, to: q}
";

    /// The register at `s`.
    const TWO: &str = "  - name: two
    summary: A delay at s.
    inputs: [{name: d, type: bool}]
    outputs: [{name: q, type: bool}]
    instances:
      - {name: s, kind: register, params: {t: bool, init: false}}
    connections:
      - {from: d, to: s.d}
      - {from: s.q, to: q}
";

    /// The register at `r`, of type `tri`, read back as bool by a map.
    const WIDE: &str = "  - name: wide
    summary: A delay at r over tri.
    inputs: [{name: d, type: bool}]
    outputs: [{name: q, type: bool}]
    instances:
      - {name: r, kind: register, params: {t: tri, init: false}}
      - name: m
        kind: map
        params:
          from: tri
          to: bool
          table:
            - {in: false, out: false}
            - {in: true, out: true}
            - {in: unknown, out: false}
    connections:
      - {from: d, to: r.d}
      - {from: r.q, to: m.a}
      - {from: m.z, to: q}
";

    /// The register at `r` and one more at `x`.
    const MORE: &str = "  - name: more
    summary: A delay at r and a second register at x.
    inputs: [{name: d, type: bool}]
    outputs: [{name: q, type: bool}]
    instances:
      - {name: r, kind: register, params: {t: bool, init: false}}
      - {name: x, kind: register, params: {t: bool, init: false}}
    connections:
      - {from: d, to: r.d}
      - {from: d, to: x.d}
      - {from: r.q, to: q}
";

    /// A top composite whose `g` is `values`' first entry, with the entries `entries`, the
    /// scenario tick `tick` (none when empty) and the properties `properties`.
    fn document(entries: &[&str], values: &str, tick: &str, properties: &str) -> String {
        let base = values.split(", ").next().unwrap_or_default();
        let scenarios = if tick.is_empty() {
            String::new()
        } else {
            format!("  scenarios:\n    - name: one\n      ticks:\n        - {tick}\n")
        };
        format!(
            "\
format: gatter/1
composites:
{entries}composite:
  name: top
  summary: A delay a point varies.
  inputs: [{{name: d, type: bool}}]
  outputs: [{{name: q, type: bool}}]
  instances:
    - {{name: g, kind: {base}}}
  connections:
    - {{from: d, to: g.d}}
    - {{from: g.q, to: q}}
{scenarios}{properties}search:
  mode: exhaustive
  require: []
  points:
    - {{name: k, point: kind, at: g, values: [{values}]}}
",
            entries = entries.concat()
        )
    }

    fn refused_up_front(text: &str) {
        match Search::new(&composite_document(text)) {
            Err(refusal) => assert_eq!(
                (refusal.word, refusal.at.as_str()),
                (RefusalWord::MalformedDocument, "search.points[0].values[1]"),
                "{refusal}"
            ),
            Ok(admitted) => {
                let rows = admitted.run(&Sequential).map(|table| table.rows);
                panic!("the search is admitted; its rows: {rows:?}");
            }
        }
    }

    fn verdicts(text: &str) -> Vec<Verdict> {
        let search = Search::new(&composite_document(text)).unwrap_or_else(|r| panic!("{r}"));
        let table = search.run(&Sequential).expect("the search runs");
        table.rows.iter().map(|row| row.verdict).collect()
    }

    /// The base scenario's `next` names `g/r`; `two` holds its register at `g/s`.
    #[test]
    fn a_kind_point_that_moves_a_state_named_by_next_is_refused_up_front() {
        refused_up_front(&document(
            &[ONE, TWO],
            "one, two",
            "{in: {d: true}, out: {q: false}, next: {g/r: true}}",
            "",
        ));
    }

    /// No `next`; a property reads `g/r.q`, which `two` does not have.
    #[test]
    fn a_kind_point_that_moves_a_port_a_property_reads_is_refused_up_front() {
        refused_up_front(&document(
            &[ONE, TWO],
            "one, two",
            "",
            "  properties:\n    - {name: p, summary: Reads r., invariant: {ne: [g/r.q, absent]}}\n",
        ));
    }

    /// A property reads `g/r.state`, of type bool in `one` and tri in `wide`: the reference
    /// resolves, and `false` would still read, but not with the same type.
    #[test]
    fn a_kind_point_that_changes_the_type_of_a_state_a_property_reads_is_refused_up_front() {
        refused_up_front(&document(
            &[ONE, WIDE],
            "one, wide",
            "",
            "  properties:\n    - {name: p, summary: Reads r., invariant: {ne: [g/r.state, absent]}}\n",
        ));
    }

    /// A tick writes `next`, which names every atom instance with state: `more` brings `g/x`.
    #[test]
    fn a_kind_point_that_brings_a_state_where_next_is_written_is_refused_up_front() {
        refused_up_front(&document(
            &[ONE, MORE],
            "one, more",
            "{in: {d: true}, out: {q: false}, next: {g/r: true}}",
            "",
        ));
    }

    /// No tick writes `next`, so the state of `g/x` is named nowhere: `more` is admitted, and
    /// its row is evaluated, not stillborn.
    #[test]
    fn a_kind_point_that_brings_a_state_no_key_names_runs() {
        assert_eq!(
            verdicts(&document(
                &[ONE, MORE],
                "one, more",
                "{in: {d: true}, out: {q: false}}",
                "  properties:\n    - {name: p, summary: Reads r., invariant: {ne: [g/r.state, absent]}}\n",
            )),
            [Verdict::Passes, Verdict::Passes]
        );
    }
}
