//! An admitted composite, flattened: every atom instance at every depth with its path, and
//! a signal for every port at every depth, in the order of rule `nest`; a port that a connection
//! drives unchanged reads its driver's signal.

use std::collections::{BTreeMap, BTreeSet};

use crate::check::bind::BoundProperty;
use crate::document::{Obligation, Port};
use crate::instance::{Fsm, Unit};
use crate::name::Name;
use crate::path::Path;
use crate::scenario::Scenario;
use crate::state::State;
use crate::types::Type;

/// An instance at its path: an atom, or an instance of a nested composite.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedInstance {
    /// Its path below the composite `check` admitted (`t`, `t/e`, `t/e/last`).
    pub path: Path,
    /// Its kind: an atom's name, or a nested composite's.
    pub kind: Name,
    /// Its input ports, in port order.
    pub inputs: Vec<Port>,
    /// Its output ports, in port order.
    pub outputs: Vec<Port>,
    /// For an atom, its index among [`Circuit::units`].
    pub unit: Option<usize>,
    pub(crate) input_signals: Vec<usize>,
    pub(crate) output_signals: Vec<usize>,
}

/// A connection of the flattened circuit: the value of signal `from` read as a value of the
/// type of signal `to`, `reshape` that type when a record changes on the way (rule `rule-1`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FlatWire {
    pub(crate) from: usize,
    pub(crate) to: usize,
    pub(crate) reshape: Option<Type>,
}

/// One step of a tick, in an order where every driver comes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Op {
    /// Carry a wire's value.
    Wire(usize),
    /// Evaluate an atom of latency 0.
    Unit(usize),
}

/// A composite that `check` admitted: every instance at every depth resolved, every input
/// driven once, every connection typed, no combinational loop; with its scenarios and
/// properties bound.
#[derive(Clone, Debug, PartialEq)]
pub struct Circuit {
    pub(crate) name: Name,
    pub(crate) inputs: Vec<Port>,
    pub(crate) outputs: Vec<Port>,
    pub(crate) output_signals: Vec<usize>,
    pub(crate) instances: Vec<PlacedInstance>,
    pub(crate) paths: BTreeMap<Path, usize>,
    pub(crate) units: Vec<Unit>,
    pub(crate) unit_inputs: Vec<Vec<usize>>,
    pub(crate) unit_outputs: Vec<Vec<usize>>,
    pub(crate) slots: Vec<Option<usize>>,
    /// Per unit, the index of its answer among the answers of a tick; `None` for a unit that
    /// is not opaque.
    pub(crate) answers: Vec<Option<usize>>,
    pub(crate) wires: Vec<FlatWire>,
    pub(crate) schedule: Vec<Op>,
    pub(crate) signal_count: usize,
    pub(crate) obligations: Vec<Obligation>,
    pub(crate) scenarios: Vec<Scenario>,
    pub(crate) properties: Vec<BoundProperty>,
}

impl Circuit {
    /// The composite's name, the first segment of every instance path.
    pub fn name(&self) -> &Name {
        &self.name
    }

    /// The exposed inputs, in declared order; `step` takes one value per input in this order.
    pub fn inputs(&self) -> &[Port] {
        &self.inputs
    }

    /// The exposed outputs, in declared order; `step` gives one value per output in this order.
    pub fn outputs(&self) -> &[Port] {
        &self.outputs
    }

    /// Every instance at every depth, atoms and nested composites, in the order of rule
    /// `nest`: a composite's instances in declaration order, each instance of a composite
    /// followed at once by the instances inside it.
    pub fn instances(&self) -> &[PlacedInstance] {
        &self.instances
    }

    /// The instance at `path` below the composite.
    pub fn instance(&self, path: &str) -> Option<&PlacedInstance> {
        self.instances.get(*self.paths.get(path)?)
    }

    /// The atom instances at every depth, in the order of rule `nest`.
    pub fn units(&self) -> &[Unit] {
        &self.units
    }

