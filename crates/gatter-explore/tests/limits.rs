//! `ExplorationTooLarge`: the input combinations of a tick are held to `explore_input_limit`
//! before any tick, and the stored states to `explore_state_limit` (rule `explore`).

use gatter_core::{Command, EXPLORE_INPUT_LIMIT, EXPLORE_STATE_LIMIT, RefusalWord, check};
use gatter_explore::{ExploreError, explore};

use crate::support::{circuit, spec_composite, spec_text};

#[test]
fn refusals_explore_too_large_is_refused_with_its_word_path_and_input() {
    let document = spec_composite("refusals/explore-too-large.yaml");
    let expected = document
        .refuse
        .clone()
        .expect("a refusal document names its refusal");
    assert_eq!(expected.command, Command::Explore);
    let bound = document.explore.expect("the document explores").bound;
    let circuit = check(&document.composite).unwrap_or_else(|refusal| panic!("{refusal}"));
    match explore(&circuit, bound) {
        Ok(exploration) => {
            panic!("explore admits spec/refusals/explore-too-large.yaml: {exploration:?}")
        }
        Err(ExploreError::Broken(error)) => panic!("{error}"),
        Err(ExploreError::Refused(refusal)) => {
            assert_eq!((refusal.word, refusal.at), (expected.word, expected.at));
            assert!(
                refusal.detail.contains("more than 4,096") && refusal.detail.contains("`i12`"),
                "the detail names neither the limit nor the input i12: {}",
                refusal.detail
            );
        }
    }
}

#[test]
fn twelve_bool_inputs_are_at_the_input_limit_and_explored() {
    let text = spec_text("refusals/explore-too-large.yaml")
        .replace("    - {name: i12, type: bool}\n", "")
        .replace(
            "refuse:\n  command: explore\n  word: ExplorationTooLarge\n  at: many\n",
            "",
        );
    assert_eq!(EXPLORE_INPUT_LIMIT, 1 << 12);
    assert!(explore(&circuit(&text), 1).is_ok());
}

/// Two registers in a row over an enum of `size` values, the first fed by the input: level 1
/// reaches `size` states, level 2 all `size`^2.
fn pair(size: usize) -> String {
    let names: Vec<String> = (0..size).map(|index| format!("v{index:03}")).collect();
    let ty = format!("{{enum: [{}]}}", names.join(", "));
    format!(
        "format: gatter/1\ncomposite:\n  name: pair\n  summary: Two enum registers.\n  \
         inputs:\n    - {{name: a, type: {ty}}}\n  outputs:\n    - {{name: z, type: {ty}}}\n  \
         instances:\n    - {{name: r1, kind: register, params: {{t: {ty}, init: v000}}}}\n    \
         - {{name: r2, kind: register, params: {{t: {ty}, init: v000}}}}\n  \
         connections:\n    - {{from: a, to: r1.d}}\n    - {{from: r1.q, to: r2.d}}\n    \
         - {{from: r2.q, to: z}}\n"
    )
}

#[test]
fn the_state_past_the_state_limit_is_refused_naming_its_level() {
    assert_eq!(EXPLORE_STATE_LIMIT, 1 << 16);
    match explore(&circuit(&pair(300)), 4) {
        Ok(exploration) => panic!("explored {} states", exploration.states().len()),
        Err(ExploreError::Broken(error)) => panic!("{error}"),
        Err(ExploreError::Refused(refusal)) => {
            assert_eq!(
                (refusal.word, refusal.at.as_str()),
                (RefusalWord::ExplorationTooLarge, "pair")
            );
            assert!(
                refusal.detail.contains("more than 65,536") && refusal.detail.contains("level 2"),
                "the detail names neither the limit nor level 2: {}",
                refusal.detail
            );
        }
    }
}

/// Bound 2 takes the ticks of levels 0 and 1 and reaches all 256^2 states at level 2, exactly
/// the limit, without taking a tick from them.
#[test]
fn exactly_the_state_limit_is_explored() {
    let exploration =
        explore(&circuit(&pair(256)), 2).unwrap_or_else(|refusal| panic!("{refusal}"));
    assert_eq!(exploration.states().len(), 65_536);
    assert!(!exploration.complete());
}
