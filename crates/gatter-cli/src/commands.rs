//! The four commands: each takes a file's text, calls the kernel and gives the YAML to print.

use gatter_core::{
    Catalog, CheckExpect, Command, CompositeDocument, Document, ExpectedRefusal, Refusal,
    RefusalWord, RunError, ScenarioFailure, check_document, read, run,
};
use gatter_explore::explore;
use gatter_variant::{SearchError, search};
use serde::Serialize;

use crate::args::Invocation;
use crate::threads::Threads;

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
}

/// Why a command gave no result.
enum Stop {
    Refused(Refusal),
    Scenario(ScenarioFailure),
    Failed(String),
}

impl From<Refusal> for Stop {
    fn from(refusal: Refusal) -> Self {
        Stop::Refused(refusal)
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
    let command = invocation.command;
    let result = match command {
        Command::Check => check_command(text),
        Command::Run => run_command(text),
        Command::Explore => explore_command(text),
        Command::Search => search_command(text, Threads::new(invocation.threads)),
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

fn yaml<T: Serialize>(value: &T) -> Result<String, String> {
    serde_saphyr::to_string(value).map_err(|error| format!("cannot write the result: {error}"))
}

fn printed<T: Serialize>(value: &T) -> Result<String, Stop> {
    yaml(value).map_err(Stop::Failed)
}

/// The document of `text`, which must hold a composite.
fn composite(text: &str) -> Result<CompositeDocument, Refusal> {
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
fn run_command(text: &str) -> Result<String, Stop> {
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
    match run(&document, &Catalog::atoms()) {
        Ok(count) if count == scenarios.len() => printed(&Passed { scenarios }),
        Ok(count) => Err(Stop::Failed(format!(
            "the kernel ran {count} scenarios of the {} the document has",
            scenarios.len()
        ))),
        Err(RunError::Refused(refusal)) => Err(Stop::Refused(refusal)),
        Err(RunError::Failed(failure)) => Err(Stop::Scenario(failure)),
    }
}

/// `explore`: the exhaustive exploration with the bound of the document's `explore`.
fn explore_command(text: &str) -> Result<String, Stop> {
    let document = composite(text)?;
    let section = document.explore.as_ref().ok_or_else(|| {
        Refusal::new(
            RefusalWord::MalformedDocument,
            "explore",
            "the document states no exploration",
        )
    })?;
    let circuit = check_document(&document)?;
    let exploration = explore(&circuit, section.bound)?;
    printed(&exploration.expect())
}

/// `search`: the table of the document's `search`, its variants on `threads`.
fn search_command(text: &str, threads: Threads) -> Result<String, Stop> {
    let document = composite(text)?;
    match search(&document, &threads) {
        Ok(table) => printed(&table),
        Err(SearchError::Refused(refusal)) => Err(Stop::Refused(refusal)),
        Err(error @ SearchError::Executor { .. }) => Err(Stop::Failed(error.to_string())),
    }
}
