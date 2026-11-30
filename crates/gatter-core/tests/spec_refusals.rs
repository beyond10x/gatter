//! One test per file of `spec/refusals/`: each `check` refusal document is refused by `check`
//! with the word and instance path it names, or by the reader at the document key it names; the
//! others are admitted by `check`, since another command refuses them.

use gatter_core::{Command, ExpectedRefusal, RefusalWord, check_document, read};

use crate::support::{spec_composite, spec_refusal, spec_text};

fn refused_by_check(path: &str, word: RefusalWord, at: &str) {
    let document = spec_composite(path);
    let expected = document
        .refuse
        .clone()
        .expect("a refusal document names its refusal");
    assert_eq!(
        expected,
        ExpectedRefusal {
            command: Command::Check,
            word,
            at: at.to_owned(),
        },
        "spec/{path} names another refusal than this test expects"
    );
    match check_document(&document) {
        Ok(_) => panic!("check admits spec/{path}"),
        Err(refusal) => {
            assert_eq!(
                (refusal.word, refusal.at.as_str()),
                (expected.word, expected.at.as_str()),
                "{refusal}"
            );
        }
    }
}

fn admitted_by_check(path: &str, command: Command, word: RefusalWord) {
    let document = spec_composite(path);
    let expected = document
        .refuse
        .clone()
        .expect("a refusal document names its refusal");
    assert_eq!((expected.command, expected.word), (command, word));
    if let Err(refusal) = check_document(&document) {
        panic!("check refuses spec/{path}, which only {command:?} refuses: {refusal}");
    }
}

/// A document the reader refuses (rule `entries`): its `refuse` key, read alone, names `check`
/// and `MalformedDocument` at `at`, and the reader gives exactly that.
fn refused_by_reader(path: &str, at: &str) {
    let expected = spec_refusal(path);
    assert_eq!(
        expected,
        ExpectedRefusal {
            command: Command::Check,
            word: RefusalWord::MalformedDocument,
            at: at.to_owned(),
        },
        "spec/{path} names another refusal than this test expects"
    );
    match read(&spec_text(path)) {
        Ok(_) => panic!("the reader admits spec/{path}"),
        Err(refusal) => assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (expected.word, expected.at.as_str()),
            "{refusal}"
        ),
    }
}

/// `check` refuses `path` as `CircuitTooLarge` at `at` (rule `flatten`), the detail stating the
/// limit and not the count.
fn too_large_for_check(path: &str, at: &str) {
    refused_by_check(path, RefusalWord::CircuitTooLarge, at);
    let refusal = check_document(&spec_composite(path)).expect_err("refused");
    assert!(
        refusal.detail.contains("more than 65,536") && refusal.detail.contains(at),
        "{refusal}"
    );
}

#[test]
fn refusals_combinational_loop() {
    refused_by_check(
        "refusals/combinational-loop.yaml",
        RefusalWord::CombinationalLoop,
        "loop/g1.b",
    );
}

#[test]
fn refusals_fan_in() {
    refused_by_check(
        "refusals/fan-in.yaml",
        RefusalWord::UnmergedFanIn,
        "twice/n.a",
    );
}

#[test]
fn refusals_type_mismatch() {
    refused_by_check(
        "refusals/type-mismatch.yaml",
        RefusalWord::TypeMismatch,
        "narrow/r.d",
    );
}

#[test]
fn refusals_unknown_kind() {
    refused_by_check(
        "refusals/unknown-kind.yaml",
        RefusalWord::UnknownKind,
        "ghost/g",
    );
}

#[test]
fn refusals_unknown_port() {
    refused_by_check(
        "refusals/unknown-port.yaml",
        RefusalWord::UnknownPort,
        "typo/n.b",
    );
}

#[test]
fn refusals_non_finite() {
    admitted_by_check(
        "refusals/non-finite.yaml",
        Command::Explore,
        RefusalWord::NonFiniteType,
    );
}

#[test]
fn refusals_explore_too_large() {
    admitted_by_check(
        "refusals/explore-too-large.yaml",
        Command::Explore,
        RefusalWord::ExplorationTooLarge,
    );
}

#[test]
fn refusals_search_too_large() {
    admitted_by_check(
        "refusals/search-too-large.yaml",
        Command::Search,
        RefusalWord::SearchTooLarge,
    );
}

#[test]
fn refusals_int_range() {
    refused_by_check(
        "refusals/int-range.yaml",
        RefusalWord::TypeMismatch,
        "ranges/r.d",
    );
}

#[test]
fn refusals_bits_width() {
    refused_by_check(
        "refusals/bits-width.yaml",
        RefusalWord::TypeMismatch,
        "widths/r.d",
    );
}

#[test]
fn refusals_list_length() {
    refused_by_check(
        "refusals/list-length.yaml",
        RefusalWord::TypeMismatch,
        "lists/b.d",
    );
}

#[test]
fn refusals_option_into_plain() {
    refused_by_check(
        "refusals/option-into-plain.yaml",
        RefusalWord::TypeMismatch,
        "maybe/p.d",
    );
}

#[test]
fn refusals_record_field() {
    refused_by_check(
        "refusals/record-field.yaml",
        RefusalWord::TypeMismatch,
        "fields/u.a",
    );
}

#[test]
fn refusals_nested_fault() {
    refused_by_check(
        "refusals/nested-fault.yaml",
        RefusalWord::TypeMismatch,
        "meter/t/e/was_low.a",
    );
}

#[test]
fn refusals_nested_loop() {
    refused_by_check(
        "refusals/nested-loop.yaml",
        RefusalWord::CombinationalLoop,
        "ring/p.x",
    );
}

#[test]
fn refusals_circuit_too_large() {
    too_large_for_check("refusals/circuit-too-large.yaml", "d17");
}

#[test]
fn refusals_circuit_too_large_by_one() {
    too_large_for_check("refusals/circuit-too-large-by-one.yaml", "over");
}

#[test]
fn refusals_search_circuit_too_large() {
    admitted_by_check(
        "refusals/search-circuit-too-large.yaml",
        Command::Search,
        RefusalWord::CircuitTooLarge,
    );
}

#[test]
fn refusals_kind_point_params() {
    admitted_by_check(
        "refusals/kind-point-params.yaml",
        Command::Search,
        RefusalWord::MalformedDocument,
    );
}

#[test]
fn refusals_entry_empty_scenarios() {
    refused_by_reader(
        "refusals/entry-empty-scenarios.yaml",
        "composites[0].scenarios",
    );
}

#[test]
fn refusals_entry_two_faults() {
    refused_by_reader("refusals/entry-two-faults.yaml", "composites[0].properties");
}

#[test]
fn refusals_unreached_entry() {
    refused_by_reader("refusals/unreached-entry.yaml", "composites[1]");
}
