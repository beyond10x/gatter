//! The sections a composite document may add: `check`, `explore`, `search` with the results
//! they must give, and `refuse` (`spec/meta/documents.yaml`, shapes `check` to `refusal`).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::document::assignment::Assignment;
use crate::document::kpi_sections::{FrontMember, GeneticSection, KpiValues};
use crate::name::Name;
use crate::refusal::{Command, RefusalWord};
use crate::types::Literal;

/// What `check` gives for an admitted composite.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CheckSection {
    /// The result.
    pub expect: CheckExpect,
}

/// The result of `check`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CheckExpect {
    /// Connections admitted with an obligation (design § 3.4 rule 2), in connection order.
    pub obligations: Vec<Obligation>,
}

/// A connection into an input whose kind assumes something of it, admitted with an obligation
/// that only a passing conformance scenario discharges (design § 3.4, rule 2).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Obligation {
    /// The input, as an instance path.
    pub at: String,
}

/// Exhaustive exploration (design § 7.1).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExploreSection {
    /// The most ticks a trace has.
    #[serde(deserialize_with = "crate::plain::integer")]
    pub bound: u32,
    /// The result; `None` in a refusal document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expect: Option<ExploreExpect>,
}

/// The result of `explore`. Two results are equal when their `states` hold the same states in
/// any order (rule `explore`: `states` is compared as a set) and every other field is equal.
#[derive(Clone, Debug, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExploreExpect {
    /// True when every reached state was explored within the bound.
    #[serde(deserialize_with = "crate::plain::boolean")]
    pub complete: bool,
    /// The input combinations of one tick, every exposed input's value count times every
    /// opaque instance's outcome count; there exactly when the composite has an opaque
    /// instance at any depth (rule `explore`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[serde(deserialize_with = "crate::plain::option_integer")]
    pub combinations: Option<u64>,
    /// The number of states reached, the initial state included.
    #[serde(deserialize_with = "crate::plain::integer")]
    pub reachable: u64,
    /// The reached states as a set; each names every instance with state.
    pub states: Vec<Assignment>,
    /// One per property of the composite, in its order.
    pub properties: Vec<PropertyResult>,
}

impl PartialEq for ExploreExpect {
    fn eq(&self, other: &Self) -> bool {
        fn set(states: &[Assignment]) -> BTreeSet<&Assignment> {
            states.iter().collect()
        }
        self.complete == other.complete
            && self.combinations == other.combinations
            && self.reachable == other.reachable
            && self.properties == other.properties
            && set(&self.states) == set(&other.states)
    }
}

/// The verdict of one property.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PropertyResult {
    /// The property.
    pub name: Name,
    /// `holds` or `fails`.
    pub verdict: PropertyVerdict,
    /// `fails` only: the shortest failing trace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trace: Option<Vec<Assignment>>,
}

/// The verdict of a property in an exploration.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PropertyVerdict {
    /// No explored tick fails it.
    Holds,
    /// An explored tick fails it.
    Fails,
}

/// A search over variants (design § 7.2, § 7.3).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SearchSection {
    /// The search mode.
    pub mode: SearchMode,
    /// The properties a variant must hold to pass.
    pub require: Vec<Name>,
    /// The mutation points, in the order that orders the variants.
    pub points: Vec<MutationPoint>,
    /// The parameters of the genetic search (rule `genetic`); absent, every one has its
    /// default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub genetic: Option<GeneticSection>,
    /// The result; `None` in a refusal document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expect: Option<SearchExpect>,
}

/// A search mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SearchMode {
    /// Every combination of point values.
    Exhaustive,
}

/// A mutation point.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MutationPoint {
    /// Unique in the search.
    pub name: Name,
    /// `kind` or `source`.
    pub point: PointKind,
    /// An instance (`kind`) or an instance's input (`source`).
    pub at: String,
    /// Kind names or output endpoints; the first is the base circuit's.
    pub values: Vec<String>,
}

/// A mutation point form.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PointKind {
    /// Varies an instance's kind among kinds with the same ports.
    Kind,
    /// Varies which output drives one instance input.
    Source,
}

/// The result of `search`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SearchExpect {
    /// The number of variants, stated before any is evaluated.
    #[serde(deserialize_with = "crate::plain::integer")]
    pub product: u64,
    /// One per variant, in enumeration order.
    pub rows: Vec<SearchResultRow>,
    /// The Pareto front of the rows that pass (rule `front`); there exactly when the composite
    /// declares KPIs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub front: Option<Vec<FrontMember>>,
}

/// One variant and its verdict.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SearchResultRow {
    /// The points whose value is not the base value, in point order.
    pub delta: Vec<Edit>,
    /// The verdict.
    pub verdict: Verdict,
    /// `stillborn` only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal: Option<ExpectedRefusal>,
    /// `fails-scenarios` only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenario: Option<ExpectedScenarioFailure>,
    /// `fails-property` only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub property: Option<ExpectedPropertyFailure>,
    /// `passes` and `out-of-bounds` only, when the composite declares KPIs: the value of every
    /// KPI of the variant, in declaration order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kpis: Option<KpiValues>,
    /// `out-of-bounds` only: the first KPI, in declaration order, outside its bounds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub broken: Option<Name>,
}

/// One edit of a delta.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    /// The mutation point.
    pub point: Name,
    /// Its value in this variant.
    pub value: String,
}

/// A variant's verdict, the first that applies in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    /// `check` refuses the variant.
    Stillborn,
    /// A scenario of the composite fails on the variant.
    FailsScenarios,
    /// A required property fails in the variant's exploration.
    FailsProperty,
    /// The composite declares KPIs and a KPI of the variant is outside its bounds.
    OutOfBounds,
    /// None of the above.
    Passes,
}

/// A refusal as a document states it: the command, the word and the place.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExpectedRefusal {
    /// The command that gives it.
    pub command: Command,
    /// The refusal word.
    pub word: RefusalWord,
    /// Where.
    pub at: String,
}

/// The first failing tick of a scenario run, as a document states it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExpectedScenarioFailure {
    /// The scenario.
    pub name: Name,
    /// The tick, from 0.
    #[serde(deserialize_with = "crate::plain::integer")]
    pub tick: u64,
    /// The exposed output, or `<instance>.state`.
    pub port: String,
    /// What the scenario states.
    pub expected: Literal,
    /// What the variant gave.
    pub actual: Literal,
}

/// A failing required property, as a document states it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExpectedPropertyFailure {
    /// The property.
    pub name: Name,
    /// Its shortest failing trace.
    pub trace: Vec<Assignment>,
}
