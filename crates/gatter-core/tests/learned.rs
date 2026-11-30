//! Rule `learned` and the type `tensor` beyond the files of `spec/`: each fault of a learned
//! node's parameters is `InvalidParameter` at the instance, in the order the rule lists them; a
//! target that is no signal path is refused by the reader at its key; a tensor value holds its
//! shape's count of numbers of its dtype.

use gatter_core::{Document, RefusalWord, check_document, read};

use crate::support::spec_text;

/// `spec/refusals/learned-untrained.yaml`: one learned node `brain` of `net`, which `check`
/// admits.
fn base() -> String {
    spec_text("refusals/learned-untrained.yaml")
}

/// `base` with `from` replaced by `to`, which it holds exactly once.
fn edited(from: &str, to: &str) -> String {
    let text = base();
    assert_eq!(text.matches(from).count(), 1, "{from}");
    text.replace(from, to)
}

/// The refusal of reading and checking `text`, as (word, at).
fn refusal(text: &str) -> Option<(RefusalWord, String)> {
    let document = match read(text) {
        Ok(Document::Composite(document)) => document,
        Ok(other) => panic!("no composite: {other:?}"),
        Err(refusal) => return Some((refusal.word, refusal.at)),
    };
    check_document(&document)
        .err()
        .map(|refusal| (refusal.word, refusal.at))
}

fn invalid(from: &str, to: &str) {
    assert_eq!(
        refusal(&edited(from, to)),
        Some((RefusalWord::InvalidParameter, "net/brain".to_owned())),
        "{to}"
    );
}

#[test]
fn the_base_document_is_admitted() {
    assert_eq!(refusal(&base()), None);
}

/// Fault 1: a port named `y_true`, or with a character modelspec does not take.
#[test]
fn a_port_named_like_the_target_or_not_lowerable_is_refused() {
    invalid(
        "          - {name: x, type: {tensor: [f32, [1, 3]]}}\n        outputs",
        "          - {name: y_true, type: {tensor: [f32, [1, 3]]}}\n        outputs",
    );
}

/// Fault 2: two output ports, or no input port.
#[test]
fn one_output_and_at_least_one_input() {
    invalid(
        "          - {name: y, type: {tensor: [f32, [1, 3]]}}\n        model",
        "          - {name: y, type: {tensor: [f32, [1, 3]]}}\n          - {name: z, type: \
         {tensor: [f32, [1, 3]]}}\n        model",
    );
    invalid(
        "        inputs:\n          - {name: x, type: {tensor: [f32, [1, 3]]}}\n        outputs",
        "        inputs: []\n        outputs",
    );
}

/// Fault 3: a `train` that does not fit its shape.
#[test]
fn a_train_outside_its_shape_is_refused() {
    invalid("          loss: mse\n", "          loss: mae\n");
    invalid("          steps: 200\n", "          steps: 0\n");
    invalid("          steps: 200\n", "          steps: 1000001\n");
    invalid("          seed: 7\n", "          seed: -1\n");
    invalid("{sgd: {lr: 0.5}}", "{sgd: {lr: 0.0000001}}");
    invalid("{sgd: {lr: 0.5}}", "{sgd: {lr: 1001}}");
    invalid("{sgd: {lr: 0.5}}", "{adam: {lr: 0.5}}");
    invalid("{sgd: {lr: 0.5}}", "{sgd: {lr: 0.5}, adam: {lr: 0.5}}");
    invalid(
        "          seed: 7\n",
        "          seed: 7\n          epochs: 3\n",
    );
    invalid("          seed: 7\n", "");
}

/// Fault 4: a feature that is no input port, one named twice, an input that is no feature.
#[test]
fn the_features_are_the_input_ports() {
    invalid("features: [x]", "features: [z]");
    invalid("features: [x]", "features: [x, x]");
    invalid("features: [x]", "features: []");
}

