//! Mutation points (design § 7.2; rule `search` of `spec/meta/semantics.yaml`): each resolved
//! against the base composite, or the refusal of the first that does not fit it.

use gatter_core::{Circuit, Composite, MutationPoint, Name, PointKind, Refusal, RefusalWord};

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

/// Resolves `points` against `composite`, which `check` admitted as `circuit`. Refuses in this
/// order, each over the points in declared order: a point whose shape does not fit its form
/// (`MalformedDocument`), an instance the composite does not have (`UnknownInstance`), a port
/// that is no input of its instance (`UnknownPort`), a first value that is not the base
/// circuit's (`MalformedDocument`).
pub(crate) fn resolve(
    composite: &Composite,
    circuit: &Circuit,
    points: &[MutationPoint],
) -> Result<Vec<Point>, Refusal> {
    for (index, point) in points.iter().enumerate() {
        shape(index, point)?;
    }
    let name = &composite.name;
    let instances = points
        .iter()
        .map(|point| {
            let instance = instance_name(point);
            composite
                .instances
                .iter()
                .position(|known| known.name == instance)
                .ok_or_else(|| {
                    Refusal::new(
                        RefusalWord::UnknownInstance,
                        format!("{name}/{instance}"),
                        format!("the composite has no instance `{instance}`"),
                    )
                })
        })
        .collect::<Result<Vec<usize>, Refusal>>()?;
    for (point, instance) in points.iter().zip(&instances) {
        if let (PointKind::Source, Some((_, port))) = (point.point, point.at.split_once('.')) {
            let unit = circuit.instances().get(*instance);
            if !unit.is_some_and(|unit| unit.inputs.iter().any(|input| input.name == port)) {
                return Err(Refusal::new(
                    RefusalWord::UnknownPort,
                    format!("{name}/{}", point.at),
                    format!("`{}` is no instance input", point.at),
                ));
            }
        }
    }
    points
        .iter()
        .zip(instances)
        .enumerate()
        .map(|(index, (point, instance))| based(composite, index, point, instance))
        .collect()
}

/// The instance a point names: its `at` (`kind`), or the instance of its `at` (`source`).
fn instance_name(point: &MutationPoint) -> &str {
    point
        .at
        .split_once('.')
        .map_or(point.at.as_str(), |(instance, _)| instance)
}

fn shape(index: usize, point: &MutationPoint) -> Result<(), Refusal> {
    let at = format!("search.points[{index}]");
    if point.values.is_empty() {
        return Err(malformed(
            format!("{at}.values"),
            "a point has at least one value, the base circuit's",
        ));
    }
    match point.point {
        PointKind::Kind => {
            if point.at.contains('.') {
                return Err(malformed(
                    format!("{at}.at"),
                    "a kind point names an instance",
                ));
            }
            for (value, kind) in point.values.iter().enumerate() {
                Name::new(kind.as_str())
                    .map_err(|detail| malformed(format!("{at}.values[{value}]"), detail))?;
            }
        }
        PointKind::Source => {
            if !point.at.contains('.') {
                return Err(malformed(
                    format!("{at}.at"),
                    "a source point names an instance's input, `<instance>.<port>`",
                ));
            }
        }
    }
    Ok(())
}

/// The point with its target, once its first value is the base circuit's.
fn based(
    composite: &Composite,
    index: usize,
    point: &MutationPoint,
    instance: usize,
) -> Result<Point, Refusal> {
    let (target, base) = match point.point {
        PointKind::Kind => (
            Target::Kind(instance),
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
                Target::Source(connection.unwrap_or(usize::MAX)),
                connection
                    .and_then(|connection| composite.connections.get(connection))
                    .map(|connection| connection.from.as_str()),
            )
        }
    };
    let first = point.values.first().map(String::as_str);
    if base.is_none() || base != first {
        return Err(malformed(
            format!("search.points[{index}].values[0]"),
            format!(
                "the first value is the base circuit's, `{}`, not `{}`",
                base.unwrap_or_default(),
                first.unwrap_or_default()
            ),
        ));
    }
    Ok(Point {
        name: point.name.clone(),
        target,
        values: point.values.clone(),
    })
}
