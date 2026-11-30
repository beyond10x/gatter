//! Learned nodes and modelspec (design § 5; rules `lowering`, `lifting` and `evaluation` of
//! `spec/meta/semantics.yaml`): the `.mspec` text of a `learned` instance, the compilation of
//! that text by modelspec's compiler, the checkpoint taken into the node, and the node evaluated
//! on modelspec's CPU interpreter.
//!
//! The crate does no I/O. The host reads a checkpoint (modelspec's reader opens the file itself)
//! and hands the result in through [`Checkpoints`]; this crate holds it to the node.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::rc::Rc;

use gatter_core::{Brain, Dtype, Learned, Lifter, Path, Refusal, RefusalWord, TARGET_NAME, Tensor};
use modelspec_core::compile::{FunctionError, compile_hir, compile_inference, compile_training};
use modelspec_core::diag::Diagnostic;
use modelspec_core::hir::{HirExpr, HirExprKind, HirFunction};
use modelspec_core::ir::tensor::{ParamId, TensorOp, TensorProgram};
use modelspec_runtime::cpu::{HostTensor, evaluate_with_ids};
pub use modelspec_runtime::train::checkpoint::{Checkpoint, CheckpointError};

/// The modelspec version `Cargo.lock` pins, as `modelspec --version` reports it.
pub const MODELSPEC_VERSION: &str = "modelspec 0.28.0";

/// The name of the model's function that the loss and the evaluation call.
const FORWARD: &str = "forward";

/// The `.mspec` text of a learned node (rule `lowering`): its `model` wrapped in `model Node`,
/// then the `train Learn` block of its `train`.
pub fn lower(node: &Learned) -> String {
    let mut text = String::from("model Node {\n");
    for line in node.model.split_terminator('\n') {
        if line.is_empty() {
            text.push('\n');
        } else {
            let _ = writeln!(text, "    {line}");
        }
    }
    text.push_str("}\n\ntrain Learn {\n    model = Node;\n");
    for (name, ty) in node.features() {
        let _ = writeln!(text, "    input {name}: {};", ty.modelspec());
    }
    let output = node
        .output_type()
        .map(|ty| ty.modelspec())
        .unwrap_or_default();
    let _ = writeln!(text, "    target {TARGET_NAME}: {output};");
    let arguments: Vec<&str> = node
        .training
        .features
        .iter()
        .map(|feature| feature.as_str())
        .collect();
    let _ = writeln!(
        text,
        "    loss = {}(model.{FORWARD}({}), {TARGET_NAME});",
        node.training.loss.as_str(),
        arguments.join(", ")
    );
    let _ = writeln!(
        text,
        "    optimizer = sgd(lr = {});",
        decimal(node.training.lr)
    );
    let _ = writeln!(text, "    steps = {};", node.training.steps);
    let _ = writeln!(text, "    seed = {};", node.training.seed);
    text.push_str("    device = cpu;\n}\n");
    text
}

/// `value` in plain decimal notation, the fewest digits that read back as the same binary64,
/// with at least one digit after the point.
fn decimal(value: f64) -> String {
    let text = value.to_string();
    if text.contains('.') {
        text
    } else {
        format!("{text}.0")
    }
}

/// The instance's path below the composite with `/` written as `.`: the stem of the files
/// `learn` writes for it.
pub fn instance_stem(path: &str) -> String {
    path.replace('/', ".")
}

/// The name of the file that holds the lowering of the instance at `path` of the document whose
/// file name without `.yaml` is `document` (rule `lowering`).
pub fn lowered_file(document: &str, path: &str) -> String {
    format!("{document}.{}.mspec", instance_stem(path))
}

