---
format: aep.planning-md/3
id: review-result:plan-design-round-2
kind: review-result
status: active
title: Plan critic design, round 2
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

story:behaviour-tree-atoms — its `depends_on story:core-types-and-atoms` edge has no reason beside it, and with that edge the 11 stories form one total queue. Add a Surfaces sentence saying it follows `story:core-types-and-atoms` because both edit `crates/gatter-core/**`, `spec/meta/**` and `spec/atoms/**`. The alternative is to drop the edge, and then the two run side by side only if those surfaces are split. Nothing in its body says it reads a type or atom that `story:core-types-and-atoms` adds. — `.engineering/planning/story/behaviour-tree-atoms.md:41` (nothing under `## Surfaces` or `## What` states the order), `.engineering/planning/story/core-types-and-atoms.md:57`, `.engineering/planning/epic/kernel-v0-1.md:34` (`aep plan artifact graph`)

**What you read.** All 12 non-review artifacts: the epic and 11 stories, whole bodies. I also read `review-result:plan-design-round-1`, the critic rubric and design § 8, § 10 and § 10.1.
- Commands: `aep plan artifact list`, `graph`, `relations` and `validate` (`valid`), plus `show <id>` for each.
- Graph: I walked 22 declared edges (11 `decomposes`, 11 `depends_on`, all inside the set), and the 48 `reviews` edges are not ordering edges. I found no cycle and no edge to an artifact outside the set.
- Reads traced: 14 acceptance and Done-when reads trace to a producer in the set, and an edge records all 14, directly or through the chain. The reads are:
  - `slice-core` reads `spec/atoms/` and `confirm.yaml`.
  - `slice-explore`, `slice-variant` and `slice-cli` read `confirm.yaml` and the refusal documents.
  - `core-types-and-atoms`, `behaviour-tree-atoms` and `llm-route` read `gatter run`, `check` and `explore` from `slice-cli`.
  - `kpi` and `learned` read `gatter-variant`, `gatter-cli` and the `slow` task.
- Round 1: the finding on `story:slice-spec` is fixed. The edge `story:slice-spec -> story:forge-gate depends_on` is now in the graph, and the story is at revision 4.

**What you could not establish.**
- Whether `behaviour-tree-atoms` needs `core-types-and-atoms` for a code reason. The bodies are silent, and design § 10.1 only says "in order".
- Out of my lane, for the scope critic: the epic runs the late stories as 10, 11, 9 (llm-route, kpi, learned), while design § 10.1 says "then stories 6, 7 and 8". The epic gives its reason at `kernel-v0-1.md` in the Decomposition section.
- Out of my lane, for parallel-safety: `slice-explore` and `slice-variant` both edit the boundary test's crate list in `crates/gatter-core/tests/`. An edge already orders them.

```findings
- file: .engineering/planning/story/behaviour-tree-atoms.md
  line: 41
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "its depends_on story:core-types-and-atoms edge has no reason written beside it and, with it, the 11 stories form one total queue; the body should state that it follows because both edit crates/gatter-core, spec/meta and spec/atoms, or the shared surface should be split and the edge dropped"
```
