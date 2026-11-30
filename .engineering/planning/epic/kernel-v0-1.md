---
format: aep.planning-md/3
id: epic:kernel-v0-1
kind: epic
status: implemented
title: Gatter kernel v0.1
summary: 'The design becomes an IO-free kernel: spec first, a vertical slice end to end, then each layer widened.'
revision: 5
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T00:55:03Z", actor: "human:operator", revision: 3, decided_on: {"recorded":{"review_outcome":1}}}
- {from: "proposed", to: "active", at: "2026-11-30T00:55:04Z", actor: "human:operator", revision: 4, decided_on: {"recorded":{"review_outcome":1}}}
- {from: "active", to: "implemented", at: "2026-11-30T10:45:31Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":1}}}
---
# Gatter kernel v0.1

## Outcome

The design `docs/design/gatter-v0.1.md` becomes a working, IO-free kernel: Gatter's nouns are
specified in `spec/` first, and Rust crates check, step, explore and search circuits written in
`gatter/1` documents, driven by one CLI.

## Source

- Design § 10, stories 1 to 8, and § 10.1, the order: one vertical slice through every layer
  first, then each layer widened behind it.
- Design § 9.1: Q1 (YAML, `format: gatter/1`), Q4 (rule 2 by enumeration up to 65,536
  assignments, else an obligation), Q5 (per-node training only) decided.

## Decomposition

1. `story:forge-gate`: the gate and the CI job every later story is held to.
2. `story:slice-spec`: the slice in `spec/` (design § 10 story 1, spec part of the slice).
3. `story:slice-core`: `gatter-core` over the slice (design § 10 story 2, thin).
4. `story:slice-explore`: exhaustive exploration of the slice (design § 10 story 4).
5. `story:slice-variant`: variants and `exhaustive` search over the slice (design § 10 story 5).
6. `story:slice-cli`: the four commands end to end over the slice example.
7. `story:core-types-and-atoms`: the rest of design § 10 story 2 (types, atoms, nesting).
8. `story:behaviour-tree-atoms`: design § 10 story 3.
9. `story:learned-node-modelspec`: design § 10 story 6.
10. `story:llm-route-selection-circuit`: design § 10 story 7.
11. `story:kpi-composition-genetic-search`: design § 10 story 8.

Stories 9 to 11 change how Gatter meets modelspec, ESS and LLM routing; they start only after
stories 1 to 8 are merged and the start is reported. They run in the order 10, 11, 9: the route
circuit is the first consumer, KPIs score it, and the learned node waits on modelspec changes
(design § 5.7). Each `depends_on` the one before, because all three add kinds to `spec/meta/`
and change `crates/gatter-core`.

## Out of scope for this epic

- Q2 and Q3 (design § 9): each changes another repository and is decided outside this one.
- Deciding compatibility rule 2 (contract implication, Q4) and the `schema<id>` type, which
  reuses another repository's schema classifier: later stories, not filed here. Until rule 2 is
  decided, `check` records every connection into a port with an assumption as an obligation
  (`story:slice-core`), so nothing is admitted silently (design § 3.4).
- Seeded random walks, shared evaluation by digest (design § 7.1, § 7.2) beyond what a story
  names.
- End-to-end training across gates (Q5).

## Acceptance

Every document in `spec/examples/` gives, through the `gatter` commands it names, the results it
states.
