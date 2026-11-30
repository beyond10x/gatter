//! One test per file of `spec/refusals/`: each `check` refusal document is refused by `check`
//! with the word and instance path it names, or by the reader at the document key it names; the
//! others are admitted by `check`, since another command refuses them.

use gatter_core::{
    Catalog, Command, Document, ExpectedRefusal, Learned, Lifter, Path, Refusal, RefusalWord,
    RunError, check_document, kpi_document, read, record, run, run_with,
};

use crate::support::{spec_composite, spec_refusal, spec_text};

fn refused_by_check(path: &str, word: RefusalWord, at: &str) {
    let document = spec_composite(path);
    let expected = document
        .refuse
        .clone()
        .expect("a refusal document names its refusal");
    assert_eq!(
        expected,
        ExpectedRefusal {
            command: Command::Check,
            word,
            at: at.to_owned(),
        },
        "spec/{path} names another refusal than this test expects"
    );
    match check_document(&document) {
        Ok(_) => panic!("check admits spec/{path}"),
        Err(refusal) => {
            assert_eq!(
                (refusal.word, refusal.at.as_str()),
                (expected.word, expected.at.as_str()),
                "{refusal}"
            );
        }
    }
}

fn admitted_by_check(path: &str, command: Command, word: RefusalWord) {
    let document = spec_composite(path);
    let expected = document
        .refuse
        .clone()
        .expect("a refusal document names its refusal");
    assert_eq!((expected.command, expected.word), (command, word));
    if let Err(refusal) = check_document(&document) {
        panic!("check refuses spec/{path}, which only {command:?} refuses: {refusal}");
    }
}

/// A document the reader refuses (rule `entries`): its `refuse` key, read alone, names `check`
/// and `MalformedDocument` at `at`, and the reader gives exactly that.
fn refused_by_reader(path: &str, at: &str) {
    let expected = spec_refusal(path);
    assert_eq!(
        expected,
        ExpectedRefusal {
            command: Command::Check,
            word: RefusalWord::MalformedDocument,
            at: at.to_owned(),
        },
        "spec/{path} names another refusal than this test expects"
    );
    match read(&spec_text(path)) {
        Ok(_) => panic!("the reader admits spec/{path}"),
        Err(refusal) => assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (expected.word, expected.at.as_str()),
            "{refusal}"
        ),
    }
}

/// `check` refuses `path` as `CircuitTooLarge` at `at` (rule `flatten`), the detail stating the
/// limit and not the count.
fn too_large_for_check(path: &str, at: &str) {
    refused_by_check(path, RefusalWord::CircuitTooLarge, at);
    let refusal = check_document(&spec_composite(path)).expect_err("refused");
    assert!(
        refusal.detail.contains("more than 65,536") && refusal.detail.contains(at),
        "{refusal}"
    );
}

#[test]
fn refusals_combinational_loop() {
    refused_by_check(
        "refusals/combinational-loop.yaml",
        RefusalWord::CombinationalLoop,
        "loop/g1.b",
    );
}

#[test]
fn refusals_fan_in() {
    refused_by_check(
        "refusals/fan-in.yaml",
        RefusalWord::UnmergedFanIn,
        "twice/n.a",
    );
}

#[test]
fn refusals_type_mismatch() {
    refused_by_check(
        "refusals/type-mismatch.yaml",
        RefusalWord::TypeMismatch,
        "narrow/r.d",
    );
}

#[test]
fn refusals_unknown_kind() {
    refused_by_check(
        "refusals/unknown-kind.yaml",
        RefusalWord::UnknownKind,
        "ghost/g",
    );
}

#[test]
fn refusals_unknown_port() {
    refused_by_check(
        "refusals/unknown-port.yaml",
        RefusalWord::UnknownPort,
        "typo/n.b",
    );
}

#[test]
fn refusals_non_finite() {
    admitted_by_check(
        "refusals/non-finite.yaml",
        Command::Explore,
        RefusalWord::NonFiniteType,
    );
}

#[test]
fn refusals_explore_too_large() {
    admitted_by_check(
        "refusals/explore-too-large.yaml",
        Command::Explore,
        RefusalWord::ExplorationTooLarge,
    );
}

/// The oracles multiply the input combinations past `explore_input_limit`; `check` admits the
/// circuit.
#[test]
fn refusals_explore_oracles_too_large() {
    admitted_by_check(
        "refusals/explore-oracles-too-large.yaml",
        Command::Explore,
        RefusalWord::ExplorationTooLarge,
    );
}

