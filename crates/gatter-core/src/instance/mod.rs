//! An instance with its parameters resolved against its kind: its typed ports, its state and
//! the machine that evaluates it.

mod fsm;
mod params;

use std::collections::BTreeMap;

use crate::catalog::{Behaviour, Kind};
use crate::document::{AbsentPolicy, ParameterSort, Port};
use crate::name::Name;
use crate::node::Node;
use crate::predicate::Predicate;
use crate::types::{Type, Value};

pub(crate) use fsm::{Fsm, Transition};
use params::{Held, Phase, Resolved};

/// An instance of a composite after `check`: its kind, typed ports, latency and state.
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    /// The instance's name.
    pub name: Name,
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

/// The type and initial value of an instance's state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateSpec {
    /// The state's type.
    pub ty: Type,
    /// Its value at tick 0.
    pub initial: Value,
}

/// How a unit is evaluated, with what its parameters fix.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Machine {
    And,
    Or,
    Not,
    Register,
    Fsm(Fsm),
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
    if let Some(missing) = signature
        .parameters
        .iter()
        .find(|parameter| !params.contains_key(&parameter.name))
    {
        return Err(format!("the parameter `{}` is missing", missing.name));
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
        if parameter.sort == ParameterSort::Transitions
            && let Some(node) = params.get(&parameter.name)
        {
            let states = params::states(&held).ok_or_else(|| {
                format!(
                    "parameter `{}`: transitions need a states parameter",
                    parameter.name
                )
            })?;
            let transitions = fsm::transitions(node, states, &inputs, &outputs)
                .map_err(named(&parameter.name))?;
            held.insert(parameter.name.clone(), Held::Transitions(transitions));
        }
    }
    let state = state_type.map(|ty| StateSpec {
        ty,
        initial: params::initial_state(&signature.parameters, &held),
    });
    Ok(Unit {
        name: name.clone(),
        kind: signature.name.clone(),
        assumed: assumed_inputs(kind, &inputs),
        inputs,
        outputs,
        latency: signature.contract.latency,
        absent: signature.absent,
        state,
        machine: machine(kind.behaviour, &held),
    })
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
            return Err(format!("the port `{}` is named twice", port.name));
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

fn machine(behaviour: Behaviour, held: &Resolved) -> Machine {
    match behaviour {
        Behaviour::And => Machine::And,
        Behaviour::Or => Machine::Or,
        Behaviour::Not => Machine::Not,
        Behaviour::Register => Machine::Register,
        Behaviour::Fsm => Machine::Fsm(Fsm {
            states: params::states(held).cloned().unwrap_or_default(),
            transitions: params::transitions(held).cloned().unwrap_or_default(),
        }),
    }
}
