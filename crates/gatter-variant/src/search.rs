//! The `exhaustive` search (design § 7.3; rule `search` of `spec/meta/semantics.yaml`), and
//! what it shares with the genetic search: the admission of the base composite and its points,
//! the evaluation of a variant, and the sizing of a variant against `flatten_limit`.

use std::fmt;

use gatter_core::{
    Catalog, Circuit, Command, Composite, CompositeDocument, Edit, EvaluationError,
    ExpectedPropertyFailure, ExpectedRefusal, ExpectedScenarioFailure, FLATTEN_LIMIT, Kpi,
    KpiBetter, KpiValues, Lifter, Name, NoCheckpoints, Number, Refusal, RefusalWord, RunError,
    SEARCH_LIMIT, SearchExpect, SearchMode, SearchResultRow, Sizes, Untrained, Verdict,
    bind_measures, check_sections, check_with, declared_kpis, derive_kpis, lift, measure_kpis,
    require_ticks, run_scenarios,
};
use gatter_explore::{ExploreError, explore, require_input_limit};

use crate::executor::{Executor, Variant, VariantResult};
use crate::front::front;
use crate::point::{self, Point, Target, malformed};

/// A search whose base composite and points were admitted: for an `exhaustive` search the
/// product is known and at most [`SEARCH_LIMIT`]; no variant has been applied or evaluated yet.
#[derive(Clone, Debug, PartialEq)]
pub struct Search {
    catalog: Catalog,
    base: Composite,
    points: Vec<Point>,
    require: Vec<Name>,
    bound: u32,
    product: u64,
    kpis: Vec<Kpi>,
}

/// Why a search gave no table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SearchError {
    /// The search was refused: before any variant, or by a variant's exploration.
    Refused(Refusal),
    /// The executor did not give exactly one result for a variant of the batch.
    Executor {
        /// The variant's index.
        variant: usize,
        /// How many results the executor gave for it.
        results: usize,
    },
    /// A learned node of a variant could not be evaluated (rule `evaluation`): the error names
    /// where its run was, with the variant's delta.
    Broken(EvaluationError),
}

impl From<Refusal> for SearchError {
    fn from(refusal: Refusal) -> Self {
        SearchError::Refused(refusal)
    }
}

impl fmt::Display for SearchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SearchError::Refused(refusal) => refusal.fmt(formatter),
            SearchError::Broken(error) => error.fmt(formatter),
            SearchError::Executor { variant, results } => write!(
                formatter,
                "the executor gave {results} results for variant {variant}, not one"
            ),
        }
    }
}

impl std::error::Error for SearchError {}

/// Searches the variants of `document`'s composite as its `search` states, the batch run by
/// `executor`. The rows do not depend on how the executor orders or spreads the batch.
pub fn search(
    document: &CompositeDocument,
    executor: &dyn Executor,
) -> Result<SearchExpect, SearchError> {
    Search::new(document)
        .map_err(SearchError::Refused)?
        .run(executor)
}

/// The sizes rule `search` holds a variant to: the size of the base circuit without the kinds
/// its `kind` points vary, and per point the size of each value (`None` for a `source` point).
pub(crate) struct Sizing {
    fixed: u64,
    varied: Vec<Option<Vec<u64>>>,
}

impl Search {
    /// Admits the search of `document`, in this order: the document has a `search`; `check`
    /// admits the base composite, and its `explore` result agrees with it
    /// ([`gatter_core::check_sections`]); the points fit it, each in point order (rule `search`);
    /// when the composite declares KPIs, steps 1 to 3 of rule `kpi` admit the base circuit;
    /// every property `require` names is the composite's, and `explore` gives the bound when
    /// `require` names one; the product of the points' value counts, multiplied in point order,
    /// does not pass [`SEARCH_LIMIT`] (else `SearchTooLarge` at the composite, naming the point
    /// at which it passed); no variant passes `flatten_limit` (else `CircuitTooLarge` at the
    /// composite, naming the delta of the first that does); when `require` names a property,
    /// the base circuit is finite (else `NonFiniteType`) and its input combinations are within
    /// `explore_input_limit` (else `ExplorationTooLarge`). Nothing here applies or evaluates a
    /// variant.
    pub fn new(document: &CompositeDocument) -> Result<Self, Refusal> {
        Self::with_atoms(document, Catalog::atoms())
    }

