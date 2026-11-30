---
format: aep.planning-md/3
id: story:slice-spec
kind: story
status: implemented
title: The vertical slice in spec/
summary: ESS domain of the slice's nouns, the meta-spec, five atoms with scenarios, one example composite with expected results, refusal documents.
relations:
- decomposes: epic:kernel-v0-1
- depends_on: story:forge-gate
scope:
- confidence: inferred
  path: .github/workflows/check.yml
- confidence: inferred
  path: Taskfile.yml
- confidence: inferred
  path: spec
revision: 10
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T00:55:03Z", actor: "human:operator", revision: 7, decided_on: {"recorded":{"review_outcome":6}}}
- {from: "proposed", to: "active", at: "2026-11-30T01:00:26Z", actor: "human:operator", revision: 8, decided_on: {"recorded":{"review_outcome":6}}}
- {from: "active", to: "implemented", at: "2026-11-30T01:41:02Z", actor: "human:operator", revision: 10, decided_on: {"recorded":{"test_result":1,"review_outcome":7}}}
---
# The vertical slice in `spec/`

Design § 10 story 1 and the spec part of the slice (§ 10.1). Spec first: nothing in this story is
code, and no code of the slice is written before it is merged.

## What

- **ESS domain** (`spec/`, ESS inputs, system `gatter`, domain `gatter.kernel`): every noun the slice uses as an entity
  with typed fields and `relations:` entries. The 15 entities: `ComponentKind`, `Port`,
  `PortType`, `Contract`, `Instance`, `Connection`, `Composite`, `Scenario`, `Tick`, `Property`,
  `MutationPoint`, `Variant` (a sparse delta), `Search`, `SearchResultRow`, `Refusal`. A relation whose cardinality is not settled by the design
  carries an `UNMAPPED:` marker and is listed in the story's report.
- **ESS pin**: the ESS release is pinned with `requires:` in the ESS inputs; the `spec` task and
  the `check` job of `.github/workflows/check.yml` both use that release (CI installs it from its
  GitHub release, checked against `SHA256SUMS`).
- **Meta-spec** (`spec/meta/`, `gatter/1`): what a kind declaration is (ports, parameters, state,
  contract, scenarios); the type constructors the slice uses (`bool`, `tri`, `enum`); the search
  limit, 4,096 variants, as a kernel constant. Later stories add their kinds and types here.
- **Atoms** (`spec/atoms/`, one `gatter/1` file each): `and`, `or`, `not` over `bool` and over
  `tri` (Kleene, every input row), `register` (one-tick delay with a declared initial value),
  `fsm` (Mealy: states, guarded transitions, outputs; a Moore machine is a Mealy machine whose
  outputs ignore the input). Each file carries the contract and scenarios, and states what the atom
  does with `absent` (rule T2).
- **Example** (`spec/examples/confirm.yaml`): one composite of at least two gates, a `register`
  and an `fsm`, over `bool` and one `enum`, with:
  - scenarios (tick traces with expected outputs and states);
  - one invariant property that holds and one that does not;
  - expected exploration results: reachable state count, the verdict of each property, and the
    shortest failing trace of the one that fails;
  - two mutation points (an atom's kind among kinds with the same ports, and one connection) and
    the expected `exhaustive` search table: every variant's delta and its verdict (`stillborn`
    with its refusal, `fails-scenarios`, `fails-property`, `passes`), at least one `stillborn` by
    a combinational loop.
- **Refusals** (`spec/refusals/`): one `gatter/1` document per refusal, each naming the command
  that gives it, the refusal word and the instance path: for `check`, a combinational loop (T1),
  a type mismatch (rule 1), two outputs on one input (rule 3), an unknown kind, an unknown port;
  for `explore`, a circuit with a non-finite port; for `search`, a product over 4,096 variants.
  Words follow design § 3.4.
- Where the slice decides something the design left open (`absent` handling, the refusal words),
  the decision is written in the spec file that holds it and listed in the story's report; the
  design document is not edited by this story.
- `Taskfile.yml`: a `spec` task that validates `spec/` with the pinned release, run by `check`.

## Acceptance

`ess specify inspect --path spec <name>`, run with the pinned release, exits 0 for the fully
qualified name `gatter.kernel.<Entity>` of each of the 15 entities above.

## Done when

- `task spec` exits 0, and `task check` runs it; the `check` job runs it with the same release.
- `spec/` holds the 5 atom files, `confirm.yaml` and the 7 refusal documents listed above.
- Every expected result in `confirm.yaml` was worked out by hand from the atom files and is
  written as data, not prose. `story:slice-core`, `story:slice-explore`, `story:slice-variant`
  and `story:slice-cli` check them against code.
- The story's report lists every `UNMAPPED:` marker, every decision of the bullet above, and the
  counts of scenarios, ticks and refusal documents.

## Surfaces

`spec/**`, `Taskfile.yml` (its `spec` task), `.github/workflows/check.yml` (the ESS install step).
Both files come from `story:forge-gate`, which this story depends on.
