//! KPIs (design § 7.4; rules `kpi`, `kpi-compose`, `kpi-measure` of `spec/meta/semantics.yaml`):
//! the reader's checks of a declaration, each composition rule over each term, the measured
//! values, the findings, and how a number prints.

use gatter_core::{
    CompositeDocument, Document, FindingKind, KpiExpect, Number, Refusal, RefusalWord, RunError,
    kpi_document, read,
};

/// `x` and `y` into `g` (and) and `h` (or), both into `m` (xor), `m` out as `z`; `{structure}`
/// and `{kpis}` are the composite's own lines, `{scenarios}` its scenarios.
fn document(structure: &str, kpis: &str, scenarios: &str) -> String {
    format!(
        "\
format: gatter/1
composite:
  name: tri
  summary: Three gates.
  inputs:
    - {{name: x, type: bool}}
    - {{name: y, type: bool}}
  outputs:
    - {{name: z, type: bool}}
  instances:
    - {{name: g, kind: and, params: {{t: bool}}}}
    - {{name: h, kind: or, params: {{t: bool}}}}
    - {{name: m, kind: xor, params: {{t: bool}}}}
  connections:
    - {{from: x, to: g.a}}
    - {{from: y, to: g.b}}
    - {{from: x, to: h.a}}
    - {{from: y, to: h.b}}
    - {{from: g.z, to: m.a}}
    - {{from: h.z, to: m.b}}
    - {{from: m.z, to: z}}
{scenarios}{structure}  kpis:
{kpis}"
    )
}

const SCENARIOS: &str = "  scenarios:
    - name: walk
      ticks:
        - {in: {x: true, y: true}, out: {z: false}}
        - {in: {x: true, y: false}, out: {z: true}}
        - {in: {x: false, y: false}, out: {z: false}}
";

fn parsed(text: &str) -> Result<CompositeDocument, Refusal> {
    match read(text)? {
        Document::Composite(document) => Ok(*document),
        other => panic!("not a composite document: {other:?}"),
    }
}

fn report(text: &str) -> KpiExpect {
    let document = parsed(text).unwrap_or_else(|refusal| panic!("refused: {refusal}"));
    kpi_document(&document).unwrap_or_else(|error| panic!("kpi: {error:?}"))
}

fn derived(text: &str) -> f64 {
    let expect = report(text);
    expect
        .kpis
        .first()
        .and_then(|reading| reading.derived)
        .map(Number::get)
        .expect("a derived value")
}

fn refused_by_reader(text: &str, at: &str) {
    match parsed(text) {
        Ok(_) => panic!("the reader admits a document it must refuse at {at}"),
        Err(refusal) => assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (RefusalWord::MalformedDocument, at),
            "{refusal}"
        ),
    }
}

fn kpi(compose: &str, figures: &str) -> String {
    format!(
        "    - {{name: k, unit: {unit}, better: lower, compose: {compose}, figures: {figures}}}\n",
        unit = if compose == "reliability" {
            "probability"
        } else {
            "units"
        }
    )
}

const FIGURES: &str = "{and: 2, or: 5, xor: 3}";
const RATES: &str = "{and: 0.5, or: 0.25, xor: 0.75}";

#[test]
fn additive_adds_in_series_parallel_and_fallback() {
    for term in ["series", "parallel", "fallback"] {
        let structure = format!("  structure:\n    {term}: [g, h, m]\n");
        assert_eq!(
            derived(&document(&structure, &kpi("additive", FIGURES), "")),
            10.0,
            "{term}"
        );
    }
}

#[test]
fn critical_adds_in_series_and_takes_the_greatest_in_parallel_and_fallback() {
    let structure = "  structure:\n    series:\n      - parallel: [g, h]\n      - m\n";
    assert_eq!(
        derived(&document(structure, &kpi("critical", FIGURES), "")),
        8.0
    );
    let structure = "  structure:\n    fallback: [g, h, m]\n";
    assert_eq!(
        derived(&document(structure, &kpi("critical", FIGURES), "")),
        5.0
    );
}

