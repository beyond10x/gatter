//! The circuit view of an example: the top composite's instances laid out in layers, its wires,
//! and every scenario played tick by tick through the kernel's own `evaluate`, with the value on
//! every port and the state of every instance with state.

use std::collections::BTreeMap;

use gatter_core::{BoundPredicate, Port};
use gatter_core::{
    Circuit, CompositeDocument, Literal, Predicate, Probe, State, Value, check_document, evaluate,
};
use serde::Serialize;

/// The data file `circuit.json`.
#[derive(Serialize)]
pub struct CircuitData {
    format: &'static str,
    source: String,
    composite: String,
    summary: String,
    /// The number of layers: the exposed inputs are layer 0, the exposed outputs the last.
    layers: usize,
    inputs: Vec<PortData>,
    outputs: Vec<PortData>,
    instances: Vec<InstanceData>,
    wires: Vec<WireData>,
    /// Every instance with state at every depth, by its path below the composite.
    stateful: Vec<StatefulData>,
    scenarios: Vec<ScenarioData>,
}

#[derive(Serialize)]
struct PortData {
    name: String,
    #[serde(rename = "type")]
    ty: String,
}

#[derive(Serialize)]
struct InstanceData {
    name: String,
    kind: String,
    /// `atom`, `composite` or `oracle`.
    role: &'static str,
    /// For an atom, its latency in ticks.
    #[serde(skip_serializing_if = "Option::is_none")]
    latency: Option<u32>,
    layer: usize,
    /// The place in its layer, from 0, in declaration order.
    row: usize,
    inputs: Vec<PortData>,
    outputs: Vec<PortData>,
}

#[derive(Serialize)]
struct WireData {
    from: String,
    to: String,
}

#[derive(Serialize)]
struct StatefulData {
    path: String,
    kind: String,
    #[serde(rename = "type")]
    ty: String,
}

#[derive(Serialize)]
struct ScenarioData {
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    summary: Option<String>,
    ticks: Vec<TickData>,
}

#[derive(Serialize)]
struct TickData {
    /// The value at this tick of every exposed port (by name) and every port of a top instance
    /// (`<instance>.<port>`).
    values: BTreeMap<String, String>,
    /// The answer of every opaque instance at this tick, by its path.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    answers: BTreeMap<String, String>,
    /// The state at the start of the tick, by path.
    state: BTreeMap<String, String>,
    /// The state after the tick, by path.
    next: BTreeMap<String, String>,
}

/// The circuit data of the example at `file`, or `None` when its composite has no scenario.
pub fn circuit_data(
    file: &str,
    document: &CompositeDocument,
) -> Result<Option<CircuitData>, String> {
    let top = &document.composite;
    if top.scenarios.is_empty() {
        return Ok(None);
    }
    let circuit = check_document(document)
        .map_err(|refusal| format!("{file}: check refuses it: {refusal}"))?;
    let names: Vec<String> = top
        .instances
        .iter()
        .map(|instance| instance.name.as_str().to_owned())
        .collect();
    let index = |reference: &str| -> Option<usize> {
        let (instance, _) = reference.split_once('.')?;
        names.iter().position(|name| name == instance)
    };
    let edges: Vec<(usize, usize)> = top
        .connections
        .iter()
        .filter_map(|connection| Some((index(&connection.from)?, index(&connection.to)?)))
        .filter(|(from, to)| from != to)
        .collect();
    let mut instances = Vec::with_capacity(names.len());
    let mut breaks = Vec::with_capacity(names.len());
    for instance in &top.instances {
        let name = instance.name.as_str();
        let placed = circuit
            .instance(name)
            .ok_or_else(|| format!("{file}: the circuit has no instance `{name}`"))?;
        let unit = placed.unit.and_then(|unit| circuit.units().get(unit));
        let role = match unit {
            Some(unit) if unit.outcomes().is_some() => "oracle",
            Some(_) => "atom",
            None => "composite",
        };
        breaks.push(unit.is_some_and(|unit| unit.latency > 0));
        instances.push(InstanceData {
            name: name.to_owned(),
            kind: instance.kind.as_str().to_owned(),
            role,
            latency: unit.map(|unit| unit.latency),
            layer: 0,
            row: 0,
            inputs: ports(&placed.inputs),
            outputs: ports(&placed.outputs),
        });
    }
    let layers = layers(names.len(), &edges, &breaks);
    let mut rows: BTreeMap<usize, usize> = BTreeMap::new();
    for (instance, layer) in instances.iter_mut().zip(&layers) {
        instance.layer = *layer;
        let row = rows.entry(*layer).or_insert(0);
        instance.row = *row;
        *row += 1;
    }
    let last = layers.iter().copied().max().unwrap_or(0) + 1;
    let references = references(&circuit, &instances);
    let probes = references
        .iter()
        .map(|reference| Ok((reference.clone(), probe(&circuit, reference)?)))
        .collect::<Result<Vec<(String, usize)>, String>>()
        .map_err(|error: String| format!("{file}: {error}"))?;
    let stateful: Vec<StatefulData> = circuit
        .stateful()
        .map(|unit| StatefulData {
            path: unit.path.as_str().to_owned(),
            kind: unit.kind.as_str().to_owned(),
            ty: unit
                .state
                .as_ref()
                .map(|state| state.ty.to_string())
                .unwrap_or_default(),
        })
        .collect();
    let oracles: Vec<String> = circuit
        .oracles()
        .map(|unit| unit.path.as_str().to_owned())
        .collect();
    let mut scenarios = Vec::with_capacity(circuit.scenarios().len());
    for (scenario, written) in circuit.scenarios().iter().zip(&top.scenarios) {
        let mut state = circuit.initial_state();
        let mut ticks = Vec::with_capacity(scenario.ticks.len());
        for (number, tick) in scenario.ticks.iter().enumerate() {
            let given: Vec<Value> = tick.inputs.iter().chain(&tick.answers).cloned().collect();
            let evaluation = evaluate(&circuit, &state, &given);
            if let Some(fault) = evaluation.fault() {
                return Err(format!(
                    "{file}: scenario `{}` tick {number}: {fault}",
                    scenario.name
                ));
            }
            let values = probes
                .iter()
                .map(|(reference, signal)| {
                    (reference.clone(), evaluation.signal(*signal).to_string())
                })
                .collect();
            let answers = oracles
                .iter()
                .cloned()
                .zip(tick.answers.iter().map(Value::to_string))
                .collect();
            let next = evaluation.next_state().clone();
            ticks.push(TickData {
                values,
                answers,
                state: named(&stateful, &state),
                next: named(&stateful, &next),
            });
            state = next;
        }
        scenarios.push(ScenarioData {
            name: scenario.name.as_str().to_owned(),
            summary: written.summary.clone(),
            ticks,
        });
    }
    Ok(Some(CircuitData {
        format: "gatter-docs-circuit/1",
        source: file.to_owned(),
        composite: top.name.as_str().to_owned(),
        summary: top.summary.clone(),
        layers: last + 1,
        inputs: ports(circuit.inputs()),
        outputs: ports(circuit.outputs()),
        instances,
        wires: top
            .connections
            .iter()
            .map(|connection| WireData {
                from: connection.from.clone(),
                to: connection.to.clone(),
            })
            .collect(),
        stateful,
        scenarios,
    }))
}

