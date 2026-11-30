//! `gatter-xtask`: the repository tasks of gatter.

use std::io::Read;
use std::process::ExitCode;

use gatter_xtask::step::{self, Ended, MAX_DEADLINE, StepOptions};
use gatter_xtask::{budget_proof, classify};

const USAGE: &str = "\
usage: gatter-xtask <command>

  classify-paths                 read changed paths, one per line on stdin; print
                                 `planning-only`, `docs-site` or `code`
  test [--deadline <secs>] [--profile <name>] [-- <nextest args>]
                                 the test step: cargo fetch --locked, then cargo nextest
                                 run --workspace under a deadline of 120 s (lower only),
                                 then the ten slowest tests
  budget-proof [--profile <name>]
                                 show that a test past 60 s is killed and that the step
                                 fails on its deadline

The profile is --profile, else NEXTEST_PROFILE, else `default`.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("gatter-xtask: {message}");
            ExitCode::from(2)
        }
    }
}

fn run(args: &[String]) -> Result<ExitCode, String> {
    let Some((command, rest)) = args.split_first() else {
        return Err(USAGE.to_string());
    };
    match command.as_str() {
        "classify-paths" => {
            if !rest.is_empty() {
                return Err(USAGE.to_string());
            }
            let mut input = String::new();
            std::io::stdin()
                .read_to_string(&mut input)
                .map_err(|e| format!("stdin: {e}"))?;
            println!("{}", classify::classify(input.lines()).as_str());
            Ok(ExitCode::SUCCESS)
        }
        "test" => {
            let options = step_options(rest)?;
            let report = step::run(&options).map_err(|e| format!("test step: {e}"))?;
            print!("{}", step::summary(&report, options.deadline));
            Ok(match report.ended {
                Ended::Exited(status) if status.success() => ExitCode::SUCCESS,
                Ended::Exited(status) => ExitCode::from(
                    status
                        .code()
                        .and_then(|c| u8::try_from(c).ok())
                        .unwrap_or(1),
                ),
                Ended::DeadlineExceeded | Ended::FetchFailed(_) | Ended::BuildFailed(_) => {
                    ExitCode::FAILURE
                }
            })
        }
        "budget-proof" => {
            let options = step_options(rest)?;
            if !options.nextest_args.is_empty() || options.deadline != MAX_DEADLINE {
                return Err(USAGE.to_string());
            }
            let held =
                budget_proof::run(&options.profile).map_err(|e| format!("budget proof: {e}"))?;
            Ok(if held {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            })
        }
        "-h" | "--help" | "help" => {
            println!("{USAGE}");
            Ok(ExitCode::SUCCESS)
        }
        _ => Err(USAGE.to_string()),
    }
}

fn step_options(args: &[String]) -> Result<StepOptions, String> {
    let mut options = StepOptions {
        deadline: MAX_DEADLINE,
        profile: step::profile_from_env(),
        nextest_args: Vec::new(),
    };
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--deadline" => {
                let value = iter.next().ok_or("--deadline needs a value")?;
                options.deadline = step::parse_deadline(value)?;
            }
            "--profile" => {
                options.profile = iter.next().ok_or("--profile needs a value")?.clone();
            }
            "--" => {
                options.nextest_args = iter.by_ref().cloned().collect();
            }
            _ => return Err(USAGE.to_string()),
        }
    }
    Ok(options)
}
