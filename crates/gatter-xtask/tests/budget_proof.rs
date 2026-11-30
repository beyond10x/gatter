//! The two ignored tests `gatter-xtask budget-proof` runs through the test step, and how it judges
//! their runs.

use std::os::unix::process::ExitStatusExt;
use std::process::ExitStatus;
use std::time::Duration;

use gatter_xtask::budget_proof::{DEADLINE_TEST, KILL_TEST, judge_deadline, judge_kill};
use gatter_xtask::junit::{Outcome, TestCase};
use gatter_xtask::step::{Ended, StepReport};

#[test]
#[ignore = "run by `gatter-xtask budget-proof`: sleeps past the 60 s test limit"]
fn sleeps_65_s() {
    std::thread::sleep(Duration::from_secs(65));
}

#[test]
#[ignore = "run by `gatter-xtask budget-proof`: sleeps past a step deadline of 2 s"]
fn sleeps_3_s() {
    std::thread::sleep(Duration::from_secs(3));
}

#[test]
fn the_proof_names_the_two_ignored_tests() {
    assert_eq!(KILL_TEST, "budget_proof::sleeps_65_s");
    assert_eq!(DEADLINE_TEST, "budget_proof::sleeps_3_s");
}

fn case(name: &str, time_ms: u64, outcome: Outcome) -> TestCase {
    TestCase {
        binary: "gatter-xtask::main".into(),
        name: name.into(),
        time_ms,
        outcome,
    }
}

fn exited(code: i32) -> Ended {
    Ended::Exited(ExitStatus::from_raw(code << 8))
}

fn report(ended: Ended, elapsed_ms: u64, cases: Vec<TestCase>) -> StepReport {
    StepReport {
        ended,
        elapsed: Duration::from_millis(elapsed_ms),
        cases,
    }
}

#[test]
fn part_a_holds_when_the_test_is_killed_at_60_s_and_the_step_fails() {
    let run = report(
        exited(100),
        61_000,
        vec![case(KILL_TEST, 60_010, Outcome::TimedOut)],
    );
    assert!(judge_kill(&run).is_ok());
}

#[test]
fn part_a_fails_when_the_test_was_not_killed_by_its_limit() {
    let cases = [
        (exited(100), case(KILL_TEST, 65_002, Outcome::Failed)),
        (exited(0), case(KILL_TEST, 65_002, Outcome::Passed)),
        (exited(0), case(KILL_TEST, 60_010, Outcome::TimedOut)),
        (exited(100), case(KILL_TEST, 64_000, Outcome::TimedOut)),
        (exited(100), case(KILL_TEST, 59_000, Outcome::TimedOut)),
        (exited(100), case("other", 60_010, Outcome::TimedOut)),
        (
            Ended::DeadlineExceeded,
            case(KILL_TEST, 60_010, Outcome::TimedOut),
        ),
    ];
    for (ended, c) in cases {
        let run = report(ended, 61_000, vec![c]);
        assert!(judge_kill(&run).is_err(), "{run:?}");
    }
}

#[test]
fn part_b_holds_when_the_step_fails_on_its_deadline() {
    let deadline = Duration::from_secs(2);
    assert!(judge_deadline(&report(Ended::DeadlineExceeded, 2_100, vec![]), deadline).is_ok());
}

#[test]
fn part_b_fails_when_the_step_ends_otherwise() {
    let deadline = Duration::from_secs(2);
    let passed = vec![case(DEADLINE_TEST, 3_001, Outcome::Passed)];
    assert!(judge_deadline(&report(exited(0), 3_100, passed), deadline).is_err());
    assert!(judge_deadline(&report(exited(100), 3_100, vec![]), deadline).is_err());
    assert!(judge_deadline(&report(Ended::DeadlineExceeded, 1_900, vec![]), deadline).is_err());
}
