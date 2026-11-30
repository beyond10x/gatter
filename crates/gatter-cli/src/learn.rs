//! `gatter learn` (rule `learn`): per learned node, in the order of rule `nest`, its lowering
//! and its recording written under `--out`, `modelspec train` run on them, the checkpoint lifted
//! into the node and its digest printed.

use std::path::Path as FilePath;
use std::process::Command as Process;

use gatter_core::{Refusal, Untrained, check_document, lift, record};
use gatter_modelspec::{MODELSPEC_VERSION, ModelspecLifter, compile, digest, instance_stem, lower};

use crate::args::Learn;
use crate::commands::{Stop, composite};
use crate::weights::{Files, fetch};

/// Trains every learned node of the composite document `text`, read from `file`; gives one line
/// `<instance> blake3:<hex>` per node.
pub(crate) fn learn_command(text: &str, file: &FilePath, learn: &Learn) -> Result<String, Stop> {
    let document = composite(text)?;
    let circuit = check_document(&document)?;
    let lifter = ModelspecLifter::new(Files::new(file, &[]));
    let circuit = lift(circuit, &lifter, Untrained::Absent)?;
    let name = circuit.name().to_string();
    let nodes: Vec<_> = circuit
        .units()
        .iter()
        .filter_map(|unit| Some((unit.path.as_str().to_owned(), unit.learned()?.clone())))
        .collect();
    let out = &learn.out;
    std::fs::create_dir_all(out).map_err(|error| failed(out, &error))?;
    let mut printed = String::new();
    let mut version_checked = false;
    for (path, node) in nodes {
        let at = |refusal: Refusal| Refusal {
            at: format!("{name}/{path}"),
            ..refusal
        };
        let stem = instance_stem(&path);
        let lowered = out.join(format!("{stem}.mspec"));
        std::fs::write(&lowered, lower(&node)).map_err(|error| failed(&lowered, &error))?;
        let recording = match record(&circuit, &path) {
            Some(recording) => recording?,
            None => return Err(Stop::Failed(format!("no learned instance `{path}`"))),
        };
        let data = out.join(format!("{stem}.data"));
        std::fs::create_dir_all(&data).map_err(|error| failed(&data, &error))?;
        for (file, bytes) in &recording.files {
            let target = data.join(file);
            std::fs::write(&target, bytes).map_err(|error| failed(&target, &error))?;
        }
        let model = compile(&node, &lowered.display().to_string()).map_err(at)?;
        if !version_checked {
            version(&learn.modelspec)?;
            version_checked = true;
        }
        let checkpoint = out.join(format!("{stem}.msckpt"));
        train(learn, &lowered, &data, &checkpoint)?;
        model.lift(fetch(&checkpoint, None)).map_err(at)?;
        let bytes = std::fs::read(&checkpoint).map_err(|error| failed(&checkpoint, &error))?;
        printed.push_str(&format!("{path} blake3:{}\n", digest(&bytes)));
    }
    Ok(printed)
}

fn failed(path: &FilePath, error: &std::io::Error) -> Stop {
    Stop::Failed(format!("cannot write {}: {error}", path.display()))
}

/// Stops unless `modelspec --version` reports the pinned version.
fn version(modelspec: &FilePath) -> Result<(), Stop> {
    let output = Process::new(modelspec)
        .arg("--version")
        .output()
        .map_err(|error| Stop::Failed(format!("cannot run {}: {error}", modelspec.display())))?;
    let reported = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() || reported.trim() != MODELSPEC_VERSION {
        return Err(Stop::Failed(format!(
            "{} reports {:?}, not {MODELSPEC_VERSION:?}, the version gatter is built against",
            modelspec.display(),
            reported.trim()
        )));
    }
    Ok(())
}

/// Runs `modelspec train` on one node; a status other than 0 stops the command with its
/// diagnostic.
fn train(
    learn: &Learn,
    lowered: &FilePath,
    data: &FilePath,
    checkpoint: &FilePath,
) -> Result<(), Stop> {
    let output = Process::new(&learn.modelspec)
        .arg("train")
        .arg(lowered)
        .args(["--backend", learn.backend.as_str()])
        .arg("--data")
        .arg(data)
        .arg("--checkpoint")
        .arg(checkpoint)
        .output()
        .map_err(|error| {
            Stop::Failed(format!("cannot run {}: {error}", learn.modelspec.display()))
        })?;
    if !output.status.success() {
        return Err(Stop::Failed(format!(
            "`modelspec train {}` exited with {}:\n{}{}",
            lowered.display(),
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    Ok(())
}
