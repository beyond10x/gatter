//! `spec/examples/confirm.yaml`: the `exhaustive` search gives the table the file's
//! `search.expect` states, with any executor, and a stillborn row carries the refusal `check`
//! gives for its variant's composite.

use std::time::{Duration, Instant};

use gatter_core::{Command, Edit, ExpectedRefusal, Name, SearchExpect, Verdict, check};
use gatter_variant::{Search, Sequential, Variant, search};

use crate::support::{Counting, Reverse, spec_composite};

fn expected() -> SearchExpect {
    spec_composite("examples/confirm.yaml")
        .search
        .and_then(|search| search.expect)
        .expect("confirm.yaml states its search result")
}

fn edit(point: &str, value: &str) -> Edit {
    Edit {
        point: Name::new(point).expect("a name"),
        value: value.to_owned(),
    }
}

#[test]
fn example_search_gives_the_table_the_file_states() {
    let document = spec_composite("examples/confirm.yaml");
    let started = Instant::now();
    let result = search(&document, &Sequential);
    let elapsed = started.elapsed();
    assert_eq!(result, Ok(expected()));
    assert!(
        elapsed < Duration::from_secs(5),
        "the example's search took {elapsed:?}, over 5 s"
    );
}

#[test]
fn example_search_gives_the_same_table_when_the_batch_runs_in_reverse() {
    let document = spec_composite("examples/confirm.yaml");
    assert_eq!(search(&document, &Reverse), Ok(expected()));
}

#[test]
fn the_product_is_stated_before_any_variant_is_evaluated() {
    let document = spec_composite("examples/confirm.yaml");
    let counting = Counting::default();
    let search = Search::new(&document).unwrap_or_else(|refusal| panic!("{refusal}"));
    assert_eq!(search.product(), 6);
    assert_eq!(counting.evaluated.get(), 0);
    let result = search.run(&counting).expect("the search runs");
    assert_eq!(result.product, 6);
    assert_eq!((counting.batches.get(), counting.evaluated.get()), (1, 6));
}

#[test]
fn variants_are_ordered_with_the_first_point_most_significant() {
    let document = spec_composite("examples/confirm.yaml");
    let search = Search::new(&document).unwrap_or_else(|refusal| panic!("{refusal}"));
    let deltas: Vec<Vec<Edit>> = search
        .variants()
        .into_iter()
        .map(|variant| variant.delta)
        .collect();
    assert_eq!(
        deltas,
        vec![
            vec![],
            vec![edit("gate_a_source", "req")],
            vec![edit("gate_a_source", "ctl.fire")],
            vec![edit("gate_kind", "or")],
            vec![edit("gate_kind", "or"), edit("gate_a_source", "req")],
            vec![edit("gate_kind", "or"), edit("gate_a_source", "ctl.fire")],
        ]
    );
    let indices: Vec<usize> = search
        .variants()
        .iter()
        .map(|variant| variant.index)
        .collect();
    assert_eq!(indices, (0..6).collect::<Vec<_>>());
}

#[test]
fn a_delta_applied_to_the_base_changes_only_its_points() {
    let document = spec_composite("examples/confirm.yaml");
    let search = Search::new(&document).unwrap_or_else(|refusal| panic!("{refusal}"));
    let variant = Variant {
        index: 4,
        delta: vec![edit("gate_kind", "or"), edit("gate_a_source", "req")],
    };
    let composite = search.apply(&variant).expect("the delta names the points");
    let mut base = document.composite.clone();
    assert_ne!(composite, base);
    if let Some(both) = base
        .instances
        .iter_mut()
        .find(|instance| instance.name == "both")
    {
        both.kind = Name::new("or").expect("a name");
    }
    if let Some(wire) = base.connections.iter_mut().find(|wire| wire.to == "both.a") {
        wire.from = "req".to_owned();
    }
    assert_eq!(composite, base);
    let base_variant = Variant {
        index: 0,
        delta: Vec::new(),
    };
    assert_eq!(search.apply(&base_variant), Ok(document.composite.clone()));
}

#[test]
fn a_stillborn_row_carries_the_check_refusal_of_its_variant() {
    let document = spec_composite("examples/confirm.yaml");
    let search = Search::new(&document).unwrap_or_else(|refusal| panic!("{refusal}"));
    let mut stillborn = 0;
    for variant in search.variants() {
        let row = search
            .evaluate(&variant)
            .row
            .unwrap_or_else(|refusal| panic!("{refusal}"));
        let composite = search.apply(&variant).expect("the delta names the points");
        match check(&composite) {
            Err(refusal) => {
                stillborn += 1;
                assert_eq!(row.verdict, Verdict::Stillborn);
                assert_eq!(
                    row.refusal,
                    Some(ExpectedRefusal {
                        command: Command::Check,
                        word: refusal.word,
                        at: refusal.at,
                    })
                );
            }
            Ok(_) => assert_ne!(row.verdict, Verdict::Stillborn),
        }
    }
    assert_eq!(stillborn, 2);
}

/// A `fails-property` row's trace names the exposed inputs in declaration order, `req` then
/// `ack`, as the circuit declares them.
#[test]
fn a_failing_trace_names_the_inputs_in_declaration_order() {
    let document = spec_composite("examples/confirm.yaml");
    let table = search(&document, &Sequential).expect("the search runs");
    let traces: Vec<Vec<String>> = table
        .rows
        .iter()
        .filter_map(|row| row.property.as_ref())
        .flat_map(|property| &property.trace)
        .map(|tick| tick.iter().map(|(name, _)| name.to_string()).collect())
        .collect();
    assert_eq!(traces, vec![vec!["req", "ack"]; 2]);
}

/// `spec/<path>`: the search gives the table the file's `search.expect` states.
fn the_table_the_file_states(path: &str) {
    let document = spec_composite(path);
    let expected = document
        .search
        .as_ref()
        .and_then(|search| search.expect.clone())
        .unwrap_or_else(|| panic!("spec/{path} states its search result"));
    assert_eq!(search(&document, &Sequential), Ok(expected), "spec/{path}");
}

/// An entry named only by a value of the kind point is reached, and its variant evaluated.
#[test]
fn example_kind_point_entry_gives_the_table_the_file_states() {
    the_table_the_file_states("examples/kind-point-entry.yaml");
}

/// Every value takes the base instance's parameters, so every variant is evaluated.
#[test]
fn example_kind_point_params_gives_the_table_the_file_states() {
    the_table_the_file_states("examples/kind-point-params.yaml");
}
