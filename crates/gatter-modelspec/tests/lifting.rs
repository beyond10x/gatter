//! Rules `lifting` and `evaluation` over modelspec 0.28.0 and the committed checkpoints: the
//! example's scenario and exploration, the atom's scenarios, every `CheckpointMismatch` in the
//! order of E-CKPT-003, `ModelRefused`, and a NaN made `absent`.

use std::collections::BTreeMap;

use gatter_core::{
    Catalog, Document, Learned, Refusal, RefusalWord, RunError, Tensor, Untrained, lift, run_with,
};
use gatter_explore::explore;
use gatter_modelspec::{Fetched, Model, compile, lower};
use modelspec_core::artifact::ContentHash;
use modelspec_core::compile::compile_training;
use modelspec_runtime::cpu::HostTensor;
use modelspec_runtime::train::checkpoint::{self, Checkpoint};

use crate::support::{
    HAND, OTHER_SHAPE, fetch, lifter, scratch_file, spec_checkpoint, spec_circuit, spec_composite,
    spec_document, spec_node,
};

const EXAMPLE: &str = "examples/learned.yaml";

fn compiled(node: &Learned) -> Model {
    compile(node, "brain.mspec").unwrap_or_else(|refusal| panic!("{refusal}"))
}

/// The refusal of lifting `node` from `fetched`.
fn refused(node: &Learned, fetched: Fetched) -> Refusal {
    match compiled(node).lift(fetched) {
        Ok(_) => panic!("lifted"),
        Err(refusal) => refusal,
    }
}

/// A `CheckpointMismatch` whose detail starts with `word`.
fn assert_mismatch(refusal: &Refusal, word: &str) {
    assert_eq!(refusal.word, RefusalWord::CheckpointMismatch, "{refusal}");
    assert!(
        refusal.detail.starts_with(&format!("{word}: ")),
        "{word}: {refusal}"
    );
}

#[test]
fn the_example_passes_its_scenario_over_the_committed_checkpoint() {
    let document = spec_document(EXAMPLE);
    assert_eq!(
        run_with(&document, &Catalog::atoms(), &lifter("examples")),
        Ok(1)
    );
}

#[test]
fn the_example_explores_as_it_states_over_the_committed_checkpoint() {
    let expected = spec_composite(EXAMPLE)
        .explore
        .expect("learned.yaml explores");
    let circuit = lift(
        spec_circuit(EXAMPLE),
        &lifter("examples"),
        Untrained::Refuse,
    )
    .unwrap_or_else(|refusal| panic!("{refusal}"));
    let exploration =
        explore(&circuit, expected.bound).unwrap_or_else(|refusal| panic!("{refusal}"));
    assert_eq!(
        Some(exploration.expect()),
        expected.expect,
        "the exploration of spec/{EXAMPLE}"
    );
}

/// The atom's scenarios state raw tensors, exact in `f32`: modelspec's interpreter gives them.
#[test]
fn the_atom_passes_its_scenarios_over_the_committed_checkpoint() {
    let document = spec_document("atoms/learned.yaml");
    assert_eq!(
        run_with(&document, &Catalog::atoms(), &lifter("atoms")),
        Ok(3)
    );
}

/// The two refusal documents whose word modelspec decides, run with modelspec and the
/// checkpoints beside them.
#[test]
fn the_refusal_documents_of_lifting_are_refused_with_their_word() {
    for (path, word, detail) in [
        (
            "refusals/learned-checkpoint-mismatch.yaml",
            RefusalWord::CheckpointMismatch,
            "shape: E-CKPT-003",
        ),
        (
            "refusals/learned-model-refused.yaml",
            RefusalWord::ModelRefused,
            "E-TYPE-",
        ),
    ] {
        let document = spec_composite(path);
        let expected = document.refuse.clone().expect("a refusal document");
        match run_with(
            &Document::Composite(Box::new(document)),
            &Catalog::atoms(),
            &lifter("refusals"),
        ) {
            Err(RunError::Refused(refusal)) => {
                assert_eq!(
                    (refusal.word, refusal.at.as_str()),
                    (word, expected.at.as_str()),
                    "{refusal}"
                );
                assert!(refusal.detail.starts_with(detail), "{path}: {refusal}");
            }
            other => panic!("spec/{path} gives {other:?}"),
        }
    }
}

#[test]
fn the_evaluation_is_the_row_of_w_the_feature_selects() {
    let node = spec_node(EXAMPLE, "brain");
    let file = spec_checkpoint("examples", HAND);
    let brain = compiled(&node)
        .lift(fetch(&file, Some(HAND)))
        .unwrap_or_else(|refusal| panic!("{refusal}"));
    let x = Tensor::f32(vec![1, 3], &[0.0, 1.0, 0.0]).expect("a tensor");
    let y = brain.evaluate(&[&x]).expect("evaluated").expect("a value");
    assert_eq!(y.f32_elements(), [-0.25, 0.5, 0.25]);
    assert_eq!(y.dims(), [1, 3]);
}