/// The BLAKE3 digest of `bytes`, 64 lower-case hexadecimal digits.
pub fn digest(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// The name of a checkpoint file of the digest `hex`: the digits and `.msckpt`.
pub fn checkpoint_file(hex: &str) -> String {
    format!("{hex}.msckpt")
}

/// What the host found of a node's checkpoint (rule `lifting`, step 3).
#[derive(Debug)]
pub enum Fetched {
    /// No such file: `file` names the one looked for.
    Missing {
        /// The file looked for, as the host names it.
        file: String,
    },
    /// The file's digest is not the one `weights` states.
    Digest {
        /// The file.
        file: String,
        /// The digest `weights` states.
        expected: String,
        /// The digest of the file's bytes.
        actual: String,
    },
    /// The file, as modelspec's reader took it.
    Read(Result<Checkpoint, CheckpointError>),
}

/// The host's side of rule `lifting`, step 3: the checkpoint of the learned instance at `path`,
/// read beside the document or from the file the host was given for that instance.
pub trait Checkpoints {
    /// The checkpoint of the node at `path`, below the composite.
    fn fetch(&self, path: &Path, node: &Learned) -> Fetched;

    /// Whether the host was given a file for the node at `path` in this run (`--weights`),
    /// which replaces its `weights`, `none` included. None by default.
    fn given(&self, path: &Path) -> bool {
        let _ = path;
        false
    }
}

/// A [`Lifter`] over modelspec: compiles the node's lowering and takes the checkpoint
/// `checkpoints` gives into it.
#[derive(Clone, Debug)]
pub struct ModelspecLifter<C> {
    checkpoints: C,
}

impl<C: Checkpoints> ModelspecLifter<C> {
    /// The lifter that reads each checkpoint through `checkpoints`.
    pub fn new(checkpoints: C) -> Self {
        Self { checkpoints }
    }
}

impl<C: Checkpoints> Lifter for ModelspecLifter<C> {
    fn lift(&self, path: &Path, node: &Learned) -> Result<Rc<dyn Brain>, Refusal> {
        let model = compile(node, &format!("{}.mspec", instance_stem(path.as_str())))?;
        model.lift(self.checkpoints.fetch(path, node))
    }

    fn gives(&self, path: &Path) -> bool {
        self.checkpoints.given(path)
    }
}

/// A node's lowering compiled by modelspec (rule `lifting`, step 2), its checkpoint not yet
/// taken.
pub struct Model {
    training: modelspec_core::compile::CompiledTraining,
    program: TensorProgram,
    arguments: Vec<(String, Dtype)>,
}

/// Compiles the lowering of `node`, named `file` in modelspec's diagnostics (rule `lifting`,
/// step 2): a refusal of the compiler, a `forward` whose signature is not the node's ports, or
/// a `forward` that uses `dropout` is `ModelRefused`.
pub fn compile(node: &Learned, file: &str) -> Result<Model, Refusal> {
    let text = lower(node);
    let training = compile_training(file, &text).map_err(|errors| diagnostics(&errors))?;
    let hir = compile_hir(file, &text).map_err(|errors| diagnostics(&errors))?;
    let Some((_, forward)) = hir.model.function(FORWARD) else {
        return Err(refused(format!(
            "signature: the model has no function `{FORWARD}`"
        )));
    };
    signature(node, forward)?;
    if uses_dropout(forward) {
        return Err(refused(format!(
            "dropout: `{FORWARD}` uses `dropout`, and an evaluation has no seed for it"
        )));
    }
    let function = compile_inference(file, &text, FORWARD).map_err(|error| match error {
        FunctionError::Diagnostics(errors) => diagnostics(&errors),
        FunctionError::Unknown { .. } => {
            refused(format!("signature: the model has no function `{FORWARD}`"))
        }
    })?;
    let arguments = forward
        .args
        .iter()
        .zip(node.features())
        .map(|(argument, (_, ty))| (argument.name.clone(), ty.dtype))
        .collect();
    Ok(Model {
        training,
        program: function.forward.program,
        arguments,
    })
}

impl Model {
    /// Takes the checkpoint `fetched` into the node (rule `lifting`, step 3): a missing file is
    /// `CheckpointMismatch` with the detail `file`, a wrong digest with `digest`, a refusal of
    /// modelspec's reader with its code, and a manifest that is not the model's with the first
    /// difference: `parameter`, `dtype`, `shape` or `schema_hash`.
    pub fn lift(self, fetched: Fetched) -> Result<Rc<dyn Brain>, Refusal> {
        let checkpoint = match fetched {
            Fetched::Missing { file } => {
                return Err(mismatch(format!(
                    "file: there is no checkpoint file `{file}`"
                )));
            }
            Fetched::Digest {
                file,
                expected,
                actual,
            } => {
                return Err(mismatch(format!(
                    "digest: the file `{file}` has the digest blake3:{actual}, and `weights` \
                     states blake3:{expected}"
                )));
            }
            Fetched::Read(read) => read.map_err(|error| checkpoint_refusal(&error))?,
        };
        let params = checkpoint
            .parameters_for(&self.training)
            .map_err(|error| checkpoint_refusal(&error))?;
        let read = self
            .program
            .nodes
            .iter()
            .filter_map(|node| match &node.op {
                TensorOp::Input { name } => Some(name.clone()),
                _ => None,
            })
            .collect();
        Ok(Rc::new(Evaluator {
            program: self.program,
            params,
            arguments: self.arguments,
            read,
        }))
    }
}

/// A lifted node: the compiled `forward` and the checkpoint's parameters (rule `evaluation`).
struct Evaluator {
    program: TensorProgram,
    params: BTreeMap<ParamId, HostTensor<f32>>,
    arguments: Vec<(String, Dtype)>,
    read: BTreeSet<String>,
}

impl Brain for Evaluator {
    /// Rule `evaluation`: the interpreter's result, `Ok(None)` when it holds a NaN; the
    /// interpreter's refusal, or a result that is no tensor Gatter holds, is `Err` with the
    /// message, never `absent`.
    fn evaluate(&self, features: &[&Tensor]) -> Result<Option<Tensor>, String> {
        let mut inputs: BTreeMap<String, HostTensor<f32>> = BTreeMap::new();
        let mut ids: BTreeMap<String, HostTensor<i32>> = BTreeMap::new();
        for ((name, dtype), tensor) in self.arguments.iter().zip(features) {
            if !self.read.contains(name) {
                continue;
            }
            let shape: Vec<u64> = tensor.dims().iter().map(|dim| u64::from(*dim)).collect();
            let refused = |error: String| format!("the feature `{name}`: {error}");
            match dtype {
                Dtype::F32 => {
                    let host = HostTensor::new(shape, tensor.f32_elements())
                        .map_err(|error| refused(error.to_string()))?;
                    inputs.insert(name.clone(), host);
                }
                Dtype::I32 => {
                    let host = HostTensor::new(shape, tensor.i32_elements().to_vec())
                        .map_err(|error| refused(error.to_string()))?;
                    ids.insert(name.clone(), host);
                }
            }
        }
        let result = evaluate_with_ids(&self.program, &inputs, &ids, &self.params)
            .map_err(|error| error.to_string())?
            .pop()
            .ok_or_else(|| format!("`{FORWARD}` returned no value"))?;
        if result.data().iter().any(|element| element.is_nan()) {
            return Ok(None);
        }
        let dims = result
            .shape()
            .iter()
            .map(|dim| u32::try_from(*dim).ok())
            .collect::<Option<Vec<u32>>>()
            .ok_or_else(|| format!("`{FORWARD}` returned the shape {:?}", result.shape()))?;
        Tensor::f32(dims, result.data())
            .map(Some)
            .ok_or_else(|| format!("`{FORWARD}` returned no tensor of {:?}", result.shape()))
    }
}

/// `ModelRefused` with `detail`; the kernel names it at the instance.
fn refused(detail: String) -> Refusal {
    Refusal::new(RefusalWord::ModelRefused, "", detail)
}

/// `CheckpointMismatch` with `detail`; the kernel names it at the instance.
fn mismatch(detail: String) -> Refusal {
    Refusal::new(RefusalWord::CheckpointMismatch, "", detail)
}

/// The compiler's first diagnostic as `ModelRefused`, naming its code.
fn diagnostics(errors: &[Diagnostic]) -> Refusal {
    match errors.first() {
        Some(diagnostic) => refused(spelled(diagnostic)),
        None => refused("the compiler refused the model and gave no diagnostic".to_owned()),
    }
}

/// A diagnostic on one line: code, message and each detail.
fn spelled(diagnostic: &Diagnostic) -> String {
    let mut text = format!("{}: {}", diagnostic.code, diagnostic.message);
    for detail in &diagnostic.details {
        match &detail.label {
            Some(label) => {
                let _ = write!(text, "; {label}: {}", detail.text);
            }
            None => {
                let _ = write!(text, "; {}", detail.text);
            }
        }
    }
    text
}

/// A refusal of modelspec's checkpoint reader or of `Checkpoint::parameters_for` as
/// `CheckpointMismatch`: E-CKPT-003 with the word of its first difference, any other with its
/// code.
fn checkpoint_refusal(error: &CheckpointError) -> Refusal {
    let CheckpointError::Refused(diagnostic) = error else {
        return mismatch(format!("the checkpoint was not read: {error}"));
    };
    let text = spelled(diagnostic);
    if diagnostic.code.as_str() != "E-CKPT-003" {
        return mismatch(text);
    }
    let message = diagnostic.message.as_str();
    let word = if message.contains("parameter path differs") {
        "parameter"
    } else if message.contains("has dtype") {
        "dtype"
    } else if message.contains("another shape") {
        "shape"
    } else if message.contains("schema hash") {
        "schema_hash"
    } else {
        "manifest"
    };
    mismatch(format!("{word}: {text}"))
}

/// Holds the signature of `forward` to the node's ports: one argument per feature, in the order
/// of `features`, each of its port's type, and a result of the output port's type.
fn signature(node: &Learned, forward: &HirFunction) -> Result<(), Refusal> {
    let features = node.features();
    if forward.args.len() != features.len() {
        return Err(refused(format!(
            "signature: `{FORWARD}` takes {} arguments, and the node has {} features",
            forward.args.len(),
            features.len()
        )));
    }
    for (index, (argument, (name, ty))) in forward.args.iter().zip(&features).enumerate() {
        let declared = ty.modelspec();
        let derived = argument.ty.to_string();
        if declared != derived {
            return Err(refused(format!(
                "signature: the feature `{name}` is {declared}, and argument {} of `{FORWARD}` is \
                 {derived}",
                index + 1
            )));
        }
    }
    let declared = node
        .output_type()
        .map(|ty| ty.modelspec())
        .unwrap_or_default();
    let derived = forward.output.to_string();
    if declared != derived {
        return Err(refused(format!(
            "signature: the output `{}` is {declared}, and `{FORWARD}` returns {derived}",
            node.output.name
        )));
    }
    Ok(())
}

/// Whether `function` applies `dropout` anywhere.
fn uses_dropout(function: &HirFunction) -> bool {
    function
        .lets
        .iter()
        .map(|binding| &binding.value)
        .chain([&function.result])
        .any(dropout_in)
}

fn dropout_in(expr: &HirExpr) -> bool {
    match &expr.kind {
        HirExprKind::Op { op, args } => {
            matches!(op, TensorOp::Dropout { .. }) || args.iter().any(dropout_in)
        }
        HirExprKind::Call { args, .. } => args.iter().any(dropout_in),
        _ => false,
    }
}
