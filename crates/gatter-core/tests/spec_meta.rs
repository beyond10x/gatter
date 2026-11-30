//! One test per file of `spec/meta/`: each reads as a `gatter/1` meta document, and what it
//! declares agrees with the kernel's words, types and constants.

use gatter_core::{
    AbsentPolicy, Command, Document, Dtype, EXPLORE_INPUT_LIMIT, EXPLORE_STATE_LIMIT,
    FLATTEN_LIMIT, FindingKind, IMPLICATION_LIMIT, KPI_VALUE_LIMIT, KpiBetter, KpiCompose, Loss,
    Meta, Name, ParameterSort, PointKind, PropertyVerdict, RecordField, RefusalWord, SEARCH_LIMIT,
    SearchMode, TensorType, Type, TypeForm, Verdict,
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
            S::Transitions,
            S::Word,
            S::Names,
            S::Table,
            S::Count,
            S::Source,
            S::Digest,
            S::Training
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
            Command::Search,
            Command::Kpi,
            Command::Learn
        ])
    );
    assert_eq!(set("loss"), spelled(&[Loss::Mse]));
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
            Verdict::OutOfBounds,
            Verdict::Passes
        ])
    );
    assert_eq!(
        set("kpi-better"),
        spelled(&[KpiBetter::Lower, KpiBetter::Higher])
    );
    assert_eq!(
        set("kpi-compose"),
        spelled(&[
            KpiCompose::Additive,
            KpiCompose::Critical,
            KpiCompose::Reliability,
            KpiCompose::Measured
        ])
    );
    assert_eq!(
        set("finding"),
        spelled(&[FindingKind::Gap, FindingKind::OutOfBounds])
    );
    assert_eq!(
        documents.words.len(),
        11,
        "a word set was added: give it a kernel type here"
    );
}

#[test]
fn meta_types() {
    let types = meta("meta/types.yaml");
    let name = |text: &str| Name::new(text).expect("a name");
    let finite_record = Type::Record(vec![RecordField {
        name: name("a"),
        ty: Type::Bool,
    }]);
    let kernel = [
        Type::Bool,
        Type::Tri,
        Type::Int { lo: 0, hi: 7 },
        Type::Enum(vec![name("a")]),
        Type::Bits(4),
        finite_record,
        Type::Option(Box::new(Type::Bool)),
        Type::List(Box::new(Type::Bool), 4),
        Type::Text,
        Type::Bytes,
        Type::Tensor(TensorType {
            dtype: Dtype::F32,
            dims: vec![1, 3],
        }),
    ];
    let names: Vec<String> = types
        .types
        .iter()
        .map(|constructor| constructor.name.to_string())
        .collect();
    let forms: Vec<TypeForm> = kernel.iter().map(Type::form).collect();
    assert_eq!(names, spelled(&forms));
    for (constructor, ty) in types.types.iter().zip(&kernel) {
        assert_eq!(constructor.finite, ty.is_finite(), "{}", constructor.name);
    }
    for (constructor, ty) in types.types.iter().zip([Type::Bool, Type::Tri]) {
        let values: Vec<String> = ty
            .values_within(EXPLORE_INPUT_LIMIT)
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
            "mux",
            "compare",
            "map",
            "records",
            "merge",
            "counter",
            "timer",
            "status",
            "behaviour-tree",
            "sequence",
            "fallback",
            "parallel",
            "decorator",
            "condition",
            "action",
            "opaque",
            "oracle",
            "account",
            "encode",
            "decode",
            "learned",
            "lowering",
            "recording",
            "lifting",
            "evaluation",
            "learn",
            "rule-1",
            "rule-2",
            "rule-3",
            "loop",
            "nest",
            "entries",
            "flatten",
            "check-order",
            "scenario",
            "explore",
            "search",
            "kpi",
            "kpi-compose",
            "kpi-measure",
            "front",
            "prng",
            "genetic"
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
    assert_eq!(value("flatten_limit"), Some(FLATTEN_LIMIT));
    assert_eq!(value("implication_limit"), Some(IMPLICATION_LIMIT));
    assert_eq!(value("kpi_value_limit"), Some(KPI_VALUE_LIMIT));
    assert_eq!(constants.constants.len(), 6);
}
