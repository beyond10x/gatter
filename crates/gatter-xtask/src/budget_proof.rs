//! `gatter-xtask budget-proof`: shows that the test step enforces the test budget, by running two
//! ignored tests of this crate through it.
//!
//! - (a) `budget_proof::sleeps_65_s`, run by the step at its full deadline, is killed by the
//!   60 s limit of `.config/nextest.toml` and fails the step.
//! - (b) `budget_proof::sleeps_3_s`, run by the step with `--deadline 2`, fails the step on its
//!   deadline.

use std::io;
use std::process::Command;
use std::time::Duration;

use crate::junit::Outcome;
use crate::nextest_config::TEST_LIMIT_MS;
use crate::step::{self, Ended, MAX_DEADLINE, StepOptions, StepReport};

/// The ignored test that sleeps past the test limit.
pub const KILL_TEST: &str = "budget_proof::sleeps_65_s";
/// The ignored test that sleeps past the deadline of part (b).
pub const DEADLINE_TEST: &str = "budget_proof::sleeps_3_s";

const PART_B_DEADLINE: Duration = Duration::from_secs(2);

/// How late after the limit the kill may be recorded: nextest checks the limit and stops the test.
const KILL_SLACK_MS: u64 = 2_000;

/// Part (a) holds when the step failed as a test run (not on its deadline) and the report shows
/// the test killed on its time limit, at the limit.
pub fn judge_kill(report: &StepReport) -> Result<String, String> {
    let code = match report.ended {
        Ended::Exited(status) if !status.success() => status,
        Ended::Exited(_) => return Err("the step passed".to_string()),
        Ended::DeadlineExceeded => return Err("the step ended on its deadline".to_string()),
    };
    let case = report
        .cases
        .iter()
        .find(|c| c.name == KILL_TEST)
        .ok_or_else(|| format!("{KILL_TEST} is not in the JUnit report"))?;
    if case.outcome != Outcome::TimedOut {
        return Err(format!(
            "{KILL_TEST} ended {:?}, not killed on its time limit",
            case.outcome
        ));
    }
    if !(TEST_LIMIT_MS..TEST_LIMIT_MS + KILL_SLACK_MS).contains(&case.time_ms) {
        return Err(format!(
            "{KILL_TEST} was killed after {} ms, not at the limit of {TEST_LIMIT_MS} ms",
            case.time_ms
        ));
    }
    Ok(format!(
        "{KILL_TEST} was killed after {} ms by the limit of {TEST_LIMIT_MS} ms; the step failed ({code})",
        case.time_ms
    ))
}

/// Part (b) holds when the step was stopped on its deadline, no earlier than the deadline.
pub fn judge_deadline(report: &StepReport, deadline: Duration) -> Result<String, String> {
    if report.ended != Ended::DeadlineExceeded {
        return Err(format!(
            "the step ended {:?}, not on its deadline",
            report.ended
        ));
    }
    if report.elapsed < deadline {
        return Err(format!(
            "the step was stopped after {:?}, before its deadline",
            report.elapsed
        ));
    }
    Ok(format!(
        "the step failed on its deadline of {} s and was stopped after {:.1} s",
        deadline.as_secs(),
        report.elapsed.as_secs_f64()
    ))
}

fn only(test: &str) -> Vec<String> {
    ["--run-ignored", "only", "-E"]
        .into_iter()
        .map(String::from)
        .chain([format!("test(={test})")])
        .collect()
}

/// Builds the test binaries, runs both parts and prints each verdict. True when both hold.
pub fn run(profile: &str) -> io::Result<bool> {
    let root = step::workspace_root()?;
    println!("budget proof: building the test binaries (profile {profile})");
    let built = Command::new(step::cargo())
        .current_dir(&root)
        .args([
            "nextest",
            "run",
            "--workspace",
            "--profile",
            profile,
            "--no-run",
        ])
        .status()?;
    if !built.success() {
        println!("budget proof: FAILED: the test binaries did not build ({built})");
        return Ok(false);
    }

    let parts = [
        (
            "a",
            MAX_DEADLINE,
            KILL_TEST,
            judge_kill as fn(&StepReport) -> Result<String, String>,
        ),
        ("b", PART_B_DEADLINE, DEADLINE_TEST, |r: &StepReport| {
            judge_deadline(r, PART_B_DEADLINE)
        }),
    ];
    let mut held = true;
    for (part, deadline, test, judge) in parts {
        let options = StepOptions {
            deadline,
            profile: profile.to_string(),
            nextest_args: only(test),
        };
        let report = step::run(&options)?;
        print!("{}", step::summary(&report, deadline));
        match judge(&report) {
            Ok(verdict) => println!("budget proof: part ({part}) holds: {verdict}"),
            Err(reason) => {
                held = false;
                println!("budget proof: part ({part}) FAILED: {reason}");
            }
        }
    }
    println!(
        "budget proof: {}",
        if held { "both parts hold" } else { "FAILED" }
    );
    Ok(held)
}
