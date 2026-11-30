---
format: aep.planning-md/3
id: review-result:plan-design-round-3
kind: review-result
status: active
title: Plan critic design, round 3 (the round-2 fixes)
relations:
- reviews: story:forge-gate
- reviews: story:slice-spec
- reviews: story:behaviour-tree-atoms
- reviews: story:learned-node-modelspec
- reviews: story:kpi-composition-genetic-search
revision: 1
---
needs-revision

story:forge-gate — its body calls `budget-proof` a task "in the `slow` lane" and in the line before says "A `slow` task exists and is empty", so it does not say whether `task slow` runs `budget-proof`. Learned's acceptance runs `task slow`, and the answer decides whether that run also includes `budget-proof`'s 65 s killed test. State that `budget-proof` is its own task and `slow` does not call it. — `.engineering/planning/story/forge-gate.md:53`, `.engineering/planning/story/forge-gate.md:54`

story:kpi-composition-genetic-search — its Done-when puts "a larger search" in the `slow` lane, but its Surfaces omit `Taskfile.yml`, and forge-gate leaves `slow` empty. Only `story:learned-node-modelspec` lists `Taskfile.yml` and says its `slow` task gains work, so kpi's `slow` content has no owner. Either add `Taskfile.yml` (its `slow` task) to kpi's Surfaces, or drop the `slow`-lane sentence. — `.engineering/planning/story/kpi-composition-genetic-search.md:52`, `.engineering/planning/story/kpi-composition-genetic-search.md:57`, `.engineering/planning/story/learned-node-modelspec.md:62`

**What I judged**
- **Round-2 finding:** it is fixed. `story:behaviour-tree-atoms` (revision 5) now has a Surfaces sentence saying it follows `story:core-types-and-atoms` because both edit `crates/gatter-core/**`, `spec/meta/**` and `spec/atoms/**`, and that it reads no type or atom that story adds (`behaviour-tree-atoms.md:37-39`). This is the shared-file reason the finding asked for, so the edge is no longer an unexplained chain.
- **`story:forge-gate`:** the step split and `budget-proof` introduce no cycle and no coupling. `crates/gatter-xtask` is named only in forge-gate. The acceptance reads only what `budget-proof` itself produces. The `slice-spec` edge and the `Taskfile.yml` and `check.yml` surfaces are declared on both sides. The one issue is the `slow` wording above.
- **`story:slice-spec`:** the entity list has 15 names and the count matches. No other story claims a domain entity, and `story:forge-gate` says the ESS pin and install step are slice-spec's. No defect.
- **`story:learned-node-modelspec`:** `Taskfile.yml` is now in its Surfaces and the `slow` task is named. The edge on `story:kpi-composition-genetic-search` is recorded, and the body gives the shared surfaces as the reason. The only open point is the kpi finding above.

**What you read.** Five artifacts in full (`review-result:plan-design-round-2`, `story:behaviour-tree-atoms`, `story:forge-gate`, `story:slice-spec`, `story:learned-node-modelspec`) plus `story:kpi-composition-genetic-search`. I ran `aep plan artifact show`, `relations`, `graph` and `validate` (`valid`), and used `grep` for `slow`, `Taskfile`, `xtask` and entity names across all stories. I walked all 22 ordering edges (11 `decomposes`, 11 `depends_on`), all inside the set. I found no cycle and no edge outside the set. Three `slow`-task reads trace to a producer in the set: forge-gate creates the task, learned records an edge, and kpi has none of its own. Two of those three are recorded by an edge.

**What you could not establish**
- Whether `task slow` is meant to run `#[ignore]` tests. The bodies do not say, so the first finding rests on the wording alone.
- Whether the kpi `slow` sentence was in the story before round 2. The only git commit of the stories is the initial plan commit, and `slice-core.md` and `slice-spec.md` have uncommitted edits, so I marked `origin: undecided`.
- Out of my lane, for acceptance and scope: whether learned's `task slow` run fits the 30-minute job limit.

```findings
- file: .engineering/planning/story/forge-gate.md
  line: 54
  category: design
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "budget-proof is described as 'in the slow lane' while the previous bullet says the slow task exists and is empty, so the body does not say whether task slow runs budget-proof; state that budget-proof is its own task and slow does not call it"
- file: .engineering/planning/story/kpi-composition-genetic-search.md
  line: 52
  category: design
  severity: warning
  verdict: needs-revision
  origin: undecided
  message: "its Done-when puts a larger search in the slow lane but its Surfaces omit Taskfile.yml and forge-gate leaves slow empty, so the content of slow is shared with story:learned-node-modelspec with no recorded owner on kpi's side; add Taskfile.yml (its slow task) to Surfaces or drop the slow-lane sentence"
```
