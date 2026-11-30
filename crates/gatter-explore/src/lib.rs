//! Exhaustive exploration of a finite circuit (design § 7.1; rule `explore` of
//! `spec/meta/semantics.yaml`), IO-free like the rest of the kernel (design § 2, G1).
//!
//! [`explore`] is a function of a [`Circuit`] that `check` admitted and a tick bound. It walks
//! the states breadth-first, level by level, takes one tick from every state with every
//! combination of the exposed inputs' present values, and evaluates every invariant on each
//! tick. Its [`Exploration`] gives the reached states, whether the bound cut the walk, and per
//! property its verdict with the shortest failing trace; [`Exploration::expect`] gives the same
//! as a document's `explore.expect` states it.

use std::collections::BTreeSet;

use gatter_core::{
    Assignment, Circuit, ExploreExpect, Name, Port, PropertyResult, PropertyVerdict, Refusal,
    RefusalWord, State, Value, evaluate,
};

/// The exposed input values of each tick, from the initial state, in declared input order.
pub type Trace = Vec<Vec<Value>>;

/// The verdict of one property in an exploration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PropertyOutcome {
    /// The property.
    pub name: Name,
    /// The shortest failing trace, ending at the first failing tick in exploration order;
    /// `None` when no explored tick fails the property.
    pub failure: Option<Trace>,
}

impl PropertyOutcome {
    /// `fails` when the property has a failing trace, else `holds`.
    pub fn verdict(&self) -> PropertyVerdict {
        if self.failure.is_some() {
            PropertyVerdict::Fails
        } else {
            PropertyVerdict::Holds
        }
    }
}

/// The result of an exhaustive exploration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exploration {
    inputs: Vec<Name>,
    stateful: Vec<Name>,
    complete: bool,
    states: Vec<State>,
    properties: Vec<PropertyOutcome>,
}

impl Exploration {
    /// Whether no state is first reached at level `bound`: every reached state was explored.
    pub fn complete(&self) -> bool {
        self.complete
    }

    /// Every state reached, the initial one first, in the order first reached.
    pub fn states(&self) -> &[State] {
        &self.states
    }

    /// One verdict per property of the circuit, in its order.
    pub fn properties(&self) -> &[PropertyOutcome] {
        &self.properties
    }

    /// The result as a document's `explore.expect` states it: the states in the order first
    /// reached, each by instance name, and each trace by input name.
    pub fn expect(&self) -> ExploreExpect {
        ExploreExpect {
            complete: self.complete,
            reachable: u64::try_from(self.states.len()).unwrap_or(u64::MAX),
            states: self
                .states
                .iter()
                .map(|state| assignment(&self.stateful, state.values()))
                .collect(),
            properties: self
                .properties
                .iter()
                .map(|outcome| PropertyResult {
                    name: outcome.name.clone(),
                    verdict: outcome.verdict(),
                    trace: outcome.failure.as_ref().map(|trace| {
                        trace
                            .iter()
                            .map(|inputs| assignment(&self.inputs, inputs))
                            .collect()
                    }),
                })
                .collect(),
        }
    }
}

fn assignment(names: &[Name], values: &[Value]) -> Assignment {
    names
        .iter()
        .zip(values)
        .map(|(name, value)| (name.clone(), value.to_literal()))
        .collect()
}

/// Explores `circuit` exhaustively, taking ticks from the states of levels 0 to `bound` - 1.
/// Refuses a circuit with a port or state of a type that is not finite as `NonFiniteType`.
pub fn explore(circuit: &Circuit, bound: u32) -> Result<Exploration, Refusal> {
    require_finite(circuit)?;
    let combinations = combinations(circuit.inputs());
    let initial = circuit.initial_state();
    let mut seen = BTreeSet::from([initial.clone()]);
    let mut states = vec![initial];
    let mut parents: Vec<Option<(usize, usize)>> = vec![None];
    let mut failures: Vec<Option<(usize, usize)>> = vec![None; circuit.properties().len()];
    let mut level = 0;
    let mut frontier = 0..1;
    while level < bound && !frontier.is_empty() {
        for from in frontier.clone() {
            let Some(start) = states.get(from).cloned() else {
                continue;
            };
            for (combination, inputs) in combinations.iter().enumerate() {
                let evaluation = evaluate(circuit, &start, inputs);
                for (property, failure) in circuit.properties().iter().zip(failures.iter_mut()) {
                    if failure.is_none() && !property.holds(&evaluation, &start) {
                        *failure = Some((from, combination));
                    }
                }
                let (_, next) = evaluation.into_parts();
                if seen.insert(next.clone()) {
                    states.push(next);
                    parents.push(Some((from, combination)));
                }
            }
        }
        frontier = frontier.end..states.len();
        level += 1;
    }
    let trace = |state: usize, combination: usize| {
        let mut ticks = vec![combination];
        let mut at = state;
        while let Some(&Some((parent, taken))) = parents.get(at) {
            ticks.push(taken);
            at = parent;
        }
        ticks
            .iter()
            .rev()
            .map(|index| combinations.get(*index).cloned().unwrap_or_default())
            .collect()
    };
    let properties = circuit
        .properties()
        .iter()
        .zip(&failures)
        .map(|(property, failure)| PropertyOutcome {
            name: property.name.clone(),
            failure: failure.map(|(state, combination)| trace(state, combination)),
        })
        .collect();
    Ok(Exploration {
        inputs: circuit
            .inputs()
            .iter()
            .map(|port| port.name.clone())
            .collect(),
        stateful: circuit.stateful().map(|unit| unit.name.clone()).collect(),
        complete: frontier.is_empty(),
        states,
        properties,
    })
}

/// Every port and state of `circuit` is of a finite type; else `NonFiniteType` at the first
/// that is not, in the order of rule `explore`: exposed inputs, exposed outputs, then each
/// instance in declaration order with its inputs, its outputs and its state.
pub fn require_finite(circuit: &Circuit) -> Result<(), Refusal> {
    let composite = circuit.name();
    let exposed = circuit
        .inputs()
        .iter()
        .chain(circuit.outputs())
        .map(|port| (&port.ty, format!("{composite}.{}", port.name)));
    let inside = circuit.instances().iter().flat_map(|unit| {
        let ports = unit
            .inputs
            .iter()
            .chain(&unit.outputs)
            .map(move |port| (&port.ty, format!("{composite}/{}.{}", unit.name, port.name)));
        let state = unit
            .state
            .iter()
            .map(move |state| (&state.ty, format!("{composite}/{}.state", unit.name)));
        ports.chain(state)
    });
    match exposed.chain(inside).find(|(ty, _)| !ty.is_finite()) {
        Some((ty, at)) => Err(Refusal::new(
            RefusalWord::NonFiniteType,
            at,
            format!("exhaustive exploration needs a finite type, not {ty}"),
        )),
        None => Ok(()),
    }
}

/// Every combination of the present values of `inputs`, ordered lexicographically with the
/// first input the most significant; one empty combination for no input.
fn combinations(inputs: &[Port]) -> Vec<Vec<Value>> {
    inputs.iter().fold(vec![Vec::new()], |partial, port| {
        let values = port.ty.values().unwrap_or_default();
        partial
            .iter()
            .flat_map(|prefix| {
                values.iter().map(move |value| {
                    let mut combination = prefix.clone();
                    combination.push(value.clone());
                    combination
                })
            })
            .collect()
    })
}