    /// [`Search::new`] over the atoms of `atoms` (the kernel's, with a host's own added by
    /// [`Catalog::insert`]) instead of the kernel's atoms alone; the document's `composites`
    /// are added after them.
    pub fn with_atoms(document: &CompositeDocument, atoms: Catalog) -> Result<Self, Refusal> {
        let (search, circuit) = Self::admit(document, atoms)?;
        let mut product: u64 = 1;
        for point in &search.points {
            product = product.saturating_mul(u64::try_from(point.values.len()).unwrap_or(u64::MAX));
            if product > SEARCH_LIMIT {
                return Err(Refusal::new(
                    RefusalWord::SearchTooLarge,
                    search.base.name.as_str(),
                    format!(
                        "the search has more than {} variants (search_limit), passed at point `{}`",
                        grouped(SEARCH_LIMIT),
                        point.name
                    ),
                ));
            }
        }
        search.sized()?;
        if !search.require.is_empty() {
            require_input_limit(&circuit)?;
        }
        Ok(search)
    }

    /// The steps of rule `search` that come before its product: the base composite, its points
    /// and the values of its kind points, the base circuit's KPI steps and the properties
    /// `require` names with their bound. The product is counted but held to no limit. Gives
    /// the circuit of the base composite with the search.
    pub(crate) fn admit(
        document: &CompositeDocument,
        atoms: Catalog,
    ) -> Result<(Self, Circuit), Refusal> {
        let section = document
            .search
            .as_ref()
            .ok_or_else(|| malformed("search", "the document states no search"))?;
        let SearchMode::Exhaustive = section.mode;
        let base = &document.composite;
        let catalog = atoms.with_composites(&document.composites);
        let circuit = check_with(&catalog, base)?;
        check_sections(document, &circuit)?;
        let kpis = declared_kpis(base)?;
        let points = point::resolve(&catalog, document, &circuit, &section.points, &kpis)?;
        if !kpis.is_empty() {
            bind_measures(&circuit, &kpis)?;
            derive_kpis(&catalog, base, &kpis)?;
            require_ticks(&circuit, &kpis)?;
        }
        for (index, name) in section.require.iter().enumerate() {
            if !base
                .properties
                .iter()
                .any(|property| property.name == *name)
            {
                return Err(malformed(
                    format!("search.require[{index}]"),
                    format!("the composite has no property `{name}`"),
                ));
            }
        }
        let bound = match (&section.require[..], &document.explore) {
            ([], _) => 0,
            (_, Some(explore)) => explore.bound,
            (_, None) => {
                return Err(malformed(
                    "explore",
                    "`require` is explored with the bound of `explore`, which the document lacks",
                ));
            }
        };
        let product = points.iter().fold(1_u64, |product, point| {
            product.saturating_mul(u64::try_from(point.values.len()).unwrap_or(u64::MAX))
        });
        let search = Self {
            catalog,
            base: base.clone(),
            points,
            require: section.require.clone(),
            bound,
            product,
            kpis,
        };
        Ok((search, circuit))
    }

    /// The number of variants, the base circuit included; at most [`SEARCH_LIMIT`] for a search
    /// [`Search::new`] admitted.
    pub fn product(&self) -> u64 {
        self.product
    }

    /// The number of values of each point, in point order.
    pub(crate) fn value_counts(&self) -> Vec<usize> {
        self.points.iter().map(|point| point.values.len()).collect()
    }

    /// The direction of each KPI, in declaration order.
    pub(crate) fn directions(&self) -> Vec<KpiBetter> {
        self.kpis.iter().map(|kpi| kpi.better).collect()
    }

