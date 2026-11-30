//! The command line: `gatter <command> <file> [--threads <n>]`.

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
        _ => return Err(format!("unknown command {first:?}")),
    };
    let mut file = None;
    let mut threads = None;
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
    Ok(Parsed::Invocation(Invocation {
        command,
        file,
        threads,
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
