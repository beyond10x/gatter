//! Every generated file, and the comparison with the tree. `gatter-docs` owns `website/data/`
//! whole: a file there that it does not generate is stale.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::circuit::circuit_data;
use crate::examples::{Example, examples, source};
use crate::explore::explore_data;
use crate::json::pretty;
use crate::release::release_data;
use crate::search::{check_kpis, genetic_data, search_data, search_expect};
use crate::status::status_data;
use crate::terminal::{Gatter, Step, session};

/// The directory `gatter-docs` owns, below the repository root.
pub const DATA_DIR: &str = "website/data";

/// The example whose page and the landing page carry the three animations.
pub const SHOWCASE: &str = "confirm";

/// Every generated file by its path below the repository root, recorded with the `gatter`
/// binary at `gatter`.
pub fn expected(root: &Path, gatter: &Path) -> Result<BTreeMap<String, String>, String> {
    let gatter = Gatter::new(gatter, root);
    let examples = examples(root)?;
    let mut files = BTreeMap::new();
    let mut put = |name: String, text: String| {
        files.insert(format!("{DATA_DIR}/{name}"), text);
    };
    put("status.json".to_owned(), pretty(&status_data())?);
    put("release.json".to_owned(), pretty(&release_data(root)?)?);
    for example in &examples {
        for (name, text) in example_files(example, &gatter)? {
            put(format!("examples/{}/{name}", example.stem), text);
        }
    }
    for (name, text) in command_sessions(&gatter)? {
        put(format!("commands/{name}"), text);
    }
    put("landing/hero.json".to_owned(), hero(&gatter)?);
    Ok(files)
}

/// The files of one example: its source, its session and, for an example without a learned
/// node, the circuit, the state graph, the search table and the genetic front it has.
fn example_files(example: &Example, gatter: &Gatter) -> Result<Vec<(String, String)>, String> {
    let file = example.file.as_str();
    let document = &example.document;
    let mut files = vec![("source.json".to_owned(), pretty(&source(example))?)];
    let mut steps = vec![Step::ok(&["check", file])];
    if !document.composite.scenarios.is_empty() {
        steps.push(Step::ok(&["run", file]));
    }
    if document.explore.is_some() {
        steps.push(Step::ok(&["explore", file]));
    }
    if document.search.is_some() {
        steps.push(Step::ok(&["search", file, "--threads", "4"]));
    }
    if document.kpi.is_some() {
        steps.push(Step::ok(&["kpi", file]));
    }
    if document
        .search
        .as_ref()
        .is_some_and(|search| search.genetic.is_some())
    {
        steps.push(Step::ok(&["search", file, "--genetic", "--threads", "4"]));
    }
    files.push((
        "session.json".to_owned(),
        session(gatter, &format!("gatter / {}", example.stem), &steps)?,
    ));
    if example.has_learned() {
        return Ok(files);
    }
    check_kpis(file, document)?;
    if let Some(circuit) = circuit_data(file, document)? {
        files.push(("circuit.json".to_owned(), pretty(&circuit)?));
    }
    if let Some(explore) = explore_data(file, document)? {
        files.push(("explore.json".to_owned(), pretty(&explore)?));
    }
    if let Some(result) = search_expect(file, document)? {
        files.push((
            "search.json".to_owned(),
            pretty(&search_data(file, document, &result))?,
        ));
        if let Some(genetic) = genetic_data(file, document, &result)? {
            files.push(("genetic.json".to_owned(), pretty(&genetic)?));
        }
    }
    Ok(files)
}

const CONFIRM: &str = "spec/examples/confirm.yaml";
const KPI: &str = "spec/examples/kpi.yaml";
const LEARNED: &str = "spec/examples/learned.yaml";
const LOOP: &str = "spec/refusals/combinational-loop.yaml";

