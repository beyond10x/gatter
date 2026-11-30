//! Kind declarations (`spec/meta/documents.yaml`, shapes `kind` to `kind-tick`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::name::Name;
use crate::node::Node;
use crate::predicate::Predicate;
use crate::types::{Literal, Type, TypeExpr, TypeForm};

/// A component kind as a document declares it (design § 3.5, § 3.7).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentKind {
    /// The kind's name, by which an instance names it.
    pub name: Name,
    /// One line.
    pub summary: String,
    /// The parameters an instance gives values to.
    #[serde(default)]
    pub parameters: Vec<Parameter>,
    /// The input ports.
    pub inputs: Ports,
    /// The output ports.
    pub outputs: Ports,
    /// Assume/guarantee, state and latency.
    pub contract: Contract,
    /// What the kind does with `absent`.
    pub absent: AbsentPolicy,
    /// The declared outcome set of a kind declared by its contract only (rule `opaque`);
    /// `None` for every other kind.
    #[serde(default)]
    pub opaque: Option<Opaque>,
    /// The conformance scenarios.
    pub scenarios: Vec<KindScenario>,
}

impl ComponentKind {
    /// The declaration without its summary and scenarios: what `check` and `step` read.
    pub fn signature(&self) -> KindSignature {
        KindSignature {
            name: self.name.clone(),
            parameters: self.parameters.clone(),
            inputs: self.inputs.clone(),
            outputs: self.outputs.clone(),
            contract: self.contract.clone(),
            absent: self.absent,
            opaque: self.opaque.clone(),
        }
    }
}

/// What the kernel knows of a kind: its name, parameters, ports, contract and absent policy.
#[derive(Clone, Debug, PartialEq)]
pub struct KindSignature {
    /// The kind's name.
    pub name: Name,
    /// Its parameters, in declared order.
    pub parameters: Vec<Parameter>,
    /// Its input ports.
    pub inputs: Ports,
    /// Its output ports.
    pub outputs: Ports,
    /// Its contract.
    pub contract: Contract,
    /// What it does with `absent`.
    pub absent: AbsentPolicy,
    /// Its declared outcome set when it is opaque (rule `opaque`).
    pub opaque: Option<Opaque>,
}

/// The oracle part of a kind declared by its contract only (design § 3.7, § 4): its declared
/// outcome set. Such a kind has no evaluation rule: its outputs at a tick come from an answer
/// (rule `oracle`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Opaque {
    /// At least one, in the order exploration enumerates them.
    pub outcomes: Vec<Outcome>,
}

impl Opaque {
    /// The outcome names, in declared order.
    pub fn names(&self) -> Vec<&Name> {
        self.outcomes.iter().map(|outcome| &outcome.name).collect()
    }
}

/// One outcome of an oracle: a name, and the value of every output of the kind when the host
/// reports it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outcome {
    /// Unique in the kind and never `absent`: the answer a scenario or an exploration gives.
    pub name: Name,
    /// A present value of every output of the kind.
    pub out: BTreeMap<Name, Literal>,
}

/// A typed port; in a kind declaration its type may name a parameter.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Port<T = Type> {
    /// Unique among the inputs and outputs of its kind or composite; never `state`.
    pub name: Name,
    /// Its type.
    #[serde(rename = "type")]
    pub ty: T,
}

/// The ports of a kind: written out, or held by a parameter of sort `ports`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Ports {
    /// A list of entries, each one port or the ports a parameter gives, in list order.
    List(Vec<PortEntry>),
    /// `{param: <name>}`.
    Param(ParamRef),
}

/// One entry of a kind's port list.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum PortEntry {
    /// A typed port.
    Port(Port<TypeExpr>),
    /// One port per name a parameter holds (`port-each`).
    Each(PortEach),
    /// One port per field of the record a parameter holds (`port-fields`).
    Fields(PortFields),
}

/// `{each: <parameter>, type: <type>}`: one port per name of a parameter of sort `names`, or
/// per variant of the enum a parameter of sort `type` holds, each of one type.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortEach {
    /// The parameter.
    pub each: Name,
    /// The type of every one of these ports.
    #[serde(rename = "type")]
    pub ty: TypeExpr,
}

/// `{fields: <parameter>}`: one port per field of the record a parameter of sort `type` holds,
/// named by the field and of its type.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortFields {
    /// The parameter.
    pub fields: Name,
}

