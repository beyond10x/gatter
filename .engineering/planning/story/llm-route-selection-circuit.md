---
format: aep.planning-md/3
id: story:llm-route-selection-circuit
kind: story
status: active
title: The LLM route-selection composite
summary: 'Design story 7: harness_node and llm_node as opaque kinds; the route choice as the first consumer circuit.'
relations:
- decomposes: epic:kernel-v0-1
- depends_on: story:behaviour-tree-atoms
scope:
- confidence: inferred
  path: crates/gatter-core
- confidence: inferred
  path: crates/gatter-explore
- confidence: inferred
  path: spec
revision: 5
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T00:55:03Z", actor: "human:operator", revision: 4, decided_on: {"recorded":{"review_outcome":1}}}
- {from: "proposed", to: "active", at: "2026-11-30T05:19:04Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":1}}}
---
# The LLM route-selection composite

Design § 10 story 7, design § 6.6. The first of the three stories that start only after stories 1
to 8 of `epic:kernel-v0-1` are merged and the start is reported.

## What

- Spec first: `harness_node` and `llm_node` as opaque kinds (design § 3.7, by contract) in
  `spec/meta/`, with outcome sets as oracles (design § 4); `llm_node`'s contract refuses the
  subscription account kind.
- `spec/examples/llm-route.yaml`: request fields in; a route enum (pass-through or translate) and
  the node kind out; scenarios over every route.
- `spec/refusals/llm-node-subscription.yaml`: a circuit that wires a subscription credential into
  an `llm_node`, naming the refusal word and instance path.
- Oracles in `gatter-core`: per-tick answers from the scenario trace; exhaustive exploration
  enumerates declared outcomes.

## Acceptance

`gatter run` and `gatter explore` over `spec/examples/llm-route.yaml` exit 0 with the results the
file states.

## Done when

- `gatter check spec/refusals/llm-node-subscription.yaml` exits non-zero with the word and
  instance path the file names.
- Exploration enumerates every declared outcome of each oracle (count checked in the test).
- `task check` exits 0 within the test budget.

## Surfaces

`spec/**`, `crates/gatter-core/**`, `crates/gatter-explore/**`. `story:kpi-composition-genetic-search`
and `story:learned-node-modelspec` follow it on the same surfaces.
