//! What each atom gives at a tick and the state it takes next (the rules `absent`, `gates`,
//! `register`, `fsm`, `mux`, `compare`, `map`, `records`, `merge`, `counter` and `timer` of
//! `spec/meta/semantics.yaml`). A behaviour-tree atom runs the fsm it was compiled to (rule
//! `behaviour-tree`), its state the number of the fsm state.

use std::cmp::Ordering;

use crate::document::AbsentPolicy;
use crate::instance::{Comparison, Form, Fsm, Machine, Op, Transition, Unit};
use crate::name::Name;
use crate::types::{Tensor, Value};

static ABSENT: Value = Value::Absent;

/// A unit's outputs at a tick; a unit of latency 1 or more is given no inputs, and an opaque
/// unit is given its answer as its one input (rule `oracle`). The error is the host's message
/// for a learned unit it could not evaluate (rule `evaluation`); no other atom has one.
pub(super) fn emit(unit: &Unit, state: &Value, inputs: &[Value]) -> Result<Vec<Value>, String> {
    let strict_absent = unit.absent == AbsentPolicy::Strict && inputs.contains(&Value::Absent);
    if strict_absent {
        return Ok(vec![Value::Absent; unit.outputs.len()]);
    }
    let input = |index: usize| inputs.get(index).unwrap_or(&ABSENT);
    Ok(match &unit.machine {
        Machine::And => vec![kleene_and(input(0), input(1))],
        Machine::Or => vec![kleene_or(input(0), input(1))],
        Machine::Not => vec![kleene_not(input(0))],
        Machine::Xor => vec![kleene_xor(input(0), input(1))],
        Machine::Mux(variants) => vec![select(variants, inputs)],
        Machine::Compare(comparison) => vec![compare(comparison, input(0), input(1))],
        Machine::Map(table) => vec![table.get(input(0)).cloned().unwrap_or(Value::Absent)],
        Machine::Pack(fields) => vec![Value::Record(
            fields.iter().cloned().zip(inputs.iter().cloned()).collect(),
        )],
        Machine::Unpack(fields) => fields
            .iter()
            .map(|field| field_of(input(0), field))
            .collect(),
        Machine::Merge => vec![
            inputs
                .iter()
                .find(|value| **value != Value::Absent)
                .cloned()
                .unwrap_or(Value::Absent),
        ],
        Machine::Register => vec![state.clone()],
        Machine::Counter { .. } => vec![state.clone()],
        Machine::Timer { .. } => vec![Value::from(*state == Value::Int(1))],
        Machine::Fsm(fsm) | Machine::Compiled(fsm) => match fire(fsm, current(unit, state), inputs)
        {
            Some(transition) => transition.out.clone(),
            None => vec![Value::Absent; unit.outputs.len()],
        },
        Machine::Opaque(oracle) => {
            let answer = match input(0) {
                Value::Variant(name) => oracle.names.iter().position(|known| known == name),
                _ => None,
            };
            answer
                .and_then(|index| oracle.outputs.get(index))
                .cloned()
                .unwrap_or_else(|| vec![Value::Absent; unit.outputs.len()])
        }
        Machine::Encode(variants, form) => vec![encode(variants, *form, input(0))],
        Machine::Decode(variants, form) => vec![decode(variants, *form, input(0))],
        Machine::Learned(learned) => vec![learned.emit(inputs)?],
    })
}

/// Rule `encode`: the variant at index i as the one-hot row with 1.0 at column i, or as `[i]`;
/// a value that is no variant is `absent`.
fn encode(variants: &[Name], form: Form, value: &Value) -> Value {
    let Value::Variant(name) = value else {
        return Value::Absent;
    };
    let Some(index) = variants.iter().position(|variant| variant == name) else {
        return Value::Absent;
    };
    let width = u32::try_from(variants.len()).unwrap_or(u32::MAX);
    let tensor = match form {
        Form::Row => {
            let row: Vec<f32> = (0..variants.len())
                .map(|column| if column == index { 1.0 } else { 0.0 })
                .collect();
            Tensor::f32(vec![1, width], &row)
        }
        Form::Index => i32::try_from(index)
            .ok()
            .and_then(|index| Tensor::i32(vec![1], vec![index])),
    };
    tensor.map_or(Value::Absent, Value::Tensor)
}

/// Rule `decode`: the variant at the index of the greatest element of the row, the lowest
/// index among equal ones, or at the index an `i32` tensor holds; `absent` for an index
/// outside the variants. A row never holds a NaN (a tensor value has none).
fn decode(variants: &[Name], form: Form, value: &Value) -> Value {
    let Value::Tensor(tensor) = value else {
        return Value::Absent;
    };
    let index = match form {
        Form::Row => {
            let row = tensor.f32_elements();
            let mut best: Option<(usize, f32)> = None;
            for (index, element) in row.iter().enumerate() {
                if best.is_none_or(|(_, greatest)| *element > greatest) {
                    best = Some((index, *element));
                }
            }
            best.map(|(index, _)| index)
        }
        Form::Index => tensor
            .i32_elements()
            .first()
            .and_then(|index| usize::try_from(*index).ok()),
    };
    index
        .and_then(|index| variants.get(index))
        .cloned()
        .map_or(Value::Absent, Value::Variant)
}

