//! Exhaustive exploration of a finite circuit (design § 7.1; rule `explore` of
//! `spec/meta/semantics.yaml`), IO-free like the rest of the kernel (design § 2, G1).
//!
//! [`explore`] is a function of a [`Circuit`] that `check` admitted and a tick bound. It walks
//! the states breadth-first, level by level, takes one tick from every state with every
//! combination of the exposed inputs' present values and of the outcomes of every opaque
//! instance (rule `oracle`), and evaluates every invariant on each tick. Its [`Exploration`]
//! gives the reached states, whether the bound cut the walk, and per
//! property its verdict with the shortest failing trace; [`Exploration::expect`] gives the same
//! as a document's `explore.expect` states it.

use std::collections::BTreeSet;
use std::fmt;

use gatter_core::{
    Assignment, Circuit, EXPLORE_INPUT_LIMIT, EXPLORE_STATE_LIMIT, EvaluationError, ExploreExpect,
    Name, PropertyResult, PropertyVerdict, Refusal, RefusalWord, State, TraceKey, Type, Value,
    evaluate,
};

/// Why an exploration gave no result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExploreError {
    /// The exploration was refused: a type that is not finite, or past a limit.
    Refused(Refusal),
    /// A learned node could not be evaluated at an explored tick (rule `evaluation`): no
    /// result and no refusal; the error names the level and the input combination.
    Broken(EvaluationError),
}

impl From<Refusal> for ExploreError {
    fn from(refusal: Refusal) -> Self {
        ExploreError::Refused(refusal)
    }
}

impl fmt::Display for ExploreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExploreError::Refused(refusal) => refusal.fmt(formatter),
            ExploreError::Broken(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for ExploreError {}

/// The values of each tick, from the initial state: every exposed input's in declared order,
/// then the answer of every opaque instance in the order of [`Circuit::oracles`], as
/// [`gatter_core::step`] takes them.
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
    inputs: Vec<TraceKey>,
    stateful: Vec<TraceKey>,
    combinations: u64,
    oracles: bool,
    complete: bool,
    states: Vec<State>,
    properties: Vec<PropertyOutcome>,
}

impl Exploration {
    /// Whether no state is first reached at level `bound`: every reached state was explored.
    pub fn complete(&self) -> bool {
        self.complete
    }

    /// The input combinations of one tick: the product of every exposed input's value count
    /// and every opaque instance's outcome count.
    pub fn combinations(&self) -> u64 {
        self.combinations
    }

    /// Every state reached, the initial one first, in the order first reached.
    pub fn states(&self) -> &[State] {
        &self.states
    }

    /// One verdict per property of the circuit, in its order.
    pub fn properties(&self) -> &[PropertyOutcome] {
        &self.properties
    }

    /// The ticks of `trace` as a document writes them: each exposed input by its name, then
    /// each answer by `<path>.oracle`, the path of the opaque instance below the composite.
    pub fn ticks(&self, trace: &Trace) -> Vec<Assignment> {
        trace
            .iter()
            .map(|values| assignment(&self.inputs, values))
            .collect()
    }

    /// The result as a document's `explore.expect` states it: the states in the order first
    /// reached, each by instance name, and each trace by input name and `<path>.oracle`;
    /// `combinations` when the circuit has an opaque instance.
    pub fn expect(&self) -> ExploreExpect {
        ExploreExpect {
            complete: self.complete,
            combinations: self.oracles.then_some(self.combinations),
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
                    trace: outcome.failure.as_ref().map(|trace| self.ticks(trace)),
                })
                .collect(),
        }
    }
}

