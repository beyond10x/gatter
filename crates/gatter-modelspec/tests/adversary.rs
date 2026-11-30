//! Adversary cases for the learned node: the lowering, the lifting, the evaluation, the
//! recording, the exploration and the search, each read against the rule of
//! `spec/meta/semantics.yaml` it names.

use std::collections::BTreeMap;
use std::path::PathBuf;

use gatter_core::{
    Catalog, Circuit, CompositeDocument, Document, Learned, Path, Recording, RefusalWord, Tensor,
    Untrained, Verdict, check_document, lift, read, record, run_with,
};
use gatter_explore::{ExploreError, explore};
use gatter_modelspec::{Checkpoints, Fetched, ModelspecLifter, checkpoint_file, compile, lower};
use gatter_variant::{Search, Sequential};
use modelspec_core::compile::compile_training;
use modelspec_runtime::cpu::HostTensor;
use modelspec_runtime::train::checkpoint::Checkpoint;

use crate::support::{
    Dir, HAND, OTHER_SHAPE, fetch, lifter, scratch_file, spec_checkpoint, spec_circuit, spec_node,
    spec_text,
};

const EXAMPLE: &str = "examples/learned.yaml";

/// The checkpoints of one file, whatever the node's `weights` states.
struct Fixed(PathBuf);

impl Checkpoints for Fixed {
    fn fetch(&self, _path: &Path, _node: &Learned) -> Fetched {
        fetch(&self.0, None)
    }
}

fn fixed(file: PathBuf) -> ModelspecLifter<Fixed> {
    ModelspecLifter::new(Fixed(file))
}

fn composite_of(text: &str) -> CompositeDocument {
    match read(text) {
        Ok(Document::Composite(document)) => *document,
        other => panic!("{other:?}\n{text}"),
    }
}

fn circuit_of(text: &str) -> Circuit {
    check_document(&composite_of(text)).unwrap_or_else(|refusal| panic!("{refusal}\n{text}"))
}

fn node_at(circuit: &Circuit, path: &str) -> Learned {
    circuit
        .units()
        .iter()
        .find(|unit| unit.path.as_str() == path)
        .and_then(|unit| unit.learned().cloned())
        .unwrap_or_else(|| panic!("no learned instance `{path}`"))
}

/// A checkpoint of `node`'s model holding `values` (path, shape, elements), written to `name`.
fn checkpoint_of(node: &Learned, name: &str, values: &[(&str, Vec<u64>, Vec<f32>)]) -> PathBuf {
    let training = compile_training("node.mspec", &lower(node)).expect("the lowering compiles");
    let state: BTreeMap<_, _> = training
        .forward
        .program
        .params
        .iter()
        .map(|(id, decl)| {
            let (_, shape, data) = values
                .iter()
                .find(|(path, _, _)| *path == decl.path.as_str())
                .unwrap_or_else(|| panic!("no value for `{}`", decl.path));
            (
                *id,
                HostTensor::new(shape.clone(), data.clone()).expect("a tensor"),
            )
        })
        .collect();
    scratch_file(name, &Checkpoint::of_state(&training, 0, &state).encode())
}

