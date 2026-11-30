//! `Assignment`: values by name that keep the order they were given in (the declaration order
//! of a circuit, or the order a document writes them) and compare as a map.

use gatter_core::{Assignment, Literal, Name, RefusalWord};

use crate::support::spec_composite;

fn name(text: &str) -> Name {
    Name::new(text).expect("a name")
}

fn held_ctl() -> Assignment {
    [
        (name("held"), Literal::Bool(false)),
        (name("ctl"), Literal::Word("idle".to_owned())),
    ]
    .into_iter()
    .collect()
}

#[test]
fn an_assignment_keeps_the_order_it_was_given_in() {
    let assignment = held_ctl();
    let names: Vec<&str> = assignment.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["held", "ctl"]);
    let json = serde_json::to_string(&held_ctl()).expect("serializes");
    assert_eq!(json, r#"{"held":false,"ctl":"idle"}"#);
}

#[test]
fn assignments_with_the_same_entries_in_another_order_are_equal() {
    let reversed: Assignment = held_ctl()
        .iter()
        .rev()
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    assert_eq!(reversed, held_ctl());
    assert_eq!(reversed.cmp(&held_ctl()), std::cmp::Ordering::Equal);
    let other: Assignment = [(name("held"), Literal::Bool(true))].into_iter().collect();
    assert_ne!(other, held_ctl());
}

#[test]
fn a_name_given_twice_keeps_its_place_and_takes_the_later_value() {
    let mut assignment = held_ctl();
    assert_eq!(
        assignment.insert(name("held"), Literal::Bool(true)),
        Some(Literal::Bool(false))
    );
    let entries: Vec<(&str, &Literal)> = assignment
        .iter()
        .map(|(name, value)| (name.as_str(), value))
        .collect();
    assert_eq!(
        entries,
        [
            ("held", &Literal::Bool(true)),
            ("ctl", &Literal::Word("idle".to_owned()))
        ]
    );
    assert_eq!(assignment.len(), 2);
    assert_eq!(
        assignment.get("ctl"),
        Some(&Literal::Word("idle".to_owned()))
    );
}

#[test]
fn a_document_state_reads_in_the_order_it_is_written() {
    let document = spec_composite("examples/confirm.yaml");
    let expect = document
        .explore
        .and_then(|section| section.expect)
        .expect("confirm.yaml states what explore gives");
    let first: Vec<&str> = expect
        .states
        .first()
        .expect("a state")
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(first, ["held", "ctl"]);
}

#[test]
fn a_state_naming_an_instance_twice_is_malformed() {
    let text = crate::support::spec_text("examples/confirm.yaml").replace(
        "      - {held: false, ctl: idle}\n",
        "      - {held: false, ctl: idle, held: true}\n",
    );
    match gatter_core::read(&text) {
        Err(refusal) => assert_eq!(refusal.word, RefusalWord::MalformedDocument, "{refusal}"),
        Ok(_) => panic!("a state naming `held` twice was read"),
    }
}
