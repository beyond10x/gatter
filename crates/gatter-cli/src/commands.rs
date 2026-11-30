//! The commands: each takes a file's text, calls the kernel and gives what to print.

use std::path::PathBuf;

use gatter_core::{
    Catalog, CheckExpect, Command, CompositeDocument, Document, ExpectedRefusal, Number, Refusal,
    RefusalWord, RunError, ScenarioFailure, Untrained, check_document, kind_circuits,
    kpi_document_with, lift, read, run_with,
};
use gatter_explore::{ExploreError, explore, require_input_limit};
use gatter_modelspec::ModelspecLifter;
use gatter_variant::{Genetic, Search, SearchError};
use serde::Serialize;

use crate::args::Invocation;
use crate::learn::learn_command;
use crate::threads::Threads;
use crate::weights::Files;

/// The lifter of a command: modelspec, with the checkpoints of the document's directory.
pub type Lifter = ModelspecLifter<Files>;

/// How a command ended, with the text to print.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The result, for stdout.
    Printed(String),
    /// The refusal, for stderr: `refused` (`command`, `word`, `at`) and `detail`.
    Refused(String),
    /// The first failing tick of a scenario, for stderr: `failed`.
    ScenarioFailed(String),
    /// `gatter` could not finish; a message for people.
    Failed(String),
    /// The command line does not fit the document (a `--weights` for no learned instance); a
    /// message for people.
    Usage(String),
}

/// Why a command gave no result.
pub(crate) enum Stop {
    Refused(Refusal),
    Scenario(ScenarioFailure),
    Failed(String),
}

impl From<Refusal> for Stop {
    fn from(refusal: Refusal) -> Self {
        Stop::Refused(refusal)
    }
}

/// A learned node that could not be evaluated (rule `evaluation`) is no refusal: the command
/// stops with its message, as for an executor error.
impl From<RunError> for Stop {
    fn from(error: RunError) -> Self {
        match error {
            RunError::Refused(refusal) => Stop::Refused(refusal),
            RunError::Failed(failure) => Stop::Scenario(failure),
            RunError::Broken(error) => Stop::Failed(error.to_string()),
        }
    }
}

impl From<ExploreError> for Stop {
    fn from(error: ExploreError) -> Self {
        match error {
            ExploreError::Refused(refusal) => Stop::Refused(refusal),
            ExploreError::Broken(error) => Stop::Failed(error.to_string()),
        }
    }
}

/// What `gatter run` prints: the scenarios that passed, in declared order.
#[derive(Serialize)]
struct Passed<'a> {
    scenarios: Vec<&'a str>,
}

/// What a refusal prints on stderr.
#[derive(Serialize)]
struct Refused<'a> {
    refused: ExpectedRefusal,
    detail: &'a str,
}

/// What a failing scenario prints on stderr.
#[derive(Serialize)]
struct Failed<'a> {
    failed: &'a ScenarioFailure,
}

/// Runs `invocation`'s command over `text`, the content of its file.
pub fn execute(invocation: &Invocation, text: &str) -> Outcome {
    if let Err(message) = weights_named(&invocation.weights, text) {
        return Outcome::Usage(message);
    }
    let command = invocation.command;
    let lifter = ModelspecLifter::new(Files::new(&invocation.file, &invocation.weights));
    let result = match command {
        Command::Check => check_command(text),
        Command::Run => run_command(text, &lifter),
        Command::Explore => explore_command(text, &lifter),
        Command::Search if invocation.genetic => genetic_command(
            text,
            Threads::new(invocation.threads),
            invocation.seed,
            &lifter,
        ),
        Command::Search => search_command(text, Threads::new(invocation.threads), &lifter),
        Command::Kpi => kpi_command(text, &lifter),
        Command::Learn => match &invocation.learn {
            Some(learn) => learn_command(text, &invocation.file, learn),
            None => Err(Stop::Failed(
                "`learn` needs --modelspec and --out".to_owned(),
            )),
        },
    };
    match result {
        Ok(yaml) => Outcome::Printed(yaml),
        Err(Stop::Refused(refusal)) => {
            let printed = Refused {
                refused: ExpectedRefusal {
                    command,
                    word: refusal.word,
                    at: refusal.at.clone(),
                },
                detail: &refusal.detail,
            };
            yaml(&printed).map_or_else(Outcome::Failed, Outcome::Refused)
        }
        Err(Stop::Scenario(failure)) => {
            yaml(&Failed { failed: &failure }).map_or_else(Outcome::Failed, Outcome::ScenarioFailed)
        }
        Err(Stop::Failed(message)) => Outcome::Failed(message),
    }
}

