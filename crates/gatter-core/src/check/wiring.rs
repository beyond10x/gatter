//! Connections: endpoints (`UnknownInstance`, `UnknownPort`), rule 3 (`UnmergedFanIn`,
//! `UndrivenInput`) and rule 1 (`TypeMismatch`).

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

/// Resolves every connection: first every instance an endpoint names, then every port.
pub(crate) fn resolve(composite: &Composite, units: &[Unit]) -> Result<Vec<Wire>, Refusal> {
    let name = composite.name.as_str();
    for connection in &composite.connections {
        for endpoint in [&connection.from, &connection.to] {
            if let Some((instance, _)) = endpoint.split_once('.')
                && !units.iter().any(|unit| unit.name == instance)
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
        .map(|connection| wire(composite, units, connection))
        .collect()
}

fn wire(composite: &Composite, units: &[Unit], connection: &Connection) -> Result<Wire, Refusal> {
    let from = match connection.from.split_once('.') {
        Some((instance, port)) => instance_port(units, instance, port, |unit| &unit.outputs)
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
        Some((instance, port)) => instance_port(units, instance, port, |unit| &unit.inputs)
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

fn instance_port(
    units: &[Unit],
    instance: &str,
    port: &str,
    side: impl Fn(&Unit) -> &Vec<Port>,
) -> Option<(usize, usize)> {
    let unit = units.iter().position(|unit| unit.name == instance)?;
    let index = units
        .get(unit)
        .and_then(|unit| position(side(unit), port))?;
    Some((unit, index))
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
    let driving = |sink: Sink| wires.iter().filter(move |wire| wire.to == sink);
    if let Some(sink) = sinks.iter().find(|sink| driving(**sink).count() > 1) {
        return Err(Refusal::new(
            RefusalWord::UnmergedFanIn,
            sink_path(composite, units, *sink),
            "two or more connections drive this input; fan-in needs a merge atom",
        ));
    }
    sinks
        .iter()
        .map(|sink| {
            driving(*sink).next().map(|wire| wire.from).ok_or_else(|| {
                Refusal::new(
                    RefusalWord::UndrivenInput,
                    sink_path(composite, units, *sink),
                    "no connection drives this input",
                )
            })
        })
        .collect()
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
