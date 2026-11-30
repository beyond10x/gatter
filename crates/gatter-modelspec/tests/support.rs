//! Reading the files of `spec/` and their checkpoints (tests may do IO; the crate does not).

use std::path::{Path as FilePath, PathBuf};

use gatter_core::{Circuit, CompositeDocument, Document, Learned, Path, check_document, read};
use gatter_modelspec::{Checkpoints, Fetched, ModelspecLifter, checkpoint_file, digest};
use modelspec_runtime::train::checkpoint;

/// The digest of the committed checkpoint of `spec/examples/` and `spec/atoms/`: `Node.w`, 3 by
/// 3, the hand weights of `spec/examples/learned.yaml`.
pub const HAND: &str = "176ea0d1f9b63dc29679749059fa39037eb683992e8943feddedae30e6b159f6";

/// The digest of the checkpoint of `spec/refusals/`: `Node.w`, 3 by 2.
pub const OTHER_SHAPE: &str = "3931cca22009467a342cd3b5626f01103b0e9559e96076306ec32d99600d4170";

/// The repository's `spec/` directory.
pub fn spec_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec")
}

/// The text of `spec/<path>`.
pub fn spec_text(path: &str) -> String {
    let file = spec_dir().join(path);
    std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display()))
}

/// `spec/<path>` read as a document.
pub fn spec_document(path: &str) -> Document {
    read(&spec_text(path)).unwrap_or_else(|refusal| panic!("spec/{path}: {refusal}"))
}

/// `spec/<path>` read as a composite document.
pub fn spec_composite(path: &str) -> CompositeDocument {
    match spec_document(path) {
        Document::Composite(document) => *document,
        other => panic!("spec/{path} is no composite document: {other:?}"),
    }
}

/// The circuit `check` makes of `spec/<path>`.
pub fn spec_circuit(path: &str) -> Circuit {
    check_document(&spec_composite(path)).unwrap_or_else(|refusal| panic!("spec/{path}: {refusal}"))
}

/// The learned node at `instance` of `spec/<path>`.
pub fn spec_node(path: &str, instance: &str) -> Learned {
    spec_circuit(path)
        .units()
        .iter()
        .find(|unit| unit.path.as_str() == instance)
        .and_then(|unit| unit.learned().cloned())
        .unwrap_or_else(|| panic!("spec/{path} has no learned instance `{instance}`"))
}

/// The checkpoint of digest `hex` in `spec/<dir>/`.
pub fn spec_checkpoint(dir: &str, hex: &str) -> PathBuf {
    spec_dir().join(dir).join(checkpoint_file(hex))
}

/// The checkpoints of a directory, as the command line reads them: the file `weights` names,
/// held to its digest.
pub struct Dir(pub PathBuf);

impl Checkpoints for Dir {
    fn fetch(&self, _path: &Path, node: &Learned) -> Fetched {
        let hex = node.weights.clone().unwrap_or_default();
        fetch(&self.0.join(checkpoint_file(&hex)), Some(&hex))
    }
}

/// The checkpoint at `file`, held to the digest `expected` when there is one.
pub fn fetch(file: &FilePath, expected: Option<&str>) -> Fetched {
    let shown = file.display().to_string();
    let Ok(bytes) = std::fs::read(file) else {
        return Fetched::Missing { file: shown };
    };
    if let Some(expected) = expected {
        let actual = digest(&bytes);
        if actual != expected {
            return Fetched::Digest {
                file: shown,
                expected: expected.to_owned(),
                actual,
            };
        }
    }
    Fetched::Read(checkpoint::read(file))
}

/// The lifter over the checkpoints of `spec/<dir>/`.
pub fn lifter(dir: &str) -> ModelspecLifter<Dir> {
    ModelspecLifter::new(Dir(spec_dir().join(dir)))
}

/// A file of this test run's scratch directory holding `bytes`.
pub fn scratch_file(name: &str, bytes: &[u8]) -> PathBuf {
    let path = FilePath::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, bytes).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    path
}
