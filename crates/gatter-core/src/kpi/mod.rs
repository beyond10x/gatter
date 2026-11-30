//! KPIs (design § 7.4; rules `kpi`, `kpi-compose` and `kpi-measure` of
//! `spec/meta/semantics.yaml`): the declarations held to their rules, the values derived from a
//! structure and measured over the scenarios, side by side, and the findings of `gatter kpi`.

mod compose;
mod measure;

use std::collections::BTreeMap;

use crate::catalog::Catalog;
use crate::check::{check_sections, check_with};
use crate::constants::KPI_VALUE_LIMIT;
use crate::document::{
    Composite, CompositeDocument, FindingKind, KpiBetter, KpiCompose, KpiDeclaration, KpiExpect,
    KpiFinding, KpiReading, Measure, malformed,
};
use crate::learned::{Lifter, NoCheckpoints, Untrained, lift};
use crate::name::Name;
use crate::number::Number;
use crate::refusal::Refusal;
use crate::scenario::RunError;

pub use compose::derive_kpis;
pub use measure::{BoundMeasure, bind_measures, measure_kpis, require_ticks};

/// The unit that goes with the words `reliability` and `measured` only.
const PROBABILITY: &str = "probability";

/// A KPI of the top composite, held to rule `kpi`.
#[derive(Clone, Debug, PartialEq)]
pub struct Kpi {
    /// Unique among the KPIs of the composite.
    pub name: Name,
    /// The unit of every value.
    pub unit: String,
    /// Which way is better.
    pub better: KpiBetter,
    /// The least value the KPI may have.
    pub min: Option<f64>,
    /// The greatest value the KPI may have.
    pub max: Option<f64>,
    /// How it composes.
    pub compose: KpiCompose,
    /// The value of an instance of each atom or opaque kind, by kind name; empty for
    /// `measured`.
    pub figures: BTreeMap<Name, f64>,
    /// How the scenarios yield a value.
    pub measure: Option<Measure>,
    /// The gap above which `kpi` reports a finding; there exactly when the KPI has a rule and
    /// a `measure`.
    pub tolerance: Option<f64>,
}

impl Kpi {
    /// Whether the KPI has a rule, and so a derived value.
    pub fn has_rule(&self) -> bool {
        self.compose != KpiCompose::Measured
    }

    /// The value of the KPI where one is wanted (bounds, search, front): the derived value
    /// when it has a rule, else the measured one.
    pub fn value(&self, derived: Option<f64>, measured: Option<f64>) -> Option<f64> {
        if self.has_rule() { derived } else { measured }
    }

    /// Whether `value` is below the KPI's `min` or above its `max`.
    pub fn outside(&self, value: f64) -> bool {
        self.min.is_some_and(|min| value < min) || self.max.is_some_and(|max| value > max)
    }
}

/// The KPIs of `composite`, the top composite of a document, held to rule `kpi` and shape
/// `kpi-declaration`: per KPI in declaration order, its keys in the order of the shape (a name
/// equal to an earlier KPI's, a unit that is not one non-empty line or does not go with the
/// compose word, `better` missing, a bound or figure outside `kpi_value_limit` or, for a
/// `probability`, outside 0 to 1, a `min` above the `max`, `figures` or `measure` missing or
/// given against the compose word, a `tolerance` missing or given against rule `kpi` or below
/// 0); the first fault is `MalformedDocument` at `composite.kpis[i].<key>`.
pub fn declared_kpis(composite: &Composite) -> Result<Vec<Kpi>, Refusal> {
    let mut kpis: Vec<Kpi> = Vec::with_capacity(composite.kpis.len());
    for (index, declaration) in composite.kpis.iter().enumerate() {
        let kpi = declared(declaration, index, &kpis)?;
        kpis.push(kpi);
    }
    Ok(kpis)
}

