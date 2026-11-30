//! The examples of `spec/examples/`: each one a composite document, read by the kernel's reader.

use std::fs;
use std::path::Path;

use gatter_core::{Composite, CompositeDocument, Document, read};
use serde::Serialize;

/// The directory of the examples, below the repository root.
pub const EXAMPLES_DIR: &str = "spec/examples";

/// One example file.
pub struct Example {
    /// The file name without `.yaml`: `confirm`.
    pub stem: String,
    /// The path below the repository root: `spec/examples/confirm.yaml`.
    pub file: String,
    /// The text of the file.
    pub text: String,
    /// The document the text holds.
    pub document: CompositeDocument,
}

impl Example {
    /// Whether a composite of the document holds a `learned` instance. Such an example needs a
    /// checkpoint and modelspec's interpreter, so its data are recorded through the `gatter`
    /// binary only.
    pub fn has_learned(&self) -> bool {
        let learned = |composite: &Composite| {
            composite
                .instances
                .iter()
                .any(|instance| instance.kind.as_str() == "learned")
        };
        learned(&self.document.composite) || self.document.composites.iter().any(learned)
    }
}

/// Every `*.yaml` file of `spec/examples/` below `root`, by file name.
pub fn examples(root: &Path) -> Result<Vec<Example>, String> {
    let dir = root.join(EXAMPLES_DIR);
    let entries =
        fs::read_dir(&dir).map_err(|error| format!("cannot list {EXAMPLES_DIR}: {error}"))?;
    let mut stems = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("cannot list {EXAMPLES_DIR}: {error}"))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(stem) = name.strip_suffix(".yaml") {
            stems.push(stem.to_owned());
        }
    }
    stems.sort();
    stems
        .into_iter()
        .map(|stem| {
            let file = format!("{EXAMPLES_DIR}/{stem}.yaml");
            let text = fs::read_to_string(root.join(&file))
                .map_err(|error| format!("cannot read {file}: {error}"))?;
            let document = match read(&text) {
                Ok(Document::Composite(document)) => *document,
                Ok(_) => return Err(format!("{file} holds no composite")),
                Err(refusal) => return Err(format!("{file} is refused: {refusal}")),
            };
            Ok(Example {
                stem,
                file,
                text,
                document,
            })
        })
        .collect()
}

/// The data file `source.json` of an example: its file and its text, for the example's page.
#[derive(Serialize)]
pub struct Source<'a> {
    format: &'static str,
    file: &'a str,
    composite: &'a str,
    summary: &'a str,
    text: &'a str,
}

/// The source data of `example`.
pub fn source(example: &Example) -> Source<'_> {
    Source {
        format: "gatter-docs-source/1",
        file: &example.file,
        composite: example.document.composite.name.as_str(),
        summary: &example.document.composite.summary,
        text: &example.text,
    }
}
