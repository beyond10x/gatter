//! The acceptance of `story:kpi-composition-genetic-search`: `gatter kpi` and `gatter search`
//! with and without `--genetic` over `spec/examples/kpi.yaml` print what the file states, the
//! genetic search the same bytes on 1 and 4 threads; and their command lines.

use gatter_core::{GeneticExpect, KpiExpect, SearchExpect};

use crate::support::{USAGE, gatter, gatter_on, scratch_file, spec_composite, spec_text};

const KPI: &str = "examples/kpi.yaml";

#[test]
fn kpi_prints_each_value_and_finding_the_file_states() {
    let expected = spec_composite(KPI)
        .kpi
        .and_then(|section| section.expect)
        .expect("kpi.yaml states what kpi gives");
    let run = gatter_on("kpi", KPI, &[]);
    let printed: KpiExpect = run.parsed("gatter kpi");
    assert_eq!(printed, expected);
    assert!(
        run.stdout.contains("derived: 0.7998046875") && run.stdout.contains("derived: 5\n"),
        "{}",
        run.stdout
    );
}

#[test]
fn search_prints_the_table_and_front_the_file_states() {
    let expected = spec_composite(KPI)
        .search
        .and_then(|search| search.expect)
        .expect("kpi.yaml states its search result");
    let printed: SearchExpect = gatter_on("search", KPI, &[]).parsed("gatter search kpi");
    assert_eq!(printed, expected);
}

#[test]
fn genetic_search_prints_the_front_the_file_states_on_1_and_4_threads() {
    let expected = spec_composite(KPI)
        .search
        .and_then(|search| search.genetic)
        .and_then(|genetic| genetic.expect)
        .expect("kpi.yaml states its genetic result");
    let one = gatter_on("search", KPI, &["--genetic", "--threads", "1"]);
    let four = gatter_on("search", KPI, &["--threads", "4", "--genetic"]);
    let printed: GeneticExpect = one.parsed("gatter search --genetic --threads 1");
    let _: GeneticExpect = four.parsed("gatter search --genetic --threads 4");
    assert_eq!(printed, expected);
    assert_eq!(one.stdout, four.stdout);
    let seeded = gatter_on("search", KPI, &["--genetic", "--seed", "7"]);
    assert_eq!(seeded.stdout, one.stdout);
}

#[test]
fn seed_replaces_the_seed_of_the_file() {
    let expected = spec_composite(KPI)
        .search
        .and_then(|search| search.genetic)
        .and_then(|genetic| genetic.expect)
        .expect("kpi.yaml states its genetic result");
    for seed in ["0", "18446744073709551615"] {
        let printed: GeneticExpect = gatter_on("search", KPI, &["--genetic", "--seed", seed])
            .parsed("gatter search --genetic --seed");
        assert_eq!(printed.seed.to_string(), seed);
        assert_eq!(
            GeneticExpect {
                seed: expected.seed,
                ..printed
            },
            expected
        );
    }
}

#[test]
fn the_genetic_options_are_usage_errors_where_they_do_not_belong() {
    let lines: [&[&str]; 10] = [
        &["--seed", "1"],
        &["--genetic", "--seed", "1", "--seed", "2"],
        &["--genetic", "--seed", "-1"],
        &["--genetic", "--seed", "18446744073709551616"],
        &["--genetic", "--seed", "seven"],
        &["--genetic", "--seed"],
        &["--genetic", "--genetic"],
        &["--genetic=yes"],
        &["--genetic", "--seed=x"],
        &["--genetic", "--seed", ""],
    ];
    for extra in lines {
        let run = gatter_on("search", KPI, extra);
        assert_eq!(
            (run.code, run.stdout.as_str()),
            (USAGE, ""),
            "search {extra:?}: {}",
            run.stderr
        );
    }
    for (command, extra) in [
        ("kpi", &["--threads", "2"][..]),
        ("kpi", &["--genetic"][..]),
        ("kpi", &["--seed", "1"][..]),
        ("check", &["--genetic"][..]),
        ("run", &["--genetic", "--seed", "1"][..]),
    ] {
        let run = gatter_on(command, KPI, extra);
        assert_eq!(
            (run.code, run.stdout.as_str()),
            (USAGE, ""),
            "{command} {extra:?}: {}",
            run.stderr
        );
    }
    let ok = gatter_on("search", KPI, &["--genetic", "--seed=7", "--threads=2"]);
    assert_eq!(ok.code, 0, "{}", ok.stderr);
}

/// Rule `kpi`: a number that is no integer prints as a plain decimal, never with an exponent,
/// and reads back as the same binary64.
#[test]
fn a_small_value_prints_in_plain_notation() {
    let text = spec_text(KPI).replace(
        "figures: {and: 0.875, or: 0.75, xor: 0.5, mux: 1}",
        "figures: {and: 0.000001, or: 0.75, xor: 0.5, mux: 0.000001}",
    );
    let path = scratch_file("kpi-small.yaml", &text);
    let run = gatter(["kpi".as_ref(), path.as_os_str()]);
    let printed: KpiExpect = run.parsed("gatter kpi with small figures");
    let rate = printed
        .kpis
        .iter()
        .find(|reading| reading.name == "rate")
        .and_then(|reading| reading.derived)
        .map(gatter_core::Number::get)
        .expect("a derived rate");
    let strict = (0.75 * 0.000_001) * 0.000_001;
    let expected = (3.0 * 0.000_001 + strict) / 4.0 * 0.000_001;
    assert_eq!(rate, expected);
    assert!(
        !run.stdout.contains("e-") && !run.stdout.contains("e+"),
        "{}",
        run.stdout
    );
}
