//! The checks of `spec/meta/documents.yaml` that serde's shapes do not make: names unique where
//! they must be, no port named `state`, `next` there exactly when a kind has state, an opaque
//! kind's declaration (rule `opaque`) and a kind tick's answer (rule `oracle`), and no `expect`
//! in a refusal document; and the rules of a document's `composites` (`nesting`).

use std::collections::BTreeSet;

use crate::constants::SEARCH_LIMIT;
use crate::document::kind::{
    AbsentPolicy, ComponentKind, OnlyFor, Opaque, Outcome, Parameter, ParameterSort, Port,
    PortEntry, Ports,
};
use crate::document::{
    Composite, CompositeDocument, Document, GeneticParameters, GeneticSection, SearchSection,
    malformed, nesting, targets,
};
use crate::kpi::declared_kpis;
use crate::name::Name;
use crate::node::Node;
use crate::refusal::Refusal;
use crate::types::{Literal, Type, TypeExpr};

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
        bounds(parameter, index)?;
        if let Some(only_for) = &parameter.only_for {
            decided_by(kind, parameter, only_for).map_err(|detail| {
                malformed(format!("kind.parameters[{index}].only_for"), detail)
            })?;
        }
    }
    unique(
        kind.scenarios
            .iter()
            .enumerate()
            .map(|(index, scenario)| (format!("kind.scenarios[{index}].name"), &scenario.name)),
    )?;
    if let Some(opaque) = &kind.opaque {
        opaque_kind(kind, opaque)?;
    }
    let has_state = kind.contract.state.is_some();
    for (index, scenario) in kind.scenarios.iter().enumerate() {
        for (tick, step) in scenario.ticks.iter().enumerate() {
            let at = format!("kind.scenarios[{index}].ticks[{tick}]");
            answer(kind.opaque.as_ref(), step.oracle.as_ref(), &at)?;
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
    targets::kind_targets(kind)
}

/// Rule `opaque`: at least one outcome, each named once and never `absent`, each giving every
/// output one present value of its type; no parameters, `absent: value`, latency 0 and no
/// state. Each fault is `MalformedDocument` at its key.
fn opaque_kind(kind: &ComponentKind, opaque: &Opaque) -> Result<(), Refusal> {
    let at = "kind.opaque.outcomes";
    if opaque.outcomes.is_empty() {
        return Err(malformed(
            at,
            "an opaque kind declares at least one outcome",
        ));
    }
    let mut seen: BTreeSet<&Name> = BTreeSet::new();
    for (index, outcome) in opaque.outcomes.iter().enumerate() {
        if outcome.name == "absent" {
            return Err(malformed(
                format!("{at}[{index}].name"),
                "`absent` is the answer of no report, never an outcome",
            ));
        }
        if !seen.insert(&outcome.name) {
            return Err(malformed(
                format!("{at}[{index}].name"),
                format!("`{}` is named twice", outcome.name),
            ));
        }
    }
    if !kind.parameters.is_empty() {
        return Err(malformed(
            "kind.parameters",
            "an opaque kind has no parameters: its outcomes are values of fixed port types",
        ));
    }
    if kind.absent != AbsentPolicy::Value {
        return Err(malformed(
            "kind.absent",
            "an opaque kind takes `absent` as a value, in its answer",
        ));
    }
    if kind.contract.latency != 0 {
        return Err(malformed(
            "kind.contract.latency",
            "an opaque kind has latency 0: its answer is its output at the same tick",
        ));
    }
    if kind.contract.state.is_some() {
        return Err(malformed(
            "kind.contract.state",
            "an opaque kind has no state: what a host keeps is no state of the kernel's",
        ));
    }
    let outputs = written_ports(&kind.outputs);
    for (index, outcome) in opaque.outcomes.iter().enumerate() {
        outcome_values(outputs.as_deref(), outcome)
            .map_err(|detail| malformed(format!("{at}[{index}].out"), detail))?;
    }
    Ok(())
}

/// The ports of a list whose every entry is a port of a written type; `None` when an entry
/// takes its ports or its type from a parameter.
fn written_ports(ports: &Ports) -> Option<Vec<(&Name, &Type)>> {
    let Ports::List(entries) = ports else {
        return None;
    };
    entries
        .iter()
        .map(|entry| match entry {
            PortEntry::Port(Port {
                name,
                ty: TypeExpr::Type(ty),
            }) => Some((name, ty)),
            _ => None,
        })
        .collect()
}

/// An outcome's `out` names every output once, each with a present value of its type.
fn outcome_values(outputs: Option<&[(&Name, &Type)]>, outcome: &Outcome) -> Result<(), String> {
    let outputs =
        outputs.ok_or("the outputs of an opaque kind are written out, each with its type")?;
    if let Some(key) = outcome
        .out
        .keys()
        .find(|key| !outputs.iter().any(|(name, _)| *name == *key))
    {
        return Err(format!("`{key}` is no output of the kind"));
    }
    for (name, ty) in outputs {
        let literal = outcome
            .out
            .get(*name)
            .ok_or_else(|| format!("the output `{name}` has no value"))?;
        ty.read_present(literal)
            .map_err(|detail| format!("the output `{name}`: {detail}"))?;
    }
    Ok(())
}

/// Rule `oracle` for a kind tick at `at`: an answer exactly when the kind is opaque, the name
/// of one of its outcomes or `absent`.
fn answer(opaque: Option<&Opaque>, oracle: Option<&Literal>, at: &str) -> Result<(), Refusal> {
    let at = format!("{at}.oracle");
    match (opaque, oracle) {
        (None, None) => Ok(()),
        (None, Some(_)) => Err(malformed(
            at,
            "the kind is not opaque; its ticks give no answer",
        )),
        (Some(_), None) => Err(malformed(
            at,
            "the kind is opaque; every tick gives the answer (an answer is never defaulted)",
        )),
        (Some(opaque), Some(literal)) => {
            let known = match literal {
                Literal::Word(word) => {
                    word == "absent"
                        || opaque
                            .outcomes
                            .iter()
                            .any(|outcome| outcome.name == word.as_str())
                }
                _ => false,
            };
            if known {
                Ok(())
            } else {
                Err(malformed(
                    at,
                    format!("`{literal}` is neither an outcome of the kind nor `absent`"),
                ))
            }
        }
    }
}

/// `min` and `max` of a parameter: both required on sort `count`, `min` at most `max`; on sort
/// `names` each optional, `min` at least 1 and `max` at least `min` (default 1); on every other
/// sort refused.
fn bounds(parameter: &Parameter, index: usize) -> Result<(), Refusal> {
    let at = |key: &str| format!("kind.parameters[{index}].{key}");
    match parameter.sort {
        ParameterSort::Count => {
            let Some(min) = parameter.min else {
                return Err(malformed(at("min"), "a `count` states its `min`"));
            };
            let Some(max) = parameter.max else {
                return Err(malformed(at("max"), "a `count` states its `max`"));
            };
            if max < min {
                return Err(malformed(at("max"), "`max` is at least `min`"));
            }
        }
        ParameterSort::Names => {
            if parameter.min.is_some_and(|min| min < 1) {
                return Err(malformed(
                    at("min"),
                    "the `min` of `names` is at least 1: an empty `names` list is never valid",
                ));
            }
            if let Some(max) = parameter.max
                && max < parameter.min.unwrap_or(1)
            {
                return Err(malformed(
                    at("max"),
                    "`max` is at least `min`, by default 1",
                ));
            }
        }
        _ => {
            let only = "only a parameter of sort `count` or `names` states it";
            if parameter.min.is_some() {
                return Err(malformed(at("min"), only));
            }
            if parameter.max.is_some() {
                return Err(malformed(at("max"), only));
            }
        }
    }
    Ok(())
}

/// `only_for` names another parameter of the kind, of sort `word` and with no `only_for` of its
/// own, and at least one of its words, each one of them.
fn decided_by(
    kind: &ComponentKind,
    parameter: &Parameter,
    only_for: &OnlyFor,
) -> Result<(), String> {
    let decider = kind
        .parameters
        .iter()
        .find(|other| other.name == only_for.param && other.name != parameter.name)
        .ok_or_else(|| format!("`{}` is no other parameter of the kind", only_for.param))?;
    if decider.only_for.is_some() {
        return Err(format!(
            "`{}` has an `only_for` of its own; the parameter that decides is always given",
            only_for.param
        ));
    }
    let words = match (&decider.sort, &decider.words) {
        (ParameterSort::Word, Some(words)) => words,
        _ => {
            return Err(format!(
                "`{}` is no parameter of sort `word`",
                only_for.param
            ));
        }
    };
    if only_for.words.is_empty() {
        return Err("`only_for` names at least one word".to_owned());
    }
    match only_for.words.iter().find(|word| !words.contains(word)) {
        Some(word) => Err(format!("`{word}` is no word of `{}`", only_for.param)),
        None => Ok(()),
    }
}

fn composite_document(document: &CompositeDocument, tree: &Node) -> Result<(), Refusal> {
    composite_shape(&document.composite, "composite")?;
    declared_kpis(&document.composite)?;
    top_structure(&document.composite, nesting::top_writes_kpis(tree))?;
    for (index, entry) in document.composites.iter().enumerate() {
        composite_shape(entry, &format!("composites[{index}]"))?;
    }
    nesting::entries(document, tree)?;
    targets::composite_targets(document)?;
    if let Some(search) = &document.search {
        unique(
            search
                .points
                .iter()
                .enumerate()
                .map(|(index, point)| (format!("search.points[{index}].name"), &point.name)),
        )?;
        if let Some(genetic) = &search.genetic {
            genetic_parameters(genetic)?;
        }
        front_stated(search, !document.composite.kpis.is_empty())?;
    }
    if document.refuse.is_some() {
        refusal_document(document)?;
    }
    Ok(())
}

/// Shape `composite`, key `structure`: the top composite has a `structure` exactly when it has a
/// `kpis` key (`kpis_written`), refused at the key that is there.
fn top_structure(composite: &Composite, kpis_written: bool) -> Result<(), Refusal> {
    match (composite.structure.is_some(), kpis_written) {
        (true, false) => Err(malformed(
            "composite.structure",
            "a `structure` is there exactly when the composite has a `kpis` key, which it has not",
        )),
        (false, true) => Err(malformed(
            "composite.kpis",
            format!(
                "a `structure` is there exactly when the composite has a `kpis` key, and \
                 `{}` has none",
                composite.name
            ),
        )),
        _ => Ok(()),
    }
}

/// Rule `genetic`: each parameter in its range, in the order of the keys, and `population`
/// times `generations` plus one at most `search_limit`, at `search.genetic.generations`.
fn genetic_parameters(genetic: &GeneticSection) -> Result<(), Refusal> {
    let at = |key: &str| format!("search.genetic.{key}");
    let parameters = GeneticParameters::of(Some(genetic));
    if parameters.population < 2 {
        return Err(malformed(at("population"), "a population is at least 2"));
    }
    if parameters.generations < 1 {
        return Err(malformed(
            at("generations"),
            "a search has at least 1 generation",
        ));
    }
    let evaluations = parameters
        .population
        .saturating_mul(parameters.generations.saturating_add(1));
    if evaluations > SEARCH_LIMIT {
        return Err(malformed(
            at("generations"),
            format!(
                "`population` times `generations` plus one is {evaluations}, over the search \
                 limit of {SEARCH_LIMIT} evaluations"
            ),
        ));
    }
    for (key, percent) in [
        ("crossover", parameters.crossover),
        ("mutation", parameters.mutation),
    ] {
        if percent > 100 {
            return Err(malformed(at(key), "a percent is from 0 to 100"));
        }
    }
    Ok(())
}

/// A search result states its `front` exactly when the composite declares KPIs.
fn front_stated(search: &SearchSection, kpis: bool) -> Result<(), Refusal> {
    match search.expect.as_ref().map(|expect| expect.front.is_some()) {
        Some(false) if kpis => Err(malformed(
            "search.expect",
            "the composite declares KPIs; the result states its `front`",
        )),
        Some(true) if !kpis => Err(malformed(
            "search.expect.front",
            "the composite declares no KPI; the result states no `front`",
        )),
        _ => Ok(()),
    }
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
    if document
        .search
        .as_ref()
        .and_then(|search| search.genetic.as_ref())
        .is_some_and(|genetic| genetic.expect.is_some())
    {
        return Err(malformed("search.genetic.expect", expect_in_refusal));
    }
    if document
        .kpi
        .as_ref()
        .is_some_and(|kpi| kpi.expect.is_some())
    {
        return Err(malformed("kpi.expect", expect_in_refusal));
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
