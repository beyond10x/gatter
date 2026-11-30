---
format: aep.planning-md/3
id: review-result:plan-acceptance-round-2
kind: review-result
status: active
title: Plan critic acceptance, round 2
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
story:slice-spec — the acceptance cannot be run as written: it has `ess specify inspect` "list an entity for each of the 15 nouns", but `inspect` takes one `<NAME>` (a fully qualified declaration name) and lists nothing, and the story fixes no entity names to pass it: "`ess specify inspect`, run with the pinned release over the validated model in `spec/`, lists an entity for each of the 15 nouns above." — story:slice-spec body, `## Acceptance`; `ess specify inspect --help` (`Usage: ess specify inspect [OPTIONS] <NAME>`)
story:forge-gate — the acceptance still joins two independent outcomes, the 60 s per-test kill and the failure of a step over 120 s, so one can hold while the other fails: "`task check` kills a test that runs past 60 s and fails a test step that runs past 120 s, locally and in the `check` job." — story:forge-gate body, `## Acceptance`
story:forge-gate — the 120 s step failure that the acceptance promises has no Done-when item: the four bullets check the nextest config, the path classifier, a green `task check` and the green `check` job. Nothing makes a step over 120 s fail, locally or in CI, and the 60 s kill is shown only by reading `.config/nextest.toml` — story:forge-gate body, `## Done when`, bullets 1 to 4

Round 1 comparison:
- Fixed in this round: the epic, slice-core, slice-explore, slice-cli, core-types-and-atoms, behaviour-tree-atoms, llm-route-selection-circuit and kpi-composition-genetic-search each now carry one outcome. The 4,096 limit is named in slice-spec and slice-variant. The slice-cli and slice-core refusal contradiction, the nested-fault contradiction, and the missing refusal document in llm-route are gone. kpi names the `gatter kpi` command.
- Partly fixed: forge-gate now has one sentence, but it still holds two outcomes. The temporary test is gone, and a config-reading test took its place.
- Not fixed: slice-spec's acceptance is now a single statement, but it cannot be run (finding 1).

What I read: 12 artifacts, the epic, the 11 stories and `review-result:plan-acceptance-round-1`, each in full through `aep plan artifact list` and `aep plan artifact show <id>`. I also ran `ess specify --help` and `ess specify inspect --help`, and read the rubric and the acceptance procedure.

What I could not establish:
- Out of my lane and not setting the verdict: `story:learned-node-modelspec` has an acceptance that runs `task slow`, but its Surfaces omit `Taskfile.yml`, and `story:forge-gate` makes `slow` an empty task. That is a surface or scope question. The same story's `modelspec train` depends on changes in another repository (design § 5.7).
- Unease, not a finding: `story:slice-cli` says `check` over `confirm.yaml` prints "results equal to what the file states". `story:slice-spec` lists no `check` result in `confirm.yaml`, so for `check` only the exit 0 is checkable.
- I did not check whether the `learned` slow run fits the 30-minute job limit.

```findings
- file: story:slice-spec (## Acceptance)
  category: acceptance
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "the acceptance cannot be run as written: it has `ess specify inspect` list an entity for each of the 15 nouns, but inspect takes one fully qualified NAME and lists nothing, and the story fixes no entity names to pass it"
- file: story:forge-gate (## Acceptance)
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the acceptance still joins two independent outcomes, the 60 s per-test kill and the failure of a step over 120 s, so one can hold while the other fails"
- file: story:forge-gate (## Done when)
  category: acceptance
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "the 120 s step failure that the acceptance promises has no Done-when item, and the 60 s kill is shown only by reading .config/nextest.toml, so neither is observed behaviour"
```
