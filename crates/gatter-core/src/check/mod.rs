//! `check`: a composite admitted as a [`Circuit`], or the first refusal in the order of rule
//! `check-order` (`spec/meta/semantics.yaml`), at every depth of nesting (rule `nest`).
//!
//! Each composite of the catalog is checked once, in catalog order, so an entry is checked
//! before every composite that may hold an instance of it; its result does not depend on where
//! it is instantiated, so a refusal inside it is named below the path of the first instance
//! that reaches it. Before any of it, the size of the flattened circuit is counted per
//! composite (rule `flatten`), so a circuit too large to flatten is refused unbuilt. The
//! admitted top composite is then flattened into one circuit of atoms.

mod bind;
mod circuit;
mod flatten;
mod graph;
mod size;
mod target;
mod wiring;

use std::collections::BTreeMap;

use crate::catalog::{Catalog, Kind, KindRef};
use crate::document::{Composite, CompositeDocument, Instance, Port, malformed};
use crate::instance::{self, Unit};
use crate::name::Name;
use crate::node::Node;
use crate::path::Path;
use crate::refusal::{Refusal, RefusalWord};

pub(crate) use bind::bind_values;
pub use bind::{BoundProperty, Probe};
pub use circuit::{Circuit, PlacedInstance};
pub(crate) use circuit::{FlatWire, Op};
use graph::PortGraph;
pub use size::Sizes;
use wiring::{Sink, Wire};

/// The work `check` does, counted in graph steps: nodes and edges built and visited. It grows
/// linearly with the size of a document; tests hold that bound without a clock.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Steps(u64);

impl Steps {
    pub(crate) fn add(&mut self, count: usize) {
        self.0 = self
            .0
            .saturating_add(u64::try_from(count).unwrap_or(u64::MAX));
    }
}

/// An instance of one composite with its kind resolved.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Member {
    pub(crate) name: Name,
    pub(crate) kind: Name,
    pub(crate) inputs: Vec<Port>,
    pub(crate) outputs: Vec<Port>,
    pub(crate) body: Body,
}

/// What a member is an instance of.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Body {
    /// An atom, its parameters resolved.
    Atom(Box<Unit>),
    /// The composite of the catalog at this index.
    Composite(usize),
}

/// One composite that passed every word of `check`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Checked {
    pub(crate) members: Vec<Member>,
    pub(crate) wires: Vec<Wire>,
    /// The inputs admitted with an obligation, each below the composite's path.
    pub(crate) obligations: Vec<String>,
    /// Per exposed input, the exposed outputs it reaches within a tick; empty for the top
    /// composite, which no instance holds.
    pub(crate) pairs: Vec<Vec<usize>>,
}

/// The atom instances resolved so far in one `check`, by kind and parameters. Resolving is a
/// function of the kind and the parameters alone, so an instance with the kind and parameters
/// of an earlier one takes the earlier resolution under its own path: its fsm table (an
/// `fsm`'s own, or the one a behaviour-tree atom compiles to) is the earlier one, shared, not
/// a copy. The tables a circuit holds, and the work of compiling them, grow with its distinct
/// (kind, parameters), not with its instances.
#[derive(Default)]
struct Resolved(BTreeMap<Name, ByParams>);

/// The resolutions of one kind, by the instance's parameter values.
type ByParams = BTreeMap<BTreeMap<Name, Node>, Result<Unit, String>>;

impl Resolved {
    /// The atom instance `instance` of `kind` resolved, or why its parameters are wrong.
    fn unit(&mut self, instance: &Instance, kind: &Kind) -> Result<Unit, String> {
        let by_params = self.0.entry(kind.signature.name.clone()).or_default();
        let resolved = match by_params.get(&instance.params) {
            Some(resolved) => resolved.clone(),
            None => {
                let resolved = instance::resolve(&instance.name, kind, &instance.params);
                by_params.insert(instance.params.clone(), resolved.clone());
                resolved
            }
        };
        resolved.map(|unit| Unit {
            path: Path::from(&instance.name),
            ..unit
        })
    }
}

/// Checks `composite` against the atoms, with no nested composite.
pub fn check(composite: &Composite) -> Result<Circuit, Refusal> {
    check_with(&Catalog::atoms(), composite)
}

