//! Types (`spec/meta/types.yaml`): their forms, compatibility rule 1, finiteness, and the
//! values and literals of [`value`] and [`literal`].

mod enumerate;
mod literal;
mod parse;
mod read;
mod tensor;
mod value;

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::name::Name;
use crate::node::Node;

pub use literal::Literal;
pub(crate) use parse::enum_names;
pub use tensor::{Dtype, TENSOR_DIM_LIMIT, TENSOR_RANK_LIMIT, Tensor, TensorType};
pub use value::Value;

/// A type of a port or a state.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Type {
    /// Two-valued logic: `false`, `true`.
    Bool,
    /// Kleene logic: `false`, `unknown`, `true`.
    Tri,
    /// A bounded integer from `lo` to `hi`, both included.
    Int {
        /// The least value.
        lo: i64,
        /// The greatest value.
        hi: i64,
    },
    /// A finite set of names in declared order.
    Enum(Vec<Name>),
    /// A word of this many bits, 1 to 64.
    Bits(u8),
    /// Named fields in declared order; at least one, no name twice.
    Record(Vec<RecordField>),
    /// `none`, or a value of the held type, which is no option.
    Option(Box<Type>),
    /// A sequence of at most `max` present values of the element type.
    List(Box<Type>, u64),
    /// Unbounded text; not finite.
    Text,
    /// Unbounded bytes; not finite.
    Bytes,
    /// A dense array of one dtype and one fixed shape; not finite.
    Tensor(TensorType),
}

/// One field of a `record` type.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RecordField {
    /// Unique in the record.
    pub name: Name,
    /// Its type; a field of an `option` type is not required (rule 1).
    pub ty: Type,
}

/// A type constructor, as a parameter's `one_of` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TypeForm {
    /// `bool`.
    Bool,
    /// `tri`.
    Tri,
    /// `{int: [lo, hi]}`.
    Int,
    /// `{enum: [...]}`.
    Enum,
    /// `{bits: n}`.
    Bits,
    /// `{record: [...]}`.
    Record,
    /// `{option: T}`.
    Option,
    /// `{list: [T, max]}`.
    List,
    /// `text`.
    Text,
    /// `bytes`.
    Bytes,
    /// `{tensor: [dtype, [dim, ...]]}`.
    Tensor,
}

impl Type {
    /// The constructor of this type.
    pub fn form(&self) -> TypeForm {
        match self {
            Type::Bool => TypeForm::Bool,
            Type::Tri => TypeForm::Tri,
            Type::Int { .. } => TypeForm::Int,
            Type::Enum(_) => TypeForm::Enum,
            Type::Bits(_) => TypeForm::Bits,
            Type::Record(_) => TypeForm::Record,
            Type::Option(_) => TypeForm::Option,
            Type::List(..) => TypeForm::List,
            Type::Text => TypeForm::Text,
            Type::Bytes => TypeForm::Bytes,
            Type::Tensor(_) => TypeForm::Tensor,
        }
    }

    /// Whether exhaustive exploration admits a port of this type: `list`, `text`, `bytes` and
    /// `tensor` are not finite, nor a `record` or `option` that holds one of them.
    pub fn is_finite(&self) -> bool {
        self.finite_with(false)
    }

    /// Whether this type is finite once every `tensor` in it counts as finite: rule `explore`
    /// binds the finiteness of a tensor to the exposed inputs and to state only, so a tensor on
    /// a wire inside a circuit or on an exposed output is not enumerated and not refused.
    pub fn is_finite_but_tensors(&self) -> bool {
        self.finite_with(true)
    }

    fn finite_with(&self, tensors: bool) -> bool {
        match self {
            Type::Bool | Type::Tri | Type::Int { .. } | Type::Enum(_) | Type::Bits(_) => true,
            Type::Record(fields) => fields.iter().all(|field| field.ty.finite_with(tensors)),
            Type::Option(held) => held.finite_with(tensors),
            Type::List(..) | Type::Text | Type::Bytes => false,
            Type::Tensor(_) => tensors,
        }
    }

