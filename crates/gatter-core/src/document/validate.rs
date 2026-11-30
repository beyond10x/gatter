//! The checks of `spec/meta/documents.yaml` that serde's shapes do not make: names unique where
//! they must be, no port named `state`, `next` there exactly when a kind has state, and no
//! `expect` in a refusal document.

use crate::document::kind::{ComponentKind, Ports};
use crate::document::{CompositeDocument, Document, malformed};
use crate::name::Name;
use crate::refusal::Refusal;

pub(super) fn document(document: &Document) -> Result<(), Refusal> {
    match document {
        Document::Kind(kind) => kind_document(kind),
        Document::Composite(composite) => composite_document(composite),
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
                    .map(|(index, port)| (format!("kind.{key}[{index}].name"), &port.name)),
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

fn composite_document(document: &CompositeDocument) -> Result<(), Refusal> {
    let composite = &document.composite;
    let ports = [
        ("inputs", &composite.inputs),
        ("outputs", &composite.outputs),
    ]
    .into_iter()
    .flat_map(|(key, list)| {
        list.iter()
            .enumerate()
            .map(move |(index, port)| (format!("composite.{key}[{index}].name"), &port.name))
    })
    .collect();
    port_names(ports)?;
    unique(
        composite
            .instances
            .iter()
            .enumerate()
            .map(|(index, instance)| {
                (format!("composite.instances[{index}].name"), &instance.name)
            }),
    )?;
    unique(
        composite
            .scenarios
            .iter()
            .enumerate()
            .map(|(index, scenario)| {
                (format!("composite.scenarios[{index}].name"), &scenario.name)
            }),
    )?;
    unique(
        composite
            .properties
            .iter()
            .enumerate()
            .map(|(index, property)| {
                (
                    format!("composite.properties[{index}].name"),
                    &property.name,
                )
            }),
    )?;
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
    let mut seen: Vec<&Name> = Vec::new();
    for (at, name) in names {
        if seen.contains(&name) {
            return Err(malformed(at, format!("`{name}` is named twice")));
        }
        seen.push(name);
    }
    Ok(())
}
