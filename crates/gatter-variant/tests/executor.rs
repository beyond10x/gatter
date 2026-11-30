//! The executor contract: a host may run the batch in any order on any threads, and the search
//! puts the results back in variant order; a result missing or given twice is an error of the
//! executor, not a row.

use gatter_variant::{Search, SearchError, Sequential, VariantResult, search};

use crate::support::{Tampering, spec_composite};

fn assert_send_sync<T: Send + Sync>() {}

#[test]
fn a_search_can_be_shared_with_threads_of_the_host() {
    assert_send_sync::<Search>();
    assert_send_sync::<VariantResult>();
}

#[test]
fn shuffled_results_give_the_same_table() {
    let document = spec_composite("examples/confirm.yaml");
    let sequential = search(&document, &Sequential).expect("the search runs");
    let rotated = Tampering(|results| results.rotate_left(2));
    assert_eq!(search(&document, &rotated), Ok(sequential));
}

#[test]
fn a_missing_result_is_an_executor_error() {
    let document = spec_composite("examples/confirm.yaml");
    let dropping = Tampering(|results| {
        results.remove(3);
    });
    assert_eq!(
        search(&document, &dropping),
        Err(SearchError::Executor {
            variant: 3,
            results: 0
        })
    );
}

#[test]
fn a_result_given_twice_is_an_executor_error() {
    let document = spec_composite("examples/confirm.yaml");
    let doubling = Tampering(|results| {
        let copy = results[1].clone();
        results.push(copy);
    });
    assert_eq!(
        search(&document, &doubling),
        Err(SearchError::Executor {
            variant: 1,
            results: 2
        })
    );
}