/// A subscription credential wired into an `llm_node` is no subtype of its `account` input
/// (rule `account`).
#[test]
fn refusals_llm_node_subscription() {
    refused_by_check(
        "refusals/llm-node-subscription.yaml",
        RefusalWord::TypeMismatch,
        "leak/llm.account",
    );
}

/// A scenario tick without the answer of an opaque instance (rule `oracle`).
#[test]
fn refusals_oracle_answer_missing() {
    refused_by_check(
        "refusals/oracle-answer-missing.yaml",
        RefusalWord::MalformedDocument,
        "composite.scenarios[0].ticks[0].oracle",
    );
    let refusal = check_document(&spec_composite("refusals/oracle-answer-missing.yaml"))
        .expect_err("refused");
    assert!(refusal.detail.contains("`llm`"), "{refusal}");
}

#[test]
fn refusals_search_too_large() {
    admitted_by_check(
        "refusals/search-too-large.yaml",
        Command::Search,
        RefusalWord::SearchTooLarge,
    );
}

#[test]
fn refusals_int_range() {
    refused_by_check(
        "refusals/int-range.yaml",
        RefusalWord::TypeMismatch,
        "ranges/r.d",
    );
}

#[test]
fn refusals_bits_width() {
    refused_by_check(
        "refusals/bits-width.yaml",
        RefusalWord::TypeMismatch,
        "widths/r.d",
    );
}

#[test]
fn refusals_list_length() {
    refused_by_check(
        "refusals/list-length.yaml",
        RefusalWord::TypeMismatch,
        "lists/b.d",
    );
}

#[test]
fn refusals_option_into_plain() {
    refused_by_check(
        "refusals/option-into-plain.yaml",
        RefusalWord::TypeMismatch,
        "maybe/p.d",
    );
}

#[test]
fn refusals_record_field() {
    refused_by_check(
        "refusals/record-field.yaml",
        RefusalWord::TypeMismatch,
        "fields/u.a",
    );
}

#[test]
fn refusals_nested_fault() {
    refused_by_check(
        "refusals/nested-fault.yaml",
        RefusalWord::TypeMismatch,
        "meter/t/e/was_low.a",
    );
}

#[test]
fn refusals_nested_loop() {
    refused_by_check(
        "refusals/nested-loop.yaml",
        RefusalWord::CombinationalLoop,
        "ring/p.x",
    );
}

#[test]
fn refusals_circuit_too_large() {
    too_large_for_check("refusals/circuit-too-large.yaml", "d17");
}

#[test]
fn refusals_circuit_too_large_by_one() {
    too_large_for_check("refusals/circuit-too-large-by-one.yaml", "over");
}

#[test]
fn refusals_search_circuit_too_large() {
    admitted_by_check(
        "refusals/search-circuit-too-large.yaml",
        Command::Search,
        RefusalWord::CircuitTooLarge,
    );
}

#[test]
fn refusals_kind_point_params() {
    admitted_by_check(
        "refusals/kind-point-params.yaml",
        Command::Search,
        RefusalWord::MalformedDocument,
    );
}

#[test]
fn refusals_entry_empty_scenarios() {
    refused_by_reader(
        "refusals/entry-empty-scenarios.yaml",
        "composites[0].scenarios",
    );
}

#[test]
fn refusals_entry_two_faults() {
    refused_by_reader("refusals/entry-two-faults.yaml", "composites[0].properties");
}

#[test]
fn refusals_unreached_entry() {
    refused_by_reader("refusals/unreached-entry.yaml", "composites[1]");
}

/// A key written as `null` counts as written (`spec/meta/documents.yaml`): `oracle: null` on a
/// composite without an opaque instance is refused at that key, never read as no `oracle`.
#[test]
fn refusals_oracle_null() {
    refused_by_reader(
        "refusals/oracle-null.yaml",
        "composite.scenarios[0].ticks[0].oracle",
    );
}

/// `next: null` is refused at that key, never read as a tick that states no `next`.
#[test]
fn refusals_next_null() {
    refused_by_reader(
        "refusals/next-null.yaml",
        "composite.scenarios[0].ticks[0].next",
    );
}

/// A kind point whose value holds the register a `next` names at another path: `check` admits
/// the composite, `search` refuses it (rule `search`).
#[test]
fn refusals_kind_point_state() {
    admitted_by_check(
        "refusals/kind-point-state.yaml",
        Command::Search,
        RefusalWord::MalformedDocument,
    );
}

