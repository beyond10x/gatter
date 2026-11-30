//! Binding a composite's scenarios and properties to its circuit: every value read against its
//! port's or state's type, every reference resolved; else `MalformedDocument` at the key.

use std::collections::BTreeMap;

use crate::check::Circuit;
use crate::document::{CompositeScenario, Port, Property, malformed};
use crate::name::Name;
use crate::path::Path;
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
                        answers: bind_answers(
                            circuit,
                            step.oracle.as_ref(),
                            &format!("{at}.oracle"),
                        )?,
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

/// Rule `oracle`: the answers of a tick at `at`, one per opaque instance of `circuit` in the
/// order of [`Circuit::oracles`], keyed by its path below the composite. There exactly when
/// the circuit has such an instance; a key that is no opaque instance, a missing instance or a
/// value that is neither an outcome name of its kind nor `absent` is `MalformedDocument`. An
/// answer is never defaulted.
pub(crate) fn bind_answers(
    circuit: &Circuit,
    given: Option<&BTreeMap<Path, Literal>>,
    at: &str,
) -> Result<Vec<Value>, Refusal> {
    let mut oracles = circuit.oracles().peekable();
    let Some(given) = given else {
        return match oracles.next() {
            Some(first) => Err(malformed(
                at,
                format!(
                    "the tick gives no answer for `{}`; an answer is never defaulted",
                    first.path
                ),
            )),
            None => Ok(Vec::new()),
        };
    };
    if oracles.peek().is_none() {
        return Err(malformed(
            at,
            "the composite has no instance of an opaque kind; its ticks give no `oracle`",
        ));
    }
    if let Some(key) = given
        .keys()
        .find(|key| !circuit.oracles().any(|unit| unit.path == **key))
    {
        return Err(malformed(
            format!("{at}.{key}"),
            format!("`{key}` is no instance of an opaque kind"),
        ));
    }
    oracles
        .map(|unit| {
            let literal = given.get(&unit.path).ok_or_else(|| {
                malformed(
                    at,
                    format!(
                        "the tick gives no answer for `{}`; an answer is never defaulted",
                        unit.path
                    ),
                )
            })?;
            unit.answer_type()
                .unwrap_or(Type::Text)
                .read(literal)
                .map_err(|_| {
                    malformed(
                        format!("{at}.{}", unit.path),
                        format!(
                            "`{literal}` is neither an outcome of `{}` nor `absent`",
                            unit.kind
                        ),
                    )
                })
        })
        .collect()
}

fn bind_next(
    circuit: &Circuit,
    given: &BTreeMap<Path, Literal>,
    at: &str,
) -> Result<Vec<ExpectedState>, Refusal> {
    if let Some(key) = given
        .keys()
        .find(|key| !circuit.stateful().any(|unit| unit.path == **key))
    {
        return Err(malformed(
            format!("{at}.{key}"),
            format!("`{key}` is no atom instance with state"),
        ));
    }
    circuit
        .stateful()
        .enumerate()
        .map(|(slot, unit)| {
            let literal = given.get(&unit.path).ok_or_else(|| {
                malformed(at, format!("the state of `{}` has no value", unit.path))
            })?;
            let ty = unit
                .state
                .as_ref()
                .map(|state| &state.ty)
                .unwrap_or(&Type::Text);
            let value = ty
                .read(literal)
                .map_err(|detail| malformed(format!("{at}.{}", unit.path), detail))?;
            Ok(ExpectedState {
                slot,
                port: format!("{}.state", unit.path),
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

impl Circuit {
    /// `predicate` bound to this circuit as a property's invariant is: each reference an
    /// exposed port, an instance's port at any depth or an atom instance's state at the start
    /// of the tick, each value read against its type; else why not, for people.
    pub fn bind_predicate(
        &self,
        predicate: &crate::predicate::Predicate,
    ) -> Result<BoundPredicate<Probe>, String> {
        let resolve = |reference: &str| resolve(self, reference);
        predicate.bind(&resolve)
    }

    /// The type of the place a property reference reads in this circuit, as rule `search`
    /// compares it between the base circuit and a kind point's value: an exposed port (`ack`),
    /// an instance's port (`held.q`, `t/e.rise`) or an atom instance's state (`t/c.state`);
    /// `None` when the reference names nothing here.
    pub fn reference_type(&self, reference: &str) -> Option<Type> {
        resolve(self, reference).map(|(_, ty)| ty)
    }
}

/// Resolves a reference of a composite predicate: an exposed port (`ack`), an instance's port
/// (`held.q`, `t/e.rise`) or an atom instance's state at the start of the tick (`ctl.state`,
/// `t/c.state`), the instance named by its path below the composite.
fn resolve(circuit: &Circuit, reference: &str) -> Option<(Probe, Type)> {
    let Some((path, port)) = reference.split_once('.') else {
        if let Some(index) = position(circuit.inputs(), reference) {
            let ty = circuit.inputs().get(index)?.ty.clone();
            return Some((Probe::Signal(index), ty));
        }
        let index = position(circuit.outputs(), reference)?;
        let signal = *circuit.output_signals.get(index)?;
        return Some((
            Probe::Signal(signal),
            circuit.outputs().get(index)?.ty.clone(),
        ));
    };
    let instance = circuit.instance(path)?;
    if port == "state" {
        let unit = instance.unit?;
        let state = circuit.units().get(unit)?.state.as_ref()?;
        return Some((Probe::State(circuit.slot(unit)?), state.ty.clone()));
    }
    if let Some(index) = position(&instance.inputs, port) {
        let signal = *instance.input_signals.get(index)?;
        return Some((
            Probe::Signal(signal),
            instance.inputs.get(index)?.ty.clone(),
        ));
    }
    let index = position(&instance.outputs, port)?;
    let signal = *instance.output_signals.get(index)?;
    Some((
        Probe::Signal(signal),
        instance.outputs.get(index)?.ty.clone(),
    ))
}

fn position(ports: &[Port], name: &str) -> Option<usize> {
    ports.iter().position(|port| port.name == name)
}
