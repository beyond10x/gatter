//! Adversary cases for `gatter`: what it prints, read against the documents it claims to follow.

use gatter_core::ExploreExpect;

use crate::support::gatter_on;

/// The rule `explore` of `spec/meta/semantics.yaml`: "A state maps every instance with state, in
/// declaration order, to its value". `confirm.yaml` declares `held` before `ctl` and writes its
/// states that way; the trace names every exposed input, `req` before `ack`, as declared.
#[test]
fn explore_prints_each_state_and_tick_in_declaration_order() {
    let run = gatter_on("explore", "examples/confirm.yaml", &[]);
    let _: ExploreExpect = run.parsed("gatter explore");
    let lines: Vec<&str> = run.stdout.lines().collect();
    let mut checked = 0;
    for pair in lines.windows(2) {
        let (first, second) = (pair[0].trim_start(), pair[1].trim_start());
        if first.starts_with("- ctl:") || first.starts_with("- ack:") {
            panic!(
                "a state or tick starts with `{first}` then `{second}`; declared order is \
                 held, ctl and req, ack:\n{}",
                run.stdout
            );
        }
        if first.starts_with("- held:") || first.starts_with("- req:") {
            checked += 1;
        }
    }
    assert_eq!(checked, 7, "5 states and 2 trace ticks:\n{}", run.stdout);
}

/// Adversary cases for `gatter kpi` and `gatter search --genetic`, read against the rules `kpi`
/// and `genetic` of `spec/meta/semantics.yaml`.
mod kpi_commands {
    use gatter_core::{GeneticExpect, KpiExpect, RefusalWord};

    use crate::support::{
        Failed, IO_ERROR, REFUSED, Refused, SCENARIO_FAILED, USAGE, gatter, gatter_on,
        scratch_file, spec_path, spec_text,
    };

    const KPI: &str = "examples/kpi.yaml";

    /// `examples/kpi.yaml` with a population of 3 and 40 generations, so that the generations
    /// draw new genomes.
    fn evolving() -> String {
        spec_text(KPI)
            .replace("population: 12", "population: 3")
            .replace("generations: 4", "generations: 40")
    }

    /// Rule `genetic`: "the output is byte-identical for every thread count".
    #[test]
    fn genetic_output_is_byte_identical_on_1_2_3_4_and_8_threads() {
        let path = scratch_file("adversary-kpi-evolving.yaml", &evolving());
        let run = |threads: &str| {
            gatter([
                "search".as_ref(),
                path.as_os_str(),
                "--genetic".as_ref(),
                "--threads".as_ref(),
                threads.as_ref(),
            ])
        };
        let one = run("1");
        let _: GeneticExpect = one.parsed("search --genetic --threads 1");
        for threads in ["2", "3", "4", "8"] {
            let many = run(threads);
            assert_eq!(
                (many.code, &many.stdout, &many.stderr),
                (0, &one.stdout, &one.stderr),
                "{threads} threads"
            );
        }
    }

    /// Rule `genetic`: `--seed` is an integer from 0 to 2^64 - 1, given once, with `--genetic`
    /// anywhere on the line; the result names the seed used.
    #[test]
    fn seed_is_one_integer_in_range_given_once() {
        for (extra, seed) in [
            (&["--seed", "1", "--genetic"][..], 1),
            (&["--seed=18446744073709551615", "--genetic"][..], u64::MAX),
            (&["--genetic", "--seed", "0"][..], 0),
        ] {
            let printed: GeneticExpect =
                gatter_on("search", KPI, extra).parsed("search --genetic --seed");
            assert_eq!(printed.seed, seed, "{extra:?}");
        }
        for extra in [
            &["--genetic", "--seed", "+1"][..],
            &["--genetic", "--seed", " 1"][..],
            &["--genetic", "--seed", "0x10"][..],
            &["--genetic", "--seed", "1e3"][..],
            &["--genetic", "--seed", "1", "--seed=1"][..],
            &["--genetic", "--seed=1", "--seed", "1"][..],
            &["--genetic", "--seed=1", "--genetic"][..],
            &["--seed=1", "--threads", "2"][..],
        ] {
            let run = gatter_on("search", KPI, extra);
            assert_eq!(
                (run.code, run.stdout.as_str()),
                (USAGE, ""),
                "{extra:?}: {}",
                run.stderr
            );
        }
    }