/// Rule `lifting`, step 3: every `--weights` names a learned instance of the document, by its
/// path below the composite (in a kind's document, the kind's name), once `check` admits
/// the document; a document `check` refuses is left to the command, which refuses it.
fn weights_named(weights: &[(String, PathBuf)], text: &str) -> Result<(), String> {
    if weights.is_empty() {
        return Ok(());
    }
    let circuits = match read(text) {
        Ok(Document::Composite(document)) => match check_document(&document) {
            Ok(circuit) => vec![circuit],
            Err(_) => return Ok(()),
        },
        Ok(Document::Kind(kind)) => match kind_circuits(&kind, &Catalog::atoms()) {
            Ok(circuits) => circuits,
            Err(_) => return Ok(()),
        },
        Ok(Document::Meta(_)) => Vec::new(),
        Err(_) => return Ok(()),
    };
    let learned = |instance: &str| {
        circuits.iter().any(|circuit| {
            circuit
                .units()
                .iter()
                .any(|unit| unit.path.as_str() == instance && unit.learned().is_some())
        })
    };
    match weights.iter().find(|(instance, _)| !learned(instance)) {
        Some((instance, _)) => Err(format!(
            "--weights names `{instance}`, which is no learned instance of the document \
             (an instance path below the composite, `/` between levels)"
        )),
        None => Ok(()),
    }
}

fn yaml<T: Serialize>(value: &T) -> Result<String, String> {
    serde_saphyr::to_string(value).map_err(|error| format!("cannot write the result: {error}"))
}

pub(crate) fn printed<T: Serialize>(value: &T) -> Result<String, Stop> {
    yaml(value).map_err(Stop::Failed)
}

/// The document of `text`, which must hold a composite.
pub(crate) fn composite(text: &str) -> Result<CompositeDocument, Refusal> {
    match read(text)? {
        Document::Composite(document) => Ok(*document),
        Document::Kind(_) | Document::Meta(_) => Err(Refusal::new(
            RefusalWord::MalformedDocument,
            "composite",
            "this command needs a composite document",
        )),
    }
}

/// `check`: the obligations of the admitted composite.
fn check_command(text: &str) -> Result<String, Stop> {
    let document = composite(text)?;
    let circuit = check_document(&document)?;
    printed(&CheckExpect {
        obligations: circuit.obligations().to_vec(),
    })
}

/// `run`: the scenarios of a composite or a kind declaration, every one passing.
fn run_command(text: &str, lifter: &Lifter) -> Result<String, Stop> {
    let document = read(text)?;
    let scenarios = match &document {
        Document::Composite(document) => document
            .composite
            .scenarios
            .iter()
            .map(|scenario| scenario.name.as_str())
            .collect(),
        Document::Kind(kind) => kind
            .scenarios
            .iter()
            .map(|scenario| scenario.name.as_str())
            .collect(),
        Document::Meta(_) => Vec::new(),
    };
    match run_with(&document, &Catalog::atoms(), lifter) {
        Ok(count) if count == scenarios.len() => printed(&Passed { scenarios }),
        Ok(count) => Err(Stop::Failed(format!(
            "the kernel ran {count} scenarios of the {} the document has",
            scenarios.len()
        ))),
        Err(error) => Err(error.into()),
    }
}

