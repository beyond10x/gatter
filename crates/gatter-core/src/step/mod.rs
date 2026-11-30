//! One tick (rule `tick`, `spec/meta/semantics.yaml`): a pure function of the circuit, the state
//! at its start and the values of the exposed inputs, over the circuit flattened at every
//! depth of nesting.

mod atoms;

use std::fmt;

use crate::check::{Circuit, FlatWire, Op};
use crate::instance::Unit;
use crate::path::Path;
use crate::state::State;
use crate::types::Value;

static ABSENT: Value = Value::Absent;

/// A learned instance its host could not evaluate at a tick (rule `evaluation`): modelspec's
/// interpreter refused its arguments, or gave no tensor of the output's type. It is no value:
/// the run that meets it stops with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    /// The instance's path below the composite.
    pub path: Path,
    /// The host's message.
    pub message: String,
}

impl fmt::Display for Fault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the learned node `{}` could not be evaluated: {}",
            self.path, self.message
        )
    }
}

impl std::error::Error for Fault {}

/// One evaluated tick: the value of every signal, the exposed outputs and the next state, and
/// the first learned instance, in the order the tick evaluates them, whose host could not
/// evaluate it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Evaluation {
    signals: Vec<Value>,
    outputs: Vec<Value>,
    next: State,
    fault: Option<Fault>,
}

impl Evaluation {
    /// The first learned instance of the tick its host could not evaluate; its outputs are
    /// `absent` in the signals of this evaluation, which then holds no result of the circuit.
    pub fn fault(&self) -> Option<&Fault> {
        self.fault.as_ref()
    }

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
/// A missing input value or answer is `absent`; a value beyond them is not read. A learned
/// instance its host could not evaluate is the [`Fault`] (rule `evaluation`).
pub fn step(
    circuit: &Circuit,
    state: &State,
    inputs: &[Value],
) -> Result<(Vec<Value>, State), Fault> {
    let mut evaluation = evaluate(circuit, state, inputs);
    match evaluation.fault.take() {
        Some(fault) => Err(fault),
        None => Ok(evaluation.into_parts()),
    }
}

/// One tick with every signal kept, for reading properties over ports at every depth; a
/// caller reads [`Evaluation::fault`] before it reads a value.
pub fn evaluate(circuit: &Circuit, state: &State, inputs: &[Value]) -> Evaluation {
    let mut fault = None;
    let mut emitted = |unit: &Unit, outputs: Result<Vec<Value>, String>| {
        outputs.unwrap_or_else(|message| {
            fault.get_or_insert_with(|| Fault {
                path: unit.path.clone(),
                message,
            });
            vec![Value::Absent; unit.outputs.len()]
        })
    };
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
            let outputs = emitted(unit, outputs);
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
                    let outputs = emitted(unit, outputs);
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
        fault,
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
