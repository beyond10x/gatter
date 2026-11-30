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
/// was written: the detail states "more than 4,096" and the point, 40 * 40 * 40 at `k02`). Each
/// point is a `source` point at its gate's input `b`, whose base value is `y`, then 39 other
/// endpoints: a kind value that is not a kind with the ports of `and` is refused up front, and
/// so is a value listed twice in one point, while a source value is first read when its
/// variant is evaluated.
#[test]
fn a_product_past_u64_is_refused_and_states_the_true_product() {
    let mut document = spec_composite("refusals/search-too-large.yaml");
    document.refuse = None;
    if let Some(section) = document.search.as_mut() {
        for point in &mut section.points {
            point.point = gatter_core::PointKind::Source;
            point.at = format!("{}.b", point.at);
            point.values = source_values(40);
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

/// `count` distinct source values for an input driven by `y`: `y`, the base value, then
/// `s1.z`, `s2.z` and so on.
fn source_values(count: usize) -> Vec<String> {
    std::iter::once("y".to_owned())
        .chain((1..count).map(|index| format!("s{index}.z")))
        .collect()
}

/// One point of 4,097 values is one over `search_limit`; one of 4,096 is at it. The point is a
/// `source` point at `g00.b` over distinct endpoints (see [`source_values`]).
#[test]
fn a_product_of_4097_is_refused_and_4096_is_not() {
    let base = spec_composite("refusals/search-too-large.yaml");
    let mut over = base.clone();
    over.refuse = None;
    if let Some(section) = over.search.as_mut() {
        section.points.truncate(1);
        if let Some(first) = section.points.first_mut() {
            first.point = gatter_core::PointKind::Source;
            first.at = "g00.b".to_owned();
            first.values = source_values(4097);
        }
    }
    let mut at = over.clone();
    if let Some(first) = at.search.as_mut().and_then(|s| s.points.first_mut()) {
        first.values = source_values(4096);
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
        bt_refused(&bt_point("d", decorator, "decorator, sequence")),
        at(1)
    );
    assert_eq!(
        bt_refused(&bt_point("d", decorator, "decorator, decorator, sequence")),
        at(1),
        "a value listed twice is refused at its second occurrence, before its kind is read"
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

/// Adversarial cases against the rules `prng`, `genetic` and `front` of
/// `spec/meta/semantics.yaml`: the generator against a reference written here from the
/// constants the rule states, the genetic search against a model written here from the rule
/// text alone, and fronts whose members were worked out by hand.
mod genetic_rules {
    use std::collections::BTreeMap;

    use gatter_core::{
        CompositeDocument, Edit, FrontMember, GeneticExpect, KpiBetter, Name, SearchResultRow,
        Verdict,
    };
    use gatter_variant::{Prng, Search, Sequential, Variant, genetic, search};

    use crate::genetic::ladder;
    use crate::support::{Recording, Threaded, composite_document, spec_composite};

    /// SplitMix64 as rule `prng` states it, and `below` with `2^64 mod n` taken in 128 bits.
    struct Reference(u64);

    impl Reference {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }

        fn below(&mut self, n: u64) -> u64 {
            assert!(n >= 1, "rule `prng` defines below(n) for n at least 1");
            let m = u64::try_from((1_u128 << 64) % u128::from(n)).expect("below n");
            loop {
                let draw = self.next();
                if draw >= m {
                    return draw % n;
                }
            }
        }

        fn index(&mut self, n: usize) -> usize {
            usize::try_from(self.below(n as u64)).expect("fits")
        }

        fn chance(&mut self, percent: u64) -> bool {
            self.below(100) < percent
        }
    }

    #[test]
    fn splitmix64_equals_the_reference_over_many_draws_and_the_wrap() {
        for seed in [
            0,
            1,
            7,
            0x9E37_79B9_7F4A_7C15,
            u64::MAX,
            u64::MAX - 0x9E37_79B9_7F4A_7C14,
        ] {
            let mut prng = Prng::new(seed);
            let mut reference = Reference(seed);
            for draw in 0..4096 {
                assert_eq!(
                    prng.next_u64(),
                    reference.next(),
                    "seed {seed}, draw {draw}"
                );
            }
        }
        let mut zero = Reference(0);
        let first: Vec<u64> = (0..4).map(|_| zero.next()).collect();
        assert_eq!(
            first,
            [
                0xE220_A839_7B1D_CDAF,
                0x6E78_9E6A_A1B9_65F4,
                0x06C4_5D18_8009_454F,
                0xF88B_B8A8_724C_81EC
            ],
            "the reference gives the outputs rule `prng` publishes"
        );
    }

    /// `below(n)` gives the reference's value and takes the reference's number of draws, for
    /// n of 1, small, a power of two, and near 2^64 where most draws are rejected.
    #[test]
    fn below_takes_the_draws_of_the_reference_at_every_n() {
        let ns = [
            1,
            2,
            3,
            100,
            1 << 32,
            (1 << 63) - 1,
            1 << 63,
            (1 << 63) + 1,
            u64::MAX - 1,
            u64::MAX,
        ];
        for n in ns {
            for seed in 0..200 {
                let mut prng = Prng::new(seed);
                let mut reference = Reference(seed);
                for call in 0..8 {
                    assert_eq!(
                        prng.below(n),
                        reference.below(n),
                        "n {n}, seed {seed}, call {call}"
                    );
                }
                assert_eq!(
                    prng.next_u64(),
                    reference.next(),
                    "n {n}, seed {seed}: draws"
                );
            }
        }
        let mut prng = Prng::new(5);
        let mut reference = Reference(5);
        for _ in 0..1000 {
            assert!(!prng.chance(0));
            assert!(!reference.chance(0));
        }
        for _ in 0..1000 {
            assert!(prng.chance(100));
            assert!(reference.chance(100));
        }
        assert_eq!(prng.next_u64(), reference.next(), "a chance is one draw");
        let mut zero = Prng::new(1);
        let _ = zero.below(0);
    }

    /// The genetic search of rule `genetic`, written from the rule text: batches of deltas
    /// evaluated, and the result.
    struct Model {
        search: Search,
        points: Vec<(Name, Vec<String>)>,
        better: Vec<KpiBetter>,
        rows: BTreeMap<Vec<usize>, SearchResultRow>,
        batches: Vec<Vec<Vec<Edit>>>,
    }

    fn passing(row: &SearchResultRow) -> Option<Vec<f64>> {
        (row.verdict == Verdict::Passes).then(|| {
            row.kpis
                .as_ref()
                .expect("a passing row has KPIs")
                .iter()
                .map(|(_, value)| value.get())
                .collect()
        })
    }

    fn dominates(better: &[KpiBetter], x: &[f64], y: &[f64]) -> bool {
        let mut strictly = false;
        for ((direction, x), y) in better.iter().zip(x).zip(y) {
            let (not_worse, better_here) = match direction {
                KpiBetter::Lower => (x <= y, x < y),
                KpiBetter::Higher => (x >= y, x > y),
            };
            if !not_worse {
                return false;
            }
            strictly |= better_here;
        }
        strictly
    }

    /// Non-dominated sorting by peeling layers; the rest after the last layer.
    fn ranks(better: &[KpiBetter], vectors: &[Option<Vec<f64>>]) -> Vec<usize> {
        let mut rank: Vec<Option<usize>> = vec![None; vectors.len()];
        let mut remaining: Vec<usize> = (0..vectors.len())
            .filter(|index| vectors[*index].is_some())
            .collect();
        let mut layer_rank = 0;
        while !remaining.is_empty() {
            let layer: Vec<usize> = remaining
                .iter()
                .copied()
                .filter(|&member| {
                    !remaining.iter().any(|&other| {
                        other != member
                            && dominates(
                                better,
                                vectors[other].as_ref().expect("passes"),
                                vectors[member].as_ref().expect("passes"),
                            )
                    })
                })
                .collect();
            for member in &layer {
                rank[*member] = Some(layer_rank);
            }
            remaining.retain(|member| !layer.contains(member));
            layer_rank += 1;
        }
        rank.into_iter()
            .map(|rank| rank.unwrap_or(layer_rank))
            .collect()
    }

    impl Model {
        fn new(document: &CompositeDocument) -> Self {
            let section = document.search.as_ref().expect("a search");
            Self {
                search: Search::new(document).expect("the search is admitted"),
                points: section
                    .points
                    .iter()
                    .map(|point| (point.name.clone(), point.values.clone()))
                    .collect(),
                better: document
                    .composite
                    .kpis
                    .iter()
                    .map(|kpi| kpi.better.expect("better"))
                    .collect(),
                rows: BTreeMap::new(),
                batches: Vec::new(),
            }
        }

        fn delta(&self, genome: &[usize]) -> Vec<Edit> {
            self.points
                .iter()
                .zip(genome)
                .filter(|((_, values), choice)| values[**choice] != values[0])
                .map(|((name, values), choice)| Edit {
                    point: name.clone(),
                    value: values[*choice].clone(),
                })
                .collect()
        }

        fn evaluate(&mut self, batch: &[Vec<usize>]) {
            if batch.is_empty() {
                return;
            }
            self.batches
                .push(batch.iter().map(|genome| self.delta(genome)).collect());
            for genome in batch {
                let result = self.search.evaluate(&Variant {
                    index: 0,
                    delta: self.delta(genome),
                });
                let row = result.row.expect("no variant refuses the search");
                self.rows.insert(genome.clone(), row);
            }
        }

        fn stillborn(&self, genome: &[usize]) -> bool {
            self.rows[genome].verdict == Verdict::Stillborn
        }

        fn ranks_of(&self, members: &[Vec<usize>]) -> Vec<usize> {
            let vectors: Vec<Option<Vec<f64>>> = members
                .iter()
                .map(|genome| passing(&self.rows[genome]))
                .collect();
            ranks(&self.better, &vectors)
        }

        fn parent(prng: &mut Reference, ranks: &[usize]) -> usize {
            let first = prng.index(ranks.len());
            let second = prng.index(ranks.len());
            match ranks[first].cmp(&ranks[second]) {
                std::cmp::Ordering::Less => first,
                std::cmp::Ordering::Greater => second,
                std::cmp::Ordering::Equal => first.min(second),
            }
        }

        fn run(
            mut self,
            (seed, population, generations, crossover, mutation): (u64, usize, u64, u64, u64),
        ) -> (GeneticExpect, Vec<Vec<Vec<Edit>>>) {
            let counts: Vec<usize> = self.points.iter().map(|(_, values)| values.len()).collect();
            let variants = counts
                .iter()
                .fold(1_u128, |product, count| product * *count as u128);
            let size = usize::try_from(variants.min(population as u128)).expect("fits");
            let mut prng = Reference(seed);
            let mut first: Vec<Vec<usize>> = vec![vec![0; counts.len()]];
            while first.len() < size {
                let genome: Vec<usize> = counts.iter().map(|count| prng.index(*count)).collect();
                if !first.contains(&genome) {
                    first.push(genome);
                }
            }
            self.evaluate(&first);
            let mut members: Vec<Vec<usize>> = first
                .into_iter()
                .filter(|genome| !self.stillborn(genome))
                .collect();
            let movable: Vec<usize> = (0..counts.len()).filter(|p| counts[*p] >= 2).collect();
            for _ in 0..generations {
                let ranks = self.ranks_of(&members);
                let mut children: Vec<Vec<usize>> = Vec::new();
                for _ in 0..size {
                    let first = members[Self::parent(&mut prng, &ranks)].clone();
                    let second = members[Self::parent(&mut prng, &ranks)].clone();
                    let mut child = if prng.chance(crossover) {
                        (0..counts.len())
                            .map(|point| {
                                if prng.below(2) == 0 {
                                    first[point]
                                } else {
                                    second[point]
                                }
                            })
                            .collect()
                    } else {
                        first
                    };
                    if prng.chance(mutation) && !movable.is_empty() {
                        let point = movable[prng.index(movable.len())];
                        let value = prng.index(counts[point] - 1);
                        child[point] = if value < child[point] {
                            value
                        } else {
                            value + 1
                        };
                    }
                    children.push(child);
                }
                let mut fresh: Vec<Vec<usize>> = Vec::new();
                for child in &children {
                    if !self.rows.contains_key(child) && !fresh.contains(child) {
                        fresh.push(child.clone());
                    }
                }
                self.evaluate(&fresh);
                let mut pool: Vec<Vec<usize>> = Vec::new();
                for genome in members.iter().chain(&children) {
                    if !pool.contains(genome) {
                        pool.push(genome.clone());
                    }
                }
                pool.retain(|genome| !self.stillborn(genome));
                let ranks = self.ranks_of(&pool);
                let mut order: Vec<usize> = (0..pool.len()).collect();
                order.sort_by_key(|index| ranks[*index]);
                members = order
                    .into_iter()
                    .take(size)
                    .map(|index| pool[index].clone())
                    .collect();
            }
            let vectors: Vec<(&SearchResultRow, Vec<f64>)> = self
                .rows
                .values()
                .filter_map(|row| passing(row).map(|vector| (row, vector)))
                .collect();
            let front = vectors
                .iter()
                .filter(|(_, vector)| {
                    !vectors
                        .iter()
                        .any(|(_, other)| dominates(&self.better, other, vector))
                })
                .map(|(row, _)| FrontMember {
                    delta: row.delta.clone(),
                    kpis: row.kpis.clone().expect("kpis"),
                })
                .collect();
            let stillborn = self
                .rows
                .values()
                .filter(|row| row.verdict == Verdict::Stillborn)
                .count();
            (
                GeneticExpect {
                    seed,
                    evaluated: self.rows.len() as u64,
                    stillborn: stillborn as u64,
                    front,
                },
                self.batches,
            )
        }
    }

    fn genetic_text(parameters: (u64, usize, u64, u64, u64)) -> String {
        let (seed, population, generations, crossover, mutation) = parameters;
        format!(
            "{{seed: {seed}, population: {population}, generations: {generations}, crossover: {crossover}, mutation: {mutation}}}"
        )
    }

    fn agrees_with_the_model(
        document: &CompositeDocument,
        parameters: (u64, usize, u64, u64, u64),
    ) {
        let (expected, batches) = Model::new(document).run(parameters);
        let recording = Recording::default();
        let result = genetic(document, None, &recording).expect("the search runs");
        let recorded: Vec<Vec<Vec<Edit>>> = recording
            .batches
            .borrow()
            .iter()
            .filter(|batch| !batch.is_empty())
            .cloned()
            .collect();
        assert_eq!(
            recorded.len(),
            batches.len(),
            "{parameters:?}: the number of batches"
        );
        for (index, (got, want)) in recorded.iter().zip(&batches).enumerate() {
            assert_eq!(got, want, "{parameters:?}: batch {index}");
        }
        assert_eq!(result, expected, "{parameters:?}");
    }

    /// Rule `genetic`, draw by draw: the batches handed to the executor and the result equal
    /// those of the model, for the defaults, crossover and mutation at 0 and 100 percent, a
    /// population of 2, and seeds at both ends.
    #[test]
    fn the_genetic_search_draws_as_the_rule_states() {
        for parameters in [
            (3, 8, 40, 80, 30),
            (17, 6, 50, 100, 100),
            (0, 2, 60, 0, 100),
            (42, 5, 60, 50, 0),
            (u64::MAX, 16, 20, 80, 30),
            (9, 3, 80, 100, 0),
        ] {
            let document = ladder(5, true, &genetic_text(parameters));
            agrees_with_the_model(&document, parameters);
        }
    }

    /// The same, where some points have one value only: a mutation draws the k-th of the
    /// points with two values or more, in point order.
    #[test]
    fn a_mutation_draws_among_the_points_with_two_values_only() {
        for parameters in [(4, 6, 60, 50, 100), (11, 4, 60, 0, 100)] {
            let mut document = ladder(5, true, &genetic_text(parameters));
            let section = document.search.as_mut().expect("a search");
            section.points[0].values.truncate(1);
            section.points[2].values.truncate(1);
            section.points[3].values = vec!["or".to_owned(), "xor".to_owned()];
            agrees_with_the_model(&document, parameters);
        }
    }

    /// Rule `genetic`: "the output is byte-identical for every thread count".
    #[test]
    fn the_genetic_result_is_the_same_on_1_2_3_4_and_8_threads() {
        for parameters in [(3, 8, 30, 80, 30), (77, 5, 40, 100, 100)] {
            let document = ladder(5, true, &genetic_text(parameters));
            let one = format!(
                "{:?}",
                genetic(&document, None, &Threaded(1)).expect("runs")
            );
            for threads in [2, 3, 4, 8] {
                let many = format!(
                    "{:?}",
                    genetic(&document, None, &Threaded(threads)).expect("runs")
                );
                assert_eq!(one, many, "{parameters:?} on {threads} threads");
            }
        }
    }

    /// Rule `front`: every member of a genetic front, under any seed, is a variant of the
    /// exhaustive table with the same KPIs, and no variant that passes in the table dominates
    /// it unless the search never met that variant; the members do not dominate each other.
    #[test]
    fn every_seed_gives_a_front_no_member_of_which_is_dominated_by_another() {
        let base = ladder(5, true, "{population: 6, generations: 10}");
        let table = search(&base, &Sequential).expect("the exhaustive search runs");
        let better: Vec<KpiBetter> = base
            .composite
            .kpis
            .iter()
            .map(|kpi| kpi.better.expect("better"))
            .collect();
        for seed in [0, 1, 2, 3, 1234, u64::MAX] {
            let result = genetic(&base, Some(seed), &Sequential).expect("runs");
            assert_eq!(result.seed, seed);
            for member in &result.front {
                let row = table
                    .rows
                    .iter()
                    .find(|row| row.delta == member.delta)
                    .expect("a front member is a variant");
                assert_eq!(row.verdict, Verdict::Passes);
                assert_eq!(row.kpis.as_ref(), Some(&member.kpis));
                for other in &result.front {
                    assert!(
                        !dominates(&better, &other.kpis.vector(), &member.kpis.vector()),
                        "seed {seed}: {other:?} dominates {member:?}"
                    );
                }
            }
        }
    }

    /// Two gates `g` and `h` in series with kind points over [and, or, xor] and [and, or], no
    /// scenario, so every variant passes: cost and, or 1, xor 2 (`{cost}` lower or higher);
    /// rate and, or 0.5, xor 0.75 (`{rate}`).
    fn pair(cost: &str, rate: &str, genetic: &str, points: &str) -> CompositeDocument {
        composite_document(&format!(
            "\
format: gatter/1
composite:
  name: pair
  summary: Two gates in series.
  inputs: [{{name: x, type: bool}}, {{name: y, type: bool}}]
  outputs: [{{name: z, type: bool}}]
  instances:
    - {{name: g, kind: and, params: {{t: bool}}}}
    - {{name: h, kind: and, params: {{t: bool}}}}
  connections:
    - {{from: x, to: g.a}}
    - {{from: y, to: g.b}}
    - {{from: g.z, to: h.a}}
    - {{from: y, to: h.b}}
    - {{from: h.z, to: z}}
  structure:
    series: [g, h]
  kpis:
    - {{name: cost, unit: units, better: {cost}, compose: additive, figures: {{and: 1, or: 1, xor: 2}}}}
    - {{name: rate, unit: probability, better: {rate}, compose: reliability, figures: {{and: 0.5, or: 0.5, xor: 0.75}}}}
search:
  mode: exhaustive
  require: []
  points:{points}  genetic: {genetic}
"
        ))
    }

    const TWO_POINTS: &str = "\n    - {name: kg, point: kind, at: g, values: [and, or, xor]}\n    - {name: kh, point: kind, at: h, values: [and, or]}\n";

    fn edit(point: &str, value: &str) -> Edit {
        Edit {
            point: Name::new(point).expect("a name"),
            value: value.to_owned(),
        }
    }

    fn deltas(front: &[FrontMember]) -> Vec<Vec<Edit>> {
        front.iter().map(|member| member.delta.clone()).collect()
    }

    /// Rule `front`, worked by hand. The variants in order: (and, and), (and, or), (or, and),
    /// (or, or) have cost 2, rate 0.25; (xor, and), (xor, or) cost 3, rate 0.375. Equal vectors
    /// all stay; `better` decides per KPI; the front is in the order of the variants; the
    /// genetic front equals it once every variant is met.
    #[test]
    fn ties_directions_and_order_of_the_front() {
        let cheap = vec![
            vec![],
            vec![edit("kh", "or")],
            vec![edit("kg", "or")],
            vec![edit("kg", "or"), edit("kh", "or")],
        ];
        let sure = vec![
            vec![edit("kg", "xor")],
            vec![edit("kg", "xor"), edit("kh", "or")],
        ];
        for (cost, rate, expected) in [
            ("lower", "higher", [cheap.clone(), sure.clone()].concat()),
            ("lower", "lower", cheap.clone()),
            ("higher", "higher", sure.clone()),
            ("higher", "lower", [cheap.clone(), sure.clone()].concat()),
        ] {
            for genetic_parameters in [
                "{population: 6, generations: 1}",
                "{seed: 5, population: 2, generations: 40}",
            ] {
                let document = pair(cost, rate, genetic_parameters, TWO_POINTS);
                let table = search(&document, &Sequential).expect("runs");
                let front = table.front.expect("a front");
                assert_eq!(
                    deltas(&front),
                    expected,
                    "{cost}, {rate}: the exhaustive front"
                );
                let found = genetic(&document, None, &Sequential).expect("runs");
                if found.evaluated == 6 {
                    assert_eq!(found.front, front, "{cost}, {rate}, {genetic_parameters}");
                }
                assert_eq!(found.stillborn, 0);
            }
        }
    }

    /// Rule `genetic` over a space of one variant, and over points that each have one value:
    /// N is 1, the base is the population, nothing new is ever drawn.
    #[test]
    fn a_space_of_one_variant_gives_the_base_as_its_front() {
        for points in [
            "\n    - {name: kg, point: kind, at: g, values: [and]}\n",
            "\n    - {name: kg, point: kind, at: g, values: [and]}\n    - {name: kh, point: kind, at: h, values: [and]}\n",
            " []\n",
        ] {
            let document = pair(
                "lower",
                "higher",
                "{population: 4, generations: 5, crossover: 100, mutation: 100}",
                points,
            );
            let recording = Recording::default();
            let result = genetic(&document, None, &recording).expect("runs");
            assert_eq!(result.evaluated, 1, "{points}");
            assert_eq!(result.stillborn, 0);
            assert_eq!(deltas(&result.front), [Vec::<Edit>::new()]);
            let batches = recording.batches.borrow();
            let non_empty: Vec<_> = batches.iter().filter(|batch| !batch.is_empty()).collect();
            assert_eq!(non_empty, [&vec![Vec::<Edit>::new()]]);
        }
    }

    /// Rule `genetic`: when the population is the whole space every genome is met in the first
    /// batch, so the front is the exhaustive front for any seed, here over 81 variants.
    #[test]
    fn a_population_the_size_of_the_space_reaches_the_exhaustive_front() {
        let document = ladder(4, false, "{population: 81, generations: 1}");
        let table = search(&document, &Sequential).expect("runs");
        for seed in [0, 5, u64::MAX] {
            let result = genetic(&document, Some(seed), &Sequential).expect("runs");
            assert_eq!(result.evaluated, 81);
            assert_eq!(Some(result.front), table.front.clone(), "seed {seed}");
        }
    }

    /// The example's claim: its 12 variants with a population of 12; any population of 12 or
    /// more meets every variant at once, for every seed.
    #[test]
    fn the_example_meets_every_variant_with_a_larger_population() {
        let mut document = spec_composite("examples/kpi.yaml");
        let expected_front = document
            .search
            .as_ref()
            .and_then(|search| search.expect.as_ref())
            .and_then(|expect| expect.front.clone())
            .expect("a front");
        if let Some(genetic) = document
            .search
            .as_mut()
            .and_then(|search| search.genetic.as_mut())
        {
            genetic.population = Some(40);
            genetic.expect = None;
        }
        for seed in [0, 1, 2, 3, 4] {
            let result = genetic(&document, Some(seed), &Sequential).expect("runs");
            assert_eq!((result.evaluated, result.stillborn), (12, 6), "seed {seed}");
            assert_eq!(result.front, expected_front, "seed {seed}");
        }
    }
}

/// Adversarial cases against rule `genetic` where its space differs from the exhaustive one:
/// past `search_limit`, past `u64`, past `flatten_limit`, and with no variant that passes.
mod genetic_space {
    use gatter_core::{RefusalWord, Verdict};
    use gatter_variant::{SearchError, Sequential, genetic, search};

    use crate::genetic::ladder;
    use crate::support::{Recording, Threaded, composite_document, spec_composite, spec_text};

    /// Rule `genetic`: "it does not hold the product to `search_limit`". 3^8 = 6,561 variants
    /// refuse the exhaustive search and not the genetic one, which gives the same bytes on 1
    /// and 4 threads and evaluates at most `population` x (`generations` + 1).
    #[test]
    fn a_space_past_search_limit_is_searched_genetically() {
        let document = ladder(8, true, "{seed: 2, population: 6, generations: 12}");
        match search(&document, &Sequential) {
            Err(SearchError::Refused(refusal)) => {
                assert_eq!(refusal.word, RefusalWord::SearchTooLarge);
            }
            other => panic!("the exhaustive search must refuse: {other:?}"),
        }
        let one = genetic(&document, None, &Threaded(1)).expect("the genetic search runs");
        let four = genetic(&document, None, &Threaded(4)).expect("the genetic search runs");
        assert_eq!(format!("{one:?}"), format!("{four:?}"));
        assert!(one.evaluated <= 6 * 13, "{}", one.evaluated);
        assert!(!one.front.is_empty());
    }

    /// 3^45 variants are more than `u64` holds; the genetic search counts them only up to the
    /// population and runs.
    #[test]
    fn a_space_past_u64_is_searched_genetically() {
        let document = ladder(45, false, "{seed: 1, population: 4, generations: 3}");
        let result = genetic(&document, None, &Sequential).expect("the genetic search runs");
        assert!(result.evaluated <= 16, "{}", result.evaluated);
        assert!(result.evaluated >= 4, "{}", result.evaluated);
    }

    /// Rule `genetic` and `CircuitTooLarge`: a variant of a batch the search is about to
    /// evaluate that passes `flatten_limit` refuses the whole search, before that batch is
    /// handed to the executor. The space is the base (2 atoms) and `g` as d16 (65,537 atoms),
    /// so the first batch holds both.
    #[test]
    fn a_variant_past_flatten_limit_refuses_the_genetic_search() {
        let mut text = spec_text("refusals/search-circuit-too-large.yaml");
        let cut = text.find("\nrefuse:").expect("a refuse key");
        text.truncate(cut + 1);
        let text = text
            .replace(
                "    connections: [{from: x, to: n.a}, {from: n.z, to: y}]\n",
                "    connections: [{from: x, to: n.a}, {from: n.z, to: y}]\n    structure: n\n",
            )
            .replace(
                "    connections: [{from: x, to: a.x}, {from: a.y, to: b.x}, {from: b.y, to: y}]\n",
                "    connections: [{from: x, to: a.x}, {from: a.y, to: b.x}, {from: b.y, to: y}]\n    structure: {series: [a, b]}\n",
            )
            .replace(
                "    - {from: extra.z, to: y}\n",
                "    - {from: extra.z, to: y}\n  structure: {series: [g, extra]}\n  kpis:\n    - {name: cost, unit: units, better: lower, compose: additive, figures: {not: 1}}\n",
            );
        let document = composite_document(&text);
        let recording = Recording::default();
        match genetic(&document, None, &recording) {
            Err(SearchError::Refused(refusal)) => {
                assert_eq!(
                    (refusal.word, refusal.at.as_str()),
                    (RefusalWord::CircuitTooLarge, "swap"),
                    "{refusal}"
                );
                assert!(refusal.detail.contains("k: d16"), "{refusal}");
            }
            other => panic!("the genetic search must refuse: {other:?}"),
        }
        assert!(
            recording.batches.borrow().is_empty(),
            "a batch was evaluated: {:?}",
            recording.batches.borrow()
        );
    }

    /// Rule `front`: "With no variant that passes it is `[]`", for both searches; an
    /// `out-of-bounds` variant is on no front.
    #[test]
    fn no_variant_that_passes_gives_an_empty_front() {
        let mut document = spec_composite("examples/kpi.yaml");
        if let Some(rate) = document
            .composite
            .kpis
            .iter_mut()
            .find(|kpi| kpi.name == "rate")
        {
            rate.min = gatter_core::Number::new(0.9);
        }
        if let Some(section) = document.search.as_mut() {
            section.expect = None;
            if let Some(genetic) = section.genetic.as_mut() {
                genetic.expect = None;
            }
        }
        let table = search(&document, &Sequential).expect("runs");
        assert!(table.rows.iter().all(|row| row.verdict != Verdict::Passes));
        assert_eq!(table.front, Some(Vec::new()));
        let result = genetic(&document, None, &Sequential).expect("runs");
        assert_eq!(result.front, []);
        assert_eq!((result.evaluated, result.stillborn), (12, 6));
    }
}
