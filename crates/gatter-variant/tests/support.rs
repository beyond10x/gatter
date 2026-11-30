//! Reading the files of `spec/` (tests may do IO; the kernel does not), and the executors the
//! tests hand to a search.

use std::cell::Cell;
use std::path::PathBuf;

use gatter_core::{CompositeDocument, Document, read};
use gatter_variant::{Executor, Variant, VariantResult};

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

/// Runs the batch from its last variant to its first.
pub struct Reverse;

impl Executor for Reverse {
    fn execute(
        &self,
        batch: Vec<Variant>,
        evaluate: &(dyn Fn(&Variant) -> VariantResult + Sync),
    ) -> Vec<VariantResult> {
        batch.iter().rev().map(evaluate).collect()
    }
}

/// Runs the batch in order and counts the batches and the variants it evaluated.
#[derive(Default)]
pub struct Counting {
    pub batches: Cell<usize>,
    pub evaluated: Cell<usize>,
}

impl Executor for Counting {
    fn execute(
        &self,
        batch: Vec<Variant>,
        evaluate: &(dyn Fn(&Variant) -> VariantResult + Sync),
    ) -> Vec<VariantResult> {
        self.batches.set(self.batches.get() + 1);
        batch
            .iter()
            .map(|variant| {
                self.evaluated.set(self.evaluated.get() + 1);
                evaluate(variant)
            })
            .collect()
    }
}

/// Changes the results of a sequential run with `change` before handing them back.
pub struct Tampering(pub fn(&mut Vec<VariantResult>));

impl Executor for Tampering {
    fn execute(
        &self,
        batch: Vec<Variant>,
        evaluate: &(dyn Fn(&Variant) -> VariantResult + Sync),
    ) -> Vec<VariantResult> {
        let mut results = batch.iter().map(evaluate).collect();
        (self.0)(&mut results);
        results
    }
}