#[test]
fn reliability_multiplies_and_a_fallback_complements() {
    let structure = "  structure:\n    series:\n      - parallel: [g, h]\n      - m\n";
    assert_eq!(
        derived(&document(structure, &kpi("reliability", RATES), "")),
        0.5 * 0.25 * 0.75
    );
    let structure = "  structure:\n    fallback: [g, h, m]\n";
    assert_eq!(
        derived(&document(structure, &kpi("reliability", RATES), "")),
        1.0 - (0.5 * 0.75 * 0.25)
    );
}

/// A list of one operand has the value of its operand exactly: `1 - (1 - 0.1)` is not `0.1`
/// in binary64, a fallback of one `0.1` is.
#[test]
fn one_operand_has_its_value_exactly() {
    let rates = "{and: 0.1, or: 0.25, xor: 0.75}";
    for term in ["series", "parallel", "fallback"] {
        let structure = format!("  structure:\n    {term}: [g]\n");
        assert_eq!(
            derived(&document(&structure, &kpi("reliability", rates), "")),
            0.1,
            "{term}"
        );
    }
    let structure = "  structure:\n    mux:\n      - {weight: 7, of: g}\n";
    assert_eq!(
        derived(&document(structure, &kpi("reliability", rates), "")),
        0.1
    );
}

#[test]
fn mux_is_the_weighted_expectation() {
    let structure =
        "  structure:\n    mux:\n      - {weight: 3, of: g}\n      - {weight: 1, of: h}\n";
    for (compose, figures, value) in [
        ("additive", FIGURES, (3.0 * 2.0 + 5.0) / 4.0),
        ("critical", FIGURES, (3.0 * 2.0 + 5.0) / 4.0),
        ("reliability", RATES, (3.0 * 0.5 + 0.25) / 4.0),
    ] {
        assert_eq!(
            derived(&document(structure, &kpi(compose, figures), "")),
            value,
            "{compose}"
        );
    }
}

#[test]
fn count_and_share_measure_over_every_tick() {
    let kpis = "    - {name: high, unit: ticks, better: lower, compose: measured, measure: {count: {eq: [h.z, true]}}}
    - {name: out, unit: ratio, better: higher, compose: measured, measure: {share: {eq: [z, true]}}}
";
    let expect = report(&document("  structure: g\n", kpis, SCENARIOS));
    let measured: Vec<Option<f64>> = expect
        .kpis
        .iter()
        .map(|reading| reading.measured.map(Number::get))
        .collect();
    assert_eq!(measured, [Some(2.0), Some(1.0 / 3.0)]);
    assert!(expect.kpis.iter().all(|reading| reading.derived.is_none()));
    assert_eq!(expect.findings, []);
}

/// A gap equal to the tolerance is no finding; one above it is.
#[test]
fn a_gap_above_the_tolerance_is_a_finding_and_an_equal_one_is_not() {
    let structure = "  structure: g\n";
    let rate = |tolerance: &str| {
        format!(
            "    - {{name: r, unit: probability, better: higher, compose: reliability, \
             figures: {{and: 0.5, or: 0.5, xor: 0.5}}, measure: {{share: {{eq: [g.z, true]}}}}, \
             tolerance: {tolerance}}}\n"
        )
    };
    let below = report(&document(
        structure,
        &rate("0.16666666666666666"),
        SCENARIOS,
    ));
    assert_eq!(
        below.findings.len(),
        1,
        "0.5 - 1/3 is 0.16666666666666669 in binary64"
    );
    let equal = report(&document(
        structure,
        &rate("0.16666666666666669"),
        SCENARIOS,
    ));
    assert_eq!(equal.findings, [], "{equal:?}");
    let gap = report(&document(structure, &rate("0.125"), SCENARIOS));
    let finding = gap.findings.first().expect("one finding");
    assert_eq!(finding.finding, FindingKind::Gap);
    assert_eq!(finding.gap.map(Number::get), Some(0.5 - 1.0 / 3.0));
    assert_eq!(finding.tolerance.map(Number::get), Some(0.125));
}