/// The session of each command page.
fn command_sessions(gatter: &Gatter) -> Result<Vec<(String, String)>, String> {
    let sessions = [
        (
            "check",
            vec![
                Step::ok(&["check", CONFIRM]).with_comment("an admitted composite: no obligation"),
                Step::exits(&["check", LOOP], 1)
                    .with_comment("a refused one: the word, the place and why"),
            ],
        ),
        ("run", vec![Step::ok(&["run", CONFIRM])]),
        ("explore", vec![Step::ok(&["explore", CONFIRM])]),
        (
            "search",
            vec![Step::ok(&["search", CONFIRM, "--threads", "4"])],
        ),
        (
            "search-genetic",
            vec![
                Step::ok(&["search", KPI, "--genetic", "--threads", "4"]),
                Step::ok(&["search", KPI, "--genetic", "--threads", "1"])
                    .with_comment("the same front on one thread"),
            ],
        ),
        ("kpi", vec![Step::ok(&["kpi", KPI])]),
        (
            "learn",
            vec![
                Step::ok(&["run", LEARNED])
                    .with_comment("the committed checkpoint beside the file, evaluated on the CPU"),
                Step::ok(&["explore", LEARNED]),
            ],
        ),
    ];
    sessions
        .iter()
        .map(|(name, steps)| {
            Ok((
                format!("{name}.json"),
                session(
                    gatter,
                    &format!("gatter {}", name.replace('-', " --")),
                    steps,
                )?,
            ))
        })
        .collect()
}

/// The landing page's hero: the showcase example checked, run and explored.
fn hero(gatter: &Gatter) -> Result<String, String> {
    session(
        gatter,
        "gatter / spec/examples/confirm.yaml",
        &[
            Step::ok(&["check", CONFIRM]),
            Step::ok(&["run", CONFIRM]),
            Step::ok(&["explore", CONFIRM]),
        ],
    )
}

/// How a file of the tree differs from what `gatter-docs` generates.
#[derive(Debug, PartialEq, Eq)]
pub enum Drift {
    /// The file is there with other bytes.
    Differs(String),
    /// The file is not there.
    Missing(String),
    /// A file under `website/data/` that is not generated.
    Stale(String),
}

impl std::fmt::Display for Drift {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Drift::Differs(path) => {
                write!(formatter, "{path} differs from what gatter-docs generates")
            }
            Drift::Missing(path) => write!(formatter, "{path} is missing"),
            Drift::Stale(path) => write!(formatter, "{path} is not generated by gatter-docs"),
        }
    }
}

/// Every difference between `expected` and the tree at `root`, in path order.
pub fn drift(root: &Path, expected: &BTreeMap<String, String>) -> Result<Vec<Drift>, String> {
    let mut found = Vec::new();
    let present = present(root)?;
    let mut paths: Vec<&String> = expected.keys().chain(&present).collect();
    paths.sort();
    paths.dedup();
    for path in paths {
        match expected.get(path) {
            None => found.push(Drift::Stale(path.clone())),
            Some(text) => match fs::read(root.join(path)) {
                Ok(bytes) if bytes == text.as_bytes() => {}
                Ok(_) => found.push(Drift::Differs(path.clone())),
                Err(_) => found.push(Drift::Missing(path.clone())),
            },
        }
    }
    Ok(found)
}

/// Writes `expected` below `root` and removes every stale file under `website/data/`; gives
/// the number of files written.
pub fn write(root: &Path, expected: &BTreeMap<String, String>) -> Result<usize, String> {
    for path in present(root)? {
        if !expected.contains_key(&path) {
            fs::remove_file(root.join(&path))
                .map_err(|error| format!("cannot remove {path}: {error}"))?;
        }
    }
    let mut written = 0;
    for (path, text) in expected {
        let file = root.join(path);
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir)
                .map_err(|error| format!("cannot create {path}'s directory: {error}"))?;
        }
        if fs::read(&file).ok().as_deref() != Some(text.as_bytes()) {
            fs::write(&file, text).map_err(|error| format!("cannot write {path}: {error}"))?;
            written += 1;
        }
    }
    Ok(written)
}

/// Every file under `website/data/`, by its path below `root`, `/` between the parts.
fn present(root: &Path) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    let mut pending = vec![DATA_DIR.to_owned()];
    while let Some(dir) = pending.pop() {
        let entries = match fs::read_dir(root.join(&dir)) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(format!("cannot list {dir}: {error}")),
        };
        for entry in entries {
            let entry = entry.map_err(|error| format!("cannot list {dir}: {error}"))?;
            let path = format!("{dir}/{}", entry.file_name().to_string_lossy());
            let kind = entry
                .file_type()
                .map_err(|error| format!("cannot read {path}: {error}"))?;
            if kind.is_dir() {
                pending.push(path);
            } else {
                found.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}
