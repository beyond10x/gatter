//! The command line itself: usage errors, help and a file that cannot be read each have their
//! own exit code, apart from a refusal and a failing scenario.

use crate::support::{IO_ERROR, REFUSED, SCENARIO_FAILED, USAGE, gatter, gatter_on};

#[test]
fn the_exit_codes_are_distinct() {
    let mut codes = [REFUSED, USAGE, SCENARIO_FAILED, IO_ERROR, 0];
    codes.sort_unstable();
    assert!(codes.windows(2).all(|pair| pair[0] != pair[1]));
}

/// Every `--<option>=<value>` takes its value by removing the prefix once: a value that repeats
/// the option is no value of it (`--threads=--threads=2`, `--seed=--seed=5`).
#[test]
fn an_option_value_that_repeats_the_option_is_a_usage_error() {
    let lines: [&[&str]; 3] = [
        &["--threads=--threads=2"],
        &["--genetic", "--threads=--threads=2"],
        &["--genetic", "--seed=--seed=5"],
    ];
    for extra in lines {
        let run = gatter_on("search", "examples/kpi.yaml", extra);
        assert_eq!(
            (run.code, run.stdout.as_str()),
            (USAGE, ""),
            "{extra:?}: {}",
            run.stderr
        );
    }
    let run = gatter_on("search", "examples/kpi.yaml", &["--threads=2"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
}

#[test]
fn a_command_line_gatter_does_not_understand_is_a_usage_error() {
    let lines: [&[&str]; 14] = [
        &[],
        &["frobnicate", "x.yaml"],
        &["check"],
        &["check", "a.yaml", "b.yaml"],
        &["check", "a.yaml", "--threads", "2"],
        &["explore", "--bound", "3", "a.yaml"],
        &["run", "-x", "a.yaml"],
        &["learn", "a.yaml"],
        &["learn", "a.yaml", "--modelspec", "m"],
        &["learn", "a.yaml", "--out", "d"],
        &[
            "learn",
            "a.yaml",
            "--modelspec",
            "m",
            "--out",
            "d",
            "--backend",
            "gpu",
        ],
        &["check", "a.yaml", "--weights", "brain=b.msckpt"],
        &["run", "a.yaml", "--weights", "brain"],
        &[
            "run",
            "a.yaml",
            "--weights",
            "brain=b",
            "--weights",
            "brain=c",
        ],
    ];
    for line in lines {
        let run = gatter(line);
        assert_eq!(
            (run.code, run.stdout.as_str()),
            (USAGE, ""),
            "{line:?}: {}",
            run.stderr
        );
        assert!(
            run.stderr.contains("usage: gatter"),
            "{line:?}: {}",
            run.stderr
        );
    }
}

#[test]
fn help_prints_the_usage_and_the_exit_codes() {
    for flag in ["--help", "-h", "help"] {
        let run = gatter([flag]);
        assert_eq!((run.code, run.stderr.as_str()), (0, ""), "{flag}");
        for word in [
            "usage: gatter",
            "check",
            "run",
            "explore",
            "search",
            "--threads",
            "kpi",
            "--genetic",
            "--seed",
            "learn",
            "--modelspec",
            "--out",
            "--backend",
            "--weights",
        ] {
            assert!(
                run.stdout.contains(word),
                "{flag}: no {word}: {}",
                run.stdout
            );
        }
        for code in [REFUSED, USAGE, SCENARIO_FAILED, IO_ERROR] {
            assert!(
                run.stdout.contains(&format!("\n  {code}  ")),
                "{flag}: exit code {code} is not documented: {}",
                run.stdout
            );
        }
    }
}

#[test]
fn a_file_that_cannot_be_read_is_an_io_error() {
    let run = gatter_on("check", "examples/no-such-file.yaml", &[]);
    assert_eq!(
        (run.code, run.stdout.as_str()),
        (IO_ERROR, ""),
        "{}",
        run.stderr
    );
    assert!(run.stderr.contains("no-such-file.yaml"), "{}", run.stderr);
}