#[test]
fn a_value_outside_its_bounds_is_a_finding_and_exits_zero() {
    let kpis = "    - {name: cost, unit: units, better: lower, max: 9, compose: additive, figures: {and: 2, or: 5, xor: 3}}\n";
    let expect = report(&document("  structure:\n    series: [g, h, m]\n", kpis, ""));
    let finding = expect.findings.first().expect("one finding");
    assert_eq!(finding.finding, FindingKind::OutOfBounds);
    assert_eq!(finding.value.map(Number::get), Some(10.0));
    assert_eq!(finding.max.map(Number::get), Some(9.0));
    assert_eq!(finding.min, None);
}

#[test]
fn a_failing_scenario_ends_kpi_when_a_kpi_is_measured() {
    let failing = SCENARIOS.replace("out: {z: true}", "out: {z: false}");
    let measured = "    - {name: n, unit: ticks, better: lower, compose: measured, measure: {count: {eq: [z, true]}}}\n";
    let document_text = document("  structure: g\n", measured, &failing);
    let document = parsed(&document_text).expect("admitted");
    assert!(matches!(
        kpi_document(&document),
        Err(RunError::Failed(failure)) if failure.name == "walk" && failure.tick == 1
    ));
    let derived_only = document_text_without_measure(&failing);
    let document = parsed(&derived_only).expect("admitted");
    assert!(kpi_document(&document).is_ok(), "no KPI is measured");
}

fn document_text_without_measure(scenarios: &str) -> String {
    document("  structure: g\n", &kpi("additive", FIGURES), scenarios)
}

/// An entry's structure is walked at once, its instances below the instance's path.
#[test]
fn an_entry_is_walked_through_its_own_structure() {
    let text = "\
format: gatter/1
composites:
  - name: pair
    summary: Two gates.
    inputs: [{name: p, type: bool}, {name: r, type: bool}]
    outputs: [{name: z, type: bool}]
    instances:
      - {name: u, kind: and, params: {t: bool}}
      - {name: v, kind: or, params: {t: bool}}
    connections:
      - {from: p, to: u.a}
      - {from: r, to: u.b}
      - {from: u.z, to: v.a}
      - {from: r, to: v.b}
      - {from: v.z, to: z}
    structure:
      series: [u, v, w]
composite:
  name: top
  summary: One pair.
  inputs: [{name: x, type: bool}, {name: y, type: bool}]
  outputs: [{name: z, type: bool}]
  instances:
    - {name: e, kind: pair}
  connections:
    - {from: x, to: e.p}
    - {from: y, to: e.r}
    - {from: e.z, to: z}
  structure: e
  kpis:
    - {name: cost, unit: units, better: lower, compose: additive, figures: {and: 2, or: 5}}
";
    let document = parsed(text).expect("admitted");
    match kpi_document(&document) {
        Err(RunError::Refused(refusal)) => assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (RefusalWord::UnknownInstance, "top/e/w")
        ),
        other => panic!("{other:?}"),
    }
    let fixed = text.replace("[u, v, w]", "[u, v]");
    assert_eq!(derived(&fixed), 7.0);
    let at_limit = fixed.replace("{and: 2, or: 5}", "{and: 600000000, or: 400000000}");
    assert_eq!(derived(&at_limit), 1e9);
    let past = fixed.replace("{and: 2, or: 5}", "{and: 600000000, or: 400000001}");
    match kpi_document(&parsed(&past).expect("admitted")) {
        Err(RunError::Refused(refusal)) => {
            assert_eq!(
                (refusal.word, refusal.at.as_str()),
                (RefusalWord::InvalidKpi, "top/e"),
                "{refusal}"
            );
            assert!(refusal.detail.contains("`cost`"), "{refusal}");
        }
        other => panic!("{other:?}"),
    }
}

