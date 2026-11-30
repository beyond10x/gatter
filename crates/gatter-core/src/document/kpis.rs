//! KPI declarations and structures as a document writes them (`spec/meta/documents.yaml`,
//! shapes `kpi-declaration`, `term`, `mux-branch` and `measure`; design § 7.4).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::name::Name;
use crate::node::{Fields, Node};
use crate::number::Number;
use crate::predicate::Predicate;

/// Which way a KPI is better.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum KpiBetter {
    /// A smaller value is better.
    Lower,
    /// A larger value is better.
    Higher,
}

/// How a KPI composes (rule `kpi-compose`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum KpiCompose {
    /// A sum everywhere.
    Additive,
    /// A sum in series, the greatest in parallel and fallback.
    Critical,
    /// A product in series and parallel, one minus the product of the complements over a
    /// fallback.
    Reliability,
    /// No rule: the value comes from the scenarios only.
    Measured,
}

/// One KPI of the top composite as the document writes it. The reader holds it to rule `kpi`
/// ([`crate::declared_kpis`]); `better` is optional here only so that its absence is refused
/// at its own key.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KpiDeclaration {
    /// Unique among the KPIs of the composite.
    pub name: Name,
    /// One non-empty line naming the unit.
    pub unit: String,
    /// Which way is better; always given in a document the reader admits.
    #[serde(default)]
    pub better: Option<KpiBetter>,
    /// The least value the KPI may have.
    #[serde(default)]
    pub min: Option<Number>,
    /// The greatest value the KPI may have.
    #[serde(default)]
    pub max: Option<Number>,
    /// How it composes.
    pub compose: KpiCompose,
    /// The value of an instance of each atom or opaque kind, by kind name.
    #[serde(default)]
    pub figures: Option<BTreeMap<Name, Number>>,
    /// How the scenarios yield a value.
    #[serde(default)]
    pub measure: Option<Measure>,
    /// The gap between the derived and the measured value above which `kpi` reports a finding.
    #[serde(default)]
    pub tolerance: Option<Number>,
}

/// How a KPI's measured value comes out of the scenarios (rule `kpi-measure`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Measure {
    /// The number of ticks at which the predicate holds.
    Count(Predicate),
    /// That number divided by the number of ticks.
    Share(Predicate),
}

impl Measure {
    /// The predicate it evaluates at each tick.
    pub fn predicate(&self) -> &Predicate {
        match self {
            Measure::Count(predicate) | Measure::Share(predicate) => predicate,
        }
    }

    fn from_node(node: &Node) -> Result<Self, String> {
        let (key, body) = node
            .single_entry()
            .ok_or("a measure is a mapping with one key: count or share")?;
        let predicate = Predicate::from_node(body)?;
        match key {
            "count" => Ok(Measure::Count(predicate)),
            "share" => Ok(Measure::Share(predicate)),
            other => Err(format!(
                "`{other}` is no measure; the forms are count and share"
            )),
        }
    }
}

impl<'de> Deserialize<'de> for Measure {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let node = Node::deserialize(deserializer)?;
        Measure::from_node(&node).map_err(serde::de::Error::custom)
    }
}

/// A node of a structure (rule `kpi-compose`): the name of an instance, or a term over terms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Term {
    /// An instance of the composite, by name.
    Instance(Name),
    /// Operands in sequence.
    Series(Vec<Term>),
    /// Operands side by side that all must finish or succeed.
    Parallel(Vec<Term>),
    /// Operands tried until one succeeds.
    Fallback(Vec<Term>),
    /// One operand chosen by a selector, each with its weight.
    Mux(Vec<MuxBranch>),
}

/// One branch of a `mux` term.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MuxBranch {
    /// How often the branch is taken against the others, from 1 to 1000.
    pub weight: u16,
    /// What the branch is.
    pub of: Term,
}

/// The greatest weight of a `mux` branch.
const MAX_WEIGHT: i128 = 1000;

impl Term {
    fn from_node(node: &Node) -> Result<Self, String> {
        if let Node::Str(name) = node {
            return Name::new(name.as_str()).map(Term::Instance);
        }
        let (key, body) = node.single_entry().ok_or(
            "a term is an instance name or a mapping with one key: series, parallel, fallback \
             or mux",
        )?;
        let items = body
            .as_seq()
            .filter(|items| !items.is_empty())
            .ok_or_else(|| format!("`{key}` lists at least one operand"))?;
        let terms = || {
            items
                .iter()
                .map(Term::from_node)
                .collect::<Result<Vec<_>, _>>()
        };
        match key {
            "series" => terms().map(Term::Series),
            "parallel" => terms().map(Term::Parallel),
            "fallback" => terms().map(Term::Fallback),
            "mux" => items
                .iter()
                .map(MuxBranch::from_node)
                .collect::<Result<Vec<_>, _>>()
                .map(Term::Mux),
            other => Err(format!(
                "`{other}` is no term; the forms are series, parallel, fallback and mux"
            )),
        }
    }
}

impl MuxBranch {
    fn from_node(node: &Node) -> Result<Self, String> {
        let fields = Fields::of(node, "a mux branch", &["weight", "of"], &["weight", "of"])?;
        let weight = match fields.require("weight")? {
            Node::Int(weight) if (1..=MAX_WEIGHT).contains(weight) => {
                u16::try_from(*weight).map_err(|error| error.to_string())?
            }
            other => {
                return Err(format!(
                    "a mux weight is an integer from 1 to {MAX_WEIGHT}, not {other:?}"
                ));
            }
        };
        let of = Term::from_node(fields.require("of")?)?;
        Ok(Self { weight, of })
    }
}

impl<'de> Deserialize<'de> for Term {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let node = Node::deserialize(deserializer)?;
        Term::from_node(&node).map_err(serde::de::Error::custom)
    }
}
