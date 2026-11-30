//! One test per file of `spec/refusals/`: each `check` refusal document is refused by `check`
//! with the word and instance path it names; the others are admitted by `check`, since another
//! command refuses them.

use gatter_core::{Command, ExpectedRefusal, RefusalWord, check};

use crate::support::spec_composite;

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
    match check(&document.composite) {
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
    if let Err(refusal) = check(&document.composite) {
        panic!("check refuses spec/{path}, which only {command:?} refuses: {refusal}");
    }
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