/// The InvalidKpi refusal of `text` under `gatter kpi`: its word and place.
fn kpi_refusal(text: &str) -> (RefusalWord, String) {
    match kpi_document(&parsed(text).unwrap_or_else(|refusal| panic!("refused: {refusal}"))) {
        Err(RunError::Refused(refusal)) => (refusal.word, refusal.at),
        other => panic!("{other:?}"),
    }
}

/// Rule `kpi-compose`: `kpi_value_limit` bounds every value of a composition, a running sum
/// whose end is back within the limit and a `mux` numerator whose expectation is within it
/// included; the first value past it is `InvalidKpi` at the composite whose structure is
/// walked. A greatest-of and a probability never pass it.
#[test]
fn every_value_of_a_composition_is_held_to_the_value_limit() {
    let invalid = (RefusalWord::InvalidKpi, "tri".to_owned());
    let swing = kpi(
        "additive",
        "{and: 600000000, or: 600000000, xor: -900000000}",
    );
    assert_eq!(
        kpi_refusal(&document(
            "  structure:\n    series: [g, h, m]\n",
            &swing,
            ""
        )),
        invalid,
        "6e8 + 6e8 passes the limit before -9e8 brings the sum back"
    );
    assert_eq!(
        derived(&document(
            "  structure:\n    series: [g, m, h]\n",
            &swing,
            ""
        )),
        3e8,
        "6e8 - 9e8 + 6e8 stays within the limit at every step"
    );
    let near = kpi("additive", "{and: 400000000, or: 400000000, xor: 1}");
    for weights in [(3, 1), (1, 2)] {
        let structure = format!(
            "  structure:\n    mux:\n      - {{weight: {}, of: g}}\n      - {{weight: {}, of: h}}\n",
            weights.0, weights.1
        );
        assert_eq!(
            kpi_refusal(&document(&structure, &near, "")),
            invalid,
            "{weights:?}: the numerator is 1.6e9 or 1.2e9, the expectation 4e8"
        );
    }
    let one_each =
        "  structure:\n    mux:\n      - {weight: 1, of: g}\n      - {weight: 1, of: h}\n";
    assert_eq!(derived(&document(one_each, &near, "")), 4e8);
    assert_eq!(
        derived(&document(
            "  structure:\n    parallel: [g, h, m]\n",
            &kpi(
                "critical",
                "{and: 1000000000, or: 1000000000, xor: 1000000000}"
            ),
            ""
        )),
        1e9
    );
}

/// Shape `composite`, key `structure`: there exactly when the top composite has a `kpis` key,
/// `kpis: []` and measured KPIs included; refused at the key that is there, after the faults
/// inside `kpis`.
#[test]
fn a_structure_is_there_exactly_when_kpis_is() {
    let no_kpis = document("  structure: g\n", "", "").replace("  kpis:\n", "");
    refused_by_reader(&no_kpis, "composite.structure");
    let empty = document("", "", "").replace("  kpis:\n", "  kpis: []\n");
    refused_by_reader(&empty, "composite.kpis");
    let both_empty = document("  structure: g\n", "", "").replace("  kpis:\n", "  kpis: []\n");
    parsed(&both_empty).unwrap_or_else(|refusal| panic!("{refusal}"));
    let measured = "    - {name: n, unit: ticks, better: lower, compose: measured, measure: {count: {eq: [z, true]}}}\n";
    refused_by_reader(&document("", measured, SCENARIOS), "composite.kpis");
    let no_better = "    - {name: n, unit: ticks, compose: additive, figures: {and: 1}}\n";
    refused_by_reader(&document("", no_better, ""), "composite.kpis[0].better");
}