    /// Whether the composite declares KPIs.
    pub(crate) fn has_kpis(&self) -> bool {
        !self.kpis.is_empty()
    }

    /// Every variant, in enumeration order: every combination of values, ordered
    /// lexicographically over the points with the first point the most significant; the first
    /// is the base circuit.
    pub fn variants(&self) -> Vec<Variant> {
        let count = usize::try_from(self.product).unwrap_or(usize::MAX);
        (0..count)
            .map(|index| self.variant(index, &self.choices(index)))
            .collect()
    }

    /// Per point, the index of its value in the variant at `index`.
    fn choices(&self, index: usize) -> Vec<usize> {
        let mut rest = index;
        let mut choices = vec![0; self.points.len()];
        for (choice, point) in choices.iter_mut().zip(&self.points).rev() {
            let count = point.values.len().max(1);
            *choice = rest % count;
            rest /= count;
        }
        choices
    }

    /// The sizes every variant is held to (rule `flatten`).
    pub(crate) fn sizing(&self) -> Result<Sizing, Refusal> {
        let sizes = Sizes::of(&self.catalog, &self.base)?;
        let kind_of = |name: &str| sizes.kind(&self.catalog, name);
        let mut fixed = sizes.top();
        let mut varied: Vec<Option<Vec<u64>>> = Vec::with_capacity(self.points.len());
        for point in &self.points {
            match point.target {
                Target::Kind(instance) => {
                    let base_kind = self
                        .base
                        .instances
                        .get(instance)
                        .map_or(0, |instance| kind_of(instance.kind.as_str()));
                    fixed = fixed.saturating_sub(base_kind);
                    varied.push(Some(
                        point.values.iter().map(|value| kind_of(value)).collect(),
                    ));
                }
                Target::Source(_) => varied.push(None),
            }
        }
        Ok(Sizing { fixed, varied })
    }

    /// `CircuitTooLarge` at the top composite, naming the delta of `variant`, when the variant
    /// with `choices` passes `flatten_limit`.
    pub(crate) fn too_large(
        &self,
        sizing: &Sizing,
        choices: &[usize],
        variant: &Variant,
    ) -> Result<(), Refusal> {
        let size = sizing
            .varied
            .iter()
            .zip(choices)
            .filter_map(|(sizes, choice)| sizes.as_ref()?.get(*choice).copied())
            .fold(sizing.fixed, u64::saturating_add);
        if size > FLATTEN_LIMIT {
            return Err(Refusal::new(
                RefusalWord::CircuitTooLarge,
                self.base.name.as_str(),
                format!(
                    "the variant with delta [{}] flattens to more than {} atom instances \
                     (flatten_limit)",
                    spelled(&variant.delta),
                    grouped(FLATTEN_LIMIT)
                ),
            ));
        }
        Ok(())
    }

    /// Holds every variant to `flatten_limit` without building it (rule `search`): the size
    /// of the base circuit (rule `flatten`) with, per `kind` point, the size of the instance's
    /// kind replaced by the size of the chosen value. The first variant in enumeration order
    /// that passes the limit refuses the search as `CircuitTooLarge` at the top composite,
    /// naming its delta.
    fn sized(&self) -> Result<(), Refusal> {
        let sizing = self.sizing()?;
        let count = usize::try_from(self.product).unwrap_or(usize::MAX);
        for index in 0..count {
            let choices = self.choices(index);
            self.too_large(&sizing, &choices, &self.variant(index, &choices))?;
        }
        Ok(())
    }

    /// The variant with `index` whose value of each point is the one at `choices`: its delta
    /// names every point whose value is not the base value, in point order.
    pub(crate) fn variant(&self, index: usize, choices: &[usize]) -> Variant {
        let delta = self
            .points
            .iter()
            .zip(choices)
            .filter_map(|(point, choice)| {
                let value = point.values.get(*choice)?;
                (Some(value) != point.values.first()).then(|| Edit {
                    point: point.name.clone(),
                    value: value.clone(),
                })
            })
            .collect();
        Variant { index, delta }
    }

