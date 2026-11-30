//! Flattening an admitted composite (rule `tick`): every atom instance at every depth and every
//! connection at every depth, a signal for every port, and the order a tick evaluates them in. A
//! port that a connection drives unchanged shares its driver's signal; only a connection that
//! reshapes a record (rule `rule-1`) stays a step of the tick.
//! Nesting is walked with an explicit stack, so a deep document needs no deep call stack.
//! Each placement of an atom takes a copy of its checked unit whose fsm table is shared, so
//! an entry placed many times holds its tables once.

use std::collections::BTreeMap;

use crate::check::circuit::{Circuit, FlatWire, Op, PlacedInstance};
use crate::check::wiring::{self, Sink, Source};
use crate::check::{Body, Checked, Steps};
use crate::document::{Composite, Obligation};
use crate::path::Path;
use crate::refusal::Refusal;

/// The signals of one member: its inputs, then its outputs.
type Signals = (Vec<usize>, Vec<usize>);

/// A composite being walked: its members' signals and the next member to place.
struct Frame<'a> {
    checked: &'a Checked,
    path: Option<Path>,
    signals: Vec<Signals>,
    next: usize,
}

/// The flat circuit of `composite`, which `check` admitted as `top`; `entries` holds the
/// checked composites of the catalog by index, `composites` their declarations.
pub(super) fn circuit(
    composite: &Composite,
    top: &Checked,
    entries: &[Result<Checked, Refusal>],
    composites: &[Composite],
    steps: &mut Steps,
) -> Circuit {
    let inputs: Vec<usize> = (0..composite.inputs.len()).collect();
    let outputs: Vec<usize> = (inputs.len()..inputs.len() + composite.outputs.len()).collect();
    let mut flat = Flat {
        signal_count: inputs.len() + outputs.len(),
        ..Flat::default()
    };
    let mut stack = vec![flat.enter(composite, top, None, (&inputs, &outputs), steps)];
    while let Some(frame) = stack.last_mut() {
        let Some(member) = frame.checked.members.get(frame.next) else {
            stack.pop();
            continue;
        };
        let index = frame.next;
        frame.next += 1;
        steps.add(1);
        let path = match &frame.path {
            Some(path) => path.child(&member.name),
            None => Path::from(&member.name),
        };
        let (member_inputs, member_outputs) = frame.signals.get(index).cloned().unwrap_or_default();
        let unit = match &member.body {
            Body::Atom(unit) => {
                flat.unit_inputs.push(member_inputs.clone());
                flat.unit_outputs.push(member_outputs.clone());
                flat.units.push(crate::instance::Unit {
                    path: path.clone(),
                    ..(**unit).clone()
                });
                Some(flat.units.len() - 1)
            }
            Body::Composite(_) => None,
        };
        flat.paths.insert(path.clone(), flat.instances.len());
        flat.instances.push(PlacedInstance {
            path: path.clone(),
            kind: member.kind.clone(),
            inputs: member.inputs.clone(),
            outputs: member.outputs.clone(),
            unit,
            input_signals: member_inputs.clone(),
            output_signals: member_outputs.clone(),
        });
        if let Body::Composite(entry) = &member.body
            && let (Some(Ok(checked)), Some(nested)) = (entries.get(*entry), composites.get(*entry))
        {
            let frame = flat.enter(
                nested,
                checked,
                Some(path),
                (&member_inputs, &member_outputs),
                steps,
            );
            stack.push(frame);
        }
    }
    flat.finish(composite, top, outputs, steps)
}

/// The flat circuit under construction.
#[derive(Default)]
struct Flat {
    signal_count: usize,
    instances: Vec<PlacedInstance>,
    paths: BTreeMap<Path, usize>,
    units: Vec<crate::instance::Unit>,
    unit_inputs: Vec<Vec<usize>>,
    unit_outputs: Vec<Vec<usize>>,
    wires: Vec<FlatWire>,
}

