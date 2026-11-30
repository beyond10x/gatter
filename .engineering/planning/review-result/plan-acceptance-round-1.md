---
format: aep.planning-md/3
id: review-result:plan-acceptance-round-1
kind: review-result
status: active
title: Plan critic acceptance, round 1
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
epic:kernel-v0-1 — the acceptance joins two independent outcomes with "and" (the four commands print what `spec/` says; every story is `implemented`), so one can hold while the other fails: "`gatter check`, `run`, `explore` and `search` run over the example files in `spec/` and print what `spec/` says they print, and every story above is `implemented`." — epic:kernel-v0-1 body, `## Acceptance`
story:forge-gate — the acceptance joins two outcomes, the planning-only pull request passing without a build and the code pull request running `task check` with the 60 s kill and 120 s bound: "gets a green `check` job without a build, and any other pull request gets a `check` job that runs `task check` with a 60 s per-test kill and a 120 s step bound." — story:forge-gate body, `## Acceptance`
story:forge-gate — the per-test kill that the acceptance promises is shown only by a temporary test that is "reported, not committed", so after the story closes nothing observable remains for the 60 s kill, unlike the committed classify-paths tests — story:forge-gate body, `## Done when`, third bullet
story:slice-spec — the acceptance joins two outcomes, `ess specify validate` exiting 0 and `spec/` holding the listed documents. Validate exits 0 whatever `spec/` holds, so the second outcome carries no check, and "each with the outcome the kernel must produce" cannot be checked — story:slice-spec body, `## Acceptance`; `spec/` does not exist in the tree (`git ls-files`)
story:slice-core — the acceptance joins scenarios passing through `step` and the refusal documents being refused by `check`, two independent outcomes under one "and" — story:slice-core body, `## Acceptance`
story:slice-explore — the acceptance joins the exploration results (count, verdicts, shortest trace) and the non-finite refusal document being refused, two independent outcomes — story:slice-explore body, `## Acceptance`
story:slice-variant — the Done-when item "A product over the limit is refused before any variant is evaluated" names no limit value in the story, in the `spec/` list of `story:slice-spec`, or in the design, so no test can tell a product that is over the limit from one that is not — story:slice-variant body, `## Done when`, second bullet; docs/design/gatter-v0.1.md:437 ("refused over a limit", no number)
story:slice-cli — the acceptance cannot be met as written: it requires `gatter check` over each document in `spec/refusals/` to exit non-zero, but `story:slice-core` says the exploration refusal is excluded from `check` (it is refused by `explore`) — story:slice-cli body, `## Acceptance`, against story:slice-core body, `## Acceptance` ("except the exploration refusal")
story:slice-cli — the acceptance joins the four commands over `confirm.yaml` and the refusal-document check, two independent outcomes under one "and" — story:slice-cli body, `## Acceptance`
story:core-types-and-atoms — the acceptance joins the new atom scenarios passing and the nested-composite refusal with the full instance path, two independent outcomes — story:core-types-and-atoms body, `## Acceptance`
story:core-types-and-atoms — the acceptance says the nested composite "with a fault two levels down is refused", but Done-when says "`gatter run` over the new example exits 0", so "the new example" is either refused or runs clean and the two lines cannot both hold of one document — story:core-types-and-atoms body, `## Acceptance` and `## Done when`, second bullet
story:behaviour-tree-atoms — the acceptance joins the atom scenarios passing through `step` on the compiled `fsm` and the example running from `gatter run`, two independent outcomes — story:behaviour-tree-atoms body, `## Acceptance`
story:learned-node-modelspec — the acceptance requires `modelspec train` to train the node, but Done-when puts the training run in the `slow` lane and tests only a committed checkpoint, so no item says who runs the slow lane or what result closes the story — story:learned-node-modelspec body, `## Done when`, third bullet
story:llm-route-selection-circuit — the acceptance joins `run`/`explore` passing on `llm-route.yaml` and the subscription-credential refusal, two independent outcomes — story:llm-route-selection-circuit body, `## Acceptance`
story:llm-route-selection-circuit — the acceptance cites "a request that would send a subscription credential through an `llm_node`", but no file in `## What` or `## Done when` holds that case (the only example is `llm-route.yaml`, and no refusal document is named), so there is nothing to run `check` over and no word is fixed — story:llm-route-selection-circuit body, `## What`, first bullet
story:kpi-composition-genetic-search — the acceptance joins the side-by-side KPI print and the seeded search's Pareto front, two independent outcomes — story:kpi-composition-genetic-search body, `## Acceptance`
story:kpi-composition-genetic-search — the acceptance names no command for "`gatter` prints each KPI's derived and measured value", and the Pareto front is the one "the test expects", an expectation the story's own test would write instead of `spec/`, as every other story does — story:kpi-composition-genetic-search body, `## Acceptance`

