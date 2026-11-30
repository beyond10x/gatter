//! The test step of `task check`: fetch every package of the lockfile, build the test binaries,
//! run them with `cargo nextest run --workspace` under a deadline of 120 s, then print the ten
//! slowest tests from nextest's JUnit report.

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::thread;
use std::time::{Duration, Instant};

use crate::junit::{self, TestCase};

/// The step budget. The step's `--deadline` flag can lower it, never raise it.
pub const MAX_DEADLINE: Duration = Duration::from_secs(120);

/// How long a stopped command gets between SIGTERM and SIGKILL. nextest uses it to end its tests.
const GRACE: Duration = Duration::from_secs(15);

const POLL: Duration = Duration::from_millis(50);

/// How a command run under a deadline ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// It ended by itself before the deadline, with this status.
    Exited(ExitStatus),
    /// The deadline passed and the command was stopped.
    DeadlineExceeded,
    /// The packages of the lockfile were not fetched; nothing was built. Only the test step ends
    /// this way.
    FetchFailed(ExitStatus),
    /// The test binaries did not build; nothing ran. Only the test step ends this way.
    BuildFailed(ExitStatus),
}

/// One run of the test step.
#[derive(Debug)]
pub struct StepReport {
    pub ended: Ended,
    /// From the start of the test run to its end; the fetch and the build before it are not
    /// counted. For a failed fetch or build, the time of that command.
    pub elapsed: Duration,
    /// The tests of nextest's JUnit report of this run; empty when it wrote none.
    pub cases: Vec<TestCase>,
}

impl StepReport {
    /// The step passes when nextest ended by itself, before the deadline, with success.
    pub fn passed(&self) -> bool {
        matches!(self.ended, Ended::Exited(status) if status.success())
    }
}

/// What one run of the step runs.
#[derive(Debug, Clone)]
pub struct StepOptions {
    pub deadline: Duration,
    /// The nextest profile: `NEXTEST_PROFILE`, else `default`. CI sets `ci`.
    pub profile: String,
    /// Further arguments to `cargo nextest run`, such as a filter.
    pub nextest_args: Vec<String>,
}

/// The three phases of the step: fetching the packages of the lockfile, building the test
/// binaries, then running them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// `cargo fetch --locked`, for every platform. A build fetches only what it compiles for the
    /// host, but the tests read `cargo metadata --offline`, which needs the whole lockfile. So a
    /// fresh cargo home (CI) and a warm one (a local run) take the same path.
    Fetch,
    Build,
    Run,
}

/// The cargo commands of the step, in the order it runs them.
pub fn commands(options: &StepOptions) -> Vec<(Phase, Vec<String>)> {
    [Phase::Fetch, Phase::Build, Phase::Run]
        .into_iter()
        .map(|phase| (phase, cargo_args(options, phase)))
        .collect()
}

/// The arguments to cargo of one phase: `fetch --locked` for the fetch; else
/// `nextest run --workspace --profile <profile> <args>`, and `--no-run` for the build.
pub fn cargo_args(options: &StepOptions, phase: Phase) -> Vec<String> {
    if phase == Phase::Fetch {
        return vec!["fetch".to_string(), "--locked".to_string()];
    }
    let mut args: Vec<String> = [
        "nextest",
        "run",
        "--workspace",
        "--profile",
        &options.profile,
    ]
    .into_iter()
    .map(String::from)
    .chain(options.nextest_args.iter().cloned())
    .collect();
    if phase == Phase::Build {
        args.push("--no-run".to_string());
    }
    args
}

/// A deadline in whole seconds, from 1 to 120.
pub fn parse_deadline(text: &str) -> Result<Duration, String> {
    let max = MAX_DEADLINE.as_secs();
    match text.parse::<u64>() {
        Ok(secs) if (1..=max).contains(&secs) => Ok(Duration::from_secs(secs)),
        _ => Err(format!(
            "--deadline {text}: give whole seconds from 1 to {max}"
        )),
    }
}

/// The nextest profile the environment names (`NEXTEST_PROFILE`), else `default`.
pub fn profile_from_env() -> String {
    std::env::var("NEXTEST_PROFILE")
        .ok()
        .filter(|p| !p.is_empty())
        .unwrap_or_else(|| "default".to_string())
}

