//! Composites (`spec/meta/documents.yaml`, shapes `composite` to `property`).

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::document::kind::Port;
use crate::document::kpis::{KpiDeclaration, Term};
use crate::name::Name;
use crate::node::Node;
use crate::path::Path;
use crate::predicate::Predicate;
use crate::types::Literal;

/// A composite as a document writes it: instances, connections and exposed ports
/// (design § 3.6).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Composite {
    /// The first segment of every instance path inside it.
    pub name: Name,
    /// One line.
    pub summary: String,
    /// Exposed input ports.
    pub inputs: Vec<Port>,
    /// Exposed output ports.
    pub outputs: Vec<Port>,
    /// In declaration order, which decides the order of states and of refusals (rule `nest`).
    pub instances: Vec<Instance>,
    /// Wires.
    pub connections: Vec<Connection>,
    /// The composite's scenarios.
    #[serde(default)]
    pub scenarios: Vec<CompositeScenario>,
    /// Its invariants.
    #[serde(default)]
    pub properties: Vec<Property>,
    /// How its instances compose, which every KPI with a rule reads (rule `kpi-compose`).
    #[serde(default)]
    pub structure: Option<Term>,
    /// Its KPIs, part of its contract (rule `kpi`); the top composite's only.
    #[serde(default)]
    pub kpis: Vec<KpiDeclaration>,
}

/// One use of a kind.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Instance {
    /// Unique in the composite.
    pub name: Name,
    /// The kind.
    pub kind: Name,
    /// One value per parameter of the kind.
    #[serde(default)]
    pub params: BTreeMap<Name, Node>,
}

/// A wire from an exposed input or an instance output to an exposed output or an instance
/// input; each end an endpoint (`req`, `held.q`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Connection {
    /// The driving end.
    pub from: String,
    /// The driven end.
    pub to: String,
}

/// A scenario of a composite.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompositeScenario {
    /// Unique in the composite.
    pub name: Name,
    /// One line.
    #[serde(default)]
    pub summary: Option<String>,
    /// Ticks 0, 1, ... from the initial state.
    pub ticks: Vec<CompositeTick>,
}

/// One tick of a composite scenario.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompositeTick {
    /// Every exposed input's value.
    #[serde(rename = "in")]
    pub inputs: BTreeMap<Name, Literal>,
    /// The answer of every opaque instance at any depth, keyed by its path below the
    /// composite; there exactly when the composite has such an instance (rule `oracle`).
    #[serde(default)]
    pub oracle: Option<BTreeMap<Path, Literal>>,
    /// Every exposed output's expected value.
    #[serde(rename = "out")]
    pub outputs: BTreeMap<Name, Literal>,
    /// The expected state after the tick of every atom instance with state, at any depth,
    /// keyed by its path below the composite (`held`, `t/e/last`).
    #[serde(default)]
    pub next: Option<BTreeMap<Path, Literal>>,
}

/// An invariant (design § 7.1).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Property {
    /// Unique in the composite.
    pub name: Name,
    /// One line.
    pub summary: String,
    /// True at every tick.
    pub invariant: Predicate,
}