/// An output with a NaN is `Ok(None)`, which the tick makes `absent` (rule `evaluation`): a NaN
/// weight makes a NaN in the product.
#[test]
fn an_output_with_a_nan_is_no_value() {
    let node = spec_node(EXAMPLE, "brain");
    let text = lower(&node);
    let training = compile_training("brain.mspec", &text).expect("compiles");
    let values: BTreeMap<_, _> = training
        .forward
        .program
        .params
        .keys()
        .map(|id| {
            let mut data = vec![0.0_f32; 9];
            data[0] = f32::NAN;
            (*id, HostTensor::new(vec![3, 3], data).expect("a tensor"))
        })
        .collect();
    let bytes = Checkpoint::of_state(&training, 0, &values).encode();
    let file = scratch_file("nan.msckpt", &bytes);
    let brain = compiled(&node)
        .lift(fetch(&file, None))
        .unwrap_or_else(|refusal| panic!("{refusal}"));
    let first = Tensor::f32(vec![1, 3], &[1.0, 0.0, 0.0]).expect("a tensor");
    assert_eq!(brain.evaluate(&[&first]), Ok(None));
}

#[test]
fn a_missing_file_is_detail_file() {
    let node = spec_node(EXAMPLE, "brain");
    let file = spec_checkpoint("examples", &"0".repeat(64));
    assert_mismatch(&refused(&node, fetch(&file, Some(&"0".repeat(64)))), "file");
}

#[test]
fn a_file_of_another_digest_is_detail_digest() {
    let node = spec_node(EXAMPLE, "brain");
    let file = spec_checkpoint("examples", HAND);
    let wrong = "1".repeat(64);
    assert_mismatch(&refused(&node, fetch(&file, Some(&wrong))), "digest");
}

/// A file modelspec's reader refuses gives its code: a broken header E-CKPT-001, a file cut
/// short E-CKPT-002, a payload that is not its hash E-CKPT-004.
#[test]
fn a_file_the_reader_refuses_names_its_code() {
    let node = spec_node(EXAMPLE, "brain");
    let good = std::fs::read(spec_checkpoint("examples", HAND)).expect("the committed file");
    let mut magic = good.clone();
    magic[0] = b'X';
    let mut payload = good.clone();
    if let Some(last) = payload.last_mut() {
        *last ^= 0x01;
    }
    let short = &good[..good.len() - 4];
    for (name, bytes, code) in [
        ("magic.msckpt", &magic[..], "E-CKPT-001"),
        ("short.msckpt", short, "E-CKPT-002"),
        ("payload.msckpt", &payload[..], "E-CKPT-004"),
    ] {
        let file = scratch_file(name, bytes);
        let refusal = refused(&node, fetch(&file, None));
        assert_mismatch(&refusal, code);
    }
}

/// A manifest that is not the model's, the first difference in the order of E-CKPT-003: a
/// parameter path before a shape before the schema hash. Each file below also differs in
/// everything after its first difference.
#[test]
fn a_manifest_of_another_model_names_its_first_difference() {
    let node = spec_node(EXAMPLE, "brain");
    let shape = spec_checkpoint("refusals", OTHER_SHAPE);
    assert_mismatch(&refused(&node, fetch(&shape, Some(OTHER_SHAPE))), "shape");
    let mut renamed = node.clone();
    renamed.model = renamed.model.replace(" w", " v");
    let training = compile_training("v.mspec", &lower(&renamed)).expect("compiles");
    let values: BTreeMap<_, _> = training
        .forward
        .program
        .params
        .keys()
        .map(|id| {
            (
                *id,
                HostTensor::new(vec![3, 3], vec![0.0; 9]).expect("a tensor"),
            )
        })
        .collect();
    let file = scratch_file(
        "renamed.msckpt",
        &Checkpoint::of_state(&training, 0, &values).encode(),
    );
    let refusal = refused(&node, fetch(&file, None));
    assert_mismatch(&refusal, "parameter");
    assert!(refusal.detail.contains("`Node.v`"), "{refusal}");
    let mut other =
        checkpoint::read(&spec_checkpoint("examples", HAND)).expect("the committed file");
    other.schema_hash = ContentHash("0".repeat(64));
    let file = scratch_file("schema.msckpt", &other.encode());
    assert_mismatch(&refused(&node, fetch(&file, None)), "schema_hash");
}

#[test]
fn a_model_with_dropout_is_refused() {
    let mut node = spec_node(EXAMPLE, "brain");
    node.model = node.model.replace(
        "return matmul(x, w);",
        "return dropout(matmul(x, w), p = 0.5);",
    );
    match compile(&node, "brain.mspec") {
        Err(refusal) => {
            assert_eq!(refusal.word, RefusalWord::ModelRefused, "{refusal}");
            assert!(refusal.detail.starts_with("dropout: "), "{refusal}");
        }
        Ok(_) => panic!("a model with dropout compiles for a node"),
    }
}

#[test]
fn a_model_the_compiler_refuses_names_its_code() {
    let mut node = spec_node(EXAMPLE, "brain");
    node.model = "param w: Tensor<f32, [3, 3]> = xavier_uniform();\n".to_owned();
    match compile(&node, "brain.mspec") {
        Err(refusal) => {
            assert_eq!(refusal.word, RefusalWord::ModelRefused, "{refusal}");
            assert!(refusal.detail.starts_with("E-"), "{refusal}");
        }
        Ok(_) => panic!("a model without forward compiles"),
    }
}
