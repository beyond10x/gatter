//! Reading the files of `spec/` (tests may do IO; the kernel does not).

use std::path::PathBuf;
use std::rc::Rc;

use gatter_core::{
    Brain, Composite, CompositeDocument, Document, ExpectedRefusal, Learned, Lifter, Path, Refusal,
    RefusalWord, RunError, ScenarioFailure, Tensor, read,
};
use serde::Deserialize;

/// A run of scenarios that may end only in a scenario failure: the failure, or the test fails.
pub fn failed(run: Result<(), RunError>) -> Result<(), ScenarioFailure> {
    run.map_err(|error| match error {
        RunError::Failed(failure) => failure,
        other => panic!("not a scenario failure: {other}"),
    })
}

/// The repository's `spec/` directory.
pub fn spec_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec")
}

/// The text of `spec/<path>`.
pub fn spec_text(path: &str) -> String {
    let file = spec_dir().join(path);
    std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display()))
}

/// `spec/<path>` read as a `gatter/1` document; the test fails on a refusal.
pub fn spec_document(path: &str) -> Document {
    read(&spec_text(path)).unwrap_or_else(|refusal| panic!("spec/{path} is refused: {refusal}"))
}

/// `spec/<path>` read as a composite document.
pub fn spec_composite(path: &str) -> CompositeDocument {
    match spec_document(path) {
        Document::Composite(document) => *document,
        other => panic!("spec/{path} is no composite document: {other:?}"),
    }
}

/// The `refuse` key of a document, read without the rest of it: a refusal document that the
/// reader itself refuses still names its refusal there (`spec/meta/documents.yaml`).
#[derive(Deserialize)]
struct RefuseKey {
    refuse: ExpectedRefusal,
}

/// The refusal `spec/<path>` names in its `refuse` key, whether or not the reader admits the
/// rest of the document.
pub fn spec_refusal(path: &str) -> ExpectedRefusal {
    let text = spec_text(path);
    let key: RefuseKey = serde_saphyr::from_str(&text)
        .unwrap_or_else(|error| panic!("spec/{path} names no refusal: {error}"));
    key.refuse
}

/// The composite of `text`, a document written in a test.
pub fn composite(text: &str) -> Composite {
    match read(text) {
        Ok(Document::Composite(document)) => document.composite,
        other => panic!("the test document is no composite: {other:?}"),
    }
}

/// The digest of the committed checkpoint of `spec/examples/` and `spec/atoms/`.
pub const HAND_DIGEST: &str = "176ea0d1f9b63dc29679749059fa39037eb683992e8943feddedae30e6b159f6";

/// The weights that checkpoint holds, written by hand (`spec/examples/learned.yaml`).
const HAND_WEIGHTS: [[f32; 3]; 3] = [[0.75, 0.25, -0.5], [-0.25, 0.5, 0.25], [-0.5, 0.25, 0.75]];

/// A host's lifter stood in for modelspec, which the kernel does not know: the node of digest
/// [`HAND_DIGEST`] is `y = x w` with the hand weights, any other is `CheckpointMismatch`. The
/// kernel's part (which nodes are lifted, when, the refusal's place, the tick) is what it tests;
/// modelspec's part is tested in `gatter-modelspec`.
pub struct HandWeights;

impl Lifter for HandWeights {
    fn lift(&self, _path: &Path, node: &Learned) -> Result<Rc<dyn Brain>, Refusal> {
        if node.weights.as_deref() == Some(HAND_DIGEST) {
            Ok(Rc::new(MatMul))
        } else {
            Err(Refusal::new(
                RefusalWord::CheckpointMismatch,
                "",
                "file: the stand-in has no other checkpoint",
            ))
        }
    }
}

struct MatMul;

impl Brain for MatMul {
    fn evaluate(&self, features: &[&Tensor]) -> Result<Option<Tensor>, String> {
        let Some(x) = features.first().map(|x| x.f32_elements()) else {
            return Err("no feature".to_owned());
        };
        let y: Vec<f32> = (0..3)
            .map(|column| {
                x.iter()
                    .zip(HAND_WEIGHTS)
                    .map(|(element, row)| element * row[column])
                    .sum()
            })
            .collect();
        Ok(Tensor::f32(vec![1, 3], &y))
    }
}
