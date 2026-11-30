//! The test step's deadline: a command running past it is stopped and the step fails.

use std::process::Command;
use std::time::Duration;

use gatter_xtask::step::{
    Ended, MAX_DEADLINE, Phase, StepOptions, cargo_args, commands, parse_deadline,
    run_with_deadline,
};

#[test]
fn the_build_runs_first_with_the_same_flags_and_only_the_run_has_the_deadline() {
    let options = StepOptions {
        deadline: MAX_DEADLINE,
        profile: "ci".to_string(),
        nextest_args: vec!["-E".to_string(), "test(=x)".to_string()],
    };
    let build = cargo_args(&options, Phase::Build);
    let run = cargo_args(&options, Phase::Run);
    let expected_run = [
        "nextest",
        "run",
        "--workspace",
        "--profile",
        "ci",
        "-E",
        "test(=x)",
    ];
    assert_eq!(run, expected_run);
    let mut expected_build = expected_run.to_vec();
    expected_build.push("--no-run");
    assert_eq!(build, expected_build);
}

/// The tests read `cargo metadata --offline`, which needs every package of the lockfile, for
/// every platform. A build fetches only what it compiles for the host, so the step fetches the
/// whole lockfile first: a fresh cargo home (CI) and a warm one (a local run) take the same path.
#[test]
fn the_step_fetches_every_locked_package_before_the_build() {
    let options = StepOptions {
        deadline: MAX_DEADLINE,
        profile: "ci".to_string(),
        nextest_args: vec!["-E".to_string(), "test(=x)".to_string()],
    };
    let commands = commands(&options);
    let phases: Vec<Phase> = commands.iter().map(|(phase, _)| *phase).collect();
    assert_eq!(phases, [Phase::Fetch, Phase::Build, Phase::Run]);
    assert_eq!(commands[0].1, ["fetch", "--locked"]);
    assert_eq!(cargo_args(&options, Phase::Fetch), ["fetch", "--locked"]);
    for (phase, args) in &commands {
        assert_eq!(*args, cargo_args(&options, *phase), "{phase:?}");
    }
}

#[test]
fn a_command_past_the_deadline_is_stopped() {
    let deadline = Duration::from_millis(300);
    let (ended, elapsed) = run_with_deadline(Command::new("sleep").arg("5"), deadline).unwrap();
    assert_eq!(ended, Ended::DeadlineExceeded);
    assert!(elapsed >= deadline, "{elapsed:?}");
    assert!(elapsed < Duration::from_secs(3), "{elapsed:?}");
}

#[test]
fn a_command_within_the_deadline_ends_with_its_own_status() {
    let deadline = Duration::from_secs(10);
    let (ended, _) = run_with_deadline(&mut Command::new("true"), deadline).unwrap();
    assert!(
        matches!(ended, Ended::Exited(s) if s.success()),
        "{ended:?}"
    );
    let (ended, _) = run_with_deadline(&mut Command::new("false"), deadline).unwrap();
    assert!(
        matches!(ended, Ended::Exited(s) if !s.success()),
        "{ended:?}"
    );
}

#[test]
fn the_deadline_is_120_s_and_can_only_be_lowered() {
    assert_eq!(MAX_DEADLINE, Duration::from_secs(120));
    assert_eq!(parse_deadline("2"), Ok(Duration::from_secs(2)));
    assert_eq!(parse_deadline("120"), Ok(MAX_DEADLINE));
    for bad in ["121", "0", "-1", "", "2s", "x"] {
        assert!(parse_deadline(bad).is_err(), "{bad}");
    }
}
