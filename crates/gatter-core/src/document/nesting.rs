//! The entries of a document's `composites` (rule `entries` of `spec/meta/semantics.yaml`):
//! each a kind with no `scenarios`, `properties` or `kpis` key, with a `structure` exactly when
//! the top composite has a `kpis` key, named after no atom, no earlier entry and not the top
//! composite, and reached from the top composite; else `MalformedDocument` at
//! `composites[i].scenarios`, `composites[i].properties`, `composites[i].kpis`,
//! `composites[i].structure`, `composite.kpis` or `composites[i]`.

use std::collections::BTreeMap;

use crate::catalog::Catalog;
use crate::document::{Composite, CompositeDocument, PointKind, malformed};
use crate::node::Node;
use crate::refusal::Refusal;

/// Holds the entries of `document` to rule `entries`, in declaration order, the checks of one
/// entry in the rule's order; `tree` is the document as written, where a key counts by being
/// there, an empty list included.
pub(super) fn entries(document: &CompositeDocument, tree: &Node) -> Result<(), Refusal> {
    let atoms = Catalog::atoms();
    let reached = reached(document);
    let written = written(tree);
    let top_kpis = top_writes_kpis(tree);
    for (index, entry) in document.composites.iter().enumerate() {
        let at = format!("composites[{index}]");
        let keys = written.get(index).copied().unwrap_or_default();
        if keys.scenarios {
            return Err(malformed(
                format!("{at}.scenarios"),
                "an entry of `composites` has no `scenarios` key, not even an empty one",
            ));
        }
        if keys.properties {
            return Err(malformed(
                format!("{at}.properties"),
                "an entry of `composites` has no `properties` key, not even an empty one",
            ));
        }
        if keys.kpis {
            return Err(malformed(
                format!("{at}.kpis"),
                "an entry of `composites` has no `kpis` key, not even an empty one: KPIs are the \
                 top composite's",
            ));
        }
        match (entry.structure.is_some(), top_kpis) {
            (true, false) => {
                return Err(malformed(
                    format!("{at}.structure"),
                    "a `structure` is there exactly when the top composite has a `kpis` key, \
                     which it has not",
                ));
            }
            (false, true) => {
                return Err(malformed(
                    "composite.kpis",
                    format!(
                        "a `structure` is there exactly when the top composite has a `kpis` \
                         key, and the entry `{}` has none",
                        entry.name
                    ),
                ));
            }
            _ => {}
        }
        let earlier = document
            .composites
            .iter()
            .take(index)
            .any(|known| known.name == entry.name);
        let fault = if atoms.get(entry.name.as_str()).is_some() {
            Some(format!("`{}` is the name of an atom", entry.name))
        } else if earlier {
            Some(format!("`{}` names an earlier entry", entry.name))
        } else if entry.name == document.composite.name {
            Some(format!("`{}` is the top composite's name", entry.name))
        } else if !reached.get(index).copied().unwrap_or(false) {
            Some(format!(
                "the top composite reaches no instance and no kind point value names `{}`",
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

/// The keys of one entry that rule `entries` refuses by their being written.
#[derive(Clone, Copy, Debug, Default)]
struct Written {
    scenarios: bool,
    properties: bool,
    kpis: bool,
}

/// Whether the top composite of `tree` writes a `kpis` key, `kpis: []` included: a `structure`
/// is there exactly when it does (shape `composite`, key `structure`).
pub(super) fn top_writes_kpis(tree: &Node) -> bool {
    tree.as_map()
        .and_then(|keys| keys.iter().find(|(key, _)| key == "composite"))
        .and_then(|(_, composite)| composite.as_map())
        .is_some_and(|keys| keys.iter().any(|(key, _)| key == "kpis"))
}

/// Per entry of `composites` in `tree`, the refused keys it writes.
fn written(tree: &Node) -> Vec<Written> {
    let entries = tree
        .as_map()
        .and_then(|keys| keys.iter().find(|(key, _)| key == "composites"))
        .and_then(|(_, value)| value.as_seq())
        .unwrap_or_default();
    entries
        .iter()
        .map(|entry| {
            let has = |name: &str| {
                entry
                    .as_map()
                    .is_some_and(|keys| keys.iter().any(|(key, _)| key == name))
            };
            Written {
                scenarios: has("scenarios"),
                properties: has("properties"),
                kpis: has("kpis"),
            }
        })
        .collect()
}

/// For each entry, whether the top composite reaches it: an instance of the top composite or a
/// value of a `kind` point of the search names it, or an instance of an entry it reaches does;
/// names are followed as written.
fn reached(document: &CompositeDocument) -> Vec<bool> {
    let mut by_name: BTreeMap<&str, usize> = BTreeMap::new();
    for (index, entry) in document.composites.iter().enumerate() {
        by_name.entry(entry.name.as_str()).or_insert(index);
    }
    let mut reached = vec![false; document.composites.len()];
    let mut pending: Vec<usize> = Vec::new();
    let mut reach = |name: &str, pending: &mut Vec<usize>| {
        let Some(&index) = by_name.get(name) else {
            return;
        };
        if let Some(flag) = reached.get_mut(index)
            && !*flag
        {
            *flag = true;
            pending.push(index);
        }
    };
    for instance in &document.composite.instances {
        reach(instance.kind.as_str(), &mut pending);
    }
    let points = document.search.iter().flat_map(|search| &search.points);
    for point in points.filter(|point| point.point == PointKind::Kind) {
        for value in &point.values {
            reach(value, &mut pending);
        }
    }
    while let Some(index) = pending.pop() {
        let instances = document
            .composites
            .get(index)
            .map_or(&[][..], |entry: &Composite| entry.instances.as_slice());
        for instance in instances {
            reach(instance.kind.as_str(), &mut pending);
        }
    }
    reached
}
