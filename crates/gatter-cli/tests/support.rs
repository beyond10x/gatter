//! Running the built `gatter` binary and reading what it prints: stdout and stderr are YAML in
//! the shapes of `spec/meta/documents.yaml`, so a test parses them and compares with `==`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use gatter_core::{CompositeDocument, Document, ExpectedRefusal, ExpectedScenarioFailure, read};
use serde::Deserialize;

/// Exit code: the command refused the document.
pub const REFUSED: i32 = 1;
/// Exit code: the command line is not one `gatter` understands.
pub const USAGE: i32 = 2;
/// Exit code: a scenario failed.
pub const SCENARIO_FAILED: i32 = 3;
/// Exit code: `gatter` could not read its file or write its output.
pub const IO_ERROR: i32 = 4;

/// The repository's `spec/` directory.
pub fn spec_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spec")
}

/// The path of `spec/<path>`.
pub fn spec_path(path: &str) -> PathBuf {
    spec_dir().join(path)
}

/// The text of `spec/<path>`.
pub fn spec_text(path: &str) -> String {
    let file = spec_path(path);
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

/// The `refuse` key of a document, read without the rest of it: a refusal document that the
/// reader itself refuses still names its refusal there (`spec/meta/documents.yaml`).
#[derive(Deserialize)]
struct RefuseKey {
    refuse: ExpectedRefusal,
}

/// The refusal `spec/<path>` names in its `refuse` key, whether or not the reader admits the
/// rest of the document.
pub fn spec_refusal(path: &str) -> ExpectedRefusal {
    let key: RefuseKey = parse(&spec_text(path), &format!("the refuse key of spec/{path}"));
    key.refuse
}

/// The `.yaml` files of `spec/<dir>`, sorted by name.
pub fn spec_files(dir: &str) -> Vec<String> {
    let path = spec_path(dir);
    let mut files: Vec<String> = std::fs::read_dir(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        .map(|entry| entry.expect("a directory entry").file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".yaml"))
        .map(|name| format!("{dir}/{name}"))
        .collect();
    files.sort();
    files
}

/// Writes `text` to a file of this test run's scratch directory and gives its path.
pub fn scratch_file(name: &str, text: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, text).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    path
}

/// What one run of `gatter` gave.
pub struct Run {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

/// Runs the built `gatter` with `args`.
pub fn gatter<I, S>(args: I) -> Run
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    let Output {
        status,
        stdout,
        stderr,
    } = Command::new(env!("CARGO_BIN_EXE_gatter"))
        .args(args)
        .output()
        .expect("gatter starts");
    Run {
        code: status.code().expect("gatter exits, not killed by a signal"),
        stdout: String::from_utf8(stdout).expect("stdout is UTF-8"),
        stderr: String::from_utf8(stderr).expect("stderr is UTF-8"),
    }
}

/// Runs `gatter <command> spec/<path> <extra...>`.
pub fn gatter_on(command: &str, path: &str, extra: &[&str]) -> Run {
    let file = spec_path(path);
    let mut args = vec![command.as_ref(), file.as_os_str()];
    args.extend(extra.iter().map(|arg| std::ffi::OsStr::new(*arg)));
    gatter(args)
}

impl Run {
    /// Fails the test unless the run exited 0 with nothing on stderr; gives stdout parsed.
    pub fn parsed<T: for<'de> Deserialize<'de>>(&self, what: &str) -> T {
        assert_eq!(
            (self.code, self.stderr.as_str()),
            (0, ""),
            "{what}: stdout:\n{}",
            self.stdout
        );
        parse(&self.stdout, what)
    }

    /// Fails the test unless the run exited `code` with nothing on stdout; gives stderr parsed.
    pub fn failed<T: for<'de> Deserialize<'de>>(&self, code: i32, what: &str) -> T {
        assert_eq!(
            (self.code, self.stdout.as_str()),
            (code, ""),
            "{what}: stderr:\n{}",
            self.stderr
        );
        parse(&self.stderr, what)
    }
}

/// `text` parsed as YAML into `T`; the test fails when it does not fit.
pub fn parse<T: for<'de> Deserialize<'de>>(text: &str, what: &str) -> T {
    serde_saphyr::from_str(text)
        .unwrap_or_else(|error| panic!("{what}: not the expected YAML: {error}\n{text}"))
}

/// What `gatter` prints on stderr when it refuses.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Refused {
    pub refused: ExpectedRefusal,
    pub detail: String,
}

/// What `gatter run` prints on stderr when a scenario fails.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Failed {
    pub failed: ExpectedScenarioFailure,
}

/// What `gatter run` prints on stdout: the scenarios that passed, in declared order.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Passed {
    pub scenarios: Vec<String>,
}
