//! Reading the files of `spec/` (tests may do IO; the kernel does not).

use std::path::PathBuf;

use gatter_core::{Composite, CompositeDocument, Document, read};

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

/// The composite of `text`, a document written in a test.
pub fn composite(text: &str) -> Composite {
    match read(text) {
        Ok(Document::Composite(document)) => document.composite,
        other => panic!("the test document is no composite: {other:?}"),
    }
}
