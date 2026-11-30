//! Values by path in a given order: the states and trace ticks the kernel builds from a
//! circuit, in the order of rule `nest`, and the ones a document writes, in its order.

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};

use serde::de::{self, Deserialize, Deserializer, MapAccess, Visitor};
use serde::ser::{Serialize, SerializeMap, Serializer};

use crate::path::TraceKey;
use crate::types::Literal;

/// The values of one explored state, by the path of each atom instance with state below the
/// composite (`t/e/last`), or the input values of one tick, by input name, then the answer of
/// each opaque instance by `<path>.oracle`. It keeps the order
/// its entries were given in, and prints them in that order: the kernel gives them in the order
/// of rule `nest` (atom instances with state) or of declaration (exposed inputs), a reader in
/// the order the document writes them. Equality, order and hash are those of a map: two
/// assignments with the same entries are equal whatever their order. Each key occurs once.
#[derive(Clone, Debug, Default)]
pub struct Assignment {
    entries: Vec<(TraceKey, Literal)>,
}

impl Assignment {
    /// An assignment with no entry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets `name` to `value`. A name already present keeps its place and gets the new value,
    /// and its old value is returned; a new name is added last.
    pub fn insert(&mut self, name: impl Into<TraceKey>, value: Literal) -> Option<Literal> {
        let name = name.into();
        match self.entries.iter_mut().find(|(known, _)| *known == name) {
            Some((_, held)) => Some(std::mem::replace(held, value)),
            None => {
                self.entries.push((name, value));
                None
            }
        }
    }

    /// The value of `name`.
    pub fn get(&self, name: &str) -> Option<&Literal> {
        self.entries
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, value)| value)
    }

    /// The entries, in their order.
    pub fn iter(
        &self,
    ) -> impl DoubleEndedIterator<Item = (&TraceKey, &Literal)> + ExactSizeIterator {
        self.entries.iter().map(|(name, value)| (name, value))
    }

    /// The number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether it has no entry.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The entries by name: the form equality, order and hash read.
    fn by_name(&self) -> Vec<(&TraceKey, &Literal)> {
        let mut entries: Vec<(&TraceKey, &Literal)> = self.iter().collect();
        entries.sort();
        entries
    }
}

impl PartialEq for Assignment {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len() && self.by_name() == other.by_name()
    }
}

impl Eq for Assignment {}

impl PartialOrd for Assignment {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Assignment {
    fn cmp(&self, other: &Self) -> Ordering {
        self.by_name().cmp(&other.by_name())
    }
}

impl Hash for Assignment {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.by_name().hash(state);
    }
}

impl<K: Into<TraceKey>> FromIterator<(K, Literal)> for Assignment {
    fn from_iter<I: IntoIterator<Item = (K, Literal)>>(entries: I) -> Self {
        let mut assignment = Self::new();
        for (name, value) in entries {
            assignment.insert(name, value);
        }
        assignment
    }
}

impl Serialize for Assignment {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.len()))?;
        for (name, value) in self.iter() {
            map.serialize_entry(name, value)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Assignment {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(AssignmentVisitor)
    }
}

struct AssignmentVisitor;

impl<'de> Visitor<'de> for AssignmentVisitor {
    type Value = Assignment;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a map from names to values")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Assignment, A::Error> {
        let mut assignment = Assignment::new();
        while let Some((name, value)) = map.next_entry::<TraceKey, Literal>()? {
            if assignment.get(name.as_str()).is_some() {
                return Err(de::Error::custom(format!("`{name}` is named twice")));
            }
            assignment.insert(name, value);
        }
        Ok(assignment)
    }
}
