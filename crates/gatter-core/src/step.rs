//! One tick (rule `tick`, `spec/meta/semantics.yaml`): a pure function of the circuit, the state
//! at its start and the values of the exposed inputs.

use crate::check::Circuit;
use crate::document::AbsentPolicy;
use crate::instance::{Fsm, Machine, Transition, Unit};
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
/// and one value per exposed input in declared order. A missing input value is `absent`; a
/// value beyond the inputs is not read.
pub fn step(circuit: &Circuit, state: &State, inputs: &[Value]) -> (Vec<Value>, State) {
    evaluate(circuit, state, inputs).into_parts()
}

/// One tick with every signal kept, for reading properties over instance ports.
pub fn evaluate(circuit: &Circuit, state: &State, inputs: &[Value]) -> Evaluation {
    let mut signals = vec![Value::Absent; circuit.signal_count()];
    for (signal, value) in signals
        .iter_mut()
        .zip(inputs.iter().take(circuit.inputs().len()))
    {
        signal.clone_from(value);
    }
    let units = circuit.instances();
    let unit_state = |index: usize| circuit.slot(index).map_or(&ABSENT, |slot| state.get(slot));
    for (index, unit) in units.iter().enumerate() {
        if unit.latency > 0 {
            let outputs = emit(unit, unit_state(index), &[]);
            write(&mut signals, circuit.output_base(index), outputs);
        }
    }
    for &index in circuit.order() {
        if let Some(unit) = units.get(index) {
            let inputs = read(&signals, circuit.unit_drivers(index));
            let outputs = emit(unit, unit_state(index), &inputs);
            write(&mut signals, circuit.output_base(index), outputs);
        }
    }
    let next = units
        .iter()
        .enumerate()
        .filter(|(_, unit)| unit.state.is_some())
        .map(|(index, unit)| {
            advance(
                unit,
                unit_state(index),
                &read(&signals, circuit.unit_drivers(index)),
            )
        })
        .collect();
    let outputs = read(&signals, circuit.output_drivers());
    Evaluation {
        signals,
        outputs,
        next: State::new(next),
    }
}

fn read(signals: &[Value], drivers: &[usize]) -> Vec<Value> {
    drivers
        .iter()
        .map(|signal| signals.get(*signal).cloned().unwrap_or(Value::Absent))
        .collect()
}

fn write(signals: &mut [Value], base: usize, outputs: Vec<Value>) {
    for (slot, value) in signals.iter_mut().skip(base).zip(outputs) {
        *slot = value;
    }
}

/// A unit's outputs at a tick.
fn emit(unit: &Unit, state: &Value, inputs: &[Value]) -> Vec<Value> {
    let strict_absent = unit.absent == AbsentPolicy::Strict && inputs.contains(&Value::Absent);
    if strict_absent {
        return vec![Value::Absent; unit.outputs.len()];
    }
    let input = |index: usize| inputs.get(index).unwrap_or(&ABSENT);
    match &unit.machine {
        Machine::And => vec![kleene_and(input(0), input(1))],
        Machine::Or => vec![kleene_or(input(0), input(1))],
        Machine::Not => vec![kleene_not(input(0))],
        Machine::Register => vec![state.clone()],
        Machine::Fsm(fsm) => match fire(fsm, state, inputs) {
            Some(transition) => transition.out.clone(),
            None => vec![Value::Absent; unit.outputs.len()],
        },
    }
}

/// A unit's state after a tick.
fn advance(unit: &Unit, state: &Value, inputs: &[Value]) -> Value {
    match &unit.machine {
        Machine::Register => inputs.first().cloned().unwrap_or(Value::Absent),
        Machine::Fsm(fsm) => fire(fsm, state, inputs)
            .and_then(|transition| fsm.states.get(transition.to))
            .map_or_else(|| state.clone(), |to| Value::Variant(to.clone())),
        Machine::And | Machine::Or | Machine::Not => state.clone(),
    }
}

/// The first enabled transition from the current state, in declared order.
fn fire<'a>(fsm: &'a Fsm, state: &Value, inputs: &[Value]) -> Option<&'a Transition> {
    let Value::Variant(current) = state else {
        return None;
    };
    let current = fsm.states.iter().position(|name| name == current)?;
    let read = |index: &usize| inputs.get(*index).unwrap_or(&ABSENT);
    fsm.transitions.iter().find(|transition| {
        transition.from == current
            && transition
                .when
                .as_ref()
                .is_none_or(|guard| guard.holds(&read))
    })
}

/// A value of `bool` or `tri` as Kleene's truth value; `None` for any other value.
fn truth(value: &Value) -> Option<Value> {
    match value {
        Value::False | Value::True | Value::Unknown => Some(value.clone()),
        Value::Absent | Value::Variant(_) => None,
    }
}

fn kleene_and(a: &Value, b: &Value) -> Value {
    match (truth(a), truth(b)) {
        (Some(Value::False), Some(_)) | (Some(_), Some(Value::False)) => Value::False,
        (Some(Value::True), Some(Value::True)) => Value::True,
        (Some(_), Some(_)) => Value::Unknown,
        _ => Value::Absent,
    }
}

fn kleene_or(a: &Value, b: &Value) -> Value {
    match (truth(a), truth(b)) {
        (Some(Value::True), Some(_)) | (Some(_), Some(Value::True)) => Value::True,
        (Some(Value::False), Some(Value::False)) => Value::False,
        (Some(_), Some(_)) => Value::Unknown,
        _ => Value::Absent,
    }
}

fn kleene_not(a: &Value) -> Value {
    match truth(a) {
        Some(Value::False) => Value::True,
        Some(Value::True) => Value::False,
        Some(_) => Value::Unknown,
        None => Value::Absent,
    }
}
