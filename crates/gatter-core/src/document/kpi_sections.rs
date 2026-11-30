//! The results of the KPI phase and of the genetic search (`spec/meta/documents.yaml`, shapes
//! `kpi` to `kpi-finding`, `genetic`, `genetic-expect` and `front-member`).

use std::fmt;

use serde::de::{self, Deserialize, Deserializer, MapAccess, Visitor};
use serde::ser::{Serialize, SerializeMap, Serializer};

use crate::document::sections::Edit;
use crate::name::Name;
use crate::number::Number;

/// The value of every KPI of a variant, by KPI name, in the order of the declarations (rule
/// `front`). It prints in that order; two are equal when they hold the same names with equal
/// values in the same order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KpiValues {
    entries: Vec<(Name, Number)>,
}

impl KpiValues {
    /// No value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `value` for `name` last; a name already there keeps its place and takes the value.
    pub fn insert(&mut self, name: Name, value: Number) {
        match self.entries.iter_mut().find(|(known, _)| *known == name) {
            Some((_, held)) => *held = value,
            None => self.entries.push((name, value)),
        }
    }

    /// The value of `name`.
    pub fn get(&self, name: &str) -> Option<Number> {
        self.entries
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, value)| *value)
    }

    /// The entries, in their order.
    pub fn iter(&self) -> impl Iterator<Item = (&Name, Number)> {
        self.entries.iter().map(|(name, value)| (name, *value))
    }

    /// The values, in their order: the vector of rule `front`.
    pub fn vector(&self) -> Vec<f64> {
        self.entries.iter().map(|(_, value)| value.get()).collect()
    }
}

impl Serialize for KpiValues {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.entries.len()))?;
        for (name, value) in &self.entries {
            map.serialize_entry(name, value)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for KpiValues {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(ValuesVisitor)
    }
}

struct ValuesVisitor;

impl<'de> Visitor<'de> for ValuesVisitor {
    type Value = KpiValues;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a mapping from KPI names to numbers")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<KpiValues, A::Error> {
        let mut values = KpiValues::new();
        while let Some(name) = map.next_key::<Name>()? {
            if values.get(name.as_str()).is_some() {
                return Err(de::Error::custom(format!("`{name}` appears twice")));
            }
            let value = map.next_value::<Number>()?;
            values.entries.push((name, value));
        }
        Ok(values)
    }
}

/// One variant of a Pareto front (rule `front`).
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct FrontMember {
    /// The points whose value is not the base value, in point order.
    pub delta: Vec<Edit>,
    /// The value of every KPI of the variant, in declaration order.
    pub kpis: KpiValues,
}

/// The parameters of a genetic search as a document writes them (`search.genetic`).
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct GeneticSection {
    /// Seeds the generator of rule `prng`; default 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(deserialize_with = "crate::plain::option_integer")]
    pub seed: Option<u64>,
    /// At least 2; default 16.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(deserialize_with = "crate::plain::option_integer")]
    pub population: Option<u64>,
    /// At least 1; default 20.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(deserialize_with = "crate::plain::option_integer")]
    pub generations: Option<u64>,
    /// The percent of children made by crossover, from 0 to 100; default 80.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(deserialize_with = "crate::plain::option_integer")]
    pub crossover: Option<u64>,
    /// The percent of children that get one point mutated, from 0 to 100; default 30.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(deserialize_with = "crate::plain::option_integer")]
    pub mutation: Option<u64>,
    /// The result these parameters must give; `None` in a refusal document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expect: Option<GeneticExpect>,
}

/// The parameters of a genetic search, each key a document leaves out at its default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GeneticParameters {
    /// The seed of the generator.
    pub seed: u64,
    /// The size of the population.
    pub population: u64,
    /// The generations after the first population.
    pub generations: u64,
    /// The percent of children made by crossover.
    pub crossover: u64,
    /// The percent of children that get one point mutated.
    pub mutation: u64,
}

impl GeneticParameters {
    /// The defaults of rule `genetic`.
    pub const DEFAULT: Self = Self {
        seed: 0,
        population: 16,
        generations: 20,
        crossover: 80,
        mutation: 30,
    };

    /// The parameters `section` gives, each key it does not give at its default.
    pub fn of(section: Option<&GeneticSection>) -> Self {
        let default = Self::DEFAULT;
        let Some(section) = section else {
            return default;
        };
        Self {
            seed: section.seed.unwrap_or(default.seed),
            population: section.population.unwrap_or(default.population),
            generations: section.generations.unwrap_or(default.generations),
            crossover: section.crossover.unwrap_or(default.crossover),
            mutation: section.mutation.unwrap_or(default.mutation),
        }
    }
}

/// What `gatter search --genetic` gives (rule `genetic`).
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct GeneticExpect {
    /// The seed the run used.
    #[serde(deserialize_with = "crate::plain::integer")]
    pub seed: u64,
    /// The distinct variants evaluated, stillborn ones and the base among them.
    #[serde(deserialize_with = "crate::plain::integer")]
    pub evaluated: u64,
    /// Of those, the ones whose verdict is `stillborn`.
    #[serde(deserialize_with = "crate::plain::integer")]
    pub stillborn: u64,
    /// The Pareto front of every evaluated variant, in the order of the variants.
    pub front: Vec<FrontMember>,
}

/// What `gatter kpi` gives for a composite that declares KPIs.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct KpiSection {
    /// The result; `None` in a refusal document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expect: Option<KpiExpect>,
}

/// The result of `kpi` (rule `kpi`).
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct KpiExpect {
    /// One per KPI, in declaration order.
    pub kpis: Vec<KpiReading>,
    /// The findings, per KPI in declaration order, `gap` before `out-of-bounds`.
    pub findings: Vec<KpiFinding>,
}

/// The values of one KPI of the base circuit.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct KpiReading {
    /// The KPI.
    pub name: Name,
    /// Its unit, as declared.
    pub unit: String,
    /// The value its rule derives; absent for `measured`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub derived: Option<Number>,
    /// The value the scenarios yield; absent without a `measure`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measured: Option<Number>,
}

/// What `kpi` reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FindingKind {
    /// The derived and the measured value differ by more than the tolerance.
    Gap,
    /// The value is outside its bounds.
    OutOfBounds,
}

/// A finding of `kpi` (rule `kpi`): a result, not a refusal.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct KpiFinding {
    /// The KPI.
    pub kpi: Name,
    /// `gap` or `out-of-bounds`.
    pub finding: FindingKind,
    /// `gap` only: the derived value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub derived: Option<Number>,
    /// `gap` only: the measured value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measured: Option<Number>,
    /// `gap` only: the absolute difference of the two.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gap: Option<Number>,
    /// `gap` only: the tolerance, which the gap is above.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tolerance: Option<Number>,
    /// `out-of-bounds` only: the value of the KPI.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Number>,
    /// `out-of-bounds` only: the declared `min`, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<Number>,
    /// `out-of-bounds` only: the declared `max`, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<Number>,
}
