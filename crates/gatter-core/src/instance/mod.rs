//! An instance of an atom with its parameters resolved against its kind: its typed ports, its
//! state and the machine that evaluates it.

mod fsm;
mod learn;
mod machine;
mod params;
mod table;
mod tree;

use std::collections::BTreeMap;

use crate::catalog::Kind;
use crate::document::{AbsentPolicy, KindSignature, Parameter, ParameterSort, Port};
use crate::name::Name;
use crate::node::Node;
use crate::path::Path;
use crate::predicate::Predicate;
use crate::types::{Type, Value};

pub use fsm::{Fsm, Transition};
pub(crate) use learn::Form;
pub(crate) use machine::{Comparison, Machine, Op};
use params::{Held, Phase, Resolved};

/// An atom instance after `check`: its path, kind, typed ports, latency and state.
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    /// Its path below the composite that `check` admitted (`held`, `t/e/last`).
    pub path: Path,
    /// The kind it is an instance of.
    pub kind: Name,
    /// Its input ports, in port order.
    pub inputs: Vec<Port>,
    /// Its output ports, in port order.
    pub outputs: Vec<Port>,
    /// Ticks from an input to an output; 0 makes every output read every input in the tick.
    pub latency: u32,
    /// What it does with `absent`.
    pub absent: AbsentPolicy,
    /// Its state's type and initial value; `None` for an instance without state.
    pub state: Option<StateSpec>,
    /// For each input, whether the kind's contract assumes something of it (rule 2).
    pub assumed: Vec<bool>,
    pub(crate) machine: Machine,
}

impl Unit {
    /// The fsm table that evaluates it: an `fsm`'s own, or the one a behaviour-tree atom
    /// compiles to; `None` for every other atom.
    pub fn fsm(&self) -> Option<&Fsm> {
        match &self.machine {
            Machine::Fsm(fsm) | Machine::Compiled(fsm) => Some(fsm.as_ref()),
            _ => None,
        }
    }

    /// The outcome names of an opaque instance, in declared order (rule `oracle`); `None` for
    /// an instance of any other kind.
    pub fn outcomes(&self) -> Option<&[Name]> {
        match &self.machine {
            Machine::Opaque(oracle) => Some(&oracle.names),
            _ => None,
        }
    }

    /// The type an answer of an opaque instance is read as: the enum of its outcome names
    /// (`absent` being a value of every type); `None` for an instance of any other kind.
    pub fn answer_type(&self) -> Option<Type> {
        self.outcomes().map(|names| Type::Enum(names.to_vec()))
    }
}

/// The type and initial value of an instance's state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateSpec {
    /// The state's type.
    pub ty: Type,
    /// Its value at tick 0.
    pub initial: Value,
}

/// Resolves an instance named `name` of `kind` with `params`; the error says which parameter
/// is wrong and how.
pub(crate) fn resolve(
    name: &Name,
    kind: &Kind,
    params: &BTreeMap<Name, Node>,
) -> Result<Unit, String> {
    let signature = &kind.signature;
    let declared = |key: &Name| {
        signature
            .parameters
            .iter()
            .any(|parameter| parameter.name == *key)
    };
    if let Some(unknown) = params.keys().find(|key| !declared(key)) {
        return Err(format!("{} has no parameter `{unknown}`", signature.name));
    }
    for parameter in &signature.parameters {
        match (
            given(signature, parameter, params),
            params.contains_key(&parameter.name),
        ) {
            (Given::Always, false) => {
                return Err(format!("the parameter `{}` is missing", parameter.name));
            }
            (Given::For(words), false) => {
                return Err(format!(
                    "the parameter `{}` is missing; it is given for {words}",
                    parameter.name
                ));
            }
            (Given::NotFor(words), true) => {
                return Err(format!(
                    "the parameter `{}` is given only for {words}",
                    parameter.name
                ));
            }
            _ => {}
        }
    }
    let mut held = Resolved::new();
    for phase in [Phase::Free, Phase::Dependent] {
        for parameter in &signature.parameters {
            if phase.covers(parameter.sort)
                && let Some(node) = params.get(&parameter.name)
            {
                let value = params::read(parameter, node, &held).map_err(named(&parameter.name))?;
                held.insert(parameter.name.clone(), value);
            }
        }
    }
    let inputs = params::ports(&signature.inputs, &held)?;
    let outputs = params::ports(&signature.outputs, &held)?;
    distinct_ports(&inputs, &outputs)?;
    let state_type = signature
        .contract
        .state
        .as_ref()
        .map(|expr| params::type_of(expr, &held))
        .transpose()?;
    for parameter in &signature.parameters {
        if Phase::Ported.covers(parameter.sort)
            && let Some(node) = params.get(&parameter.name)
        {
            let value = ported(parameter.sort, node, &held, &inputs, &outputs)
                .map_err(named(&parameter.name))?;
            held.insert(parameter.name.clone(), value);
        }
    }
    let (machine, initial) = machine::build(
        kind.behaviour,
        &held,
        &inputs,
        &outputs,
        state_type.as_ref(),
        signature.opaque.as_ref(),
    )?;
    Ok(Unit {
        path: Path::from(name),
        kind: signature.name.clone(),
        assumed: assumed_inputs(kind, &inputs),
        inputs,
        outputs,
        latency: signature.contract.latency,
        absent: signature.absent,
        state: state_type.map(|ty| StateSpec { ty, initial }),
        machine,
    })
}

