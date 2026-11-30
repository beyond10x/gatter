//! Reading a `gatter/1` document (design § 9.1, Q1; rule `read` of `spec/meta/semantics.yaml`).

mod assignment;
mod composite;
mod kind;
mod kpi_sections;
mod kpis;
mod meta;
mod nesting;
mod sections;
mod targets;
mod validate;

use serde::Deserialize;
use serde_saphyr::{MergeKeyPolicy, Options};

pub use assignment::Assignment;
pub use composite::{Composite, CompositeScenario, CompositeTick, Connection, Instance, Property};
pub use kind::{
    AbsentPolicy, ComponentKind, Contract, KindScenario, KindSignature, KindTick, OnlyFor, Opaque,
    Outcome, ParamRef, Parameter, ParameterSort, Port, PortEach, PortEntry, PortFields, Ports,
};
pub use kpi_sections::{
    FindingKind, FrontMember, GeneticExpect, GeneticParameters, GeneticSection, KpiExpect,
    KpiFinding, KpiReading, KpiSection, KpiValues,
};
pub use kpis::{KpiBetter, KpiCompose, KpiDeclaration, Measure, MuxBranch, Term};
pub use meta::{Constant, Field, Meta, RefusalEntry, Rule, Shape, TypeConstructor, Word, WordSet};
pub use sections::{
    CheckExpect, CheckSection, Edit, ExpectedPropertyFailure, ExpectedRefusal,
    ExpectedScenarioFailure, ExploreExpect, ExploreSection, MutationPoint, Obligation, PointKind,
    PropertyResult, PropertyVerdict, SearchExpect, SearchMode, SearchResultRow, SearchSection,
    Verdict,
};

use crate::node::Node;
use crate::refusal::{Refusal, RefusalWord};

/// The one format this reader reads.
pub const FORMAT: &str = "gatter/1";

/// A `gatter/1` document: exactly one of a kind declaration, a composite or a part of the
/// meta-spec.
#[derive(Clone, Debug, PartialEq)]
pub enum Document {
    /// A kind declaration.
    Kind(Box<ComponentKind>),
    /// A composite with the sections it may carry.
    Composite(Box<CompositeDocument>),
    /// A part of the meta-spec.
    Meta(Box<Meta>),
}

