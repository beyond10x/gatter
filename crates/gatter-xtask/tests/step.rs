//! The test step's deadline: a command running past it is stopped and the step fails.

use std::process::Command;
use std::time::Duration;

use gatter_xtask::step::{Ended, MAX_DEADLINE, parse_deadline, run_with_deadline};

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