/// Checks the top composite of `document` against the atoms and the document's `composites`.
/// Then holds the document's sections to the circuit ([`check_sections`]).
pub fn check_document(document: &CompositeDocument) -> Result<Circuit, Refusal> {
    let circuit = check_with(
        &Catalog::atoms().with_composites(&document.composites),
        &document.composite,
    )?;
    check_sections(document, &circuit)?;
    Ok(circuit)
}

/// What a document's sections state of the circuit `check` admitted from its top composite:
/// an `explore` result states `combinations` exactly when the circuit has an instance of an
/// opaque kind (`spec/meta/documents.yaml`, shape `explore-expect`); else `MalformedDocument`.
pub fn check_sections(document: &CompositeDocument, circuit: &Circuit) -> Result<(), Refusal> {
    let Some(expect) = document
        .explore
        .as_ref()
        .and_then(|explore| explore.expect.as_ref())
    else {
        return Ok(());
    };
    match (circuit.oracles().next(), expect.combinations) {
        (Some(unit), None) => Err(malformed(
            "explore.expect",
            format!(
                "the composite has an instance of an opaque kind, `{}`; the result states its \
                 `combinations`",
                unit.path
            ),
        )),
        (None, Some(_)) => Err(malformed(
            "explore.expect.combinations",
            "the composite has no instance of an opaque kind; the result states no `combinations`",
        )),
        _ => Ok(()),
    }
}

/// Checks `composite` against the kinds of `catalog`, its composites included. Gives the first
/// refusal in the order `CircuitTooLarge` (rule `flatten`, counted over every composite of
/// `catalog` and then `composite` before anything else), `UnknownKind`, `InvalidParameter`,
/// `UnknownInstance`, `UnknownPort`, `UnmergedFanIn`, `UndrivenInput`, `TypeMismatch`,
/// `CombinationalLoop`, a nested composite checked whole after the `UnknownKind` of the
/// composite that holds it (rule `check-order`); then binds the scenarios and properties,
/// refusing a value or reference that does not fit as `MalformedDocument`.
pub fn check_with(catalog: &Catalog, composite: &Composite) -> Result<Circuit, Refusal> {
    check_counted(catalog, composite).0
}

/// [`check_with`], and the number of graph steps it took: a measure of its work that grows
/// linearly with the document.
pub fn check_counted(catalog: &Catalog, composite: &Composite) -> (Result<Circuit, Refusal>, u64) {
    let mut steps = Steps::default();
    let result = structure(catalog, composite, &mut steps).and_then(|circuit| {
        let scenarios = bind::scenarios(&circuit, &composite.scenarios)?;
        let properties = bind::properties(&circuit, &composite.properties)?;
        Ok(circuit.with_bindings(scenarios, properties))
    });
    (result, steps.0)
}

/// Everything `check` decides but the scenarios and properties.
fn structure(
    catalog: &Catalog,
    composite: &Composite,
    steps: &mut Steps,
) -> Result<Circuit, Refusal> {
    Sizes::counted(catalog, composite, steps)?;
    let mut resolved = Resolved::default();
    let mut entries: Vec<Result<Checked, Refusal>> = Vec::with_capacity(catalog.composites().len());
    for (index, entry) in catalog.composites().iter().enumerate() {
        let checked = check_composite(
            catalog,
            &entries,
            entry,
            (index, ""),
            Pairs::Wanted,
            (&mut resolved, steps),
        );
        entries.push(checked);
    }
    let visible = catalog.composites().len();
    let top = check_composite(
        catalog,
        &entries,
        composite,
        (visible, composite.name.as_str()),
        Pairs::Unwanted,
        (&mut resolved, steps),
    )?;
    Ok(flatten::circuit(
        composite,
        &top,
        &entries,
        catalog.composites(),
        steps,
    ))
}

/// Whether a checked composite carries the pairs of exposed ports it connects within a tick:
/// an entry does, since an instance of it carries them into the composite that holds it; the
/// top composite does not, since nothing holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pairs {
    Wanted,
    Unwanted,
}

