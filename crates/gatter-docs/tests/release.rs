//! The download data read from the release workflow: the targets of its matrix, the archive name
//! of its upload step and its checksum file.

use gatter_docs::release::{RELEASE_WORKFLOW, release_from};
use serde_json::Value;

use crate::support::repository;

fn workflow() -> String {
    std::fs::read_to_string(repository().join(RELEASE_WORKFLOW))
        .unwrap_or_else(|error| panic!("{RELEASE_WORKFLOW}: {error}"))
}

fn data(text: &str) -> Value {
    let data = release_from(text).unwrap_or_else(|error| panic!("{error}"));
    serde_json::to_value(&data).unwrap_or_else(|error| panic!("{error}"))
}

fn targets(data: &Value) -> Vec<String> {
    data["targets"]
        .as_array()
        .map(|targets| {
            targets
                .iter()
                .filter_map(|target| target["target"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn the_workflow_gives_targets_archive_and_sums() {
    let data = data(&workflow());
    assert_eq!(
        targets(&data),
        [
            "x86_64-unknown-linux-gnu",
            "aarch64-unknown-linux-gnu",
            "x86_64-unknown-linux-musl"
        ]
    );
    assert_eq!(data["archive"], "gatter-<version>-<target>.tar.gz");
    assert_eq!(data["sums"], "SHA256SUMS");
    assert_eq!(data["targets"][2]["libc"], "musl");
    assert_eq!(data["targets"][1]["cpu"], "aarch64");
}

#[test]
fn a_changed_target_changes_the_data() {
    let text = workflow().replacen(
        "- target: aarch64-unknown-linux-gnu",
        "- target: aarch64-unknown-linux-musl",
        1,
    );
    assert_eq!(
        targets(&data(&text)),
        [
            "x86_64-unknown-linux-gnu",
            "aarch64-unknown-linux-musl",
            "x86_64-unknown-linux-musl"
        ]
    );
}

#[test]
fn a_target_that_is_no_linux_triple_is_refused() {
    let text = workflow().replacen(
        "- target: x86_64-unknown-linux-musl",
        "- target: x86_64-apple-darwin",
        1,
    );
    let error = release_from(&text).err().unwrap_or_default();
    assert!(error.contains("x86_64-apple-darwin"), "{error}");
}

#[test]
fn a_workflow_without_sums_is_refused() {
    let text = workflow().replace("SHA256SUMS", "CHECKSUMS");
    let error = release_from(&text).err().unwrap_or_default();
    assert!(error.contains("SHA256SUMS"), "{error}");
}
