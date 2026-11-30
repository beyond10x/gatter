//! Adversary cases for a learned node through the command line: `--weights` and `learn`, read
//! against rules `lifting` and `learn` of `spec/meta/semantics.yaml`.

use std::path::{Path, PathBuf};

use gatter_core::RefusalWord;

use crate::support::{IO_ERROR, Passed, REFUSED, Refused, gatter, gatter_on, spec_path, spec_text};

const LEARNED: &str = "examples/learned.yaml";
const COMMITTED: &str = "176ea0d1f9b63dc29679749059fa39037eb683992e8943feddedae30e6b159f6";
const OTHER_SHAPE: &str = "3931cca22009467a342cd3b5626f01103b0e9559e96076306ec32d99600d4170";

/// A directory of this test run holding `name`, emptied first.
fn scratch_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    dir
}

fn committed() -> PathBuf {
    spec_path(&format!("examples/{COMMITTED}.msckpt"))
}

/// A stand-in for `modelspec` written as POSIX sh: `--version` prints `version`; `train`
/// runs `train`, a line of sh, and records that it ran.
fn stand_in(dir: &Path, version: &str, train: &str) -> PathBuf {
    let script = dir.join("modelspec");
    let text = format!(
        "#!/bin/sh\n\
         if [ \"$1\" = --version ]; then echo '{version}'; exit 0; fi\n\
         touch '{ran}'\n\
         {train}\n",
        ran = dir.join("ran").display(),
    );
    std::fs::write(&script, text).expect("the stand-in is written");
    let made = std::process::Command::new("chmod")
        .arg("+x")
        .arg(&script)
        .status()
        .expect("chmod runs");
    assert!(made.success());
    script
}

fn learn(dir: &Path, modelspec: &Path) -> crate::support::Run {
    gatter([
        "learn".as_ref(),
        spec_path(LEARNED).as_os_str(),
        "--modelspec".as_ref(),
        modelspec.as_os_str(),
        "--out".as_ref(),
        dir.join("out").as_os_str(),
    ])
}

/// Rule `lifting`, step 3: `--weights <instance>=<file>` gives a file "whose digest then
/// replaces `weights` in that run". A node declared with `weights: none` then has weights, so
/// step 1 (`UntrainedNode`) does not apply: `run` evaluates it with the file. This is how an
/// author tries a checkpoint `gatter learn` just made before writing its digest into the
/// document.
#[test]
fn weights_gives_an_untrained_node_the_checkpoint_of_that_run() {
    let dir = scratch_dir("adversary-untrained-weights");
    let text = spec_text("refusals/learned-untrained.yaml").replace(
        "out: {y: [[1.0, 0.0, 0.0]]}",
        "out: {y: [[0.75, 0.25, -0.5]]}",
    );
    let document = dir.join("net.yaml");
    std::fs::write(&document, text).expect("written");
    let given = format!("brain={}", committed().display());
    let run = gatter([
        "run".as_ref(),
        document.as_os_str(),
        "--weights".as_ref(),
        given.as_ref(),
    ]);
    let printed: Passed = run.parsed("gatter run --weights over `weights: none`");
    assert_eq!(printed.scenarios, ["one-tick"]);
}

/// `--weights` naming an instance the document does not have, or one that is no learned node,
/// replaces nothing; a run that then passes over the committed checkpoint reports a checkpoint
/// it never read. `task slow` relies on `--weights brain=<file>` to hold the trained
/// checkpoint to the scenario, so a misspelt instance makes it pass on the hand weights.
#[test]
fn weights_naming_no_learned_instance_is_not_ignored() {
    let other = spec_path(&format!("refusals/{OTHER_SHAPE}.msckpt"));
    for instance in ["brian", "dec", "policy/brain"] {
        let given = format!("{instance}={}", other.display());
        let run = gatter_on("run", LEARNED, &["--weights", &given]);
        assert_ne!(
            run.code, 0,
            "--weights {instance}=... was ignored: {}",
            run.stdout
        );
    }
}

/// Rule `learn`: `<path>` must report `modelspec 0.28.0`, else the command stops before it
/// trains, and a path that is no program stops it the same way; neither is a refusal.
#[test]
fn learn_with_no_modelspec_or_another_program_stops_before_training() {
    let dir = scratch_dir("adversary-learn-program");
    let run = learn(&dir, &dir.join("no-such-modelspec"));
    assert_eq!(run.code, IO_ERROR, "{}", run.stderr);
    assert!(!run.stderr.contains("refused"), "{}", run.stderr);
    for version in ["", "modelspec 0.28.0-rc.1", "modelspec 0.28.00"] {
        let modelspec = stand_in(&dir, version, "exit 0");
        let run = learn(&dir, &modelspec);
        assert_eq!(run.code, IO_ERROR, "{version:?}: {}", run.stderr);
        assert!(!dir.join("ran").exists(), "{version:?}: train ran");
    }
}

/// Rule `learn`: a `modelspec train` that exits with another status than 0 stops the command
/// with a non-zero exit, its diagnostic on standard error, and no refusal word.
#[test]
fn a_failed_training_is_a_non_zero_exit_with_its_diagnostic_and_no_word() {
    let dir = scratch_dir("adversary-learn-fails");
    let modelspec = stand_in(
        &dir,
        "modelspec 0.28.0",
        "echo 'E-DATA-007: an element is not finite' >&2\nexit 9",
    );
    let run = learn(&dir, &modelspec);
    assert_eq!(
        (run.code, run.stdout.as_str()),
        (IO_ERROR, ""),
        "{}",
        run.stderr
    );
    assert!(run.stderr.contains("E-DATA-007"), "{}", run.stderr);
    assert!(!run.stderr.contains("refused"), "{}", run.stderr);
    assert!(dir.join("ran").exists(), "train did not run");
}

/// Rule `learn`, step 4: the checkpoint the training made is lifted (rule `lifting`, step 3); a
/// training that exits 0 and writes none is `CheckpointMismatch` with the detail `file`.
#[test]
fn a_training_that_writes_no_checkpoint_is_a_mismatch_of_detail_file() {
    let dir = scratch_dir("adversary-learn-nothing");
    let modelspec = stand_in(&dir, "modelspec 0.28.0", "exit 0");
    let printed: Refused = learn(&dir, &modelspec).failed(REFUSED, "learn without a checkpoint");
    assert_eq!(
        (printed.refused.word, printed.refused.at.as_str()),
        (RefusalWord::CheckpointMismatch, "policy/brain")
    );
    assert!(printed.detail.starts_with("file: "), "{}", printed.detail);
}

/// A document `learn` cannot read is exit 4, before any modelspec runs.
#[test]
fn learn_on_a_missing_document_is_an_io_error() {
    let dir = scratch_dir("adversary-learn-missing");
    let modelspec = stand_in(&dir, "modelspec 0.28.0", "exit 0");
    let run = gatter([
        "learn".as_ref(),
        dir.join("no-such.yaml").as_os_str(),
        "--modelspec".as_ref(),
        modelspec.as_os_str(),
        "--out".as_ref(),
        dir.join("out").as_os_str(),
    ]);
    assert_eq!(
        (run.code, run.stdout.as_str()),
        (IO_ERROR, ""),
        "{}",
        run.stderr
    );
    assert!(!dir.join("ran").exists(), "train ran");
}
