---
format: aep.planning-md/3
id: review-result:plan-scope-round-3
kind: review-result
status: active
title: Plan critic scope, round 3 (the round-2 fixes)
relations:
- reviews: story:forge-gate
- reviews: story:slice-spec
- reviews: story:behaviour-tree-atoms
- reviews: story:learned-node-modelspec
- reviews: story:kpi-composition-genetic-search
revision: 1
---
approve

I found nothing to report against the round-2 finding or the round-2 fixes.

- `story:slice-spec` now has `scope` of `.github/workflows/check.yml`, `Taskfile.yml` and `spec`. `docs/design/gatter-v0.1.md` is gone from it, matching "the design document is not edited by this story" and its Surfaces section. The round-2 finding is fixed.
- `story:forge-gate` drafts nothing beyond what the epic and the repository's `AGENTS.md` ask for.
  - The epic's item 1 asks for "the gate and the CI job every later story is held to". The `gatter-xtask test` step with its 120 s deadline and ten-slowest print, the `budget-proof` task, the empty `slow` task and `classify-paths` all serve that item.
  - The repository's `AGENTS.md` (lines 22, 25, 38, 42-43) already names the xtask crate, the test step and `budget-proof`.
  - Nothing the epic promises is dropped.
- `story:slice-spec` traces to design § 10 story 1 and § 10.1 (spec layer). It names all five atoms and `confirm.yaml`, plus the expected check, exploration and search results. It also covers refusal documents for `check`, `explore` and `search`.
  - The `explore` refusal traces to design line 104 (a non-finite port) and the `search` refusal to design line 441 (refused over a limit).
  - The ESS pin is needed by the `check` job and is the epic's ESS-domain requirement.
- `story:behaviour-tree-atoms` matches design § 10 story 3 and § 3.5. Atoms, statuses, the compile to `fsm`, and one composite with scenarios are all present, and nothing extra.
- `story:learned-node-modelspec` matches design § 10 story 6 and § 5.
  - Lowering with a `train` block follows § 5.3, the manifest refusal follows § 5.4, and CPU evaluation follows § 5.5 A.
  - The `gatter-modelspec` and `gatter-cli` crates are named in design lines 498 and 500.
  - The committed `.mspec` and checkpoint, and the `slow` training run, are the test-budget form from `AGENTS.md`.

**What I read:** 6 artifacts and 1 design section. I ran `aep plan artifact show` on `review-result:plan-scope-round-2`, `epic:kernel-v0-1` and the four stories, and `aep plan artifact graph`. I also read design § 3.5-3.8, § 5, § 7, § 10 and § 10.1, `AGENTS.md` and both critic rubric files.

**What I could not establish:**
- `story:learned-node-modelspec` says "lifting from a `.msckpt` manifest and the model function's signature". It does not say the lift derives the contract (port types, `schema_hash`) and pins weights by digest, as design § 5.4 does. I read "lift" as that definition, so I did not count it as a narrowing.
- Whether `budget-proof` and `--deadline` are wanted at all is a design question, and it is not my lane.

```findings
[]
```
