# AGENTS.md: gatter

Gatter is an IO-free specification kernel: components with typed contracts, composed from logic
gates up to state machines and behaviour trees, with oracles for dynamic parts, learned nodes
trained through modelspec, conformance scenarios, state-space exploration and a search over sparse
structural variants. Humans start at [`README.md`](README.md); the design is
[`docs/design/gatter-v0.1.md`](docs/design/gatter-v0.1.md).

## State

Design decided for v0.1 (Q1, Q4, Q5 in design § 9.1); planning store adopted 2026-11-30. The
build order is one vertical slice through every layer first, then each layer widened (design
§ 10.1, `epic:kernel-v0-1`). The slice is built: `spec/`, `gatter-core`, `gatter-explore`,
`gatter-variant` and `gatter-cli`; `gatter check`, `run`, `explore` and `search` over
`spec/examples/confirm.yaml` print what the file states. The kernel is widened to every
type, every atom and nested composites (`story:core-types-and-atoms`, `spec/examples/nested.yaml`),
and the behaviour-tree atoms compile to `fsm` (`story:behaviour-tree-atoms`,
`spec/examples/behaviour-tree.yaml`). The opaque kinds `harness_node` and `llm_node` take one
answer per tick from an oracle, and exploration enumerates their outcomes; the LLM route choice
is the first consumer circuit (`story:llm-route-selection-circuit`, `spec/examples/llm-route.yaml`).
A composite declares KPIs, derived from a declared structure and measured over its scenarios,
side by side (`gatter kpi`), and `gatter search --genetic` searches its variants by a seeded
genetic algorithm whose front does not depend on the thread count
(`story:kpi-composition-genetic-search`, `spec/examples/kpi.yaml`).
A learned node is built (`story:learned-node-modelspec`, `spec/examples/learned.yaml`): the type
`tensor`, the atoms `encode`, `decode` and `learned`; `gatter-modelspec` lowers a node to `.mspec`,
lifts a `.msckpt` and evaluates it on modelspec's CPU interpreter; `run`, `explore`, `search` and
`kpi` read the checkpoint beside the document or from `--weights`; `gatter learn` records the
scenarios and runs `modelspec train`. The test step runs over the committed checkpoints and never
trains; `task slow` builds the modelspec CLI at the tag 0.28.0 under `target/modelspec` and trains
on its CPU backend.
Next: widening the other layers. Public repository.

## Map

| path | what |
|---|---|
| `docs/design/gatter-v0.1.md` | the design: model, oracles, learned nodes, consumers, search |
| `.engineering/planning/` | the AEP planning store; change it only through `aep plan artifact` |
| `spec/` | spec first: the ESS domain `gatter.kernel` (`domains/`, pinned by `ess-inputs.yaml`), the `gatter/1` meta-spec (`meta/`), the atoms (`atoms/`), the slice example with its expected results (`examples/confirm.yaml`) and the documents each command must refuse (`refusals/`); `task spec` checks the ESS part |
| `Taskfile.yml` | `task check`: the gate; `task budget-proof`, `task slow` |
| `Cargo.toml`, `Cargo.lock` | the Cargo workspace: every crate under `crates/` |
| `rust-toolchain.toml` | the one pinned rustc; the local gate and CI both read it |
| `crates/gatter-core` | kernel: the `gatter/1` reader, `check`, `step`, the scenario runner, refusals; its tests hold the IO-free boundary of every kernel crate (`KERNEL_CRATES`) |
| `crates/gatter-explore` | kernel: exhaustive exploration of a finite circuit, invariant verdicts, shortest failing traces |
| `crates/gatter-variant` | kernel: mutation points, sparse deltas, the `exhaustive` search; parallel only through the host's `Executor` |
| `crates/gatter-modelspec` | kernel: a learned node and modelspec 0.28.0 (a git dependency pinned in the workspace manifest): lowering, lifting a checkpoint the host read, evaluation on the CPU interpreter; IO-free, and its boundary test names the two crates modelspec links that it cannot drop |
| `crates/gatter-cli` | binary `gatter`, the one crate that does IO (not a kernel crate): `check`, `run`, `explore`, `search`, `kpi`, `learn` over a file, YAML on stdout, the refusal or scenario failure as YAML on stderr, exit codes in `gatter --help`; `search` runs variants on scoped threads |
| `crates/gatter-xtask` | repository tasks, a tool crate that does IO (not a kernel crate): the test step, the CI path classifier, the budget proof |
| `.config/nextest.toml` | nextest profiles `default` and `ci`: a test is killed at 60 s; JUnit report for the ten slowest tests |
| `.github/workflows/check.yml` | CI job `check`: passes a planning-only change without build or test, else runs `task check` with `NEXTEST_PROFILE=ci` |
| `.github/workflows/shared-gates.yml` | the organization's shared source gates |

## Gate

- `slot task check`: file and no-Python checks, `task spec` (in `spec/`, so the pin in
  `spec/ess-inputs.yaml` picks ess 0.99.22 with no override; CI installs that release), `cargo fmt --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`, then the test step.
- The test step is `gatter-xtask test` (`task test`): it fetches every package of the lockfile
  for every platform (`cargo fetch --locked`; the tests read `cargo metadata --offline`, and a
  build fetches only what it compiles, so CI's fresh cargo home and a warm local one take the same
  path), then builds the test binaries
  (`cargo nextest run --workspace --no-run`, bounded only by the build pool), then runs them with
  `cargo nextest run --workspace` under a deadline of 120 s (`--deadline <secs>` lowers it, never
  raises it), then prints the ten slowest tests from nextest's JUnit report. The profile is `NEXTEST_PROFILE`, else `default`; CI sets `ci`.
  Run `NEXTEST_PROFILE=ci slot task check` to run what CI runs.
- Every nextest profile kills a test at 60 s; a test in `gatter-xtask` fails when a profile of
  `.config/nextest.toml` or the profile `check.yml` names does not.
- `task budget-proof` (over 60 s, not in `check`) shows a test past 60 s killed and the step
  failing on its deadline. `task slow` is the lane for full regenerations and larger searches: a genetic search over
  2,187 variants held to the exhaustive front.
- CI's path list is `gatter-xtask classify-paths`: `.engineering/**` and `*.md` outside `crates/`
  are planning or prose; any other path, or no path, runs the full gate.

## Planning

- Work is planned in the AEP store (`aep plan artifact list`). A story moves only through
  `aep plan artifact move`; body files for `--from` go in `.engineering/drafts/` (git-ignored).
- A batch of stories is built on one branch per story, merged into one integration branch, held to
  one `task check`, and opened as one pull request.
- Every commit, push and GitHub write is the organization bot's: `b10x-gates bot -- <git command>`
  for Git (a hook refuses any other author), `b10x-gates gh --policy <the private Gates policy>
  --repository beyond10x/gatter -- pr create …` for a pull request. `main` requires the checks
  `check` and `common / Security and privacy`.
- A story reaches `implemented` on a `test_result` record: the CI run of its merged pull request.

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