fn declared(declaration: &KpiDeclaration, index: usize, earlier: &[Kpi]) -> Result<Kpi, Refusal> {
    let at = |key: &str| format!("composite.kpis[{index}].{key}");
    if earlier.iter().any(|kpi| kpi.name == declaration.name) {
        return Err(malformed(
            at("name"),
            format!("`{}` names an earlier KPI", declaration.name),
        ));
    }
    let unit = declaration.unit.as_str();
    if unit.trim().is_empty() || unit.contains(['\n', '\r']) {
        return Err(malformed(at("unit"), "a unit is one non-empty line"));
    }
    let probability = unit == PROBABILITY;
    let compose = declaration.compose;
    if probability && matches!(compose, KpiCompose::Additive | KpiCompose::Critical) {
        return Err(malformed(
            at("unit"),
            "a KPI in `probability` composes by `reliability` or is `measured`",
        ));
    }
    if compose == KpiCompose::Reliability && !probability {
        return Err(malformed(
            at("unit"),
            format!("a `reliability` KPI is in `probability`, not `{unit}`"),
        ));
    }
    let better = declaration.better.ok_or_else(|| {
        malformed(
            at("better"),
            "a KPI says which way is better: lower or higher",
        )
    })?;
    let bound = |key: &str, value: Option<Number>| -> Result<Option<f64>, Refusal> {
        value
            .map(|value| {
                within(value.get(), probability).map_err(|detail| malformed(at(key), detail))
            })
            .transpose()
    };
    let min = bound("min", declaration.min)?;
    let max = bound("max", declaration.max)?;
    if let (Some(min), Some(max)) = (min, max)
        && min > max
    {
        return Err(malformed(at("max"), "`max` is at least `min`"));
    }
    let measured = compose == KpiCompose::Measured;
    let figures = match (&declaration.figures, measured) {
        (Some(_), true) => {
            return Err(malformed(
                at("figures"),
                "a `measured` KPI has no rule, so no figures",
            ));
        }
        (None, false) => {
            return Err(malformed(
                at("figures"),
                "a KPI with a rule gives the figures of the kinds it composes",
            ));
        }
        (None, true) => BTreeMap::new(),
        (Some(figures), false) => {
            let mut held = BTreeMap::new();
            for (kind, value) in figures {
                let value = within(value.get(), probability)
                    .map_err(|detail| malformed(format!("{}.{kind}", at("figures")), detail))?;
                held.insert(kind.clone(), value);
            }
            held
        }
    };
    if measured && declaration.measure.is_none() {
        return Err(malformed(
            at("measure"),
            "a `measured` KPI says how the scenarios measure it",
        ));
    }
    let wants_tolerance = !measured && declaration.measure.is_some();
    let tolerance = match (declaration.tolerance, wants_tolerance) {
        (None, true) => {
            return Err(malformed(
                at("tolerance"),
                "a KPI with a rule and a `measure` gives the tolerance of their gap",
            ));
        }
        (Some(_), false) => {
            return Err(malformed(
                at("tolerance"),
                "a tolerance belongs to a KPI with both a rule and a `measure`",
            ));
        }
        (None, false) => None,
        (Some(tolerance), true) => {
            let tolerance = within(tolerance.get(), false)
                .map_err(|detail| malformed(at("tolerance"), detail))?;
            if tolerance < 0.0 {
                return Err(malformed(at("tolerance"), "a tolerance is at least 0"));
            }
            Some(tolerance)
        }
    };
    Ok(Kpi {
        name: declaration.name.clone(),
        unit: declaration.unit.clone(),
        better,
        min,
        max,
        compose,
        figures,
        measure: declaration.measure.clone(),
        tolerance,
    })
}

/// `value` when it is within `kpi_value_limit` in absolute value and, for a probability, from
/// 0 to 1.
fn within(value: f64, probability: bool) -> Result<f64, String> {
    let limit = f64::from(u32::try_from(KPI_VALUE_LIMIT).unwrap_or(u32::MAX));
    if value.abs() > limit {
        return Err(format!(
            "`{value}` is beyond the KPI value limit of {KPI_VALUE_LIMIT} in absolute value"
        ));
    }
    if probability && !(0.0..=1.0).contains(&value) {
        return Err(format!("`{value}` is no probability: one from 0 to 1"));
    }
    Ok(value)
}

