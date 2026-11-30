//! Learned nodes (design § 5; rules `learned`, `lifting`, `evaluation` and `recording` of
//! `spec/meta/semantics.yaml`): what `check` resolves of a `learned` instance, the interface a
//! host implements to evaluate one, lifting every learned node of a circuit through that
//! interface, and the recording of a node's training data from a document's scenarios.
//!
//! The kernel compiles no model and reads no checkpoint: a host's [`Lifter`] does both, with
//! the bytes it read, and gives a [`Brain`], a pure function of the feature tensors that the
//! tick calls (rule `evaluation`).

use std::fmt;
use std::rc::Rc;

use serde::{Deserialize, Serialize};

use crate::check::Circuit;
use crate::document::Port;
use crate::instance::{Machine, Unit};
use crate::name::Name;
use crate::path::Path;
use crate::refusal::{Refusal, RefusalWord};
use crate::scenario::Scenario;
use crate::state::State;
use crate::step::{Evaluation, evaluate};
use crate::types::{Dtype, Tensor, TensorType, Type, Value};

/// The name of the target in the lowered text (rule `lowering`), which no port may take.
pub const TARGET_NAME: &str = "y_true";

/// The losses of a learned node's `train` (`spec/meta/documents.yaml`, set `loss`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Loss {
    /// The mean squared error of the model's output against the target.
    Mse,
}

impl Loss {
    /// The loss as a document and the lowered text spell it.
    pub fn as_str(self) -> &'static str {
        match self {
            Loss::Mse => "mse",
        }
    }
}

/// The value of the parameter `train` of a learned node (shape `training`): the `train` block
/// that rule `lowering` writes. The optimizer is `sgd` with its `lr`, the one of v0.1.
#[derive(Clone, Debug, PartialEq)]
pub struct Training {
    /// Every input port of the node, in the order of the arguments of the model's `forward`.
    pub features: Vec<Name>,
    /// The signal the node is trained towards: an exposed input of the composite that holds
    /// the instance, or `<instance path>.<port>` of an instance below it.
    pub target: String,
    /// The loss.
    pub loss: Loss,
    /// The learning rate of `sgd`, from 0.000001 to 1000.
    pub lr: f64,
    /// The optimizer steps, from 1 to 1000000.
    pub steps: u64,
    /// The seed of the run.
    pub seed: u64,
}

/// A `learned` instance as `check` resolved it (rule `learned`): its tensor ports, its model,
/// its weights and its training.
#[derive(Clone, Debug, PartialEq)]
pub struct Learned {
    /// The input ports, in port order; each a tensor.
    pub inputs: Vec<Port>,
    /// The one output port, an `f32` tensor.
    pub output: Port,
    /// The members of the model as `.mspec` text.
    pub model: String,
    /// The BLAKE3 digest of the checkpoint, 64 lower-case hexadecimal digits; `None` for an
    /// untrained node.
    pub weights: Option<String>,
    /// How the node is trained.
    pub training: Training,
}

impl Learned {
    /// The feature ports in the order of `features`, each with its tensor type.
    pub fn features(&self) -> Vec<(&Name, &TensorType)> {
        self.training
            .features
            .iter()
            .filter_map(|feature| {
                let port = self.inputs.iter().find(|port| port.name == *feature)?;
                match &port.ty {
                    Type::Tensor(ty) => Some((&port.name, ty)),
                    _ => None,
                }
            })
            .collect()
    }

    /// The tensor type of the output port.
    pub fn output_type(&self) -> Option<&TensorType> {
        match &self.output.ty {
            Type::Tensor(ty) => Some(ty),
            _ => None,
        }
    }
}

/// A lifted learned node: the function of its feature tensors that its model and its
/// checkpoint make (rule `evaluation`). It is pure: the same features give the same result.
pub trait Brain {
    /// The output for `features`, one present tensor per feature in the order of
    /// `features`; `None` makes the output `absent` (a result with a NaN, or one the host
    /// could not compute).
    fn evaluate(&self, features: &[&Tensor]) -> Option<Tensor>;
}

