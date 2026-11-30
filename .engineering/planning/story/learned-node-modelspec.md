---
format: aep.planning-md/3
id: story:learned-node-modelspec
kind: story
status: implemented
title: A learned node lowered to .mspec, trained, lifted
summary: 'Design story 6: lowering, training through modelspec train, lifting a checkpoint.'
relations:
- decomposes: epic:kernel-v0-1
- depends_on: story:kpi-composition-genetic-search
scope:
- confidence: inferred
  path: Cargo.lock
- confidence: inferred
  path: Cargo.toml
- confidence: inferred
  path: Taskfile.yml
- confidence: inferred
  path: crates/gatter-cli
- confidence: inferred
  path: crates/gatter-modelspec
- confidence: inferred
  path: spec
revision: 8
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T00:55:04Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"review_outcome":2}}}
- {from: "proposed", to: "active", at: "2026-11-30T08:22:55Z", actor: "human:operator", revision: 7, decided_on: {"recorded":{"review_outcome":2}}}
- {from: "active", to: "implemented", at: "2026-11-30T10:45:27Z", actor: "human:operator", revision: 8, decided_on: {"recorded":{"test_result":1,"review_outcome":2}}}
---
# A learned node lowered to `.mspec`, trained, lifted

Design § 10 story 6, design § 5. Last of the three late stories: it follows
`story:kpi-composition-genetic-search` on the same surfaces (`spec/meta/`, `crates/gatter-cli`)
and waits on the modelspec changes of design § 5.7, which are requested from that repository, not
made here. Per-node training only (Q5).

## What

- Spec first: `tensor<dtype, shape>`, `encode` / `decode` and `learned` in `spec/meta/` and
  `spec/atoms/`, with scenarios; `spec/examples/learned.yaml`, one circuit with one `learned`
  node and one scenario over the trained node.
- `crates/gatter-modelspec` (IO-free): lowering a `learned` node to `.mspec` text with a `train`
  block whose types are the node's port types; lifting from a `.msckpt` manifest and the model
  function's signature, refusing a manifest that does not match; CPU evaluation through
  modelspec's reference interpreter (design § 5.5 A).
- `gatter-cli`: records a node's inputs and target from scenarios as dense files, runs
  `modelspec train` as a subprocess, lifts the checkpoint.

## Acceptance

`task slow` lowers the node of `spec/examples/learned.yaml`, has `modelspec train` train it, lifts
the checkpoint, and the file's scenario over the trained node passes; the run is recorded as
`test_result` evidence on this story.

## Done when

- Lowering is checked in the test step by comparing with a committed `.mspec` file.
- A mismatching manifest is refused with a named word.
- The test step runs the scenario over a committed tiny checkpoint, without `modelspec train`.

## Surfaces

`spec/**`, `crates/gatter-modelspec/**`, `crates/gatter-cli/**`, `Cargo.toml`, `Cargo.lock`,
`Taskfile.yml` (its `slow` task gains the training run).
