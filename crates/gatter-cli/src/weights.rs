//! The checkpoint files of learned nodes (rule `lifting`, step 3): the file `weights` names, in
//! the directory of the document, or the file `--weights <instance>=<file>` gives for that
//! instance, whose digest then replaces `weights`.

use std::path::{Path as FilePath, PathBuf};

use gatter_core::{Learned, Path};
use gatter_modelspec::{Checkpoints, Fetched, checkpoint_file, digest};
use modelspec_runtime::train::checkpoint;

/// Where the checkpoints of one run are read.
#[derive(Clone, Debug)]
pub struct Files {
    /// The directory of the document.
    dir: PathBuf,
    /// Per instance path below the composite, the file that replaces its `weights`.
    given: Vec<(String, PathBuf)>,
}

impl Files {
    /// The checkpoints beside the document `file`, with the files `given` for single instances.
    pub fn new(file: &FilePath, given: &[(String, PathBuf)]) -> Self {
        let dir = file
            .parent()
            .map_or_else(|| PathBuf::from("."), FilePath::to_path_buf);
        Self {
            dir,
            given: given.to_vec(),
        }
    }
}

impl Checkpoints for Files {
    fn given(&self, path: &Path) -> bool {
        self.given
            .iter()
            .any(|(instance, _)| instance == path.as_str())
    }

    fn fetch(&self, path: &Path, node: &Learned) -> Fetched {
        let given = self
            .given
            .iter()
            .find(|(instance, _)| instance == path.as_str())
            .map(|(_, file)| file.clone());
        let expected = node.weights.clone().unwrap_or_default();
        let (file, expected) = match given {
            Some(file) => (file, None),
            None => (self.dir.join(checkpoint_file(&expected)), Some(expected)),
        };
        fetch(&file, expected.as_deref())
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
