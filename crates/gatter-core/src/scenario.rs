//! The scenario runner (rule `scenario`, `spec/meta/semantics.yaml`): ticks through `step`, the
//! first difference reported as scenario, tick, port, expected and actual value.

use std::fmt;

use serde::Serialize;

use crate::catalog::{Behaviour, Catalog, Kind};
use crate::check::{Circuit, bind_values, check_sections, check_with};
use crate::document::{
    ComponentKind, Composite, Connection, Document, Instance, KindScenario, Port, malformed,
};
use crate::instance::{self, Unit};
use crate::learned::{EvaluationError, Lifter, NoCheckpoints, Untrained, at_tick, lift};
use crate::name::Name;
use crate::refusal::{Refusal, RefusalWord};
use crate::state::State;
use crate::step::{Evaluation, evaluate};
use crate::types::{Literal, Value};

/// A scenario bound to a circuit: per tick, the inputs, the expected outputs and the expected
/// states.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scenario {
    /// The scenario's name.
    pub name: Name,
    /// Ticks 0, 1, ... from the initial state.
    pub ticks: Vec<ScenarioTick>,
}

/// One tick of a bound scenario.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScenarioTick {
    /// One value per exposed input, in declared order.
    pub inputs: Vec<Value>,
    /// The answer of every opaque instance, in the order of [`Circuit::oracles`] (rule
    /// `oracle`); empty when the circuit has none.
    pub answers: Vec<Value>,
    /// One expected value per exposed output, in declared order.
    pub outputs: Vec<Value>,
    /// The expected states after the tick, in the order of rule `nest`; empty when
    /// the tick states none.
    pub next: Vec<ExpectedState>,
}

/// An expected state after a tick.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpectedState {
    /// The state slot.
    pub slot: usize,
    /// How a failure names it: `<path>.state`, the path below the composite, or `state` in a
    /// kind scenario.
    pub port: String,
    /// The expected value.
    pub value: Value,
}

/// The first failing tick of a scenario run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ScenarioFailure {
    /// The scenario.
    pub name: Name,
    /// The tick, from 0.
    pub tick: usize,
    /// The exposed output, or `<path>.state` with the instance's path below the composite.
    pub port: String,
    /// What the scenario states.
    pub expected: Value,
    /// What the circuit gave.
    pub actual: Value,
}

/// Runs one scenario from the initial state; the first difference, outputs in declared order
/// before states, ends the run as [`RunError::Failed`], and a tick at which a learned node
/// could not be evaluated ends it before that tick is compared, as [`RunError::Broken`].
pub fn run_scenario(circuit: &Circuit, scenario: &Scenario) -> Result<(), RunError> {
    run_observed(circuit, scenario, &mut |_, _| {})
}

/// [`run_scenario`], handing `observe` every tick taken, with every signal of the tick and the
/// state at its start, before the tick is compared.
pub(crate) fn run_observed(
    circuit: &Circuit,
    scenario: &Scenario,
    observe: &mut dyn FnMut(&Evaluation, &State),
) -> Result<(), RunError> {
    let mut state = circuit.initial_state();
    for (tick, expected) in scenario.ticks.iter().enumerate() {
        let given: Vec<Value> = expected
            .inputs
            .iter()
            .chain(&expected.answers)
            .cloned()
            .collect();
        let evaluation = evaluate(circuit, &state, &given);
        if let Some(fault) = evaluation.fault() {
            return Err(RunError::Broken(EvaluationError::new(
                circuit.name().as_str(),
                fault,
                at_tick(&scenario.name, tick),
            )));
        }
        observe(&evaluation, &state);
        let (outputs, next) = evaluation.into_parts();
        let failure = |port: String, expected: &Value, actual: &Value| ScenarioFailure {
            name: scenario.name.clone(),
            tick,
            port,
            expected: expected.clone(),
            actual: actual.clone(),
        };
        let ports = circuit
            .outputs()
            .iter()
            .zip(expected.outputs.iter().zip(&outputs));
        if let Some((port, (want, got))) = ports.into_iter().find(|(_, (want, got))| want != got) {
            return Err(RunError::Failed(failure(port.name.to_string(), want, got)));
        }
        if let Some(state) = expected
            .next
            .iter()
            .find(|state| *next.get(state.slot) != state.value)
        {
            return Err(RunError::Failed(failure(
                state.port.clone(),
                &state.value,
                next.get(state.slot),
            )));
        }
        state = next;
    }
    Ok(())
}

