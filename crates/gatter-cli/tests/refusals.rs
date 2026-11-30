//! Every document of `spec/refusals/` makes the command it names exit non-zero with the word
//! and instance path it names; and what each command refuses besides.

use gatter_core::{Command, ExpectedRefusal, RefusalWord};

use crate::support::{
    Failed, REFUSED, Refused, SCENARIO_FAILED, gatter, gatter_on, scratch_file, spec_composite,
    spec_files, spec_refusal, spec_text,
};

fn command_word(command: Command) -> &'static str {
    match command {
        Command::Check => "check",
        Command::Run => "run",
        Command::Explore => "explore",
        Command::Search => "search",
        Command::Kpi => "kpi",
        Command::Learn => "learn",
    }
}

/// What a command needs besides its file: `learn` a modelspec and a directory; the documents of
/// `spec/refusals/` are refused before modelspec runs, so none is there.
fn command_args(command: Command) -> Vec<String> {
    match command {
        Command::Learn => {
            let out = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("learn-refusals");
            vec![
                "--modelspec".to_owned(),
                "no-modelspec-here".to_owned(),
                "--out".to_owned(),
                out.display().to_string(),
            ]
        }
        _ => Vec::new(),
    }
}

#[test]
fn every_refusal_document_is_refused_by_its_command() {
    let files = spec_files("refusals");
    assert_eq!(files.len(), 69, "{files:?}");
    for file in &files {
        let expected = spec_refusal(file);
        let command = command_word(expected.command);
        let args = command_args(expected.command);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let printed: Refused =
            gatter_on(command, file, &args).failed(REFUSED, &format!("gatter {command} {file}"));
        assert_eq!(printed.refused, expected, "spec/{file}");
        assert!(!printed.detail.is_empty(), "spec/{file}: no detail");
    }
}

#[test]
fn every_command_gives_the_refusal_of_check_with_its_own_name() {
    let file = "refusals/combinational-loop.yaml";
    for command in [
        Command::Check,
        Command::Run,
        Command::Explore,
        Command::Search,
    ] {
        let mut text = spec_text(file);
        text.push_str(
            "explore:\n  bound: 2\nsearch:\n  mode: exhaustive\n  require: []\n  points: []\n",
        );
        let path = scratch_file(&format!("loop-{}.yaml", command_word(command)), &text);
        let name = command_word(command);
        let printed: Refused = gatter([name.as_ref(), path.as_os_str()])
            .failed(REFUSED, &format!("gatter {name} on a loop"));
        assert_eq!(
            printed.refused,
            ExpectedRefusal {
                command,
                word: RefusalWord::CombinationalLoop,
                at: "loop/g1.b".to_owned(),
            }
        );
    }
}

#[test]
fn a_document_of_another_format_is_refused_by_every_command() {
    let path = scratch_file("other-format.yaml", "format: gatter/2\ncomposite: {}\n");
    for command in [
        Command::Check,
        Command::Run,
        Command::Explore,
        Command::Search,
    ] {
        let name = command_word(command);
        let printed: Refused =
            gatter([name.as_ref(), path.as_os_str()]).failed(REFUSED, &format!("gatter {name}"));
        assert_eq!(
            printed.refused,
            ExpectedRefusal {
                command,
                word: RefusalWord::UnsupportedFormat,
                at: "format".to_owned(),
            }
        );
    }
}

#[test]
fn explore_and_search_refuse_a_document_without_their_section() {
    for (command, section) in [(Command::Explore, "explore"), (Command::Search, "search")] {
        let name = command_word(command);
        let printed: Refused = gatter_on(name, "refusals/fan-in.yaml", &[])
            .failed(REFUSED, &format!("gatter {name} without `{section}`"));
        assert_eq!(
            printed.refused,
            ExpectedRefusal {
                command,
                word: RefusalWord::MalformedDocument,
                at: section.to_owned(),
            }
        );
    }
}

#[test]
fn check_explore_and_search_refuse_a_kind_declaration() {
    for command in [Command::Check, Command::Explore, Command::Search] {
        let name = command_word(command);
        let printed: Refused = gatter_on(name, "atoms/and.yaml", &[])
            .failed(REFUSED, &format!("gatter {name} on a kind"));
        assert_eq!(
            printed.refused,
            ExpectedRefusal {
                command,
                word: RefusalWord::MalformedDocument,
                at: "composite".to_owned(),
            }
        );
    }
}

/// `confirm.yaml` with `both` an `or`: the search table of the file states the failure.
#[test]
fn run_names_the_first_failing_tick_and_port() {
    let base = "    - name: both\n      kind: and\n";
    let text = spec_text("examples/confirm.yaml");
    assert_eq!(text.matches(base).count(), 1);
    let path = scratch_file(
        "confirm-or.yaml",
        &text.replace(base, "    - name: both\n      kind: or\n"),
    );
    let expected = spec_composite("examples/confirm.yaml")
        .search
        .and_then(|search| search.expect)
        .and_then(|table| {
            table.rows.into_iter().find(|row| {
                row.delta.len() == 1 && row.delta.first().is_some_and(|edit| edit.value == "or")
            })
        })
        .and_then(|row| row.scenario)
        .expect("the search table states the failure of `both` as an `or`");
    let printed: Failed =
        gatter(["run".as_ref(), path.as_os_str()]).failed(SCENARIO_FAILED, "gatter run");
    assert_eq!(printed.failed, expected);
}
