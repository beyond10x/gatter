//! Every `gatter/1` file of `spec/` has its own test in `spec_atoms`, `spec_example`,
//! `spec_meta` or `spec_refusals`. The ESS part (`domains/`, `system.yaml`, `ess-inputs.yaml`)
//! is checked by `task spec`.

use std::path::Path;

use crate::support::spec_dir;

/// The files those modules test, one test each.
const TESTED: &[&str] = &[
    "atoms/and.yaml",
    "atoms/compare.yaml",
    "atoms/counter.yaml",
    "atoms/fsm.yaml",
    "atoms/map.yaml",
    "atoms/merge.yaml",
    "atoms/mux.yaml",
    "atoms/not.yaml",
    "atoms/or.yaml",
    "atoms/pack.yaml",
    "atoms/register.yaml",
    "atoms/timer.yaml",
    "atoms/unpack.yaml",
    "atoms/xor.yaml",
    "examples/confirm.yaml",
    "examples/flatten-at-limit.yaml",
    "examples/kind-point-entry.yaml",
    "examples/kind-point-params.yaml",
    "examples/nested.yaml",
    "meta/constants.yaml",
    "meta/documents.yaml",
    "meta/refusals.yaml",
    "meta/semantics.yaml",
    "meta/types.yaml",
    "refusals/bits-width.yaml",
    "refusals/circuit-too-large-by-one.yaml",
    "refusals/circuit-too-large.yaml",
    "refusals/combinational-loop.yaml",
    "refusals/entry-empty-scenarios.yaml",
    "refusals/entry-two-faults.yaml",
    "refusals/explore-too-large.yaml",
    "refusals/fan-in.yaml",
    "refusals/int-range.yaml",
    "refusals/kind-point-params.yaml",
    "refusals/list-length.yaml",
    "refusals/nested-fault.yaml",
    "refusals/nested-loop.yaml",
    "refusals/non-finite.yaml",
    "refusals/option-into-plain.yaml",
    "refusals/record-field.yaml",
    "refusals/search-circuit-too-large.yaml",
    "refusals/search-too-large.yaml",
    "refusals/type-mismatch.yaml",
    "refusals/unknown-kind.yaml",
    "refusals/unknown-port.yaml",
    "refusals/unreached-entry.yaml",
];

const ESS_FILES: &[&str] = &["system.yaml", "ess-inputs.yaml"];
const ESS_DIRS: &[&str] = &["domains"];

fn yaml_files(root: &Path, dir: &Path, found: &mut Vec<String>) {
    let entries =
        std::fs::read_dir(dir).unwrap_or_else(|error| panic!("{}: {error}", dir.display()));
    for entry in entries {
        let path = entry.expect("a directory entry").path();
        let relative = path
            .strip_prefix(root)
            .expect("a path under spec/")
            .to_string_lossy()
            .replace('\\', "/");
        if path.is_dir() {
            if !ESS_DIRS.contains(&relative.as_str()) {
                yaml_files(root, &path, found);
            }
        } else if relative.ends_with(".yaml") && !ESS_FILES.contains(&relative.as_str()) {
            found.push(relative);
        }
    }
}

#[test]
fn every_gatter_file_of_spec_has_a_test() {
    let root = spec_dir();
    let mut found = Vec::new();
    yaml_files(&root, &root, &mut found);
    found.sort();
    assert_eq!(
        found, TESTED,
        "add a test for each new file of spec/ and list it here"
    );
}
