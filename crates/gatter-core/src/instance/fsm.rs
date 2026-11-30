//! The parameter `transitions` of an `fsm`: each transition's states, guard and outputs read
//! against the machine's states and ports.

use crate::document::Port;
use crate::name::Name;
use crate::node::{Fields, Node};
use crate::predicate::{BoundPredicate, Predicate};
use crate::types::{Literal, Value};

/// A resolved Mealy machine: the table of an `fsm`, or the one a behaviour-tree atom compiles
/// to (rule `behaviour-tree`).
#[derive(Clone, Debug, PartialEq)]
pub struct Fsm {
    pub(crate) states: Vec<Name>,
    pub(crate) transitions: Vec<Transition>,
}

impl Fsm {
    /// The states, in declared order.
    pub fn states(&self) -> &[Name] {
        &self.states
    }

    /// The transitions, in priority order.
    pub fn transitions(&self) -> &[Transition] {
        &self.transitions
    }
}

/// One transition, its guard reading inputs by index.
#[derive(Clone, Debug, PartialEq)]
pub struct Transition {
    pub(crate) from: usize,
    pub(crate) when: Option<BoundPredicate<usize>>,
    pub(crate) to: usize,
    pub(crate) out: Vec<Value>,
}

impl Transition {
    /// The state it leaves, by index among the states.
    pub fn from(&self) -> usize {
        self.from
    }

    /// Its guard over the inputs by index; `None` is always enabled.
    pub fn when(&self) -> Option<&BoundPredicate<usize>> {
        self.when.as_ref()
    }

    /// The state it enters, by index among the states.
    pub fn to(&self) -> usize {
        self.to
    }

    /// One value per output, in port order.
    pub fn out(&self) -> &[Value] {
        &self.out
    }
}

/// Reads a list of transitions over `states`, guards over `inputs`, outputs naming every one
/// of `outputs`.
pub(super) fn transitions(
    node: &Node,
    states: &[Name],
    inputs: &[Port],
    outputs: &[Port],
) -> Result<Vec<Transition>, String> {
    let items = node
        .as_seq()
        .ok_or_else(|| "transitions are a list".to_owned())?;
    items
        .iter()
        .enumerate()
        .map(|(position, item)| {
            transition(item, states, inputs, outputs)
                .map_err(|message| format!("transition {position}: {message}"))
        })
        .collect()
}

fn transition(
    node: &Node,
    states: &[Name],
    inputs: &[Port],
    outputs: &[Port],
) -> Result<Transition, String> {
    let fields = Fields::of(
        node,
        "a transition",
        &["from", "when", "to", "out"],
        &["from", "to", "out"],
    )?;
    let resolve_input = |reference: &str| {
        let index = inputs.iter().position(|port| port.name == reference)?;
        Some((index, inputs.get(index)?.ty.clone()))
    };
    let when = fields
        .get("when")
        .map(|guard| Predicate::from_node(guard).and_then(|guard| guard.bind(&resolve_input)))
        .transpose()?;
    Ok(Transition {
        from: state_index(fields.require("from")?, states)?,
        when,
        to: state_index(fields.require("to")?, states)?,
        out: transition_outputs(fields.require("out")?, outputs)?,
    })
}

fn state_index(node: &Node, states: &[Name]) -> Result<usize, String> {
    let text = node
        .as_str()
        .ok_or_else(|| "a state is a name".to_owned())?;
    states
        .iter()
        .position(|state| *state == text)
        .ok_or_else(|| format!("`{text}` is not one of the states"))
}

fn transition_outputs(node: &Node, outputs: &[Port]) -> Result<Vec<Value>, String> {
    let entries = node
        .as_map()
        .ok_or_else(|| "`out` maps every output to its value".to_owned())?;
    if let Some((key, _)) = entries
        .iter()
        .find(|(key, _)| !outputs.iter().any(|port| port.name == key.as_str()))
    {
        return Err(format!("`out` names `{key}`, which is no output"));
    }
    outputs
        .iter()
        .map(|port| {
            let (_, value) = entries
                .iter()
                .find(|(key, _)| port.name == key.as_str())
                .ok_or_else(|| format!("`out` does not name the output `{}`", port.name))?;
            port.ty.read(&Literal::from_node(value)?)
        })
        .collect()
}