impl Flat {
    fn allocate(&mut self, count: usize) -> Vec<usize> {
        let first = self.signal_count;
        self.signal_count += count;
        (first..self.signal_count).collect()
    }

    /// Enters `composite`, checked as `checked`, its exposed ports on `exposed` signals: gives
    /// every member its signals and adds every connection.
    fn enter<'a>(
        &mut self,
        composite: &'a Composite,
        checked: &'a Checked,
        path: Option<Path>,
        exposed: (&[usize], &[usize]),
        steps: &mut Steps,
    ) -> Frame<'a> {
        let signals: Vec<Signals> = checked
            .members
            .iter()
            .map(|member| {
                (
                    self.allocate(member.inputs.len()),
                    self.allocate(member.outputs.len()),
                )
            })
            .collect();
        for wire in &checked.wires {
            steps.add(1);
            let from = match wire.from {
                Source::Input(index) => exposed.0.get(index),
                Source::Output { member, port } => {
                    signals.get(member).and_then(|signals| signals.1.get(port))
                }
            };
            let to = match wire.to {
                Sink::Output(index) => exposed.1.get(index),
                Sink::Input { member, port } => {
                    signals.get(member).and_then(|signals| signals.0.get(port))
                }
            };
            let from_type = wiring::source_type(composite, &checked.members, wire.from);
            let to_type = wiring::sink_type(composite, &checked.members, wire.to);
            if let (Some(&from), Some(&to)) = (from, to) {
                let reshape = match (from_type, to_type) {
                    (Some(from_type), Some(to_type)) if to_type.reshapes(from_type) => {
                        Some(to_type.clone())
                    }
                    _ => None,
                };
                self.wires.push(FlatWire { from, to, reshape });
            }
        }
        Frame {
            checked,
            path,
            signals,
            next: 0,
        }
    }

    /// Joins every signal that a wire copies unchanged with its driver: the port reads its
    /// driver's signal, and only the wires that reshape a record stay steps of a tick.
    fn alias(&mut self, output_signals: &mut [usize], steps: &mut Steps) {
        let mut parent: Vec<usize> = (0..self.signal_count).collect();
        for wire in &self.wires {
            if wire.reshape.is_none()
                && let Some(slot) = parent.get_mut(wire.to)
            {
                *slot = wire.from;
            }
        }
        let root = roots(&parent, steps);
        let follow = |signal: &mut usize| *signal = root.get(*signal).copied().unwrap_or(*signal);
        self.wires.retain(|wire| wire.reshape.is_some());
        for wire in &mut self.wires {
            follow(&mut wire.from);
        }
        for signals in self.unit_inputs.iter_mut().chain(&mut self.unit_outputs) {
            signals.iter_mut().for_each(follow);
        }
        for instance in &mut self.instances {
            instance.input_signals.iter_mut().for_each(follow);
            instance.output_signals.iter_mut().for_each(follow);
        }
        output_signals.iter_mut().for_each(follow);
    }

    fn finish(
        mut self,
        composite: &Composite,
        top: &Checked,
        mut output_signals: Vec<usize>,
        steps: &mut Steps,
    ) -> Circuit {
        self.alias(&mut output_signals, steps);
        let schedule = schedule(&self, steps);
        let mut slot = 0;
        let slots = self
            .units
            .iter()
            .map(|unit| {
                unit.state.as_ref().map(|_| {
                    slot += 1;
                    slot - 1
                })
            })
            .collect();
        let mut answer = 0;
        let answers = self
            .units
            .iter()
            .map(|unit| {
                unit.outcomes().map(|_| {
                    answer += 1;
                    answer - 1
                })
            })
            .collect();
        Circuit {
            name: composite.name.clone(),
            inputs: composite.inputs.clone(),
            outputs: composite.outputs.clone(),
            output_signals,
            instances: self.instances,
            paths: self.paths,
            units: self.units,
            unit_inputs: self.unit_inputs,
            unit_outputs: self.unit_outputs,
            slots,
            answers,
            wires: self.wires,
            schedule,
            signal_count: self.signal_count,
            obligations: top
                .obligations
                .iter()
                .map(|at| Obligation { at: at.clone() })
                .collect(),
            scenarios: Vec::new(),
            properties: Vec::new(),
        }
    }
}

