//! Types and values of the slice (`spec/meta/types.yaml`) and compatibility rule 1.

use std::fmt;

use serde::{Deserialize, Serialize, Serializer};

use crate::name::Name;
use crate::node::Node;

/// A type of a port or a state.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Type {
    /// Two-valued logic: `false`, `true`.
    Bool,
    /// Kleene logic: `false`, `unknown`, `true`.
    Tri,
    /// A finite set of names in declared order.
    Enum(Vec<Name>),
    /// Unbounded text; not finite.
    Text,
}

/// A type constructor, as a parameter's `one_of` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TypeForm {
    /// `bool`.
    Bool,
    /// `tri`.
    Tri,
    /// `{enum: [...]}`.
    Enum,
    /// `text`.
    Text,
}

impl Type {
    /// The constructor of this type.
    pub fn form(&self) -> TypeForm {
        match self {
            Type::Bool => TypeForm::Bool,
            Type::Tri => TypeForm::Tri,
            Type::Enum(_) => TypeForm::Enum,
            Type::Text => TypeForm::Text,
        }
    }

    /// Whether exhaustive exploration admits a port of this type.
    pub fn is_finite(&self) -> bool {
        !matches!(self, Type::Text)
    }

    /// The present values of a finite type, in the order exploration enumerates them; `None`
    /// for a type that is not finite. `absent` is not among them.
    pub fn values(&self) -> Option<Vec<Value>> {
        match self {
            Type::Bool => Some(vec![Value::False, Value::True]),
            Type::Tri => Some(vec![Value::False, Value::Unknown, Value::True]),
            Type::Enum(names) => Some(names.iter().cloned().map(Value::Variant).collect()),
            Type::Text => None,
        }
    }

    /// Compatibility rule 1: inclusion of value sets.
    pub fn is_subtype_of(&self, other: &Type) -> bool {
        match (self, other) {
            (Type::Bool, Type::Bool | Type::Tri) | (Type::Tri, Type::Tri) => true,
            (Type::Text, Type::Text) => true,
            (Type::Enum(narrow), Type::Enum(wide)) => narrow.iter().all(|name| wide.contains(name)),
            _ => false,
        }
    }

    /// Whether `value` is a value of this type; `absent` is a value of every type.
    pub fn admits(&self, value: &Value) -> bool {
        match (self, value) {
            (_, Value::Absent) => true,
            (Type::Bool | Type::Tri, Value::False | Value::True) => true,
            (Type::Tri, Value::Unknown) => true,
            (Type::Enum(names), Value::Variant(name)) => names.contains(name),
            _ => false,
        }
    }

    /// Reads a literal as a value of this type.
    pub fn read(&self, literal: &Literal) -> Result<Value, String> {
        let value = match literal {
            Literal::Word(word) if word == "absent" => Some(Value::Absent),
            Literal::Bool(false) => Some(Value::False),
            Literal::Bool(true) => Some(Value::True),
            Literal::Word(word) if word == "unknown" && *self == Type::Tri => Some(Value::Unknown),
            Literal::Word(word) => match self {
                Type::Enum(names) => names
                    .iter()
                    .find(|name| *name == word.as_str())
                    .cloned()
                    .map(Value::Variant),
                _ => None,
            },
        };
        value
            .filter(|value| self.admits(value))
            .ok_or_else(|| format!("`{literal}` is no value of {self}"))
    }

    pub(crate) fn from_node(node: &Node) -> Result<Self, String> {
        if let Some(name) = node.as_str() {
            return match name {
                "bool" => Ok(Type::Bool),
                "tri" => Ok(Type::Tri),
                "text" => Ok(Type::Text),
                other => Err(format!(
                    "`{other}` is no type; the types are bool, tri, text and {{enum: [...]}}"
                )),
            };
        }
        match node.single_entry() {
            Some(("enum", names)) => enum_names(names).map(Type::Enum),
            _ => Err(format!(
                "a type is bool, tri, text or {{enum: [<name>, ...]}}, not {}",
                node.shape()
            )),
        }
    }
}

fn enum_names(node: &Node) -> Result<Vec<Name>, String> {
    let items = node
        .as_seq()
        .ok_or_else(|| "an enum lists its names".to_owned())?;
    if items.is_empty() {
        return Err("an enum has at least one name".to_owned());
    }
    let mut names: Vec<Name> = Vec::with_capacity(items.len());
    for item in items {
        let text = item
            .as_str()
            .ok_or_else(|| format!("an enum name is a string, not {}", item.shape()))?;
        let name = Name::new(text)?;
        if name == "absent" {
            return Err("an enum variant is never named `absent`".to_owned());
        }
        if names.contains(&name) {
            return Err(format!("the enum names `{name}` twice"));
        }
        names.push(name);
    }
    Ok(names)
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
            Type::Enum(names) => {
                let names: Vec<&str> = names.iter().map(Name::as_str).collect();
                write!(formatter, "{{enum: [{}]}}", names.join(", "))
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

/// A value of a port or a state at a tick.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Value {
    /// Nothing at this tick (rule T2); a value of every type.
    Absent,
    /// `false`, of `bool` and of `tri`.
    False,
    /// `true`, of `bool` and of `tri`.
    True,
    /// `unknown`, of `tri`.
    Unknown,
    /// A variant of an enum.
    Variant(Name),
}

impl Value {
    /// The value as a document writes it.
    pub fn to_literal(&self) -> Literal {
        match self {
            Value::False => Literal::Bool(false),
            Value::True => Literal::Bool(true),
            other => Literal::Word(other.to_string()),
        }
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
            Value::Variant(name) => formatter.write_str(name.as_str()),
        }
    }
}

impl Serialize for Value {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_literal().serialize(serializer)
    }
}

/// A value as a document writes it, before it is read against a type: a YAML boolean or a
/// word (`unknown`, `absent`, an enum variant).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Literal {
    /// `true` or `false`.
    Bool(bool),
    /// Any other spelling.
    Word(String),
}

impl Literal {
    pub(crate) fn from_node(node: &Node) -> Result<Self, String> {
        match node {
            Node::Bool(value) => Ok(Literal::Bool(*value)),
            Node::Str(word) => Ok(Literal::Word(word.clone())),
            other => Err(format!(
                "a value is a boolean or a word, not {}",
                other.shape()
            )),
        }
    }

    /// Whether this literal spells `value`.
    pub fn spells(&self, value: &Value) -> bool {
        *self == value.to_literal()
    }
}

impl<'de> Deserialize<'de> for Literal {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let node = Node::deserialize(deserializer)?;
        Literal::from_node(&node).map_err(serde::de::Error::custom)
    }
}

impl Serialize for Literal {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Literal::Bool(value) => serializer.serialize_bool(*value),
            Literal::Word(word) => serializer.serialize_str(word),
        }
    }
}

impl fmt::Display for Literal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Literal::Bool(value) => write!(formatter, "{value}"),
            Literal::Word(word) => formatter.write_str(word),
        }
    }
}
