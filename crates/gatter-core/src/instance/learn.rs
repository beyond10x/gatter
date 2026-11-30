//! The parameters of `encode`, `decode` and `learned` (rules `encode`, `decode` and `learned`
//! of `spec/meta/semantics.yaml`), read into what their machines hold.

use std::rc::Rc;

use crate::document::Port;
use crate::instance::params::{Held, Resolved};
use crate::learned::{Learned, LearnedMachine, Lifted, Loss, TARGET_NAME, Training};
use crate::name::Name;
use crate::node::{Fields, Node};
use crate::types::{Dtype, TensorType, Type};

/// The least learning rate of `sgd`.
const LR_LEAST: f64 = 0.000_001;
/// The greatest learning rate of `sgd`.
const LR_GREATEST: f64 = 1000.0;
/// The most optimizer steps.
const STEPS_MOST: i128 = 1_000_000;

/// How `encode` writes a variant, or `decode` reads one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Form {
    /// `{tensor: [f32, [1, n]]}` for n variants: a one-hot row, read back by its argmax.
    Row,
    /// `{tensor: [i32, [1]]}`: the variant's index.
    Index,
}

/// The form of `tensor` for an enum of `variants` variants; else why it is none (rule
/// `encode`, rule `decode`).
pub(crate) fn form(tensor: &Type, variants: usize) -> Result<Form, String> {
    let row = TensorType {
        dtype: Dtype::F32,
        dims: vec![1, u32::try_from(variants).unwrap_or(u32::MAX)],
    };
    let index = TensorType {
        dtype: Dtype::I32,
        dims: vec![1],
    };
    match tensor {
        Type::Tensor(ty) if *ty == row => Ok(Form::Row),
        Type::Tensor(ty) if *ty == index => Ok(Form::Index),
        other => Err(format!(
            "{other} is neither {} nor {}, the forms of an enum of {variants} variants",
            Type::Tensor(row),
            Type::Tensor(index)
        )),
    }
}

/// A `learned` instance's parameters held to rule `learned`, in its order of faults: (1) a
/// port that is no tensor or whose name is no modelspec identifier, or is `y_true`; (2) not
/// exactly one output, or no input; (3) a `train` that does not fit its shape; (4) `features`
/// that are not the input ports, each once; (5) an output that is not `f32`; (6) a `weights`
/// that is no digest; (7) a `model` that is empty.
pub(crate) fn learned(
    held: &Resolved,
    inputs: &[Port],
    outputs: &[Port],
) -> Result<LearnedMachine, String> {
    for port in inputs.iter().chain(outputs) {
        if !matches!(port.ty, Type::Tensor(_)) {
            return Err(format!(
                "the port `{}` is of {}; a learned node's ports are tensors (an `encode` \
                 outside the node turns an enum into one)",
                port.name, port.ty
            ));
        }
        let identifier = port
            .name
            .as_str()
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        if !identifier {
            return Err(format!(
                "the port `{}` is no modelspec identifier: lower-case letters, digits and `_`",
                port.name
            ));
        }
        if port.name == *TARGET_NAME {
            return Err(format!(
                "a port is never named `{TARGET_NAME}`, the target of the lowered text"
            ));
        }
    }
    let [output] = outputs else {
        return Err(format!(
            "a learned node has exactly one output, not {}",
            outputs.len()
        ));
    };
    if inputs.is_empty() {
        return Err("a learned node has at least one input".to_owned());
    }
    let training = training(raw(held, "train")?).map_err(|detail| format!("`train`: {detail}"))?;
    let mut order = Vec::with_capacity(training.features.len());
    for feature in &training.features {
        let index = inputs
            .iter()
            .position(|port| port.name == *feature)
            .ok_or_else(|| format!("`train.features` names `{feature}`, which is no input port"))?;
        if order.contains(&index) {
            return Err(format!("`train.features` names `{feature}` twice"));
        }
        order.push(index);
    }
    if let Some(port) = inputs
        .iter()
        .enumerate()
        .find(|(index, _)| !order.contains(index))
        .map(|(_, port)| port)
    {
        return Err(format!(
            "the input port `{}` is no feature; `train.features` names every input port",
            port.name
        ));
    }
    if !matches!(&output.ty, Type::Tensor(ty) if ty.dtype == Dtype::F32) {
        return Err(format!(
            "the output `{}` is of {}; the loss `mse` reads an `f32` tensor",
            output.name, output.ty
        ));
    }
    let weights = digest(raw(held, "weights")?)?;
    let model = match raw(held, "model")? {
        Node::Str(text) if !text.trim().is_empty() => text.clone(),
        Node::Str(_) => return Err("the `model` is empty".to_owned()),
        other => return Err(format!("the `model` is text, not {}", other.shape())),
    };
    Ok(LearnedMachine {
        node: Rc::new(Learned {
            inputs: inputs.to_vec(),
            output: output.clone(),
            model,
            weights,
            training,
        }),
        order,
        brain: Lifted::default(),
    })
}

