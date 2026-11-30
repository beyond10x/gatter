//! Rule `search` over a learned node: the base circuit's nodes are lifted before the first
//! variant, and every exploration of a variant evaluates the node.

use gatter_core::{CompositeDocument, Document, RefusalWord, Verdict, read};
use gatter_variant::{Search, SearchError, Sequential};

use crate::support::{lifter, spec_text};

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