#[test]
fn a_figure_that_is_not_finite_or_too_large_is_refused_at_its_key() {
    for figures in [
        "{and: .nan, or: 5, xor: 3}",
        "{and: .inf, or: 5, xor: 3}",
        "{and: 1000000001, or: 5, xor: 3}",
        "{and: -1000000000.5, or: 5, xor: 3}",
    ] {
        refused_by_reader(
            &document("  structure: g\n", &kpi("additive", figures), ""),
            "composite.kpis[0].figures.and",
        );
    }
    refused_by_reader(
        &document(
            "  structure: g\n",
            &kpi("reliability", "{and: 1.5, or: 0.5, xor: 0.5}"),
            "",
        ),
        "composite.kpis[0].figures.and",
    );
    assert_eq!(
        derived(&document(
            "  structure: g\n",
            &kpi("additive", "{and: -1000000000, or: 5, xor: 3}"),
            ""
        )),
        -1e9
    );
}

#[test]
fn the_keys_a_compose_word_takes_are_held() {
    let measured = "    - {name: n, unit: ticks, better: lower, compose: measured, figures: {and: 1}, measure: {count: {eq: [z, true]}}}\n";
    refused_by_reader(
        &document("", measured, SCENARIOS),
        "composite.kpis[0].figures",
    );
    let no_figures = "    - {name: n, unit: ticks, better: lower, compose: additive}\n";
    refused_by_reader(
        &document("  structure: g\n", no_figures, ""),
        "composite.kpis[0].figures",
    );
    let no_measure = "    - {name: n, unit: ticks, better: lower, compose: measured}\n";
    refused_by_reader(&document("", no_measure, ""), "composite.kpis[0].measure");
    let stray = "    - {name: n, unit: ticks, better: lower, compose: additive, figures: {and: 1}, tolerance: 1}\n";
    refused_by_reader(
        &document("  structure: g\n", stray, ""),
        "composite.kpis[0].tolerance",
    );
    let negative = "    - {name: n, unit: ticks, better: lower, compose: additive, figures: {and: 1}, measure: {count: {eq: [z, true]}}, tolerance: -1}\n";
    refused_by_reader(
        &document("  structure: g\n", negative, SCENARIOS),
        "composite.kpis[0].tolerance",
    );
    let critical_probability =
        "    - {name: n, unit: probability, better: lower, compose: critical, figures: {and: 1}}\n";
    refused_by_reader(
        &document("  structure: g\n", critical_probability, ""),
        "composite.kpis[0].unit",
    );
    let two_lines =
        "    - {name: n, unit: \"a\\nb\", better: lower, compose: additive, figures: {and: 1}}\n";
    refused_by_reader(
        &document("  structure: g\n", two_lines, ""),
        "composite.kpis[0].unit",
    );
    let bad_measure = "    - {name: n, unit: ticks, better: lower, compose: measured, measure: {sum: {eq: [z, true]}}}\n";
    refused_by_reader(
        &document("", bad_measure, SCENARIOS),
        "composite.kpis[0].measure",
    );
}

#[test]
fn a_structure_of_another_shape_is_refused_at_its_key() {
    for structure in [
        "  structure: {series: []}\n",
        "  structure: {series: [g], parallel: [h]}\n",
        "  structure: {chain: [g]}\n",
        "  structure: {mux: [{weight: 0, of: g}]}\n",
        "  structure: {mux: [{weight: 1001, of: g}]}\n",
        "  structure: {mux: [g]}\n",
        "  structure: [g]\n",
        "  structure: G\n",
    ] {
        refused_by_reader(
            &document(structure, &kpi("additive", FIGURES), ""),
            "composite.structure",
        );
    }
}

#[test]
fn the_genetic_parameters_are_held_to_their_ranges() {
    let base = document("  structure: g\n", &kpi("additive", FIGURES), "");
    let search = |genetic: &str| {
        format!(
            "{base}search:\n  mode: exhaustive\n  require: []\n  points: []\n  genetic: {genetic}\n"
        )
    };
    for (genetic, at) in [
        ("{population: 1}", "search.genetic.population"),
        ("{generations: 0}", "search.genetic.generations"),
        ("{crossover: 101}", "search.genetic.crossover"),
        ("{mutation: 101}", "search.genetic.mutation"),
        ("{seed: -1}", "search.genetic.seed"),
        (
            "{population: 2049, generations: 1}",
            "search.genetic.generations",
        ),
        ("{generations: 256}", "search.genetic.generations"),
    ] {
        refused_by_reader(&search(genetic), at);
    }
    for genetic in [
        "{population: 2048, generations: 1}",
        "{seed: 18446744073709551615, population: 16, generations: 255, crossover: 0, mutation: 100}",
    ] {
        parsed(&search(genetic)).unwrap_or_else(|refusal| panic!("{genetic}: {refusal}"));
    }
}

