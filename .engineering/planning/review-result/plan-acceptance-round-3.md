---
format: aep.planning-md/3
id: review-result:plan-acceptance-round-3
kind: review-result
status: active
title: Plan critic acceptance, round 3 (the round-2 fixes)
relations:
- reviews: story:forge-gate
- reviews: story:slice-spec
- reviews: story:behaviour-tree-atoms
- reviews: story:learned-node-modelspec
- reviews: story:kpi-composition-genetic-search
revision: 1
---
needs-revision
story:slice-spec — the acceptance says the 15 entities are "in domain `gatter`", but the names that resolve are `gatter.kernel.<Entity>` and `gatter.<Entity>` is refused, so the sentence does not tell a reader which name to pass — `.engineering/planning/story/slice-spec.md:68`

What the round-2 findings now show:
- **`story:slice-spec`, round-2 finding 1:** fixed in part. The acceptance is now one runnable command. With `ESS_TOOLCHAIN=0.99.22`, `ess specify inspect --path spec gatter.kernel.Port` exits 0. `task spec` loops over all 15 `gatter.kernel.$e` names. Without the pin, the host's 0.99.14 refuses `--path spec`, but the acceptance already says "run with the pinned release". The remaining defect is the domain name above, which the fix introduced.
- **`story:forge-gate`, both round-2 findings:** fixed. The acceptance is one statement: the 60 s kill, shown by `task budget-proof` part (a). The 120 s deadline now has its own Done-when item, "part (b) shows the step deadline failing a step that runs past it". The 60 s limit is held by a test that reads `.config/nextest.toml`. `gatter-xtask budget-proof` judges both parts and `task budget-proof` exists in `Taskfile.yml`. I found no new acceptance defect in this story.

What I read: 3 artifacts (`review-result:plan-acceptance-round-2`, `story:slice-spec`, `story:forge-gate`), each in full through `aep plan artifact show`. I also read `Taskfile.yml`, `.config/nextest.toml`, `spec/ess-inputs.yaml`, `spec/system.yaml`, `crates/gatter-xtask/src/budget_proof.rs` and the git diff of `slice-spec`. I ran `ess specify inspect` on the entity names, with and without `ESS_TOOLCHAIN=0.99.22`. I read the rubric and the acceptance procedure.

What I could not establish:
- I did not run `task budget-proof`. It sleeps 65 s and is a `slow`-lane task.
- I did not run `ess specify inspect` for all 15 entities. I ran `Port` with the pin, and the three names `ComponentKind`, `Port` and `Refusal` without it.
- Out of my lane: none.

```findings
- file: .engineering/planning/story/slice-spec.md
  line: 68
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the acceptance says the 15 entities are 'in domain `gatter`', but the names that resolve are `gatter.kernel.<Entity>` and `gatter.<Entity>` is refused, so the sentence does not tell a reader which name to pass"
```