impl Ports {
    /// The ports of a list of typed ports.
    pub fn of(ports: &[Port]) -> Self {
        Ports::List(
            ports
                .iter()
                .map(|port| {
                    PortEntry::Port(Port {
                        name: port.name.clone(),
                        ty: TypeExpr::Type(port.ty.clone()),
                    })
                })
                .collect(),
        )
    }
}

/// `{param: <name>}`: a reference to a parameter of a kind.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParamRef {
    /// The parameter.
    pub param: Name,
}

/// A parameter of a kind.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parameter {
    /// Its name.
    pub name: Name,
    /// What it holds.
    pub sort: ParameterSort,
    /// Sort `type` only: the constructors it admits; `None` admits every type.
    #[serde(default)]
    pub one_of: Option<Vec<TypeForm>>,
    /// Sort `value`: the `type` parameter the value is of; sort `state`: the `states` parameter.
    #[serde(default)]
    pub of: Option<Name>,
    /// Sort `word` only, and required there: the words the parameter admits.
    #[serde(default)]
    pub words: Option<Vec<Name>>,
    /// Sort `count`, required there: the least value. Sort `names`: the fewest names, 1 when
    /// absent.
    #[serde(default)]
    #[serde(deserialize_with = "crate::plain::option_integer")]
    pub min: Option<i64>,
    /// Sort `count`, required there: the greatest value, at least `min`. Sort `names`: the most
    /// names, no most when absent.
    #[serde(default)]
    #[serde(deserialize_with = "crate::plain::option_integer")]
    pub max: Option<i64>,
    /// Where the parameter is given; absent for always.
    #[serde(default)]
    pub only_for: Option<OnlyFor>,
}

/// Where a parameter is given: exactly when the `word` parameter `param` holds one of
/// `words`; elsewhere it is refused.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OnlyFor {
    /// A parameter of the same kind, of sort `word`.
    pub param: Name,
    /// At least one word of that parameter.
    pub words: Vec<Name>,
}

/// What a parameter holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ParameterSort {
    /// A type.
    Type,
    /// A value of the type parameter named by `of`, or `absent`.
    Value,
    /// A list of ports.
    Ports,
    /// A list of state names.
    States,
    /// One name of the `states` parameter named by `of`.
    State,
    /// A list of fsm transitions.
    Transitions,
    /// One of the parameter's `words`.
    Word,
    /// A list of at least `min` (default 1) and at most `max` names, no name twice.
    Names,
    /// One row per present value of the type of the kind's one input (`map`).
    Table,
    /// An integer from the parameter's `min` to its `max`, both included.
    Count,
    /// `.mspec` text: the members of one modelspec `model` (rule `lowering`).
    Source,
    /// `none`, or `blake3:` and the digest of a `.msckpt` file (rule `lifting`).
    Digest,
    /// A mapping of the shape `training` (rule `learned`).
    Training,
}

/// Assume/guarantee over ports (design § 3.3).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    /// Ticks from an input to an output: 0 makes every output depend on every input within the
    /// tick (rule T1); 1 or more makes none.
    #[serde(deserialize_with = "crate::plain::integer")]
    pub latency: u32,
    /// The type of the kind's state; `None` for a kind without state.
    #[serde(default)]
    pub state: Option<TypeExpr>,
    /// Predicates over inputs.
    #[serde(default)]
    pub assume: Vec<Predicate>,
    /// Predicates over outputs, inputs and `state`.
    #[serde(default)]
    pub guarantee: Vec<Predicate>,
}

/// What a kind does with `absent` (rule T2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AbsentPolicy {
    /// When any input is absent at a tick, every output is absent at that tick.
    Strict,
    /// `absent` is one more value.
    Value,
}

/// A scenario of one instance of a kind, its ports exposed directly.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KindScenario {
    /// Unique in the kind.
    pub name: Name,
    /// One line.
    #[serde(default)]
    pub summary: Option<String>,
    /// The instance's parameter values.
    #[serde(default)]
    pub params: BTreeMap<Name, Node>,
    /// Ticks 0, 1, ... from the initial state.
    pub ticks: Vec<KindTick>,
}

/// One tick of a kind scenario.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KindTick {
    /// Every input's value.
    #[serde(rename = "in")]
    pub inputs: BTreeMap<Name, Literal>,
    /// The answer of the one instance, an outcome name or `absent`; there exactly when the kind
    /// is opaque (rule `oracle`).
    #[serde(default)]
    pub oracle: Option<Literal>,
    /// Every output's expected value.
    #[serde(rename = "out")]
    pub outputs: BTreeMap<Name, Literal>,
    /// The expected state after the tick; there exactly when the kind has state.
    #[serde(default)]
    pub next: Option<Literal>,
}