fn indented(text: &str, by: usize) -> String {
    text.lines()
        .map(|line| {
            if line.is_empty() {
                String::new()
            } else {
                format!("{}{line}", " ".repeat(by))
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// A composite `net` with one learned `brain`: its inputs `ports` (name, type), each an exposed
/// input of `net` wired to it, one output `y` of type `out`, exposed, the target the exposed
/// input `truth`, and one scenario of `ticks` (lines of the `ticks` list).
fn net(ports: &[(&str, &str)], out: &str, model: &str, features: &str, ticks: &str) -> String {
    let exposed: String = ports
        .iter()
        .map(|(name, ty)| format!("    - {{name: {name}, type: {ty}}}\n"))
        .collect();
    let inputs: String = ports
        .iter()
        .map(|(name, ty)| format!("          - {{name: {name}, type: {ty}}}\n"))
        .collect();
    let wires: String = ports
        .iter()
        .map(|(name, _)| format!("    - {{from: {name}, to: brain.{name}}}\n"))
        .collect();
    format!(
        "format: gatter/1
composite:
  name: net
  summary: One learned node.
  inputs:
{exposed}    - {{name: truth, type: {out}}}
  outputs:
    - {{name: y, type: {out}}}
  instances:
    - name: brain
      kind: learned
      params:
        inputs:
{inputs}        outputs:
          - {{name: y, type: {out}}}
        model: |
{model}
        weights: blake3:{zeros}
        train:
          features: [{features}]
          target: truth
          loss: mse
          optimizer: {{sgd: {{lr: 0.5}}}}
          steps: 200
          seed: 7
  connections:
{wires}    - {{from: brain.y, to: y}}
  scenarios:
    - name: s
      ticks:
{ticks}
",
        model = indented(model, 10),
        zeros = "0".repeat(64),
    )
}

const ROW: &str = "{tensor: [f32, [1, 3]]}";

const MATMUL: &str = "param w: Tensor<f32, [3, 3]> = xavier_uniform();

fn forward(x: Tensor<f32, [1, 3]>) -> Tensor<f32, [1, 3]> {
    return matmul(x, w);
}
";

fn row(values: [f32; 3]) -> Tensor {
    Tensor::f32(vec![1, 3], &values).expect("a row")
}

fn bytes(rows: &[[f32; 3]]) -> Vec<u8> {
    rows.iter()
        .flatten()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

fn file<'a>(recording: &'a Recording, name: &str) -> &'a [u8] {
    recording
        .files
        .iter()
        .find(|(file, _)| file == name)
        .map(|(_, bytes)| bytes.as_slice())
        .unwrap_or_else(|| panic!("no file {name}: {:?}", recording.files))
}

// ---- Rule `lowering` -------------------------------------------------------------------------

/// Rule `lowering` on a node at the edges it allows: an `i32` and a four-dimensional port, the
/// features in another order than the ports, a model line of white space only, the greatest
/// `lr`, `steps` and `seed`. The text is the rule's, byte for byte.
#[test]
fn the_lowering_of_an_edge_node_is_the_rules_text_byte_for_byte() {
    let text = net(
        &[
            ("ids", "{tensor: [i32, [1]]}"),
            ("feat", "{tensor: [f32, [1, 1, 1, 2]]}"),
        ],
        ROW,
        MATMUL,
        "feat, ids",
        "        - {in: {ids: [0], feat: [[[[0.0, 1.0]]]], truth: [[1.0, 0.0, 0.0]]}, out: {y: absent}}",
    );
    let mut node = node_at(&circuit_of(&text), "brain");
    node.model = "param table: Tensor<f32, [3, 3]> = zeros();\n\n  \nfn forward(feat: Tensor<f32, [1, 1, 1, 2]>, ids: Tensor<i32, [1]>) -> Tensor<f32, [1, 3]> {\n    return embedding(table, ids);\n}\n".to_owned();
    node.training.lr = 1000.0;
    node.training.steps = 1_000_000;
    node.training.seed = u64::MAX;
    let expected = "model Node {
    param table: Tensor<f32, [3, 3]> = zeros();
\n      \n    fn forward(feat: Tensor<f32, [1, 1, 1, 2]>, ids: Tensor<i32, [1]>) -> Tensor<f32, [1, 3]> {
        return embedding(table, ids);
    }
}

train Learn {
    model = Node;
    input feat: Tensor<f32, [1, 1, 1, 2]>;
    input ids: Tensor<i32, [1]>;
    target y_true: Tensor<f32, [1, 3]>;
    loss = mse(model.forward(feat, ids), y_true);
    optimizer = sgd(lr = 1000.0);
    steps = 1000000;
    seed = 18446744073709551615;
    device = cpu;
}
";
    assert_eq!(lower(&node), expected);
}

/// Rule `lowering`: "The text has lines ended by one line feed, no tab and no carriage
/// return". A model indented with a tab never lowers to a text with one: the reader refuses
/// it as `MalformedDocument` at its `model` key, and a document it admits lowers to no tab.
#[test]
fn a_model_written_with_a_tab_lowers_to_a_text_without_a_tab() {
    let model = MATMUL.replace("    return", "\treturn");
    let text = net(
        &[("x", ROW)],
        ROW,
        &model,
        "x",
        "        - {in: {x: [[1.0, 0.0, 0.0]], truth: [[1.0, 0.0, 0.0]]}, out: {y: absent}}",
    );
    let document = match read(&text) {
        Ok(Document::Composite(document)) => *document,
        Err(refusal) => {
            assert_eq!(
                (refusal.word, refusal.at.as_str()),
                (
                    RefusalWord::MalformedDocument,
                    "composite.instances[0].params.model"
                ),
                "{refusal}"
            );
            return;
        }
        Ok(other) => panic!("{other:?}"),
    };
    let Ok(circuit) = check_document(&document) else {
        return;
    };
    let lowered = lower(&node_at(&circuit, "brain"));
    assert!(
        !lowered.contains('\t'),
        "the lowering holds a tab:\n{lowered}"
    );
}

/// Rule `lowering`: a port named like a modelspec keyword is `ModelRefused`, found when
/// modelspec compiles the text.
#[test]
fn a_port_named_like_a_modelspec_keyword_is_model_refused() {
    let text = net(
        &[("fn", ROW)],
        ROW,
        MATMUL,
        "fn",
        "        - {in: {fn: [[1.0, 0.0, 0.0]], truth: [[1.0, 0.0, 0.0]]}, out: {y: absent}}",
    );
    let node = node_at(&circuit_of(&text), "brain");
    match compile(&node, "brain.mspec") {
        Err(refusal) => {
            assert_eq!(refusal.word, RefusalWord::ModelRefused, "{refusal}");
            assert!(refusal.detail.starts_with("E-"), "{refusal}");
        }
        Ok(_) => panic!("a port named `fn` compiles"),
    }
}

/// Rule `lifting`, step 2: `dropout` anywhere in `forward`, inside the argument of another
/// operator or in a `let`, is `ModelRefused` with the detail `dropout`.
#[test]
fn dropout_nested_in_an_argument_or_a_let_is_model_refused() {
    let mut node = spec_node(EXAMPLE, "brain");
    for body in [
        "return matmul(dropout(x, p = 0.5), w);",
        "let h = relu(dropout(matmul(x, w), p = 0.25));\n    return h;",
    ] {
        node.model = MATMUL.replace("return matmul(x, w);", body);
        match compile(&node, "brain.mspec") {
            Err(refusal) => {
                assert_eq!(refusal.word, RefusalWord::ModelRefused, "{body}: {refusal}");
                assert!(refusal.detail.starts_with("dropout: "), "{body}: {refusal}");
            }
            Ok(_) => panic!("{body}: compiles for a node"),
        }
    }
}

/// `spec/meta/documents.yaml`, shape `training`: `steps` up to 1000000, `seed` up to
/// 18446744073709551615 and `lr` from 0.000001 to 1000 are admitted, so modelspec compiles
/// their lowering.
#[test]
fn the_extremes_of_the_training_settings_compile() {
    let mut node = spec_node(EXAMPLE, "brain");
    for (lr, steps, seed) in [(0.000001, 1, 0), (1000.0, 1_000_000, u64::MAX)] {
        node.training.lr = lr;
        node.training.steps = steps;
        node.training.seed = seed;
        if let Err(refusal) = compile(&node, "brain.mspec") {
            panic!("lr {lr}, steps {steps}, seed {seed}: {refusal}");
        }
    }
}

// ---- Rules `lifting` and `evaluation` --------------------------------------------------------

/// Rule `evaluation`: the parameters are read from the checkpoint by path. Two parameters,
/// declared in another order than their paths sort, each reach their own place.
#[test]
fn two_parameters_are_read_by_path_whatever_their_declared_order() {
    let mut node = spec_node(EXAMPLE, "brain");
    node.model = "param b: Tensor<f32, [1, 3]> = zeros();
param a: Tensor<f32, [3, 3]> = xavier_uniform();

fn forward(x: Tensor<f32, [1, 3]>) -> Tensor<f32, [1, 3]> {
    return add(matmul(x, a), b);
}
"
    .to_owned();
    let file = checkpoint_of(
        &node,
        "two-params.msckpt",
        &[
            (
                "Node.a",
                vec![3, 3],
                vec![0.75, 0.25, -0.5, -0.25, 0.5, 0.25, -0.5, 0.25, 0.75],
            ),
            ("Node.b", vec![1, 3], vec![0.125, 0.25, 0.5]),
        ],
    );
    let brain = compile(&node, "brain.mspec")
        .and_then(|model| model.lift(fetch(&file, None)))
        .unwrap_or_else(|refusal| panic!("{refusal}"));
    let y = brain
        .evaluate(&[&row([0.0, 1.0, 0.0])])
        .expect("evaluated")
        .expect("a value");
    assert_eq!(y.f32_elements(), [-0.125, 0.75, 0.75]);
}

/// Rule `evaluation`: "an infinity stays a value"; rule `decode`: the first of equal greatest
/// elements wins, an infinity included. The output `[inf, inf, 2]` decodes to the first
/// variant, `[-inf, -inf, -2]` to the third.
#[test]
fn an_infinite_output_stays_a_value_and_decode_takes_the_first_greatest() {
    let big = 3.0e38_f32;
    let node = spec_node(EXAMPLE, "brain");
    let file = checkpoint_of(
        &node,
        "huge.msckpt",
        &[(
            "Node.w",
            vec![3, 3],
            vec![big, big, 1.0, big, big, 1.0, big, big, 1.0],
        )],
    );
    let brain = compile(&node, "brain.mspec")
        .and_then(|model| model.lift(fetch(&file, None)))
        .unwrap_or_else(|refusal| panic!("{refusal}"));
    let y = brain
        .evaluate(&[&row([1.0, 1.0, 0.0])])
        .expect("evaluated")
        .expect("an infinity is a value");
    assert_eq!(y.f32_elements(), [f32::INFINITY, f32::INFINITY, 2.0]);
    let text = format!(
        "format: gatter/1
composite:
  name: pick
  summary: A learned row decoded.
  inputs:
    - {{name: x, type: {ROW}}}
    - {{name: truth, type: {ROW}}}
  outputs:
    - {{name: action, type: {{enum: [wait, probe, act]}}}}
  instances:
    - name: brain
      kind: learned
      params:
        inputs:
          - {{name: x, type: {ROW}}}
        outputs:
          - {{name: y, type: {ROW}}}
        model: |
{model}
        weights: blake3:{zeros}
        train:
          features: [x]
          target: truth
          loss: mse
          optimizer: {{sgd: {{lr: 0.5}}}}
          steps: 200
          seed: 7
    - name: dec
      kind: decode
      params:
        from: {ROW}
        to: {{enum: [wait, probe, act]}}
  connections:
    - {{from: x, to: brain.x}}
    - {{from: brain.y, to: dec.a}}
    - {{from: dec.z, to: action}}
  scenarios:
    - name: extremes
      ticks:
        - {{in: {{x: [[1.0, 1.0, 0.0]], truth: absent}}, out: {{action: wait}}}}
        - {{in: {{x: [[-1.0, -1.0, 0.0]], truth: absent}}, out: {{action: act}}}}
        - {{in: {{x: [[-0.0, 0.0, -0.0]], truth: absent}}, out: {{action: wait}}}}
",
        model = indented(MATMUL, 10),
        zeros = "0".repeat(64),
    );
    let document = Document::Composite(Box::new(composite_of(&text)));
    assert_eq!(run_with(&document, &Catalog::atoms(), &fixed(file)), Ok(1));
}

/// Rule `evaluation`: the result is a function of the features and the checkpoint's bytes;
/// two liftings and many evaluations give the same bits.
#[test]
fn the_evaluation_is_the_same_over_repeated_runs_and_liftings() {
    let node = spec_node(EXAMPLE, "brain");
    let file = spec_checkpoint("examples", HAND);
    let lifted = || {
        compile(&node, "brain.mspec")
            .and_then(|model| model.lift(fetch(&file, Some(HAND))))
            .unwrap_or_else(|refusal| panic!("{refusal}"))
    };
    let (one, two) = (lifted(), lifted());
    let x = row([0.1, 0.7, 0.3]);
    let first = one.evaluate(&[&x]).expect("evaluated").expect("a value");
    for _ in 0..200 {
        assert_eq!(one.evaluate(&[&x]), Ok(Some(first.clone())));
        assert_eq!(two.evaluate(&[&x]), Ok(Some(first.clone())));
    }
}

/// Rule `evaluation`: when modelspec's interpreter refuses its arguments (an `i32` feature
/// holding an id outside the table of an `embedding`), the evaluation is an error carrying
/// modelspec's message, not `absent`; the command it stops exits 4 (`tests/faults.rs`).
#[test]
fn an_id_outside_the_embedding_table_is_an_evaluation_error() {
    let text = net(
        &[("ids", "{tensor: [i32, [1]]}")],
        ROW,
        "param table: Tensor<f32, [3, 3]> = xavier_uniform();

fn forward(ids: Tensor<i32, [1]>) -> Tensor<f32, [1, 3]> {
    return embedding(table, ids);
}
",
        "ids",
        "        - {in: {ids: [0], truth: [[1.0, 0.0, 0.0]]}, out: {y: absent}}",
    );
    let node = node_at(&circuit_of(&text), "brain");
    let file = checkpoint_of(
        &node,
        "table.msckpt",
        &[(
            "Node.table",
            vec![3, 3],
            vec![0.75, 0.25, -0.5, -0.25, 0.5, 0.25, -0.5, 0.25, 0.75],
        )],
    );
    let brain = compile(&node, "brain.mspec")
        .and_then(|model| model.lift(fetch(&file, None)))
        .unwrap_or_else(|refusal| panic!("{refusal}"));
    let id = |value: i32| Tensor::i32(vec![1], vec![value]).expect("an id");
    assert_eq!(
        brain
            .evaluate(&[&id(1)])
            .map(|y| y.map(|y| y.f32_elements())),
        Ok(Some(vec![-0.25, 0.5, 0.25]))
    );
    for outside in [3, -1, i32::MAX, i32::MIN] {
        match brain.evaluate(&[&id(outside)]) {
            Err(message) => assert!(
                message.contains(&format!("id {outside}")) && message.contains("3 rows"),
                "{outside}: {message}"
            ),
            Ok(value) => panic!("{outside}: {value:?}"),
        }
    }
}

/// Rule `lifting`, step 3, several faults at once: a checkpoint whose first parameter in path
/// order has another shape and which adds a parameter after it is refused with `shape`, the
/// first difference walking the parameters in path order (E-CKPT-003 as modelspec 0.28.0
/// compares); one that adds a parameter sorting before the model's is refused with `parameter`.
#[test]
fn several_manifest_faults_give_the_first_in_path_order() {
    let node = spec_node(EXAMPLE, "brain");
    for (model, values, word) in [
        (
            "param w: Tensor<f32, [3, 2]> = xavier_uniform();\nparam z: Tensor<f32, [1, 3]> = zeros();\n\nfn forward(x: Tensor<f32, [1, 3]>) -> Tensor<f32, [1, 3]> {\n    return add(matmul(x, matmul(w, transpose(w))), z);\n}\n",
            vec![
                ("Node.w", vec![3, 2], vec![0.0; 6]),
                ("Node.z", vec![1, 3], vec![0.0; 3]),
            ],
            "shape",
        ),
        (
            "param a: Tensor<f32, [1, 3]> = zeros();\nparam w: Tensor<f32, [3, 2]> = xavier_uniform();\n\nfn forward(x: Tensor<f32, [1, 3]>) -> Tensor<f32, [1, 3]> {\n    return add(matmul(x, matmul(w, transpose(w))), a);\n}\n",
            vec![
                ("Node.a", vec![1, 3], vec![0.0; 3]),
                ("Node.w", vec![3, 2], vec![0.0; 6]),
            ],
            "parameter",
        ),
    ] {
        let mut other = node.clone();
        other.model = model.to_owned();
        let file = checkpoint_of(&other, &format!("faults-{word}.msckpt"), &values);
        match compile(&node, "brain.mspec")
            .expect("the example compiles")
            .lift(fetch(&file, None))
        {
            Err(refusal) => {
                assert_eq!(refusal.word, RefusalWord::CheckpointMismatch, "{refusal}");
                assert!(
                    refusal.detail.starts_with(&format!("{word}: E-CKPT-003")),
                    "{word}: {refusal}"
                );
            }
            Ok(_) => panic!("{word}: lifted"),
        }
    }
}

/// Rule `lifting`, step 3: an empty file and a file cut inside its header are refused by
/// modelspec's reader, with its code.
#[test]
fn an_empty_or_header_only_checkpoint_names_a_reader_code() {
    let node = spec_node(EXAMPLE, "brain");
    let good = std::fs::read(spec_checkpoint("examples", HAND)).expect("the committed file");
    for (name, cut) in [("empty.msckpt", 0), ("header.msckpt", 16)] {
        let file = scratch_file(name, &good[..cut]);
        match compile(&node, "brain.mspec")
            .expect("compiles")
            .lift(fetch(&file, None))
        {
            Err(refusal) => {
                assert_eq!(refusal.word, RefusalWord::CheckpointMismatch, "{refusal}");
                assert!(refusal.detail.starts_with("E-CKPT-00"), "{name}: {refusal}");
            }
            Ok(_) => panic!("{name}: lifted"),
        }
    }
}

/// Rule `lifting`, step 3: the file `weights` names, beside the document, holding the bytes of
/// another checkpoint (its name's digest is not its bytes') is `digest`, before modelspec reads
/// it.
#[test]
fn a_file_whose_name_is_not_its_digest_is_detail_digest() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("adversary-misnamed");
    std::fs::create_dir_all(&dir).expect("a directory");
    let other = std::fs::read(spec_checkpoint("refusals", OTHER_SHAPE)).expect("a file");
    std::fs::write(dir.join(checkpoint_file(HAND)), other).expect("written");
    match lift(
        spec_circuit(EXAMPLE),
        &ModelspecLifter::new(Dir(dir)),
        Untrained::Refuse,
    ) {
        Err(refusal) => {
            assert_eq!(
                (refusal.word, refusal.at.as_str()),
                (RefusalWord::CheckpointMismatch, "policy/brain")
            );
            assert!(refusal.detail.starts_with("digest: "), "{refusal}");
            assert!(refusal.detail.contains(OTHER_SHAPE), "{refusal}");
        }
        Ok(_) => panic!("lifted"),
    }
}

// ---- Rule `recording` ------------------------------------------------------------------------

fn recorded(text: &str, path: &str) -> Recording {
    let circuit = lift(circuit_of(text), &lifter("examples"), Untrained::Absent)
        .unwrap_or_else(|refusal| panic!("{refusal}"));
    record(&circuit, path)
        .expect("a learned instance")
        .unwrap_or_else(|refusal| panic!("{refusal}"))
}

const LOW: [f32; 3] = [1.0, 0.0, 0.0];
const MID: [f32; 3] = [0.0, 1.0, 0.0];
const HIGH: [f32; 3] = [0.0, 0.0, 1.0];

/// Rule `recording` on `spec/examples/learned.yaml`: one sample per tick with `level` and
/// `truth` present, in tick order, the feature the encoded level and the target the encoded
/// truth, read from the signal `enc_truth.z`.
#[test]
fn the_recording_of_the_example_is_its_six_samples_in_tick_order() {
    let recording = recorded(&spec_text(EXAMPLE), "brain");
    assert_eq!(recording.samples, 6);
    let order = [LOW, MID, HIGH, MID, LOW, HIGH];
    assert_eq!(file(&recording, "x.f32"), bytes(&order));
    assert_eq!(file(&recording, "y_true.f32"), bytes(&order));
    let names: Vec<&str> = recording
        .files
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(names, ["x.f32", "y_true.f32"]);
}

/// Rule `recording`: a tick whose target is `absent` is no sample, and the samples of a
/// scenario follow those of the scenario before; the target is the signal's value, not the
/// feature's.
#[test]
fn an_absent_target_is_no_sample_and_scenarios_follow_in_order() {
    let text = spec_text(EXAMPLE)
        .replace(
            "        - {in: {level: absent, truth: wait}, out: {action: absent}}\n",
            "        - {in: {level: absent, truth: wait}, out: {action: absent}}\n        - {in: {level: high, truth: absent}, out: {action: act}}\n    - name: second\n      summary: One more tick.\n      ticks:\n        - {in: {level: mid, truth: act}, out: {action: probe}}\n",
        );
    let recording = recorded(&text, "brain");
    assert_eq!(recording.samples, 7);
    assert_eq!(
        file(&recording, "x.f32"),
        bytes(&[LOW, MID, HIGH, MID, LOW, HIGH, MID])
    );
    assert_eq!(
        file(&recording, "y_true.f32"),
        bytes(&[LOW, MID, HIGH, MID, LOW, HIGH, HIGH])
    );
}

/// Rule `recording`: a sample only when every input port is present; with two inputs, a tick
/// with one of them absent is skipped, and each port has its own file in its dtype.
#[test]
fn a_tick_with_one_of_two_inputs_absent_is_no_sample() {
    let text = net(
        &[("x", ROW), ("ids", "{tensor: [i32, [1]]}")],
        ROW,
        "param w: Tensor<f32, [3, 3]> = xavier_uniform();

fn forward(x: Tensor<f32, [1, 3]>, ids: Tensor<i32, [1]>) -> Tensor<f32, [1, 3]> {
    return add(matmul(x, w), embedding(w, ids));
}
",
        "x, ids",
        "        - {in: {x: [[1.0, 0.0, 0.0]], ids: absent, truth: [[1.0, 0.0, 0.0]]}, out: {y: absent}}
        - {in: {x: [[0.0, 1.0, 0.0]], ids: [2], truth: [[0.0, 0.0, 1.0]]}, out: {y: absent}}
        - {in: {x: absent, ids: [1], truth: [[0.0, 1.0, 0.0]]}, out: {y: absent}}",
    )
    .replace(&format!("blake3:{}", "0".repeat(64)), "none");
    let recording = record(&circuit_of(&text), "brain")
        .expect("a learned instance")
        .unwrap_or_else(|refusal| panic!("{refusal}"));
    assert_eq!(recording.samples, 1);
    assert_eq!(file(&recording, "x.f32"), bytes(&[MID]));
    assert_eq!(file(&recording, "ids.i32"), 2_i32.to_le_bytes());
    assert_eq!(file(&recording, "y_true.f32"), bytes(&[HIGH]));
}

/// Rule `learned` and rule `recording` in an entry: a bare target is an exposed input of the
/// composite that holds the instance, the entry, and its value is what drives that input.
#[test]
fn a_node_in_an_entry_records_its_bare_target_from_the_entry_input() {
    let text = format!(
        "format: gatter/1
composites:
  - name: inner
    summary: A learned node and its teacher.
    inputs:
      - {{name: x, type: {ROW}}}
      - {{name: t, type: {ROW}}}
    outputs:
      - {{name: y, type: {ROW}}}
    instances:
      - name: brain
        kind: learned
        params:
          inputs:
            - {{name: x, type: {ROW}}}
          outputs:
            - {{name: y, type: {ROW}}}
          model: |
{model}
          weights: none
          train:
            features: [x]
            target: t
            loss: mse
            optimizer: {{sgd: {{lr: 0.5}}}}
            steps: 200
            seed: 7
    connections:
      - {{from: x, to: brain.x}}
      - {{from: brain.y, to: y}}
composite:
  name: net
  summary: The entry, fed.
  inputs:
    - {{name: a, type: {ROW}}}
    - {{name: truth, type: {ROW}}}
  outputs:
    - {{name: y, type: {ROW}}}
  instances:
    - {{name: sub, kind: inner}}
  connections:
    - {{from: a, to: sub.x}}
    - {{from: truth, to: sub.t}}
    - {{from: sub.y, to: y}}
  scenarios:
    - name: s
      ticks:
        - {{in: {{a: [[1.0, 0.0, 0.0]], truth: [[0.0, 0.0, 1.0]]}}, out: {{y: absent}}}}
        - {{in: {{a: [[0.0, 1.0, 0.0]], truth: absent}}, out: {{y: absent}}}}
        - {{in: {{a: [[0.0, 0.0, 1.0]], truth: [[0.0, 1.0, 0.0]]}}, out: {{y: absent}}}}
",
        model = indented(MATMUL, 12),
    );
    let recording = record(&circuit_of(&text), "sub/brain")
        .expect("a learned instance")
        .unwrap_or_else(|refusal| panic!("{refusal}"));
    assert_eq!(recording.samples, 2);
    assert_eq!(file(&recording, "x.f32"), bytes(&[LOW, HIGH]));
    assert_eq!(file(&recording, "y_true.f32"), bytes(&[HIGH, MID]));
}

// ---- Rules `explore` and `search` ------------------------------------------------------------

/// Rule `explore`: a register of a tensor type is refused at its state, `NonFiniteType`, though
/// its tensor ports are wires inside the circuit.
#[test]
fn a_tensor_register_is_refused_at_its_state() {
    let text = spec_text(EXAMPLE)
        .replace(
            "    - {from: enc_level.z, to: brain.x}\n",
            "    - {from: enc_level.z, to: r.d}\n    - {from: r.q, to: brain.x}\n",
        )
        .replace(
            "    - name: dec\n",
            "    - name: r\n      kind: register\n      params:\n        t: {tensor: [f32, [1, 3]]}\n        init: [[0.0, 0.0, 0.0]]\n    - name: dec\n",
        );
    let circuit = lift(circuit_of(&text), &lifter("examples"), Untrained::Refuse)
        .unwrap_or_else(|refusal| panic!("{refusal}"));
    match explore(&circuit, 1) {
        Err(ExploreError::Refused(refusal)) => assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (RefusalWord::NonFiniteType, "policy/r.state"),
            "{refusal}"
        ),
        Err(error) => panic!("{error}"),
        Ok(_) => panic!("a tensor register is explored"),
    }
}

