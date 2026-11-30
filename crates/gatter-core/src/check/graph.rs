//! Rule T1 through `latency` (rule `loop`) and the order in which a tick evaluates the
//! instances of latency 0 (rule `tick`).

use crate::check::wiring::{Sink, Source, Wire};
use crate::document::Composite;
use crate::instance::Unit;
use crate::refusal::{Refusal, RefusalWord};

/// The dependency graph over ports: exposed inputs, exposed outputs, then each instance's
/// inputs and outputs.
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
        let mut successors = vec![Vec::new(); next];
        let mut edge = |from: usize, to: usize| {
            if let Some(list) = successors.get_mut(from) {
                list.push(to);
            }
        };
        for wire in wires {
            let from = match wire.from {
                Source::Input(index) => index,
                Source::Output { unit, port } => {
                    output_base.get(unit).map_or(0, |base| base + port)
                }
            };
            let to = match wire.to {
                Sink::Output(index) => exposed_inputs + index,
                Sink::Input { unit, port } => input_base.get(unit).map_or(0, |base| base + port),
            };
            edge(from, to);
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

    /// Whether `node` lies on a cycle: it is reached again from its successors.
    fn on_cycle(&self, node: usize) -> bool {
        let mut seen = vec![false; self.successors.len()];
        let mut stack: Vec<usize> = self.successors.get(node).cloned().unwrap_or_default();
        while let Some(current) = stack.pop() {
            if current == node {
                return true;
            }
            if let Some(mark) = seen.get_mut(current)
                && !*mark
            {
                *mark = true;
                stack.extend(self.successors.get(current).into_iter().flatten());
            }
        }
        false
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
    for (index, unit) in units.iter().enumerate() {
        let Some(base) = graph.input_base.get(index) else {
            continue;
        };
        if let Some(input) = (0..unit.inputs.len()).find(|input| graph.on_cycle(base + input)) {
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
/// once, declaration order. Call only after `find_loop` admitted the composite.
pub(crate) fn evaluation_order(units: &[Unit], wires: &[Wire]) -> Vec<usize> {
    let combinational: Vec<usize> = (0..units.len())
        .filter(|index| units.get(*index).is_some_and(|unit| unit.latency == 0))
        .collect();
    let depends_on = |reader: usize, driver: usize| {
        wires.iter().any(|wire| {
            matches!(
                (wire.from, wire.to),
                (Source::Output { unit: from, .. }, Sink::Input { unit: to, .. }) if from == driver && to == reader
            )
        })
    };
    let mut placed: Vec<usize> = Vec::with_capacity(combinational.len());
    while placed.len() < combinational.len() {
        let ready = combinational.iter().copied().find(|candidate| {
            !placed.contains(candidate)
                && combinational.iter().all(|driver| {
                    placed.contains(driver)
                        || *driver == *candidate
                        || !depends_on(*candidate, *driver)
                })
        });
        match ready {
            Some(unit) => placed.push(unit),
            None => break,
        }
    }
    placed
}
