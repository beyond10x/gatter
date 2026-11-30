//! Literals: values as a document writes them, before a type reads them.

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};

use serde::ser::{SerializeMap, SerializeSeq};
use serde::{Deserialize, Serialize, Serializer};

use crate::node::{Decimal, Node};
use crate::types::Value;

/// A value as a document writes it, before it is read against a type: a YAML boolean, an
/// integer, a decimal (an element of a tensor), a word (`unknown`, `absent`, `none`, an enum
/// variant, a bits word), a sequence (a list or a tensor) or a mapping (a record). Two record
/// literals are equal when they name the same fields with equal values, in any order
/// (`spec/meta/types.yaml`: the order of the keys does not count); equality, order and hash
/// agree.
#[derive(Clone, Debug)]
pub enum Literal {
    /// `true` or `false`.
    Bool(bool),
    /// A YAML integer.
    Int(i128),
    /// A plain YAML decimal.
    Float(Decimal),
    /// Any other scalar.
    Word(String),
    /// A sequence.
    List(Vec<Literal>),
    /// A mapping, its keys in the order given.
    Record(Vec<(String, Literal)>),
}

impl Literal {
    pub(crate) fn from_node(node: &Node) -> Result<Self, String> {
        match node {
            Node::Bool(value) => Ok(Literal::Bool(*value)),
            Node::Int(value) => Ok(Literal::Int(*value)),
            Node::Float(value) => Ok(Literal::Float(*value)),
            Node::Str(word) => Ok(Literal::Word(word.clone())),
            Node::Seq(items) => items
                .iter()
                .map(Literal::from_node)
                .collect::<Result<_, _>>()
                .map(Literal::List),
            Node::Map(entries) => entries
                .iter()
                .map(|(key, value)| Ok((key.clone(), Literal::from_node(value)?)))
                .collect::<Result<_, String>>()
                .map(Literal::Record),
            Node::Null => Err("a value is a boolean, a number, a word, a sequence or a \
                               mapping, not null"
                .to_owned()),
        }
    }

    /// Whether this literal spells `value`.
    pub fn spells(&self, value: &Value) -> bool {
        *self == value.to_literal()
    }

    fn rank(&self) -> u8 {
        match self {
            Literal::Bool(_) => 0,
            Literal::Int(_) => 1,
            Literal::Float(_) => 2,
            Literal::Word(_) => 3,
            Literal::List(_) => 4,
            Literal::Record(_) => 5,
        }
    }
}

/// A record's entries by key: the form equality, order and hash read.
fn by_key(entries: &[(String, Literal)]) -> Vec<(&String, &Literal)> {
    let mut sorted: Vec<(&String, &Literal)> = entries.iter().map(|(k, v)| (k, v)).collect();
    sorted.sort_by(|a, b| a.0.cmp(b.0));
    sorted
}

impl Ord for Literal {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Literal::Bool(a), Literal::Bool(b)) => a.cmp(b),
            (Literal::Int(a), Literal::Int(b)) => a.cmp(b),
            (Literal::Float(a), Literal::Float(b)) => a.cmp(b),
            (Literal::Word(a), Literal::Word(b)) => a.cmp(b),
            (Literal::List(a), Literal::List(b)) => a.cmp(b),
            (Literal::Record(a), Literal::Record(b)) => by_key(a).cmp(&by_key(b)),
            _ => self.rank().cmp(&other.rank()),
        }
    }
}

impl PartialOrd for Literal {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Literal {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Literal {}

impl Hash for Literal {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.rank().hash(state);
        match self {
            Literal::Bool(value) => value.hash(state),
            Literal::Int(value) => value.hash(state),
            Literal::Float(value) => value.hash(state),
            Literal::Word(word) => word.hash(state),
            Literal::List(items) => items.hash(state),
            Literal::Record(entries) => by_key(entries).hash(state),
        }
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
            Literal::Int(value) => match i64::try_from(*value) {
                Ok(small) => serializer.serialize_i64(small),
                Err(_) => serializer.serialize_i128(*value),
            },
            Literal::Float(value) => match single(*value) {
                Some(single) => serializer.serialize_f32(single),
                None => serializer.serialize_f64(value.get()),
            },
            Literal::Word(word) => serializer.serialize_str(word),
            Literal::List(items) => {
                let mut seq = serializer.serialize_seq(Some(items.len()))?;
                for item in items {
                    seq.serialize_element(item)?;
                }
                seq.end()
            }
            Literal::Record(entries) => {
                let mut map = serializer.serialize_map(Some(entries.len()))?;
                for (key, value) in entries {
                    map.serialize_entry(key, value)?;
                }
                map.end()
            }
        }
    }
}

impl fmt::Display for Literal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Literal::Bool(value) => write!(formatter, "{value}"),
            Literal::Int(value) => write!(formatter, "{value}"),
            Literal::Float(value) => match single(*value) {
                Some(single) => write!(formatter, "{single}"),
                None => write!(formatter, "{value}"),
            },
            Literal::Word(word) => formatter.write_str(word),
            Literal::List(items) => {
                let items: Vec<String> = items.iter().map(ToString::to_string).collect();
                write!(formatter, "[{}]", items.join(", "))
            }
            Literal::Record(entries) => {
                let entries: Vec<String> = entries
                    .iter()
                    .map(|(key, value)| format!("{key}: {value}"))
                    .collect();
                write!(formatter, "{{{}}}", entries.join(", "))
            }
        }
    }
}

/// The binary32 a decimal is exactly, so an `f32` element prints with the fewest digits that
/// read back as the same binary32 (`0.1`, not the binary64 spelling of its value); `None` for
/// a decimal that is no binary32.
fn single(value: Decimal) -> Option<f32> {
    let wide = value.get();
    // Exact when it reads back: a binary32 widens to binary64 without rounding.
    let narrow = wide as f32;
    (f64::from(narrow) == wide).then_some(narrow)
}