    /// Compatibility rule 1: inclusion of value sets, per constructor as
    /// `spec/meta/types.yaml` states it.
    pub fn is_subtype_of(&self, other: &Type) -> bool {
        match (self, other) {
            (Type::Option(narrow), Type::Option(wide)) => narrow.is_subtype_of(wide),
            (Type::Option(_), _) => false,
            (narrow, Type::Option(wide)) => narrow.is_subtype_of(wide),
            (Type::Bool, Type::Bool | Type::Tri) | (Type::Tri, Type::Tri) => true,
            (Type::Text, Type::Text) | (Type::Bytes, Type::Bytes) => true,
            (Type::Int { lo: a, hi: b }, Type::Int { lo: c, hi: d }) => c <= a && b <= d,
            (Type::Enum(narrow), Type::Enum(wide)) => narrow.iter().all(|name| wide.contains(name)),
            (Type::Bits(narrow), Type::Bits(wide)) => narrow == wide,
            (Type::Tensor(narrow), Type::Tensor(wide)) => narrow == wide,
            (Type::Record(narrow), Type::Record(wide)) => record_subtype(narrow, wide),
            (Type::List(narrow, m), Type::List(wide, n)) => m <= n && narrow.is_subtype_of(wide),
            _ => false,
        }
    }

    pub(crate) fn from_node(node: &Node) -> Result<Self, String> {
        parse::type_of(node)
    }

    /// The fields of a record type; empty for any other type.
    pub fn fields(&self) -> &[RecordField] {
        match self {
            Type::Record(fields) => fields,
            _ => &[],
        }
    }
}

/// A record with every required field of `wide`, each field the two share of a subtype.
fn record_subtype(narrow: &[RecordField], wide: &[RecordField]) -> bool {
    wide.iter().all(
        |field| match narrow.iter().find(|candidate| candidate.name == field.name) {
            Some(own) => own.ty.is_subtype_of(&field.ty),
            None => matches!(field.ty, Type::Option(_)),
        },
    )
}

impl<'de> Deserialize<'de> for Type {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let node = Node::deserialize(deserializer)?;
        Type::from_node(&node).map_err(serde::de::Error::custom)
    }
}

impl fmt::Display for Type {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::Bool => formatter.write_str("bool"),
            Type::Tri => formatter.write_str("tri"),
            Type::Text => formatter.write_str("text"),
            Type::Bytes => formatter.write_str("bytes"),
            Type::Tensor(tensor) => tensor.fmt(formatter),
            Type::Int { lo, hi } => write!(formatter, "{{int: [{lo}, {hi}]}}"),
            Type::Bits(width) => write!(formatter, "{{bits: {width}}}"),
            Type::Option(held) => write!(formatter, "{{option: {held}}}"),
            Type::List(element, max) => write!(formatter, "{{list: [{element}, {max}]}}"),
            Type::Enum(names) => {
                let names: Vec<&str> = names.iter().map(Name::as_str).collect();
                write!(formatter, "{{enum: [{}]}}", names.join(", "))
            }
            Type::Record(fields) => {
                let fields: Vec<String> = fields
                    .iter()
                    .map(|field| format!("{{name: {}, type: {}}}", field.name, field.ty))
                    .collect();
                write!(formatter, "{{record: [{}]}}", fields.join(", "))
            }
        }
    }
}

/// A type as a kind declaration writes it: a type, or `{param: <name>}`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TypeExpr {
    /// A type written out.
    Type(Type),
    /// The type a parameter of sort `type` holds, or the enum of the names a parameter of sort
    /// `states` holds.
    Param(Name),
}

impl TypeExpr {
    pub(crate) fn from_node(node: &Node) -> Result<Self, String> {
        match node.single_entry() {
            Some(("param", name)) => {
                let text = name
                    .as_str()
                    .ok_or_else(|| "`param` names a parameter".to_owned())?;
                Name::new(text).map(TypeExpr::Param)
            }
            _ => Type::from_node(node).map(TypeExpr::Type),
        }
    }
}

impl<'de> Deserialize<'de> for TypeExpr {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let node = Node::deserialize(deserializer)?;
        TypeExpr::from_node(&node).map_err(serde::de::Error::custom)
    }
}
