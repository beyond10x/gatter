//! Rule `search` over a learned node: the base circuit's nodes are lifted before the first
//! variant, and every exploration of a variant evaluates the node.

use gatter_core::{
    Command, CompositeDocument, Document, ExpectedRefusal, RefusalWord, Verdict, read,
};
use gatter_variant::{Search, SearchError, Sequential};

use crate::support::{HAND, OTHER_SHAPE, lifter, spec_text};

/// `spec/examples/learned.yaml` with a search of no point that requires `require`.
fn searched(require: &str) -> CompositeDocument {
    let text = format!(
        "{}search:\n  mode: exhaustive\n  require: [{require}]\n  points: []\n",
        spec_text("examples/learned.yaml")
    );
    match read(&text) {
        Ok(Document::Composite(document)) => *document,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_search_explores_the_learned_node_over_its_checkpoint() {
    let search = Search::new(&searched("action-follows-level")).expect("admitted");
    let table = search
        .run_with(&Sequential, &lifter("examples"))
        .expect("a table");
    assert_eq!(table.product, 1);
    assert_eq!(table.rows.len(), 1);
    assert_eq!(table.rows[0].verdict, Verdict::Passes);
    let search = Search::new(&searched("quiet")).expect("admitted");
    let table = search
        .run_with(&Sequential, &lifter("examples"))
        .expect("a table");
    assert_eq!(table.rows[0].verdict, Verdict::FailsProperty);
}

/// An entry `<name>` of one learned node `brain`, fed by `x`, its target the entry's input `t`,
/// with `weights`.
fn entry(name: &str, weights: &str) -> String {
    format!(
        "  - name: {name}
    summary: A learned node of weights {weights}.
    inputs:
      - {{name: x, type: {{tensor: [f32, [1, 3]]}}}}
      - {{name: t, type: {{tensor: [f32, [1, 3]]}}}}
    outputs:
      - {{name: y, type: {{tensor: [f32, [1, 3]]}}}}
    instances:
      - name: brain
        kind: learned
        params:
          inputs:
            - {{name: x, type: {{tensor: [f32, [1, 3]]}}}}
          outputs:
            - {{name: y, type: {{tensor: [f32, [1, 3]]}}}}
          model: |
            param w: Tensor<f32, [3, 3]> = xavier_uniform();

            fn forward(x: Tensor<f32, [1, 3]>) -> Tensor<f32, [1, 3]> {{
                return matmul(x, w);
            }}
          weights: {weights}
          train:
            features: [x]
            target: t
            loss: mse
            optimizer: {{sgd: {{lr: 0.5}}}}
            steps: 200
            seed: 7
    connections:
      - {{from: x, to: brain.x}}
      - {{from: brain.y, to: y}}
"
    )
}

/// A search whose kind point gives the instance `g` an entry with the committed checkpoint
/// (the base), one with `weights: none`, and one whose checkpoint is not beside the document.
fn swapped() -> CompositeDocument {
    let text = format!(
        "format: gatter/1
composites:
{}{}{}composite:
  name: net
  summary: A level through an exchangeable learned node to an action.
  inputs:
    - {{name: level, type: {{enum: [low, mid, high]}}}}
    - {{name: truth, type: {{enum: [wait, probe, act]}}}}
  outputs:
    - {{name: action, type: {{enum: [wait, probe, act]}}}}
  instances:
    - name: enc_level
      kind: encode
      params: {{from: {{enum: [low, mid, high]}}, to: {{tensor: [f32, [1, 3]]}}}}
    - name: enc_truth
      kind: encode
      params: {{from: {{enum: [wait, probe, act]}}, to: {{tensor: [f32, [1, 3]]}}}}
    - {{name: g, kind: trained}}
    - name: dec
      kind: decode
      params: {{from: {{tensor: [f32, [1, 3]]}}, to: {{enum: [wait, probe, act]}}}}
  connections:
    - {{from: level, to: enc_level.a}}
    - {{from: truth, to: enc_truth.a}}
    - {{from: enc_level.z, to: g.x}}
    - {{from: enc_truth.z, to: g.t}}
    - {{from: g.y, to: dec.a}}
    - {{from: dec.z, to: action}}
  scenarios:
    - name: low-waits
      ticks:
        - {{in: {{level: low, truth: wait}}, out: {{action: wait}}}}
search:
  mode: exhaustive
  require: []
  points:
    - {{name: node, point: kind, at: g, values: [trained, untrained, elsewhere]}}
",
        entry("trained", &format!("blake3:{HAND}")),
        entry("untrained", "none"),
        entry("elsewhere", &format!("blake3:{OTHER_SHAPE}")),
    );
    match read(&text) {
        Ok(Document::Composite(document)) => *document,
        other => panic!("{other:?}\n{text}"),
    }
}

/// Rule `search`: a variant whose learned node cannot be lifted is a `stillborn` row naming the
/// word of lifting, the command `search` and the node's full path; the other rows stand.
#[test]
fn a_variant_whose_learned_node_cannot_be_lifted_is_stillborn() {
    let search = Search::new(&swapped()).unwrap_or_else(|refusal| panic!("{refusal}"));
    let table = search
        .run_with(&Sequential, &lifter("examples"))
        .unwrap_or_else(|error| panic!("{error}"));
    let rows: Vec<(Verdict, Option<ExpectedRefusal>)> = table
        .rows
        .iter()
        .map(|row| (row.verdict, row.refusal.clone()))
        .collect();
    let stillborn = |word| {
        (
            Verdict::Stillborn,
            Some(ExpectedRefusal {
                command: Command::Search,
                word,
                at: "net/g/brain".to_owned(),
            }),
        )
    };
    assert_eq!(
        rows,
        [
            (Verdict::Passes, None),
            stillborn(RefusalWord::UntrainedNode),
            stillborn(RefusalWord::CheckpointMismatch),
        ]
    );
}

/// The base circuit's node is lifted before the first variant: a checkpoint that is not there
/// refuses the search, as `run` would.
#[test]
fn a_search_without_the_checkpoint_is_refused_before_any_variant() {
    let search = Search::new(&searched("quiet")).expect("admitted");
    match search.run_with(&Sequential, &lifter("refusals")) {
        Err(SearchError::Refused(refusal)) => assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (RefusalWord::CheckpointMismatch, "policy/brain"),
            "{refusal}"
        ),
        other => panic!("{other:?}"),
    }
}