/// A unit's state after a tick.
pub(super) fn advance(unit: &Unit, state: &Value, inputs: &[Value]) -> Value {
    let input = |index: usize| inputs.get(index).unwrap_or(&ABSENT);
    match &unit.machine {
        Machine::Register => input(0).clone(),
        Machine::Counter { lo, hi } => match state {
            _ if input(1).is_true() => Value::Int(*lo),
            Value::Int(count) if input(0).is_true() => {
                Value::Int(if count >= hi { *lo } else { count + 1 })
            }
            _ => state.clone(),
        },
        Machine::Timer { n } => match state {
            _ if input(0).is_true() => Value::Int(*n),
            Value::Int(count) if *count > 0 => Value::Int(count - 1),
            _ => Value::Int(0),
        },
        Machine::Fsm(fsm) => fire(fsm, current(unit, state), inputs)
            .and_then(|transition| fsm.states.get(transition.to))
            .map_or_else(|| state.clone(), |to| Value::Variant(to.clone())),
        Machine::Compiled(fsm) => fire(fsm, current(unit, state), inputs)
            .and_then(|transition| i64::try_from(transition.to).ok())
            .map_or_else(|| state.clone(), Value::Int),
        _ => state.clone(),
    }
}

/// The index of the current state of a unit evaluated by an fsm table: an `fsm`'s state by
/// name; a compiled atom's by its number, or `s0` for one without state; `None` for a state
/// the table does not have.
fn current(unit: &Unit, state: &Value) -> Option<usize> {
    let index = match (&unit.machine, state) {
        (Machine::Fsm(fsm), Value::Variant(name)) => {
            fsm.states.iter().position(|known| known == name)?
        }
        (Machine::Compiled(_), _) if unit.state.is_none() => 0,
        (Machine::Compiled(_), Value::Int(number)) => usize::try_from(*number).ok()?,
        _ => return None,
    };
    Some(index)
}

/// The first enabled transition from the state of index `current`, in declared order.
fn fire<'a>(fsm: &'a Fsm, current: Option<usize>, inputs: &[Value]) -> Option<&'a Transition> {
    let current = current?;
    let read = |index: &usize| inputs.get(*index).unwrap_or(&ABSENT);
    fsm.transitions.iter().find(|transition| {
        transition.from == current
            && transition
                .when
                .as_ref()
                .is_none_or(|guard| guard.holds(&read))
    })
}

/// A `mux`: the input of the variant `sel` names, `absent` when `sel` is absent.
fn select(variants: &[Name], inputs: &[Value]) -> Value {
    let Some(Value::Variant(selected)) = inputs.first() else {
        return Value::Absent;
    };
    variants
        .iter()
        .position(|variant| variant == selected)
        .and_then(|position| inputs.get(position + 1))
        .cloned()
        .unwrap_or(Value::Absent)
}

/// A `compare`: ints by value, enum variants by declared order, the first the least.
fn compare(comparison: &Comparison, a: &Value, b: &Value) -> Value {
    let rank = |value: &Value| match value {
        Value::Variant(name) => comparison
            .order
            .iter()
            .position(|variant| variant == name)
            .and_then(|position| i64::try_from(position).ok()),
        Value::Int(value) => Some(*value),
        _ => None,
    };
    let (Some(a), Some(b)) = (rank(a), rank(b)) else {
        return Value::Absent;
    };
    let ordering = a.cmp(&b);
    Value::from(match comparison.op {
        Op::Eq => ordering == Ordering::Equal,
        Op::Ne => ordering != Ordering::Equal,
        Op::Lt => ordering == Ordering::Less,
        Op::Le => ordering != Ordering::Greater,
        Op::Gt => ordering == Ordering::Greater,
        Op::Ge => ordering != Ordering::Less,
    })
}

/// The value of `field` in a record; `absent` for anything else.
fn field_of(record: &Value, field: &Name) -> Value {
    match record {
        Value::Record(entries) => entries
            .iter()
            .find(|(name, _)| name == field)
            .map_or(Value::Absent, |(_, value)| value.clone()),
        _ => Value::Absent,
    }
}

/// A value of `bool` or `tri` as Kleene's truth value; `None` for any other value.
fn truth(value: &Value) -> Option<Value> {
    match value {
        Value::False | Value::True | Value::Unknown => Some(value.clone()),
        _ => None,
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

fn kleene_xor(a: &Value, b: &Value) -> Value {
    match (truth(a), truth(b)) {
        (Some(Value::Unknown), Some(_)) | (Some(_), Some(Value::Unknown)) => Value::Unknown,
        (Some(a), Some(b)) => Value::from(a != b),
        _ => Value::Absent,
    }
}
