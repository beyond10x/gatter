//! Binding a composite's scenarios and properties to its circuit: every value read against its
//! port's or state's type, every reference resolved; else `MalformedDocument` at the key.

use std::collections::BTreeMap;

use crate::check::Circuit;
use crate::document::{CompositeScenario, Port, Property, malformed};
use crate::name::Name;
use crate::predicate::BoundPredicate;
use crate::refusal::Refusal;
use crate::scenario::{ExpectedState, Scenario, ScenarioTick};
use crate::state::State;
use crate::step::Evaluation;
use crate::types::{Literal, Type, Value};

/// A place a property reads: a signal of the tick, or an instance's state at its start.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Probe {
    /// The value on a port at the tick, by signal.
    Signal(usize),
    /// An instance's state at the start of the tick, by state slot.
    State(usize),
}

/// A property bound to its circuit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoundProperty {
    /// The property's name.
    pub name: Name,
    /// Its invariant.
    pub invariant: BoundPredicate<Probe>,
}

impl BoundProperty {
    /// Whether the invariant holds at a tick: `evaluation` is the tick, `start` the state at
    /// its start.
    pub fn holds(&self, evaluation: &Evaluation, start: &State) -> bool {
        let read = |probe: &Probe| match *probe {
            Probe::Signal(signal) => evaluation.signal(signal),
            Probe::State(slot) => start.get(slot),
        };
        self.invariant.holds(&read)
    }
}

/// Reads the values `given` for exactly the ports `ports`, in port order.
pub(crate) fn bind_values(
    ports: &[Port],
    given: &BTreeMap<Name, Literal>,
    at: &str,
) -> Result<Vec<Value>, Refusal> {
    if let Some(key) = given
        .keys()
        .find(|key| !ports.iter().any(|port| port.name == **key))
    {
        return Err(malformed(
            format!("{at}.{key}"),
            format!("`{key}` is no port here"),
        ));
    }
    ports
        .iter()
        .map(|port| {
            let literal = given
                .get(&port.name)
                .ok_or_else(|| malformed(at, format!("the port `{}` has no value", port.name)))?;
            port.ty
                .read(literal)
                .map_err(|detail| malformed(format!("{at}.{}", port.name), detail))
        })
        .collect()
}

pub(super) fn scenarios(
    circuit: &Circuit,
    scenarios: &[CompositeScenario],
) -> Result<Vec<Scenario>, Refusal> {
    scenarios
        .iter()
        .enumerate()
        .map(|(index, scenario)| {
            let ticks = scenario
                .ticks
                .iter()
                .enumerate()
                .map(|(tick, step)| {
                    let at = format!("composite.scenarios[{index}].ticks[{tick}]");
                    Ok(ScenarioTick {
                        inputs: bind_values(circuit.inputs(), &step.inputs, &format!("{at}.in"))?,
                        outputs: bind_values(
                            circuit.outputs(),
                            &step.outputs,
                            &format!("{at}.out"),
                        )?,
                        next: match &step.next {
                            Some(next) => bind_next(circuit, next, &format!("{at}.next"))?,
                            None => Vec::new(),
                        },
                    })
                })
                .collect::<Result<Vec<_>, Refusal>>()?;
            Ok(Scenario {
                name: scenario.name.clone(),
                ticks,
            })
        })
        .collect()
}

fn bind_next(
    circuit: &Circuit,
    given: &BTreeMap<Name, Literal>,
    at: &str,
) -> Result<Vec<ExpectedState>, Refusal> {
    if let Some(key) = given
        .keys()
        .find(|key| !circuit.stateful().any(|unit| unit.name == **key))
    {
        return Err(malformed(
            format!("{at}.{key}"),
            format!("`{key}` is no instance with state"),
        ));
    }
    circuit
        .stateful()
        .enumerate()
        .map(|(slot, unit)| {
            let literal = given.get(&unit.name).ok_or_else(|| {
                malformed(at, format!("the state of `{}` has no value", unit.name))
            })?;
            let ty = unit
                .state
                .as_ref()
                .map(|state| &state.ty)
                .unwrap_or(&Type::Text);
            let value = ty
                .read(literal)
                .map_err(|detail| malformed(format!("{at}.{}", unit.name), detail))?;
            Ok(ExpectedState {
                slot,
                port: format!("{}.state", unit.name),
                value,
            })
        })
        .collect()
}

pub(super) fn properties(
    circuit: &Circuit,
    properties: &[Property],
) -> Result<Vec<BoundProperty>, Refusal> {
    properties
        .iter()
        .enumerate()
        .map(|(index, property)| {
            let resolve = |reference: &str| resolve(circuit, reference);
            let invariant = property.invariant.bind(&resolve).map_err(|detail| {
                malformed(format!("composite.properties[{index}].invariant"), detail)
            })?;
            Ok(BoundProperty {
                name: property.name.clone(),
                invariant,
            })
        })
        .collect()
}

/// Resolves a reference of a composite predicate: an exposed port (`ack`), an instance's port
/// (`held.q`) or an instance's state at the start of the tick (`ctl.state`).
fn resolve(circuit: &Circuit, reference: &str) -> Option<(Probe, Type)> {
    let Some((instance, port)) = reference.split_once('.') else {
        if let Some(index) = circuit
            .inputs()
            .iter()
            .position(|port| port.name == reference)
        {
            let ty = circuit.inputs().get(index)?.ty.clone();
            return Some((Probe::Signal(index), ty));
        }
        let index = circuit
            .outputs()
            .iter()
            .position(|port| port.name == reference)?;
        let signal = *circuit.output_drivers().get(index)?;
        return Some((
            Probe::Signal(signal),
            circuit.outputs().get(index)?.ty.clone(),
        ));
    };
    let unit_index = circuit
        .instances()
        .iter()
        .position(|unit| unit.name == instance)?;
    let unit = circuit.instances().get(unit_index)?;
    if port == "state" {
        let state = unit.state.as_ref()?;
        return Some((Probe::State(circuit.slot(unit_index)?), state.ty.clone()));
    }
    if let Some(index) = unit
        .inputs
        .iter()
        .position(|candidate| candidate.name == port)
    {
        let signal = *circuit.unit_drivers(unit_index).get(index)?;
        return Some((Probe::Signal(signal), unit.inputs.get(index)?.ty.clone()));
    }
    let index = unit
        .outputs
        .iter()
        .position(|candidate| candidate.name == port)?;
    let signal = circuit.output_base(unit_index) + index;
    Some((Probe::Signal(signal), unit.outputs.get(index)?.ty.clone()))
}
