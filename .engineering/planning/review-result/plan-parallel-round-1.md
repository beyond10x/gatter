---
format: aep.planning-md/3
id: review-result:plan-parallel-round-1
kind: review-result
status: active
title: Plan critic parallel, round 1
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

story:slice-spec — its acceptance and done-when read the pinned `ess` release and the `check` task that `story:forge-gate` creates, and there is no `depends_on` edge from `story:slice-spec` to `story:forge-gate`. Only the prose "lands first" orders them, and `aep plan artifact waves` separates them only through the inferred `Taskfile.yml` collision. Remedy: add the edge, or merge the two stories (cited) — .engineering/planning/story/slice-spec.md:59, .engineering/planning/story/slice-spec.md:64, .engineering/planning/story/forge-gate.md:50

story:kpi-composition-genetic-search — it collides with `story:learned-node-modelspec` on `spec/**` and `crates/gatter-cli/**`, and with `story:llm-route-selection-circuit` on `spec/**` and `crates/gatter-core/**` (all cited). Each of the three depends only on `story:behaviour-tree-atoms`, none of the three bodies mentions another, and no edge orders them. The waves put them in waves 9 to 11 only through the inferred collisions. Remedy: add ordering edges that record the shared surface as their reason, or split `spec/` so they no longer share it, for example by naming the exact `spec/meta/` files each one edits — .engineering/planning/story/kpi-composition-genetic-search.md:50-52, .engineering/planning/story/learned-node-modelspec.md:52-54, .engineering/planning/story/llm-route-selection-circuit.md:47-49

story:learned-node-modelspec — it collides with `story:llm-route-selection-circuit` on `spec/**` (both add kinds to `spec/meta/` and `spec/atoms/`) and with `story:kpi-composition-genetic-search` on `crates/gatter-cli/**`. Neither body says so, and no edge orders the three. Same two remedies: an ordering edge or a split surface — .engineering/planning/story/learned-node-modelspec.md:52-54, .engineering/planning/story/llm-route-selection-circuit.md:47-49

story:forge-gate — the ESS pin has two possible homes, "`requires:` of the ESS inputs, or one pin file". The first lands in `spec/`, which `story:slice-spec` creates. The second is a path that no Surfaces entry lists. Either way the body does not name where the pin lands, so its collision with `story:slice-spec` is not fully stated. The body should pick one location and list it in Surfaces (cited; `spec/` does not exist yet) — .engineering/planning/story/forge-gate.md:50-51, .engineering/planning/story/forge-gate.md:81-85

What I read: 11 stories plus the epic. Commands: `aep plan artifact list`, `waves --kind story`, `relations`, `graph`, and `show` on each story, plus `grep` and `sed` on the story files.

Surfaces: all 11 are cited, because each body has a Surfaces section. 0 are inferred and 0 could not be placed. The CLI types every scope entry as inferred. I traced 11 acceptance reads to a producer in the set. 10 are recorded by a direct `depends_on` edge. The 11th is the `story:slice-spec` read of the `story:forge-gate` pin and `check` task, which has no edge. Reads of `spec/`, `step` and `gatter run` by the later stories are covered by the linear `depends_on` chain (`slice-core`, `slice-explore`, `slice-variant`, `slice-cli`, `core-types-and-atoms`, `behaviour-tree-atoms`).

What I could not establish: the `spec/meta/` file layout and the `gatter-*` crates do not exist yet. Whether the three leaf stories edit the same `spec/meta/` file is therefore unknown. The `modelspec train` external tool is outside the set. Out of my lane: none.

```findings
- file: .engineering/planning/story/slice-spec.md
  line: 59
  category: parallel-safety
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "story:slice-spec acceptance and done-when read the pinned ess release and the check task that story:forge-gate creates (forge-gate.md:50), and no depends_on edge runs from slice-spec to forge-gate; add the edge or merge the two stories"
- file: .engineering/planning/story/kpi-composition-genetic-search.md
  line: 52
  category: parallel-safety
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "collides with story:learned-node-modelspec on spec/** and crates/gatter-cli/** and with story:llm-route-selection-circuit on spec/** and crates/gatter-core/** (all cited); no body names the others and no edge orders the three, which each depend only on behaviour-tree-atoms; add ordering edges recording the shared surface or split spec/ so they no longer share it"
- file: .engineering/planning/story/learned-node-modelspec.md
  line: 54
  category: parallel-safety
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "collides with story:llm-route-selection-circuit on spec/** and with story:kpi-composition-genetic-search on crates/gatter-cli/** (cited); neither body says so and no edge orders them; add an ordering edge recording the shared surface or split the surface"
- file: .engineering/planning/story/forge-gate.md
  line: 50
  category: parallel-safety
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the ESS pin location is left open between requires: of the ESS inputs (in spec/, which story:slice-spec creates) and an unnamed pin file absent from Surfaces, so the surface shared with slice-spec is not fully stated; pick one location and list it in Surfaces (cited; spec/ does not exist yet)"
```