/// A composite document: the composite, the results its commands must give, or the refusal a
/// command must give.
#[derive(Clone, Debug, PartialEq)]
pub struct CompositeDocument {
    /// The top composite: the one `check`, `run`, `explore` and `search` are given.
    pub composite: Composite,
    /// The composites the top composite nests, each a kind that the top composite and every
    /// later entry may instantiate by its name (rule `nest`).
    pub composites: Vec<Composite>,
    /// What `check` gives.
    pub check: Option<CheckSection>,
    /// The exploration and what it gives.
    pub explore: Option<ExploreSection>,
    /// The search and what it gives.
    pub search: Option<SearchSection>,
    /// The KPI values `kpi` must give.
    pub kpi: Option<KpiSection>,
    /// The refusal a command must give; a document with it carries no `expect`.
    pub refuse: Option<ExpectedRefusal>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDocument {
    format: String,
    #[serde(default)]
    kind: Option<ComponentKind>,
    #[serde(default)]
    composite: Option<Composite>,
    #[serde(default)]
    composites: Option<Vec<Composite>>,
    #[serde(default)]
    meta: Option<Meta>,
    #[serde(default)]
    check: Option<CheckSection>,
    #[serde(default)]
    explore: Option<ExploreSection>,
    #[serde(default)]
    search: Option<SearchSection>,
    #[serde(default)]
    kpi: Option<KpiSection>,
    #[serde(default)]
    refuse: Option<ExpectedRefusal>,
}

/// Reads a whole document from YAML text. Refuses with `UnsupportedFormat` at `format` when the
/// first key is not `format: gatter/1`, then with `MalformedDocument` at the first key or list
/// item written as `null`, in document order, and then with `MalformedDocument` at the document
/// key at fault when the rest does not fit `spec/meta/documents.yaml`. So no key written as
/// `null` is ever read as a key left out.
pub fn read(text: &str) -> Result<Document, Refusal> {
    let tree: Node = parse(text)?;
    check_format(&tree)?;
    no_null(&tree)?;
    let raw: RawDocument = parse(text)?;
    let document = assemble(raw)?;
    validate::document(&document, &tree)?;
    Ok(document)
}

/// YAML 1.2 as the documents use it: only `true` and `false` are booleans, and a merge key `<<`
/// is refused, since no shape lists it.
fn options() -> Options {
    let mut options = Options::default();
    options.strict_booleans = true;
    options.merge_keys = MergeKeyPolicy::Error;
    options.with_snippet = false;
    options
}

fn parse<T: for<'de> Deserialize<'de>>(text: &str) -> Result<T, Refusal> {
    let mut path = String::from(".");
    let result = serde_saphyr::with_deserializer_from_str_with_options(text, options(), |de| {
        serde_path_to_error::deserialize(de).map_err(|error| {
            path = error.path().to_string();
            error.into_inner()
        })
    });
    result.map_err(|error| malformed(path, error.to_string()))
}

fn check_format(tree: &Node) -> Result<(), Refusal> {
    let first = tree.as_map().and_then(|entries| entries.first());
    match first {
        Some((key, Node::Str(value))) if key == "format" && value == FORMAT => Ok(()),
        Some((key, value)) if key == "format" => Err(unsupported(format!(
            "the format is {value:?}; this reader reads {FORMAT}"
        ))),
        _ => Err(unsupported(format!(
            "the first key must be `format: {FORMAT}`"
        ))),
    }
}

/// `spec/meta/documents.yaml`: a key written as `null` (`~`, or a key with no value) counts as
/// written, and `null` is no value of any shape, so the first key or list item that holds it,
/// in document order, is `MalformedDocument` there. Done once over the tree, before the shapes
/// are read, so that no optional key of any shape can read `null` as left out.
fn no_null(tree: &Node) -> Result<(), Refusal> {
    let mut pending: Vec<(&Node, String)> = vec![(tree, String::new())];
    while let Some((node, at)) = pending.pop() {
        match node {
            Node::Null => {
                return Err(malformed(
                    at,
                    "`null` is no value: a key written as `null` counts as written; write its \
                     value or leave the key out",
                ));
            }
            Node::Seq(items) => pending.extend(
                items
                    .iter()
                    .enumerate()
                    .rev()
                    .map(|(index, item)| (item, format!("{at}[{index}]"))),
            ),
            Node::Map(entries) => pending.extend(entries.iter().rev().map(|(key, value)| {
                let at = if at.is_empty() {
                    key.clone()
                } else {
                    format!("{at}.{key}")
                };
                (value, at)
            })),
            Node::Bool(_) | Node::Int(_) | Node::Float(_) | Node::Str(_) => {}
        }
    }
    Ok(())
}

fn assemble(raw: RawDocument) -> Result<Document, Refusal> {
    let RawDocument {
        format,
        kind,
        composite,
        composites,
        meta,
        check,
        explore,
        search,
        kpi,
        refuse,
    } = raw;
    if format != FORMAT {
        return Err(unsupported(format!(
            "the format is {format:?}; this reader reads {FORMAT}"
        )));
    }
    let bodies = [kind.is_some(), composite.is_some(), meta.is_some()];
    if let Some(second) = ["kind", "composite", "meta"]
        .iter()
        .zip(bodies)
        .filter(|(_, present)| *present)
        .map(|(key, _)| *key)
        .nth(1)
    {
        return Err(malformed(
            second,
            "a document holds exactly one of kind, composite and meta",
        ));
    }
    if let Some(composite) = composite {
        return Ok(Document::Composite(Box::new(CompositeDocument {
            composite,
            composites: composites.unwrap_or_default(),
            check,
            explore,
            search,
            kpi,
            refuse,
        })));
    }
    let sections = [
        ("composites", composites.is_some()),
        ("check", check.is_some()),
        ("explore", explore.is_some()),
        ("search", search.is_some()),
        ("kpi", kpi.is_some()),
        ("refuse", refuse.is_some()),
    ];
    if let Some((key, _)) = sections.iter().find(|(_, present)| *present) {
        return Err(malformed(
            *key,
            "only a composite document carries this key",
        ));
    }
    match (kind, meta) {
        (Some(kind), _) => Ok(Document::Kind(Box::new(kind))),
        (None, Some(meta)) => Ok(Document::Meta(Box::new(meta))),
        (None, None) => Err(malformed(
            ".",
            "a document holds one of kind, composite and meta",
        )),
    }
}

fn unsupported(detail: String) -> Refusal {
    Refusal::new(RefusalWord::UnsupportedFormat, "format", detail)
}

pub(crate) fn malformed(at: impl Into<String>, detail: impl Into<String>) -> Refusal {
    Refusal::new(RefusalWord::MalformedDocument, at, detail)
}
