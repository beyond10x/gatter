---
format: aep.planning-md/3
id: story:behaviour-tree-atoms
kind: story
status: implemented
title: Behaviour-tree atoms compiled to fsm
summary: 'Design story 3: sequence, fallback, parallel, decorator, condition, action compiled to fsm.'
relations:
- decomposes: epic:kernel-v0-1
- depends_on: story:core-types-and-atoms
scope:
- confidence: inferred
  path: crates/gatter-core
- confidence: inferred
  path: spec
revision: 7
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T00:55:03Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":2}}}
- {from: "proposed", to: "active", at: "2026-11-30T04:30:45Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"review_outcome":2}}}
- {from: "active", to: "implemented", at: "2026-11-30T05:19:03Z", actor: "human:operator", revision: 7, decided_on: {"recorded":{"test_result":1,"review_outcome":2}}}
---
# Behaviour-tree atoms compiled to `fsm`

Design § 10 story 3. Spec first: the kinds go into `spec/meta/` and `spec/atoms/` with their
scenarios before the code.

## What

- Atoms (design § 3.5): `sequence`, `fallback`, `parallel(k of n)`, `decorator` (invert,
  retry n, timeout in ticks), `condition`, `action`; status `success | failure | running`.
- Each compiles to an `fsm` over child statuses; there is no evaluation rule of their own.
- One composite, `spec/examples/behaviour-tree.yaml`, built from them, with scenarios.

## Acceptance

Every scenario of the behaviour-tree atom files passes through `step` on the compiled `fsm`.

## Done when

- `gatter run spec/examples/behaviour-tree.yaml` exits 0.
- A test shows a behaviour-tree atom's compiled `fsm` and a hand-written `fsm` of the same table
  give the same outputs on every scenario of the atom.
- `task check` exits 0 within the test budget.

## Surfaces

`spec/meta/**`, `spec/atoms/**`, `spec/examples/**`, `crates/gatter-core/**`. It follows
`story:core-types-and-atoms` because both edit `crates/gatter-core/**`, `spec/meta/**` and
`spec/atoms/**`; it reads no type or atom that story adds.
