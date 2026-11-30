//! The references a base document makes at or below a kind point's instance (rule `search` of
//! `spec/meta/semantics.yaml`): a value of the point must resolve each of them with the same
//! type, so that no row is stillborn for the point alone.

use gatter_core::{Catalog, Circuit, CompositeDocument, Name, RefusalWord, Type, Unit, check_with};

/// What the base document names, read once for every kind point.
pub(crate) struct References<'a> {
    document: &'a CompositeDocument,
    base: &'a Circuit,
    /// Whether a tick of the scenarios writes `next`, which then names every atom instance with
    /// state.
    next_written: bool,
    /// The trace keys `<path>.oracle` the document states, by path, in document order.
    traced: Vec<&'a str>,
}

/// Whether `path` is the instance `at` or lies below it.
fn below(path: &str, at: &str) -> bool {
    path.strip_prefix(at)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// The units of `units` at or below `at`, by path, each with `ty`'s type.
fn held<'u>(
    units: impl Iterator<Item = &'u Unit>,
    at: &str,
    ty: impl Fn(&Unit) -> Option<Type>,
) -> Vec<(String, Option<Type>)> {
    units
        .filter(|unit| below(unit.path.as_str(), at))
        .map(|unit| (unit.path.to_string(), ty(unit)))
        .collect()
}

fn state_type(unit: &Unit) -> Option<Type> {
    unit.state.as_ref().map(|state| state.ty.clone())
}

fn paths(units: &[(String, Option<Type>)]) -> String {
    let names: Vec<&str> = units.iter().map(|(path, _)| path.as_str()).collect();
    format!("[{}]", names.join(", "))
}

impl<'a> References<'a> {
    /// The references of `document`, whose top composite `check` admitted as `base`.
    pub(crate) fn of(document: &'a CompositeDocument, base: &'a Circuit) -> Self {
        let next_written = document
            .composite
            .scenarios
            .iter()
            .flat_map(|scenario| &scenario.ticks)
            .any(|tick| tick.next.is_some());
        let explored = document
            .explore
            .iter()
            .filter_map(|explore| explore.expect.as_ref())
            .flat_map(|expect| &expect.properties)
            .filter_map(|result| result.trace.as_ref());
        let searched = document
            .search
            .iter()
            .filter_map(|search| search.expect.as_ref())
            .flat_map(|expect| &expect.rows)
            .filter_map(|row| row.property.as_ref())
            .map(|failure| &failure.trace);
        let traced = explored
            .chain(searched)
            .flatten()
            .flat_map(|tick| tick.iter())
            .filter_map(|(key, _)| key.as_str().strip_suffix(".oracle"))
            .collect();
        Self {
            document,
            base,
            next_written,
            traced,
        }
    }

    /// Whether the value `value` of a kind point at the instance at `instance` of the top
    /// composite resolves every reference at or below that instance with the same type, read
    /// in the base composite with only that instance's kind set to `value`, which `check` must
    /// admit; a refusal `CircuitTooLarge` is left to the sizing of the variants. Gives
    /// the first reference that does not fit, in the order of rule `search`: opaque instances,
    /// states, property references in property order, then the references of the KPIs'
    /// `measure` predicates in KPI order, trace keys.
    pub(crate) fn fit(
        &self,
        catalog: &Catalog,
        instance: usize,
        value: &str,
    ) -> Result<(), String> {
        let composite = &self.document.composite;
        let Some(placed) = composite.instances.get(instance) else {
            return Ok(());
        };
        let Ok(kind) = Name::new(value) else {
            return Ok(());
        };
        let mut varied = composite.clone();
        varied.scenarios.clear();
        varied.properties.clear();
        if let Some(target) = varied.instances.get_mut(instance) {
            target.kind = kind;
        }
        let variant = match check_with(catalog, &varied) {
            Ok(variant) => variant,
            Err(refusal) if refusal.word == RefusalWord::CircuitTooLarge => return Ok(()),
            Err(refusal) => {
                return Err(format!(
                    "with `{value}` alone `check` refuses the base composite: {refusal}"
                ));
            }
        };
        let at = placed.name.as_str();
        let answer = |unit: &Unit| unit.answer_type();
        let (base_oracles, oracles) = (
            held(self.base.oracles(), at, answer),
            held(variant.oracles(), at, answer),
        );
        if base_oracles != oracles {
            return Err(format!(
                "with `{value}` the opaque instances at or below `{at}` are {}, not {} with the \
                 same outcome names in the same order, which every tick's `oracle` names",
                paths(&oracles),
                paths(&base_oracles)
            ));
        }
        if self.next_written {
            let (base_states, states) = (
                held(self.base.stateful(), at, state_type),
                held(variant.stateful(), at, state_type),
            );
            if base_states != states {
                return Err(format!(
                    "with `{value}` the atom instances with state at or below `{at}` are {}, \
                     not {} with the same state types, which a tick's `next` names",
                    paths(&states),
                    paths(&base_states)
                ));
            }
        }
        let properties = composite
            .properties
            .iter()
            .enumerate()
            .map(|(index, property)| {
                (
                    format!("composite.properties[{index}]"),
                    &property.invariant,
                )
            });
        let measures = composite
            .kpis
            .iter()
            .enumerate()
            .filter_map(|(index, kpi)| {
                let measure = kpi.measure.as_ref()?;
                Some((
                    format!("composite.kpis[{index}].measure"),
                    measure.predicate(),
                ))
            });
        for (key, predicate) in properties.chain(measures) {
            for reference in predicate.references() {
                let Some((path, _)) = reference.split_once('.') else {
                    continue;
                };
                if below(path, at)
                    && self.base.reference_type(reference) != variant.reference_type(reference)
                {
                    return Err(format!(
                        "with `{value}` the reference `{reference}` of `{key}` does not name a \
                         place of the same type"
                    ));
                }
            }
        }
        for path in self.traced.iter().filter(|path| below(path, at)) {
            let of = |circuit: &Circuit| {
                circuit
                    .oracles()
                    .find(|unit| unit.path.as_str() == *path)
                    .and_then(Unit::answer_type)
            };
            if of(self.base) != of(&variant) {
                return Err(format!(
                    "with `{value}` the trace key `{path}.oracle` does not name an opaque \
                     instance with the same outcome names"
                ));
            }
        }
        Ok(())
    }
}
