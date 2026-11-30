//! The download section of the getting-started page, read from the one place that says what a
//! release carries: `.github/workflows/release.yml`. Its matrix gives the targets, the path its
//! package job uploads gives the archive name, and the checksum file is the `SHA256SUMS` the
//! workflow writes.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// The release workflow, below the repository root.
pub const RELEASE_WORKFLOW: &str = ".github/workflows/release.yml";

/// The checksum file a release carries.
const SUMS: &str = "SHA256SUMS";

/// The data file `release.json`.
#[derive(Serialize)]
pub struct ReleaseData {
    format: &'static str,
    source: &'static str,
    /// Where the releases are listed.
    releases: &'static str,
    /// The archive name, with `<version>` and `<target>` in it.
    archive: String,
    sums: &'static str,
    targets: Vec<Target>,
}

#[derive(Serialize)]
struct Target {
    target: String,
    cpu: String,
    /// `gnu` (the binary loads the host's glibc) or `musl` (static).
    libc: String,
}

#[derive(Deserialize)]
struct Workflow {
    #[serde(default)]
    jobs: BTreeMap<String, Job>,
}

#[derive(Deserialize)]
struct Job {
    #[serde(default)]
    strategy: Option<Strategy>,
    #[serde(default)]
    steps: Vec<Step>,
}

#[derive(Deserialize)]
struct Strategy {
    #[serde(default)]
    matrix: Option<Matrix>,
}

#[derive(Deserialize)]
struct Matrix {
    #[serde(default)]
    include: Vec<BTreeMap<String, serde_json::Value>>,
}

#[derive(Deserialize)]
struct Step {
    #[serde(default)]
    with: BTreeMap<String, serde_json::Value>,
}

/// The release data of the workflow at `root`.
pub fn release_data(root: &Path) -> Result<ReleaseData, String> {
    let text = fs::read_to_string(root.join(RELEASE_WORKFLOW))
        .map_err(|error| format!("cannot read {RELEASE_WORKFLOW}: {error}"))?;
    release_from(&text)
}

/// The release data of the workflow `text`.
pub fn release_from(text: &str) -> Result<ReleaseData, String> {
    let workflow: Workflow =
        serde_saphyr::from_str(text).map_err(|error| format!("{RELEASE_WORKFLOW}: {error}"))?;
    let mut packaging = workflow.jobs.iter().filter(|(_, job)| {
        job.strategy
            .as_ref()
            .and_then(|strategy| strategy.matrix.as_ref())
            .is_some_and(|matrix| matrix.include.iter().any(|row| row.contains_key("target")))
    });
    let (name, job) = packaging
        .next()
        .ok_or_else(|| format!("{RELEASE_WORKFLOW}: no job has a matrix of targets"))?;
    if let Some((other, _)) = packaging.next() {
        return Err(format!(
            "{RELEASE_WORKFLOW}: the jobs `{name}` and `{other}` both have a matrix of targets"
        ));
    }
    let include = job
        .strategy
        .as_ref()
        .and_then(|strategy| strategy.matrix.as_ref())
        .map(|matrix| matrix.include.as_slice())
        .unwrap_or_default();
    let mut targets = Vec::with_capacity(include.len());
    for row in include {
        let target = row
            .get("target")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| {
                format!("{RELEASE_WORKFLOW}: a row of the matrix of `{name}` has no target")
            })?;
        targets.push(target_of(target)?);
    }
    let archive = archive_name(job).ok_or_else(|| {
        format!(
            "{RELEASE_WORKFLOW}: the job `{name}` uploads no `<name>-<version>-<target>.tar.gz`"
        )
    })?;
    if !text.contains(SUMS) {
        return Err(format!("{RELEASE_WORKFLOW}: no step writes {SUMS}"));
    }
    Ok(ReleaseData {
        format: "gatter-docs-release/1",
        source: RELEASE_WORKFLOW,
        releases: "https://github.com/beyond10x/gatter/releases",
        archive,
        sums: SUMS,
        targets,
    })
}

/// A target triple `<cpu>-<vendor>-<os>-<libc>`.
fn target_of(target: &str) -> Result<Target, String> {
    let parts: Vec<&str> = target.split('-').collect();
    match parts.as_slice() {
        [cpu, _, "linux", libc @ ("gnu" | "musl")] => Ok(Target {
            target: target.to_owned(),
            cpu: (*cpu).to_owned(),
            libc: (*libc).to_owned(),
        }),
        _ => Err(format!(
            "{RELEASE_WORKFLOW}: the target `{target}` is no <cpu>-<vendor>-linux-<gnu|musl>"
        )),
    }
}

/// The file name of the archive the job uploads, from the `path` of an upload step that names
/// `${{ matrix.target }}` and ends in `.tar.gz`, with `<version>` and `<target>` for the
/// expressions.
fn archive_name(job: &Job) -> Option<String> {
    job.steps.iter().find_map(|step| {
        let path = step.with.get("path")?.as_str()?;
        let line = path
            .lines()
            .map(str::trim)
            .find(|line| line.contains("matrix.target") && line.ends_with(".tar.gz"))?;
        let file = line.rsplit('/').next()?;
        let name = placeholders(file);
        (name.contains("<version>") && name.contains("<target>")).then_some(name)
    })
}

/// `text` with every `${{ … }}` expression replaced: one naming the target by `<target>`, one
/// naming a version by `<version>`.
fn placeholders(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("${{") {
        out.push_str(&rest[..start]);
        let Some(end) = rest[start..].find("}}") else {
            out.push_str(&rest[start..]);
            return out;
        };
        let expression = &rest[start + 3..start + end];
        if expression.contains("target") {
            out.push_str("<target>");
        } else if expression.to_ascii_lowercase().contains("version") {
            out.push_str("<version>");
        } else {
            out.push_str(&rest[start..start + end + 2]);
        }
        rest = &rest[start + end + 2..];
    }
    out.push_str(rest);
    out
}
