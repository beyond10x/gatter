//! Rule `flatten`: the number of atom instances a circuit flattens to, counted per composite
//! without flattening, and `CircuitTooLarge` for the first composite whose count passes
//! [`FLATTEN_LIMIT`]. A document that doubles per level costs one count per instance it writes.

use std::collections::BTreeMap;

use crate::catalog::Catalog;
use crate::check::Steps;
use crate::constants::FLATTEN_LIMIT;
use crate::document::Composite;
use crate::refusal::{Refusal, RefusalWord};

/// The flattened sizes of the composites of a catalog and of one top composite, each at most
/// [`FLATTEN_LIMIT`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sizes {
    entries: Vec<u64>,
    first: BTreeMap<String, usize>,
    top: u64,
}

impl Sizes {
    /// The sizes of rule `flatten` over the composites of `catalog`, in their order, then
    /// `composite`, the top; `CircuitTooLarge` at the name of the first whose size passes
    /// [`FLATTEN_LIMIT`].
    pub fn of(catalog: &Catalog, composite: &Composite) -> Result<Self, Refusal> {
        Self::counted(catalog, composite, &mut Steps::default())
    }

    pub(crate) fn counted(
        catalog: &Catalog,
        composite: &Composite,
        steps: &mut Steps,
    ) -> Result<Self, Refusal> {
        let composites = catalog.composites();
        let mut sizes = Self {
            entries: Vec::with_capacity(composites.len()),
            first: BTreeMap::new(),
            top: 0,
        };
        for (index, entry) in composites.iter().enumerate() {
            steps.add(1);
            sizes.first.entry(entry.name.to_string()).or_insert(index);
        }
        for (index, entry) in composites.iter().enumerate() {
            let size = sizes.count(catalog, entry, index, steps)?;
            sizes.entries.push(size);
        }
        sizes.top = sizes.count(catalog, composite, composites.len(), steps)?;
        Ok(sizes)
    }

    /// The size of `composite`, whose instances may name the atoms and the first `visible`
    /// composites, or its refusal once the running sum passes the limit.
    fn count(
        &self,
        catalog: &Catalog,
        composite: &Composite,
        visible: usize,
        steps: &mut Steps,
    ) -> Result<u64, Refusal> {
        let mut size: u64 = 0;
        for instance in &composite.instances {
            steps.add(1);
            size = size.saturating_add(self.kind_within(catalog, instance.kind.as_str(), visible));
            if size > FLATTEN_LIMIT {
                return Err(too_large(composite.name.as_str()));
            }
        }
        Ok(size)
    }

    /// The size of the kind named `name` as an instance that sees the first `visible`
    /// composites names it: 1 for an atom, a composite's size, 0 for any other name.
    fn kind_within(&self, catalog: &Catalog, name: &str, visible: usize) -> u64 {
        if catalog.get(name).is_some() {
            return 1;
        }
        self.first
            .get(name)
            .filter(|index| **index < visible)
            .and_then(|index| self.entries.get(*index))
            .copied()
            .unwrap_or(0)
    }

    /// The size of the top composite.
    pub fn top(&self) -> u64 {
        self.top
    }

    /// The size of the kind named `name` as the top composite names it: 1 for an atom of
    /// `catalog`, a composite's size, 0 for any other name.
    pub fn kind(&self, catalog: &Catalog, name: &str) -> u64 {
        self.kind_within(catalog, name, self.entries.len())
    }
}

/// `CircuitTooLarge` at `name`, the entry or top composite whose size passed the limit.
pub(crate) fn too_large(name: &str) -> Refusal {
    Refusal::new(
        RefusalWord::CircuitTooLarge,
        name,
        format!(
            "`{name}` flattens to more than {} atom instances (flatten_limit)",
            grouped(FLATTEN_LIMIT)
        ),
    )
}

/// `n` with a comma between each group of three digits, as the refusals spell a limit.
pub(crate) fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut text = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}
