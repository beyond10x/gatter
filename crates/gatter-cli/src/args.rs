//! The command line: `gatter <command> <file> [--threads <n>] [--genetic] [--seed <n>]`.

use std::ffi::OsString;
use std::num::NonZeroUsize;
use std::path::PathBuf;

use gatter_core::Command;

/// What a command line asks for.
#[derive(Debug, PartialEq, Eq)]
pub enum Parsed {
    /// `--help`, `-h` or `help`: print [`crate::USAGE`].
    Help,
    /// A command over a file.
    Invocation(Invocation),
}

/// A command over a file.
#[derive(Debug, PartialEq, Eq)]
pub struct Invocation {
    /// The command.
    pub command: Command,
    /// The `gatter/1` file.
    pub file: PathBuf,
    /// `search` only: the threads to run the variants on; `None` is the host's available
    /// parallelism.
    pub threads: Option<NonZeroUsize>,
    /// `search` only: the genetic search instead of the exhaustive one (rule `genetic`).
    pub genetic: bool,
    /// `search --genetic` only: the seed that replaces the file's.
    pub seed: Option<u64>,
}

/// Parses the arguments after the program name; an `Err` is the usage error, for people.
pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Parsed, String> {
    let mut args = args.into_iter();
    let first = args.next().ok_or("no command given")?;
    let command = match first.to_str() {
        Some("-h" | "--help" | "help") => return Ok(Parsed::Help),
        Some("check") => Command::Check,
        Some("run") => Command::Run,
        Some("explore") => Command::Explore,
        Some("search") => Command::Search,
        Some("kpi") => Command::Kpi,
        _ => return Err(format!("unknown command {first:?}")),
    };
    let mut file = None;
    let mut threads = None;
    let mut genetic = false;
    let mut seed = None;
    let mut options_end = false;
    while let Some(arg) = args.next() {
        let text = arg.to_str().filter(|_| !options_end);
        match text {
            Some("-h" | "--help") => return Ok(Parsed::Help),
            Some("--") => options_end = true,
            Some("--threads") => {
                let value = args.next().ok_or("--threads needs a value")?;
                set_threads(&mut threads, &value.to_string_lossy())?;
            }
            Some(text) if text.starts_with("--threads=") => {
                set_threads(&mut threads, text.trim_start_matches("--threads="))?;
            }
            Some("--genetic") => {
                if genetic {
                    return Err("--genetic is given twice".to_owned());
                }
                genetic = true;
            }
            Some("--seed") => {
                let value = args.next().ok_or("--seed needs a value")?;
                set_seed(&mut seed, &value.to_string_lossy())?;
            }
            Some(text) if text.starts_with("--seed=") => {
                set_seed(&mut seed, text.trim_start_matches("--seed="))?;
            }
            Some(text) if text.starts_with('-') && text != "-" => {
                return Err(format!("unknown option {text:?}"));
            }
            _ if file.is_some() => return Err(format!("one file only; {arg:?} is a second")),
            _ => file = Some(PathBuf::from(arg)),
        }
    }
    let file = file.ok_or("no file given")?;
    if threads.is_some() && command != Command::Search {
        return Err("--threads is an option of `search` only".to_owned());
    }
    if genetic && command != Command::Search {
        return Err("--genetic is an option of `search` only".to_owned());
    }
    if seed.is_some() && !genetic {
        return Err("--seed is an option of `search --genetic` only".to_owned());
    }
    Ok(Parsed::Invocation(Invocation {
        command,
        file,
        threads,
        genetic,
        seed,
    }))
}

fn set_threads(threads: &mut Option<NonZeroUsize>, value: &str) -> Result<(), String> {
    if threads.is_some() {
        return Err("--threads is given twice".to_owned());
    }
    let count = value
        .parse::<NonZeroUsize>()
        .map_err(|_| format!("--threads takes a positive integer, not {value:?}"))?;
    *threads = Some(count);
    Ok(())
}

fn set_seed(seed: &mut Option<u64>, value: &str) -> Result<(), String> {
    if seed.is_some() {
        return Err("--seed is given twice".to_owned());
    }
    let digits = !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit());
    let parsed = value.parse::<u64>().ok().filter(|_| digits);
    *seed = Some(parsed.ok_or_else(|| {
        format!(
            "--seed takes an integer from 0 to {}, not {value:?}",
            u64::MAX
        )
    })?);
    Ok(())
}
