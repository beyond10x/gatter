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
    Assignment, Circuit, EXPLORE_INPUT_LIMIT, EXPLORE_STATE_LIMIT, ExploreExpect, Name, Path,
    PropertyResult, PropertyVerdict, Refusal, RefusalWord, State, Value, evaluate,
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
    inputs: Vec<Path>,
    stateful: Vec<Path>,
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

fn assignment(names: &[Path], values: &[Value]) -> Assignment {
    names
        .iter()
        .zip(values)
        .map(|(name, value)| (name.clone(), value.to_literal()))
        .collect()
}

/// Explores `circuit` exhaustively, taking ticks from the states of levels 0 to `bound` - 1.
/// Refuses a circuit with a port or state of a type that is not finite as `NonFiniteType`;
/// one with more input combinations per tick than [`EXPLORE_INPUT_LIMIT`] before any tick, and
/// one that reaches more states than [`EXPLORE_STATE_LIMIT`] before the state past it is
/// stored, as `ExplorationTooLarge`.
pub fn explore(circuit: &Circuit, bound: u32) -> Result<Exploration, Refusal> {
    let combinations = Combinations::of(circuit)?;
    let state_limit = usize::try_from(EXPLORE_STATE_LIMIT).unwrap_or(usize::MAX);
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
            for combination in 0..combinations.count {
                let evaluation = evaluate(circuit, &start, &combinations.get(combination));
                for (property, failure) in circuit.properties().iter().zip(failures.iter_mut()) {
                    if failure.is_none() && !property.holds(&evaluation, &start) {
                        *failure = Some((from, combination));
                    }
                }
                let (_, next) = evaluation.into_parts();
                if !seen.contains(&next) {
                    if states.len() >= state_limit {
                        return Err(Refusal::new(
                            RefusalWord::ExplorationTooLarge,
                            circuit.name().as_str(),
                            format!(
                                "the exploration reaches more than {} states \
                                 (explore_state_limit), passed at level {}",
                                grouped(EXPLORE_STATE_LIMIT),
                                level + 1
                            ),
                        ));
                    }
                    seen.insert(next.clone());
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
            .map(|index| combinations.get(*index))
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
            .map(|port| Path::from(&port.name))
            .collect(),
        stateful: circuit.stateful().map(|unit| unit.path.clone()).collect(),
        complete: frontier.is_empty(),
        states,
        properties,
    })
}

/// Every port and state of `circuit` is of a finite type; else `NonFiniteType` at the first
/// that is not, in the order of rule `explore`: exposed inputs, exposed outputs, then each
/// instance at every depth in the order of rule `nest` with its inputs, its outputs and, for an
/// atom with state, its state, each named by its full instance path.
pub fn require_finite(circuit: &Circuit) -> Result<(), Refusal> {
    let composite = circuit.name();
    let exposed = circuit
        .inputs()
        .iter()
        .chain(circuit.outputs())
        .map(|port| (&port.ty, format!("{composite}.{}", port.name)));
    let inside = circuit.instances().iter().flat_map(|instance| {
        let path = &instance.path;
        let ports = instance
            .inputs
            .iter()
            .chain(&instance.outputs)
            .map(move |port| (&port.ty, format!("{composite}/{path}.{}", port.name)));
        let state = instance
            .unit
            .and_then(|unit| circuit.units().get(unit))
            .and_then(|unit| unit.state.as_ref())
            .map(move |state| (&state.ty, format!("{composite}/{path}.state")));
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

/// The number of input combinations of one tick of `circuit`, once every port and state is
/// finite ([`require_finite`]) and the count is at most [`EXPLORE_INPUT_LIMIT`]. The count is
/// multiplied in input order and refused as `ExplorationTooLarge` at the composite once the
/// running product passes the limit, naming that input; no combination is built.
pub fn require_input_limit(circuit: &Circuit) -> Result<u64, Refusal> {
    Combinations::of(circuit)
        .map(|combinations| u64::try_from(combinations.count).unwrap_or(u64::MAX))
}

/// The input combinations of one tick, each built when it is asked for: every exposed input
/// over its present values, ordered lexicographically with the first input the most
/// significant; one empty combination for no input.
struct Combinations {
    values: Vec<Vec<Value>>,
    count: usize,
}

impl Combinations {
    fn of(circuit: &Circuit) -> Result<Self, Refusal> {
        require_finite(circuit)?;
        let mut values = Vec::with_capacity(circuit.inputs().len());
        let mut count: u64 = 1;
        for port in circuit.inputs() {
            count = count.saturating_mul(port.ty.cardinality().unwrap_or(u64::MAX));
            if count > EXPLORE_INPUT_LIMIT {
                return Err(Refusal::new(
                    RefusalWord::ExplorationTooLarge,
                    circuit.name().as_str(),
                    format!(
                        "one tick has more than {} input combinations (explore_input_limit), \
                         passed at input `{}`",
                        grouped(EXPLORE_INPUT_LIMIT),
                        port.name
                    ),
                ));
            }
            values.push(
                port.ty
                    .values_within(EXPLORE_INPUT_LIMIT)
                    .unwrap_or_default(),
            );
        }
        Ok(Self {
            values,
            count: usize::try_from(count).unwrap_or(usize::MAX),
        })
    }

    /// The combination at `index` of the order, the last input the least significant.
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

/// `n` with a comma between each group of three digits, as the refusals spell a limit.
fn grouped(n: u64) -> String {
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