    /// The base composite with each edit of `variant`'s delta applied: a `kind` edit gives the
    /// instance that kind and keeps its parameters; a `source` edit gives the connection into
    /// its input that `from`. A delta is one the search enumerates: each edit names a point of
    /// the search, after the point of the edit before it (so no point twice), with a value its
    /// point lists other than the base value; any other delta is refused as
    /// `MalformedDocument` at `delta[i]`, i its first edit at fault.
    pub fn apply(&self, variant: &Variant) -> Result<Composite, Refusal> {
        let mut composite = self.base.clone();
        let mut after: Option<usize> = None;
        for (index, edit) in variant.delta.iter().enumerate() {
            let at = format!("delta[{index}]");
            let (position, point) = self
                .points
                .iter()
                .enumerate()
                .find(|(_, point)| point.name == edit.point)
                .ok_or_else(|| {
                    malformed(&at, format!("the search has no point `{}`", edit.point))
                })?;
            if after.is_some_and(|after| position <= after) {
                return Err(malformed(
                    at,
                    format!(
                        "`{}` comes twice or out of point order; a delta lists each point once, \
                         in point order",
                        edit.point
                    ),
                ));
            }
            after = Some(position);
            if point.values.first() == Some(&edit.value) || !point.values.contains(&edit.value) {
                return Err(malformed(
                    at,
                    format!(
                        "`{}` is no value of `{}` other than its base value",
                        edit.value, edit.point
                    ),
                ));
            }
            match point.target {
                Target::Kind(instance) => {
                    let kind =
                        Name::new(edit.value.as_str()).map_err(|detail| malformed(&at, detail))?;
                    if let Some(instance) = composite.instances.get_mut(instance) {
                        instance.kind = kind;
                    }
                }
                Target::Source(connection) => {
                    if let Some(connection) = composite.connections.get_mut(connection) {
                        connection.from.clone_from(&edit.value);
                    }
                }
            }
        }
        Ok(composite)
    }

    /// The verdict of `variant`, the first that applies: `stillborn` with the refusal of
    /// `check`; `fails-scenarios` with the first failure of the base composite's scenarios;
    /// `fails-property` with the first property of `require`, in its order, that fails in an
    /// exploration with the bound of `explore`, and its trace; when the composite declares
    /// KPIs, `out-of-bounds` with the first KPI whose value is outside its bounds; else
    /// `passes`. A `passes` and an `out-of-bounds` row carry the value of every KPI, derived
    /// over the variant's kinds and measured over its own run of the scenarios (rule
    /// `search`). A pure function of the search and the variant, so a host may call it from
    /// any thread. A learned node is lifted with no checkpoint ([`NoCheckpoints`]).
    pub fn evaluate(&self, variant: &Variant) -> VariantResult {
        self.evaluate_with(variant, &NoCheckpoints)
    }

    /// [`Search::evaluate`], every learned node of the variant lifted through `lifter` after
    /// `check` admits it (rule `lifting`): a refusal of lifting makes the row `stillborn` with
    /// that word and the command `search` (rule `search`; the base circuit's is lifted before
    /// any variant, [`Search::lift_base`]). A learned node that could not be evaluated is
    /// [`SearchError::Broken`], naming the variant's delta.
    pub fn evaluate_with(&self, variant: &Variant, lifter: &(dyn Lifter + Sync)) -> VariantResult {
        VariantResult {
            index: variant.index,
            row: self
                .apply(variant)
                .map_err(SearchError::Refused)
                .and_then(|composite| self.row(variant.delta.clone(), &composite, lifter)),
        }
    }

    /// Lifts the learned nodes of the base circuit through `lifter` (rule `search`: before the
    /// first variant), so that a node the host cannot lift refuses the search before any row.
    pub fn lift_base(&self, lifter: &(dyn Lifter + Sync)) -> Result<(), Refusal> {
        let circuit = check_with(&self.catalog, &self.base)?;
        lift(circuit, lifter, Untrained::Refuse).map(|_| ())
    }

