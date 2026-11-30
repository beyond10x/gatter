//! The genetic search (design § 7.4; rule `genetic` of `spec/meta/semantics.yaml`): a genome
//! is one value index per point, crossover takes each point from one of two parents, mutation
//! changes one point, a child `check` refuses is stillborn, and the survivors are the best of
//! the parents and children by non-dominated rank. Every draw is taken on the calling thread in
//! one fixed order and none reads a result of the batch being evaluated, so the host may
//! evaluate a batch on any number of threads and the result is the same.

use std::collections::{BTreeMap, BTreeSet};

use gatter_core::{
    Catalog, CompositeDocument, GeneticExpect, GeneticParameters, KpiBetter, Lifter, NoCheckpoints,
    Refusal, SearchResultRow, Verdict,
};
use gatter_explore::require_input_limit;

use crate::executor::Executor;
use crate::front::{front, ranks, vector};
use crate::point::malformed;
use crate::prng::Prng;
use crate::search::{Search, SearchError, Sizing};

/// One value index per point, in point order; 0 is the base value.
type Genome = Vec<usize>;

/// Searches the variants of `document`'s composite genetically, with the parameters of its
/// `search.genetic` and `seed` instead of the file's seed when given; each batch run by
/// `executor`.
pub fn genetic(
    document: &CompositeDocument,
    seed: Option<u64>,
    executor: &dyn Executor,
) -> Result<GeneticExpect, SearchError> {
    Genetic::new(document, seed)
        .map_err(SearchError::Refused)?
        .run(executor)
}

/// A genetic search whose base composite, points and parameters were admitted.
pub struct Genetic {
    search: Search,
    sizing: Sizing,
    parameters: GeneticParameters,
}

impl Genetic {
    /// Admits the genetic search of `document` (rule `genetic`): the composite declares KPIs
    /// (else `MalformedDocument` at `composite.kpis`), then the steps of rule `search` that come
    /// before its product and its `require` bound; the product is not held to `search_limit`.
    /// `seed` replaces the seed of the file.
    pub fn new(document: &CompositeDocument, seed: Option<u64>) -> Result<Self, Refusal> {
        Self::with_atoms(document, Catalog::atoms(), seed)
    }

    /// [`Genetic::new`] over the atoms of `atoms` instead of the kernel's atoms alone.
    pub fn with_atoms(
        document: &CompositeDocument,
        atoms: Catalog,
        seed: Option<u64>,
    ) -> Result<Self, Refusal> {
        if document.composite.kpis.is_empty() {
            return Err(malformed(
                "composite.kpis",
                "a genetic search ranks variants by their KPIs, and the composite declares none",
            ));
        }
        let (search, circuit) = Search::admit(document, atoms)?;
        if let Some(section) = &document.search
            && !section.require.is_empty()
        {
            require_input_limit(&circuit)?;
        }
        let sizing = search.sizing()?;
        let mut parameters = GeneticParameters::of(
            document
                .search
                .as_ref()
                .and_then(|section| section.genetic.as_ref()),
        );
        if let Some(seed) = seed {
            parameters.seed = seed;
        }
        Ok(Self {
            search,
            sizing,
            parameters,
        })
    }

    /// The parameters the search runs with.
    pub fn parameters(&self) -> GeneticParameters {
        self.parameters
    }

    /// Runs the search: the first population, then each generation's children, each batch of
    /// genomes not yet evaluated handed to `executor`; gives the seed, the distinct variants
    /// evaluated, the stillborn ones among them and the Pareto front of every one.
    pub fn run(&self, executor: &dyn Executor) -> Result<GeneticExpect, SearchError> {
        self.run_with(executor, &NoCheckpoints)
    }

    /// [`Genetic::run`], the learned nodes of the base circuit lifted through `lifter` before
    /// the first variant and those of every variant before it is evaluated (rule `search`).
    pub fn run_with(
        &self,
        executor: &dyn Executor,
        lifter: &(dyn Lifter + Sync),
    ) -> Result<GeneticExpect, SearchError> {
        self.search
            .lift_base(lifter)
            .map_err(SearchError::Refused)?;
        let counts = self.search.value_counts();
        let better = self.search.directions();
        let population_size = usize::try_from(self.parameters.population).unwrap_or(usize::MAX);
        let space = counts.iter().fold(1_usize, |product, count| {
            product.saturating_mul(*count).min(population_size)
        });
        let size = population_size.min(space);
        let mut prng = Prng::new(self.parameters.seed);
        let mut evaluated: BTreeMap<Genome, SearchResultRow> = BTreeMap::new();
        let base: Genome = vec![0; counts.len()];
        let mut drawn: BTreeSet<Genome> = BTreeSet::from([base.clone()]);
        let mut first: Vec<Genome> = vec![base];
        while first.len() < size {
            let genome: Genome = counts.iter().map(|count| prng.index(*count)).collect();
            if drawn.insert(genome.clone()) {
                first.push(genome);
            }
        }
        self.evaluate(&first, &mut evaluated, executor, lifter)?;
        let mut population: Vec<Genome> = first
            .into_iter()
            .filter(|genome| !stillborn(&evaluated, genome))
            .collect();
        for _ in 0..self.parameters.generations {
            let children = self.children(&mut prng, &population, &evaluated, &better, size);
            let new: Vec<Genome> = children
                .iter()
                .enumerate()
                .filter(|(index, child)| {
                    !evaluated.contains_key(*child)
                        && !children
                            .iter()
                            .take(*index)
                            .any(|earlier| earlier == *child)
                })
                .map(|(_, child)| child.clone())
                .collect();
            self.evaluate(&new, &mut evaluated, executor, lifter)?;
            population = survivors(population, children, &evaluated, &better, size);
        }
        let stillborn = evaluated
            .values()
            .filter(|row| row.verdict == Verdict::Stillborn)
            .count();
        Ok(GeneticExpect {
            seed: self.parameters.seed,
            evaluated: u64::try_from(evaluated.len()).unwrap_or(u64::MAX),
            stillborn: u64::try_from(stillborn).unwrap_or(u64::MAX),
            front: front(&better, evaluated.values()),
        })
    }