/// `explore`: the exhaustive exploration with the bound of the document's `explore`.
fn explore_command(text: &str, lifter: &Lifter) -> Result<String, Stop> {
    let document = composite(text)?;
    let section = document.explore.as_ref().ok_or_else(|| {
        Refusal::new(
            RefusalWord::MalformedDocument,
            "explore",
            "the document states no exploration",
        )
    })?;
    let circuit = check_document(&document)?;
    require_input_limit(&circuit)?;
    let circuit = lift(circuit, lifter, Untrained::Refuse)?;
    let exploration = explore(&circuit, section.bound)?;
    printed(&exploration.expect())
}

/// `search`: the table of the document's `search`, its variants on `threads`, with its front
/// when the composite declares KPIs.
fn search_command(text: &str, threads: Threads, lifter: &Lifter) -> Result<String, Stop> {
    let document = composite(text)?;
    let search = Search::new(&document)?;
    searched(search.run_with(&threads, lifter))
}

/// `search --genetic`: the seed, the variants evaluated, the stillborn ones and the front of
/// the genetic search, each batch on `threads`; `seed` replaces the file's.
fn genetic_command(
    text: &str,
    threads: Threads,
    seed: Option<u64>,
    lifter: &Lifter,
) -> Result<String, Stop> {
    let document = composite(text)?;
    let genetic = Genetic::new(&document, seed)?;
    searched(genetic.run_with(&threads, lifter))
}

fn searched<T: Serialize>(result: Result<T, SearchError>) -> Result<String, Stop> {
    match result {
        Ok(result) => printed(&result).map(plain_numbers),
        Err(SearchError::Refused(refusal)) => Err(Stop::Refused(refusal)),
        Err(error @ (SearchError::Executor { .. } | SearchError::Broken(_))) => {
            Err(Stop::Failed(error.to_string()))
        }
    }
}

/// `kpi`: each KPI's derived and measured value and the findings; a finding exits 0.
fn kpi_command(text: &str, lifter: &Lifter) -> Result<String, Stop> {
    let document = composite(text)?;
    match kpi_document_with(&document, lifter) {
        Ok(result) => printed(&result).map(plain_numbers),
        Err(error) => Err(error.into()),
    }
}

/// Rule `kpi`: a number prints in plain notation, with no exponent. The YAML writer spells a
/// very small or very large binary64 with one (`1.0e-7`); every plain scalar it wrote that way
/// is spelled again as the shortest plain decimal that reads back as the same binary64. A
/// string of that shape is always quoted by the writer, so only numbers change.
fn plain_numbers(yaml: String) -> String {
    if !yaml.contains(['e', 'E']) {
        return yaml;
    }
    let mut out = String::with_capacity(yaml.len());
    for line in yaml.split_inclusive('\n') {
        let body = line.trim_end_matches('\n');
        let start = body
            .rfind(": ")
            .map(|at| at + 2)
            .or_else(|| {
                let indent = body.len() - body.trim_start().len();
                body.get(indent..)?.starts_with("- ").then_some(indent + 2)
            })
            .unwrap_or(0);
        let (head, scalar) = body.split_at(start);
        match exponent_number(scalar) {
            Some(number) => {
                out.push_str(head);
                out.push_str(&number.to_string());
                out.push_str(&line[body.len()..]);
            }
            None => out.push_str(line),
        }
    }
    out
}

/// The number `scalar` spells, when it is a decimal with an exponent (`-1.5e-7`, `2.0e+16`).
fn exponent_number(scalar: &str) -> Option<Number> {
    let (mantissa, exponent) = scalar.split_once(['e', 'E'])?;
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    let mantissa = mantissa.strip_prefix('-').unwrap_or(mantissa);
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, "0"));
    let exponent = exponent.strip_prefix(['+', '-']).unwrap_or(exponent);
    if !(digits(whole) && digits(fraction) && digits(exponent)) {
        return None;
    }
    scalar.parse::<f64>().ok().and_then(Number::new)
}
