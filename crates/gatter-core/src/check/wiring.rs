//! Connections of one composite: endpoints (`UnknownInstance`, `UnknownPort`), rule 3
//! (`UnmergedFanIn`, `UndrivenInput`) and rule 1 (`TypeMismatch`). Every refusal names its
//! place below `path`, the full path of the composite (rule `nest`).

use std::collections::BTreeMap;

use crate::check::Member;
use crate::document::{Composite, Connection, Port};
use crate::refusal::{Refusal, RefusalWord};
use crate::types::Type;

/// The driving end of a connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    /// An exposed input, by index.
    Input(usize),
    /// A member's output.
    Output { member: usize, port: usize },
}

/// The driven end of a connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sink {
    /// An exposed output, by index.
    Output(usize),
    /// A member's input.
    Input { member: usize, port: usize },
}

/// A connection with both ends resolved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Wire {
    pub(crate) from: Source,
    pub(crate) to: Sink,
}

/// The members by name.
type Index<'a> = BTreeMap<&'a str, usize>;

/// Resolves every connection: first every instance an endpoint names, then every port.
pub(crate) fn resolve(
    composite: &Composite,
    members: &[Member],
    path: &str,
) -> Result<Vec<Wire>, Refusal> {
    let index: Index<'_> = members
        .iter()
        .enumerate()
        .map(|(position, member)| (member.name.as_str(), position))
        .collect();
    for connection in &composite.connections {
        for endpoint in [&connection.from, &connection.to] {
            if let Some((instance, _)) = endpoint.split_once('.')
                && !index.contains_key(instance)
            {
                return Err(Refusal::new(
                    RefusalWord::UnknownInstance,
                    format!("{path}/{instance}"),
                    format!("the composite has no instance `{instance}`"),
                ));
            }
        }
    }
    composite
        .connections
        .iter()
        .map(|connection| wire(composite, members, &index, connection, path))
        .collect()
}

fn wire(
    composite: &Composite,
    members: &[Member],
    index: &Index<'_>,
    connection: &Connection,
    path: &str,
) -> Result<Wire, Refusal> {
    let port_of = |instance: &str, port: &str, side: fn(&Member) -> &Vec<Port>| {
        let member = *index.get(instance)?;
        let port = position(side(members.get(member)?), port)?;
        Some((member, port))
    };
    let from = match connection.from.split_once('.') {
        Some((instance, port)) => port_of(instance, port, |member| &member.outputs)
            .map(|(member, port)| Source::Output { member, port }),
        None => position(&composite.inputs, &connection.from).map(Source::Input),
    }
    .ok_or_else(|| {
        unknown_port(
            path,
            &connection.from,
            "no exposed input and no instance output",
        )
    })?;
    let to = match connection.to.split_once('.') {
        Some((instance, port)) => port_of(instance, port, |member| &member.inputs)
            .map(|(member, port)| Sink::Input { member, port }),
        None => position(&composite.outputs, &connection.to).map(Sink::Output),
    }
    .ok_or_else(|| {
        unknown_port(
            path,
            &connection.to,
            "no exposed output and no instance input",
        )
    })?;
    Ok(Wire { from, to })
}

fn position(ports: &[Port], name: &str) -> Option<usize> {
    ports.iter().position(|port| port.name == name)
}

fn unknown_port(path: &str, endpoint: &str, what: &str) -> Refusal {
    let at = match endpoint.split_once('.') {
        Some(_) => format!("{path}/{endpoint}"),
        None => format!("{path}.{endpoint}"),
    };
    Refusal::new(
        RefusalWord::UnknownPort,
        at,
        format!("`{endpoint}` is {what}"),
    )
}

/// The instance path of a sink: `<path>/<instance>.<port>` or `<path>.<port>`.
pub(crate) fn sink_path(
    composite: &Composite,
    members: &[Member],
    sink: Sink,
    path: &str,
) -> String {
    match sink {
        Sink::Output(index) => format!("{path}.{}", port_name(&composite.outputs, index)),
        Sink::Input { member, port } => {
            let member = members.get(member);
            let instance = member
                .map(|member| member.name.as_str())
                .unwrap_or_default();
            let port = member
                .map(|member| port_name(&member.inputs, port))
                .unwrap_or_default();
            format!("{path}/{instance}.{port}")
        }
    }
}

fn port_name(ports: &[Port], index: usize) -> &str {
    ports
        .get(index)
        .map(|port| port.name.as_str())
        .unwrap_or_default()
}

/// Rule 3: each member input and exposed output driven by exactly one wire, checked in the
/// order of rule `check-order`: members in declaration order with their inputs in port order,
/// then the exposed outputs.
pub(crate) fn drivers(
    composite: &Composite,
    members: &[Member],
    wires: &[Wire],
    path: &str,
) -> Result<(), Refusal> {
    let mut input_base = Vec::with_capacity(members.len());
    let mut sinks = Vec::new();
    for (member, instance) in members.iter().enumerate() {
        input_base.push(sinks.len());
        sinks.extend((0..instance.inputs.len()).map(|port| Sink::Input { member, port }));
    }
    let outputs_base = sinks.len();
    sinks.extend((0..composite.outputs.len()).map(Sink::Output));
    let slot = |sink: Sink| match sink {
        Sink::Input { member, port } => input_base.get(member).map(|base| base + port),
        Sink::Output(index) => Some(outputs_base + index),
    };
    let mut driving = vec![0_usize; sinks.len()];
    for wire in wires {
        if let Some(count) = slot(wire.to).and_then(|slot| driving.get_mut(slot)) {
            *count += 1;
        }
    }
    let first = |count: fn(usize) -> bool| {
        sinks
            .iter()
            .zip(&driving)
            .find(|(_, drivers)| count(**drivers))
            .map(|(sink, _)| sink_path(composite, members, *sink, path))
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
    Ok(())
}

/// Rule 1 over every connection in declaration order.
pub(crate) fn types(
    composite: &Composite,
    members: &[Member],
    wires: &[Wire],
    path: &str,
) -> Result<(), Refusal> {
    for wire in wires {
        let from = source_type(composite, members, wire.from);
        let to = sink_type(composite, members, wire.to);
        if let (Some(from), Some(to)) = (from, to)
            && !from.is_subtype_of(to)
        {
            return Err(Refusal::new(
                RefusalWord::TypeMismatch,
                sink_path(composite, members, wire.to, path),
                format!("{from} is not a subtype of {to}"),
            ));
        }
    }
    Ok(())
}

/// The type of a connection's driving end.
pub(crate) fn source_type<'a>(
    composite: &'a Composite,
    members: &'a [Member],
    source: Source,
) -> Option<&'a Type> {
    match source {
        Source::Input(index) => composite.inputs.get(index).map(|port| &port.ty),
        Source::Output { member, port } => {
            members.get(member)?.outputs.get(port).map(|port| &port.ty)
        }
    }
}

/// The type of a connection's driven end.
pub(crate) fn sink_type<'a>(
    composite: &'a Composite,
    members: &'a [Member],
    sink: Sink,
) -> Option<&'a Type> {
    match sink {
        Sink::Output(index) => composite.outputs.get(index).map(|port| &port.ty),
        Sink::Input { member, port } => members.get(member)?.inputs.get(port).map(|port| &port.ty),
    }
}
