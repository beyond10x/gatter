//! The state graph of an example's exploration: every reached state with the level it is first
//! reached at, every transition taken, and each property's verdict with its shortest failing
//! trace as a path through the graph.
//!
//! `gatter_explore::explore` gives the states, the verdicts and the traces; the levels and the
//! transitions are walked here with the kernel's `evaluate`, in the order rule `explore` states,
//! and the walk must reach the same states in the same order or no file is written.

use std::collections::BTreeMap;

use gatter_core::{
    Circuit, CompositeDocument, EXPLORE_INPUT_LIMIT, State, TraceKey, Value, check_document,
    evaluate,
};
use gatter_explore::{explore, require_input_limit};
use serde::Serialize;

/// The data file `explore.json`.
#[derive(Serialize)]
pub struct ExploreData {
    format: &'static str,
    source: String,
    composite: String,
    bound: u32,
    complete: bool,
    /// The values of one tick, in this order: the exposed inputs, then each opaque instance's
    /// answer as `<path>.oracle`.
    inputs: Vec<String>,
    /// The instances with state, by path: the order of a state's values.
    stateful: Vec<String>,
    /// Input combinations per tick.
    combinations: usize,
    states: Vec<StateData>,
    edges: Vec<EdgeData>,
    properties: Vec<PropertyData>,
}

#[derive(Serialize)]
struct StateData {
    id: usize,
    level: usize,
    values: Vec<String>,
}

#[derive(Serialize)]
struct EdgeData {
    from: usize,
    to: usize,
    /// Every input combination that takes this transition, in exploration order.
    inputs: Vec<Vec<String>>,
}

#[derive(Serialize)]
struct PropertyData {
    name: String,
    summary: String,
    verdict: &'static str,
    /// The shortest failing trace: one step per tick, the last the failing tick.
    #[serde(skip_serializing_if = "Option::is_none")]
    trace: Option<Vec<StepData>>,
}

#[derive(Serialize)]
struct StepData {
    from: usize,
    to: usize,
    inputs: Vec<String>,
}

/// The state graph of the example at `file`, or `None` when it states no exploration.
pub fn explore_data(
    file: &str,
    document: &CompositeDocument,
) -> Result<Option<ExploreData>, String> {
    let Some(section) = &document.explore else {
        return Ok(None);
    };
    let refused = |refusal: gatter_core::Refusal| format!("{file}: explore refuses it: {refusal}");
    let circuit = check_document(document).map_err(refused)?;
    require_input_limit(&circuit).map_err(refused)?;
    let exploration =
        explore(&circuit, section.bound).map_err(|error| format!("{file}: explore: {error}"))?;
    if let Some(expect) = &section.expect
        && exploration.expect() != *expect
    {
        return Err(format!(
            "{file}: the kernel's exploration differs from `explore.expect` \
             (the kernel reaches {} states, complete: {})",
            exploration.states().len(),
            exploration.complete()
        ));
    }
    let combinations = combinations(&circuit);
    let walk = walk(&circuit, &combinations, section.bound)?;
    if walk.states != exploration.states() {
        return Err(format!(
            "{file}: the state graph reaches other states than gatter-explore"
        ));
    }
    let id = |state: &State| walk.states.iter().position(|known| known == state);
    let mut properties = Vec::new();
    for outcome in exploration.properties() {
        let summary = document
            .composite
            .properties
            .iter()
            .find(|property| property.name == outcome.name)
            .map(|property| property.summary.clone())
            .unwrap_or_default();
        let trace = match &outcome.failure {
            None => None,
            Some(ticks) => {
                let mut state = circuit.initial_state();
                let mut steps = Vec::with_capacity(ticks.len());
                for tick in ticks {
                    let next = evaluate(&circuit, &state, tick).next_state().clone();
                    let (Some(from), Some(to)) = (id(&state), id(&next)) else {
                        return Err(format!(
                            "{file}: the trace of `{}` leaves the reached states",
                            outcome.name
                        ));
                    };
                    steps.push(StepData {
                        from,
                        to,
                        inputs: spelled(tick),
                    });
                    state = next;
                }
                Some(steps)
            }
        };
        properties.push(PropertyData {
            name: outcome.name.as_str().to_owned(),
            summary,
            verdict: if trace.is_some() { "fails" } else { "holds" },
            trace,
        });
    }
    Ok(Some(ExploreData {
        format: "gatter-docs-explore/1",
        source: file.to_owned(),
        composite: circuit.name().as_str().to_owned(),
        bound: section.bound,
        complete: exploration.complete(),
        inputs: circuit
            .inputs()
            .iter()
            .map(|port| port.name.as_str().to_owned())
            .chain(
                circuit
                    .oracles()
                    .map(|unit| TraceKey::oracle(&unit.path).as_str().to_owned()),
            )
            .collect(),
        stateful: circuit
            .stateful()
            .map(|unit| unit.path.as_str().to_owned())
            .collect(),
        combinations: combinations.count,
        states: walk
            .states
            .iter()
            .zip(&walk.levels)
            .enumerate()
            .map(|(id, (state, level))| StateData {
                id,
                level: *level,
                values: spelled(state.values()),
            })
            .collect(),
        edges: walk.edges,
        properties,
    }))
}

