//! Reading the files of `spec/` and documents written in a test (tests may do IO; the kernel
//! does not).

use std::path::PathBuf;

use gatter_core::{Circuit, CompositeDocument, Document, Name, Value, check_document, read};

/// The text of `spec/<path>`.
pub fn spec_text(path: &str) -> String {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../spec")
        .join(path);
    std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display()))
}

/// `text` read as a composite document; the test fails on a refusal.
pub fn composite_document(text: &str) -> CompositeDocument {
    match read(text) {
        Ok(Document::Composite(document)) => *document,
        other => panic!("not a composite document: {other:?}"),
    }
}

/// `spec/<path>` read as a composite document.
pub fn spec_composite(path: &str) -> CompositeDocument {
    composite_document(&spec_text(path))
}

/// The circuit `check` admits from `text`.
pub fn circuit(text: &str) -> Circuit {
    check_document(&composite_document(text)).unwrap_or_else(|refusal| panic!("{refusal}"))
}

/// An enum variant.
pub fn variant(text: &str) -> Value {
    Value::Variant(Name::new(text).expect("a name"))
}