/// A search result of a composite that declares KPIs states its `front`; one that declares
/// none states no `front`.
#[test]
fn the_front_of_a_search_result_is_there_exactly_with_kpis() {
    let with_kpis = document("  structure: g\n", &kpi("additive", FIGURES), "");
    let search = "search:\n  mode: exhaustive\n  require: []\n  points: []\n  expect:\n    product: 1\n    rows:\n      - {delta: [], verdict: passes, kpis: {k: 2}}\n";
    refused_by_reader(&format!("{with_kpis}{search}"), "search.expect");
    let with_front =
        format!("{with_kpis}{search}    front:\n      - {{delta: [], kpis: {{k: 2}}}}\n");
    parsed(&with_front).unwrap_or_else(|refusal| panic!("{refusal}"));
    let without = with_kpis
        .split("  kpis:\n")
        .next()
        .expect("the composite")
        .replace("  structure: g\n", "");
    let stray = format!(
        "{without}search:\n  mode: exhaustive\n  require: []\n  points: []\n  expect:\n    product: 1\n    rows: [{{delta: [], verdict: passes}}]\n    front: []\n"
    );
    refused_by_reader(&stray, "search.expect.front");
}

#[test]
fn a_refusal_document_states_no_kpi_result() {
    let text = format!(
        "{}kpi:\n  expect: {{kpis: [], findings: []}}\nrefuse: {{command: kpi, word: InvalidKpi, at: tri}}\n",
        document("  structure: g\n", &kpi("additive", FIGURES), "")
    );
    refused_by_reader(&text, "kpi.expect");
}

/// Rule `kpi`: an integer below 2^53 prints as an integer (a negative zero as `0`), any other
/// number as the shortest decimal that reads back the same, with no exponent.
#[test]
fn a_number_prints_as_an_integer_or_a_plain_decimal() {
    let printed = |value: f64| Number::new(value).map(|number| number.to_string());
    assert_eq!(printed(5.0).as_deref(), Some("5"));
    assert_eq!(printed(-0.0).as_deref(), Some("0"));
    assert_eq!(printed(-3.0).as_deref(), Some("-3"));
    assert_eq!(printed(0.7998046875).as_deref(), Some("0.7998046875"));
    assert_eq!(printed(0.1).as_deref(), Some("0.1"));
    assert_eq!(printed(1e-7).as_deref(), Some("0.0000001"));
    assert_eq!(printed(2.5e-12).as_deref(), Some("0.0000000000025"));
    assert_eq!(
        printed(9_007_199_254_740_992.0).as_deref(),
        Some("9007199254740992")
    );
    assert_eq!(printed(f64::NAN), None);
    assert_eq!(printed(f64::INFINITY), None);
}

#[test]
fn equal_numbers_are_equal_whatever_their_spelling() {
    let text = |value: &str| {
        format!(
            "{}kpi:\n  expect:\n    kpis: [{{name: k, unit: units, derived: {value}}}]\n    findings: []\n",
            document("  structure: g\n", &kpi("additive", FIGURES), "")
        )
    };
    let expected = |value: &str| {
        parsed(&text(value))
            .ok()
            .and_then(|document| document.kpi)
            .and_then(|section| section.expect)
    };
    for spelling in ["2", "2.0", "2.000", "0.2e1"] {
        let document = parsed(&text(spelling)).expect("admitted");
        assert_eq!(
            kpi_document(&document).ok(),
            expected(spelling),
            "{spelling}"
        );
    }
}
