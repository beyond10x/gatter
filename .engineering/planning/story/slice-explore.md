---
format: aep.planning-md/3
id: story:slice-explore
kind: story
status: implemented
title: Exhaustive exploration of the slice
summary: BFS over state and input, invariant properties, shortest failing trace.
relations:
- decomposes: epic:kernel-v0-1
- depends_on: story:slice-core
scope:
- confidence: inferred
  path: Cargo.lock
- confidence: inferred
  path: Cargo.toml
- confidence: inferred
  path: crates/gatter-core/tests
- confidence: inferred
  path: crates/gatter-explore
revision: 6
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T00:55:03Z", actor: "human:operator", revision: 4, decided_on: {"recorded":{"review_outcome":1}}}
- {from: "proposed", to: "active", at: "2026-11-30T01:57:28Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":1}}}
- {from: "active", to: "implemented", at: "2026-11-30T02:57:47Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"test_result":1,"review_outcome":1}}}
---
# Exhaustive exploration of the slice

Design § 10 story 4 over the slice example.

## What

- `crates/gatter-explore` (IO-free, depends on `gatter-core`): breadth-first exploration of a
  finite circuit over (state, input) up to a tick bound; invariant properties checked at every
  tick; the reachable state count; for a property that fails, the shortest failing trace.
- A circuit with a port of a non-finite type is refused with the word its document in
  `spec/refusals/` names.
- The boundary test of `story:slice-core` covers this crate too.

## Acceptance

Exploring `spec/examples/confirm.yaml` gives the reachable state count, the property verdicts and
the shortest failing trace that the file states.

## Done when

- The non-finite refusal document is refused by exploration with its word.
- The shortest failing trace replays through `step` to the property failure (checked in the test).
- The exploration test of the example runs under 5 s; `task check` exits 0.

## Surfaces

`crates/gatter-explore/**`, `Cargo.toml` (workspace members), `Cargo.lock`, the boundary test's
crate list in `crates/gatter-core/tests/`.
