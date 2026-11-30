//! The genetic search (rules `prng`, `genetic` and `front` of `spec/meta/semantics.yaml`):
//! the generator's published outputs, the result `spec/examples/kpi.yaml` states, a front equal
//! to the exhaustive search's on a space far larger than the population, the same bytes on any
//! number of threads, and what crossover, mutation and stillborn children do.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use gatter_core::{CompositeDocument, Edit, GeneticExpect, RefusalWord, Verdict};
use gatter_variant::{Prng, Search, SearchError, Sequential, Variant, genetic, search};

use crate::support::{Recording, Reverse, Threaded, composite_document, spec_composite};

const KPI: &str = "examples/kpi.yaml";

/// SplitMix64's first outputs from the seed 0, as rule `prng` states them.
#[test]
fn splitmix64_gives_the_published_outputs_from_seed_0() {
    let mut prng = Prng::new(0);
    let drawn: Vec<u64> = (0..4).map(|_| prng.next_u64()).collect();
    assert_eq!(
        drawn,
        [
            0xE220_A839_7B1D_CDAF,
            0x6E78_9E6A_A1B9_65F4,
            0x06C4_5D18_8009_454F,
            0xF88B_B8A8_724C_81EC
        ]
    );
}

/// The outputs of the reference implementation (`splitmix64.c`) from the seed 1234567, as
/// published with it.
#[test]
fn splitmix64_gives_the_published_outputs_from_seed_1234567() {
    let mut prng = Prng::new(1_234_567);
    let drawn: Vec<u64> = (0..5).map(|_| prng.next_u64()).collect();
    assert_eq!(
        drawn,
        [
            6_457_827_717_110_365_317,
            3_203_168_211_198_807_973,
            9_817_491_932_198_370_423,
            4_593_380_528_125_082_431,
            16_408_922_859_458_223_821
        ]
    );
}

/// `below(n)` rejects every draw under `2^64 mod n` and gives the first other one modulo n;
/// `below(1)` takes one draw and gives 0; a chance is one `below(100)`.
#[test]
fn below_is_uniform_by_rejection_and_a_chance_is_one_draw() {
    let n: u64 = (1 << 63) + 1;
    let rejected_under = n.wrapping_neg() % n;
    assert_eq!(rejected_under, (1 << 63) - 1);
    for seed in 0..64 {
        let mut raw = Prng::new(seed);
        let mut draws = 0;
        let expected = loop {
            let draw = raw.next_u64();
            draws += 1;
            if draw >= rejected_under {
                break draw % n;
            }
        };
        let mut prng = Prng::new(seed);
        assert_eq!(prng.below(n), expected, "seed {seed}");
        let mut after = Prng::new(seed);
        for _ in 0..draws {
            after.next_u64();
        }
        assert_eq!(
            prng.next_u64(),
            after.next_u64(),
            "seed {seed}: draws taken"
        );
    }
    let mut one = Prng::new(9);
    let mut raw = Prng::new(9);
    assert_eq!(one.below(1), 0);
    raw.next_u64();
    assert_eq!(one.next_u64(), raw.next_u64());
    let mut chance = Prng::new(3);
    let mut hundred = Prng::new(3);
    let percent = hundred.below(100);
    assert!(chance.chance(percent + 1));
    let mut chance = Prng::new(3);
    assert!(!chance.chance(percent));
}

fn file_result() -> GeneticExpect {
    spec_composite(KPI)
        .search
        .and_then(|search| search.genetic)
        .and_then(|genetic| genetic.expect)
        .expect("kpi.yaml states its genetic result")
}

/// The acceptance of the genetic search: the file's seed gives the result the file states,
/// whatever the executor does with the batches.
#[test]
fn example_kpi_genetic_gives_the_result_the_file_states() {
    let document = spec_composite(KPI);
    let expected = file_result();
    assert_eq!(genetic(&document, None, &Sequential), Ok(expected.clone()));
    assert_eq!(genetic(&document, None, &Reverse), Ok(expected.clone()));
    assert_eq!(genetic(&document, None, &Threaded(4)), Ok(expected));
}

/// The population is the whole space of 12 variants, so every seed reaches the same front,
/// evaluates 12 variants and finds 6 stillborn (rule `genetic`).
#[test]
fn example_kpi_genetic_reaches_the_same_front_from_every_seed() {
    let document = spec_composite(KPI);
    let expected = file_result();
    for seed in [0, 1, 2, 99, u64::MAX] {
        let result = genetic(&document, Some(seed), &Sequential).expect("the search runs");
        assert_eq!(
            result,
            GeneticExpect {
                seed,
                ..expected.clone()
            }
        );
    }
}

