---
format: aep.planning-md/3
id: review-result:plan-scope-round-1
kind: review-result
status: active
title: Plan critic scope, round 1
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

- story:slice-spec — the body amends design § 3.5 and § 9.1 ("amended where the slice decides something the design left open"), which neither the epic nor design § 10 or § 10.1 asks for, and § 9.1 is the record of the owner's decisions on Q1, Q4 and Q5. Drop the bullet, or have the story report each open point to the operator instead of editing the design — `.engineering/planning/story/slice-spec.md:54`, against `docs/design/gatter-v0.1.md:521` (§ 9.1) and `.engineering/planning/epic/kernel-v0-1.md:12-14` (the Source section, which cites § 9.1 only as decided input).

**What I read:** 12 artifacts, with the commands `aep plan artifact list`, `show epic:kernel-v0-1`, `show` on each of the 11 stories, `graph`, `relations` and `kinds`. I also read design § 3.1-3.8, § 4, § 5.2-5.7, § 6.6, § 7.1-7.4, § 8, § 9.1, § 10 and § 10.1.

**Coverage count (part 3):** I extracted 16 promises from the epic and the design and traced 16 to a story.
- Design § 10 stories 1 to 8 and Q1, Q4, Q5 give 11 promises. They map to the stories as follows:
  - story 1: slice-spec
  - story 2: slice-core and core-types-and-atoms
  - story 3: behaviour-tree-atoms
  - story 4: slice-explore
  - story 5: slice-variant
  - story 6: learned-node-modelspec
  - story 7: llm-route-selection-circuit
  - story 8: kpi-composition-genetic-search
  - Q1: the `format` refusal in slice-core
  - Q5: the per-node training in learned-node-modelspec
  - Q4: named out of scope in the epic
- § 10.1 gives 5 slice layers, each with its own story: spec, core, explore, variant and cli.
- Q4's enumeration and obligations are not claimed by any story. The epic names that exclusion at `kernel-v0-1.md` ("Out of scope"), so it is a named omission, not a gap.

**What I could not establish:**
- Fsm: § 3.5 says "Mealy or Moore" (`gatter-v0.1.md:145`) and slice-spec writes "Mealy" only. I did not call this a narrowing, because a Moore machine is a special case of a Mealy one. You may want to confirm that.
- Out of my lane, for the design critic: the epic's closing paragraph gates stories 9 to 11 on "stories 1 to 6", but the story bodies and the graph gate them on `core-types-and-atoms` and `behaviour-tree-atoms` (epic stories 7 and 8). `.engineering/planning/epic/kernel-v0-1.md:40`.
- Out of my lane, for the design critic: until the Q4 story exists, `check` admits every connection without checking rule 2, while design § 3.4 says rule 2 is "never silently admitted" (`gatter-v0.1.md:129`).

```findings
- file: .engineering/planning/story/slice-spec.md
  line: 54
  category: scope
  severity: warning
  verdict: needs-revision
  origin: introduced
  message: "the body amends design 3.5 and 9.1 where the slice decides something left open, which neither the epic nor design 10 or 10.1 asks for, and 9.1 records the owner's decisions; drop the bullet or report each open point to the operator instead of editing the design"
```
