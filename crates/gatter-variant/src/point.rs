//! Mutation points (design § 7.2; rule `search` of `spec/meta/semantics.yaml`): each resolved
//! against the base composite, or the refusal of the first that does not fit it.

use gatter_core::{
    Catalog, Circuit, Composite, KindRef, MutationPoint, Name, Parameter, PointKind, Refusal,
    RefusalWord,
};

/// What a point changes in the base composite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    /// The kind of the instance at this index.
    Kind(usize),
    /// The `from` of the connection at this index.
    Source(usize),
}

/// A mutation point resolved against the base composite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Point {
    pub(crate) name: Name,
    pub(crate) target: Target,
    /// The values, the first the base circuit's; never empty.
    pub(crate) values: Vec<String>,
}

pub(crate) fn malformed(at: impl Into<String>, detail: impl Into<String>) -> Refusal {
    Refusal::new(RefusalWord::MalformedDocument, at, detail)
}

/// Resolves `points` against `composite`, which `check` admitted as `circuit` with the kinds
/// of `catalog`. Each point in declared order is refused at its first fault, in this order: a
/// shape that does not fit its form, an instance the composite does not have
/// (`UnknownInstance`), a port that is no input of its instance (`UnknownPort`), a first value
/// that is not the base circuit's, the place of an earlier point, a kind value that is not a
/// kind with the ports of the base instance's kind, does not take its parameters or has other
/// outcomes (each `MalformedDocument`).
pub(crate) fn resolve(
    catalog: &Catalog,
    composite: &Composite,
    circuit: &Circuit,
    points: &[MutationPoint],
) -> Result<Vec<Point>, Refusal> {
    let mut resolved: Vec<Point> = Vec::with_capacity(points.len());
    for (index, point) in points.iter().enumerate() {
        shape(index, point)?;
        let instance = instance(composite, point)?;
        if point.point == PointKind::Source {
            input(composite, circuit, point, instance)?;
        }
        let target = based(composite, index, point, instance)?;
        if resolved.iter().any(|earlier| earlier.target == target) {
            return Err(malformed(
                format!("search.points[{index}]"),
                format!("an earlier point already varies `{}`", point.at),
            ));
        }
        if let Target::Kind(instance) = target {
            kinds(catalog, composite, index, point, instance)?;
        }
        resolved.push(Point {
            name: point.name.clone(),
            target,
            values: point.values.clone(),
        });
    }
    Ok(resolved)
}

fn shape(index: usize, point: &MutationPoint) -> Result<(), Refusal> {
    let at = format!("search.points[{index}]");
    if point.values.is_empty() {
        return Err(malformed(
            format!("{at}.values"),
            "a point has at least one value, the base circuit's",
        ));
    }
    match (point.point, point.at.contains('.')) {
        (PointKind::Kind, true) => Err(malformed(
            format!("{at}.at"),
            "a kind point names an instance",
        )),
        (PointKind::Source, false) => Err(malformed(
            format!("{at}.at"),
            "a source point names an instance's input, `<instance>.<port>`",
        )),
        _ => Ok(()),
    }
}

/// The index of the instance a point names: its `at` (`kind`), or the instance of its `at`
/// (`source`).
fn instance(composite: &Composite, point: &MutationPoint) -> Result<usize, Refusal> {
    let name = point
        .at
        .split_once('.')
        .map_or(point.at.as_str(), |(instance, _)| instance);
    composite
        .instances
        .iter()
        .position(|known| known.name == name)
        .ok_or_else(|| {
            Refusal::new(
                RefusalWord::UnknownInstance,
                format!("{}/{name}", composite.name),
                format!("the composite has no instance `{name}`"),
            )
        })
}

fn input(
    composite: &Composite,
    circuit: &Circuit,
    point: &MutationPoint,
    instance: usize,
) -> Result<(), Refusal> {
    let port = point.at.split_once('.').map_or("", |(_, port)| port);
    let placed = composite
        .instances
        .get(instance)
        .and_then(|instance| circuit.instance(instance.name.as_str()));
    if placed.is_some_and(|placed| placed.inputs.iter().any(|input| input.name == port)) {
        Ok(())
    } else {
        Err(Refusal::new(
            RefusalWord::UnknownPort,
            format!("{}/{}", composite.name, point.at),
            format!("`{}` is no instance input", point.at),
        ))
    }
}

