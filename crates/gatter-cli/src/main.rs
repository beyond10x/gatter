//! `gatter`, the command line of gatter and the one crate that does IO (design § 2 G1, § 8).
//!
//! Each command reads one `gatter/1` file, hands its text to the kernel and prints the result
//! on stdout as YAML in the shape of the file's own `expect` block (`spec/meta/documents.yaml`),
//! so the output of a command over a file can be compared with what the file states. A
//! refusal or a failing scenario prints nothing on stdout and its YAML on stderr.

mod args;
mod commands;
mod learn;
mod threads;
mod weights;

use std::io::Write;
use std::process::ExitCode;

use args::Parsed;
use commands::Outcome;

/// Exit code: the command refused the document (stderr: `refused`, `detail`).
const REFUSED: u8 = 1;
/// Exit code: the command line is not one `gatter` understands.
const USAGE_ERROR: u8 = 2;
/// Exit code: a scenario failed (stderr: `failed`).
const SCENARIO_FAILED: u8 = 3;
/// Exit code: `gatter` could not finish: its file could not be read, its output could not be
/// written, the search's executor broke its contract, a learned node could not be evaluated,
/// or `learn` could not run modelspec, write its files, or saw `modelspec train` fail.
const IO_ERROR: u8 = 4;

/// What `--help` prints, and a usage error after its message. The exit codes are the constants
/// above.
const USAGE: &str = "\
usage: gatter <command> <file> [--threads <n>] [--genetic] [--seed <n>]
                              [--weights <instance>=<file>]...
       gatter learn <file> --modelspec <path> --out <directory> [--backend cpu|vulkan]
       gatter --version | -V

Reads one gatter/1 file, hands it to the kernel and prints the result on stdout as YAML, in the
shape of the file's own `expect` block.

commands:
  check <file>                  check the composite; prints its `obligations`
  run <file>                    run the scenarios of a composite or a kind; prints `scenarios`,
                                the names that passed
  explore <file>                explore the composite exhaustively with the bound of the file's
                                `explore`; prints `complete`, `reachable`, `states`, `properties`
  search <file> [--threads <n>] search the variants of the file's `search` on n threads
                                (default: the available parallelism); prints `product`, `rows`
                                and, when the composite declares KPIs, their Pareto `front`
  search <file> --genetic [--seed <n>] [--threads <n>]
                                search the variants genetically with the parameters of the
                                file's `search.genetic`, --seed (0 to 18446744073709551615)
                                replacing its seed; prints `seed`, `evaluated`, `stillborn`,
                                `front`, the same for every thread count
  kpi <file>                    derive and measure the KPIs of the composite; prints `kpis`
                                (each `derived` and `measured` value) and `findings`
  learn <file> --modelspec <path> --out <directory> [--backend cpu|vulkan]
                                train each learned node: write its lowering and recording
                                under the directory, run `<path> train` (modelspec 0.28.0,
                                backend cpu unless vulkan is given); prints one line
                                `<instance> blake3:<hex>` per node
  --version, -V                 print `gatter <version>`

run, explore, search and kpi read the checkpoint of a learned node from the file `weights`
names, beside the document; --weights <instance>=<file> (repeatable) reads that instance's from
<file> instead, whose digest then replaces `weights` (also of a node of `weights: none`);
<instance> is the instance path below the composite, and one that names no learned instance
of the document, or is given twice, is a usage error.

exit codes:
  0  done; the result is on stdout (a KPI finding is a result)
  1  refused; stderr holds `refused` (command, word, at) and `detail`
  2  usage error
  3  a scenario failed (`run`, or `kpi` measuring a KPI); stderr holds `failed` (name, tick,
     port, expected, actual)
  4  gatter could not finish: the file could not be read, the output could not be written,
     the search's executor broke its contract, modelspec could not evaluate a learned node
     (the message names the node, the tick or the explored inputs, and modelspec's message),
     or `learn` could not run modelspec, or write its files, or modelspec exited with another
     status than 0
";

fn main() -> ExitCode {
    let invocation = match args::parse(std::env::args_os().skip(1)) {
        Ok(Parsed::Help) => {
            return write_or_fail(&mut std::io::stdout().lock(), USAGE, 0);
        }
        Ok(Parsed::Version) => {
            let text = concat!("gatter ", env!("CARGO_PKG_VERSION"), "\n");
            return write_or_fail(&mut std::io::stdout().lock(), text, 0);
        }
        Ok(Parsed::Invocation(invocation)) => invocation,
        Err(message) => {
            let text = format!("gatter: {message}\n\n{USAGE}");
            return write_or_fail(&mut std::io::stderr().lock(), &text, USAGE_ERROR);
        }
    };
    let text = match std::fs::read_to_string(&invocation.file) {
        Ok(text) => text,
        Err(error) => {
            let text = format!(
                "gatter: cannot read {}: {error}\n",
                invocation.file.display()
            );
            return write_or_fail(&mut std::io::stderr().lock(), &text, IO_ERROR);
        }
    };
    let (stdout, stderr, code) = match commands::execute(&invocation, &text) {
        Outcome::Printed(yaml) => (yaml, String::new(), 0),
        Outcome::Refused(yaml) => (String::new(), yaml, REFUSED),
        Outcome::ScenarioFailed(yaml) => (String::new(), yaml, SCENARIO_FAILED),
        Outcome::Failed(message) => (String::new(), format!("gatter: {message}\n"), IO_ERROR),
        Outcome::Usage(message) => (
            String::new(),
            format!("gatter: {message}\n\n{USAGE}"),
            USAGE_ERROR,
        ),
    };
    let mut out = std::io::stdout().lock();
    if let Err(error) = out.write_all(stdout.as_bytes()).and_then(|()| out.flush()) {
        let text = format!("gatter: cannot write the result: {error}\n");
        return write_or_fail(&mut std::io::stderr().lock(), &text, IO_ERROR);
    }
    write_or_fail(&mut std::io::stderr().lock(), &stderr, code)
}

/// Writes `text` to `stream` and exits with `code`, or with [`IO_ERROR`] when it cannot.
fn write_or_fail(stream: &mut dyn Write, text: &str, code: u8) -> ExitCode {
    match stream
        .write_all(text.as_bytes())
        .and_then(|()| stream.flush())
    {
        Ok(()) => ExitCode::from(code),
        Err(_) => ExitCode::from(IO_ERROR),
    }
}
