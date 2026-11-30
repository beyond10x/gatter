//! Parts of the meta-spec (`spec/meta/documents.yaml`, shapes `meta` to `rule`).

use serde::Deserialize;

use crate::name::Name;
use crate::refusal::Command;

/// A part of the meta-spec (design § 3.7).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Meta {
    /// Its name.
    pub name: Name,
    /// What it declares.
    pub summary: String,
    /// Document shapes.
    #[serde(default)]
    pub shapes: Vec<Shape>,
    /// Closed word sets.
    #[serde(default)]
    pub words: Vec<WordSet>,
    /// Type constructors.
    #[serde(default)]
    pub types: Vec<TypeConstructor>,
    /// Kernel constants.
    #[serde(default)]
    pub constants: Vec<Constant>,
    /// Refusal words.
    #[serde(default)]
    pub refusals: Vec<RefusalEntry>,
    /// Evaluation rules.
    #[serde(default)]
    pub rules: Vec<Rule>,
}

/// A document shape.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shape {
    /// Its name.
    pub name: Name,
    /// What it is.
    pub summary: String,
    /// Its keys; empty for a leaf.
    pub fields: Vec<Field>,
}

/// A key of a shape.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    /// The key.
    pub name: Name,
    /// Its shape.
    pub of: String,
    /// Whether it must be present.
    #[serde(deserialize_with = "crate::plain::boolean")]
    pub required: bool,
    /// What it holds.
    pub summary: String,
}

/// A closed word set.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WordSet {
    /// The set's name, as in `word<set>`.
    pub set: Name,
    /// What it decides.
    pub summary: String,
    /// Its words.
    pub words: Vec<Word>,
}

/// One word of a set.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Word {
    /// The word.
    pub word: String,
    /// What it means.
    pub summary: String,
}

/// A type constructor.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeConstructor {
    /// The constructor.
    pub name: Name,
    /// What it is.
    pub summary: String,
    /// How a document writes a type of it.
    pub form: String,
    /// Whether exhaustive exploration admits a port of it.
    #[serde(deserialize_with = "crate::plain::boolean")]
    pub finite: bool,
    /// Its values, in the order exploration enumerates them.
    pub values: String,
    /// When a type of it is a subtype of another (rule 1).
    pub subtype: String,
}

/// A kernel constant.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Constant {
    /// Its name.
    pub name: Name,
    /// Its value.
    #[serde(deserialize_with = "crate::plain::integer")]
    pub value: u64,
    /// What it bounds.
    pub summary: String,
}

/// A refusal word as the meta-spec declares it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RefusalEntry {
    /// The word.
    pub word: String,
    /// The commands that give it.
    pub commands: Vec<Command>,
    /// The rule it enforces.
    pub rule: String,
    /// The path it names.
    pub at: String,
    /// What is wrong.
    pub summary: String,
}

/// An evaluation rule.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// Its name.
    pub name: Name,
    /// The rule.
    pub text: String,
}