/// Runs the circuit's scenarios in declared order; the first failure, or the first tick a
/// learned node could not be evaluated at, ends the run.
pub fn run_scenarios(circuit: &Circuit) -> Result<(), RunError> {
    circuit
        .scenarios()
        .iter()
        .try_for_each(|scenario| run_scenario(circuit, scenario))
}

/// Why `run` did not pass.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunError {
    /// The document was refused before any scenario ran.
    Refused(Refusal),
    /// A scenario failed.
    Failed(ScenarioFailure),
    /// A learned node could not be evaluated at a tick (rule `evaluation`): no result, no
    /// refusal.
    Broken(EvaluationError),
}

impl fmt::Display for RunError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::Refused(refusal) => refusal.fmt(formatter),
            RunError::Failed(failure) => write!(
                formatter,
                "scenario `{}` fails at tick {}: `{}` is {}, and the scenario states {}",
                failure.name, failure.tick, failure.port, failure.actual, failure.expected
            ),
            RunError::Broken(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for RunError {}

/// Runs a document's scenarios: a composite's after `check`, or a kind's, each on one instance
/// of the kernel's kind of that name. Gives the number of scenarios run. A learned node is
/// lifted with no checkpoint ([`NoCheckpoints`]); a host that reads them calls [`run_with`].
pub fn run(document: &Document, catalog: &Catalog) -> Result<usize, RunError> {
    run_with(document, catalog, &NoCheckpoints)
}

/// [`run`], every learned node lifted through `lifter` before the first scenario runs (rule
/// `scenario`, rule `lifting`).
pub fn run_with(
    document: &Document,
    catalog: &Catalog,
    lifter: &dyn Lifter,
) -> Result<usize, RunError> {
    let circuits = match document {
        Document::Composite(document) => {
            let catalog = catalog.clone().with_composites(&document.composites);
            let circuit = check_with(&catalog, &document.composite)
                .and_then(|circuit| check_sections(document, &circuit).map(|()| circuit))
                .map_err(RunError::Refused)?;
            vec![circuit]
        }
        Document::Kind(kind) => kind_circuits(kind, catalog).map_err(RunError::Refused)?,
        Document::Meta(_) => Vec::new(),
    };
    let circuits = circuits
        .into_iter()
        .map(|circuit| lift(circuit, lifter, Untrained::Refuse))
        .collect::<Result<Vec<Circuit>, Refusal>>()
        .map_err(RunError::Refused)?;
    let mut count = 0;
    for circuit in &circuits {
        run_scenarios(circuit)?;
        count += circuit.scenarios().len();
    }
    Ok(count)
}

/// One circuit per scenario of a kind declaration: one instance of the kind with the
/// scenario's parameters, its ports exposed under their own names, carrying that scenario with
/// its state compared as `state`. An atom's instance is of the kernel's kind of that name,
/// whose evaluation rule the document does not carry. An opaque kind's instance is of the
/// document's own declaration (rule `opaque`): its ports and outcomes are all there is of it,
/// so the scenarios are held to what the file declares, not to the kernel's copy.
pub fn kind_circuits(kind: &ComponentKind, catalog: &Catalog) -> Result<Vec<Circuit>, Refusal> {
    let declared;
    let catalog = if kind.opaque.is_some() {
        let mut own = catalog.clone();
        own.insert(Kind {
            signature: kind.signature(),
            behaviour: Behaviour::Opaque,
        });
        declared = own;
        &declared
    } else {
        catalog
    };
    let known = catalog.get(kind.name.as_str()).ok_or_else(|| {
        Refusal::new(
            RefusalWord::UnknownKind,
            kind.name.as_str(),
            format!("the kernel knows no kind `{}`", kind.name),
        )
    })?;
    kind.scenarios
        .iter()
        .enumerate()
        .map(|(index, scenario)| {
            let at = format!("kind.scenarios[{index}]");
            let unit =
                instance::resolve(&kind.name, known, &scenario.params).map_err(|detail| {
                    Refusal::new(
                        RefusalWord::InvalidParameter,
                        format!("{at}.params"),
                        detail,
                    )
                })?;
            let circuit = check_with(catalog, &single_instance(kind, scenario, &unit))?;
            let bound = bind_kind_scenario(&circuit, scenario, &at)?;
            Ok(circuit.with_scenarios(vec![bound]))
        })
        .collect()
}

fn single_instance(
    kind: &ComponentKind,
    scenario: &KindScenario,
    unit: &instance::Unit,
) -> Composite {
    let wire = |from: String, to: String| Connection { from, to };
    let instance = &kind.name;
    let inputs = unit
        .inputs
        .iter()
        .map(|port| wire(port.name.to_string(), format!("{instance}.{}", port.name)));
    let outputs = unit
        .outputs
        .iter()
        .map(|port| wire(format!("{instance}.{}", port.name), port.name.to_string()));
    // A learned node's target is a bare name in a scenario of its kind: one more exposed input
    // of the output's type, which nothing reads but the recording (rule `learned`).
    let target = unit.learned().and_then(|node| {
        let name = Name::new(node.training.target.as_str()).ok()?;
        Some(Port {
            name,
            ty: node.output.ty.clone(),
        })
    });
    Composite {
        name: kind.name.clone(),
        summary: kind.summary.clone(),
        inputs: unit.inputs.iter().cloned().chain(target).collect(),
        outputs: unit.outputs.clone(),
        instances: vec![Instance {
            name: kind.name.clone(),
            kind: kind.name.clone(),
            params: scenario.params.clone(),
        }],
        connections: inputs.chain(outputs).collect(),
        scenarios: Vec::new(),
        properties: Vec::new(),
        structure: None,
        kpis: Vec::new(),
    }
}

fn bind_kind_scenario(
    circuit: &Circuit,
    scenario: &KindScenario,
    at: &str,
) -> Result<Scenario, Refusal> {
    let state_type = circuit
        .units()
        .first()
        .and_then(|unit| unit.state.as_ref())
        .map(|state| state.ty.clone());
    let ticks = scenario
        .ticks
        .iter()
        .enumerate()
        .map(|(tick, step)| {
            let at = format!("{at}.ticks[{tick}]");
            let next = match (&step.next, &state_type) {
                (Some(literal), Some(ty)) => vec![ExpectedState {
                    slot: 0,
                    port: "state".to_owned(),
                    value: ty
                        .read(literal)
                        .map_err(|detail| malformed(format!("{at}.next"), detail))?,
                }],
                (Some(_), None) => {
                    return Err(malformed(format!("{at}.next"), "the kind has no state"));
                }
                (None, _) => Vec::new(),
            };
            Ok(ScenarioTick {
                inputs: bind_values(circuit.inputs(), &step.inputs, &format!("{at}.in"))?,
                answers: kind_answer(circuit, step.oracle.as_ref(), &format!("{at}.oracle"))?,
                outputs: bind_values(circuit.outputs(), &step.outputs, &format!("{at}.out"))?,
                next,
            })
        })
        .collect::<Result<Vec<_>, Refusal>>()?;
    Ok(Scenario {
        name: scenario.name.clone(),
        ticks,
    })
}

/// Rule `oracle` for a kind tick at `at`: the one instance's answer, there exactly when the
/// kind is opaque, an outcome name of the kind or `absent`.
fn kind_answer(
    circuit: &Circuit,
    oracle: Option<&Literal>,
    at: &str,
) -> Result<Vec<Value>, Refusal> {
    let answer_type = circuit.oracles().next().and_then(Unit::answer_type);
    match (answer_type, oracle) {
        (None, None) => Ok(Vec::new()),
        (None, Some(_)) => Err(malformed(
            at,
            "the kind is not opaque; its ticks give no answer",
        )),
        (Some(_), None) => Err(malformed(
            at,
            "the kind is opaque; every tick gives the answer (an answer is never defaulted)",
        )),
        (Some(ty), Some(literal)) => ty.read(literal).map(|value| vec![value]).map_err(|_| {
            malformed(
                at,
                format!("`{literal}` is neither an outcome of the kind nor `absent`"),
            )
        }),
    }
}
