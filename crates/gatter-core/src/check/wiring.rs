//! Connections: endpoints (`UnknownInstance`, `UnknownPort`), rule 3 (`UnmergedFanIn`,
//! `UndrivenInput`) and rule 1 (`TypeMismatch`).

use std::collections::BTreeMap;

use crate::document::{Composite, Connection, Port};
use crate::instance::Unit;
use crate::refusal::{Refusal, RefusalWord};
use crate::types::Type;

/// The driving end of a connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    /// An exposed input, by index.
    Input(usize),
    /// An instance output.
    Output { unit: usize, port: usize },
}

/// The driven end of a connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sink {
    /// An exposed output, by index.
    Output(usize),
    /// An instance input.
    Input { unit: usize, port: usize },
}

/// A connection with both ends resolved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Wire {
    pub(crate) from: Source,
    pub(crate) to: Sink,
}

/// The instances by name.
type Index<'a> = BTreeMap<&'a str, usize>;

/// Resolves every connection: first every instance an endpoint names, then every port.
pub(crate) fn resolve(composite: &Composite, units: &[Unit]) -> Result<Vec<Wire>, Refusal> {
    let name = composite.name.as_str();
    let index: Index<'_> = units
        .iter()
        .enumerate()
        .map(|(position, unit)| (unit.name.as_str(), position))
        .collect();
    for connection in &composite.connections {
        for endpoint in [&connection.from, &connection.to] {
            if let Some((instance, _)) = endpoint.split_once('.')
                && !index.contains_key(instance)
            {
                return Err(Refusal::new(
                    RefusalWord::UnknownInstance,
                    format!("{name}/{instance}"),
                    format!("the composite has no instance `{instance}`"),
                ));
            }
        }
    }
    composite
        .connections
        .iter()
        .map(|connection| wire(composite, units, &index, connection))
        .collect()
}

fn wire(
    composite: &Composite,
    units: &[Unit],
    index: &Index<'_>,
    connection: &Connection,
) -> Result<Wire, Refusal> {
    let port_of = |instance: &str, port: &str, side: fn(&Unit) -> &Vec<Port>| {
        let unit = *index.get(instance)?;
        let port = position(side(units.get(unit)?), port)?;
        Some((unit, port))
    };
    let from = match connection.from.split_once('.') {
        Some((instance, port)) => port_of(instance, port, |unit| &unit.outputs)
            .map(|(unit, port)| Source::Output { unit, port }),
        None => position(&composite.inputs, &connection.from).map(Source::Input),
    }
    .ok_or_else(|| {
        unknown_port(
            composite,
            &connection.from,
            "no exposed input and no instance output",
        )
    })?;
    let to = match connection.to.split_once('.') {
        Some((instance, port)) => port_of(instance, port, |unit| &unit.inputs)
            .map(|(unit, port)| Sink::Input { unit, port }),
        None => position(&composite.outputs, &connection.to).map(Sink::Output),
    }
    .ok_or_else(|| {
        unknown_port(
            composite,
            &connection.to,
            "no exposed output and no instance input",
        )
    })?;
    Ok(Wire { from, to })
}

fn position(ports: &[Port], name: &str) -> Option<usize> {
    ports.iter().position(|port| port.name == name)
}

fn unknown_port(composite: &Composite, endpoint: &str, what: &str) -> Refusal {
    let at = match endpoint.split_once('.') {
        Some(_) => format!("{}/{endpoint}", composite.name),
        None => format!("{}.{endpoint}", composite.name),
    };
    Refusal::new(
        RefusalWord::UnknownPort,
        at,
        format!("`{endpoint}` is {what}"),
    )
}

/// The instance path of a sink: `<composite>/<instance>.<port>` or `<composite>.<port>`.
pub(crate) fn sink_path(composite: &Composite, units: &[Unit], sink: Sink) -> String {
    match sink {
        Sink::Output(index) => format!(
            "{}.{}",
            composite.name,
            port_name(&composite.outputs, index)
        ),
        Sink::Input { unit, port } => {
            let unit = units.get(unit);
            let instance = unit.map(|unit| unit.name.as_str()).unwrap_or_default();
            let port = unit
                .map(|unit| port_name(&unit.inputs, port))
                .unwrap_or_default();
            format!("{}/{instance}.{port}", composite.name)
        }
    }
}

