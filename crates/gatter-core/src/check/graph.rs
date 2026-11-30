//! Rule T1 through `latency` (rule `loop`): the dependency graph of one composite, its cycles,
//! and the pairs of exposed ports it connects within a tick, which an instance of it carries
//! into the graph of the composite that holds it. Every pass is linear in the ports and wires,
//! and counts its steps into a [`Steps`] so a test can hold that bound without a clock.

use crate::check::wiring::{Sink, Source, Wire};
use crate::check::{Body, Member, Steps};
use crate::document::Composite;
use crate::refusal::{Refusal, RefusalWord};

/// The dependency graph over ports: exposed inputs, exposed outputs, then per member its
/// inputs and outputs, then one node per atom member of latency 0 that every input of it
/// reaches and that reaches every output of it.
pub(crate) struct PortGraph {
    successors: Vec<Vec<usize>>,
    exposed_inputs: usize,
    exposed_outputs: usize,
    input_base: Vec<usize>,
}

impl PortGraph {
    /// The graph of `composite`; `pairs(entry)` gives, for an instance of the composite entry
    /// `entry`, per exposed input the exposed outputs it reaches within a tick.
    pub(crate) fn new<'p>(
        composite: &Composite,
        members: &[Member],
        wires: &[Wire],
        pairs: &dyn Fn(usize) -> &'p [Vec<usize>],
        steps: &mut Steps,
    ) -> Self {
        let exposed_inputs = composite.inputs.len();
        let exposed_outputs = composite.outputs.len();
        let mut next = exposed_inputs + exposed_outputs;
        let mut input_base = Vec::with_capacity(members.len());
        let mut output_base = Vec::with_capacity(members.len());
        for member in members {
            input_base.push(next);
            next += member.inputs.len();
            output_base.push(next);
            next += member.outputs.len();
        }
        let hubs: Vec<Option<usize>> = members
            .iter()
            .map(|member| match &member.body {
                Body::Atom(unit) if unit.latency == 0 => {
                    next += 1;
                    Some(next - 1)
                }
                _ => None,
            })
            .collect();
        let mut graph = Self {
            successors: vec![Vec::new(); next],
            exposed_inputs,
            exposed_outputs,
            input_base: input_base.clone(),
        };
        steps.add(next);
        for wire in wires {
            let from = match wire.from {
                Source::Input(index) => Some(index),
                Source::Output { member, port } => output_base.get(member).map(|base| base + port),
            };
            let to = match wire.to {
                Sink::Output(index) => Some(exposed_inputs + index),
                Sink::Input { member, port } => input_base.get(member).map(|base| base + port),
            };
            if let (Some(from), Some(to)) = (from, to) {
                graph.edge(from, to, steps);
            }
        }
        for (index, member) in members.iter().enumerate() {
            let (Some(&inputs), Some(&outputs)) = (input_base.get(index), output_base.get(index))
            else {
                continue;
            };
            match (&member.body, hubs.get(index).copied().flatten()) {
                (Body::Atom(_), Some(hub)) => {
                    for input in 0..member.inputs.len() {
                        graph.edge(inputs + input, hub, steps);
                    }
                    for output in 0..member.outputs.len() {
                        graph.edge(hub, outputs + output, steps);
                    }
                }
                (Body::Composite(entry), _) => {
                    for (input, reached) in pairs(*entry).iter().enumerate() {
                        for output in reached {
                            graph.edge(inputs + input, outputs + output, steps);
                        }
                    }
                }
                (Body::Atom(_), None) => {}
            }
        }
        graph
    }

    fn edge(&mut self, from: usize, to: usize, steps: &mut Steps) {
        if to < self.successors.len()
            && let Some(list) = self.successors.get_mut(from)
        {
            list.push(to);
            steps.add(1);
        }
    }

    /// For every port, whether it lies on a cycle: in a strongly connected component of more
    /// than one node, or with an edge to itself. Tarjan's algorithm without recursion.
    fn cyclic(&self, steps: &mut Steps) -> Vec<bool> {
        let count = self.successors.len();
        let mut tarjan = Tarjan::new(count);
        for root in 0..count {
            if tarjan.order.get(root) != Some(&UNSEEN) {
                continue;
            }
            tarjan.enter(root, steps);
            while let Some(&(node, position)) = tarjan.work.last() {
                steps.add(1);
                let next = self
                    .successors
                    .get(node)
                    .and_then(|list| list.get(position))
                    .copied();
                let Some(next) = next else {
                    tarjan.leave(node, steps);
                    continue;
                };
                if let Some(top) = tarjan.work.last_mut() {
                    top.1 += 1;
                }
                if next == node {
                    tarjan.mark(node);
                }
                if tarjan.order.get(next) == Some(&UNSEEN) {
                    tarjan.enter(next, steps);
                } else if tarjan.on_stack.get(next).copied().unwrap_or(false) {
                    let seen = tarjan.order.get(next).copied().unwrap_or(UNSEEN);
                    tarjan.lower(node, seen);
                }
            }
        }
        tarjan.cyclic
    }

    /// Per exposed input, the exposed outputs it reaches: the pairs an instance of this
    /// composite connects within a tick (rule `loop`).
    pub(crate) fn pairs(&self, steps: &mut Steps) -> Vec<Vec<usize>> {
        let outputs = self.exposed_inputs..self.exposed_inputs + self.exposed_outputs;
        (0..self.exposed_inputs)
            .map(|input| {
                let mut seen = vec![false; self.successors.len()];
                if let Some(flag) = seen.get_mut(input) {
                    *flag = true;
                }
                let mut stack = vec![input];
                let mut reached = Vec::new();
                while let Some(node) = stack.pop() {
                    steps.add(1);
                    if outputs.contains(&node) {
                        reached.push(node - self.exposed_inputs);
                    }
                    for &next in self.successors.get(node).map_or(&[][..], Vec::as_slice) {
                        steps.add(1);
                        if let Some(flag) = seen.get_mut(next)
                            && !*flag
                        {
                            *flag = true;
                            stack.push(next);
                        }
                    }
                }
                reached.sort_unstable();
                reached
            })
            .collect()
    }
}

