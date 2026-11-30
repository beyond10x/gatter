---
format: aep.planning-md/3
id: review-result:plan-parallel-round-2
kind: review-result
status: active
title: Plan critic parallel, round 2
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
approve

What I read: the epic and 11 stories, plus `review-result:plan-parallel-round-1`. I ran `aep plan artifact list`, `waves --kind story`, `graph`, `relations` and `show` on the round-1 result and on every story.

Round 1's four findings are fixed.
- `story:slice-spec` now has `depends_on story:forge-gate`.
- The 11 stories form one `depends_on` chain: forge-gate, slice-spec, slice-core, slice-explore, slice-variant, slice-cli, core-types-and-atoms, behaviour-tree-atoms, llm-route-selection-circuit, kpi-composition-genetic-search, learned-node-modelspec.
- Every one of the 75 collisions that `waves` lists therefore falls between two stories already ordered by that chain.
- The later bodies name the shared surfaces. For example, `llm-route-selection-circuit.md` says "kpi-composition-genetic-search and learned-node-modelspec follow it on the same surfaces", and `kpi-composition-genetic-search.md` says the same about `learned-node-modelspec`.
- `forge-gate.md` now says the ESS pin and its install step belong to `story:slice-spec`, so the open pin location is gone.

Surfaces: 11 cited (each body has a Surfaces section), 0 inferred, 0 unplaced. `waves` types every `scope` entry as inferred, and the "0 unassessed" it prints agrees with my count.

Acceptance reads: I traced 11 to a producer in the set, and a direct `depends_on` edge to the producer records all 11. Reads of producers further back are ordered through the chain. Examples are `spec/**` and `task slow` read by later stories, and `gatter run` read by core-types-and-atoms, which has the edge to slice-cli.

What I could not establish:
- Whether the new `gatter-*` crates and the `spec/meta/` layout will split the way the bodies expect. They do not exist yet, and the chain makes it moot.
- `modelspec train` and the modelspec changes requested from the other repository are outside the set.
- Out of my lane, and not setting the verdict: `story:slice-spec` has `docs/design/gatter-v0.1.md` in its `scope`, but its body says "the design document is not edited by this story" and its Surfaces section does not list it. That is for the scope or design critic.
- Also out of my lane: the plan has no parallelism, because the 11 waves are strictly serial. That is the operator's call.

```findings
[]
```
