//! One tick (rule `tick`, `spec/meta/semantics.yaml`): a pure function of the circuit, the state
//! at its start and the values of the exposed inputs, over the circuit flattened at every
//! depth of nesting.

mod atoms;

use crate::check::{Circuit, FlatWire, Op};
use crate::state::State;
use crate::types::Value;

static ABSENT: Value = Value::Absent;

/// One evaluated tick: the value of every signal, the exposed outputs and the next state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Evaluation {
    signals: Vec<Value>,
    outputs: Vec<Value>,
    next: State,
}

impl Evaluation {
    /// The value of a signal at this tick; `absent` for a signal the circuit does not have.
    pub fn signal(&self, signal: usize) -> &Value {
        self.signals.get(signal).unwrap_or(&ABSENT)
    }

    /// The exposed outputs, in declared order.
    pub fn outputs(&self) -> &[Value] {
        &self.outputs
    }

    /// The state after the tick.
    pub fn next_state(&self) -> &State {
        &self.next
    }

    /// The exposed outputs and the next state.
    pub fn into_parts(self) -> (Vec<Value>, State) {
        (self.outputs, self.next)
    }
}

/// One tick: the exposed outputs and the next state, from the state at the start of the tick
/// and one value per exposed input in declared order, then one answer per opaque instance in
/// the order of [`Circuit::oracles`] (rule `oracle`): an outcome name of its kind, or `absent`.
/// A missing input value or answer is `absent`; a value beyond them is not read.
pub fn step(circuit: &Circuit, state: &State, inputs: &[Value]) -> (Vec<Value>, State) {
    evaluate(circuit, state, inputs).into_parts()
}

/// One tick with every signal kept, for reading properties over ports at every depth.
pub fn evaluate(circuit: &Circuit, state: &State, inputs: &[Value]) -> Evaluation {
    let mut signals = vec![Value::Absent; circuit.signal_count];
    for (signal, value) in signals
        .iter_mut()
        .zip(inputs.iter().take(circuit.inputs().len()))
    {
        signal.clone_from(value);
    }
    let answers = inputs.get(circuit.inputs().len()..).unwrap_or(&[]);
    let answer = |unit: usize| {
        circuit
            .answer(unit)
            .map(|index| std::slice::from_ref(answers.get(index).unwrap_or(&ABSENT)))
    };
    let unit_state = |unit: usize| circuit.slot(unit).map_or(&ABSENT, |slot| state.get(slot));
    for (index, unit) in circuit.units().iter().enumerate() {
        if unit.latency > 0 {
            let outputs = atoms::emit(unit, unit_state(index), answer(index).unwrap_or(&[]));
            write(&mut signals, outputs_of(circuit, index), outputs);
        }
    }
    for op in &circuit.schedule {
        match *op {
            Op::Wire(wire) => {
                if let Some(wire) = circuit.wires.get(wire) {
                    carry(&mut signals, wire);
                }
            }
            Op::Unit(index) => {
                if let Some(unit) = circuit.units().get(index) {
                    let outputs = match answer(index) {
                        Some(answer) => atoms::emit(unit, unit_state(index), answer),
                        None => {
                            let inputs = read(&signals, inputs_of(circuit, index));
                            atoms::emit(unit, unit_state(index), &inputs)
                        }
                    };
                    write(&mut signals, outputs_of(circuit, index), outputs);
                }
            }
        }
    }
    let next = circuit
        .units()
        .iter()
        .enumerate()
        .filter(|(_, unit)| unit.state.is_some())
        .map(|(index, unit)| {
            let inputs = read(&signals, inputs_of(circuit, index));
            atoms::advance(unit, unit_state(index), &inputs)
        })
        .collect();
    let outputs = read(&signals, &circuit.output_signals);
    Evaluation {
        signals,
        outputs,
        next: State::new(next),
    }
}

fn inputs_of(circuit: &Circuit, unit: usize) -> &[usize] {
    circuit.unit_inputs.get(unit).map_or(&[], Vec::as_slice)
}

fn outputs_of(circuit: &Circuit, unit: usize) -> &[usize] {
    circuit.unit_outputs.get(unit).map_or(&[], Vec::as_slice)
}

/// A wire's value: its driver's, read as a value of the type it drives (rule `rule-1`).
fn carry(signals: &mut [Value], wire: &FlatWire) {
    let value = signals.get(wire.from).cloned().unwrap_or(Value::Absent);
    let value = match &wire.reshape {
        Some(ty) => ty.reshape(&value),
        None => value,
    };
    if let Some(slot) = signals.get_mut(wire.to) {
        *slot = value;
    }
}

fn read(signals: &[Value], from: &[usize]) -> Vec<Value> {
    from.iter()
        .map(|signal| signals.get(*signal).cloned().unwrap_or(Value::Absent))
        .collect()
}

fn write(signals: &mut [Value], to: &[usize], outputs: Vec<Value>) {
    for (signal, value) in to.iter().zip(outputs) {
        if let Some(slot) = signals.get_mut(*signal) {
            *slot = value;
        }
    }
}
