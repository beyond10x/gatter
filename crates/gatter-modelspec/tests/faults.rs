//! Rule `evaluation`: a learned node that modelspec's interpreter refuses to evaluate is no
//! `absent`. The run, the exploration and the search stop with an evaluation error that names
//! the instance's full path, where the run was, and modelspec's message; the kernel returns it
//! as a value. The node looks up an `embedding` row by the index of `level`, and the fourth
//! level, `over`, is an id outside the table's three rows.

use gatter_core::{
    Catalog, CompositeDocument, Document, EvaluationError, RunError, Untrained, check_document,
    lift, read, run_with,
};
use gatter_explore::{ExploreError, explore};
use gatter_variant::{Search, SearchError, Sequential};

use crate::support::{HAND, lifter};

/// One learned lookup over the committed checkpoint of `spec/examples/` (its `Node.w`, 3 by 3,
/// is the table). `ticks` are the lines of the one scenario's `ticks`; `rest` is appended.
fn lookup(ticks: &str, rest: &str) -> String {
    format!(
        "format: gatter/1
composite:
  name: net
  summary: A learned lookup of four levels in a table of three rows.
  inputs:
    - {{name: level, type: {{enum: [low, mid, high, over]}}}}
    - {{name: far, type: {{enum: [a, b, c, d]}}}}
    - {{name: truth, type: {{enum: [wait, probe, act]}}}}
  outputs:
    - {{name: action, type: {{enum: [wait, probe, act]}}}}
  instances:
    - name: enc_level
      kind: encode
      params:
        from: {{enum: [low, mid, high, over]}}
        to: {{tensor: [i32, [1]]}}
    - name: enc_far
      kind: encode
      params:
        from: {{enum: [a, b, c, d]}}
        to: {{tensor: [i32, [1]]}}
    - name: enc_truth
      kind: encode
      params:
        from: {{enum: [wait, probe, act]}}
        to: {{tensor: [f32, [1, 3]]}}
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
        weights: blake3:{HAND}
        train:
          features: [ids]
          target: enc_truth.z
          loss: mse
          optimizer: {{sgd: {{lr: 0.5}}}}
          steps: 200
          seed: 7
    - name: dec
      kind: decode
      params:
        from: {{tensor: [f32, [1, 3]]}}
        to: {{enum: [wait, probe, act]}}
  connections:
    - {{from: level, to: enc_level.a}}
    - {{from: far, to: enc_far.a}}
    - {{from: truth, to: enc_truth.a}}
    - {{from: enc_level.z, to: brain.ids}}
    - {{from: brain.y, to: dec.a}}
    - {{from: dec.z, to: action}}
  scenarios:
    - name: climbs
      ticks:
{ticks}
{rest}"
    )
}

/// Tick 0 looks up row 0 (wait); tick 1 the id 3, outside the table.
const OVER_AT_TICK_1: &str =
    "        - {in: {level: low, far: a, truth: wait}, out: {action: wait}}
        - {in: {level: over, far: a, truth: act}, out: {action: absent}}";

fn composite(text: &str) -> CompositeDocument {
    match read(text) {
        Ok(Document::Composite(document)) => *document,
        other => panic!("{other:?}\n{text}"),
    }
}

/// The error names the node, where the run was and modelspec's own message.
fn assert_names(error: &EvaluationError, when: &str) {
    assert_eq!(error.at, "net/brain", "{error}");
    assert_eq!(error.when, when, "{error}");
    assert!(
        error.message.contains("id 3") && error.message.contains("3 rows"),
        "{error}"
    );
    let shown = error.to_string();
    for part in ["net/brain", when, error.message.as_str()] {
        assert!(shown.contains(part), "{shown} names no {part}");
    }
}

#[test]
fn a_run_stops_at_the_tick_the_interpreter_refuses_with_an_evaluation_error() {
    let document = Document::Composite(Box::new(composite(&lookup(OVER_AT_TICK_1, ""))));
    match run_with(&document, &Catalog::atoms(), &lifter("examples")) {
        Err(RunError::Broken(error)) => assert_names(&error, "scenario `climbs`, tick 1"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_exploration_stops_at_the_first_combination_the_interpreter_refuses() {
    let circuit = check_document(&composite(&lookup(OVER_AT_TICK_1, "")))
        .unwrap_or_else(|refusal| panic!("{refusal}"));
    let circuit = lift(circuit, &lifter("examples"), Untrained::Refuse)
        .unwrap_or_else(|refusal| panic!("{refusal}"));
    match explore(&circuit, 2) {
        Err(ExploreError::Broken(error)) => {
            assert_names(&error, "level 0, inputs level: over, far: a, truth: wait");
        }
        other => panic!("{other:?}"),
    }
}

/// The base circuit passes; the variant that feeds the node from `far` looks up `d`, id 3, at
/// tick 0. The search stops there, naming the variant's delta, not a row.
#[test]
fn a_search_stops_at_the_first_variant_the_interpreter_refuses() {
    let text = lookup(
        "        - {in: {level: low, far: d, truth: wait}, out: {action: wait}}",
        "search:
  mode: exhaustive
  require: []
  points:
    - {name: feed, point: source, at: brain.ids, values: [enc_level.z, enc_far.z]}
",
    );
    let search = Search::new(&composite(&text)).unwrap_or_else(|refusal| panic!("{refusal}"));
    match search.run_with(&Sequential, &lifter("examples")) {
        Err(SearchError::Broken(error)) => {
            assert_names(
                &error,
                "scenario `climbs`, tick 0 in the variant with delta [feed: enc_far.z]",
            );
        }
        other => panic!("{other:?}"),
    }
}
