# AGENTS.md: gatter

Gatter is an IO-free specification kernel: components with typed contracts, composed from logic
gates up to state machines and behaviour trees, with oracles for dynamic parts, learned nodes
trained through modelspec, conformance scenarios, state-space exploration and a search over sparse
structural variants. Humans start at [`README.md`](README.md); the design is
[`docs/design/gatter-v0.1.md`](docs/design/gatter-v0.1.md).

## State

Design decided for v0.1 (Q1, Q4, Q5 in design § 9.1); planning store adopted 2026-11-30. The
build order is one vertical slice through every layer first, then each layer widened (design
§ 10.1, `epic:kernel-v0-1`). Public repository.

## Map

| path | what |
|---|---|
| `docs/design/gatter-v0.1.md` | the design: model, oracles, learned nodes, consumers, search |
| `.engineering/planning/` | the AEP planning store; change it only through `aep plan artifact` |
| `Taskfile.yml` | `task check`: the gate |

## Planning

- Work is planned in the AEP store (`aep plan artifact list`). A story moves only through
  `aep plan artifact move`; body files for `--from` go in `.engineering/drafts/` (git-ignored).
- A batch of stories is built on one branch per story, merged into one integration branch, held to
  one `task check`, and opened as one pull request.

## Owns

- The component model: types, contracts, compatibility, atoms, composites, the meta-spec.
- Synchronous tick evaluation of a circuit, scenarios and their runner.
- Exploration (exhaustive, seeded random walks), properties, variants, search.
- Lowering of learned nodes to `.mspec` text and lifting from a modelspec checkpoint.

## Does not own

- IO of any kind in the kernel crates: files, sockets, clocks, environment, processes, threads,
  GPUs. Hosts own it (design § 2, G1). Only `gatter-cli` does IO.
- Service specification: ESS. Legitimacy, evidence and authority: canon. Streaming runtime:
  inference. Model language, compiler, training and GPU: modelspec.

## Rules

- **IO-free kernel.** A kernel crate that gains a dependency or a `std` module that can do IO is a
  defect. The boundary test (design § 8) holds it once code exists.
- **Spec first.** Every noun gets its ESS entity in `spec/`, and every behaviour its `gatter/1`
  document with the outcome it must produce, before the code that implements it (design § 10.1).
- **No Python** in anything committed.
- Builds and tests go through [`slot`](https://github.com/beyond10x/slot). The test step ends
  within 2 minutes and no test runs over 60 s. Exploration and search tests use small bounded
  circuits; a full search runs in a `slow` lane, never in the test step.
- **Public repository.** No person name, no non-public repository or service name, no local path
  and no reference to private instruction files in any file or commit message.
