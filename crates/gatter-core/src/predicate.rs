//! Predicates (`spec/meta/documents.yaml`, shape `predicate`): fsm guards, assumptions and
//! property invariants.

use serde::{Deserialize, Serialize};

use crate::node::Node;
use crate::types::{Literal, Type, Value};

/// A two-valued test over referenced values, as a document writes it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Predicate {
    /// True when every one is; `{all: []}` is true.
    All(Vec<Predicate>),
    /// True when one is.
    Any(Vec<Predicate>),
    /// The negation.
    Not(Box<Predicate>),
    /// True when the referenced value equals the value; `absent` equals only `absent`.
    Eq(String, Literal),
    /// The negation of `eq`.
    Ne(String, Literal),
}

impl Predicate {
    pub(crate) fn from_node(node: &Node) -> Result<Self, String> {
        let (key, body) = node.single_entry().ok_or_else(|| {
            "a predicate is a mapping with one key: all, any, not, eq or ne".to_owned()
        })?;
        match key {
            "all" | "any" => {
                let items = body
                    .as_seq()
                    .ok_or_else(|| format!("`{key}` lists predicates"))?;
                let items = items
                    .iter()
                    .map(Predicate::from_node)
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(if key == "all" {
                    Predicate::All(items)
                } else {
                    Predicate::Any(items)
                })
            }
            "not" => Predicate::from_node(body).map(|inner| Predicate::Not(Box::new(inner))),
            "eq" | "ne" => {
                let pair = body
                    .as_seq()
                    .ok_or_else(|| format!("`{key}` is [<reference>, <value>]"))?;
                let [reference, value] = pair else {
                    return Err(format!("`{key}` is [<reference>, <value>]"));
                };
                let reference = reference
                    .as_str()
                    .ok_or_else(|| format!("the reference of `{key}` is a string"))?
                    .to_owned();
                let value = Literal::from_node(value)?;
                Ok(if key == "eq" {
                    Predicate::Eq(reference, value)
                } else {
                    Predicate::Ne(reference, value)
                })
            }
            other => Err(format!(
                "`{other}` is no predicate; the forms are all, any, not, eq and ne"
            )),
        }
    }

    /// Every reference the predicate reads, in document order.
    pub fn references(&self) -> Vec<&str> {
        let mut found = Vec::new();
        self.collect_references(&mut found);
        found
    }

    fn collect_references<'a>(&'a self, found: &mut Vec<&'a str>) {
        match self {
            Predicate::All(items) | Predicate::Any(items) => {
                items.iter().for_each(|item| item.collect_references(found));
            }
            Predicate::Not(inner) => inner.collect_references(found),
            Predicate::Eq(reference, _) | Predicate::Ne(reference, _) => found.push(reference),
        }
    }

    /// Resolves every reference with `resolve`, which gives the place it reads and that place's
    /// type, and reads every value against that type.
    pub fn bind<R>(
        &self,
        resolve: &dyn Fn(&str) -> Option<(R, Type)>,
    ) -> Result<BoundPredicate<R>, String> {
        let bind_all = |items: &[Predicate]| {
            items
                .iter()
                .map(|item| item.bind(resolve))
                .collect::<Result<Vec<_>, _>>()
        };
        let bind_test = |reference: &str, literal: &Literal| {
            let (place, ty) =
                resolve(reference).ok_or_else(|| format!("`{reference}` names nothing here"))?;
            let value = ty
                .read(literal)
                .map_err(|message| format!("{message} (the type of `{reference}`)"))?;
            Ok::<_, String>((place, value))
        };
        Ok(match self {
            Predicate::All(items) => BoundPredicate::All(bind_all(items)?),
            Predicate::Any(items) => BoundPredicate::Any(bind_all(items)?),
            Predicate::Not(inner) => BoundPredicate::Not(Box::new(inner.bind(resolve)?)),
            Predicate::Eq(reference, literal) => {
                let (place, value) = bind_test(reference, literal)?;
                BoundPredicate::Eq(place, value)
            }
            Predicate::Ne(reference, literal) => {
                let (place, value) = bind_test(reference, literal)?;
                BoundPredicate::Ne(place, value)
            }
        })
    }
}

impl<'de> Deserialize<'de> for Predicate {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let node = Node::deserialize(deserializer)?;
        Predicate::from_node(&node).map_err(serde::de::Error::custom)
    }
}

/// A predicate whose references are resolved to places `R` and whose values are typed.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum BoundPredicate<R> {
    /// True when every one is.
    All(Vec<BoundPredicate<R>>),
    /// True when one is.
    Any(Vec<BoundPredicate<R>>),
    /// The negation.
    Not(Box<BoundPredicate<R>>),
    /// True when the place holds the value.
    Eq(R, Value),
    /// True when the place does not hold the value.
    Ne(R, Value),
}

impl<R> BoundPredicate<R> {
    /// Evaluates the predicate, reading each place with `read`.
    pub fn holds<'v>(&self, read: &dyn Fn(&R) -> &'v Value) -> bool {
        match self {
            BoundPredicate::All(items) => items.iter().all(|item| item.holds(read)),
            BoundPredicate::Any(items) => items.iter().any(|item| item.holds(read)),
            BoundPredicate::Not(inner) => !inner.holds(read),
            BoundPredicate::Eq(place, value) => read(place) == value,
            BoundPredicate::Ne(place, value) => read(place) != value,
        }
    }

    /// The number of its tests, `eq` and `ne`, at every depth: the size of a guard.
    pub fn tests(&self) -> usize {
        match self {
            BoundPredicate::All(items) | BoundPredicate::Any(items) => {
                items.iter().map(BoundPredicate::tests).sum()
            }
            BoundPredicate::Not(inner) => inner.tests(),
            BoundPredicate::Eq(..) | BoundPredicate::Ne(..) => 1,
        }
    }
}