fn assignment(names: &[TraceKey], values: &[Value]) -> Assignment {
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
/// stored, as `ExplorationTooLarge`. The first tick, in exploration order, at which a learned
/// node could not be evaluated ends it as [`ExploreError::Broken`], naming the level and the
/// input combination.
pub fn explore(circuit: &Circuit, bound: u32) -> Result<Exploration, ExploreError> {
    let combinations = Combinations::of(circuit)?;
    let inputs: Vec<TraceKey> = circuit
        .inputs()
        .iter()
        .map(|port| TraceKey::from(&port.name))
        .chain(circuit.oracles().map(|unit| TraceKey::oracle(&unit.path)))
        .collect();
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
                let given = combinations.get(combination);
                let evaluation = evaluate(circuit, &start, &given);
                if let Some(fault) = evaluation.fault() {
                    let spelled: Vec<String> = inputs
                        .iter()
                        .zip(&given)
                        .map(|(key, value)| format!("{key}: {value}"))
                        .collect();
                    return Err(ExploreError::Broken(EvaluationError::new(
                        circuit.name().as_str(),
                        fault,
                        format!("level {level}, inputs {}", spelled.join(", ")),
                    )));
                }
                for (property, failure) in circuit.properties().iter().zip(failures.iter_mut()) {
                    if failure.is_none() && !property.holds(&evaluation, &start) {
                        *failure = Some((from, combination));
                    }
                }
                let (_, next) = evaluation.into_parts();
                if !seen.contains(&next) {
                    if states.len() >= state_limit {
                        return Err(ExploreError::Refused(Refusal::new(
                            RefusalWord::ExplorationTooLarge,
                            circuit.name().as_str(),
                            format!(
                                "the exploration reaches more than {} states \
                                 (explore_state_limit), passed at level {}",
                                grouped(EXPLORE_STATE_LIMIT),
                                level + 1
                            ),
                        )));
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
        inputs,
        stateful: circuit
            .stateful()
            .map(|unit| TraceKey::from(&unit.path))
            .collect(),
        combinations: u64::try_from(combinations.count).unwrap_or(u64::MAX),
        oracles: circuit.oracles().next().is_some(),
        complete: frontier.is_empty(),
        states,
        properties,
    })
}

/// Every port and state of `circuit` is of a finite type; else `NonFiniteType` at the first
/// that is not, in the order of rule `explore`: exposed inputs, exposed outputs, then each
/// instance at every depth in the order of rule `nest` with its inputs, its outputs and, for an
/// atom with state, its state, each named by its full instance path. A tensor is refused only
/// on an exposed input and in a state: elsewhere it is not enumerated (rule `explore`).
pub fn require_finite(circuit: &Circuit) -> Result<(), Refusal> {
    let composite = circuit.name();
    // Rule `explore`: a tensor is not enumerated where it is not an exposed input or a state,
    // so there only a type that is not finite for another reason is refused.
    let strict: fn(&Type) -> bool = Type::is_finite;
    let wired: fn(&Type) -> bool = Type::is_finite_but_tensors;
    let inputs = circuit
        .inputs()
        .iter()
        .map(|port| (&port.ty, format!("{composite}.{}", port.name), strict));
    let outputs = circuit
        .outputs()
        .iter()
        .map(|port| (&port.ty, format!("{composite}.{}", port.name), wired));
    let exposed = inputs.chain(outputs);
    let inside = circuit.instances().iter().flat_map(|instance| {
        let path = &instance.path;
        let ports = instance
            .inputs
            .iter()
            .chain(&instance.outputs)
            .map(move |port| {
                let at = format!("{composite}/{path}.{}", port.name);
                (&port.ty, at, wired)
            });
        let state = instance
            .unit
            .and_then(|unit| circuit.units().get(unit))
            .and_then(|unit| unit.state.as_ref())
            .map(move |state| (&state.ty, format!("{composite}/{path}.state"), strict));
        ports.chain(state)
    });
    match exposed.chain(inside).find(|(ty, _, finite)| !finite(ty)) {
        Some((ty, at, _)) => Err(Refusal::new(
            RefusalWord::NonFiniteType,
            at,
            format!("exhaustive exploration needs a finite type, not {ty}"),
        )),
        None => Ok(()),
    }
}

/// The number of input combinations of one tick of `circuit`, once every port and state is
/// finite ([`require_finite`]) and the count is at most [`EXPLORE_INPUT_LIMIT`]. The count is
/// multiplied in input order, then by the outcome count of every opaque instance in the order
/// of rule `nest` (rule `oracle`), and refused as `ExplorationTooLarge` at the composite once
/// the running product passes the limit, naming that input, or that answer as
/// `<composite>/<path>.oracle`; no combination is built.
pub fn require_input_limit(circuit: &Circuit) -> Result<u64, Refusal> {
    Combinations::of(circuit)
        .map(|combinations| u64::try_from(combinations.count).unwrap_or(u64::MAX))
}

/// The input combinations of one tick, each built when it is asked for: every exposed input
/// over its present values, then the answer of every opaque instance over its outcome names in
/// declared order, never `absent`; ordered lexicographically with the first input the most
/// significant and the last answer the least; one empty combination for neither.
struct Combinations {
    values: Vec<Vec<Value>>,
    count: usize,
}

impl Combinations {
    fn of(circuit: &Circuit) -> Result<Self, Refusal> {
        require_finite(circuit)?;
        let composite = circuit.name();
        let inputs = circuit
            .inputs()
            .iter()
            .map(|port| (port.ty.clone(), format!("input `{}`", port.name)));
        let answers = circuit.oracles().filter_map(|unit| {
            let ty = unit.answer_type()?;
            Some((ty, format!("the answer `{composite}/{}.oracle`", unit.path)))
        });
        let mut values = Vec::with_capacity(circuit.inputs().len());
        let mut count: u64 = 1;
        for (ty, named) in inputs.chain(answers) {
            count = count.saturating_mul(ty.cardinality().unwrap_or(u64::MAX));
            if count > EXPLORE_INPUT_LIMIT {
                return Err(Refusal::new(
                    RefusalWord::ExplorationTooLarge,
                    composite.as_str(),
                    format!(
                        "one tick has more than {} input combinations (explore_input_limit), \
                         passed at {named}",
                        grouped(EXPLORE_INPUT_LIMIT),
                    ),
                ));
            }
            values.push(ty.values_within(EXPLORE_INPUT_LIMIT).unwrap_or_default());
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
