//! `gatter search` runs the variants on threads of the host: the table does not depend on how
//! many.

use gatter_core::SearchExpect;

use crate::support::{USAGE, gatter_on, spec_composite};

const CONFIRM: &str = "examples/confirm.yaml";

#[test]
fn one_and_four_threads_print_the_same_table() {
    let one = gatter_on("search", CONFIRM, &["--threads", "1"]);
    let four = gatter_on("search", CONFIRM, &["--threads", "4"]);
    let parsed: SearchExpect = one.parsed("gatter search --threads 1");
    let _: SearchExpect = four.parsed("gatter search --threads 4");
    assert_eq!(one.stdout, four.stdout);
    let expected = spec_composite(CONFIRM)
        .search
        .and_then(|search| search.expect)
        .expect("confirm.yaml states what search gives");
    assert_eq!(parsed, expected);
}

#[test]
fn more_threads_than_variants_and_the_default_print_the_same_table() {
    let one = gatter_on("search", CONFIRM, &["--threads", "1"]);
    let many = gatter_on("search", CONFIRM, &["--threads=64"]);
    let default = gatter_on("search", CONFIRM, &[]);
    let _: SearchExpect = one.parsed("gatter search --threads 1");
    let _: SearchExpect = many.parsed("gatter search --threads=64");
    let _: SearchExpect = default.parsed("gatter search");
    assert_eq!(one.stdout, many.stdout);
    assert_eq!(one.stdout, default.stdout);
}

#[test]
fn a_thread_count_that_is_not_a_positive_integer_is_a_usage_error() {
    for value in ["0", "-1", "four", ""] {
        let run = gatter_on("search", CONFIRM, &["--threads", value]);
        assert_eq!(
            (run.code, run.stdout.as_str()),
            (USAGE, ""),
            "--threads {value:?}: {}",
            run.stderr
        );
        assert!(run.stderr.contains("--threads"), "{}", run.stderr);
    }
    let missing = gatter_on("search", CONFIRM, &["--threads"]);
    assert_eq!((missing.code, missing.stdout.as_str()), (USAGE, ""));
}