fn spelled(values: &[Value]) -> Vec<String> {
    values.iter().map(Value::to_string).collect()
}

/// The input combinations of one tick in the order of rule `explore`: every exposed input over
/// its present values, then every opaque instance's answer over its outcomes, the last the least
/// significant.
struct Combinations {
    values: Vec<Vec<Value>>,
    count: usize,
}

impl Combinations {
    fn get(&self, index: usize) -> Vec<Value> {
        let mut rest = index;
        let mut combination: Vec<Value> = self
            .values
            .iter()
            .rev()
            .map(|present| {
                let count = present.len().max(1);
                let value = present.get(rest % count).cloned().unwrap_or(Value::Absent);
                rest /= count;
                value
            })
            .collect();
        combination.reverse();
        combination
    }
}

fn combinations(circuit: &Circuit) -> Combinations {
    let inputs = circuit.inputs().iter().map(|port| port.ty.clone());
    let answers = circuit.oracles().filter_map(|unit| unit.answer_type());
    let values: Vec<Vec<Value>> = inputs
        .chain(answers)
        .map(|ty| ty.values_within(EXPLORE_INPUT_LIMIT).unwrap_or_default())
        .collect();
    let count = values.iter().map(|present| present.len().max(1)).product();
    Combinations { values, count }
}

struct Walk {
    states: Vec<State>,
    levels: Vec<usize>,
    edges: Vec<EdgeData>,
}

/// Breadth-first from the initial state, taking ticks from the states of levels 0 to
/// `bound` - 1, as `gatter_explore::explore` does, keeping each transition.
fn walk(circuit: &Circuit, combinations: &Combinations, bound: u32) -> Result<Walk, String> {
    let initial = circuit.initial_state();
    let mut index: BTreeMap<State, usize> = BTreeMap::from([(initial.clone(), 0)]);
    let mut states = vec![initial];
    let mut levels = vec![0];
    let mut edges: Vec<EdgeData> = Vec::new();
    let mut edge_index: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    let mut level = 0usize;
    let mut frontier = 0..1;
    while u32::try_from(level).is_ok_and(|level| level < bound) && !frontier.is_empty() {
        for from in frontier.clone() {
            let Some(start) = states.get(from).cloned() else {
                continue;
            };
            for combination in 0..combinations.count {
                let given = combinations.get(combination);
                let evaluation = evaluate(circuit, &start, &given);
                if let Some(fault) = evaluation.fault() {
                    return Err(format!("level {level}: {fault}"));
                }
                let next = evaluation.next_state().clone();
                let to = match index.get(&next) {
                    Some(to) => *to,
                    None => {
                        let to = states.len();
                        index.insert(next.clone(), to);
                        states.push(next);
                        levels.push(level + 1);
                        to
                    }
                };
                let slot = *edge_index.entry((from, to)).or_insert_with(|| {
                    edges.push(EdgeData {
                        from,
                        to,
                        inputs: Vec::new(),
                    });
                    edges.len() - 1
                });
                if let Some(edge) = edges.get_mut(slot) {
                    edge.inputs.push(spelled(&given));
                }
            }
        }
        frontier = frontier.end..states.len();
        level += 1;
    }
    Ok(Walk {
        states,
        levels,
        edges,
    })
}
