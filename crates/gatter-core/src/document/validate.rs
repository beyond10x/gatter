//! The checks of `spec/meta/documents.yaml` that serde's shapes do not make: names unique where
//! they must be, no port named `state`, `next` there exactly when a kind has state, and no
//! `expect` in a refusal document; and the rules of a document's `composites` (`nesting`).

use std::collections::BTreeSet;

use crate::document::kind::{ComponentKind, ParameterSort, PortEntry, Ports};
use crate::document::{Composite, CompositeDocument, Document, malformed, nesting};
use crate::name::Name;
use crate::node::Node;
use crate::refusal::Refusal;

/// The checks of `document`, read from `tree`, the same text read without its meaning: rule
/// `entries` counts a key of an entry by its being written.
pub(super) fn document(document: &Document, tree: &Node) -> Result<(), Refusal> {
    match document {
        Document::Kind(kind) => kind_document(kind),
        Document::Composite(composite) => composite_document(composite, tree),
        Document::Meta(_) => Ok(()),
    }
}

fn kind_document(kind: &ComponentKind) -> Result<(), Refusal> {
    let mut ports: Vec<(String, &Name)> = Vec::new();
    for (key, list) in [("inputs", &kind.inputs), ("outputs", &kind.outputs)] {
        if let Ports::List(list) = list {
            ports.extend(
                list.iter()
                    .enumerate()
                    .filter_map(|(index, entry)| match entry {
                        PortEntry::Port(port) => {
                            Some((format!("kind.{key}[{index}].name"), &port.name))
                        }
                        PortEntry::Each(_) | PortEntry::Fields(_) => None,
                    }),
            );
        }
    }
    port_names(ports)?;
    unique(
        kind.parameters
            .iter()
            .enumerate()
            .map(|(index, parameter)| (format!("kind.parameters[{index}].name"), &parameter.name)),
    )?;
    for (index, parameter) in kind.parameters.iter().enumerate() {
        if (parameter.sort == ParameterSort::Word) != parameter.words.is_some() {
            return Err(malformed(
                format!("kind.parameters[{index}].words"),
                "a parameter of sort `word`, and only one, lists its `words`",
            ));
        }
    }
    unique(
        kind.scenarios
            .iter()
            .enumerate()
            .map(|(index, scenario)| (format!("kind.scenarios[{index}].name"), &scenario.name)),
    )?;
    let has_state = kind.contract.state.is_some();
    for (index, scenario) in kind.scenarios.iter().enumerate() {
        for (tick, step) in scenario.ticks.iter().enumerate() {
            let at = format!("kind.scenarios[{index}].ticks[{tick}]");
            match (has_state, step.next.is_some()) {
                (true, false) => return Err(malformed(at, "a kind with state states `next`")),
                (false, true) => {
                    return Err(malformed(
                        format!("{at}.next"),
                        "a kind without state has no `next`",
                    ));
                }
                _ => {}
            }
        }
    }
    Ok(())
}

fn composite_document(document: &CompositeDocument, tree: &Node) -> Result<(), Refusal> {
    composite_shape(&document.composite, "composite")?;
    for (index, entry) in document.composites.iter().enumerate() {
        composite_shape(entry, &format!("composites[{index}]"))?;
    }
    nesting::entries(document, tree)?;
    if let Some(search) = &document.search {
        unique(
            search
                .points
                .iter()
                .enumerate()
                .map(|(index, point)| (format!("search.points[{index}].name"), &point.name)),
        )?;
    }
    if document.refuse.is_some() {
        refusal_document(document)?;
    }
    Ok(())
}

/// Names unique where they must be and no port named `state`, in a composite at `key`.
fn composite_shape(composite: &Composite, key: &str) -> Result<(), Refusal> {
    let ports = [
        ("inputs", &composite.inputs),
        ("outputs", &composite.outputs),
    ]
    .into_iter()
    .flat_map(|(side, list)| {
        list.iter()
            .enumerate()
            .map(move |(index, port)| (format!("{key}.{side}[{index}].name"), &port.name))
    })
    .collect();
    port_names(ports)?;
    unique(
        composite
            .instances
            .iter()
            .enumerate()
            .map(|(index, instance)| (format!("{key}.instances[{index}].name"), &instance.name)),
    )?;
    unique(
        composite
            .scenarios
            .iter()
            .enumerate()
            .map(|(index, scenario)| (format!("{key}.scenarios[{index}].name"), &scenario.name)),
    )?;
    unique(
        composite
            .properties
            .iter()
            .enumerate()
            .map(|(index, property)| (format!("{key}.properties[{index}].name"), &property.name)),
    )?;
    Ok(())
}

fn refusal_document(document: &CompositeDocument) -> Result<(), Refusal> {
    let expect_in_refusal = "a refusal document carries no `expect`";
    if document.check.is_some() {
        return Err(malformed("check", expect_in_refusal));
    }
    if document
        .explore
        .as_ref()
        .is_some_and(|explore| explore.expect.is_some())
    {
        return Err(malformed("explore.expect", expect_in_refusal));
    }
    if document
        .search
        .as_ref()
        .is_some_and(|search| search.expect.is_some())
    {
        return Err(malformed("search.expect", expect_in_refusal));
    }
    Ok(())
}

fn port_names(ports: Vec<(String, &Name)>) -> Result<(), Refusal> {
    if let Some((at, _)) = ports.iter().find(|(_, name)| **name == "state") {
        return Err(malformed(at.clone(), "a port is never named `state`"));
    }
    unique(ports)
}

fn unique<'a>(names: impl IntoIterator<Item = (String, &'a Name)>) -> Result<(), Refusal> {
    let mut seen: BTreeSet<&Name> = BTreeSet::new();
    for (at, name) in names {
        if !seen.insert(name) {
            return Err(malformed(at, format!("`{name}` is named twice")));
        }
    }
    Ok(())
}
