---
format: aep.planning-md/3
id: story:kpi-composition-genetic-search
kind: story
status: implemented
title: KPIs, their composition, and a genetic search
summary: 'Design story 8: derived and measured KPIs side by side; a seeded genetic search over sparse deltas.'
relations:
- decomposes: epic:kernel-v0-1
- depends_on: story:llm-route-selection-circuit
scope:
- confidence: inferred
  path: Taskfile.yml
- confidence: inferred
  path: crates/gatter-cli
- confidence: inferred
  path: crates/gatter-core
- confidence: inferred
  path: crates/gatter-variant
- confidence: inferred
  path: spec
revision: 8
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T00:55:04Z", actor: "human:operator", revision: 4, decided_on: {"recorded":{"review_outcome":2}}}
- {from: "proposed", to: "active", at: "2026-11-30T06:33:01Z", actor: "human:operator", revision: 7, decided_on: {"recorded":{"review_outcome":3}}}
- {from: "active", to: "implemented", at: "2026-11-30T08:22:54Z", actor: "human:operator", revision: 8, decided_on: {"recorded":{"test_result":1,"review_outcome":3}}}
---
# KPIs, their composition, and a genetic search

Design § 10 story 8, design § 7.4. Follows `story:llm-route-selection-circuit` on the same
surfaces (`spec/meta/`, `crates/gatter-core`).

## What

- Spec first: KPI declarations in contracts (name, unit, `better: lower | higher`, bounds, the
  composition rule) in `spec/meta/`; `spec/examples/kpi.yaml`, one composite with declared KPIs,
  their expected derived and measured values, and the expected Pareto front of a seeded genetic
  search over its mutation points.
- Derived KPIs by the rules of design § 7.4 (series, parallel, `fallback`, `mux` expectation);
  measured KPIs from scenarios; both kept side by side, a gap beyond the declared tolerance
  reported as a finding.
- `gatter kpi <file>` prints each KPI's derived and measured value.
- A genetic search in `gatter-variant` (crossover at disjoint mutation points, mutation of one
  point, stillborn children), seeded; `gatter search --genetic --seed <n> <file>` prints the
  Pareto front.

## Acceptance

`gatter kpi spec/examples/kpi.yaml` prints each KPI's derived and measured value as the file
states them.

## Done when

- `gatter search --genetic` over `spec/examples/kpi.yaml` with the file's seed prints the Pareto
  front the file states, the same with 1 and 4 threads.
- The search test runs under 10 s; a larger search is added to the `slow` task of `Taskfile.yml`.
- `task check` exits 0 within the test budget.

## Surfaces

`spec/**`, `crates/gatter-core/**`, `crates/gatter-variant/**`, `crates/gatter-cli/**`, `Taskfile.yml` (its `slow` task).
`story:learned-node-modelspec` follows it on the same surfaces.
