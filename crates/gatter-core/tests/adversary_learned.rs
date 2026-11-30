//! Adversary cases for the learned node in the kernel: the `train.target` of a node in an
//! entry, and the IO-free boundary of the kernel crate that links modelspec.

use gatter_core::{Document, RefusalWord, check_document, read};

use crate::boundary::io_uses;

/// Rule `learned`: a target of another type than the output is `TypeMismatch` at
/// `<composite>/<instance>.train.target`, the path from the outermost composite (rule `nest`,
/// `spec/meta/documents.yaml` shape `path`); for a node in an entry instantiated as `sub` of
/// `net`, that is `net/sub/brain.train.target`.
#[test]
fn a_target_of_another_type_in_an_entry_is_named_at_its_full_path() {
    let text = "format: gatter/1
composites:
  - name: inner
    summary: A learned node whose teacher is an enum.
    inputs:
      - {name: x, type: {tensor: [f32, [1, 3]]}}
      - {name: t, type: {enum: [a, b, c]}}
    outputs:
      - {name: y, type: {tensor: [f32, [1, 3]]}}
    instances:
      - name: brain
        kind: learned
        params:
          inputs:
            - {name: x, type: {tensor: [f32, [1, 3]]}}
          outputs:
            - {name: y, type: {tensor: [f32, [1, 3]]}}
          model: |
            param w: Tensor<f32, [3, 3]> = xavier_uniform();
          weights: none
          train:
            features: [x]
            target: t
            loss: mse
            optimizer: {sgd: {lr: 0.5}}
            steps: 200
            seed: 7
    connections:
      - {from: x, to: brain.x}
      - {from: brain.y, to: y}
composite:
  name: net
  summary: The entry, fed.
  inputs:
    - {name: a, type: {tensor: [f32, [1, 3]]}}
    - {name: truth, type: {enum: [a, b, c]}}
  outputs:
    - {name: y, type: {tensor: [f32, [1, 3]]}}
  instances:
    - {name: sub, kind: inner}
  connections:
    - {from: a, to: sub.x}
    - {from: truth, to: sub.t}
    - {from: sub.y, to: y}
";
    let document = match read(text) {
        Ok(Document::Composite(document)) => document,
        other => panic!("{other:?}"),
    };
    match check_document(&document) {
        Err(refusal) => assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (RefusalWord::TypeMismatch, "net/sub/brain.train.target"),
            "{refusal}"
        ),
        Ok(_) => panic!("admitted"),
    }
}

/// The boundary of a kernel crate is meant to see every way to a file. `gatter-modelspec`
/// links `modelspec-runtime`, whose public functions read and write files themselves
/// (`train::checkpoint::read` and `write`, `train::data`): a kernel source that calls one does
/// IO without naming `std`, and no forbidden crate or feature is linked for it. The source scan
/// should name such a call.
#[test]
fn the_source_scan_names_a_modelspec_function_that_does_io() {
    for source in [
        "let read = modelspec_runtime::train::checkpoint::read(path);",
        "use modelspec_runtime::train::checkpoint::write;",
    ] {
        assert_ne!(io_uses(source), Vec::<String>::new(), "{source}");
    }
}
