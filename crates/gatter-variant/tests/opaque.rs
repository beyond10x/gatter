//! Opaque kinds in a search (rule `search`): a kind point exchanges an opaque kind only for an
//! opaque kind with the same outcome names in the same order, and a kind that is not opaque
//! only for one that is not; a failing required property names the answers of its trace.

use gatter_core::{Catalog, Edit, Name, Outcome, RefusalWord, Verdict};
use gatter_variant::{Search, Sequential, search};

use crate::support::{composite_document, spec_composite};

/// One model call whose kind a point varies over `values`, with `entry` added as a composite.
fn ask(values: &str, base: &str, entry: &str) -> String {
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
    - {{name: llm, kind: {base}}}
  connections:
    - {{from: account, to: llm.account}}
    - {{from: llm.outcome, to: outcome}}
{entry}search:
  mode: exhaustive
  require: []
  points:
    - {{name: node, point: kind, at: llm, values: [{values}]}}
"
    )
}

/// A composite with the ports of `llm_node` that is not opaque.
const FAKE: &str = "\
composites:
  - name: fake
    summary: Always an answer.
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
";

/// The kernel's kinds with `llm_node` added as `twin`, its outcomes changed by `change`.
fn with_twin(change: impl FnOnce(&mut Vec<Outcome>)) -> Catalog {
    let mut catalog = Catalog::atoms();
    let mut twin = catalog.get("llm_node").expect("llm_node").clone();
    twin.signature.name = Name::new("twin").expect("a name");
    if let Some(opaque) = twin.signature.opaque.as_mut() {
        change(&mut opaque.outcomes);
    }
    catalog.insert(twin);
    catalog
}

fn refused_at(text: &str, catalog: Catalog, at: &str) {
    match Search::with_atoms(&composite_document(text), catalog) {
        Err(refusal) => assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (RefusalWord::MalformedDocument, at),
            "{}",
            refusal.detail
        ),
        Ok(search) => panic!("admitted with product {}", search.product()),
    }
}

#[test]
fn an_opaque_kind_is_exchanged_only_for_one_with_the_same_outcomes_in_order() {
    let text = ask("llm_node, twin", "llm_node", "");
    if let Err(refusal) = Search::with_atoms(&composite_document(&text), with_twin(|_| {})) {
        panic!("an identical twin is refused: {refusal}");
    }
    refused_at(
        &text,
        with_twin(|outcomes| outcomes.reverse()),
        "search.points[0].values[1]",
    );
    refused_at(
        &text,
        with_twin(|outcomes| {
            outcomes.pop();
        }),
        "search.points[0].values[1]",
    );
    refused_at(
        &text,
        with_twin(|outcomes| {
            if let Some(last) = outcomes.last_mut() {
                last.name = Name::new("failure").expect("a name");
            }
        }),
        "search.points[0].values[1]",
    );
}

#[test]
fn an_opaque_kind_and_a_kind_that_is_not_are_never_exchanged() {
    refused_at(
        &ask("llm_node, fake", "llm_node", FAKE),
        Catalog::atoms(),
        "search.points[0].values[1]",
    );
    refused_at(
        &ask("fake, llm_node", "fake", FAKE),
        Catalog::atoms(),
        "search.points[0].values[1]",
    );
}

/// `spec/examples/llm-route.yaml` searched with no point and `routed_request_is_served`
/// required: the one row fails it with the trace the file's exploration states, the answers
/// under `<path>.oracle` included.
#[test]
fn a_failing_requirement_names_the_answers_of_its_trace() {
    let mut document = spec_composite("examples/llm-route.yaml");
    let trace = document
        .explore
        .as_ref()
        .and_then(|explore| explore.expect.as_ref())
        .and_then(|expect| {
            expect
                .properties
                .iter()
                .find(|result| result.name == "routed_request_is_served")
        })
        .and_then(|result| result.trace.clone())
        .expect("the file states the trace");
    document.search = Some(gatter_core::SearchSection {
        mode: gatter_core::SearchMode::Exhaustive,
        require: vec![Name::new("routed_request_is_served").expect("a name")],
        points: Vec::new(),
        genetic: None,
        expect: None,
    });
    let table = search(&document, &Sequential).expect("the search runs");
    let row = table.rows.first().expect("one row");
    assert_eq!(row.delta, Vec::<Edit>::new());
    assert_eq!(row.verdict, Verdict::FailsProperty);
    assert_eq!(
        row.property.as_ref().map(|failure| failure.trace.clone()),
        Some(trace)
    );
}

/// `search` refuses an `explore` result without `combinations` on a composite with an opaque
/// instance, as `check`, `run` and `explore` do (`spec/meta/refusals.yaml`,
/// `MalformedDocument`).
#[test]
fn search_refuses_an_explore_result_without_combinations() {
    let mut document = spec_composite("examples/llm-route.yaml");
    if let Some(expect) = document
        .explore
        .as_mut()
        .and_then(|explore| explore.expect.as_mut())
    {
        expect.combinations = None;
    }
    document.search = Some(gatter_core::SearchSection {
        mode: gatter_core::SearchMode::Exhaustive,
        require: Vec::new(),
        points: Vec::new(),
        genetic: None,
        expect: None,
    });
    match Search::new(&document) {
        Err(refusal) => assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (RefusalWord::MalformedDocument, "explore.expect")
        ),
        Ok(search) => panic!("admitted with product {}", search.product()),
    }
}
