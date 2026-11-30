//! `check`: a composite admitted as a [`Circuit`], or the first refusal in the order of rule
//! `check-order` (`spec/meta/semantics.yaml`).

mod bind;
mod graph;
mod wiring;

use crate::catalog::{Catalog, Kind};
use crate::document::{Composite, Obligation, Port};
use crate::instance::{self, Unit};
use crate::name::Name;
use crate::refusal::{Refusal, RefusalWord};
use crate::scenario::Scenario;
use crate::state::State;

pub(crate) use bind::bind_values;
pub use bind::{BoundProperty, Probe};
use wiring::{Sink, Source};

/// A composite that `check` admitted: its instances resolved, every input driven once, every
/// connection typed, no combinational loop; with its scenarios and properties bound.
#[derive(Clone, Debug, PartialEq)]
pub struct Circuit {
    name: Name,
    inputs: Vec<Port>,
    outputs: Vec<Port>,
    units: Vec<Unit>,
    output_base: Vec<usize>,
    unit_drivers: Vec<Vec<usize>>,
    output_drivers: Vec<usize>,
    signal_count: usize,
    order: Vec<usize>,
    slots: Vec<Option<usize>>,
    obligations: Vec<Obligation>,
    scenarios: Vec<Scenario>,
    properties: Vec<BoundProperty>,
}

/// Checks `composite` against the five atoms of the slice.
pub fn check(composite: &Composite) -> Result<Circuit, Refusal> {
    check_with(&Catalog::atoms(), composite)
}

/// Checks `composite` against the kinds of `catalog`. Gives the first refusal in the order
/// `UnknownKind`, `InvalidParameter`, `UnknownInstance`, `UnknownPort`, `UnmergedFanIn`,
/// `UndrivenInput`, `TypeMismatch`, `CombinationalLoop`; then binds the scenarios and
/// properties, refusing a value or reference that does not fit as `MalformedDocument`.
pub fn check_with(catalog: &Catalog, composite: &Composite) -> Result<Circuit, Refusal> {
    let circuit = structure(catalog, composite)?;
    let scenarios = bind::scenarios(&circuit, &composite.scenarios)?;
    let properties = bind::properties(&circuit, &composite.properties)?;
    Ok(Circuit {
        scenarios,
        properties,
        ..circuit
    })
}

/// Everything `check` decides but the scenarios and properties.
pub(crate) fn structure(catalog: &Catalog, composite: &Composite) -> Result<Circuit, Refusal> {
    let name = &composite.name;
    let kinds = composite
        .instances
        .iter()
        .map(|instance| {
            catalog.get(instance.kind.as_str()).ok_or_else(|| {
                Refusal::new(
                    RefusalWord::UnknownKind,
                    format!("{name}/{}", instance.name),
                    format!("no kind is named `{}`", instance.kind),
                )
            })
        })
        .collect::<Result<Vec<&Kind>, Refusal>>()?;
    let units = composite
        .instances
        .iter()
        .zip(kinds)
        .map(|(instance, kind)| {
            instance::resolve(&instance.name, kind, &instance.params).map_err(|detail| {
                Refusal::new(
                    RefusalWord::InvalidParameter,
                    format!("{name}/{}", instance.name),
                    detail,
                )
            })
        })
        .collect::<Result<Vec<Unit>, Refusal>>()?;
    let wires = wiring::resolve(composite, &units)?;
    let drivers = wiring::drivers(composite, &units, &wires)?;
    wiring::types(composite, &units, &wires)?;
    graph::find_loop(composite, &units, &wires)?;
    let order = graph::evaluation_order(&units, &wires);
    let obligations = obligations(composite, &units, &wires);
    Ok(assemble(composite, units, &drivers, order, obligations))
}

fn obligations(composite: &Composite, units: &[Unit], wires: &[wiring::Wire]) -> Vec<Obligation> {
    wires
        .iter()
        .filter(|wire| match wire.to {
            Sink::Input { unit, port } => units
                .get(unit)
                .and_then(|unit| unit.assumed.get(port))
                .copied()
                .unwrap_or(false),
            Sink::Output(_) => false,
        })
        .map(|wire| Obligation {
            at: wiring::sink_path(composite, units, wire.to),
        })
        .collect()
}

fn assemble(
    composite: &Composite,
    units: Vec<Unit>,
    drivers: &[Source],
    order: Vec<usize>,
    obligations: Vec<Obligation>,
) -> Circuit {
    let mut output_base = Vec::with_capacity(units.len());
    let mut next = composite.inputs.len();
    for unit in &units {
        output_base.push(next);
        next += unit.outputs.len();
    }
    let signal = |source: &Source| match *source {
        Source::Input(index) => index,
        Source::Output { unit, port } => output_base.get(unit).map_or(0, |base| base + port),
    };
    let mut sources = drivers.iter();
    let unit_drivers: Vec<Vec<usize>> = units
        .iter()
        .map(|unit| {
            sources
                .by_ref()
                .take(unit.inputs.len())
                .map(signal)
                .collect()
        })
        .collect();
    let output_drivers: Vec<usize> = sources.map(signal).collect();
    let mut slot = 0;
    let slots = units
        .iter()
        .map(|unit| {
            unit.state.as_ref().map(|_| {
                slot += 1;
                slot - 1
            })
        })
        .collect();
    Circuit {
        name: composite.name.clone(),
        inputs: composite.inputs.clone(),
        outputs: composite.outputs.clone(),
        units,
        output_base,
        unit_drivers,
        output_drivers,
        signal_count: next,
        order,
        slots,
        obligations,
        scenarios: Vec::new(),
        properties: Vec::new(),
    }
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

    /// The instances, in declaration order.
    pub fn instances(&self) -> &[Unit] {
        &self.units
    }

    /// The instances with state, in declaration order: the order of a [`State`]'s values.
    pub fn stateful(&self) -> impl Iterator<Item = &Unit> {
        self.units.iter().filter(|unit| unit.state.is_some())
    }

    /// The state at tick 0.
    pub fn initial_state(&self) -> State {
        State::new(
            self.stateful()
                .filter_map(|unit| unit.state.as_ref().map(|state| state.initial.clone()))
                .collect(),
        )
    }

    /// The connections admitted with an obligation (rule 2), in connection order.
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

    pub(crate) fn signal_count(&self) -> usize {
        self.signal_count
    }

    pub(crate) fn order(&self) -> &[usize] {
        &self.order
    }

    pub(crate) fn output_base(&self, unit: usize) -> usize {
        self.output_base.get(unit).copied().unwrap_or(0)
    }

    pub(crate) fn unit_drivers(&self, unit: usize) -> &[usize] {
        self.unit_drivers.get(unit).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn output_drivers(&self) -> &[usize] {
        &self.output_drivers
    }

    pub(crate) fn slot(&self, unit: usize) -> Option<usize> {
        self.slots.get(unit).copied().flatten()
    }
}
