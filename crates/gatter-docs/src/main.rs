//! `gatter-docs`: writes or checks every file under `website/data/`, and checks a built site.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use gatter_docs::site::{drift, expected, write};
use gatter_docs::verify::verify_build;

const USAGE: &str = "\
usage: gatter-docs generate [--check] [--root <dir>] [--gatter <path>]
       gatter-docs verify-build <build dir> [--root <dir>]

  generate        write every file under website/data/ and remove the stale ones; with
                  --check write nothing, and fail naming the first file that differs
  verify-build    check that the built site's example page `confirm` mounts the circuit,
                  exploration and search animations, and that every mounted data file
                  equals the one under website/data/

--root is the repository root (default: the current directory). --gatter is the gatter
binary whose runs are recorded (default: the `gatter` beside this binary, built by
`cargo build -p gatter-cli`).

exit codes: 0 done or current; 1 a file differs, or the build does not mount the data;
2 usage error, or the data could not be generated";

enum Action {
    Generate {
        check: bool,
        root: PathBuf,
        gatter: Option<PathBuf>,
    },
    VerifyBuild {
        build: PathBuf,
        root: PathBuf,
    },
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let action = match parse(&args) {
        Ok(Some(action)) => action,
        Ok(None) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(message) => {
            eprintln!("gatter-docs: {message}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match action {
        Action::Generate {
            check,
            root,
            gatter,
        } => generate(&root, check, gatter),
        Action::VerifyBuild { build, root } => match verify_build(&root, &build) {
            Ok(mounts) => {
                println!(
                    "gatter-docs: the build mounts {} animations over current data",
                    mounts.len()
                );
                ExitCode::SUCCESS
            }
            Err(problems) => {
                for problem in &problems {
                    eprintln!("gatter-docs: {problem}");
                }
                ExitCode::from(1)
            }
        },
    }
}

fn parse(args: &[String]) -> Result<Option<Action>, String> {
    let Some((command, rest)) = args.split_first() else {
        return Err("no command given".to_owned());
    };
    let mut check = false;
    let mut root = None;
    let mut gatter = None;
    let mut positional = Vec::new();
    let mut rest = rest.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--check" => check = true,
            "--root" => {
                root = Some(PathBuf::from(
                    rest.next().ok_or("--root needs a directory")?,
                ));
            }
            "--gatter" => {
                gatter = Some(PathBuf::from(rest.next().ok_or("--gatter needs a path")?));
            }
            other if other.starts_with('-') => return Err(format!("unknown option {other}")),
            other => positional.push(PathBuf::from(other)),
        }
    }
    let root = root.unwrap_or_else(|| PathBuf::from("."));
    match command.as_str() {
        "-h" | "--help" | "help" => Ok(None),
        "generate" if positional.is_empty() => Ok(Some(Action::Generate {
            check,
            root,
            gatter,
        })),
        "verify-build" if !check && gatter.is_none() && positional.len() == 1 => {
            let build = positional.remove(0);
            Ok(Some(Action::VerifyBuild { build, root }))
        }
        "generate" | "verify-build" => Err(format!("wrong arguments for {command}")),
        other => Err(format!("unknown command {other}")),
    }
}

/// The `gatter` built beside this binary.
fn sibling_gatter() -> Result<PathBuf, String> {
    let me =
        std::env::current_exe().map_err(|error| format!("cannot locate gatter-docs: {error}"))?;
    let gatter = me.with_file_name(format!("gatter{}", std::env::consts::EXE_SUFFIX));
    if gatter.is_file() {
        Ok(gatter)
    } else {
        Err("no gatter binary beside gatter-docs; build it with `cargo build -p gatter-cli` or pass --gatter".to_owned())
    }
}

fn generate(root: &Path, check: bool, gatter: Option<PathBuf>) -> ExitCode {
    let gatter = match gatter.map_or_else(sibling_gatter, Ok) {
        Ok(gatter) => gatter,
        Err(message) => {
            eprintln!("gatter-docs: {message}");
            return ExitCode::from(2);
        }
    };
    let files = match expected(root, &gatter) {
        Ok(files) => files,
        Err(message) => {
            eprintln!("gatter-docs: {message}");
            return ExitCode::from(2);
        }
    };
    if check {
        match drift(root, &files) {
            Ok(found) if found.is_empty() => {
                println!("gatter-docs: {} generated files are current", files.len());
                ExitCode::SUCCESS
            }
            Ok(found) => {
                if let Some(first) = found.first() {
                    eprintln!("gatter-docs: {first}");
                }
                if found.len() > 1 {
                    let more = found.len() - 1;
                    let files = if more == 1 {
                        "file differs"
                    } else {
                        "files differ"
                    };
                    eprintln!("gatter-docs: {more} more {files}");
                }
                eprintln!("gatter-docs: run `gatter-docs generate` and commit the result");
                ExitCode::from(1)
            }
            Err(message) => {
                eprintln!("gatter-docs: {message}");
                ExitCode::from(2)
            }
        }
    } else {
        match write(root, &files) {
            Ok(written) => {
                println!(
                    "gatter-docs: {} generated files, {written} written",
                    files.len()
                );
                ExitCode::SUCCESS
            }
            Err(message) => {
                eprintln!("gatter-docs: {message}");
                ExitCode::from(2)
            }
        }
    }
}
