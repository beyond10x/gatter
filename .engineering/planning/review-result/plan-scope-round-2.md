---
format: aep.planning-md/3
id: review-result:plan-scope-round-2
kind: review-result
status: active
title: Plan critic scope, round 2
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

- story:slice-spec — the `scope` still lists `docs/design/gatter-v0.1.md` although the revised body now says "the design document is not edited by this story" and its Surfaces section names only `spec/**`, `Taskfile.yml` and `check.yml`. This is the unfinished part of round-1's finding: the bullet was fixed and the scope entry was not. Drop that scope path so the plan does not claim the design as a surface. — `.engineering/planning/story/slice-spec.md:17`

**What I read:** 12 artifacts. I ran `aep plan artifact list`, `show` on the epic and on all 11 stories, `show review-result:plan-scope-round-1`, and `graph`. I also read design § 3.1-3.8, § 7.1-7.4, § 8, § 9, § 9.1, § 10 and § 10.1, and `critic-rubric.md`.

**Coverage count:** I extracted 17 promises and traced all 17 to a story.
- The epic's 11 decomposition items carry 8 of the design § 10 stories plus Q1 and Q5.
- Q4 is named out of scope by the epic, so it is a named omission, not a gap.
- The 5 slice layers of § 10.1 each have a story: spec, core, explore, variant, cli.
- Epic Acceptance ("every document in `spec/examples/` gives, through the `gatter` commands it names, the results it states") is covered by `confirm`, `nested`, `behaviour-tree`, `llm-route`, `kpi` and `learned`.
- Round-1's other residue is fixed:
  - The epic now says stories 9 to 11 start after "stories 1 to 8", which matches the graph.
  - slice-core records the rule-2 obligation, and design § 3.4 requires that.
  - The `slice-spec` design-edit bullet now says the design is not edited.

**What I could not establish:**
- The epic orders the late stories 10, 11, 9, while design § 10.1 says "then stories 6, 7 and 8". The epic gives its reason (design § 5.7, modelspec changes). I treated it as a stated sequencing decision, not scope. Ordering is the design critic's lane.
- `gatter kpi` and `search --genetic --seed` are CLI surfaces the design does not name. Design § 7.4 and the epic's Acceptance require derived and measured KPIs to be shown, so I did not call them reach.
- slice-spec chooses 4,096 as the search limit. Design § 7.3 says only "refused over a limit". I read the number as an allowed choice, since the story states it as a kernel constant in the meta-spec.

```findings
- file: .engineering/planning/story/slice-spec.md
  line: 17
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the scope still lists docs/design/gatter-v0.1.md although the revised body says the design document is not edited by this story and its Surfaces section does not name it; drop that scope path"
```