/// The exhaustive table of the file: every row, its KPIs and its `front`.
#[test]
fn example_kpi_search_gives_the_table_and_front_the_file_states() {
    let document = spec_composite(KPI);
    let expected = document
        .search
        .as_ref()
        .and_then(|search| search.expect.clone())
        .expect("kpi.yaml states its search result");
    assert_eq!(search(&document, &Sequential), Ok(expected.clone()));
    assert_eq!(search(&document, &Reverse), Ok(expected));
}

#[test]
fn a_genetic_search_needs_declared_kpis() {
    let document = spec_composite("examples/confirm.yaml");
    match genetic(&document, None, &Sequential) {
        Err(SearchError::Refused(refusal)) => assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (RefusalWord::MalformedDocument, "composite.kpis")
        ),
        other => panic!("{other:?}"),
    }
}

/// A kind point value the KPIs cannot be derived for is refused at the value, before any
/// variant is evaluated, by both searches (rule `search`).
#[test]
fn refusals_kpi_search_value_figure_is_refused_at_the_value() {
    let document = spec_composite("refusals/kpi-search-value-figure.yaml");
    let expected = document.refuse.clone().expect("a refusal document");
    let recording = Recording::default();
    for result in [
        search(&document, &recording).map(|_| ()),
        genetic(&document, None, &recording).map(|_| ()),
    ] {
        match result {
            Err(SearchError::Refused(refusal)) => assert_eq!(
                (refusal.word, refusal.at.as_str()),
                (expected.word, expected.at.as_str()),
                "{}",
                refusal.detail
            ),
            other => panic!("{other:?}"),
        }
    }
    assert!(recording.batches.borrow().is_empty());
}

/// A value listed twice in one point is refused at its second occurrence, before any variant is
/// evaluated, by both searches (rule `search`), for a kind point and a source point alike.
#[test]
fn refusals_search_value_twice_is_refused_at_the_second_occurrence() {
    let document = spec_composite("refusals/search-value-twice.yaml");
    let expected = document.refuse.clone().expect("a refusal document");
    let mut source = document.clone();
    if let Some(search) = source.search.as_mut()
        && let Some(point) = search.points.first_mut()
    {
        point.point = gatter_core::PointKind::Source;
        point.at = "g.b".to_owned();
        point.values = ["y", "x", "y"].map(str::to_owned).to_vec();
    }
    let recording = Recording::default();
    for (document, at) in [
        (&document, expected.at.as_str()),
        (&source, "search.points[0].values[2]"),
    ] {
        for result in [
            search(document, &recording).map(|_| ()),
            genetic(document, None, &recording).map(|_| ()),
        ] {
            match result {
                Err(SearchError::Refused(refusal)) => assert_eq!(
                    (refusal.word, refusal.at.as_str()),
                    (RefusalWord::MalformedDocument, at),
                    "{}",
                    refusal.detail
                ),
                other => panic!("{other:?}"),
            }
        }
    }
    assert!(recording.batches.borrow().is_empty());
}

