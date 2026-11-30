//! The examples of `spec/examples/`: `check` admits each with the obligations it states, and
//! every scenario passes through `step`.

use gatter_core::{
    Catalog, Document, NoCheckpoints, RefusalWord, RunError, Untrained, check, check_document,
    kpi_document, lift, record, run, run_scenario,
};

use crate::support::{HandWeights, spec_composite};

#[test]
fn examples_confirm() {
    let document = spec_composite("examples/confirm.yaml");
    let circuit = check(&document.composite)
        .unwrap_or_else(|refusal| panic!("check refuses confirm: {refusal}"));
    let expected = document
        .check
        .expect("confirm.yaml states what check gives")
        .expect
        .obligations;
    assert_eq!(circuit.obligations(), expected.as_slice());
    let names: Vec<&str> = circuit
        .scenarios()
        .iter()
        .map(|scenario| scenario.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "ack-without-request-stays-idle",
            "request-then-ack-fires",
            "dropped-request-disarms"
        ]
    );
    for scenario in circuit.scenarios() {
        if let Err(failure) = run_scenario(&circuit, scenario) {
            panic!("confirm: {failure:?}");
        }
    }
    let properties: Vec<&str> = circuit
        .properties()
        .iter()
        .map(|property| property.name.as_str())
        .collect();
    assert_eq!(properties, ["fire_needs_ack", "fire_needs_req"]);
}

/// Composites nested two levels: `check` admits `meter` with the obligations it states, every
/// scenario passes through `step` with states keyed by path, and the properties read ports and
/// states two levels down.
#[test]
fn examples_nested() {
    let document = spec_composite("examples/nested.yaml");
    let circuit = check_document(&document)
        .unwrap_or_else(|refusal| panic!("check refuses meter: {refusal}"));
    let expected = document
        .check
        .as_ref()
        .expect("nested.yaml states what check gives")
        .expect
        .obligations
        .clone();
    assert_eq!(circuit.obligations(), expected.as_slice());
    let paths: Vec<&str> = circuit
        .instances()
        .iter()
        .map(|instance| instance.path.as_str())
        .collect();
    assert_eq!(
        paths,
        [
            "t",
            "t/e",
            "t/e/last",
            "t/e/was_low",
            "t/e/both",
            "t/c",
            "lvl",
            "is_full",
            "done"
        ],
        "rule `nest`: depth first, in declaration order"
    );
    let stateful: Vec<&str> = circuit.stateful().map(|unit| unit.path.as_str()).collect();
    assert_eq!(stateful, ["t/e/last", "t/c"]);
    let names: Vec<&str> = circuit
        .scenarios()
        .iter()
        .map(|scenario| scenario.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "counts-rising-edges",
            "ack-clears-only-when-full",
            "clear-beats-a-rise"
        ]
    );
    for scenario in circuit.scenarios() {
        if let Err(failure) = run_scenario(&circuit, scenario) {
            panic!("meter: {failure:?}");
        }
    }
    let properties: Vec<&str> = circuit
        .properties()
        .iter()
        .map(|property| property.name.as_str())
        .collect();
    assert_eq!(
        properties,
        ["rise_only_with_x", "empty_means_zero", "never_full"]
    );
}

/// `check` admits `spec/<path>` with the obligations its `check` states, and every scenario
/// passes through `step`; gives the circuit.
fn admitted_with_its_scenarios(path: &str) -> gatter_core::Circuit {
    let document = spec_composite(path);
    let circuit = check_document(&document)
        .unwrap_or_else(|refusal| panic!("check refuses spec/{path}: {refusal}"));
    let expected = document
        .check
        .unwrap_or_else(|| panic!("spec/{path} states what check gives"))
        .expect
        .obligations;
    assert_eq!(circuit.obligations(), expected.as_slice(), "spec/{path}");
    for scenario in circuit.scenarios() {
        if let Err(failure) = run_scenario(&circuit, scenario) {
            panic!("spec/{path}: {failure:?}");
        }
    }
    circuit
}

/// Exactly `flatten_limit` atom instances: admitted (rule `flatten`), and flattened to all of
/// them.
#[test]
fn examples_flatten_at_limit() {
    let circuit = admitted_with_its_scenarios("examples/flatten-at-limit.yaml");
    assert_eq!(circuit.units().len(), 65_536);
}

/// An entry named only by a value of a kind point is reached (rule `entries`), so the reader
/// admits it, and `check` admits the base circuit with its one scenario.
#[test]
fn examples_kind_point_entry() {
    let circuit = admitted_with_its_scenarios("examples/kind-point-entry.yaml");
    assert_eq!(circuit.scenarios().len(), 1);
}

/// One behaviour tree of every behaviour-tree atom, each child a wire: `check` admits it with
/// no obligation, the three decorators hold the state, and every scenario passes through
/// `step` on the fsm each node compiles to.
#[test]
fn examples_behaviour_tree() {
    let circuit = admitted_with_its_scenarios("examples/behaviour-tree.yaml");
    let stateful: Vec<&str> = circuit.stateful().map(|unit| unit.path.as_str()).collect();
    assert_eq!(stateful, ["tries", "walk", "flip"]);
    assert!(
        circuit.units().iter().all(|unit| unit.latency == 0),
        "every behaviour-tree node has latency 0"
    );
    let names: Vec<&str> = circuit
        .scenarios()
        .iter()
        .map(|scenario| scenario.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "walks-in-through-an-open-door",
            "quorum-of-sensors",
            "door-repairs-with-retry",
            "retry-then-success",
            "blocked-walk-fails"
        ]
    );
}

