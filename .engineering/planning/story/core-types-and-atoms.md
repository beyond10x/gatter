---
format: aep.planning-md/3
id: story:core-types-and-atoms
kind: story
status: implemented
title: The remaining types and atoms, and nested composites
summary: 'Rest of design story 2: types of 3.2, atoms of 3.5, nested composites with instance paths.'
relations:
- decomposes: epic:kernel-v0-1
- depends_on: story:slice-cli
scope:
- confidence: inferred
  path: crates/gatter-core
- confidence: inferred
  path: crates/gatter-explore
- confidence: inferred
  path: spec
revision: 6
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T00:55:03Z", actor: "human:operator", revision: 4, decided_on: {"recorded":{"review_outcome":1}}}
- {from: "proposed", to: "active", at: "2026-11-30T02:57:47Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":1}}}
- {from: "active", to: "implemented", at: "2026-11-30T04:44:10Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"test_result":1,"review_outcome":1}}}
---
# The remaining types and atoms, and nested composites

The rest of design § 10 story 2, behind the slice. Spec first: the type constructors and atom
kinds are added to `spec/meta/` and `spec/atoms/` with their scenarios before the code.

## What

- Types (design § 3.2): `int<lo..hi>`, `bits<n>`, `record{...}`, `option<T>`, `list<T, max>`,
  `text`, `bytes`; compatibility rule 1 over each (range inside range, enum subset, record with
  every required field).
- Combinational atoms (design § 3.5): `xor`, `mux`, `compare`, `map`, `pack` / `unpack`, `merge`.
- Sequential atoms: `counter`, `timer` (ticks only).
- Composites nested in composites, with refusals naming the full instance path
  (`router/filter/and#2.in[1]`, design § 3.6).
- Exploration and search accept the new finite types; `text`, `bytes` and `list` make a circuit
  non-finite.
- Two documents: `spec/examples/nested.yaml` (composites nested two levels, with scenarios) and
  `spec/refusals/nested-fault.yaml` (the same shape with a fault two levels down, naming its word
  and full instance path).

## Acceptance

Every scenario of the new atom files in `spec/atoms/` passes through `step`.

## Done when

- `gatter run spec/examples/nested.yaml` exits 0.
- `gatter check spec/refusals/nested-fault.yaml` exits non-zero with the word and full instance
  path the file names.
- One refusal document per new compatibility case in `spec/refusals/`, each refused with its word.
- `task check` exits 0 within the test budget.

## Out of scope

`tensor` and `encode` / `decode` (`story:learned-node-modelspec`); `schema<id>` and rule 2 (not
filed in this epic).

## Surfaces

`spec/meta/**`, `spec/atoms/**`, `spec/examples/**`, `spec/refusals/**`, `crates/gatter-core/**`,
`crates/gatter-explore/**`.