/// A chain of `gates` gates whose kinds are mutation points over `or`, `and` and `xor`, with
/// two scenarios some variants fail, three derived KPIs that pull apart and one measured;
/// with `looped`, a source point that closes a loop through the last gate (stillborn).
pub fn ladder(gates: usize, looped: bool, genetic: &str) -> CompositeDocument {
    let mut text = String::from(
        "format: gatter/1\ncomposite:\n  name: ladder\n  summary: Gates in a chain.\n  inputs:\n    - {name: a, type: bool}\n    - {name: b, type: bool}\n  outputs:\n    - {name: z, type: bool}\n  instances:\n",
    );
    for gate in 1..=gates {
        text.push_str(&format!(
            "    - {{name: g{gate}, kind: or, params: {{t: bool}}}}\n"
        ));
    }
    text.push_str("  connections:\n    - {from: a, to: g1.a}\n    - {from: b, to: g1.b}\n");
    for gate in 2..=gates {
        let previous = gate - 1;
        text.push_str(&format!(
            "    - {{from: g{previous}.z, to: g{gate}.a}}\n    - {{from: b, to: g{gate}.b}}\n"
        ));
    }
    text.push_str(&format!("    - {{from: g{gates}.z, to: z}}\n"));
    text.push_str(
        "  scenarios:\n    - name: walk\n      ticks:\n        - {in: {a: true, b: false}, out: {z: true}}\n        - {in: {a: false, b: false}, out: {z: false}}\n",
    );
    let names = |range: std::ops::RangeInclusive<usize>| {
        range
            .map(|gate| format!("g{gate}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    text.push_str(&format!(
        "  structure:\n    series:\n      - parallel: [{}]\n      - fallback: [{}]\n      - g{gates}\n",
        names(1..=2),
        names(3..=gates - 1)
    ));
    text.push_str(
        "  kpis:\n    - {name: cost, unit: units, better: lower, compose: additive, figures: {or: 1, and: 2, xor: 3}}\n    - {name: depth, unit: levels, better: lower, compose: critical, figures: {or: 3, and: 1, xor: 2}}\n    - {name: rate, unit: probability, better: higher, compose: reliability, figures: {or: 0.75, and: 0.875, xor: 0.9375}}\n    - {name: highs, unit: ticks, better: lower, compose: measured, measure: {count: {eq: [g1.z, true]}}}\n",
    );
    text.push_str("search:\n  mode: exhaustive\n  require: []\n  points:\n");
    for gate in 1..=gates {
        text.push_str(&format!(
            "    - {{name: k{gate}, point: kind, at: g{gate}, values: [or, and, xor]}}\n"
        ));
    }
    if looped {
        let previous = gates - 1;
        text.push_str(&format!(
            "    - {{name: back, point: source, at: g{gates}.a, values: [g{previous}.z, g{gates}.z]}}\n"
        ));
    }
    text.push_str(&format!("  genetic: {genetic}\n"));
    composite_document(&text)
}

/// The genetic front equals the exhaustive front over the same KPIs when the search has met
/// every member of it; gives (variants, evaluated, front size).
pub fn genetic_front_is_exhaustive_front(
    document: &CompositeDocument,
    threads: usize,
    looped: bool,
) -> (usize, u64, usize) {
    let table = search(document, &Sequential).expect("the exhaustive search runs");
    let exhaustive = table
        .front
        .clone()
        .expect("a composite with KPIs has a front");
    let one = genetic(document, None, &Threaded(1)).expect("the genetic search runs");
    let many = genetic(document, None, &Threaded(threads)).expect("the genetic search runs");
    assert_eq!(
        format!("{one:?}"),
        format!("{many:?}"),
        "1 and {threads} threads"
    );
    assert_eq!(one.front, exhaustive);
    let stillborn = table
        .rows
        .iter()
        .filter(|row| row.verdict == Verdict::Stillborn)
        .count();
    assert_eq!(
        (stillborn > 0, one.stillborn > 0),
        (looped, looped),
        "the space holds stillborn variants exactly with the loop point"
    );
    assert!(
        table
            .rows
            .iter()
            .any(|row| row.verdict == Verdict::FailsScenarios),
        "the space holds variants that fail their scenarios"
    );
    eprintln!(
        "{} variants, {} evaluated ({} stillborn), front of {}",
        table.rows.len(),
        one.evaluated,
        one.stillborn,
        exhaustive.len()
    );
    (table.rows.len(), one.evaluated, exhaustive.len())
}

/// The coordinator's differential case: 486 variants, a population of 8; the genetic front
/// equals the exhaustive one, with 1 and 4 threads alike, in under 10 s.
#[test]
fn a_population_of_8_finds_the_exhaustive_front_of_486_variants() {
    let started = Instant::now();
    let document = ladder(5, true, "{seed: 3, population: 8, generations: 120}");
    let (variants, evaluated, front) = genetic_front_is_exhaustive_front(&document, 4, true);
    assert_eq!(variants, 486);
    assert!(
        evaluated < 486,
        "the search met every variant ({evaluated}), so it tests no evolution"
    );
    assert!(front >= 3, "a front of {front} tests little");
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(10),
        "took {elapsed:?}, over 10 s"
    );
}

/// The slow lane's case (`task slow`): 2,187 variants, a population of 16.
#[test]
#[ignore = "run by `task slow`: a larger genetic search against the exhaustive one"]
fn slow_a_population_of_16_finds_the_exhaustive_front_of_2187_variants() {
    let document = ladder(7, false, "{seed: 11, population: 16, generations: 255}");
    let (variants, evaluated, front) = genetic_front_is_exhaustive_front(&document, 4, false);
    assert_eq!(variants, 2187);
    assert!(evaluated < 2187, "{evaluated}");
    assert!(front >= 3, "{front}");
}

/// The genome of a delta over `ladder(5, true, ..)`: one value index per point.
fn genome(delta: &[Edit]) -> Vec<usize> {
    let mut genome = vec![0; 6];
    for edit in delta {
        let point: usize = match edit.point.as_str() {
            "back" => 5,
            name => name
                .trim_start_matches('k')
                .parse::<usize>()
                .map_or(0, |gate| gate - 1),
        };
        let value = match edit.value.as_str() {
            "and" => 1,
            "xor" => 2,
            _ => 1,
        };
        if let Some(slot) = genome.get_mut(point) {
            *slot = value;
        }
    }
    genome
}

