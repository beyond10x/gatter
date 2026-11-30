//! Reading the files of `spec/` (tests may do IO; the kernel does not).

use std::path::PathBuf;

use gatter_core::{Composite, CompositeDocument, Document, ExpectedRefusal, read};
use serde::Deserialize;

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