fn ports(ports: &[Port]) -> Vec<PortData> {
    ports
        .iter()
        .map(|port| PortData {
            name: port.name.as_str().to_owned(),
            ty: port.ty.to_string(),
        })
        .collect()
}

fn named(stateful: &[StatefulData], state: &State) -> BTreeMap<String, String> {
    stateful
        .iter()
        .zip(state.values())
        .map(|(unit, value)| (unit.path.clone(), value.to_string()))
        .collect()
}

/// Every port the view shows: the exposed inputs and outputs by name, then every port of every
/// top instance as `<instance>.<port>`.
fn references(circuit: &Circuit, instances: &[InstanceData]) -> Vec<String> {
    let exposed = circuit
        .inputs()
        .iter()
        .chain(circuit.outputs())
        .map(|port| port.name.as_str().to_owned());
    let inner = instances.iter().flat_map(|instance| {
        instance
            .inputs
            .iter()
            .chain(&instance.outputs)
            .map(move |port| format!("{}.{}", instance.name, port.name))
    });
    exposed.chain(inner).collect()
}

/// The signal a reference reads, found the way a property's reference is resolved.
fn probe(circuit: &Circuit, reference: &str) -> Result<usize, String> {
    let predicate = Predicate::Eq(reference.to_owned(), Literal::Word("absent".to_owned()));
    match circuit.bind_predicate(&predicate) {
        Ok(BoundPredicate::Eq(Probe::Signal(signal), _)) => Ok(signal),
        Ok(_) => Err(format!("`{reference}` names no port")),
        Err(error) => Err(format!("`{reference}`: {error}")),
    }
}

/// The layer of every instance: 1 plus the greatest layer of the instances that drive it, the
/// exposed inputs being layer 0. A cycle is cut first at the outputs of an instance of latency 1
/// or more (`breaks`), the place rule T1 says every cycle passes; a cycle that remains (through a
/// nested composite) is cut at the wires into its first instance in declaration order.
pub fn layers(count: usize, edges: &[(usize, usize)], breaks: &[bool]) -> Vec<usize> {
    let mut kept: Vec<(usize, usize)> = edges.to_vec();
    let order = loop {
        let order = topological(count, &kept);
        if order.len() == count {
            break order;
        }
        let done: Vec<bool> = (0..count).map(|node| order.contains(&node)).collect();
        let open = |node: usize| !done.get(node).copied().unwrap_or(true);
        let before = kept.len();
        kept.retain(|&(from, to)| {
            !(open(from) && open(to) && breaks.get(from).copied().unwrap_or(false))
        });
        if kept.len() == before {
            let Some(first) = (0..count).find(|&node| open(node)) else {
                break order;
            };
            kept.retain(|&(from, to)| !(open(from) && to == first));
        }
    };
    let mut layer = vec![1; count];
    for node in order {
        let deepest = kept
            .iter()
            .filter(|(_, to)| *to == node)
            .filter_map(|(from, _)| layer.get(*from).copied())
            .max();
        if let (Some(deepest), Some(slot)) = (deepest, layer.get_mut(node)) {
            *slot = (*slot).max(deepest + 1);
        }
    }
    layer
}

/// Kahn's order over `edges`, the lowest ready node first; a node on a cycle is left out.
fn topological(count: usize, edges: &[(usize, usize)]) -> Vec<usize> {
    let mut incoming = vec![0usize; count];
    for (_, to) in edges {
        if let Some(slot) = incoming.get_mut(*to) {
            *slot += 1;
        }
    }
    let mut order = Vec::with_capacity(count);
    let mut taken = vec![false; count];
    while let Some(node) = (0..count).find(|&node| !taken[node] && incoming[node] == 0) {
        taken[node] = true;
        order.push(node);
        for (_, to) in edges.iter().filter(|(from, _)| *from == node) {
            if let Some(slot) = incoming.get_mut(*to) {
                *slot = slot.saturating_sub(1);
            }
        }
    }
    order
}