    /// The `size` children of one generation, child by child, each by its draws in the order
    /// of rule `genetic`: two parents by tournament, crossover by chance, mutation by chance.
    fn children(
        &self,
        prng: &mut Prng,
        population: &[Genome],
        evaluated: &BTreeMap<Genome, SearchResultRow>,
        better: &[KpiBetter],
        size: usize,
    ) -> Vec<Genome> {
        let ranks = ranks(
            better,
            &population
                .iter()
                .map(|genome| evaluated.get(genome).and_then(vector))
                .collect::<Vec<_>>(),
        );
        let counts = self.search.value_counts();
        let movable: Vec<usize> = counts
            .iter()
            .enumerate()
            .filter(|(_, count)| **count >= 2)
            .map(|(point, _)| point)
            .collect();
        let mut children = Vec::with_capacity(size);
        for _ in 0..size {
            let first = tournament(prng, &ranks);
            let second = tournament(prng, &ranks);
            let (Some(first), Some(second)) = (population.get(first), population.get(second))
            else {
                continue;
            };
            let mut child = if prng.chance(self.parameters.crossover) {
                first
                    .iter()
                    .zip(second)
                    .map(|(own, other)| if prng.below(2) == 0 { *own } else { *other })
                    .collect()
            } else {
                first.clone()
            };
            if prng.chance(self.parameters.mutation) && !movable.is_empty() {
                let point = movable.get(prng.index(movable.len())).copied();
                if let Some(point) = point
                    && let (Some(count), Some(current)) = (counts.get(point), child.get_mut(point))
                {
                    let value = prng.index(count.saturating_sub(1));
                    *current = if value < *current { value } else { value + 1 };
                }
            }
            children.push(child);
        }
        children
    }

    /// Evaluates `batch` through `executor`, in its order, after holding each genome to
    /// `flatten_limit` (the first that passes it refuses the search); keeps every row by
    /// genome.
    fn evaluate(
        &self,
        batch: &[Genome],
        evaluated: &mut BTreeMap<Genome, SearchResultRow>,
        executor: &dyn Executor,
        lifter: &(dyn Lifter + Sync),
    ) -> Result<(), SearchError> {
        if batch.is_empty() {
            return Ok(());
        }
        let variants: Vec<_> = batch
            .iter()
            .enumerate()
            .map(|(index, genome)| self.search.variant(index, genome))
            .collect();
        for (genome, variant) in batch.iter().zip(&variants) {
            self.search
                .too_large(&self.sizing, genome, variant)
                .map_err(SearchError::Refused)?;
        }
        let rows = self.search.batch(variants, executor, lifter)?;
        for (genome, row) in batch.iter().zip(rows) {
            evaluated.insert(genome.clone(), row);
        }
        Ok(())
    }
}

/// Whether the row of `genome` is stillborn.
fn stillborn(evaluated: &BTreeMap<Genome, SearchResultRow>, genome: &Genome) -> bool {
    evaluated
        .get(genome)
        .is_some_and(|row| row.verdict == Verdict::Stillborn)
}

/// Two indexes below the population's size; the one of the lower rank, the lower index on
/// equal ranks.
fn tournament(prng: &mut Prng, ranks: &[usize]) -> usize {
    let left = prng.index(ranks.len());
    let right = prng.index(ranks.len());
    let rank = |index: usize| ranks.get(index).copied().unwrap_or(usize::MAX);
    match rank(left).cmp(&rank(right)) {
        std::cmp::Ordering::Less => left,
        std::cmp::Ordering::Greater => right,
        std::cmp::Ordering::Equal => left.min(right),
    }
}

/// The next population (rule `genetic`): the pool is the population and then the children in
/// birth order; a genome equal to an earlier one of the pool is removed, then every stillborn
/// one; the rest are ranked, stably sorted by rank, and the first `size` survive.
fn survivors(
    population: Vec<Genome>,
    children: Vec<Genome>,
    evaluated: &BTreeMap<Genome, SearchResultRow>,
    better: &[KpiBetter],
    size: usize,
) -> Vec<Genome> {
    let mut seen: BTreeSet<Genome> = BTreeSet::new();
    let mut pool: Vec<Genome> = Vec::with_capacity(population.len() + children.len());
    for genome in population.into_iter().chain(children) {
        if seen.insert(genome.clone()) {
            pool.push(genome);
        }
    }
    pool.retain(|genome| !stillborn(evaluated, genome));
    let ranks = ranks(
        better,
        &pool
            .iter()
            .map(|genome| evaluated.get(genome).and_then(vector))
            .collect::<Vec<_>>(),
    );
    let mut ranked: Vec<(usize, Genome)> = ranks.into_iter().zip(pool).collect();
    ranked.sort_by_key(|(rank, _)| *rank);
    ranked
        .into_iter()
        .take(size)
        .map(|(_, genome)| genome)
        .collect()
}
