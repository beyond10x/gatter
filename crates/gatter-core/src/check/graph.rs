//! Rule T1 through `latency` (rule `loop`) and the order in which a tick evaluates the
//! instances of latency 0 (rule `tick`). Both are linear in the ports and connections (up to a
//! heap's logarithm), so a large circuit checks in time proportional to its size.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::check::wiring::{Sink, Source, Wire};
use crate::document::Composite;
use crate::instance::Unit;
use crate::refusal::{Refusal, RefusalWord};

/// The dependency graph over ports: exposed inputs, exposed outputs, then each instance's
/// inputs and outputs. Every edge ends at a port below `successors.len()`.
struct PortGraph {
    successors: Vec<Vec<usize>>,
    input_base: Vec<usize>,
}

impl PortGraph {
    fn new(composite: &Composite, units: &[Unit], wires: &[Wire]) -> Self {
        let exposed_inputs = composite.inputs.len();
        let mut next = exposed_inputs + composite.outputs.len();
        let mut input_base = Vec::with_capacity(units.len());
        let mut output_base = Vec::with_capacity(units.len());
        for unit in units {
            input_base.push(next);
            next += unit.inputs.len();
            output_base.push(next);
            next += unit.outputs.len();
        }
        let count = next;
        let mut successors = vec![Vec::new(); count];
        let mut edge = |from: usize, to: usize| {
            if to < count
                && let Some(list) = successors.get_mut(from)
            {
                list.push(to);
            }
        };
        for wire in wires {
            let from = match wire.from {
                Source::Input(index) => Some(index),
                Source::Output { unit, port } => output_base.get(unit).map(|base| base + port),
            };
            let to = match wire.to {
                Sink::Output(index) => Some(exposed_inputs + index),
                Sink::Input { unit, port } => input_base.get(unit).map(|base| base + port),
            };
            if let (Some(from), Some(to)) = (from, to) {
                edge(from, to);
            }
        }
        for (index, unit) in units.iter().enumerate() {
            if unit.latency == 0 {
                let (Some(inputs), Some(outputs)) = (input_base.get(index), output_base.get(index))
                else {
                    continue;
                };
                for input in 0..unit.inputs.len() {
                    for output in 0..unit.outputs.len() {
                        edge(inputs + input, outputs + output);
                    }
                }
            }
        }
        Self {
            successors,
            input_base,
        }
    }

    /// For every port, whether it lies on a cycle: in a strongly connected component of more
    /// than one port, or with an edge to itself. Tarjan's algorithm without recursion.
    fn cyclic(&self) -> Vec<bool> {
        let mut tarjan = Tarjan::new(self.successors.len());
        for root in 0..self.successors.len() {
            if tarjan.order[root] != UNSEEN {
                continue;
            }
            tarjan.enter(root);
            while let Some(&(node, position)) = tarjan.work.last() {
                if let Some(&next) = self.successors[node].get(position) {
                    if let Some(top) = tarjan.work.last_mut() {
                        top.1 += 1;
                    }
                    if next == node {
                        tarjan.cyclic[node] = true;
                    }
                    if tarjan.order[next] == UNSEEN {
                        tarjan.enter(next);
                    } else if tarjan.on_stack[next] {
                        tarjan.low[node] = tarjan.low[node].min(tarjan.order[next]);
                    }
                } else {
                    tarjan.leave(node);
                }
            }
        }
        tarjan.cyclic
    }
}

const UNSEEN: usize = usize::MAX;

/// The bookkeeping of Tarjan's algorithm; `work` holds each entered port with the position of
/// its next successor.
struct Tarjan {
    order: Vec<usize>,
    low: Vec<usize>,
    on_stack: Vec<bool>,
    cyclic: Vec<bool>,
    stack: Vec<usize>,
    work: Vec<(usize, usize)>,
    counter: usize,
}

impl Tarjan {
    fn new(count: usize) -> Self {
        Self {
            order: vec![UNSEEN; count],
            low: vec![0; count],
            on_stack: vec![false; count],
            cyclic: vec![false; count],
            stack: Vec::new(),
            work: Vec::new(),
            counter: 0,
        }
    }

    fn enter(&mut self, node: usize) {
        self.order[node] = self.counter;
        self.low[node] = self.counter;
        self.counter += 1;
        self.on_stack[node] = true;
        self.stack.push(node);
        self.work.push((node, 0));
    }

    /// Leaves `node` after its last successor; closes its component when it is the root.
    fn leave(&mut self, node: usize) {
        self.work.pop();
        if let Some(&(parent, _)) = self.work.last() {
            self.low[parent] = self.low[parent].min(self.low[node]);
        }
        if self.low[node] != self.order[node] {
            return;
        }
        let mut members = Vec::new();
        while let Some(member) = self.stack.pop() {
            self.on_stack[member] = false;
            members.push(member);
            if member == node {
                break;
            }
        }
        if members.len() > 1 {
            for member in members {
                self.cyclic[member] = true;
            }
        }
    }
}

/// `CombinationalLoop` at the first instance in declaration order on a cycle, at its first
/// input in port order on a cycle through it.
pub(crate) fn find_loop(
    composite: &Composite,
    units: &[Unit],
    wires: &[Wire],
) -> Result<(), Refusal> {
    let graph = PortGraph::new(composite, units, wires);
    let cyclic = graph.cyclic();
    for (index, unit) in units.iter().enumerate() {
        let Some(base) = graph.input_base.get(index) else {
            continue;
        };
        let on_cycle = |input: &usize| cyclic.get(base + input).copied().unwrap_or(false);
        if let Some(input) = (0..unit.inputs.len()).find(on_cycle) {
            let port = unit
                .inputs
                .get(input)
                .map(|port| port.name.as_str())
                .unwrap_or_default();
            return Err(Refusal::new(
                RefusalWord::CombinationalLoop,
                format!("{}/{}.{port}", composite.name, unit.name),
                "a cycle of connections passes through no kind of latency 1 or more",
            ));
        }
    }
    Ok(())
}

/// The instances of latency 0 in an order where every driver comes first; among those ready at
/// once, the first in declaration order. Kahn's algorithm over the wires between instances of
/// latency 0. Call only after `find_loop` admitted the composite.
pub(crate) fn evaluation_order(units: &[Unit], wires: &[Wire]) -> Vec<usize> {
    let combinational = |unit: usize| units.get(unit).is_some_and(|unit| unit.latency == 0);
    let mut readers: Vec<Vec<usize>> = vec![Vec::new(); units.len()];
    let mut waiting: Vec<usize> = vec![0; units.len()];
    for wire in wires {
        if let (Source::Output { unit: driver, .. }, Sink::Input { unit: reader, .. }) =
            (wire.from, wire.to)
            && combinational(driver)
            && combinational(reader)
            && driver != reader
        {
            readers[driver].push(reader);
            waiting[reader] += 1;
        }
    }
    let mut ready: BinaryHeap<Reverse<usize>> = (0..units.len())
        .filter(|unit| combinational(*unit) && waiting[*unit] == 0)
        .map(Reverse)
        .collect();
    let mut placed = Vec::with_capacity(units.len());
    while let Some(Reverse(unit)) = ready.pop() {
        placed.push(unit);
        for &reader in &readers[unit] {
            waiting[reader] -= 1;
            if waiting[reader] == 0 {
                ready.push(Reverse(reader));
            }
        }
    }
    placed
}
