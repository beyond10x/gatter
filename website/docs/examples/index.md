---
title: Examples
description: One page per file of spec/examples/, each drawn from the kernel's own runs over it.
---

# Examples

Each file of
[`spec/examples/`](https://github.com/beyond10x/gatter/tree/main/spec/examples) states what each
command must print about it, every value worked out by hand from the atoms and the semantics.
Each page below shows the file's commands as recorded, and, where the file has them, its circuit
played through its scenarios, its exploration as a state graph and its search as a table. The
data come from `gatter-docs generate`, which runs the kernel over the file and refuses to write
anything the file's own `expect` blocks do not state.

| example | what it shows |
|---|---|
| [confirm](confirm.mdx) | a register, a gate, a negation and an `fsm`; one property fails, a search finds the gap in the scenarios |
| [nested](nested.mdx) | composites two levels deep, and a cycle through a nested counter that `check` admits |
| [behaviour-tree](behaviour-tree.mdx) | a behaviour tree of every behaviour-tree atom, compiled to `fsm` |
| [llm-route](llm-route.mdx) | the first consumer circuit: two oracles, `harness_node` and `llm_node`, enumerated by exploration |
| [kpi](kpi.mdx) | four KPIs derived and measured side by side, an exhaustive and a genetic search with their front |
| [learned](learned.mdx) | a learned node: `encode`, a modelspec model with a committed checkpoint, `decode` |
| [kind-point-entry](kind-point-entry.mdx) | a `kind` mutation point whose value is an entry no instance names |
| [kind-point-params](kind-point-params.mdx) | a `kind` mutation point over three gates that take the base instance's parameters |
| [flatten-at-limit](flatten-at-limit.mdx) | exactly 65,536 atom instances, counted without flattening |
