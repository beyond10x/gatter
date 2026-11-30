---
format: aep.planning-md/3
id: review-result:plan-design-round-1
kind: review-result
status: active
title: Plan critic design, round 1
relations:
- reviews: epic:kernel-v0-1
- reviews: story:forge-gate
- reviews: story:slice-spec
- reviews: story:slice-core
- reviews: story:slice-explore
- reviews: story:slice-variant
- reviews: story:slice-cli
- reviews: story:core-types-and-atoms
- reviews: story:behaviour-tree-atoms
- reviews: story:learned-node-modelspec
- reviews: story:llm-route-selection-circuit
- reviews: story:kpi-composition-genetic-search
revision: 1
---
needs-revision

story:slice-spec — its acceptance and its `spec` task validate with "the pinned `ess` release" and are run by `check`, which `story:forge-gate` creates, and its Surfaces line says "`story:forge-gate` lands first", yet no `depends_on` edge runs from it to `story:forge-gate`, so `aep plan artifact waves` puts the two side by side. The fix is a `depends_on story:forge-gate` edge on slice-spec. — .engineering/planning/story/slice-spec.md:52, .engineering/planning/story/slice-spec.md:59, .engineering/planning/story/slice-spec.md:72, .engineering/planning/story/forge-gate.md:50, .engineering/planning/story/forge-gate.md:85 (`aep plan artifact graph` shows only `slice-core` depending on `slice-spec` and `forge-gate`)

**What you read.** All 12 artifacts, whole bodies, with `aep plan artifact list`, `relations`, `graph` and `show <id>`. I also read the critic rubric and design § 10 and § 10.1. `aep plan artifact validate` printed `valid`. I walked all 15 declared edges (11 `decomposes`, 11 `depends_on` minus none outside the set). There are 11 `depends_on` edges and 11 `decomposes` edges, which is 22, not 15. The graph has no edges to artifacts outside the set. It has no cycle. The only graph-wide reading is a chain: forge-gate and slice-spec feed slice-core, then slice-explore, slice-variant, slice-cli, core-types-and-atoms and behaviour-tree-atoms. It then fans out to the three later stories. I traced 15 acceptance reads to a producer in the set, and an edge records 14 of them. Most of the 14 are recorded through a transitive path rather than a direct edge. The 15th is the pin read by slice-spec, listed above.

**What you could not establish.**
- Whether core-types-and-atoms and behaviour-tree-atoms need their serial order for a code reason. Their edges have no reason written beside them. The order matches design § 10.1 ("Behind the slice, in order") and both stories touch `crates/gatter-core` and `spec/meta`, so I did not report a chain.
- Out of my lane, for parallel-safety: kpi-composition-genetic-search, learned-node-modelspec and llm-route-selection-circuit have no edges among them. Pairs of them touch `crates/gatter-cli`, `crates/gatter-core`, `spec/meta` and `Cargo.toml`.
- Out of my lane, for parallel-safety: slice-explore and slice-variant both edit `crates/gatter-core/tests`.
- Unease, not a finding: the slice is cut by crate, so no item runs end to end before slice-cli. Each layer is checked on its own against data in `spec/`, and design § 10.1 asks for this cut.

```findings
- file: .engineering/planning/story/slice-spec.md
  line: 52
  category: design
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "its acceptance and `spec` task validate with the pinned `ess` release and run under `check`, which story:forge-gate creates, and its Surfaces line says forge-gate lands first, yet no depends_on edge runs from story:slice-spec to story:forge-gate (aep plan artifact graph), so waves puts the two side by side; add depends_on story:forge-gate"
```