fn raw<'a>(held: &'a Resolved, parameter: &str) -> Result<&'a Node, String> {
    match held.get(parameter) {
        Some(Held::Raw(node)) => Ok(node),
        _ => Err(format!("the parameter `{parameter}` has no value")),
    }
}

/// `none`, or `blake3:` and 64 lower-case hexadecimal digits; the digits.
fn digest(node: &Node) -> Result<Option<String>, String> {
    let fault =
        || "`weights` is `none` or `blake3:` and 64 lower-case hexadecimal digits".to_owned();
    match node.as_str() {
        Some("none") => Ok(None),
        Some(text) => match text.strip_prefix("blake3:") {
            Some(hex)
                if hex.len() == 64
                    && hex
                        .bytes()
                        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)) =>
            {
                Ok(Some(hex.to_owned()))
            }
            _ => Err(fault()),
        },
        None => Err(fault()),
    }
}

/// Shape `training`: `features`, `target`, `loss`, `optimizer`, `steps` and `seed`, each
/// required, no other key.
fn training(node: &Node) -> Result<Training, String> {
    let keys = ["features", "target", "loss", "optimizer", "steps", "seed"];
    let fields = Fields::of(node, "a training", &keys, &keys)?;
    let features = fields
        .require("features")?
        .as_seq()
        .ok_or_else(|| "`features` is a list of names".to_owned())?
        .iter()
        .map(|item| {
            item.as_str()
                .ok_or_else(|| format!("a feature is a name, not {}", item.shape()))
                .and_then(Name::new)
        })
        .collect::<Result<Vec<Name>, String>>()?;
    if features.is_empty() {
        return Err("`features` names at least one input port".to_owned());
    }
    let target = fields
        .require("target")?
        .as_str()
        .ok_or_else(|| "`target` is a signal path".to_owned())?
        .to_owned();
    let loss = match fields.require("loss")?.as_str() {
        Some("mse") => Loss::Mse,
        _ => return Err("`loss` is `mse`".to_owned()),
    };
    let lr = optimizer(fields.require("optimizer")?)?;
    let steps = match fields.require("steps")? {
        Node::Int(steps @ 1..=STEPS_MOST) => u64::try_from(*steps).unwrap_or(1),
        _ => return Err(format!("`steps` is an integer from 1 to {STEPS_MOST}")),
    };
    let seed = match fields.require("seed")? {
        Node::Int(seed) => u64::try_from(*seed)
            .map_err(|_| format!("`seed` is an integer from 0 to {}", u64::MAX))?,
        _ => return Err(format!("`seed` is an integer from 0 to {}", u64::MAX)),
    };
    Ok(Training {
        features,
        target,
        loss,
        lr,
        steps,
        seed,
    })
}

/// Shape `optimizer`: exactly the key `sgd`, whose `lr` is a plain number from 0.000001 to
/// 1000; the learning rate.
fn optimizer(node: &Node) -> Result<f64, String> {
    let Some(("sgd", settings)) = node.single_entry() else {
        return Err("`optimizer` is a mapping with the one key `sgd`".to_owned());
    };
    let fields = Fields::of(settings, "`sgd`", &["lr"], &["lr"])?;
    let lr = match fields.require("lr")? {
        // A YAML integer is a number of shape `number`; the range keeps it exact.
        Node::Int(value) => i32::try_from(*value).map_or(f64::INFINITY, f64::from),
        Node::Float(value) => value.get(),
        other => return Err(format!("`lr` is a plain number, not {}", other.shape())),
    };
    if (LR_LEAST..=LR_GREATEST).contains(&lr) {
        Ok(lr)
    } else {
        Err(format!(
            "`lr` is from {LR_LEAST} to {LR_GREATEST}, not {lr}"
        ))
    }
}