/// Four KPIs of one composite (design § 7.4): `check` admits it, every scenario passes, and
/// the KPI phase gives each KPI's derived and measured value and the one `gap` finding the file
/// states (rules `kpi`, `kpi-compose`, `kpi-measure`).
#[test]
fn examples_kpi() {
    admitted_with_its_scenarios("examples/kpi.yaml");
    let document = spec_composite("examples/kpi.yaml");
    let expected = document
        .kpi
        .clone()
        .and_then(|section| section.expect)
        .expect("kpi.yaml states what kpi gives");
    assert_eq!(kpi_document(&document), Ok(expected));
}

/// The base circuit of a kind point whose values take the base's parameters.
#[test]
fn examples_kind_point_params() {
    let circuit = admitted_with_its_scenarios("examples/kind-point-params.yaml");
    assert_eq!(circuit.scenarios().len(), 1);
}

/// The LLM route choice (design § 6.6): `check` admits it with no obligation, its two opaque
/// instances are its oracles in the order of rule `nest`, and every scenario passes through
/// `step` with the answers its ticks give.
#[test]
fn examples_llm_route() {
    let circuit = admitted_with_its_scenarios("examples/llm-route.yaml");
    let oracles: Vec<&str> = circuit.oracles().map(|unit| unit.path.as_str()).collect();
    assert_eq!(oracles, ["harness", "llm"]);
    let stateful: Vec<&str> = circuit.stateful().map(|unit| unit.path.as_str()).collect();
    assert_eq!(stateful, ["last"], "an opaque instance has no state");
    let names: Vec<&str> = circuit
        .scenarios()
        .iter()
        .map(|scenario| scenario.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "subscription-passes-through",
            "harness-on-an-api-key-translates",
            "direct-calls-translate-to-the-model-node",
            "direct-subscription-has-no-route",
            "the-unselected-node-does-not-count"
        ]
    );
    let properties: Vec<&str> = circuit
        .properties()
        .iter()
        .map(|property| property.name.as_str())
        .collect();
    assert_eq!(
        properties,
        [
            "no_subscription_on_llm_node",
            "subscription_only_passes_through",
            "route_and_node_agree",
            "routed_request_is_served"
        ]
    );
}

/// A learned node between `encode` and `decode` (rules `learned`, `lifting`, `evaluation`,
/// `recording`): `check` admits it; with no checkpoint given the kernel refuses to run it; lifted
/// by the stand-in of the hand weights its scenario passes; and its recording holds the six ticks
/// at which `level` and `truth` are present, in tick order. The scenario and the exploration
/// over modelspec and the committed checkpoint run in `gatter-modelspec`.
#[test]
fn examples_learned() {
    const PATH: &str = "examples/learned.yaml";
    let document = spec_composite(PATH);
    let circuit = check_document(&document)
        .unwrap_or_else(|refusal| panic!("check refuses spec/{PATH}: {refusal}"));
    let learned: Vec<&str> = circuit
        .units()
        .iter()
        .filter(|unit| unit.learned().is_some())
        .map(|unit| unit.path.as_str())
        .collect();
    assert_eq!(learned, ["brain"]);
    match run(
        &Document::Composite(Box::new(document.clone())),
        &Catalog::atoms(),
    ) {
        Err(RunError::Refused(refusal)) => {
            assert_eq!(
                (refusal.word, refusal.at.as_str()),
                (RefusalWord::CheckpointMismatch, "policy/brain"),
                "{refusal}"
            );
            assert!(refusal.detail.starts_with("file: "), "{refusal}");
        }
        other => panic!("run without checkpoints gives {other:?}"),
    }
    let unlifted = lift(circuit.clone(), &NoCheckpoints, Untrained::Absent);
    assert!(
        unlifted.is_err(),
        "a node with weights is lifted or refused"
    );
    let circuit = lift(circuit, &HandWeights, Untrained::Refuse)
        .unwrap_or_else(|refusal| panic!("spec/{PATH}: {refusal}"));
    assert!(
        circuit
            .units()
            .iter()
            .all(|unit| unit.learned().is_none() || unit.is_lifted())
    );
    for scenario in circuit.scenarios() {
        if let Err(failure) = run_scenario(&circuit, scenario) {
            panic!("spec/{PATH}: {failure:?}");
        }
    }
    let recording = record(&circuit, "brain")
        .expect("brain is a learned instance")
        .unwrap_or_else(|refusal| panic!("spec/{PATH}: {refusal}"));
    assert_eq!(recording.samples, 6);
    let names: Vec<&str> = recording
        .files
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(names, ["x.f32", "y_true.f32"]);
    // low, mid, high, mid, low, high: one-hot rows, the target the same row for `truth`.
    let rows: [[f32; 3]; 6] = [
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 1.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
    ];
    let bytes: Vec<u8> = rows
        .iter()
        .flatten()
        .flat_map(|element| element.to_le_bytes())
        .collect();
    for (name, file) in &recording.files {
        assert_eq!(*file, bytes, "{name}");
    }
    assert!(
        record(&circuit, "dec").is_none(),
        "dec is no learned instance"
    );
}