/// A kind point whose value holds its opaque instance at another path: `check` admits the
/// composite, `search` refuses it (rule `search`).
#[test]
fn refusals_kind_point_oracles() {
    admitted_by_check(
        "refusals/kind-point-oracles.yaml",
        Command::Search,
        RefusalWord::MalformedDocument,
    );
}

#[test]
fn refusals_child_named_status() {
    refused_by_check(
        "refusals/child-named-status.yaml",
        RefusalWord::InvalidParameter,
        "clash/seq",
    );
}

#[test]
fn refusals_decorator_unknown_mode() {
    refused_by_check(
        "refusals/decorator-unknown-mode.yaml",
        RefusalWord::InvalidParameter,
        "again/dec",
    );
}

#[test]
fn refusals_invert_with_n() {
    refused_by_check(
        "refusals/invert-with-n.yaml",
        RefusalWord::InvalidParameter,
        "flip/dec",
    );
}

#[test]
fn refusals_parallel_k_over_children() {
    refused_by_check(
        "refusals/parallel-k-over-children.yaml",
        RefusalWord::InvalidParameter,
        "quorum/vote",
    );
}

#[test]
fn refusals_parallel_k_zero() {
    refused_by_check(
        "refusals/parallel-k-zero.yaml",
        RefusalWord::InvalidParameter,
        "quorum/vote",
    );
}

#[test]
fn refusals_parallel_too_many_children() {
    refused_by_check(
        "refusals/parallel-too-many-children.yaml",
        RefusalWord::InvalidParameter,
        "crowd/vote",
    );
}

#[test]
fn refusals_retry_loop() {
    refused_by_check(
        "refusals/retry-loop.yaml",
        RefusalWord::CombinationalLoop,
        "again/dec.child",
    );
}

#[test]
fn refusals_retry_without_n() {
    refused_by_check(
        "refusals/retry-without-n.yaml",
        RefusalWord::InvalidParameter,
        "again/dec",
    );
}

#[test]
fn refusals_retry_zero() {
    refused_by_check(
        "refusals/retry-zero.yaml",
        RefusalWord::InvalidParameter,
        "again/dec",
    );
}

#[test]
fn refusals_sequence_no_children() {
    refused_by_check(
        "refusals/sequence-no-children.yaml",
        RefusalWord::InvalidParameter,
        "empty/seq",
    );
}

#[test]
fn refusals_status_from_bool() {
    refused_by_check(
        "refusals/status-from-bool.yaml",
        RefusalWord::TypeMismatch,
        "gate/seq.a",
    );
}

#[test]
fn refusals_timeout_over_limit() {
    refused_by_check(
        "refusals/timeout-over-limit.yaml",
        RefusalWord::InvalidParameter,
        "late/dec",
    );
}

/// `check` admits `path`, and `gatter kpi`'s kernel function refuses it with the word and place
/// the file names (rule `kpi`).
fn refused_by_kpi(path: &str, word: RefusalWord, at: &str) {
    admitted_by_check(path, Command::Kpi, word);
    let document = spec_composite(path);
    match kpi_document(&document) {
        Err(RunError::Refused(refusal)) => assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (word, at),
            "spec/{path}: {refusal}"
        ),
        other => panic!("kpi does not refuse spec/{path}: {other:?}"),
    }
}

/// `kpi` over a document that declares no KPI: `MalformedDocument` at `composite.kpis`, given
/// first. `check` admits it.
#[test]
fn refusals_kpi_none_declared() {
    refused_by_kpi(
        "refusals/kpi-none-declared.yaml",
        RefusalWord::MalformedDocument,
        "composite.kpis",
    );
}

/// A `kpis` key and no `structure` on the top composite: refused by the reader at the key that
/// is there (shape `composite`, key `structure`).
#[test]
fn refusals_kpi_no_structure() {
    refused_by_reader("refusals/kpi-no-structure.yaml", "composite.kpis");
}

/// A `kpis` key on the top composite and an entry with no `structure`: refused by the reader at
/// `composite.kpis`, the detail naming the entry (rule `entries`, fault 4).
#[test]
fn refusals_kpi_entry_no_structure() {
    refused_by_reader("refusals/kpi-entry-no-structure.yaml", "composite.kpis");
    let refusal = read(&spec_text("refusals/kpi-entry-no-structure.yaml")).expect_err("refused");
    assert!(refusal.detail.contains("`pair`"), "{refusal}");
}

