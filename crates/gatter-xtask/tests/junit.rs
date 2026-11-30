//! Reading nextest's JUnit report: the ten slowest tests and the tests killed on their time limit.

use gatter_xtask::junit::{Outcome, TestCase, format_slowest, parse, slowest};

const REPORT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<testsuites name="nextest-run" tests="4" failures="2" errors="0" time="61.5">
    <testsuite name="gatter-xtask::main" tests="4" disabled="0" errors="0" failures="2">
        <testcase name="classify::fast" classname="gatter-xtask::main" timestamp="2026-11-30T00:00:00Z" time="0.004">
        </testcase>
        <testcase name="budget_proof::sleeps_65_s" classname="gatter-xtask::main" time="60.012">
            <failure type="test timeout"/>
            <system-out>a &lt;failure type="x"&gt; in the output</system-out>
        </testcase>
        <testcase name="step::a_&lt;b&gt;_&amp;_&quot;c&quot;" classname="gatter-xtask::main" time="1.5"/>
        <testcase name="junit::fails" classname="gatter-xtask::main" time="0.25">
            <failure message="assertion failed" type="test failure with exit code 101">x</failure>
        </testcase>
    </testsuite>
</testsuites>
"#;

#[test]
fn every_test_case_is_read_with_its_time_and_outcome() {
    let cases = parse(REPORT);
    let got: Vec<_> = cases
        .iter()
        .map(|c| (c.binary.as_str(), c.name.as_str(), c.time_ms, c.outcome))
        .collect();
    assert_eq!(
        got,
        [
            ("gatter-xtask::main", "classify::fast", 4, Outcome::Passed),
            (
                "gatter-xtask::main",
                "budget_proof::sleeps_65_s",
                60_012,
                Outcome::TimedOut
            ),
            (
                "gatter-xtask::main",
                "step::a_<b>_&_\"c\"",
                1_500,
                Outcome::Passed
            ),
            ("gatter-xtask::main", "junit::fails", 250, Outcome::Failed),
        ]
    );
}

#[test]
fn the_slowest_tests_come_first_and_are_at_most_n() {
    let cases = parse(REPORT);
    let names: Vec<_> = slowest(&cases, 3).iter().map(|c| c.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "budget_proof::sleeps_65_s",
            "step::a_<b>_&_\"c\"",
            "junit::fails"
        ]
    );
    assert_eq!(slowest(&cases, 10).len(), 4);
}

#[test]
fn the_slowest_list_prints_one_line_per_test() {
    let cases: Vec<TestCase> = (0..12)
        .map(|i| TestCase {
            binary: "b".into(),
            name: format!("t{i}"),
            time_ms: i * 100,
            outcome: Outcome::Passed,
        })
        .collect();
    let text = format_slowest(&cases, 10);
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines.len(), 11, "{text}");
    assert!(lines[0].contains("10 slowest"), "{text}");
    assert!(
        lines[1].contains("1.100 s") && lines[1].ends_with("b t11"),
        "{text}"
    );
    assert!(lines[10].ends_with("b t2"), "{text}");
}

#[test]
fn an_empty_report_has_no_cases() {
    assert!(parse("").is_empty());
    assert!(format_slowest(&[], 10).contains("no test ran"));
}