What I read: 12 artifacts (the epic and 11 stories), the whole body of each via `aep plan artifact list` and `aep plan artifact show <id>`; `aep plan artifact kinds` and `aep plan artifact lifecycle story`; `git ls-files`, `Taskfile.yml`, and a grep of `docs/design/gatter-v0.1.md`.

What I could not establish:
- Whether the forge-gate and slice-spec ordering is declared. `story:slice-spec` carries no `depends_on story:forge-gate` although its Surfaces says that story lands first. This is a coupling question for `plan-critic-design` or `plan-critic-parallel-safety`, out of my lane, and it does not set my verdict.
- The start condition for stories 9 to 11 ("start only after stories 1 to 6 are merged and the start is reported") appears in prose, but the stories carry only a `depends_on` on `story:behaviour-tree-atoms`. This is out of my lane.
- Whether `ess specify validate` accepts an empty `spec/` was not run, since the verb was outside the read-only commands.

```findings
- file: .engineering/planning/epic/kernel-v0-1.md
  line: 0
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the acceptance joins two independent outcomes with 'and' (the four commands print what spec/ says; every story is implemented), so one can hold while the other fails"
- file: story:forge-gate (## Acceptance)
  category: acceptance
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "the acceptance joins two outcomes, the planning-only pull request passing without a build and the code pull request running task check with the 60 s kill and 120 s bound"
- file: story:forge-gate (## Done when, third bullet)
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the 60 s per-test kill is shown only by a temporary test that is reported and not committed, so nothing observable remains for it once the story closes"
- file: story:slice-spec (## Acceptance)
  category: acceptance
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "the acceptance joins ess validate exiting 0 and spec/ holding the listed documents; validate says nothing about the second, and 'each with the outcome the kernel must produce' cannot be checked"
- file: story:slice-core (## Acceptance)
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the acceptance joins scenarios passing through step and the refusal documents being refused by check, two independent outcomes under one 'and'"
- file: story:slice-explore (## Acceptance)
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the acceptance joins the exploration results and the non-finite refusal document being refused, two independent outcomes"
- file: story:slice-variant (## Done when, second bullet)
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the Done-when item 'A product over the limit is refused before any variant is evaluated' names no limit value in the story, in the slice-spec list, or in the design, so no test can tell a product over the limit from one under it"
- file: story:slice-cli (## Acceptance)
  category: acceptance
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "the acceptance requires gatter check over each document in spec/refusals/ to exit non-zero, but story:slice-core excludes the exploration refusal from check, so the acceptance cannot be met as written"
- file: story:slice-cli (## Acceptance)
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the acceptance joins the four commands over confirm.yaml and the refusal-document check, two independent outcomes under one 'and'"
- file: story:core-types-and-atoms (## Acceptance)
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the acceptance joins the new atom scenarios passing and the nested-composite refusal with the full instance path, two independent outcomes"
- file: story:core-types-and-atoms (## Acceptance and ## Done when)
  category: acceptance
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "the acceptance says the nested composite with a fault two levels down is refused, but Done-when says gatter run over the new example exits 0, so the two lines cannot both hold of one document"
- file: story:behaviour-tree-atoms (## Acceptance)
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the acceptance joins the atom scenarios passing through step on the compiled fsm and the example running from gatter run, two independent outcomes"
- file: story:learned-node-modelspec (## Done when, third bullet)
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the acceptance requires modelspec train to train the node, but Done-when puts the training run in the slow lane and tests only a committed checkpoint, so no item says who runs the slow lane or what result closes the story"
- file: story:llm-route-selection-circuit (## Acceptance)
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the acceptance joins run/explore passing on llm-route.yaml and the subscription-credential refusal, two independent outcomes"
- file: story:llm-route-selection-circuit (## What, first bullet)
  category: acceptance
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "the acceptance cites a request that would send a subscription credential through an llm_node, but no file in What or Done-when holds that case and no refusal word is fixed, so there is nothing to run check over"
- file: story:kpi-composition-genetic-search (## Acceptance)
  category: acceptance
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the acceptance joins the side-by-side KPI print and the seeded search's Pareto front, two independent outcomes"
- file: story:kpi-composition-genetic-search (## Acceptance)
  category: acceptance
  severity: blocker
  verdict: needs-revision
  origin: introduced
  message: "the acceptance names no command for 'gatter prints each KPI's derived and measured value', and the Pareto front is the one 'the test expects' rather than one spec/ states, so the story's own test would write the expectation"
```