/// Checks one composite whose instances may name the atoms and the first `visible`
/// composites, every refusal named below `path`; `entries` holds the results of those
/// composites, each named below the empty path.
fn check_composite(
    catalog: &Catalog,
    entries: &[Result<Checked, Refusal>],
    composite: &Composite,
    (visible, path): (usize, &str),
    pairs: Pairs,
    (resolved, steps): (&mut Resolved, &mut Steps),
) -> Result<Checked, Refusal> {
    let mut kinds = Vec::with_capacity(composite.instances.len());
    for instance in &composite.instances {
        steps.add(1);
        let kind = catalog
            .lookup(instance.kind.as_str(), visible)
            .ok_or_else(|| {
                Refusal::new(
                    RefusalWord::UnknownKind,
                    format!("{path}/{}", instance.name),
                    format!(
                        "no kind is named `{}` here: an atom, or a composite declared before \
                         the one that holds this instance",
                        instance.kind
                    ),
                )
            })?;
        kinds.push(kind);
    }
    for (instance, kind) in composite.instances.iter().zip(&kinds) {
        if let KindRef::Composite(index, _) = kind
            && let Some(Err(refusal)) = entries.get(*index)
        {
            return Err(Refusal {
                at: format!("{path}/{}{}", instance.name, refusal.at),
                ..refusal.clone()
            });
        }
    }
    let members = composite
        .instances
        .iter()
        .zip(kinds)
        .map(|(instance, kind)| member(instance, kind, path, resolved))
        .collect::<Result<Vec<Member>, Refusal>>()?;
    let wires = wiring::resolve(composite, &members, path)?;
    steps.add(wires.len());
    wiring::drivers(composite, &members, &wires, path)?;
    wiring::types(composite, &members, &wires, path)?;
    target::types(composite, &members, entries, path)?;
    let pairs_of = |entry: usize| -> &[Vec<usize>] {
        match entries.get(entry) {
            Some(Ok(checked)) => &checked.pairs,
            _ => &[],
        }
    };
    let graph = PortGraph::new(composite, &members, &wires, &pairs_of, steps);
    let finished = graph::find_loop(&graph, &members, path, steps)?;
    let pairs = match pairs {
        Pairs::Wanted => graph.pairs(&finished, steps),
        Pairs::Unwanted => Vec::new(),
    };
    let obligations = obligations(composite, &members, &wires, entries, path);
    Ok(Checked {
        members,
        wires,
        obligations,
        pairs,
    })
}

/// An instance with its kind resolved: an atom's parameters read, or a composite's ports, an
/// instance of a composite having no parameters.
fn member(
    instance: &Instance,
    kind: KindRef<'_>,
    path: &str,
    resolved: &mut Resolved,
) -> Result<Member, Refusal> {
    let invalid = |detail: String| {
        Refusal::new(
            RefusalWord::InvalidParameter,
            format!("{path}/{}", instance.name),
            detail,
        )
    };
    match kind {
        KindRef::Atom(kind) => {
            let unit = resolved.unit(instance, kind).map_err(invalid)?;
            Ok(Member {
                name: instance.name.clone(),
                kind: kind.signature.name.clone(),
                inputs: unit.inputs.clone(),
                outputs: unit.outputs.clone(),
                body: Body::Atom(Box::new(unit)),
            })
        }
        KindRef::Composite(index, composite) => {
            if let Some(parameter) = instance.params.keys().next() {
                return Err(invalid(format!(
                    "an instance of a composite has no parameters, not `{parameter}`"
                )));
            }
            Ok(Member {
                name: instance.name.clone(),
                kind: composite.name.clone(),
                inputs: composite.inputs.clone(),
                outputs: composite.outputs.clone(),
                body: Body::Composite(index),
            })
        }
    }
}

/// The inputs admitted with an obligation (rule 2), in the order of rule `nest`: those inside
/// each nested composite in instance order, then the composite's own connections in order.
fn obligations(
    composite: &Composite,
    members: &[Member],
    wires: &[Wire],
    entries: &[Result<Checked, Refusal>],
    path: &str,
) -> Vec<String> {
    let nested = members.iter().flat_map(|member| {
        let inside = match &member.body {
            Body::Composite(index) => match entries.get(*index) {
                Some(Ok(checked)) => checked.obligations.as_slice(),
                _ => &[],
            },
            Body::Atom(_) => &[],
        };
        inside
            .iter()
            .map(move |at| format!("{path}/{}{at}", member.name))
    });
    let own = wires.iter().filter_map(|wire| match wire.to {
        Sink::Input { member, port } => members
            .get(member)
            .and_then(|member| match &member.body {
                Body::Atom(unit) => unit.assumed.get(port).copied(),
                Body::Composite(_) => None,
            })
            .filter(|assumed| *assumed)
            .map(|_| wiring::sink_path(composite, members, wire.to, path)),
        Sink::Output(_) => None,
    });
    nested.chain(own).collect()
}