fn port_name(ports: &[Port], index: usize) -> &str {
    ports
        .get(index)
        .map(|port| port.name.as_str())
        .unwrap_or_default()
}

/// Every sink in the order of rule `check-order`: instances in declaration order with their
/// inputs in port order, then the exposed outputs.
pub(crate) fn sinks(composite: &Composite, units: &[Unit]) -> Vec<Sink> {
    let inputs = units.iter().enumerate().flat_map(|(unit, instance)| {
        (0..instance.inputs.len()).map(move |port| Sink::Input { unit, port })
    });
    inputs
        .chain((0..composite.outputs.len()).map(Sink::Output))
        .collect()
}

/// Rule 3: the one wire that drives each sink, in the order of `sinks`.
pub(crate) fn drivers(
    composite: &Composite,
    units: &[Unit],
    wires: &[Wire],
) -> Result<Vec<Source>, Refusal> {
    let sinks = sinks(composite, units);
    let mut input_base = Vec::with_capacity(units.len());
    let mut next = 0;
    for unit in units {
        input_base.push(next);
        next += unit.inputs.len();
    }
    let slot = |sink: Sink| match sink {
        Sink::Input { unit, port } => input_base.get(unit).map(|base| base + port),
        Sink::Output(index) => Some(next + index),
    };
    let mut driving: Vec<(usize, Option<Source>)> = vec![(0, None); sinks.len()];
    for wire in wires {
        if let Some(entry) = slot(wire.to).and_then(|slot| driving.get_mut(slot)) {
            entry.0 += 1;
            entry.1.get_or_insert(wire.from);
        }
    }
    let first = |count: fn(usize) -> bool| {
        sinks
            .iter()
            .zip(&driving)
            .find(|(_, (drivers, _))| count(*drivers))
            .map(|(sink, _)| sink_path(composite, units, *sink))
    };
    if let Some(at) = first(|drivers| drivers > 1) {
        return Err(Refusal::new(
            RefusalWord::UnmergedFanIn,
            at,
            "two or more connections drive this input; fan-in needs a merge atom",
        ));
    }
    if let Some(at) = first(|drivers| drivers == 0) {
        return Err(Refusal::new(
            RefusalWord::UndrivenInput,
            at,
            "no connection drives this input",
        ));
    }
    Ok(driving
        .into_iter()
        .filter_map(|(_, source)| source)
        .collect())
}

/// Rule 1 over every connection in declaration order.
pub(crate) fn types(composite: &Composite, units: &[Unit], wires: &[Wire]) -> Result<(), Refusal> {
    for wire in wires {
        let from = source_type(composite, units, wire.from);
        let to = sink_type(composite, units, wire.to);
        if let (Some(from), Some(to)) = (from, to)
            && !from.is_subtype_of(to)
        {
            return Err(Refusal::new(
                RefusalWord::TypeMismatch,
                sink_path(composite, units, wire.to),
                format!("{from} is not a subtype of {to}"),
            ));
        }
    }
    Ok(())
}

pub(crate) fn source_type<'a>(
    composite: &'a Composite,
    units: &'a [Unit],
    source: Source,
) -> Option<&'a Type> {
    match source {
        Source::Input(index) => composite.inputs.get(index).map(|port| &port.ty),
        Source::Output { unit, port } => units.get(unit)?.outputs.get(port).map(|port| &port.ty),
    }
}

fn sink_type<'a>(composite: &'a Composite, units: &'a [Unit], sink: Sink) -> Option<&'a Type> {
    match sink {
        Sink::Output(index) => composite.outputs.get(index).map(|port| &port.ty),
        Sink::Input { unit, port } => units.get(unit)?.inputs.get(port).map(|port| &port.ty),
    }
}