    /// The fsm transitions the circuit holds: those of every distinct table its units evaluate
    /// (an `fsm`'s own, or the one a behaviour-tree atom compiles to), each table counted once
    /// however many units share it.
    pub fn held_transitions(&self) -> usize {
        let mut seen: BTreeSet<*const Fsm> = BTreeSet::new();
        self.units
            .iter()
            .filter_map(Unit::fsm)
            .filter(|fsm| seen.insert(*fsm as *const Fsm))
            .map(|fsm| fsm.transitions().len())
            .sum()
    }

    /// The atom instances with state, in the order of rule `nest`: the order of a [`State`]'s
    /// values.
    pub fn stateful(&self) -> impl Iterator<Item = &Unit> {
        self.units.iter().filter(|unit| unit.state.is_some())
    }

    /// The instances of an opaque kind at every depth, in the order of rule `nest`: the order
    /// of the answers [`crate::step`] takes after the exposed inputs (rule `oracle`).
    pub fn oracles(&self) -> impl Iterator<Item = &Unit> {
        self.units.iter().filter(|unit| unit.outcomes().is_some())
    }

    /// The state at tick 0.
    pub fn initial_state(&self) -> State {
        State::new(
            self.stateful()
                .filter_map(|unit| unit.state.as_ref().map(|state| state.initial.clone()))
                .collect(),
        )
    }

    /// The inputs admitted with an obligation (rule 2), in the order of rule `nest`.
    pub fn obligations(&self) -> &[Obligation] {
        &self.obligations
    }

    /// The composite's scenarios, bound to this circuit, in declared order.
    pub fn scenarios(&self) -> &[Scenario] {
        &self.scenarios
    }

    /// The composite's properties, bound to this circuit, in declared order.
    pub fn properties(&self) -> &[BoundProperty] {
        &self.properties
    }

    pub(crate) fn with_scenarios(self, scenarios: Vec<Scenario>) -> Self {
        Self { scenarios, ..self }
    }

    pub(crate) fn with_bindings(
        self,
        scenarios: Vec<Scenario>,
        properties: Vec<BoundProperty>,
    ) -> Self {
        Self {
            scenarios,
            properties,
            ..self
        }
    }

    /// The index of the answer of the unit at `unit`; `None` for a unit that is not opaque.
    pub(crate) fn answer(&self, unit: usize) -> Option<usize> {
        self.answers.get(unit).copied().flatten()
    }

    /// The state slot of the unit at `unit`; `None` for a unit without state.
    pub(crate) fn slot(&self, unit: usize) -> Option<usize> {
        self.slots.get(unit).copied().flatten()
    }

    /// The instances of `learned` at every depth, in the order of rule `nest`.
    pub fn learned(&self) -> impl Iterator<Item = &Unit> {
        self.units.iter().filter(|unit| unit.learned().is_some())
    }

    /// The signal the `train.target` of the learned unit at `unit` names (rule `learned`),
    /// relative to the composite that holds the unit: an exposed input of it, or
    /// `<instance path>.<port>` for an output of an instance below it. `None` for a unit that
    /// is not learned.
    pub(crate) fn target_signal(&self, unit: usize) -> Option<usize> {
        let unit = self.units.get(unit)?;
        let target = unit.learned()?.training.target.as_str();
        let holder = unit
            .path
            .as_str()
            .rsplit_once('/')
            .map(|(holder, _)| holder);
        match (target.rsplit_once('.'), holder) {
            (None, None) => self.inputs.iter().position(|port| port.name == *target),
            (None, Some(holder)) => {
                let placed = self.instance(holder)?;
                let port = placed.inputs.iter().position(|port| port.name == *target)?;
                placed.input_signals.get(port).copied()
            }
            (Some((instance, port)), holder) => {
                let path = match holder {
                    Some(holder) => format!("{holder}/{instance}"),
                    None => instance.to_owned(),
                };
                let placed = self.instance(&path)?;
                let port = placed
                    .outputs
                    .iter()
                    .position(|output| output.name == *port)?;
                placed.output_signals.get(port).copied()
            }
        }
    }
}
