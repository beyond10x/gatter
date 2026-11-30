//! The up-front refusals of rule `search` (`spec/meta/semantics.yaml`): points at one place,
//! kind values that do not fit, the running product past `search_limit`, the base's input
//! combinations past `explore_input_limit`, and a variant's exploration past
//! `explore_state_limit`.

use gatter_core::{Edit, Name, RefusalWord};
use gatter_variant::{Search, SearchError, Variant, search};

use crate::support::{Counting, composite_document, spec_composite, spec_text};

/// The search of `text` with a counting executor: its refusal with its detail, and the
/// variants evaluated.
fn refused(text: &str) -> ((RefusalWord, String), String, usize) {
    let counting = Counting::default();
    match search(&composite_document(text), &counting) {
        Err(SearchError::Refused(refusal)) => (
            (refusal.word, refusal.at),
            refusal.detail,
            counting.evaluated.get(),
        ),
        other => panic!("not refused: {other:?}"),
    }
}

/// `spec/examples/confirm.yaml` with `from` replaced by `to`, which must occur once.
fn confirm_with(from: &str, to: &str) -> String {
    let text = spec_text("examples/confirm.yaml");
    assert_eq!(text.matches(from).count(), 1, "{from:?} occurs once");
    text.replace(from, to)
}

const SOURCE_POINT: &str = "    - name: gate_a_source\n      point: source\n      at: both.a\n      values: [held.q, req, ctl.fire]\n";

fn malformed(at: &str) -> (RefusalWord, String) {
    (RefusalWord::MalformedDocument, at.to_owned())
}

#[test]
fn a_second_source_point_at_one_input_is_malformed_at_the_later_point() {
    let text = confirm_with(
        SOURCE_POINT,
        &format!(
            "{SOURCE_POINT}    - name: gate_a_again\n      point: source\n      at: both.a\n      values: [held.q, req]\n"
        ),
    );
    let (refusal, _, evaluated) = refused(&text);
    assert_eq!((refusal, evaluated), (malformed("search.points[2]"), 0));
}

#[test]
fn a_second_kind_point_at_one_instance_is_malformed_at_the_later_point() {
    let text = confirm_with(
        SOURCE_POINT,
        &format!(
            "{SOURCE_POINT}    - name: gate_kind_again\n      point: kind\n      at: both\n      values: [and, or]\n"
        ),
    );
    let (refusal, _, evaluated) = refused(&text);
    assert_eq!((refusal, evaluated), (malformed("search.points[2]"), 0));
}

#[test]
fn a_kind_value_with_other_ports_is_malformed_at_that_value() {
    let not = confirm_with("values: [and, or]", "values: [and, or, not]");
    let (refusal, _, evaluated) = refused(&not);
    assert_eq!(
        (refusal, evaluated),
        (malformed("search.points[0].values[2]"), 0)
    );
    let register = confirm_with("values: [and, or]", "values: [and, register, or]");
    assert_eq!(
        refused(&register).0,
        malformed("search.points[0].values[1]")
    );
}

#[test]
fn an_unknown_kind_value_is_malformed_at_that_value() {
    for value in ["nand", "Not-A-Name"] {
        let text = confirm_with("values: [and, or]", &format!("values: [and, or, {value}]"));
        assert_eq!(refused(&text).0, malformed("search.points[0].values[2]"));
    }
}

#[test]
fn search_too_large_names_the_limit_and_the_point_where_the_product_passed_it() {
    let document = spec_composite("refusals/search-too-large.yaml");
    match Search::new(&document) {
        Ok(search) => panic!("admitted with product {}", search.product()),
        Err(refusal) => {
            assert_eq!(
                (refusal.word, refusal.at.as_str()),
                (RefusalWord::SearchTooLarge, "wide")
            );
            assert!(
                refusal.detail.contains("more than 4,096") && refusal.detail.contains("`k12`"),
                "the detail names neither the limit nor the point k12: {}",
                refusal.detail
            );
            assert!(!refusal.detail.contains("8192"), "{}", refusal.detail);
        }
    }
}

/// Thirteen bool inputs, as `spec/refusals/explore-too-large.yaml`, with a search that requires
/// a property: refused before any variant is evaluated.
#[test]
fn a_base_past_the_input_limit_is_refused_when_require_names_a_property() {
    let mut text = spec_text("refusals/explore-too-large.yaml").replace(
        "refuse:\n  command: explore\n  word: ExplorationTooLarge\n  at: many\n",
        "search:\n  mode: exhaustive\n  require: [never]\n  points:\n    - {name: k, point: kind, at: n, values: [not]}\n",
    );
    text = text.replace(
        "  connections:\n",
        "  properties:\n    - {name: never, summary: Never fails., invariant: {all: []}}\n  connections:\n",
    );
    let (refusal, detail, evaluated) = refused(&text);
    assert_eq!(
        (refusal, evaluated),
        ((RefusalWord::ExplorationTooLarge, "many".to_owned()), 0)
    );
    assert!(detail.contains("`i12`"), "{detail}");
    let without_require = text.replace("require: [never]", "require: []");
    assert!(search(&composite_document(&without_require), &Counting::default()).is_ok());
}

/// Two registers in a row over an enum of 300 values. The base feeds the first from itself and
/// stays in one state; the variant feeds it from the input `a` and reaches 300^2 states, past
/// `explore_state_limit`.
fn pair_search() -> String {
    let names: Vec<String> = (0..300).map(|index| format!("v{index:03}")).collect();
    let ty = format!("{{enum: [{}]}}", names.join(", "));
    format!(
        "format: gatter/1\ncomposite:\n  name: pair\n  summary: Two enum registers.\n  \
         inputs:\n    - {{name: a, type: {ty}}}\n  outputs:\n    - {{name: z, type: {ty}}}\n  \
         instances:\n    - {{name: r1, kind: register, params: {{t: {ty}, init: v000}}}}\n    \
         - {{name: r2, kind: register, params: {{t: {ty}, init: v000}}}}\n  \
         connections:\n    - {{from: r1.q, to: r1.d}}\n    - {{from: r1.q, to: r2.d}}\n    \
         - {{from: r2.q, to: z}}\n  \
         properties:\n    - {{name: never, summary: Never fails., invariant: {{all: []}}}}\n\
         explore:\n  bound: 4\n\
         search:\n  mode: exhaustive\n  require: [never]\n  points:\n    \
         - {{name: feed, point: source, at: r1.d, values: [r1.q, a]}}\n"
    )
}

#[test]
fn a_variant_past_the_state_limit_refuses_the_search_naming_its_delta() {
    let (refusal, detail, evaluated) = refused(&pair_search());
    assert_eq!(
        (refusal, evaluated),
        ((RefusalWord::ExplorationTooLarge, "pair".to_owned()), 2)
    );
    assert!(
        detail.contains("more than 65,536") && detail.contains("feed: a"),
        "the detail names neither the limit nor the delta: {detail}"
    );
}

#[test]
fn apply_refuses_a_delta_out_of_point_order() {
    let document = spec_composite("examples/confirm.yaml");
    let search = Search::new(&document).unwrap_or_else(|refusal| panic!("{refusal}"));
    let edit = |point: &str, value: &str| Edit {
        point: Name::new(point).expect("a name"),
        value: value.to_owned(),
    };
    let reversed = Variant {
        index: 4,
        delta: vec![edit("gate_a_source", "req"), edit("gate_kind", "or")],
    };
    assert!(search.apply(&reversed).is_err());
    let base_value = Variant {
        index: 0,
        delta: vec![edit("gate_kind", "and")],
    };
    assert!(search.apply(&base_value).is_err());
}
