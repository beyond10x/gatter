//! Terminal sessions in `b10x-terminal/1`, recorded by running the `gatter` binary from the
//! repository root. A command's output is what it printed, standard output then standard error,
//! with the trailing whitespace cut; its exit code is the one it returned.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;

/// What one recorded command printed and how it exited.
#[derive(Clone, Debug)]
pub struct Run {
    /// Standard output, then standard error.
    pub output: String,
    /// The exit code.
    pub exit_code: i32,
}

/// The `gatter` binary, run from the repository root, each distinct command line once.
pub struct Gatter {
    binary: PathBuf,
    root: PathBuf,
    runs: std::cell::RefCell<BTreeMap<Vec<String>, Run>>,
}

impl Gatter {
    /// The binary at `binary`, run from `root`.
    pub fn new(binary: &Path, root: &Path) -> Self {
        Self {
            binary: binary.to_path_buf(),
            root: root.to_path_buf(),
            runs: std::cell::RefCell::new(BTreeMap::new()),
        }
    }

    /// Runs `gatter <args>`. A run whose output holds the repository root's absolute path is an
    /// error: no data file carries a path of the machine that recorded it.
    pub fn run(&self, args: &[&str]) -> Result<Run, String> {
        let key: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        if let Some(run) = self.runs.borrow().get(&key) {
            return Ok(run.clone());
        }
        let shown = format!("gatter {}", args.join(" "));
        let output = Command::new(&self.binary)
            .args(args)
            .current_dir(&self.root)
            .env("NO_COLOR", "1")
            .output()
            .map_err(|error| format!("cannot run {shown}: {error}"))?;
        let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
        text.push_str(&String::from_utf8_lossy(&output.stderr));
        let text = text.trim_end().to_owned();
        let root = self.root.display().to_string();
        if root.starts_with('/') && text.contains(&root) {
            return Err(format!("{shown} printed the repository's absolute path"));
        }
        let exit_code = output
            .status
            .code()
            .ok_or_else(|| format!("{shown} ended on a signal"))?;
        let run = Run {
            output: text,
            exit_code,
        };
        self.runs.borrow_mut().insert(key, run.clone());
        Ok(run)
    }
}

/// One command of a session: the arguments after `gatter`, the exit code it must return, and an
/// optional comment line.
pub struct Step<'a> {
    /// A comment shown above the command.
    pub comment: Option<&'a str>,
    /// The arguments after `gatter`.
    pub args: Vec<&'a str>,
    /// The exit code the command must return; another is an error, so a session never shows a
    /// failure it did not mean to.
    pub exit: i32,
}

impl<'a> Step<'a> {
    /// A command that must exit 0.
    pub fn ok(args: &[&'a str]) -> Self {
        Self {
            comment: None,
            args: args.to_vec(),
            exit: 0,
        }
    }

    /// A command that must exit with `exit`.
    pub fn exits(args: &[&'a str], exit: i32) -> Self {
        Self {
            comment: None,
            args: args.to_vec(),
            exit,
        }
    }

    /// The same command with a comment above it.
    pub fn with_comment(self, comment: &'a str) -> Self {
        Self {
            comment: Some(comment),
            ..self
        }
    }
}

#[derive(Serialize)]
struct Session {
    format: &'static str,
    title: String,
    #[serde(rename = "recordedWith")]
    recorded_with: &'static str,
    tones: BTreeMap<&'static str, &'static str>,
    entries: Vec<Entry>,
}

#[derive(Serialize)]
struct Entry {
    #[serde(skip_serializing_if = "Option::is_none")]
    comment: Option<String>,
    command: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    output: String,
    #[serde(rename = "exitCode")]
    exit_code: i32,
}

/// The output words of `gatter` and the tone every occurrence takes. No word holds another, so
/// the renderer's count of each tone counts every verdict once (`verdict: fails` covers
/// `fails-scenarios` and `fails-property`).
const TONES: [(&str, &str); 9] = [
    ("verdict: passes", "true"),
    ("verdict: holds", "true"),
    ("complete: true", "true"),
    ("verdict: fails", "false"),
    ("verdict: stillborn", "false"),
    ("verdict: out-of-bounds", "false"),
    ("refused:", "false"),
    ("failed:", "false"),
    ("finding: gap", "unknown"),
];

/// The session `title` of `steps`, each recorded with `gatter`, as the text of its data file.
pub fn session(gatter: &Gatter, title: &str, steps: &[Step<'_>]) -> Result<String, String> {
    let mut entries = Vec::with_capacity(steps.len());
    for step in steps {
        let run = gatter.run(&step.args)?;
        let command = format!("gatter {}", step.args.join(" "));
        if run.exit_code != step.exit {
            return Err(format!(
                "{command} exited {}, the session records it exiting {}:\n{}",
                run.exit_code, step.exit, run.output
            ));
        }
        entries.push(Entry {
            comment: step.comment.map(str::to_owned),
            command,
            output: run.output,
            exit_code: run.exit_code,
        });
    }
    crate::json::pretty(&Session {
        format: "b10x-terminal/1",
        title: title.to_owned(),
        recorded_with: "the gatter binary of this commit, recorded by gatter-docs from the repository root",
        tones: TONES.into_iter().collect(),
        entries,
    })
}