    fn row(
        &self,
        delta: Vec<Edit>,
        composite: &Composite,
        lifter: &(dyn Lifter + Sync),
    ) -> Result<SearchResultRow, SearchError> {
        let shown = spelled(&delta);
        let broken = |error: EvaluationError| {
            SearchError::Broken(EvaluationError {
                when: format!("{} in the variant with delta [{shown}]", error.when),
                ..error
            })
        };
        let row = SearchResultRow {
            delta,
            verdict: Verdict::Passes,
            refusal: None,
            scenario: None,
            property: None,
            kpis: None,
            broken: None,
        };
        let circuit = match check_with(&self.catalog, composite) {
            Ok(circuit) => circuit,
            Err(refusal) => {
                return Ok(SearchResultRow {
                    verdict: Verdict::Stillborn,
                    refusal: Some(ExpectedRefusal {
                        command: Command::Check,
                        word: refusal.word,
                        at: refusal.at,
                    }),
                    ..row
                });
            }
        };
        let circuit = match lift(circuit, lifter, Untrained::Refuse) {
            Ok(circuit) => circuit,
            Err(refusal) => {
                return Ok(SearchResultRow {
                    verdict: Verdict::Stillborn,
                    refusal: Some(ExpectedRefusal {
                        command: Command::Search,
                        word: refusal.word,
                        at: refusal.at,
                    }),
                    ..row
                });
            }
        };
        let measures = bind_measures(&circuit, &self.kpis)?;
        let measured = if self.kpis.is_empty() {
            run_scenarios(&circuit).map(|()| Vec::new())
        } else {
            measure_kpis(&circuit, &measures)
        };
        let measured = match measured {
            Ok(measured) => measured,
            Err(RunError::Refused(refusal)) => return Err(SearchError::Refused(refusal)),
            Err(RunError::Broken(error)) => return Err(broken(error)),
            Err(RunError::Failed(failure)) => {
                return Ok(SearchResultRow {
                    verdict: Verdict::FailsScenarios,
                    scenario: Some(ExpectedScenarioFailure {
                        name: failure.name,
                        tick: u64::try_from(failure.tick).unwrap_or(u64::MAX),
                        port: failure.port,
                        expected: failure.expected.to_literal(),
                        actual: failure.actual.to_literal(),
                    }),
                    ..row
                });
            }
        };
        let failing =
            self.failing_requirement(&circuit, &row.delta)
                .map_err(|error| match error {
                    ExploreError::Refused(refusal) => SearchError::Refused(refusal),
                    ExploreError::Broken(error) => broken(error),
                })?;
        if let Some(property) = failing {
            return Ok(SearchResultRow {
                verdict: Verdict::FailsProperty,
                property: Some(property),
                ..row
            });
        }
        if self.kpis.is_empty() {
            return Ok(row);
        }
        let derived = derive_kpis(&self.catalog, composite, &self.kpis)?;
        let mut values = KpiValues::new();
        let mut broken = None;
        for (index, kpi) in self.kpis.iter().enumerate() {
            let value = kpi.value(
                derived.get(index).copied().flatten(),
                measured.get(index).copied().flatten(),
            );
            let Some(value) = value.and_then(Number::new) else {
                continue;
            };
            if broken.is_none() && kpi.outside(value.get()) {
                broken = Some(kpi.name.clone());
            }
            values.insert(kpi.name.clone(), value);
        }
        Ok(SearchResultRow {
            verdict: if broken.is_some() {
                Verdict::OutOfBounds
            } else {
                Verdict::Passes
            },
            kpis: Some(values),
            broken,
            ..row
        })
    }