/// `gatter kpi` (rule `kpi`): the document must declare KPIs (else `MalformedDocument` at
/// `composite.kpis`); then `check` of the composite; (1) every `measure` bound; (2) the
/// structures and figures; (3) a `share` over no tick; (4) when a KPI has a `measure`, the
/// scenarios run and the first failure ends it as [`RunError::Failed`] (a learned node that
/// could not be evaluated, as [`RunError::Broken`]); (5) the values and
/// the findings. A finding is a result, not a refusal.
pub fn kpi_document(document: &CompositeDocument) -> Result<KpiExpect, RunError> {
    kpi_document_with(document, &NoCheckpoints)
}

/// [`kpi_document`], every learned node lifted through `lifter` after the steps of rule `kpi`
/// that read no scenario and before the first scenario runs (rule `lifting`).
pub fn kpi_document_with(
    document: &CompositeDocument,
    lifter: &dyn Lifter,
) -> Result<KpiExpect, RunError> {
    let composite = &document.composite;
    if composite.kpis.is_empty() {
        return Err(RunError::Refused(malformed(
            "composite.kpis",
            "`kpi` reads the KPIs of the composite, which declares none",
        )));
    }
    let kpis = declared_kpis(composite).map_err(RunError::Refused)?;
    let catalog = Catalog::atoms().with_composites(&document.composites);
    let circuit = check_with(&catalog, composite)
        .and_then(|circuit| check_sections(document, &circuit).map(|()| circuit))
        .map_err(RunError::Refused)?;
    let measures = bind_measures(&circuit, &kpis).map_err(RunError::Refused)?;
    let derived = derive_kpis(&catalog, composite, &kpis).map_err(RunError::Refused)?;
    require_ticks(&circuit, &kpis).map_err(RunError::Refused)?;
    let circuit = lift(circuit, lifter, Untrained::Refuse).map_err(RunError::Refused)?;
    let measured = if measures.iter().any(Option::is_some) {
        measure_kpis(&circuit, &measures)?
    } else {
        vec![None; kpis.len()]
    };
    Ok(kpi_report(&kpis, &derived, &measured))
}

/// The readings and findings of rule `kpi` from each KPI's derived and measured value, both
/// lists in KPI order.
pub fn kpi_report(kpis: &[Kpi], derived: &[Option<f64>], measured: &[Option<f64>]) -> KpiExpect {
    let number = |value: Option<f64>| value.and_then(Number::new);
    let mut readings = Vec::with_capacity(kpis.len());
    let mut findings = Vec::new();
    for (index, kpi) in kpis.iter().enumerate() {
        let derived = derived.get(index).copied().flatten();
        let measured = measured.get(index).copied().flatten();
        readings.push(KpiReading {
            name: kpi.name.clone(),
            unit: kpi.unit.clone(),
            derived: number(derived),
            measured: number(measured),
        });
        let empty = KpiFinding {
            kpi: kpi.name.clone(),
            finding: FindingKind::Gap,
            derived: None,
            measured: None,
            gap: None,
            tolerance: None,
            value: None,
            min: None,
            max: None,
        };
        if let (Some(derived), Some(measured), Some(tolerance)) = (derived, measured, kpi.tolerance)
        {
            let gap = (derived - measured).abs();
            if gap > tolerance {
                findings.push(KpiFinding {
                    derived: number(Some(derived)),
                    measured: number(Some(measured)),
                    gap: number(Some(gap)),
                    tolerance: number(Some(tolerance)),
                    ..empty.clone()
                });
            }
        }
        if let Some(value) = kpi.value(derived, measured)
            && kpi.outside(value)
        {
            findings.push(KpiFinding {
                finding: FindingKind::OutOfBounds,
                value: number(Some(value)),
                min: number(kpi.min),
                max: number(kpi.max),
                ..empty
            });
        }
    }
    KpiExpect {
        kpis: readings,
        findings,
    }
}
