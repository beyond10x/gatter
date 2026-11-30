//! Copies of the repository and runs of the `gatter-docs` binary.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The repository root.
pub fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A fresh directory `name` under the target's temporary directory.
pub fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir).unwrap_or_else(|error| panic!("{}: {error}", dir.display()));
    }
    fs::create_dir_all(&dir).unwrap_or_else(|error| panic!("{}: {error}", dir.display()));
    dir
}

/// Copies the directory or file `from` to `to`.
pub fn copy(from: &Path, to: &Path) {
    if from.is_dir() {
        fs::create_dir_all(to).unwrap_or_else(|error| panic!("{}: {error}", to.display()));
        let entries =
            fs::read_dir(from).unwrap_or_else(|error| panic!("{}: {error}", from.display()));
        for entry in entries {
            let entry = entry.unwrap_or_else(|error| panic!("{}: {error}", from.display()));
            copy(&entry.path(), &to.join(entry.file_name()));
        }
    } else {
        if let Some(dir) = to.parent() {
            fs::create_dir_all(dir).unwrap_or_else(|error| panic!("{}: {error}", dir.display()));
        }
        fs::copy(from, to).unwrap_or_else(|error| panic!("{}: {error}", from.display()));
    }
}

/// A copy of what `gatter-docs generate` reads and writes: `spec/`, `website/data/` and the
/// release workflow, under the scratch directory `name`.
pub fn repository_copy(name: &str) -> PathBuf {
    let root = scratch(name);
    let from = repository();
    for part in ["spec", "website/data", ".github/workflows/release.yml"] {
        copy(&from.join(part), &root.join(part));
    }
    root
}

/// Replaces the one occurrence of `from` in the file `path` below `root` with `to`.
pub fn edit(root: &Path, path: &str, from: &str, to: &str) {
    let file = root.join(path);
    let text = fs::read_to_string(&file).unwrap_or_else(|error| panic!("{path}: {error}"));
    assert_eq!(text.matches(from).count(), 1, "{path} holds `{from}` once");
    fs::write(&file, text.replacen(from, to, 1)).unwrap_or_else(|error| panic!("{path}: {error}"));
}

/// The `gatter` binary the workspace built beside this test's binaries.
pub fn gatter() -> PathBuf {
    let docs = Path::new(env!("CARGO_BIN_EXE_gatter-docs"));
    let gatter = docs.with_file_name(format!("gatter{}", std::env::consts::EXE_SUFFIX));
    assert!(
        gatter.is_file(),
        "no gatter binary at {}: build the workspace (`cargo build -p gatter-cli`)",
        gatter.display()
    );
    gatter
}

/// `gatter-docs <args>`.
pub fn gatter_docs(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_gatter-docs"))
        .args(args)
        .output()
        .unwrap_or_else(|error| panic!("running gatter-docs: {error}"))
}

/// `gatter-docs generate --check` over the copy at `root`.
pub fn check(root: &Path) -> Output {
    let root = root.display().to_string();
    let gatter = gatter().display().to_string();
    gatter_docs(&["generate", "--check", "--root", &root, "--gatter", &gatter])
}

/// Standard error, as text.
pub fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}
