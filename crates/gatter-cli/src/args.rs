//! The command line: `gatter <command> <file> [--threads <n>] [--genetic] [--seed <n>]
//! [--weights <instance>=<file>]...`, and `gatter learn <file> --modelspec <path> --out <directory>
//! [--backend cpu|vulkan]`.

use std::ffi::OsString;
use std::num::NonZeroUsize;
use std::path::PathBuf;

use gatter_core::Command;

/// What a command line asks for.
#[derive(Debug, PartialEq, Eq)]
pub enum Parsed {
    /// `--help`, `-h` or `help`: print [`crate::USAGE`].
    Help,
    /// `--version` or `-V`, alone: print `gatter <version>`.
    Version,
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
    /// `run`, `explore`, `search` and `kpi` only: per learned instance, by its path below the
    /// composite, the checkpoint file that replaces the one its `weights` names (rule `lifting`).
    pub weights: Vec<(String, PathBuf)>,
    /// `learn` only: the modelspec command line, the directory written, and the backend.
    pub learn: Option<Learn>,
}

/// What `learn` is given besides its file (rule `learn`).
#[derive(Debug, PartialEq, Eq)]
pub struct Learn {
    /// The `modelspec` executable.
    pub modelspec: PathBuf,
    /// The directory the lowering, the recording and the checkpoint of each node are written
    /// to.
    pub out: PathBuf,
    /// The backend of `modelspec train`: `cpu` or `vulkan`.
    pub backend: String,
}

/// Parses the arguments after the program name; an `Err` is the usage error, for people.
pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Parsed, String> {
    let mut args = args.into_iter();
    let first = args.next().ok_or("no command given")?;
    let command = match first.to_str() {
        Some("-h" | "--help" | "help") => return Ok(Parsed::Help),
        Some("-V" | "--version") => {
            return match args.next() {
                None => Ok(Parsed::Version),
                Some(extra) => Err(format!("--version takes no argument; {extra:?} is one")),
            };
        }
        Some("check") => Command::Check,
        Some("run") => Command::Run,
        Some("explore") => Command::Explore,
        Some("search") => Command::Search,
        Some("kpi") => Command::Kpi,
        Some("learn") => Command::Learn,
        _ => return Err(format!("unknown command {first:?}")),
    };
    let mut file = None;
    let mut threads = None;
    let mut genetic = false;
    let mut seed = None;
    let mut weights: Vec<(String, PathBuf)> = Vec::new();
    let mut modelspec = None;
    let mut out = None;
    let mut backend = None;
    let mut options_end = false;
    while let Some(arg) = args.next() {
        let text = arg.to_str().filter(|_| !options_end);
        let (option, inline) = split_option(text);
        match (option, inline) {
            (Some("-h" | "--help"), None) => return Ok(Parsed::Help),
            (Some("--"), None) => options_end = true,
            (Some("--threads"), inline) => {
                let value = option_value("--threads", inline, &mut args)?;
                set_threads(&mut threads, &value)?;
            }
            (Some("--genetic"), None) => {
                if genetic {
                    return Err("--genetic is given twice".to_owned());
                }
                genetic = true;
            }
            (Some("--seed"), inline) => {
                let value = option_value("--seed", inline, &mut args)?;
                set_seed(&mut seed, &value)?;
            }
            (Some("--weights"), inline) => {
                let value = option_value("--weights", inline, &mut args)?;
                add_weights(&mut weights, &value)?;
            }
            (Some("--modelspec"), inline) => {
                let value = option_value("--modelspec", inline, &mut args)?;
                set_once(&mut modelspec, "--modelspec", PathBuf::from(value))?;
            }
            (Some("--out"), inline) => {
                let value = option_value("--out", inline, &mut args)?;
                set_once(&mut out, "--out", PathBuf::from(value))?;
            }
            (Some("--backend"), inline) => {
                let value = option_value("--backend", inline, &mut args)?;
                if !matches!(value.as_str(), "cpu" | "vulkan") {
                    return Err(format!("--backend is cpu or vulkan, not {value:?}"));
                }
                set_once(&mut backend, "--backend", value)?;
            }
            (Some(option), _) if option.starts_with('-') && option != "-" => {
                return Err(format!("unknown option {:?}", text.unwrap_or(option)));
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
    if !weights.is_empty() && matches!(command, Command::Check | Command::Learn) {
        return Err(
            "--weights is an option of `run`, `explore`, `search` and `kpi` only".to_owned(),
        );
    }
    let learn = if command == Command::Learn {
        Some(Learn {
            modelspec: modelspec.ok_or("`learn` needs --modelspec <path>")?,
            out: out.ok_or("`learn` needs --out <directory>")?,
            backend: backend.unwrap_or_else(|| "cpu".to_owned()),
        })
    } else {
        if modelspec.is_some() || out.is_some() || backend.is_some() {
            return Err("--modelspec, --out and --backend are options of `learn` only".to_owned());
        }
        None
    };
    Ok(Parsed::Invocation(Invocation {
        command,
        file,
        threads,
        genetic,
        seed,
        weights,
        learn,
    }))
}

/// A long option written `--<name>=<value>` as its name and the value after the first `=`,
/// taken once: in `--seed=--seed=5` the value is `--seed=5`. Any other argument is itself, with
/// no value.
fn split_option(text: Option<&str>) -> (Option<&str>, Option<&str>) {
    match text {
        Some(text) if text.starts_with("--") => match text.split_once('=') {
            Some((option, value)) => (Some(option), Some(value)),
            None => (Some(text), None),
        },
        other => (other, None),
    }
}

/// The value of `option`: the one written after its `=`, else the next argument.
fn option_value(
    option: &str,
    inline: Option<&str>,
    args: &mut impl Iterator<Item = OsString>,
) -> Result<String, String> {
    match inline {
        Some(value) => Ok(value.to_owned()),
        None => args
            .next()
            .map(|value| value.to_string_lossy().into_owned())
            .ok_or_else(|| format!("{option} needs a value")),
    }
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

/// `--weights <instance>=<file>`: the instance's path below the composite and the file, an
/// instance named once.
fn add_weights(weights: &mut Vec<(String, PathBuf)>, value: &str) -> Result<(), String> {
    let (instance, file) = value
        .split_once('=')
        .filter(|(instance, file)| !instance.is_empty() && !file.is_empty())
        .ok_or_else(|| format!("--weights takes <instance>=<file>, not {value:?}"))?;
    if weights.iter().any(|(known, _)| known == instance) {
        return Err(format!("--weights names the instance {instance:?} twice"));
    }
    weights.push((instance.to_owned(), PathBuf::from(file)));
    Ok(())
}

fn set_once<T>(slot: &mut Option<T>, option: &str, value: T) -> Result<(), String> {
    if slot.is_some() {
        return Err(format!("{option} is given twice"));
    }
    *slot = Some(value);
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