/// A host's side of lifting (rule `lifting`, steps 2 and 3): compiles a learned node's model
/// and takes its checkpoint, which the host read, into a [`Brain`].
pub trait Lifter {
    /// The brain of the learned instance at `path`, below the composite, or the refusal:
    /// `ModelRefused` or `CheckpointMismatch` with its detail. The kernel names the refusal at
    /// the instance's full path; the `at` given here is not read.
    fn lift(&self, path: &Path, node: &Learned) -> Result<Rc<dyn Brain>, Refusal>;
}

/// The lifter of a host that gives no checkpoint: every node with weights is refused as
/// `CheckpointMismatch` with the detail `file`, since the kernel reads no file.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoCheckpoints;

impl Lifter for NoCheckpoints {
    fn lift(&self, _path: &Path, node: &Learned) -> Result<Rc<dyn Brain>, Refusal> {
        Err(Refusal::new(
            RefusalWord::CheckpointMismatch,
            "",
            format!(
                "file: no checkpoint of digest blake3:{} was given",
                node.weights.as_deref().unwrap_or("none")
            ),
        ))
    }
}

/// The brain of a learned unit once lifted; `None` before, when its output is `absent`.
#[derive(Clone, Default)]
pub(crate) struct Lifted(pub(crate) Option<Rc<dyn Brain>>);

impl fmt::Debug for Lifted {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(if self.0.is_some() {
            "Lifted"
        } else {
            "Unlifted"
        })
    }
}

/// Two units are equal when both are unlifted or both hold the same brain.
impl PartialEq for Lifted {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (None, None) => true,
            (Some(own), Some(theirs)) => Rc::ptr_eq(own, theirs),
            _ => false,
        }
    }
}

/// What a command does with a learned node whose `weights` is `none` (rule `lifting`, step 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Untrained {
    /// `UntrainedNode`: the commands that evaluate.
    Refuse,
    /// Left unlifted, its output `absent`: the recording of `learn` (rule `recording`).
    Absent,
}

/// Lifts every learned instance of `circuit` through `lifter`, in the order of rule `nest`;
/// the first refusal ends it, named at the instance's full path. A node whose `weights` is
/// `none` is `UntrainedNode`, or stays unlifted with `untrained` [`Untrained::Absent`].
pub fn lift(
    mut circuit: Circuit,
    lifter: &dyn Lifter,
    untrained: Untrained,
) -> Result<Circuit, Refusal> {
    let composite = circuit.name().clone();
    for unit in &mut circuit.units {
        let Machine::Learned(learned) = &mut unit.machine else {
            continue;
        };
        let at = format!("{composite}/{}", unit.path);
        if learned.node.weights.is_none() {
            match untrained {
                Untrained::Refuse => {
                    return Err(Refusal::new(
                        RefusalWord::UntrainedNode,
                        at,
                        "the node has no weights (`weights: none`); `gatter learn` trains it",
                    ));
                }
                Untrained::Absent => continue,
            }
        }
        let brain = lifter
            .lift(&unit.path, &learned.node)
            .map_err(|refusal| Refusal { at, ..refusal })?;
        learned.brain = Lifted(Some(brain));
    }
    Ok(circuit)
}

/// What a learned unit holds: the node, the input index of each feature in the order of
/// `features`, and its brain once lifted.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LearnedMachine {
    pub(crate) node: Rc<Learned>,
    pub(crate) order: Vec<usize>,
    pub(crate) brain: Lifted,
}

impl LearnedMachine {
    /// The output at a tick (rule `evaluation`): `absent` when a feature is absent or the node
    /// is not lifted, else the brain's result when it is a value of the output's type.
    pub(crate) fn emit(&self, inputs: &[Value]) -> Value {
        let Some(brain) = &self.brain.0 else {
            return Value::Absent;
        };
        let mut features = Vec::with_capacity(self.order.len());
        for index in &self.order {
            match inputs.get(*index) {
                Some(Value::Tensor(tensor)) => features.push(tensor),
                _ => return Value::Absent,
            }
        }
        match brain.evaluate(&features) {
            Some(tensor) if self.node.output_type() == Some(&tensor.ty()) => Value::Tensor(tensor),
            _ => Value::Absent,
        }
    }
}