const UNSEEN: usize = usize::MAX;

/// The bookkeeping of Tarjan's algorithm; `work` holds each entered node with the position of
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

    fn set(list: &mut [usize], node: usize, value: usize) {
        if let Some(slot) = list.get_mut(node) {
            *slot = value;
        }
    }

    fn mark(&mut self, node: usize) {
        if let Some(flag) = self.cyclic.get_mut(node) {
            *flag = true;
        }
    }

    fn lower(&mut self, node: usize, to: usize) {
        if let Some(low) = self.low.get_mut(node) {
            *low = (*low).min(to);
        }
    }

    fn enter(&mut self, node: usize, steps: &mut Steps) {
        steps.add(1);
        Self::set(&mut self.order, node, self.counter);
        Self::set(&mut self.low, node, self.counter);
        self.counter += 1;
        if let Some(flag) = self.on_stack.get_mut(node) {
            *flag = true;
        }
        self.stack.push(node);
        self.work.push((node, 0));
    }

    /// Leaves `node` after its last successor; closes its component when it is the root.
    fn leave(&mut self, node: usize, steps: &mut Steps) {
        self.work.pop();
        let low = self.low.get(node).copied().unwrap_or(0);
        if let Some(&(parent, _)) = self.work.last() {
            self.lower(parent, low);
        }
        if Some(&low) != self.order.get(node) {
            return;
        }
        let mut members = Vec::new();
        while let Some(member) = self.stack.pop() {
            steps.add(1);
            if let Some(flag) = self.on_stack.get_mut(member) {
                *flag = false;
            }
            members.push(member);
            if member == node {
                break;
            }
        }
        if members.len() > 1 {
            for member in members {
                self.mark(member);
            }
        }
    }
}

/// `CombinationalLoop` at the first member in declaration order on a cycle, at its first input
/// in port order on a cycle through it, named below `path`.
pub(crate) fn find_loop(
    graph: &PortGraph,
    members: &[Member],
    path: &str,
    steps: &mut Steps,
) -> Result<(), Refusal> {
    let cyclic = graph.cyclic(steps);
    for (index, member) in members.iter().enumerate() {
        let Some(base) = graph.input_base.get(index) else {
            continue;
        };
        let on_cycle = |input: &usize| cyclic.get(base + input).copied().unwrap_or(false);
        if let Some(input) = (0..member.inputs.len()).find(on_cycle) {
            let port = member
                .inputs
                .get(input)
                .map(|port| port.name.as_str())
                .unwrap_or_default();
            return Err(Refusal::new(
                RefusalWord::CombinationalLoop,
                format!("{path}/{}.{port}", member.name),
                "a cycle of connections passes through no kind of latency 1 or more",
            ));
        }
    }
    Ok(())
}
