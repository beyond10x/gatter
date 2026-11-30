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
