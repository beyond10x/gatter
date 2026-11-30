//! Refusals (`spec/meta/refusals.yaml`): a word and the place at fault.

use std::fmt;

use serde::{Deserialize, Serialize};

/// A refusal word (`spec/meta/refusals.yaml`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RefusalWord {
    /// The first key is not `format` or its value is not `gatter/1`.
    UnsupportedFormat,
    /// The document does not fit the shapes of `spec/meta/documents.yaml`.
    MalformedDocument,
    /// An instance names a kind that is not declared.
    UnknownKind,
    /// A parameter is missing, unknown or not of its sort.
    InvalidParameter,
    /// An endpoint or a mutation point names an instance the composite does not have.
    UnknownInstance,
    /// An endpoint names a port that is not there.
    UnknownPort,
    /// Two or more connections drive one input.
    UnmergedFanIn,
    /// No connection drives an input.
    UndrivenInput,
    /// The type of a connection's `from` is not a subtype of the type of its `to`.
    TypeMismatch,
    /// A cycle of connections passes through no kind of latency 1 or more.
    CombinationalLoop,
    /// Exhaustive exploration needs every port and state of a finite type.
    NonFiniteType,
    /// One tick has more input combinations, or the exploration more states, than its limit.
    ExplorationTooLarge,
    /// A search's product is over the search limit.
    SearchTooLarge,
    /// The flattened circuit has more atom instances than the flatten limit.
    CircuitTooLarge,
    /// The KPIs of a document `check` admits cannot be derived or measured.
    InvalidKpi,
    /// A command that runs scenarios meets a learned node with no weights.
    UntrainedNode,
    /// Lifting cannot take a learned node's model.
    ModelRefused,
    /// A learned node's checkpoint is not one the node can take.
    CheckpointMismatch,
    /// The scenarios give a learned node no sample.
    NoTrainingData,
}

impl RefusalWord {
    /// Every word, in the order of `spec/meta/refusals.yaml`.
    pub const ALL: [RefusalWord; 19] = [
        RefusalWord::UnsupportedFormat,
        RefusalWord::MalformedDocument,
        RefusalWord::UnknownKind,
        RefusalWord::InvalidParameter,
        RefusalWord::UnknownInstance,
        RefusalWord::UnknownPort,
        RefusalWord::UnmergedFanIn,
        RefusalWord::UndrivenInput,
        RefusalWord::TypeMismatch,
        RefusalWord::CombinationalLoop,
        RefusalWord::NonFiniteType,
        RefusalWord::ExplorationTooLarge,
        RefusalWord::SearchTooLarge,
        RefusalWord::CircuitTooLarge,
        RefusalWord::InvalidKpi,
        RefusalWord::UntrainedNode,
        RefusalWord::ModelRefused,
        RefusalWord::CheckpointMismatch,
        RefusalWord::NoTrainingData,
    ];

    /// The word as documents spell it.
    pub fn as_str(self) -> &'static str {
        match self {
            RefusalWord::UnsupportedFormat => "UnsupportedFormat",
            RefusalWord::MalformedDocument => "MalformedDocument",
            RefusalWord::UnknownKind => "UnknownKind",
            RefusalWord::InvalidParameter => "InvalidParameter",
            RefusalWord::UnknownInstance => "UnknownInstance",
            RefusalWord::UnknownPort => "UnknownPort",
            RefusalWord::UnmergedFanIn => "UnmergedFanIn",
            RefusalWord::UndrivenInput => "UndrivenInput",
            RefusalWord::TypeMismatch => "TypeMismatch",
            RefusalWord::CombinationalLoop => "CombinationalLoop",
            RefusalWord::NonFiniteType => "NonFiniteType",
            RefusalWord::ExplorationTooLarge => "ExplorationTooLarge",
            RefusalWord::SearchTooLarge => "SearchTooLarge",
            RefusalWord::CircuitTooLarge => "CircuitTooLarge",
            RefusalWord::InvalidKpi => "InvalidKpi",
            RefusalWord::UntrainedNode => "UntrainedNode",
            RefusalWord::ModelRefused => "ModelRefused",
            RefusalWord::CheckpointMismatch => "CheckpointMismatch",
            RefusalWord::NoTrainingData => "NoTrainingData",
        }
    }
}

impl fmt::Display for RefusalWord {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// A command of `gatter`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Command {
    /// Reads a document and checks a composite.
    Check,
    /// Runs a document's scenarios.
    Run,
    /// Explores a composite exhaustively.
    Explore,
    /// Searches the variants of a composite, exhaustively or genetically.
    Search,
    /// Derives and measures the KPIs of a composite.
    Kpi,
    /// Trains the learned nodes of a composite through `modelspec train`.
    Learn,
}

/// A refusal: its word, the place at fault and a message for people.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Refusal {
    /// The refusal word.
    pub word: RefusalWord,
    /// The instance path at fault (`confirm/both.a`), or for a reader refusal the document key
    /// at fault (`format`, `composite.instances[2]`); `.` is the whole document.
    pub at: String,
    /// What is wrong, for people; not part of the contract.
    #[serde(skip)]
    pub detail: String,
}

impl Refusal {
    /// A refusal with `word` at `at`.
    pub fn new(word: RefusalWord, at: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            word,
            at: at.into(),
            detail: detail.into(),
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} at {}: {}", self.word, self.at, self.detail)
    }
}

impl std::error::Error for Refusal {}
