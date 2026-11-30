//! The state of a circuit: one value per instance with state.

use crate::types::Value;

static ABSENT: Value = Value::Absent;

/// The state of a circuit between ticks: one value per instance with state, in declaration
/// order ([`crate::Circuit::stateful`]).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct State(Vec<Value>);

impl State {
    /// A state with these values, one per instance with state.
    pub fn new(values: Vec<Value>) -> Self {
        Self(values)
    }

    /// The values, one per instance with state.
    pub fn values(&self) -> &[Value] {
        &self.0
    }

    /// The value of state slot `slot`; `absent` for a slot the state does not have.
    pub fn get(&self, slot: usize) -> &Value {
        self.0.get(slot).unwrap_or(&ABSENT)
    }

    /// The values, one per instance with state.
    pub fn into_values(self) -> Vec<Value> {
        self.0
    }
}