/// Fault 5: an output that is not `f32`.
#[test]
fn the_output_is_f32() {
    let text = base()
        .replace(
            "          - {name: y, type: {tensor: [f32, [1, 3]]}}\n        model",
            "          - {name: y, type: {tensor: [i32, [1, 3]]}}\n        model",
        )
        .replace(
            "    - {name: y, type: {tensor: [f32, [1, 3]]}}\n  instances",
            "    - {name: y, type: {tensor: [i32, [1, 3]]}}\n  instances",
        );
    assert_eq!(
        refusal(&text),
        Some((RefusalWord::InvalidParameter, "net/brain".to_owned()))
    );
}

/// Fault 6: a `weights` that is neither `none` nor `blake3:` and 64 lower-case hex digits.
#[test]
fn weights_is_none_or_a_digest() {
    invalid("        weights: none\n", "        weights: blake3:abc\n");
    invalid(
        "        weights: none\n",
        &format!("        weights: blake3:{}\n", "A".repeat(64)),
    );
    invalid(
        "        weights: none\n",
        &format!("        weights: {}\n", "a".repeat(64)),
    );
    assert_eq!(
        refusal(&edited(
            "        weights: none\n",
            &format!("        weights: blake3:{}\n", "a".repeat(64))
        )),
        None
    );
}

/// Fault 7: a model that is empty or only white space.
#[test]
fn the_model_has_text() {
    let text = base();
    let start = text.find("        model: |").expect("a model");
    let end = text.find("        weights:").expect("weights");
    let empty = format!("{}        model: \"  \"\n{}", &text[..start], &text[end..]);
    assert_eq!(
        refusal(&empty),
        Some((RefusalWord::InvalidParameter, "net/brain".to_owned()))
    );
}

/// The faults in the order of the rule: a port fault (1) before a train fault (3).
#[test]
fn the_first_fault_in_rule_order_is_named() {
    let text = edited("steps: 200", "steps: 0").replace(
        "          - {name: x, type: {tensor: [f32, [1, 3]]}}\n        outputs",
        "          - {name: x, type: bool}\n        outputs",
    );
    let document = match read(&text) {
        Ok(Document::Composite(document)) => document,
        other => panic!("{other:?}"),
    };
    let refusal = check_document(&document).expect_err("refused");
    assert_eq!(refusal.word, RefusalWord::InvalidParameter);
    assert!(refusal.detail.contains("tensor"), "{refusal}");
}

/// A target that is no signal of the composite, or a port of the node itself, is refused by the
/// reader at `train.target`.
#[test]
fn a_target_is_a_signal_path_of_the_composite() {
    let at = "composite.instances[0].params.train.target";
    for target in ["nothing", "brain.y", "ghost.z", "x.y.z", "\"\""] {
        assert_eq!(
            refusal(&edited("target: truth", &format!("target: {target}"))),
            Some((RefusalWord::MalformedDocument, at.to_owned())),
            "{target}"
        );
    }
}

/// A tensor value: its shape's count of numbers, `f32` finite, nested once per dimension.
#[test]
fn a_tensor_value_holds_its_shape_of_numbers() {
    let tick = "{in: {x: [[1.0, 0.0, 0.0]], truth: [[1.0, 0.0, 0.0]]}";
    for value in [
        "[[1.0, 0.0]]",
        "[1.0, 0.0, 0.0]",
        "[[1.0, 0.0, .nan]]",
        "[[1.0, 0.0, .inf]]",
        "[[1.0, 0.0, 1e39]]",
        "[[1.0, 0.0, \"0.5\"]]",
        "[[1.0, 0.0, true]]",
    ] {
        let text = edited(
            tick,
            &format!("{{in: {{x: {value}, truth: [[1.0, 0.0, 0.0]]}}"),
        );
        match refusal(&text) {
            Some((RefusalWord::MalformedDocument, at)) => {
                assert!(
                    at.starts_with("composite.scenarios[0].ticks[0]"),
                    "{value}: {at}"
                );
            }
            other => panic!("{value}: {other:?}"),
        }
    }
    for value in ["[[1, 0, 0]]", "[[0.25, -0.5, 3.0e2]]"] {
        let text = edited(
            tick,
            &format!("{{in: {{x: {value}, truth: [[1.0, 0.0, 0.0]]}}"),
        );
        assert_eq!(refusal(&text), None, "{value}");
    }
}