/// The point's target, once its first value is the base circuit's.
fn based(
    composite: &Composite,
    index: usize,
    point: &MutationPoint,
    instance: usize,
) -> Result<Target, Refusal> {
    let (target, base) = match point.point {
        PointKind::Kind => (
            Some(Target::Kind(instance)),
            composite
                .instances
                .get(instance)
                .map(|instance| instance.kind.as_str()),
        ),
        PointKind::Source => {
            let connection = composite
                .connections
                .iter()
                .position(|connection| connection.to == point.at);
            (
                connection.map(Target::Source),
                connection
                    .and_then(|connection| composite.connections.get(connection))
                    .map(|connection| connection.from.as_str()),
            )
        }
    };
    let first = point.values.first().map(String::as_str);
    match target {
        Some(target) if base.is_some() && base == first => Ok(target),
        _ => Err(malformed(
            format!("search.points[{index}].values[0]"),
            format!(
                "the first value is the base circuit's, `{}`, not `{}`",
                base.unwrap_or_default(),
                first.unwrap_or_default()
            ),
        )),
    }
}

/// Every value of a kind point is a kind of `catalog` with the same input and output ports as
/// the base instance's kind (design § 7.2), and with parameter declarations identical to its,
/// so that the base instance's parameters are valid for it, and with the same outcome names in
/// the same order when opaque, none when not (rule `search`).
fn kinds(
    catalog: &Catalog,
    composite: &Composite,
    index: usize,
    point: &MutationPoint,
    instance: usize,
) -> Result<(), Refusal> {
    let base_kind = composite
        .instances
        .get(instance)
        .map(|instance| instance.kind.as_str())
        .unwrap_or_default();
    let base = catalog.declared_ports(base_kind);
    let base_parameters = parameters(catalog, base_kind);
    let base_outcomes = outcomes(catalog, base_kind);
    for (value, name) in point.values.iter().enumerate() {
        let at = format!("search.points[{index}].values[{value}]");
        let fits = base.is_some() && catalog.declared_ports(name) == base;
        if !fits {
            return Err(malformed(
                at,
                format!("`{name}` is no kind with the ports of `{base_kind}`"),
            ));
        }
        if parameters(catalog, name) != base_parameters {
            return Err(malformed(
                at,
                format!(
                    "`{name}` does not take the parameters of `{base_kind}`, so the instance's \
                     parameters are not valid for it"
                ),
            ));
        }
        if outcomes(catalog, name) != base_outcomes {
            return Err(malformed(
                at,
                format!(
                    "`{name}` is no kind with the outcomes of `{base_kind}`: an opaque kind is \
                     exchanged only for an opaque kind with the same outcome names in the same \
                     order, and a kind that is not opaque only for one that is not"
                ),
            ));
        }
    }
    Ok(())
}

/// The outcome names of the kind named `name` in declared order when it is opaque (rule
/// `opaque`); `None` for every other kind and for an unknown name.
fn outcomes<'a>(catalog: &'a Catalog, name: &str) -> Option<Vec<&'a Name>> {
    match catalog.lookup(name, catalog.composites().len())? {
        KindRef::Atom(kind) => kind.signature.opaque.as_ref().map(|opaque| opaque.names()),
        KindRef::Composite(..) => None,
    }
}

/// The parameter declarations of the kind named `name`, whole (name, sort, `one_of`, `of`,
/// `words`, `min`, `max` and `only_for`) and sorted by name: an atom's declared ones, none for
/// a composite; `None` for an unknown name.
fn parameters<'a>(catalog: &'a Catalog, name: &str) -> Option<Vec<&'a Parameter>> {
    let mut parameters: Vec<&Parameter> = match catalog.lookup(name, catalog.composites().len())? {
        KindRef::Atom(kind) => kind.signature.parameters.iter().collect(),
        KindRef::Composite(..) => Vec::new(),
    };
    parameters.sort_by(|left, right| left.name.cmp(&right.name));
    Some(parameters)
}
