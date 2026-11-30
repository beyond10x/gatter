//! Values of ports and states at a tick.

use std::fmt;

use serde::{Serialize, Serializer};

use crate::name::Name;
use crate::node::Decimal;
use crate::types::{Dtype, Literal, Tensor};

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
    /// A tensor of a `tensor` type.
    Tensor(Tensor),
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
            Value::Tensor(tensor) => tensor_literal(tensor),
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
            Value::Record(_) | Value::List(_) | Value::Tensor(_) => {
                self.to_literal().fmt(formatter)
            }
        }
    }
}

impl Serialize for Value {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_literal().serialize(serializer)
    }
}

/// A tensor as a document writes it: a sequence nested once per dimension, outermost first,
/// the innermost holding numbers (`spec/meta/types.yaml`, type `tensor`).
fn tensor_literal(tensor: &Tensor) -> Literal {
    let elements: Vec<Literal> = match tensor.dtype() {
        Dtype::F32 => tensor
            .f32_elements()
            .into_iter()
            .map(|element| Literal::Float(Decimal::new(f64::from(element))))
            .collect(),
        Dtype::I32 => tensor
            .i32_elements()
            .iter()
            .map(|element| Literal::Int(i128::from(*element)))
            .collect(),
    };
    nest(&elements, tensor.dims())
}

/// `elements`, row-major, as a sequence nested once per dimension of `dims`.
fn nest(elements: &[Literal], dims: &[u32]) -> Literal {
    match dims.split_first() {
        None => elements
            .first()
            .cloned()
            .unwrap_or(Literal::List(Vec::new())),
        Some((_, [])) => Literal::List(elements.to_vec()),
        Some((outer, inner)) => {
            let rows = usize::try_from(*outer).unwrap_or(usize::MAX).max(1);
            let row = (elements.len() / rows).max(1);
            Literal::List(
                elements
                    .chunks(row)
                    .map(|chunk| nest(chunk, inner))
                    .collect(),
            )
        }
    }
}
