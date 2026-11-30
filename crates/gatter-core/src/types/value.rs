//! Values of ports and states at a tick.

use std::fmt;

use serde::{Serialize, Serializer};

use crate::name::Name;
use crate::types::Literal;

/// A value of a port or a state at a tick. A value carries no type: the type of its port or
/// state reads it. Records keep their fields in the order of their type.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Value {
    /// Nothing at this tick (rule T2); a value of every type, never inside another value.
    Absent,
    /// `false`, of `bool` and of `tri`.
    False,
    /// `true`, of `bool` and of `tri`.
    True,
    /// `unknown`, of `tri`.
    Unknown,
    /// A variant of an enum.
    Variant(Name),
    /// An integer of an `int` type.
    Int(i64),
    /// A word of `width` bits, the last bit the least significant of `word`.
    Bits {
        /// The number of bits, 1 to 64.
        width: u8,
        /// The bits.
        word: u64,
    },
    /// `none`, of an `option` type.
    None,
    /// A record: every field of its type once, in field order.
    Record(Vec<(Name, Value)>),
    /// A list of present values.
    List(Vec<Value>),
}

impl Value {
    /// The value as a document writes it.
    pub fn to_literal(&self) -> Literal {
        match self {
            Value::False => Literal::Bool(false),
            Value::True => Literal::Bool(true),
            Value::Int(value) => Literal::Int(i128::from(*value)),
            Value::Record(fields) => Literal::Record(
                fields
                    .iter()
                    .map(|(name, value)| (name.to_string(), value.to_literal()))
                    .collect(),
            ),
            Value::List(items) => Literal::List(items.iter().map(Value::to_literal).collect()),
            other => Literal::Word(other.to_string()),
        }
    }

    /// The truth of a `bool` input: `true` only for `true`, so `absent` acts as `false`.
    pub(crate) fn is_true(&self) -> bool {
        *self == Value::True
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        if value { Value::True } else { Value::False }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Absent => formatter.write_str("absent"),
            Value::False => formatter.write_str("false"),
            Value::True => formatter.write_str("true"),
            Value::Unknown => formatter.write_str("unknown"),
            Value::None => formatter.write_str("none"),
            Value::Variant(name) => formatter.write_str(name.as_str()),
            Value::Int(value) => write!(formatter, "{value}"),
            Value::Bits { width, word } => {
                let width = usize::from(*width);
                write!(formatter, "{word:0width$b}")
            }
            Value::Record(_) | Value::List(_) => self.to_literal().fmt(formatter),
        }
    }
}

impl Serialize for Value {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_literal().serialize(serializer)
    }
}