impl Unit {
    /// The learned node of a `learned` instance; `None` for an instance of any other kind.
    pub fn learned(&self) -> Option<&Learned> {
        match &self.machine {
            Machine::Learned(learned) => Some(&learned.node),
            _ => None,
        }
    }

    /// Whether a learned instance holds its brain.
    pub fn is_lifted(&self) -> bool {
        matches!(&self.machine, Machine::Learned(learned) if learned.brain.0.is_some())
    }
}

/// The training data of one learned instance (rule `recording`): one dense file per input
/// port and one for the target, each the samples in tick order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recording {
    /// The number of samples.
    pub samples: usize,
    /// Each file by its name, `<port>.f32` or `<port>.i32` per input port in port order, then
    /// `y_true.f32`, with its bytes.
    pub files: Vec<(String, Vec<u8>)>,
}

/// Records the learned instance at `path` below the composite from the circuit's scenarios
/// (rule `recording`): each scenario in declared order, each tick through rule `tick`, its
/// outputs and states not compared; a sample at every tick at which every input port of the
/// instance and the target signal are present. `NoTrainingData` at the instance when there is
/// none. `None` when `circuit` has no learned instance at `path`.
pub fn record(circuit: &Circuit, path: &str) -> Option<Result<Recording, Refusal>> {
    let index = circuit.units().iter().position(|unit| unit.path == path)?;
    let unit = circuit.units().get(index)?;
    let node = unit.learned()?;
    let target = circuit.target_signal(index)?;
    let inputs = circuit.unit_inputs.get(index)?;
    let mut samples = 0;
    let mut features: Vec<Vec<u8>> = vec![Vec::new(); inputs.len()];
    let mut targets = Vec::new();
    for scenario in circuit.scenarios() {
        observe(circuit, scenario, &mut |evaluation: &Evaluation| {
            let row: Vec<&Value> = inputs
                .iter()
                .map(|signal| evaluation.signal(*signal))
                .collect();
            let answer = evaluation.signal(target);
            let present = |value: &Value| matches!(value, Value::Tensor(_));
            if !row.iter().all(|value| present(value)) || !present(answer) {
                return;
            }
            for (file, value) in features.iter_mut().zip(&row) {
                if let Value::Tensor(tensor) = value {
                    file.extend(tensor.le_bytes());
                }
            }
            if let Value::Tensor(tensor) = answer {
                targets.extend(tensor.le_bytes());
            }
            samples += 1;
        });
    }
    if samples == 0 {
        return Some(Err(Refusal::new(
            RefusalWord::NoTrainingData,
            format!("{}/{}", circuit.name(), unit.path),
            "no tick of the scenarios has every input port of the node and its target present",
        )));
    }
    let mut files: Vec<(String, Vec<u8>)> = node
        .inputs
        .iter()
        .zip(features)
        .map(|(port, bytes)| (format!("{}.{}", port.name, dtype_of(&port.ty)), bytes))
        .collect();
    files.push((format!("{TARGET_NAME}.f32"), targets));
    Some(Ok(Recording { samples, files }))
}

fn dtype_of(ty: &Type) -> Dtype {
    match ty {
        Type::Tensor(tensor) => tensor.dtype,
        _ => Dtype::F32,
    }
}

/// Runs `scenario` from the initial state, its outputs and states not compared, handing
/// `take` each tick's evaluation.
fn observe(circuit: &Circuit, scenario: &Scenario, take: &mut dyn FnMut(&Evaluation)) {
    let mut state: State = circuit.initial_state();
    for tick in &scenario.ticks {
        let given: Vec<Value> = tick.inputs.iter().chain(&tick.answers).cloned().collect();
        let evaluation = evaluate(circuit, &state, &given);
        take(&evaluation);
        state = evaluation.next_state().clone();
    }
}
