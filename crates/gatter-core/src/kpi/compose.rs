//! Derived values (rule `kpi-compose`): a structure walked depth first, each term's value from
//! its operands' in the order written, every operation in binary64 from left to right.

use std::collections::BTreeSet;

use crate::catalog::{Catalog, KindRef};
use crate::constants::KPI_VALUE_LIMIT;
use crate::document::{Composite, KpiCompose, MuxBranch, Term};
use crate::kpi::Kpi;
use crate::name::Name;
use crate::refusal::{Refusal, RefusalWord};

/// Step 2 of rule `kpi`: per KPI in order, the value its rule derives from the structure of
/// `composite` (the top composite, the kinds of its instances read from `catalog`); `None` for
/// a `measured` KPI, whose structure is not read. The first fault, KPI by KPI and depth first,
/// is the refusal: no `structure` at the composite being walked (`InvalidKpi` there; the reader
/// admits no such document, so only a composite built in code has it), a name that is no
/// instance of it (`UnknownInstance` at `<path>/<name>`), a name a second time in one
/// structure, or an instance of an atom or opaque kind with no figure (each `InvalidKpi` at
/// `<path>/<name>`), or a value of the composition past `kpi_value_limit`, a running result or
/// a `mux` numerator included (`InvalidKpi` at `<path>`). An instance of an entry is walked at
/// once, through the entry's own structure.
pub fn derive_kpis(
    catalog: &Catalog,
    composite: &Composite,
    kpis: &[Kpi],
) -> Result<Vec<Option<f64>>, Refusal> {
    let visible = catalog.composites().len();
    kpis.iter()
        .map(|kpi| {
            if kpi.has_rule() {
                let walk = Walk { catalog, kpi };
                walk.composite(composite, visible, composite.name.as_str())
                    .map(Some)
            } else {
                Ok(None)
            }
        })
        .collect()
}

/// The operation a term applies to its operands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Series,
    Parallel,
    Fallback,
}

struct Walk<'a> {
    catalog: &'a Catalog,
    kpi: &'a Kpi,
}

impl Walk<'_> {
    fn invalid(&self, at: String, detail: impl Into<String>) -> Refusal {
        Refusal::new(
            RefusalWord::InvalidKpi,
            at,
            format!("KPI `{}`: {}", self.kpi.name, detail.into()),
        )
    }

    /// The value of the structure of `composite` at `path`, whose instances see the first
    /// `visible` composites of the catalog.
    fn composite(&self, composite: &Composite, visible: usize, path: &str) -> Result<f64, Refusal> {
        let term = composite.structure.as_ref().ok_or_else(|| {
            self.invalid(
                path.to_owned(),
                format!("`{path}` has no structure to compose over"),
            )
        })?;
        let mut seen: BTreeSet<&Name> = BTreeSet::new();
        self.term(composite, visible, path, term, &mut seen)
    }

    fn term<'c>(
        &self,
        composite: &'c Composite,
        visible: usize,
        path: &str,
        term: &'c Term,
        seen: &mut BTreeSet<&'c Name>,
    ) -> Result<f64, Refusal> {
        let operands = |items: &'c [Term], seen: &mut BTreeSet<&'c Name>| {
            items
                .iter()
                .map(|item| self.term(composite, visible, path, item, seen))
                .collect::<Result<Vec<f64>, Refusal>>()
        };
        let value = match term {
            Term::Instance(name) => return self.instance(composite, visible, path, name, seen),
            Term::Series(items) => combine(self.kpi.compose, Op::Series, &operands(items, seen)?),
            Term::Parallel(items) => {
                combine(self.kpi.compose, Op::Parallel, &operands(items, seen)?)
            }
            Term::Fallback(items) => {
                combine(self.kpi.compose, Op::Fallback, &operands(items, seen)?)
            }
            Term::Mux(branches) => {
                let values = branches
                    .iter()
                    .map(|branch| self.term(composite, visible, path, &branch.of, seen))
                    .collect::<Result<Vec<f64>, Refusal>>()?;
                expectation(branches, &values)
            }
        };
        value.map_err(|past| self.past_limit(path, past))
    }

    /// Rule `kpi-compose`: a value of the composition past `kpi_value_limit`, refused at the
    /// composite whose structure is walked.
    fn past_limit(&self, path: &str, value: f64) -> Refusal {
        self.invalid(
            path.to_owned(),
            format!(
                "composing the structure of `{path}` gives `{value}`, beyond the KPI value limit \
                 of {KPI_VALUE_LIMIT} in absolute value"
            ),
        )
    }

    fn instance<'c>(
        &self,
        composite: &'c Composite,
        visible: usize,
        path: &str,
        name: &'c Name,
        seen: &mut BTreeSet<&'c Name>,
    ) -> Result<f64, Refusal> {
        let at = format!("{path}/{name}");
        let Some(instance) = composite
            .instances
            .iter()
            .find(|instance| instance.name == *name)
        else {
            return Err(Refusal::new(
                RefusalWord::UnknownInstance,
                at,
                format!(
                    "KPI `{}`: the structure names `{name}`, no instance of `{path}`",
                    self.kpi.name
                ),
            ));
        };
        if !seen.insert(name) {
            return Err(self.invalid(at, format!("the structure names `{name}` twice")));
        }
        match self.catalog.lookup(instance.kind.as_str(), visible) {
            Some(KindRef::Atom(kind)) => self
                .kpi
                .figures
                .get(&kind.signature.name)
                .copied()
                .ok_or_else(|| {
                    self.invalid(
                        at,
                        format!("no figure for the kind `{}`", kind.signature.name),
                    )
                }),
            Some(KindRef::Composite(index, entry)) => self.composite(entry, index, &at),
            None => Err(Refusal::new(
                RefusalWord::UnknownKind,
                at,
                format!("no kind is named `{}` here", instance.kind),
            )),
        }
    }
}