    fn failing_requirement(
        &self,
        circuit: &Circuit,
        delta: &[Edit],
    ) -> Result<Option<ExpectedPropertyFailure>, ExploreError> {
        if self.require.is_empty() {
            return Ok(None);
        }
        let exploration = explore(circuit, self.bound).map_err(|error| match error {
            ExploreError::Refused(refusal) if refusal.word == RefusalWord::ExplorationTooLarge => {
                let detail = format!(
                    "{} in the variant with delta [{}]",
                    refusal.detail,
                    spelled(delta)
                );
                ExploreError::Refused(Refusal { detail, ..refusal })
            }
            other => other,
        })?;
        Ok(self.require.iter().find_map(|name| {
            let outcome = exploration
                .properties()
                .iter()
                .find(|outcome| outcome.name == *name)?;
            let trace = outcome.failure.as_ref()?;
            Some(ExpectedPropertyFailure {
                name: name.clone(),
                trace: exploration.ticks(trace),
            })
        }))
    }

    /// Runs every variant through `executor` as one batch and gives the product, one row per
    /// variant in enumeration order and, when the composite declares KPIs, the Pareto front
    /// of the rows that pass (rule `front`). A refusal of a variant's evaluation refuses the
    /// search, and a learned node that could not be evaluated stops it
    /// ([`SearchError::Broken`]), the first such variant in enumeration order; a variant the
    /// executor gave no result, or two, for is [`SearchError::Executor`].
    pub fn run(&self, executor: &dyn Executor) -> Result<SearchExpect, SearchError> {
        self.run_with(executor, &NoCheckpoints)
    }

    /// [`Search::run`], the learned nodes of the base circuit lifted through `lifter` before
    /// the first variant and those of every variant before it is evaluated (rule `search`).
    pub fn run_with(
        &self,
        executor: &dyn Executor,
        lifter: &(dyn Lifter + Sync),
    ) -> Result<SearchExpect, SearchError> {
        self.lift_base(lifter).map_err(SearchError::Refused)?;
        let rows = self.batch(self.variants(), executor, lifter)?;
        let front = self
            .has_kpis()
            .then(|| front(&self.directions(), rows.iter()));
        Ok(SearchExpect {
            product: self.product,
            rows,
            front,
        })
    }

    /// Runs `batch`, whose variants are indexed by their place in it, through `executor` and
    /// gives one row per variant in the batch's order. A refusal of a variant's evaluation, or
    /// a learned node that could not be evaluated, stops the search, the first in the batch's
    /// order; a variant the executor gave no
    /// result, or two, for is [`SearchError::Executor`].
    pub(crate) fn batch(
        &self,
        batch: Vec<Variant>,
        executor: &dyn Executor,
        lifter: &(dyn Lifter + Sync),
    ) -> Result<Vec<SearchResultRow>, SearchError> {
        let count = batch.len();
        let evaluate = |variant: &Variant| self.evaluate_with(variant, lifter);
        let results = executor.execute(batch, &evaluate);
        let mut rows: Vec<Option<Result<SearchResultRow, SearchError>>> = vec![None; count];
        let mut given = vec![0_usize; count];
        let mut stray = None;
        for result in results {
            match (rows.get_mut(result.index), given.get_mut(result.index)) {
                (Some(row), Some(times)) => {
                    *times += 1;
                    *row = Some(result.row);
                }
                _ => {
                    stray.get_or_insert(result.index);
                }
            }
        }
        if let Some((variant, results)) = given
            .iter()
            .enumerate()
            .find(|(_, times)| **times != 1)
            .map(|(variant, times)| (variant, *times))
            .or(stray.map(|variant| (variant, 1)))
        {
            return Err(SearchError::Executor { variant, results });
        }
        rows.into_iter()
            .flatten()
            .collect::<Result<Vec<SearchResultRow>, SearchError>>()
    }
}

/// A delta as a refusal names it: `point: value`, separated by commas; empty for the base.
fn spelled(delta: &[Edit]) -> String {
    delta
        .iter()
        .map(|edit| format!("{}: {}", edit.point, edit.value))
        .collect::<Vec<_>>()
        .join(", ")
}

/// `n` with a comma between each group of three digits, as the refusals spell a limit.
fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut text = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}
