---
format: aep.planning-md/3
id: review-result:plan-parallel-round-3
kind: review-result
status: active
title: Plan critic parallel, round 3 (the round-2 fixes)
relations:
- reviews: story:forge-gate
- reviews: story:slice-spec
- reviews: story:behaviour-tree-atoms
- reviews: story:learned-node-modelspec
- reviews: story:kpi-composition-genetic-search
revision: 1
---
approve

**What I read:** 11 stories (the 4 named in full, the other 7 for scope, edges and surfaces), through `aep plan artifact show` for each, `aep plan artifact graph` and `aep plan artifact waves --kind story`. I also read the critic procedure and rubric.

**Ordering:** the `depends_on` edges form one chain from `story:forge-gate` to `story:learned-node-modelspec`. They run slice-spec, slice-core, slice-explore, slice-variant, slice-cli, core-types-and-atoms, behaviour-tree-atoms, llm-route-selection-circuit, kpi-composition-genetic-search, learned-node-modelspec. Every shared surface the waves tool lists for the four stories is ordered at least transitively:
- **forge-gate and slice-spec** (`Taskfile.yml`, `.github/workflows/check.yml`): a direct edge, and both bodies name it. forge-gate's Surfaces says slice-spec "later edits `Taskfile.yml` and `check.yml`". slice-spec's Surfaces says both files "come from `story:forge-gate`".
- **forge-gate and learned-node-modelspec** (`Cargo.toml`, `Cargo.lock`, `Taskfile.yml`): ordered through the chain. learned-node-modelspec's Surfaces names all three, and says its `slow` task "gains the training run" on top of the empty one forge-gate creates.
- **slice-spec and behaviour-tree-atoms** (`spec`): ordered through the chain. slice-spec says "Later stories add their kinds and types here", and behaviour-tree-atoms names `spec/meta/**` and `spec/atoms/**`.
- **behaviour-tree-atoms and the slice stories** (`crates/gatter-core`, `crates/gatter-core/tests`): ordered through the chain, and its Surfaces names `crates/gatter-core/**`.
- **learned-node-modelspec and slice-cli** (`crates/gatter-cli`): ordered through the chain. The body names the surface and says it "follows `story:kpi-composition-genetic-search` on the same surfaces".

**Reads of a producer:** I traced 6 acceptance or done-when reads to a producer in the set, and 6 are ordered by `depends_on`, all transitively. Among those 6, `gatter run` is produced by slice-cli, `step` and `fsm` by slice-core and the spec atoms, and the `slow` task by forge-gate.

**Counts:** every surface rests on the tool's inferred scope, so I cite no `Surfaces` section as a written answer. I did check each against the bodies' Surfaces sections. All 4 stories are placed from their bodies' Surfaces sections. None is unplaceable.

**Could not establish:** none. Whether the chain should be this serial is the design critic's lane, and it does not set my verdict.

```findings
[]
```
