//! Rule `learned`: the `train.target` of a `learned` instance is a signal path of the
//! composite that holds it, a fault of that one key refused by the reader as
//! `MalformedDocument`, before `check` runs; and rule `lowering`: its `model` holds no tab and
//! no carriage return, refused the same way at the `model` key, before the instance's target.

use crate::catalog::Catalog;
use crate::document::kind::{ComponentKind, ParameterSort};
use crate::document::{Composite, CompositeDocument, malformed};
use crate::instance;
use crate::name::Name;
use crate::node::Node;
use crate::refusal::Refusal;

/// The kind whose parameter `train` names a target.
const LEARNED: &str = "learned";

/// Every `train.target` of a `learned` instance of the document, the entries in order and then
/// the top composite, each instance in declaration order.
pub(super) fn composite_targets(document: &CompositeDocument) -> Result<(), Refusal> {
    let catalog = Catalog::atoms().with_composites(&document.composites);
    for (index, entry) in document.composites.iter().enumerate() {
        composite(&catalog, entry, &format!("composites[{index}]"), index)?;
    }
    composite(
        &catalog,
        &document.composite,
        "composite",
        document.composites.len(),
    )
}

/// The targets of the `learned` instances of `composite`, written at `key`, whose instances
/// may name the first `visible` entries.
fn composite(
    catalog: &Catalog,
    composite: &Composite,
    key: &str,
    visible: usize,
) -> Result<(), Refusal> {
    for (index, instance) in composite.instances.iter().enumerate() {
        if instance.kind != *LEARNED {
            continue;
        }
        source(
            instance.params.get(LEARNED_MODEL),
            &format!("{key}.instances[{index}].params.{LEARNED_MODEL}"),
        )?;
        let Some(target) = target_of(instance.params.get(LEARNED_TRAIN)) else {
            continue;
        };
        let at = format!("{key}.instances[{index}].params.train.target");
        let target = target.ok_or_else(|| malformed(&at, "a target is a signal path"))?;
        signal(catalog, composite, visible, &instance.name, target)
            .map_err(|detail| malformed(&at, detail))?;
    }
    Ok(())
}

const LEARNED_TRAIN: &str = "train";

const LEARNED_MODEL: &str = "model";

/// Rule `lowering`: a model's text holds no tab and no carriage return, since the lowered text
/// holds none and Gatter does not rewrite the model; else `MalformedDocument` at `at`. A value
/// that is no text is `check`'s to refuse.
fn source(model: Option<&Node>, at: &str) -> Result<(), Refusal> {
    let Some(text) = model.and_then(Node::as_str) else {
        return Ok(());
    };
    match text.chars().find(|c| matches!(c, '\t' | '\r')) {
        Some(c) => Err(malformed(
            at,
            format!(
                "the model holds a {}; the lowered text holds no tab and no carriage return",
                if c == '\t' { "tab" } else { "carriage return" }
            ),
        )),
        None => Ok(()),
    }
}

/// The `target` of a `train` value: `None` when the value has none to read (its shape is
/// `check`'s to refuse), `Some(None)` when it is no text.
fn target_of(train: Option<&Node>) -> Option<Option<&str>> {
    let (_, target) = train?.as_map()?.iter().find(|(key, _)| key == "target")?;
    Some(target.as_str())
}

/// Whether `target` is a signal of `composite` for its instance `node`: an exposed input, or
/// `<instance path>.<port>` for an output of an instance below it that is not `node`.
fn signal(
    catalog: &Catalog,
    composite: &Composite,
    visible: usize,
    node: &Name,
    target: &str,
) -> Result<(), String> {
    let Some((path, port)) = target.rsplit_once('.') else {
        return if composite.inputs.iter().any(|input| input.name == *target) {
            Ok(())
        } else {
            Err(format!(
                "`{target}` is no exposed input of `{}`; a target is an exposed input or \
                 `<instance path>.<port>`",
                composite.name
            ))
        };
    };
    let mut holder = composite;
    let mut segments = path.split('/').peekable();
    let mut first = true;
    while let Some(segment) = segments.next() {
        if first && segment == node.as_str() {
            return Err(format!(
                "`{target}` names a port of the node itself; a target is a signal of the \
                 composite that holds it"
            ));
        }
        first = false;
        let instance = holder
            .instances
            .iter()
            .find(|instance| instance.name == *segment)
            .ok_or_else(|| format!("`{}` has no instance `{segment}`", holder.name))?;
        let entry = catalog
            .composites()
            .iter()
            .take(visible)
            .find(|entry| entry.name == instance.kind);
        if segments.peek().is_some() {
            holder = entry.ok_or_else(|| {
                format!("`{segment}` is no instance of a composite, so no path goes below it")
            })?;
            continue;
        }
        let outputs: Vec<Name> = match (entry, catalog.get(instance.kind.as_str())) {
            (Some(entry), _) => entry.outputs.iter().map(|port| port.name.clone()).collect(),
            (None, Some(kind)) => match instance::resolve(&instance.name, kind, &instance.params) {
                Ok(unit) => unit.outputs.iter().map(|port| port.name.clone()).collect(),
                // `check` refuses the instance's parameters before it reads the target.
                Err(_) => return Ok(()),
            },
            // `check` refuses the kind before it reads the target.
            (None, None) => return Ok(()),
        };
        return if outputs.iter().any(|output| output == port) {
            Ok(())
        } else {
            Err(format!("the instance `{path}` has no output `{port}`"))
        };
    }
    Err(format!("`{target}` is no signal path"))
}

/// The targets of the scenarios of a kind whose parameter of sort `training` names one: in a
/// scenario of a kind there is no composite around the one instance, so a target is a bare
/// name, one more exposed input of the scenario, and no port of the node.
pub(super) fn kind_targets(kind: &ComponentKind) -> Result<(), Refusal> {
    let trainings: Vec<&Name> = kind
        .parameters
        .iter()
        .filter(|parameter| parameter.sort == ParameterSort::Training)
        .map(|parameter| &parameter.name)
        .collect();
    let port_lists: Vec<&Name> = kind
        .parameters
        .iter()
        .filter(|parameter| parameter.sort == ParameterSort::Ports)
        .map(|parameter| &parameter.name)
        .collect();
    let sources: Vec<&Name> = kind
        .parameters
        .iter()
        .filter(|parameter| parameter.sort == ParameterSort::Source)
        .map(|parameter| &parameter.name)
        .collect();
    for (index, scenario) in kind.scenarios.iter().enumerate() {
        for model in &sources {
            source(
                scenario.params.get(*model),
                &format!("kind.scenarios[{index}].params.{model}"),
            )?;
        }
        for training in &trainings {
            let Some(target) = target_of(scenario.params.get(*training)) else {
                continue;
            };
            let at = format!("kind.scenarios[{index}].params.{training}.target");
            let target = target.ok_or_else(|| malformed(&at, "a target is a signal path"))?;
            if target.contains('.') {
                return Err(malformed(
                    at,
                    "in a scenario of a kind the target is a bare name, one more exposed input",
                ));
            }
            if Name::new(target).is_err() {
                return Err(malformed(at, format!("`{target}` is no name")));
            }
            let port = port_lists
                .iter()
                .filter_map(|list| scenario.params.get(*list)?.as_seq())
                .flatten()
                .filter_map(|port| port.as_map())
                .flatten()
                .any(|(key, name)| key == "name" && name.as_str() == Some(target));
            if port {
                return Err(malformed(
                    at,
                    format!("`{target}` is a port of the node; the target is a signal of its own"),
                ));
            }
        }
    }
    Ok(())
}