/// An entry with a `structure` and a top composite with no `kpis` key (rule `entries`, fault 4).
#[test]
fn refusals_kpi_structure_no_kpis() {
    refused_by_reader(
        "refusals/kpi-structure-no-kpis.yaml",
        "composites[0].structure",
    );
}

/// A `mux` numerator past `kpi_value_limit`, every figure and the expectation within it (rule
/// `kpi-compose`): `InvalidKpi` at the composite whose structure is walked, naming the KPI.
#[test]
fn refusals_kpi_mux_past_limit() {
    refused_by_kpi(
        "refusals/kpi-mux-past-limit.yaml",
        RefusalWord::InvalidKpi,
        "tiny",
    );
    match kpi_document(&spec_composite("refusals/kpi-mux-past-limit.yaml")) {
        Err(RunError::Refused(refusal)) => {
            assert!(refusal.detail.contains("`cost`"), "{refusal}");
        }
        other => panic!("{other:?}"),
    }
}

/// A value listed twice in one point: `check` admits the document, the search refuses it at
/// the second occurrence (rule `search`).
#[test]
fn refusals_search_value_twice() {
    admitted_by_check(
        "refusals/search-value-twice.yaml",
        Command::Search,
        RefusalWord::MalformedDocument,
    );
}

/// An instance of an atom kind with no figure for the KPI.
#[test]
fn refusals_kpi_figure_missing() {
    refused_by_kpi(
        "refusals/kpi-figure-missing.yaml",
        RefusalWord::InvalidKpi,
        "tiny/g",
    );
}

/// An instance named twice in one structure.
#[test]
fn refusals_kpi_instance_twice() {
    refused_by_kpi(
        "refusals/kpi-instance-twice.yaml",
        RefusalWord::InvalidKpi,
        "tiny/g",
    );
}

/// A name in a structure that is no instance of its composite.
#[test]
fn refusals_kpi_unknown_instance() {
    refused_by_kpi(
        "refusals/kpi-unknown-instance.yaml",
        RefusalWord::UnknownInstance,
        "tiny/h",
    );
}

/// A `measure` whose predicate names nothing (step 1 of rule `kpi`).
#[test]
fn refusals_kpi_measure_unknown_port() {
    refused_by_kpi(
        "refusals/kpi-measure-unknown-port.yaml",
        RefusalWord::MalformedDocument,
        "composite.kpis[0].measure",
    );
}

/// A `share` over scenarios with no tick (step 3 of rule `kpi`).
#[test]
fn refusals_kpi_share_no_ticks() {
    refused_by_kpi(
        "refusals/kpi-share-no-ticks.yaml",
        RefusalWord::InvalidKpi,
        "tiny",
    );
}

/// A kind point value the cost has no figure for: `check` admits the document, the search
/// refuses it at the value (rule `search`).
#[test]
fn refusals_kpi_search_value_figure() {
    admitted_by_check(
        "refusals/kpi-search-value-figure.yaml",
        Command::Search,
        RefusalWord::MalformedDocument,
    );
}

#[test]
fn refusals_kpi_better_missing() {
    refused_by_reader(
        "refusals/kpi-better-missing.yaml",
        "composite.kpis[0].better",
    );
}

#[test]
fn refusals_kpi_bounds_reversed() {
    refused_by_reader("refusals/kpi-bounds-reversed.yaml", "composite.kpis[0].max");
}

#[test]
fn refusals_kpi_declared_twice() {
    refused_by_reader("refusals/kpi-declared-twice.yaml", "composite.kpis[1].name");
}

/// An entry of `composites` with a `kpis` key, even an empty one (rule `entries`).
#[test]
fn refusals_kpi_on_entry() {
    refused_by_reader("refusals/kpi-on-entry.yaml", "composites[0].kpis");
}

#[test]
fn refusals_kpi_tolerance_missing() {
    refused_by_reader(
        "refusals/kpi-tolerance-missing.yaml",
        "composite.kpis[0].tolerance",
    );
}

#[test]
fn refusals_kpi_unit_mismatch() {
    refused_by_reader("refusals/kpi-unit-mismatch.yaml", "composite.kpis[0].unit");
}

/// `population` times `generations` plus one over `search_limit`, held by the reader even
/// though no genetic search runs (rule `genetic`).
#[test]
fn refusals_genetic_too_large() {
    refused_by_reader(
        "refusals/genetic-too-large.yaml",
        "search.genetic.generations",
    );
}

/// A host's lifter that refuses every node with `word`, at a place the kernel replaces.
struct Refusing(RefusalWord);