/// `value` when it is at most `kpi_value_limit` in absolute value, else `Err(value)`: the limit
/// bounds every value of a composition (rule `kpi-compose`). A value that is not a number
/// passes no limit, so it is refused too.
fn bounded(value: f64) -> Result<f64, f64> {
    let limit = f64::from(u32::try_from(KPI_VALUE_LIMIT).unwrap_or(u32::MAX));
    if value.abs() <= limit {
        Ok(value)
    } else {
        Err(value)
    }
}

/// Folds `rest` into `first` by `step` from left to right, every running result held to
/// [`bounded`].
fn fold_bounded(first: f64, rest: &[f64], step: impl Fn(f64, f64) -> f64) -> Result<f64, f64> {
    rest.iter()
        .try_fold(bounded(first)?, |total, value| bounded(step(total, *value)))
}

/// The value of a term of `op` over `values` under `compose`, left to right, or `Err` with the
/// first running result past `kpi_value_limit`; a list of one operand has the value of its
/// operand exactly.
fn combine(compose: KpiCompose, op: Op, values: &[f64]) -> Result<f64, f64> {
    let Some((&first, rest)) = values.split_first() else {
        return Ok(0.0);
    };
    if rest.is_empty() {
        return bounded(first);
    }
    match (compose, op) {
        (KpiCompose::Additive | KpiCompose::Measured, _) | (KpiCompose::Critical, Op::Series) => {
            fold_bounded(first, rest, |total, value| total + value)
        }
        (KpiCompose::Critical, Op::Parallel | Op::Fallback) => fold_bounded(first, rest, f64::max),
        (KpiCompose::Reliability, Op::Series | Op::Parallel) => {
            fold_bounded(first, rest, |total, value| total * value)
        }
        (KpiCompose::Reliability, Op::Fallback) => {
            let failing = rest
                .iter()
                .try_fold(bounded(1.0 - first)?, |total, value| {
                    bounded(total * bounded(1.0 - value)?)
                })?;
            bounded(1.0 - failing)
        }
    }
}

/// The expectation of a `mux`: the weighted values summed left to right, divided by the sum of
/// the weights, an exact integer; one branch has the value of its operand exactly. `Err` with
/// the first weighted value or running sum of the numerator past `kpi_value_limit`.
fn expectation(branches: &[MuxBranch], values: &[f64]) -> Result<f64, f64> {
    if let [only] = values {
        return bounded(*only);
    }
    let mut weighted = branches
        .iter()
        .zip(values)
        .map(|(branch, value)| bounded(f64::from(branch.weight) * value));
    let Some(first) = weighted.next() else {
        return Ok(0.0);
    };
    let numerator = weighted.try_fold(first?, |total, value| bounded(total + value?))?;
    let weights = branches.iter().fold(0_u64, |total, branch| {
        total.saturating_add(u64::from(branch.weight))
    });
    // Exact: the weights of a document sum far below 2^53.
    bounded(numerator / weights as f64)
}
