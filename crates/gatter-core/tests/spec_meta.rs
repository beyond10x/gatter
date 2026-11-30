//! One test per file of `spec/meta/`: each reads as a `gatter/1` meta document, and what it
//! declares agrees with the kernel's words, types and constants.

use gatter_core::{
    AbsentPolicy, Command, Document, EXPLORE_INPUT_LIMIT, EXPLORE_STATE_LIMIT, IMPLICATION_LIMIT,
    Meta, ParameterSort, PointKind, PropertyVerdict, RefusalWord, SEARCH_LIMIT, SearchMode, Type,
    Verdict,
};
use serde::Serialize;

use crate::support::spec_document;

fn meta(path: &str) -> Meta {
    match spec_document(path) {
        Document::Meta(meta) => *meta,
        other => panic!("spec/{path} is no meta document: {other:?}"),
    }
}

fn spelled<T: Serialize>(values: &[T]) -> Vec<String> {
    values
        .iter()
        .map(|value| match serde_json::to_value(value) {
            Ok(serde_json::Value::String(word)) => word,
            other => panic!("a word serializes as a string, not {other:?}"),
        })
        .collect()
}

#[test]
fn meta_documents() {
    let documents = meta("meta/documents.yaml");
    let set = |name: &str| -> Vec<String> {
        let set = documents
            .words
            .iter()
            .find(|set| set.set == name)
            .unwrap_or_else(|| panic!("documents.yaml has no word set `{name}`"));
        set.words.iter().map(|word| word.word.clone()).collect()
    };
    use ParameterSort as S;
    assert_eq!(
        set("sort"),
        spelled(&[
            S::Type,
            S::Value,
            S::Ports,
            S::States,
            S::State,
            S::Transitions
        ])
    );
    assert_eq!(
        set("absent"),
        spelled(&[AbsentPolicy::Strict, AbsentPolicy::Value])
    );
    assert_eq!(
        set("command"),
        spelled(&[
            Command::Check,
            Command::Run,
            Command::Explore,
            Command::Search
        ])
    );
    assert_eq!(
        set("property-verdict"),
        spelled(&[PropertyVerdict::Holds, PropertyVerdict::Fails])
    );
    assert_eq!(set("mode"), spelled(&[SearchMode::Exhaustive]));
    assert_eq!(set("point"), spelled(&[PointKind::Kind, PointKind::Source]));
    assert_eq!(
        set("verdict"),
        spelled(&[
            Verdict::Stillborn,
            Verdict::FailsScenarios,
            Verdict::FailsProperty,
            Verdict::Passes
        ])
    );
    assert_eq!(
        documents.words.len(),
        7,
        "a word set was added: give it a kernel type here"
    );
}

#[test]
fn meta_types() {
    let types = meta("meta/types.yaml");
    let kernel = [
        ("bool", Type::Bool),
        ("tri", Type::Tri),
        ("enum", Type::Enum(Vec::new())),
        ("text", Type::Text),
    ];
    let names: Vec<&str> = types
        .types
        .iter()
        .map(|constructor| constructor.name.as_str())
        .collect();
    assert_eq!(
        names,
        kernel.iter().map(|(name, _)| *name).collect::<Vec<_>>()
    );
    for (constructor, (_, ty)) in types.types.iter().zip(&kernel) {
        assert_eq!(constructor.finite, ty.is_finite(), "{}", constructor.name);
    }
    for (constructor, ty) in types.types.iter().zip([Type::Bool, Type::Tri]) {
        let values: Vec<String> = ty
            .values()
            .unwrap_or_default()
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(
            constructor.values,
            values.join(", "),
            "{}",
            constructor.name
        );
    }
}

#[test]
fn meta_semantics() {
    let semantics = meta("meta/semantics.yaml");
    let rules: Vec<&str> = semantics
        .rules
        .iter()
        .map(|rule| rule.name.as_str())
        .collect();
    assert_eq!(
        rules,
        [
            "read",
            "tick",
            "absent",
            "gates",
            "register",
            "fsm",
            "rule-1",
            "rule-2",
            "rule-3",
            "loop",
            "check-order",
            "scenario",
            "explore",
            "search"
        ]
    );
}

#[test]
fn meta_refusals() {
    let refusals = meta("meta/refusals.yaml");
    let words: Vec<&str> = refusals
        .refusals
        .iter()
        .map(|entry| entry.word.as_str())
        .collect();
    let kernel: Vec<&str> = RefusalWord::ALL.iter().map(|word| word.as_str()).collect();
    assert_eq!(words, kernel);
    assert_eq!(spelled(&RefusalWord::ALL), kernel);
}

#[test]
fn meta_constants() {
    let constants = meta("meta/constants.yaml");
    let value = |name: &str| {
        constants
            .constants
            .iter()
            .find(|constant| constant.name == name)
            .map(|constant| constant.value)
    };
    assert_eq!(value("search_limit"), Some(SEARCH_LIMIT));
    assert_eq!(value("explore_input_limit"), Some(EXPLORE_INPUT_LIMIT));
    assert_eq!(value("explore_state_limit"), Some(EXPLORE_STATE_LIMIT));
    assert_eq!(value("implication_limit"), Some(IMPLICATION_LIMIT));
    assert_eq!(constants.constants.len(), 4);
}
