//! Search over a composite that nests others (rule `search`): an entry of `composites` is a
//! kind a `kind` point may give, when its ports are the base kind's; a point never reaches into
//! a nested composite; a variant is checked, run and explored with the nested composites.

use gatter_core::{Edit, Name, RefusalWord, SearchExpect, Verdict};
use gatter_variant::{SearchError, Sequential, search};

use crate::support::composite_document;

/// `pass` and `flip` have the same ports; the top holds `g`, a `pass`, and a counter over
/// int<0..1> that counts the ticks `g` gives true; its scenario holds for `pass` and fails for
/// `flip`. `h`, a `flip`, is there because the reader refuses an entry no instance reaches.
fn document(values: &str) -> String {
    format!(
        "format: gatter/1
composites:
  - name: pass
    summary: Passes x through two inverters.
    inputs: [{{name: x, type: bool}}]
    outputs: [{{name: y, type: bool}}]
    instances:
      - {{name: a, kind: not, params: {{t: bool}}}}
      - {{name: b, kind: not, params: {{t: bool}}}}
    connections: [{{from: x, to: a.a}}, {{from: a.z, to: b.a}}, {{from: b.z, to: y}}]
  - name: flip
    summary: Inverts x.
    inputs: [{{name: x, type: bool}}]
    outputs: [{{name: y, type: bool}}]
    instances: [{{name: n, kind: not, params: {{t: bool}}}}]
    connections: [{{from: x, to: n.a}}, {{from: n.z, to: y}}]
composite:
  name: top
  summary: A nested gate feeding a counter.
  inputs: [{{name: x, type: bool}}]
  outputs: [{{name: q, type: {{int: [0, 1]}}}}]
  instances:
    - {{name: g, kind: pass}}
    - {{name: c, kind: counter, params: {{t: {{int: [0, 1]}}}}}}
    - {{name: off, kind: not, params: {{t: bool}}}}
    - {{name: h, kind: flip}}
  connections:
    - {{from: x, to: g.x}}
    - {{from: g.y, to: c.inc}}
    - {{from: x, to: off.a}}
    - {{from: off.z, to: c.reset}}
    - {{from: c.q, to: q}}
    - {{from: x, to: h.x}}
  scenarios:
    - name: counts-x
      ticks:
        - {{in: {{x: true}}, out: {{q: 0}}, next: {{g/a: absent, c: 1}}}}
  properties:
    - name: no-count-without-x
      summary: The counter is 0 after a tick without x.
      invariant: {{any: [{{eq: [x, true]}}, {{eq: [c.state, 0]}}, {{eq: [g.y, false]}}]}}
explore:
  bound: 3
search:
  mode: exhaustive
  require: []
  points:
    - {{name: gate, point: kind, at: g, values: {values}}}
"
    )
}

#[test]
fn a_kind_point_may_give_a_nested_composite_with_the_same_ports() {
    let text = document("[pass, flip]").replace("next: {g/a: absent, c: 1}", "next: {c: 1}");
    let table = search(&composite_document(&text), &Sequential).expect("the search runs");
    let verdicts: Vec<(Vec<Edit>, Verdict)> = table
        .rows
        .iter()
        .map(|row| (row.delta.clone(), row.verdict))
        .collect();
    let flip = Edit {
        point: Name::new("gate").expect("a name"),
        value: "flip".to_owned(),
    };
    assert_eq!(
        (table.product, verdicts),
        (
            2,
            vec![
                (Vec::new(), Verdict::Passes),
                (vec![flip], Verdict::FailsScenarios)
            ]
        )
    );
    let SearchExpect { rows, .. } = table;
    let failure = rows
        .get(1)
        .and_then(|row| row.scenario.clone())
        .expect("a scenario failure");
    assert_eq!(
        (failure.tick, failure.port.as_str()),
        (0, "c.state"),
        "{failure:?}"
    );
}

#[test]
fn a_kind_value_with_other_ports_is_malformed() {
    let text = document("[pass, not]").replace("next: {g/a: absent, c: 1}", "next: {c: 1}");
    match search(&composite_document(&text), &Sequential) {
        Err(SearchError::Refused(refusal)) => assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (RefusalWord::MalformedDocument, "search.points[0].values[1]"),
            "{refusal}"
        ),
        other => panic!("not refused: {other:?}"),
    }
}

#[test]
fn a_point_never_reaches_into_a_nested_composite() {
    let text = document("[not]")
        .replace("next: {g/a: absent, c: 1}", "next: {c: 1}")
        .replace("at: g,", "at: g/a,");
    match search(&composite_document(&text), &Sequential) {
        Err(SearchError::Refused(refusal)) => assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (RefusalWord::UnknownInstance, "top/g/a"),
            "{refusal}"
        ),
        other => panic!("not refused: {other:?}"),
    }
}

/// A `next` naming an instance without state, at any depth, is malformed at its key.
#[test]
fn a_next_naming_an_atom_without_state_is_malformed() {
    let text = document("[pass]");
    match search(&composite_document(&text), &Sequential) {
        Err(SearchError::Refused(refusal)) => assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (
                RefusalWord::MalformedDocument,
                "composite.scenarios[0].ticks[0].next.g/a"
            ),
            "{refusal}"
        ),
        other => panic!("not refused: {other:?}"),
    }
}

/// The reach rule of `composites` (`spec/meta/documents.yaml`) counts instances only: an
/// entry that only a `kind` point gives is refused by the reader, although rule `search`
/// names an entry of `composites` as a kind a point may give. A search can offer only an
/// entry the base already instantiates somewhere.
#[test]
fn a_kind_point_alone_does_not_reach_an_entry() {
    let text = document("[pass, flip]")
        .replace("next: {g/a: absent, c: 1}", "next: {c: 1}")
        .replace("    - {name: h, kind: flip}\n", "")
        .replace("    - {from: x, to: h.x}\n", "");
    assert!(!text.contains("kind: flip"));
    match gatter_core::read(&text) {
        Err(refusal) => assert_eq!(
            (refusal.word, refusal.at.as_str()),
            (RefusalWord::MalformedDocument, "composites[1]"),
            "{refusal}"
        ),
        Ok(_) => panic!("read"),
    }
}