fn distance(left: &[usize], right: &[usize]) -> usize {
    left.iter().zip(right).filter(|(a, b)| a != b).count()
}

/// The first batch is the base and then distinct draws; each genome is evaluated once; the
/// stillborn ones are counted among the evaluated (rule `genetic`).
#[test]
fn each_genome_is_evaluated_once_and_stillborn_ones_are_counted() {
    let document = ladder(5, true, "{seed: 5, population: 8, generations: 30}");
    let recording = Recording::default();
    let result = genetic(&document, None, &recording).expect("runs");
    let batches = recording.batches.borrow();
    let first = batches.first().expect("a first batch");
    assert_eq!(first.len(), 8);
    assert_eq!(first.first(), Some(&Vec::new()), "the base comes first");
    let all: Vec<&Vec<Edit>> = batches.iter().flatten().collect();
    let distinct: BTreeSet<&Vec<Edit>> = all.iter().copied().collect();
    assert_eq!(distinct.len(), all.len(), "a genome was evaluated twice");
    assert_eq!(result.evaluated, all.len() as u64);
    let base = Search::new(&document).expect("admitted");
    let stillborn = all
        .iter()
        .filter(|delta| {
            let row = base.evaluate(&Variant {
                index: 0,
                delta: delta.to_vec(),
            });
            row.row.is_ok_and(|row| row.verdict == Verdict::Stillborn)
        })
        .count();
    assert_eq!(result.stillborn, stillborn as u64);
    assert!(stillborn > 0);
}

/// With no crossover and no mutation every child is a copy of a parent: nothing after the
/// first batch is new.
#[test]
fn without_crossover_and_mutation_no_child_is_new() {
    let document = ladder(
        5,
        true,
        "{population: 8, generations: 10, crossover: 0, mutation: 0}",
    );
    let recording = Recording::default();
    let result = genetic(&document, None, &recording).expect("runs");
    let batches = recording.batches.borrow();
    assert!(batches.iter().skip(1).all(Vec::is_empty), "{batches:?}");
    assert_eq!(result.evaluated, 8);
}

/// With mutation always and no crossover, every new child differs from some genome met
/// before it in exactly one point: a mutation changes one point, and always changes it.
#[test]
fn a_mutation_changes_exactly_one_point() {
    let document = ladder(
        5,
        true,
        "{population: 8, generations: 20, crossover: 0, mutation: 100}",
    );
    let recording = Recording::default();
    genetic(&document, None, &recording).expect("runs");
    let batches = recording.batches.borrow();
    let mut met: Vec<Vec<usize>> = batches
        .first()
        .map(|batch| batch.iter().map(|delta| genome(delta)).collect())
        .unwrap_or_default();
    let mut children = 0;
    for batch in batches.iter().skip(1) {
        for delta in batch {
            let child = genome(delta);
            assert!(
                met.iter().any(|parent| distance(parent, &child) == 1),
                "{delta:?} is one point away from no genome met before"
            );
            children += 1;
        }
        met.extend(batch.iter().map(|delta| genome(delta)));
    }
    assert!(children > 0);
}

/// With crossover always and no mutation, every point of every new child comes from a genome
/// met before (crossover at disjoint points, each point from one parent).
#[test]
fn a_crossover_takes_each_point_from_a_parent() {
    let document = ladder(
        5,
        true,
        "{population: 8, generations: 20, crossover: 100, mutation: 0}",
    );
    let recording = Recording::default();
    genetic(&document, None, &recording).expect("runs");
    let batches = recording.batches.borrow();
    let mut met: Vec<Vec<usize>> = Vec::new();
    for batch in batches.iter() {
        for delta in batch {
            let child = genome(delta);
            if !met.is_empty() {
                for (point, value) in child.iter().enumerate() {
                    assert!(
                        met.iter().any(|parent| parent.get(point) == Some(value)),
                        "point {point} of {delta:?} comes from no genome met before"
                    );
                }
            }
        }
        met.extend(batch.iter().map(|delta| genome(delta)));
    }
}

/// Another seed draws other genomes; the result names the seed it used.
#[test]
fn the_seed_changes_the_draws_and_is_named() {
    let document = ladder(5, true, "{seed: 1, population: 8, generations: 5}");
    let first = Recording::default();
    let second = Recording::default();
    let one = genetic(&document, None, &first).expect("runs");
    let two = genetic(&document, Some(2), &second).expect("runs");
    assert_eq!((one.seed, two.seed), (1, 2));
    assert_ne!(*first.batches.borrow(), *second.batches.borrow());
}