/// Runs the command; when it is still running at the deadline, sends it SIGTERM, and SIGKILL
/// after a grace period. Returns how it ended and how long it ran.
pub fn run_with_deadline(
    command: &mut Command,
    deadline: Duration,
) -> io::Result<(Ended, Duration)> {
    let start = Instant::now();
    let mut child = command.spawn()?;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok((Ended::Exited(status), start.elapsed()));
        }
        let elapsed = start.elapsed();
        if elapsed >= deadline {
            break;
        }
        thread::sleep(POLL.min(deadline - elapsed));
    }
    // The child is not reaped yet, so its pid still names it.
    let _ = Command::new("kill")
        .arg("-TERM")
        .arg(child.id().to_string())
        .status();
    let grace_end = Instant::now() + GRACE;
    while Instant::now() < grace_end {
        if child.try_wait()?.is_some() {
            return Ok((Ended::DeadlineExceeded, start.elapsed()));
        }
        thread::sleep(POLL);
    }
    child.kill()?;
    child.wait()?;
    Ok((Ended::DeadlineExceeded, start.elapsed()))
}

/// The cargo that started this tool (`CARGO`), else `cargo` on the path.
pub fn cargo() -> PathBuf {
    std::env::var_os("CARGO").map_or_else(|| PathBuf::from("cargo"), PathBuf::from)
}

/// The nearest directory at or above the current one whose `Cargo.toml` declares `[workspace]`.
pub fn workspace_root() -> io::Result<PathBuf> {
    let current = std::env::current_dir()?;
    for dir in current.ancestors() {
        let manifest = dir.join("Cargo.toml");
        if let Ok(text) = std::fs::read_to_string(&manifest)
            && text.lines().any(|l| l.trim() == "[workspace]")
        {
            return Ok(dir.to_path_buf());
        }
    }
    Err(io::Error::new(
        io::ErrorKind::NotFound,
        format!("no Cargo workspace at or above {}", current.display()),
    ))
}

/// Where nextest writes the JUnit report of a profile (`junit.path` in `.config/nextest.toml`).
pub fn junit_path(root: &Path, profile: &str) -> PathBuf {
    let target = match std::env::var_os("CARGO_TARGET_DIR") {
        Some(dir) => root.join(dir),
        None => root.join("target"),
    };
    target.join("nextest").join(profile).join("junit.xml")
}

/// Runs the step once, through [`commands`]. First it fetches every package of the lockfile and
/// builds the test binaries (`cargo nextest run --no-run` with the same profile and arguments),
/// both bounded only by the build pool, so a cold cache never fails the step on its deadline.
/// Then it runs the tests under the deadline and reads the JUnit report this run wrote.
pub fn run(options: &StepOptions) -> io::Result<StepReport> {
    let root = workspace_root()?;
    let report = junit_path(&root, &options.profile);
    match std::fs::remove_file(&report) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }

    for (phase, args) in commands(options) {
        let mut command = Command::new(cargo());
        command.current_dir(&root).args(&args);
        if phase == Phase::Run {
            println!(
                "test step: run: cargo {} (deadline {} s)",
                args.join(" "),
                options.deadline.as_secs()
            );
            let (ended, elapsed) = run_with_deadline(&mut command, options.deadline)?;
            let cases = std::fs::read_to_string(&report)
                .map(|x| junit::parse(&x))
                .unwrap_or_default();
            return Ok(StepReport {
                ended,
                elapsed,
                cases,
            });
        }
        let (name, failed): (&str, fn(ExitStatus) -> Ended) = if phase == Phase::Fetch {
            ("fetch", Ended::FetchFailed)
        } else {
            ("build", Ended::BuildFailed)
        };
        println!("test step: {name}: cargo {}", args.join(" "));
        let start = Instant::now();
        let status = command.status()?;
        if !status.success() {
            return Ok(StepReport {
                ended: failed(status),
                elapsed: start.elapsed(),
                cases: Vec::new(),
            });
        }
    }
    unreachable!("the run is the last command of the step")
}

/// The ten slowest tests and how the step ended, for the log.
pub fn summary(report: &StepReport, deadline: Duration) -> String {
    let mut text = junit::format_slowest(&report.cases, 10);
    let secs = report.elapsed.as_secs_f64();
    text.push_str(&match report.ended {
        Ended::Exited(status) if status.success() => format!("test step: passed in {secs:.1} s\n"),
        Ended::Exited(status) => format!("test step: failed in {secs:.1} s ({status})\n"),
        Ended::DeadlineExceeded => format!(
            "test step: FAILED: the deadline of {} s passed; nextest was stopped after {secs:.1} s\n",
            deadline.as_secs()
        ),
        Ended::FetchFailed(status) => format!(
            "test step: FAILED: the packages of the lockfile were not fetched in {secs:.1} s ({status})\n"
        ),
        Ended::BuildFailed(status) => {
            format!("test step: FAILED: the test binaries did not build in {secs:.1} s ({status})\n")
        }
    });
    text
}