impl Lifter for Refusing {
    fn lift(
        &self,
        _path: &Path,
        _node: &Learned,
    ) -> Result<std::rc::Rc<dyn gatter_core::Brain>, Refusal> {
        Err(Refusal::new(self.0, "nowhere", "refused by the host"))
    }
}

/// `check` admits `path`, and `run` with a host whose lifting refuses with the word the file
/// names gives it at the instance the file names: the kernel lifts before the first scenario
/// and names the refusal at the instance's full path (rule `lifting`). Which checkpoint or
/// model the host refuses is modelspec's, tested in `gatter-modelspec` with these files.
fn refused_by_lifting(path: &str, word: RefusalWord) {
    admitted_by_check(path, Command::Run, word);
    let document = spec_composite(path);
    let expected = document.refuse.clone().expect("a refusal document");
    match run_with(
        &Document::Composite(Box::new(document)),
        &Catalog::atoms(),
        &Refusing(word),
    ) {
        Err(RunError::Refused(refusal)) => assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (word, expected.at.as_str()),
            "spec/{path}: {refusal}"
        ),
        other => panic!("run does not refuse spec/{path}: {other:?}"),
    }
}

/// The checkpoint `weights` names holds a parameter of another shape (rule `lifting`, step 3).
#[test]
fn refusals_learned_checkpoint_mismatch() {
    refused_by_lifting(
        "refusals/learned-checkpoint-mismatch.yaml",
        RefusalWord::CheckpointMismatch,
    );
}

/// modelspec's compiler refuses the lowering (rule `lifting`, step 2).
#[test]
fn refusals_learned_model_refused() {
    refused_by_lifting(
        "refusals/learned-model-refused.yaml",
        RefusalWord::ModelRefused,
    );
}

/// `weights: none`: `run` refuses the node before any scenario, with no host's lifter asked
/// (rule `lifting`, step 1).
#[test]
fn refusals_learned_untrained() {
    let path = "refusals/learned-untrained.yaml";
    admitted_by_check(path, Command::Run, RefusalWord::UntrainedNode);
    let document = Document::Composite(Box::new(spec_composite(path)));
    match run(&document, &Catalog::atoms()) {
        Err(RunError::Refused(refusal)) => assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (RefusalWord::UntrainedNode, "net/brain"),
            "{refusal}"
        ),
        other => panic!("run does not refuse spec/{path}: {other:?}"),
    }
}

/// No tick has the feature present, so the recording `learn` makes has no sample (rule
/// `recording`).
#[test]
fn refusals_learned_no_training_data() {
    let path = "refusals/learned-no-training-data.yaml";
    admitted_by_check(path, Command::Learn, RefusalWord::NoTrainingData);
    let circuit = check_document(&spec_composite(path)).expect("admitted");
    match record(&circuit, "brain") {
        Some(Err(RunError::Refused(refusal))) => assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (RefusalWord::NoTrainingData, "net/brain"),
            "{refusal}"
        ),
        other => panic!("the recording of spec/{path} gives {other:?}"),
    }
}

/// A tensor on an exposed input is not finite, so `explore` refuses it (rule `explore`);
/// `check` admits it.
#[test]
fn refusals_learned_explore_tensor_input() {
    admitted_by_check(
        "refusals/learned-explore-tensor-input.yaml",
        Command::Explore,
        RefusalWord::NonFiniteType,
    );
}

/// A port of a learned node that is no tensor (rule `learned`, fault 1).
#[test]
fn refusals_learned_port_not_tensor() {
    refused_by_check(
        "refusals/learned-port-not-tensor.yaml",
        RefusalWord::InvalidParameter,
        "net/brain",
    );
}

/// A `model` that holds a tab, refused by the reader at that key (rule `lowering`).
#[test]
fn refusals_learned_model_tab() {
    refused_by_reader(
        "refusals/learned-model-tab.yaml",
        "composite.instances[0].params.model",
    );
}

/// A target that is no signal path of the composite, refused by the reader at that key (rule
/// `learned`).
#[test]
fn refusals_learned_target_path() {
    refused_by_reader(
        "refusals/learned-target-path.yaml",
        "composite.instances[0].params.train.target",
    );
}

/// A target of another type than the node's output (rule `learned`).
#[test]
fn refusals_learned_target_type() {
    refused_by_check(
        "refusals/learned-target-type.yaml",
        RefusalWord::TypeMismatch,
        "net/brain.train.target",
    );
}
