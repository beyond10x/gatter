//! A learned node through the command line (rules `lifting`, `evaluation`, `learn`): `run` and
//! `explore` over `spec/examples/learned.yaml` read the committed checkpoint beside it;
//! `--weights` replaces it for one instance; `learn` writes the lowering and the recording,
//! runs a modelspec and prints the digest. No test runs the real `modelspec train`: the slow
//! lane does that; here a POSIX sh stand-in reports the pinned version and copies a checkpoint.

use std::path::{Path, PathBuf};

use gatter_core::{Command, ExpectedRefusal, ExploreExpect, RefusalWord};

use crate::support::{
    IO_ERROR, Passed, REFUSED, Refused, USAGE, gatter, gatter_on, spec_composite, spec_path,
};

const LEARNED: &str = "examples/learned.yaml";
const COMMITTED: &str = "176ea0d1f9b63dc29679749059fa39037eb683992e8943feddedae30e6b159f6";
const OTHER_SHAPE: &str = "3931cca22009467a342cd3b5626f01103b0e9559e96076306ec32d99600d4170";

#[test]
fn run_passes_the_learned_example_over_its_committed_checkpoint() {
    let printed: Passed = gatter_on("run", LEARNED, &[]).parsed("gatter run learned");
    assert_eq!(printed.scenarios, ["follows-the-level"]);
}

#[test]
fn explore_prints_the_exploration_the_learned_example_states() {
    let expected = spec_composite(LEARNED)
        .explore
        .and_then(|section| section.expect)
        .expect("learned.yaml states what explore gives");
    let printed: ExploreExpect =
        gatter_on("explore", LEARNED, &[]).parsed("gatter explore learned");
    assert_eq!(printed, expected);
}

#[test]
fn weights_replaces_the_checkpoint_of_one_instance() {
    let same = spec_path(&format!("examples/{COMMITTED}.msckpt"));
    let given = format!("brain={}", same.display());
    let printed: Passed =
        gatter_on("run", LEARNED, &["--weights", &given]).parsed("gatter run --weights");
    assert_eq!(printed.scenarios, ["follows-the-level"]);
    let other = spec_path(&format!("refusals/{OTHER_SHAPE}.msckpt"));
    let given = format!("brain={}", other.display());
    let printed: Refused = gatter_on("run", LEARNED, &["--weights", &given])
        .failed(REFUSED, "gatter run --weights with another shape");
    assert_eq!(
        printed.refused,
        ExpectedRefusal {
            command: Command::Run,
            word: RefusalWord::CheckpointMismatch,
            at: "policy/brain".to_owned(),
        }
    );
    assert!(printed.detail.starts_with("shape: "), "{}", printed.detail);
}

#[test]
fn a_missing_weights_file_is_a_checkpoint_mismatch_of_detail_file() {
    let printed: Refused = gatter_on("explore", LEARNED, &["--weights", "brain=no-such.msckpt"])
        .failed(REFUSED, "gatter explore with a missing file");
    assert_eq!(
        (printed.refused.word, printed.refused.at.as_str()),
        (RefusalWord::CheckpointMismatch, "policy/brain")
    );
    assert!(printed.detail.starts_with("file: "), "{}", printed.detail);
}

/// A directory of this test run holding `name`, emptied first.
fn scratch_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    dir
}

