---
format: aep.planning-md/3
id: story:slice-variant
kind: story
status: implemented
title: Variants and exhaustive search over the slice
summary: Mutation points, sparse deltas, exhaustive search, stillborn record, host executor trait.
relations:
- decomposes: epic:kernel-v0-1
- depends_on: story:slice-explore
scope:
- confidence: inferred
  path: Cargo.lock
- confidence: inferred
  path: Cargo.toml
- confidence: inferred
  path: crates/gatter-core/tests
- confidence: inferred
  path: crates/gatter-variant
revision: 6
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T00:55:03Z", actor: "human:operator", revision: 4, decided_on: {"recorded":{"review_outcome":1}}}
- {from: "proposed", to: "active", at: "2026-11-30T02:02:19Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":1}}}
- {from: "active", to: "implemented", at: "2026-11-30T02:57:47Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"test_result":1,"review_outcome":1}}}
---
# Variants and `exhaustive` search over the slice

Design § 10 story 5 over the slice example.

## What

- `crates/gatter-variant` (IO-free, depends on `gatter-core` and `gatter-explore`): mutation
  points over an atom's kind (among kinds with the same ports) and over one connection; a variant
  as the base circuit plus a sparse delta; the `exhaustive` search over every combination,
  stating the product size first and refusing a product over the limit the meta-spec states
  (4,096 variants); every variant gets a verdict: `stillborn` with the `check` refusal,
  `fails-scenarios`, `fails-property`, `passes`.
- Parallelism only through an executor trait the host provides; the crate ships a sequential one.
- The boundary test covers this crate.

## Acceptance

The `exhaustive` search over `spec/examples/confirm.yaml` returns the table of deltas and verdicts
that the file states, including the `stillborn` variant with its combinational-loop refusal.

## Done when

- The table is the same with the sequential executor and with a test executor that runs the
  batch in reverse order.
- The search refusal document (a product of more than 4,096 variants) is refused with its word
  before any variant is evaluated.
- The search test of the example runs under 5 s; `task check` exits 0.

## Out of scope

Shared evaluation by digest (design § 7.2), `fit` search, KPIs
(`story:kpi-composition-genetic-search`).

## Surfaces

`crates/gatter-variant/**`, `Cargo.toml` (workspace members), `Cargo.lock`, the boundary test's
crate list in `crates/gatter-core/tests/`.
