//! Every `gatter/1` file of `spec/` has its own test in `spec_atoms`, `spec_example`,
//! `spec_meta` or `spec_refusals`. The ESS part (`domains/`, `system.yaml`, `ess-inputs.yaml`)
//! is checked by `task spec`.

use std::path::Path;

use crate::support::spec_dir;

/// The files those modules test, one test each.
const TESTED: &[&str] = &[
    "atoms/action.yaml",
    "atoms/and.yaml",
    "atoms/compare.yaml",
    "atoms/condition.yaml",
    "atoms/counter.yaml",
    "atoms/decode.yaml",
    "atoms/decorator.yaml",
    "atoms/encode.yaml",
    "atoms/fallback.yaml",
    "atoms/fsm.yaml",
    "atoms/harness_node.yaml",
    "atoms/learned.yaml",
    "atoms/llm_node.yaml",
    "atoms/map.yaml",
    "atoms/merge.yaml",
    "atoms/mux.yaml",
    "atoms/not.yaml",
    "atoms/or.yaml",
    "atoms/pack.yaml",
    "atoms/parallel.yaml",
    "atoms/register.yaml",
    "atoms/sequence.yaml",
    "atoms/timer.yaml",
    "atoms/unpack.yaml",
    "atoms/xor.yaml",
    "examples/behaviour-tree.yaml",
    "examples/confirm.yaml",
    "examples/flatten-at-limit.yaml",
    "examples/kind-point-entry.yaml",
    "examples/kind-point-params.yaml",
    "examples/kpi.yaml",
    "examples/learned.yaml",
    "examples/llm-route.yaml",
    "examples/nested.yaml",
    "meta/constants.yaml",
    "meta/documents.yaml",
    "meta/refusals.yaml",
    "meta/semantics.yaml",
    "meta/types.yaml",
    "refusals/bits-width.yaml",
    "refusals/child-named-status.yaml",
    "refusals/circuit-too-large-by-one.yaml",
    "refusals/circuit-too-large.yaml",
    "refusals/combinational-loop.yaml",
    "refusals/decorator-unknown-mode.yaml",
    "refusals/entry-empty-scenarios.yaml",
    "refusals/entry-two-faults.yaml",
    "refusals/explore-oracles-too-large.yaml",
    "refusals/explore-too-large.yaml",
    "refusals/fan-in.yaml",
    "refusals/genetic-too-large.yaml",
    "refusals/int-range.yaml",
    "refusals/invert-with-n.yaml",
    "refusals/kind-point-oracles.yaml",
    "refusals/kind-point-params.yaml",
    "refusals/kind-point-state.yaml",
    "refusals/kpi-better-missing.yaml",
    "refusals/kpi-bounds-reversed.yaml",
    "refusals/kpi-declared-twice.yaml",
    "refusals/kpi-entry-no-structure.yaml",
    "refusals/kpi-figure-missing.yaml",
    "refusals/kpi-instance-twice.yaml",
    "refusals/kpi-measure-unknown-port.yaml",
    "refusals/kpi-mux-past-limit.yaml",
    "refusals/kpi-no-structure.yaml",
    "refusals/kpi-none-declared.yaml",
    "refusals/kpi-on-entry.yaml",
    "refusals/kpi-search-value-figure.yaml",
    "refusals/kpi-share-no-ticks.yaml",
    "refusals/kpi-structure-no-kpis.yaml",
    "refusals/kpi-tolerance-missing.yaml",
    "refusals/kpi-unit-mismatch.yaml",
    "refusals/kpi-unknown-instance.yaml",
    "refusals/learned-checkpoint-mismatch.yaml",
    "refusals/learned-explore-tensor-input.yaml",
    "refusals/learned-model-refused.yaml",
    "refusals/learned-model-tab.yaml",
    "refusals/learned-no-training-data.yaml",
    "refusals/learned-port-not-tensor.yaml",
    "refusals/learned-target-path.yaml",
    "refusals/learned-target-type.yaml",
    "refusals/learned-untrained.yaml",
    "refusals/list-length.yaml",
    "refusals/llm-node-subscription.yaml",
    "refusals/nested-fault.yaml",
    "refusals/nested-loop.yaml",
    "refusals/next-null.yaml",
    "refusals/non-finite.yaml",
    "refusals/option-into-plain.yaml",
    "refusals/oracle-answer-missing.yaml",
    "refusals/oracle-null.yaml",
    "refusals/parallel-k-over-children.yaml",
    "refusals/parallel-k-zero.yaml",
    "refusals/parallel-too-many-children.yaml",
    "refusals/record-field.yaml",
    "refusals/retry-loop.yaml",
    "refusals/retry-without-n.yaml",
    "refusals/retry-zero.yaml",
    "refusals/search-circuit-too-large.yaml",
    "refusals/search-too-large.yaml",
    "refusals/search-value-twice.yaml",
    "refusals/sequence-no-children.yaml",
    "refusals/status-from-bool.yaml",
    "refusals/timeout-over-limit.yaml",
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
