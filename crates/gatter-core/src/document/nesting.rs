//! The entries of a document's `composites` (`spec/meta/documents.yaml`, field `composites`):
//! each a kind with no scenarios and no properties, named after no atom, no earlier entry and
//! not the top composite, and reached from the top composite; else `MalformedDocument` at
//! `composites[i]`.

use std::collections::BTreeMap;

use crate::catalog::Catalog;
use crate::document::{Composite, CompositeDocument, malformed};
use crate::refusal::Refusal;

pub(super) fn entries(document: &CompositeDocument) -> Result<(), Refusal> {
    let atoms = Catalog::atoms();
    let reached = reached(document);
    for (index, entry) in document.composites.iter().enumerate() {
        let at = format!("composites[{index}]");
        let earlier = document
            .composites
            .iter()
            .take(index)
            .any(|known| known.name == entry.name);
        let fault = if !entry.scenarios.is_empty() {
            Some("an entry of `composites` has no scenarios".to_owned())
        } else if !entry.properties.is_empty() {
            Some("an entry of `composites` has no properties".to_owned())
        } else if atoms.get(entry.name.as_str()).is_some() {
            Some(format!("`{}` is the name of an atom", entry.name))
        } else if earlier {
            Some(format!("`{}` names an earlier entry", entry.name))
        } else if entry.name == document.composite.name {
            Some(format!("`{}` is the top composite's name", entry.name))
        } else if !reached.get(index).copied().unwrap_or(false) {
            Some(format!(
                "the top composite reaches no instance of `{}`",
                entry.name
            ))
        } else {
            None
        };
        if let Some(detail) = fault {
            return Err(malformed(at, detail));
        }
    }
    Ok(())
}

/// For each entry, whether an instance names it in the top composite or in an entry the top
/// composite reaches, following names as instances write them.
fn reached(document: &CompositeDocument) -> Vec<bool> {
    let mut by_name: BTreeMap<&str, usize> = BTreeMap::new();
    for (index, entry) in document.composites.iter().enumerate() {
        by_name.entry(entry.name.as_str()).or_insert(index);
    }
    let mut reached = vec![false; document.composites.len()];
    let mut pending: Vec<&Composite> = vec![&document.composite];
    while let Some(composite) = pending.pop() {
        for instance in &composite.instances {
            let Some(&index) = by_name.get(instance.kind.as_str()) else {
                continue;
            };
            if let Some(flag) = reached.get_mut(index)
                && !*flag
            {
                *flag = true;
                if let Some(entry) = document.composites.get(index) {
                    pending.push(entry);
                }
            }
        }
    }
    reached
}