/// Rule `search`: a `kind` point next to a learned node, over two entries that read its output,
/// evaluates the node in every variant: the entry that decodes the row passes, the one that
/// decodes the reversed row fails the scenario, which a variant runs before its properties.
#[test]
fn a_kind_point_beside_a_learned_node_evaluates_it_in_each_variant() {
    let head = |name: &str, table: &str| {
        format!(
            "  - name: {name}
    summary: Decodes a row of scores.
    inputs:
      - {{name: s, type: {ROW}}}
    outputs:
      - {{name: a, type: {{enum: [wait, probe, act]}}}}
    instances:
      - name: d
        kind: decode
        params:
          from: {ROW}
          to: {{enum: [wait, probe, act]}}
      - name: m
        kind: map
        params:
          from: {{enum: [wait, probe, act]}}
          to: {{enum: [wait, probe, act]}}
          table:
{table}
    connections:
      - {{from: s, to: d.a}}
      - {{from: d.z, to: m.a}}
      - {{from: m.z, to: a}}
"
        )
    };
    let same = "            - {in: wait, out: wait}\n            - {in: probe, out: probe}\n            - {in: act, out: act}";
    let reversed = "            - {in: wait, out: act}\n            - {in: probe, out: probe}\n            - {in: act, out: wait}";
    let base = spec_text(EXAMPLE);
    let body = base
        .split_once("format: gatter/1\n")
        .map(|(_, body)| body)
        .expect("the format line");
    let text = format!(
        "format: gatter/1\ncomposites:\n{}{}{}search:\n  mode: exhaustive\n  require: [action-follows-level]\n  points:\n    - {{name: h, point: kind, at: dec, values: [head_a, head_b]}}\n",
        head("head_a", same),
        head("head_b", reversed),
        body.replace(
            "    - name: dec\n      kind: decode\n      params:\n        from: {tensor: [f32, [1, 3]]}\n        to: {enum: [wait, probe, act]}\n",
            "    - {name: dec, kind: head_a}\n",
        )
        .replace("{from: brain.y, to: dec.a}", "{from: brain.y, to: dec.s}")
        .replace("{from: dec.z, to: action}", "{from: dec.a, to: action}")
    );
    let document = composite_of(&text);
    let search = Search::new(&document).unwrap_or_else(|refusal| panic!("{refusal}"));
    let table = search
        .run_with(&Sequential, &lifter("examples"))
        .unwrap_or_else(|error| panic!("{error:?}"));
    let verdicts: Vec<Verdict> = table.rows.iter().map(|row| row.verdict).collect();
    assert_eq!(verdicts, [Verdict::Passes, Verdict::FailsScenarios]);
}