/// Whether an instance gives a parameter (its `only_for`), the words of the deciding
/// parameter named for a message.
enum Given {
    /// It has no `only_for`: required.
    Always,
    /// The deciding parameter holds one of the words: required.
    For(String),
    /// The deciding parameter holds another of its words: refused.
    NotFor(String),
    /// The deciding parameter holds none of its words, or is missing: its own read refuses
    /// the instance.
    Undecided,
}

fn given(signature: &KindSignature, parameter: &Parameter, params: &BTreeMap<Name, Node>) -> Given {
    let Some(only_for) = &parameter.only_for else {
        return Given::Always;
    };
    let words = || {
        let listed: Vec<&str> = only_for.words.iter().map(Name::as_str).collect();
        format!("`{}` {}", only_for.param, listed.join(", "))
    };
    let held = params.get(&only_for.param).and_then(Node::as_str);
    let decider_words = signature
        .parameters
        .iter()
        .find(|other| other.name == only_for.param)
        .and_then(|other| other.words.as_ref());
    match (held, decider_words) {
        (Some(word), Some(admitted)) if admitted.iter().any(|known| *known == word) => {
            if only_for.words.iter().any(|listed| *listed == word) {
                Given::For(words())
            } else {
                Given::NotFor(words())
            }
        }
        _ => Given::Undecided,
    }
}

/// Reads a parameter of sort `transitions` or `table`, which reads the instance's ports.
fn ported(
    sort: ParameterSort,
    node: &Node,
    held: &Resolved,
    inputs: &[Port],
    outputs: &[Port],
) -> Result<Held, String> {
    match sort {
        ParameterSort::Transitions => {
            let states = params::find(held, |value| match value {
                Held::States(states) => Some(states),
                _ => None,
            })
            .ok_or_else(|| "transitions need a states parameter".to_owned())?;
            fsm::transitions(node, states, inputs, outputs).map(Held::Transitions)
        }
        _ => match (inputs, outputs) {
            ([from], [to]) => table::rows(node, from, to).map(Held::Table),
            _ => Err("a table needs a kind of one input and one output".to_owned()),
        },
    }
}

/// Prefixes a message with the parameter it is about.
fn named(parameter: &Name) -> impl Fn(String) -> String + '_ {
    move |message| format!("parameter `{parameter}`: {message}")
}

fn distinct_ports(inputs: &[Port], outputs: &[Port]) -> Result<(), String> {
    let mut seen: Vec<&Name> = Vec::new();
    for port in inputs.iter().chain(outputs) {
        if port.name == "state" {
            return Err("a port is never named `state`".to_owned());
        }
        if seen.contains(&&port.name) {
            return Err(format!("two ports are named `{}`", port.name));
        }
        seen.push(&port.name);
    }
    Ok(())
}

/// For each input, whether a predicate of the kind's `assume` reads it.
fn assumed_inputs(kind: &Kind, inputs: &[Port]) -> Vec<bool> {
    let references: Vec<&str> = kind
        .signature
        .contract
        .assume
        .iter()
        .flat_map(Predicate::references)
        .collect();
    inputs
        .iter()
        .map(|port| references.contains(&port.name.as_str()))
        .collect()
}
