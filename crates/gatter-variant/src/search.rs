//! The `exhaustive` search (design § 7.3; rule `search` of `spec/meta/semantics.yaml`).

use std::fmt;

use gatter_core::{
    Assignment, Catalog, Circuit, Command, Composite, CompositeDocument, Edit,
    ExpectedPropertyFailure, ExpectedRefusal, ExpectedScenarioFailure, FLATTEN_LIMIT, Name, Path,
    Refusal, RefusalWord, SEARCH_LIMIT, SearchExpect, SearchMode, SearchResultRow, Sizes, Value,
    Verdict, check_with, run_scenarios,
};
use gatter_explore::{explore, require_input_limit};

use crate::executor::{Executor, Variant, VariantResult};
use crate::point::{self, Point, Target, malformed};

/// An `exhaustive` search whose base composite, points and product were admitted: the product
/// is known and at most [`SEARCH_LIMIT`], and no variant has been applied or evaluated yet.
#[derive(Clone, Debug, PartialEq)]
pub struct Search {
    catalog: Catalog,
    base: Composite,
    points: Vec<Point>,
    require: Vec<Name>,
    bound: u32,
    product: u64,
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
}

impl fmt::Display for SearchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SearchError::Refused(refusal) => refusal.fmt(formatter),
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

impl Search {
    /// Admits the search of `document`, in this order: the document has a `search`; `check`
    /// admits the base composite; the points fit it, each in point order (rule `search`);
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
        let section = document
            .search
            .as_ref()
            .ok_or_else(|| malformed("search", "the document states no search"))?;
        let SearchMode::Exhaustive = section.mode;
        let base = &document.composite;
        let catalog = atoms.with_composites(&document.composites);
        let circuit = check_with(&catalog, base)?;
        let points = point::resolve(&catalog, base, &circuit, &section.points)?;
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
        let mut product: u64 = 1;
        for point in &points {
            product = product.saturating_mul(u64::try_from(point.values.len()).unwrap_or(u64::MAX));
            if product > SEARCH_LIMIT {
                return Err(Refusal::new(
                    RefusalWord::SearchTooLarge,
                    base.name.as_str(),
                    format!(
                        "the search has more than {} variants (search_limit), passed at point `{}`",
                        grouped(SEARCH_LIMIT),
                        point.name
                    ),
                ));
            }
        }
        let search = Self {
            catalog,
            base: base.clone(),
            points,
            require: section.require.clone(),
            bound,
            product,
        };
        search.sized()?;
        if !section.require.is_empty() {
            require_input_limit(&circuit)?;
        }
        Ok(search)
    }

    /// The number of variants, the base circuit included; at most [`SEARCH_LIMIT`].
    pub fn product(&self) -> u64 {
        self.product
    }

    /// Every variant, in enumeration order: every combination of values, ordered
    /// lexicographically over the points with the first point the most significant; the first
    /// is the base circuit.
    pub fn variants(&self) -> Vec<Variant> {
        let count = usize::try_from(self.product).unwrap_or(usize::MAX);
        (0..count).map(|index| self.variant(index)).collect()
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

    /// Holds every variant to `flatten_limit` without building it (rule `search`): the size
    /// of the base circuit (rule `flatten`) with, per `kind` point, the size of the instance's
    /// kind replaced by the size of the chosen value. The first variant in enumeration order
    /// that passes the limit refuses the search as `CircuitTooLarge` at the top composite,
    /// naming its delta.
    fn sized(&self) -> Result<(), Refusal> {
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
        let count = usize::try_from(self.product).unwrap_or(usize::MAX);
        for index in 0..count {
            let choices = self.choices(index);
            let size = varied
                .iter()
                .zip(&choices)
                .filter_map(|(sizes, choice)| sizes.as_ref()?.get(*choice).copied())
                .fold(fixed, u64::saturating_add);
            if size > FLATTEN_LIMIT {
                let variant = self.variant(index);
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
        }
        Ok(())
    }

    fn variant(&self, index: usize) -> Variant {
        let choices = self.choices(index);
        let delta = self
            .points
            .iter()
            .zip(choices)
            .filter_map(|(point, choice)| {
                let value = point.values.get(choice)?;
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
    /// exploration with the bound of `explore`, and its trace; else `passes`. A pure function
    /// of the search and the variant, so a host may call it from any thread.
    pub fn evaluate(&self, variant: &Variant) -> VariantResult {
        VariantResult {
            index: variant.index,
            row: self
                .apply(variant)
                .and_then(|composite| self.row(variant.delta.clone(), &composite)),
        }
    }

    fn row(&self, delta: Vec<Edit>, composite: &Composite) -> Result<SearchResultRow, Refusal> {
        let row = SearchResultRow {
            delta,
            verdict: Verdict::Passes,
            refusal: None,
            scenario: None,
            property: None,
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
        if let Err(failure) = run_scenarios(&circuit) {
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
        if let Some(property) = self.failing_requirement(&circuit, &row.delta)? {
            return Ok(SearchResultRow {
                verdict: Verdict::FailsProperty,
                property: Some(property),
                ..row
            });
        }
        Ok(row)
    }

    fn failing_requirement(
        &self,
        circuit: &Circuit,
        delta: &[Edit],
    ) -> Result<Option<ExpectedPropertyFailure>, Refusal> {
        if self.require.is_empty() {
            return Ok(None);
        }
        let exploration = explore(circuit, self.bound).map_err(|refusal| {
            if refusal.word == RefusalWord::ExplorationTooLarge {
                let detail = format!(
                    "{} in the variant with delta [{}]",
                    refusal.detail,
                    spelled(delta)
                );
                Refusal { detail, ..refusal }
            } else {
                refusal
            }
        })?;
        let inputs: Vec<&Name> = circuit.inputs().iter().map(|port| &port.name).collect();
        let assignment = |values: &Vec<Value>| -> Assignment {
            inputs
                .iter()
                .zip(values)
                .map(|(name, value)| (Path::from(*name), value.to_literal()))
                .collect()
        };
        Ok(self.require.iter().find_map(|name| {
            let outcome = exploration
                .properties()
                .iter()
                .find(|outcome| outcome.name == *name)?;
            let trace = outcome.failure.as_ref()?;
            Some(ExpectedPropertyFailure {
                name: name.clone(),
                trace: trace.iter().map(assignment).collect(),
            })
        }))
    }

    /// Runs every variant through `executor` as one batch and gives the product and one row per
    /// variant in enumeration order. A refusal of a variant's evaluation refuses the search,
    /// the first in enumeration order; a variant the executor gave no result, or two, for is
    /// [`SearchError::Executor`].
    pub fn run(&self, executor: &dyn Executor) -> Result<SearchExpect, SearchError> {
        let batch = self.variants();
        let count = batch.len();
        let evaluate = |variant: &Variant| self.evaluate(variant);
        let results = executor.execute(batch, &evaluate);
        let mut rows: Vec<Option<Result<SearchResultRow, Refusal>>> = vec![None; count];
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
        let rows = rows
            .into_iter()
            .flatten()
            .collect::<Result<Vec<SearchResultRow>, Refusal>>()
            .map_err(SearchError::Refused)?;
        Ok(SearchExpect {
            product: self.product,
            rows,
        })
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
