//! `InvalidParameter` for the atoms of the second story (`spec/meta/refusals.yaml`): a type
//! `one_of` does not admit, a word not in `words`, a `names` list empty or with a name twice, a
//! `map` table that is not one row per value of a finite `from`, a `timer` type that is not
//! `int<0..n>` with n at least 1, and a parameter that makes two ports of one name.

use gatter_core::{RefusalWord, check};

use crate::support::composite;

/// One instance `i` of `kind` with `params`, no port wired: `InvalidParameter` comes before
/// every wiring word.
fn refused(kind: &str, params: &str) {
    let text = format!(
        "format: gatter/1\ncomposite:\n  name: c\n  summary: S.\n  inputs: []\n  outputs: []\n  \
         instances: [{{name: i, kind: {kind}, params: {params}}}]\n  connections: []\n"
    );
    match check(&composite(&text)) {
        Ok(_) => panic!("{kind} {params} is admitted"),
        Err(refusal) => assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (RefusalWord::InvalidParameter, "c/i"),
            "{kind} {params}: {refusal}"
        ),
    }
}

/// The same instance with its inputs undriven: the parameters are admitted.
fn admitted(kind: &str, params: &str) {
    let text = format!(
        "format: gatter/1\ncomposite:\n  name: c\n  summary: S.\n  inputs: []\n  outputs: []\n  \
         instances: [{{name: i, kind: {kind}, params: {params}}}]\n  connections: []\n"
    );
    match check(&composite(&text)) {
        Err(refusal) if refusal.word == RefusalWord::InvalidParameter => {
            panic!("{kind} {params}: {refusal}")
        }
        _ => {}
    }
}

#[test]
fn a_timer_type_is_int_from_0_to_n_with_n_at_least_1() {
    refused("timer", "{t: {int: [1, 3]}}");
    refused("timer", "{t: {int: [0, 0]}}");
    refused("timer", "{t: bool}");
    admitted("timer", "{t: {int: [0, 1]}}");
}

#[test]
fn a_counter_and_compare_admit_the_types_of_their_one_of() {
    refused("counter", "{t: {enum: [a]}}");
    refused("compare", "{t: bool, op: eq}");
    refused("compare", "{t: {int: [0, 1]}, op: lte}");
    admitted("compare", "{t: {enum: [a, b]}, op: ge}");
}

#[test]
fn a_map_table_has_one_row_per_value_of_a_finite_from() {
    refused(
        "map",
        "{from: bool, to: bool, table: [{in: false, out: true}]}",
    );
    refused(
        "map",
        "{from: bool, to: bool, table: [{in: false, out: true}, {in: false, out: false}, {in: true, out: true}]}",
    );
    refused(
        "map",
        "{from: bool, to: bool, table: [{in: false, out: true}, {in: unknown, out: false}]}",
    );
    refused(
        "map",
        "{from: bool, to: bool, table: [{in: false, out: true}, {in: absent, out: false}]}",
    );
    refused(
        "map",
        "{from: {record: [{name: l, type: {list: [bool, 1]}}]}, to: bool, table: []}",
    );
    refused("map", "{from: {list: [bool, 1]}, to: bool, table: []}");
    admitted(
        "map",
        "{from: {option: bool}, to: tri, table: [{in: true, out: true}, {in: none, out: unknown}, {in: false, out: absent}]}",
    );
}

#[test]
fn a_parameter_that_makes_two_ports_of_one_name_is_invalid() {
    refused("mux", "{cases: {enum: [z, b]}, t: bool}");
    refused("mux", "{cases: {enum: [a, sel]}, t: bool}");
    refused("merge", "{t: bool, priority: [a, z]}");
    refused("pack", "{t: {record: [{name: z, type: bool}]}}");
    refused("unpack", "{t: {record: [{name: a, type: bool}]}}");
    refused("mux", "{cases: {enum: [state]}, t: bool}");
    admitted("mux", "{cases: {enum: [a, b]}, t: {int: [0, 3]}}");
}

#[test]
fn a_names_list_has_at_least_one_name_and_none_twice() {
    refused("merge", "{t: bool, priority: []}");
    refused("merge", "{t: bool, priority: [a, a]}");
    admitted("merge", "{t: bool, priority: [a]}");
}