/// A stand-in for `modelspec`: `--version` prints `version`; `train` copies `checkpoint` to the
/// path after `--checkpoint` and records its arguments beside itself.
fn stand_in(dir: &Path, version: &str, checkpoint: &Path) -> PathBuf {
    let script = dir.join("modelspec");
    let text = format!(
        "#!/bin/sh\n\
         if [ \"$1\" = --version ]; then echo '{version}'; exit 0; fi\n\
         echo \"$@\" > '{args}'\n\
         while [ $# -gt 0 ]; do\n\
         if [ \"$1\" = --checkpoint ]; then cp '{checkpoint}' \"$2\"; exit 0; fi\n\
         shift\n\
         done\n\
         exit 9\n",
        args = dir.join("args").display(),
        checkpoint = checkpoint.display(),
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

#[test]
fn learn_writes_the_lowering_and_the_recording_and_prints_the_digest() {
    let dir = scratch_dir("learn-ok");
    let out = dir.join("out");
    let committed = spec_path(&format!("examples/{COMMITTED}.msckpt"));
    let modelspec = stand_in(&dir, "modelspec 0.28.0", &committed);
    let run = gatter_on(
        "learn",
        LEARNED,
        &[
            "--modelspec",
            &modelspec.display().to_string(),
            "--out",
            &out.display().to_string(),
        ],
    );
    assert_eq!((run.code, run.stderr.as_str()), (0, ""), "gatter learn");
    assert_eq!(run.stdout, format!("brain blake3:{COMMITTED}\n"));
    let lowered = std::fs::read_to_string(out.join("brain.mspec")).expect("the lowering");
    let expected = std::fs::read_to_string(spec_path("examples/learned.brain.mspec"))
        .expect("the committed lowering");
    assert_eq!(lowered, expected);
    // Six ticks have `level` and `truth` present: six samples of three f32 each.
    for file in ["x.f32", "y_true.f32"] {
        let bytes = std::fs::read(out.join("brain.data").join(file)).expect("a data file");
        assert_eq!(bytes.len(), 6 * 3 * 4, "{file}");
    }
    let args = std::fs::read_to_string(dir.join("args")).expect("the stand-in ran train");
    let data = out.join("brain.data");
    assert_eq!(
        args.trim_end(),
        format!(
            "train {} --backend cpu --data {} --checkpoint {}",
            out.join("brain.mspec").display(),
            data.display(),
            out.join("brain.msckpt").display()
        )
    );
}

#[test]
fn learn_stops_before_it_trains_on_another_modelspec_version() {
    let dir = scratch_dir("learn-version");
    let committed = spec_path(&format!("examples/{COMMITTED}.msckpt"));
    let modelspec = stand_in(&dir, "modelspec 0.27.0", &committed);
    let run = gatter([
        "learn".as_ref(),
        spec_path(LEARNED).as_os_str(),
        "--modelspec".as_ref(),
        modelspec.as_os_str(),
        "--out".as_ref(),
        dir.join("out").as_os_str(),
    ]);
    assert_eq!(run.code, IO_ERROR, "{}", run.stderr);
    assert!(run.stderr.contains("0.28.0"), "{}", run.stderr);
    assert!(!dir.join("args").exists(), "train ran");
}

/// Rule `lifting`, step 3: `--weights` naming no instance of the document, an instance that is
/// not a learned node, or a path from the composite's name, is a usage error naming it, in
/// every command that takes the option; so is an instance given twice.
#[test]
fn weights_naming_no_learned_instance_is_a_usage_error_naming_it() {
    let committed = spec_path(&format!("examples/{COMMITTED}.msckpt"));
    for command in ["run", "explore", "search", "kpi"] {
        for instance in ["brian", "dec", "policy/brain", "brain/x"] {
            let given = format!("{instance}={}", committed.display());
            let run = gatter_on(command, LEARNED, &["--weights", &given]);
            assert_eq!(
                (run.code, run.stdout.as_str()),
                (USAGE, ""),
                "{command} --weights {instance}=...: {}",
                run.stderr
            );
            assert!(
                run.stderr.contains(&format!("`{instance}`")),
                "{command} {instance}: {}",
                run.stderr
            );
        }
    }
    let given = format!("brain={}", committed.display());
    let run = gatter_on("run", LEARNED, &["--weights", &given, "--weights", &given]);
    assert_eq!(run.code, USAGE, "{}", run.stderr);
    assert!(run.stderr.contains("brain"), "{}", run.stderr);
}

/// A learned lookup in the committed table of three rows by the index of a level of four;
/// its scenario reaches the fourth level, an id outside the table, at tick 1.
fn lookup() -> String {
    format!(
        "format: gatter/1
composite:
  name: net
  summary: A learned lookup of four levels in a table of three rows.
  inputs:
    - {{name: level, type: {{enum: [low, mid, high, over]}}}}
    - {{name: truth, type: {{enum: [wait, probe, act]}}}}
  outputs:
    - {{name: action, type: {{enum: [wait, probe, act]}}}}
  instances:
    - name: enc_level
      kind: encode
      params: {{from: {{enum: [low, mid, high, over]}}, to: {{tensor: [i32, [1]]}}}}
    - name: enc_truth
      kind: encode
      params: {{from: {{enum: [wait, probe, act]}}, to: {{tensor: [f32, [1, 3]]}}}}
    - name: brain
      kind: learned
      params:
        inputs:
          - {{name: ids, type: {{tensor: [i32, [1]]}}}}
        outputs:
          - {{name: y, type: {{tensor: [f32, [1, 3]]}}}}
        model: |
          param w: Tensor<f32, [3, 3]> = xavier_uniform();

          fn forward(ids: Tensor<i32, [1]>) -> Tensor<f32, [1, 3]> {{
              return embedding(w, ids);
          }}
        weights: blake3:{COMMITTED}
        train:
          features: [ids]
          target: enc_truth.z
          loss: mse
          optimizer: {{sgd: {{lr: 0.5}}}}
          steps: 200
          seed: 7
    - name: dec
      kind: decode
      params: {{from: {{tensor: [f32, [1, 3]]}}, to: {{enum: [wait, probe, act]}}}}
  connections:
    - {{from: level, to: enc_level.a}}
    - {{from: truth, to: enc_truth.a}}
    - {{from: enc_level.z, to: brain.ids}}
    - {{from: brain.y, to: dec.a}}
    - {{from: dec.z, to: action}}
  scenarios:
    - name: climbs
      ticks:
        - {{in: {{level: low, truth: wait}}, out: {{action: wait}}}}
        - {{in: {{level: over, truth: act}}, out: {{action: absent}}}}
explore:
  bound: 1
"
    )
}

/// Rule `evaluation`: an id modelspec's interpreter refuses stops `run` and `explore` with exit
/// 4, nothing on stdout, no refusal word, and a message naming the node, where the run was and
/// modelspec's message; the scenario that states `absent` there does not pass.
#[test]
fn an_interpreter_fault_is_exit_4_naming_the_node_the_tick_and_modelspec() {
    let dir = scratch_dir("interpreter-fault");
    let document = dir.join("net.yaml");
    std::fs::write(&document, lookup()).expect("written");
    let given = format!(
        "brain={}",
        spec_path(&format!("examples/{COMMITTED}.msckpt")).display()
    );
    for (command, when) in [
        ("run", "scenario `climbs`, tick 1"),
        ("explore", "level 0, inputs level: over, truth: wait"),
    ] {
        let run = gatter([
            command.as_ref(),
            document.as_os_str(),
            "--weights".as_ref(),
            given.as_ref(),
        ]);
        assert_eq!(
            (run.code, run.stdout.as_str()),
            (IO_ERROR, ""),
            "{command}: {}",
            run.stderr
        );
        for part in ["net/brain", when, "id 3", "3 rows"] {
            assert!(
                run.stderr.contains(part),
                "{command}: no {part}: {}",
                run.stderr
            );
        }
        assert!(!run.stderr.contains("refused"), "{}", run.stderr);
    }
}
