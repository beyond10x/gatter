//! What a search refuses before any variant is evaluated: `SearchTooLarge` over the limit, a
//! base composite `check` refuses, and points or `require` that do not fit the base.

use gatter_core::{Command, RefusalWord, SEARCH_LIMIT};
use gatter_variant::{Search, SearchError, search};

use crate::support::{Counting, composite_document, spec_composite, spec_text};

/// The search of `text` with a counting executor: its refusal, and the variants evaluated.
fn refused(text: &str) -> ((RefusalWord, String), usize) {
    let counting = Counting::default();
    match search(&composite_document(text), &counting) {
        Err(SearchError::Refused(refusal)) => {
            ((refusal.word, refusal.at), counting.evaluated.get())
        }
        other => panic!("not refused: {other:?}"),
    }
}

/// `spec/examples/confirm.yaml` with `from` replaced by `to`, which must occur once.
fn confirm_with(from: &str, to: &str) -> String {
    let text = spec_text("examples/confirm.yaml");
    assert_eq!(text.matches(from).count(), 1, "{from:?} occurs once");
    text.replace(from, to)
}

#[test]
fn refusals_search_too_large_is_refused_before_any_variant_is_evaluated() {
    let document = spec_composite("refusals/search-too-large.yaml");
    let expected = document
        .refuse
        .clone()
        .expect("a refusal document names its refusal");
    assert_eq!(expected.command, Command::Search);
    let counting = Counting::default();
    match search(&document, &counting) {
        Err(SearchError::Refused(refusal)) => assert_eq!(
            (refusal.word, refusal.at),
            (expected.word, expected.at),
            "{}",
            refusal.detail
        ),
        other => panic!("search admits spec/refusals/search-too-large.yaml: {other:?}"),
    }
    assert_eq!(
        (counting.batches.get(), counting.evaluated.get()),
        (0, 0),
        "a variant was evaluated before the refusal"
    );
}

/// `search` refuses `spec/<path>` with the word and place its `refuse` names, before any
/// variant is evaluated; gives the refusal.
fn refused_before_any_variant(path: &str) -> gatter_core::Refusal {
    let document = spec_composite(path);
    let expected = document
        .refuse
        .clone()
        .expect("a refusal document names its refusal");
    assert_eq!(expected.command, Command::Search);
    let counting = Counting::default();
    let refusal = match search(&document, &counting) {
        Err(SearchError::Refused(refusal)) => refusal,
        other => panic!("search admits spec/{path}: {other:?}"),
    };
    assert_eq!(
        (refusal.word, refusal.at.as_str()),
        (expected.word, expected.at.as_str()),
        "{refusal}"
    );
    assert_eq!(
        (counting.batches.get(), counting.evaluated.get()),
        (0, 0),
        "a variant was evaluated before the refusal"
    );
    refusal
}

/// Rule `search`: the variant that gives `g` the entry d16 has 65,537 atom instances, so the
/// search is refused at the top composite, the detail naming the variant's delta.
#[test]
fn refusals_search_circuit_too_large_names_the_delta_of_its_variant() {
    let refusal = refused_before_any_variant("refusals/search-circuit-too-large.yaml");
    assert!(
        refusal.detail.contains("more than 65,536") && refusal.detail.contains("k: d16"),
        "{refusal}"
    );
}

#[test]
fn refusals_kind_point_params_is_refused_before_any_variant_is_evaluated() {
    refused_before_any_variant("refusals/kind-point-params.yaml");
}

/// Rule `search`: `renamed` holds its opaque instance at `model`, not at `llm`, so the base
/// scenario's `oracle` key `g/llm` does not resolve with it; refused at the value.
#[test]
fn refusals_kind_point_oracles_is_refused_before_any_variant_is_evaluated() {
    let refusal = refused_before_any_variant("refusals/kind-point-oracles.yaml");
    assert!(
        refusal
            .detail
            .contains("the opaque instances at or below `g` are [g/model], not [g/llm]"),
        "{refusal}"
    );
}

/// Rule `search`: `two` holds its register at `s`, not at `r`, so the base scenario's `next` key
/// `g/r` does not resolve with it; refused at the value.
#[test]
fn refusals_kind_point_state_is_refused_before_any_variant_is_evaluated() {
    let refusal = refused_before_any_variant("refusals/kind-point-state.yaml");
    assert!(
        refusal
            .detail
            .contains("the atom instances with state at or below `g` are [g/s], not [g/r]"),
        "{refusal}"
    );
}

#[test]
fn a_product_at_the_limit_is_not_refused() {
    let document = spec_composite("refusals/search-too-large.yaml");
    let mut at_limit = document.clone();
    if let Some(search) = at_limit.search.as_mut() {
        search.points.pop();
    }
    let search = Search::new(&at_limit).unwrap_or_else(|refusal| panic!("{refusal}"));
    assert_eq!(search.product(), SEARCH_LIMIT);
    assert!(Search::new(&document).is_err());
}

#[test]
fn a_base_composite_check_refuses_is_refused_with_that_refusal() {
    let text = confirm_with("{from: ack, to: both.b}", "{from: ack, to: both.c}");
    assert_eq!(
        refused(&text),
        ((RefusalWord::UnknownPort, "confirm/both.c".to_owned()), 0)
    );
}

#[test]
fn a_point_at_an_unknown_instance_is_unknown_instance() {
    let text = confirm_with("at: both\n", "at: bath\n");
    assert_eq!(
        refused(&text),
        ((RefusalWord::UnknownInstance, "confirm/bath".to_owned()), 0)
    );
}

#[test]
fn a_point_at_an_unknown_port_is_unknown_port() {
    let text = confirm_with("at: both.a\n", "at: both.c\n");
    assert_eq!(
        refused(&text),
        ((RefusalWord::UnknownPort, "confirm/both.c".to_owned()), 0)
    );
}

#[test]
fn a_source_point_at_an_output_is_unknown_port() {
    let text = confirm_with("at: both.a\n", "at: both.z\n");
    assert_eq!(
        refused(&text),
        ((RefusalWord::UnknownPort, "confirm/both.z".to_owned()), 0)
    );
}

#[test]
fn a_first_value_that_is_not_the_base_is_malformed() {
    let kind = confirm_with("values: [and, or]", "values: [or, and]");
    assert_eq!(
        refused(&kind),
        (
            (
                RefusalWord::MalformedDocument,
                "search.points[0].values[0]".to_owned()
            ),
            0
        )
    );
    let source = confirm_with(
        "values: [held.q, req, ctl.fire]",
        "values: [req, held.q, ctl.fire]",
    );
    assert_eq!(
        refused(&source),
        (
            (
                RefusalWord::MalformedDocument,
                "search.points[1].values[0]".to_owned()
            ),
            0
        )
    );
}

#[test]
fn an_unknown_required_property_is_malformed() {
    let text = confirm_with("require: [fire_needs_ack]", "require: [fire_needs_nothing]");
    assert_eq!(
        refused(&text),
        (
            (
                RefusalWord::MalformedDocument,
                "search.require[0]".to_owned()
            ),
            0
        )
    );
}