/// The signal each signal reads after following `parent` to a signal that is its own parent.
/// Each signal is walked once: a walk stops at a signal already resolved. `check` refused every
/// cycle, so every walk ends; a walk longer than the signals stops where it is.
fn roots(parent: &[usize], steps: &mut Steps) -> Vec<usize> {
    let mut root: Vec<Option<usize>> = vec![None; parent.len()];
    let mut walk = Vec::new();
    for start in 0..parent.len() {
        let mut at = start;
        let found = loop {
            steps.add(1);
            match (root.get(at).copied().flatten(), parent.get(at).copied()) {
                (Some(known), _) => break known,
                (None, Some(next)) if next != at && walk.len() < parent.len() => {
                    walk.push(at);
                    at = next;
                }
                _ => break at,
            }
        };
        if let Some(slot) = root.get_mut(at) {
            *slot = Some(found);
        }
        for signal in walk.drain(..) {
            if let Some(slot) = root.get_mut(signal) {
                *slot = Some(found);
            }
        }
    }
    root.into_iter()
        .enumerate()
        .map(|(signal, found)| found.unwrap_or(signal))
        .collect()
}

/// The steps of a tick in an order where every driver comes first: Kahn's algorithm over the
/// signals and one node per atom of latency 0, which every input of it reaches and which
/// reaches every output of it. `check` refused every cycle, so every step is placed.
fn schedule(flat: &Flat, steps: &mut Steps) -> Vec<Op> {
    let signals = flat.signal_count;
    let mut hubs: Vec<usize> = Vec::new();
    for (unit, instance) in flat.units.iter().enumerate() {
        if instance.latency == 0 {
            hubs.push(unit);
        }
    }
    let count = signals + hubs.len();
    let mut successors: Vec<Vec<usize>> = vec![Vec::new(); count];
    let mut waiting = vec![0_usize; count];
    let mut driver: Vec<Option<usize>> = vec![None; signals];
    let mut edge = |from: usize, to: usize, waiting: &mut Vec<usize>| {
        if let (Some(list), Some(wait)) = (successors.get_mut(from), waiting.get_mut(to)) {
            list.push(to);
            *wait += 1;
        }
    };
    for (index, wire) in flat.wires.iter().enumerate() {
        edge(wire.from, wire.to, &mut waiting);
        if let Some(slot) = driver.get_mut(wire.to) {
            *slot = Some(index);
        }
    }
    for (position, &unit) in hubs.iter().enumerate() {
        let hub = signals + position;
        for &input in flat.unit_inputs.get(unit).map_or(&[][..], Vec::as_slice) {
            edge(input, hub, &mut waiting);
        }
        for &output in flat.unit_outputs.get(unit).map_or(&[][..], Vec::as_slice) {
            edge(hub, output, &mut waiting);
        }
    }
    steps.add(count);
    let mut ready: Vec<usize> = (0..count)
        .rev()
        .filter(|node| waiting.get(*node) == Some(&0))
        .collect();
    let mut ops = Vec::with_capacity(count);
    while let Some(node) = ready.pop() {
        steps.add(1);
        match driver.get(node) {
            Some(Some(wire)) => ops.push(Op::Wire(*wire)),
            Some(None) => {}
            None => {
                if let Some(&unit) = hubs.get(node - signals) {
                    ops.push(Op::Unit(unit));
                }
            }
        }
        for &next in successors.get(node).map_or(&[][..], Vec::as_slice) {
            steps.add(1);
            if let Some(wait) = waiting.get_mut(next) {
                *wait -= 1;
                if *wait == 0 {
                    ready.push(next);
                }
            }
        }
    }
    ops
}