    /// Rule `genetic`: `--seed` "is a usage error (exit 2) ... when not such an integer". In
    /// `--seed=--seed=5` the value is `--seed=5`, which is no integer.
    #[test]
    fn a_seed_value_that_repeats_the_option_is_no_integer() {
        let run = gatter_on("search", KPI, &["--genetic", "--seed=--seed=5"]);
        assert_eq!(
            (run.code, run.stdout.as_str()),
            (USAGE, ""),
            "--seed=--seed=5 is taken as a seed: {}",
            run.stdout
        );
    }

    /// Rule `kpi`: exit 0 with a finding, 1 refused, 2 usage, 3 a measured scenario failed, 4
    /// the file could not be read.
    #[test]
    fn kpi_exits_with_the_code_of_each_outcome() {
        let done: KpiExpect = gatter_on("kpi", KPI, &[]).parsed("gatter kpi");
        assert_eq!(done.findings.len(), 1);
        let refused: Refused =
            gatter_on("kpi", "examples/confirm.yaml", &[]).failed(REFUSED, "kpi");
        assert_eq!(
            (refused.refused.word, refused.refused.at.as_str()),
            (RefusalWord::MalformedDocument, "composite.kpis")
        );
        let genetic: Refused = gatter_on("search", "examples/confirm.yaml", &["--genetic"])
            .failed(REFUSED, "search --genetic");
        assert_eq!(
            (genetic.refused.word, genetic.refused.at.as_str()),
            (RefusalWord::MalformedDocument, "composite.kpis")
        );
        let failing = spec_text(KPI).replacen("out: {ok: true}", "out: {ok: false}", 1);
        let path = scratch_file("adversary-kpi-failing.yaml", &failing);
        let failed: Failed =
            gatter(["kpi".as_ref(), path.as_os_str()]).failed(SCENARIO_FAILED, "kpi failing");
        assert_eq!(
            (failed.failed.name.to_string(), failed.failed.tick),
            ("quick-lane".to_owned(), 0)
        );
        let missing = spec_path("examples/no-such-file.yaml");
        let run = gatter(["kpi".as_ref(), missing.as_os_str()]);
        assert_eq!((run.code, run.stdout.as_str()), (IO_ERROR, ""));
        for args in [&["kpi"][..], &["kpi", "a.yaml", "b.yaml"][..]] {
            let run = gatter(args);
            assert_eq!((run.code, run.stdout.as_str()), (USAGE, ""), "{args:?}");
        }
    }

    /// Rule `kpi`: only numbers print in plain notation; a unit is text and prints as
    /// declared, also when it spells a number with an exponent.
    #[test]
    fn a_unit_that_spells_a_number_prints_as_declared() {
        for unit in ["1E5", "1e-7", "2.5e+3", "1.0e9"] {
            let text = spec_text(KPI).replace("unit: units", &format!("unit: '{unit}'"));
            let path = scratch_file("adversary-kpi-unit.yaml", &text);
            let printed: KpiExpect =
                gatter(["kpi".as_ref(), path.as_os_str()]).parsed("kpi with a numeric unit");
            let cost = printed
                .kpis
                .iter()
                .find(|reading| reading.name == "cost")
                .expect("cost");
            assert_eq!(cost.unit, unit);
        }
    }

    /// Rule `kpi`: the front of `search --genetic` prints its numbers in plain notation too.
    #[test]
    fn a_genetic_front_prints_small_values_in_plain_notation() {
        let text = spec_text(KPI).replace("      min: 0.75\n", "").replace(
            "figures: {and: 0.875, or: 0.75, xor: 0.5, mux: 1}",
            "figures: {and: 0.0000001, or: 0.75, xor: 0.5, mux: 0.0000001}",
        );
        let path = scratch_file("adversary-kpi-small-front.yaml", &text);
        let run = gatter(["search".as_ref(), path.as_os_str(), "--genetic".as_ref()]);
        let printed: GeneticExpect = run.parsed("search --genetic with small figures");
        assert!(!printed.front.is_empty());
        assert!(
            !run.stdout.contains("e-") && !run.stdout.contains("E-"),
            "{}",
            run.stdout
        );
    }
}
