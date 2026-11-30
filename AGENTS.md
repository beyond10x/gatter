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
| `crates/gatter-xtask` | repository tasks, a tool crate that does IO (not a kernel crate): the test step, the CI path classifier, the budget proof; its tests hold `release.yml` and the release scripts |
| `crates/gatter-docs` | the data of the docs site, a tool crate that does IO (not a kernel crate): `generate` runs the kernel over `spec/examples/` and the `gatter` binary of this commit and writes `website/data/`, refusing a result the file's `expect` blocks do not state; `generate --check` compares; `verify-build <dir>` checks that a built site mounts its animations over those files |
| `website/` | the docs site (Docusaurus, `@beyond10x/docs-system`, base URL `/gatter/`): `product.json` and `src/pages/index.tsx` the home page, `docs/` the pages, `src/components/` the animations, `data/` generated by `gatter-docs` and never edited by hand |
| `.config/nextest.toml` | nextest profiles `default` and `ci`: a test is killed at 60 s; JUnit report for the ten slowest tests |
| `.github/workflows/check.yml` | CI job `check`: passes a planning-only or docs-site change without build or test, else runs `task check` with `NEXTEST_PROFILE=ci` |
| `.github/workflows/pages.yml`, `.github/workflows/b10x-docs-site.yml` | the docs site: `pages.yml` checks the generated data, builds the site, refuses a machine path, runs `gatter-docs verify-build` and uploads the build from `main`; `b10x-docs-site.yml` hands that build to the organization's publishing workflow, bot runs on `main` only |
| `.github/workflows/shared-gates.yml` | the organization's shared source gates |
| `.github/workflows/release.yml`, `.github/scripts/` | the release build: three Linux archives, `SHA256SUMS` and notes, as an artifact; creates no release (§ Release) |
| `CHANGELOG.md` | the changes of each release, newest first; the release notes are cut from it |

## Gate

- `slot task check`: file and no-Python checks, `task spec` (in `spec/`, so the pin in
  `spec/ess-inputs.yaml` picks ess 0.99.22 with no override; CI installs that release), `cargo fmt --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `task docs` (`gatter-docs generate
  --check`: `website/data/` is what the kernel and the `gatter` binary of this commit give), then
  the test step.
- A change to `spec/examples/`, to `release.yml` or to what `gatter` prints changes
  `website/data/`: run `slot task docs-generate` and commit the result. The site itself
  (`npm --prefix website ci && npm --prefix website run build`, then
  `cargo run -p gatter-docs -- verify-build website/build`) is built by `pages.yml`, never by
  the test step.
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
  and `website/` are planning or prose; `website/**` is the docs site, which `pages.yml` checks
  and `check.yml` skips; any other path, or no path, runs the full gate.

## Release

A release is the workspace version at a bare tag (`0.1.0`): three Linux archives of the `gatter`
binary (built against glibc for `x86_64` and `aarch64`, and static for `x86_64` with musl, which
runs on a host with any C library), `SHA256SUMS`, and notes cut from `CHANGELOG.md`. The workflow
builds and the bot publishes: `.github/workflows/release.yml` has `contents: read` and creates no
tag and no release. A tag and a release are publications, so they wait for the owner's order.

### Changelog lines

- `CHANGELOG.md` is in the Keep a Changelog 1.1.0 form, newest section first. The first section
  is the next release, `## [<version>] - Unreleased`; each released one is
  `## [<version>] - <YYYY-MM-DD>` with a date of the calendar. Below a section stand only the
  headings `### Added`, `### Changed`, `### Deprecated`, `### Removed`, `### Fixed` and
  `### Security`, and below a heading one bullet per change, on one line.
- A change a user of the repository notices writes its line under the first section, in the
  same change. A line says what a user gets; a story id alone is no line.
- `[workspace.package].version` always has a section; a test of `gatter-xtask` holds it.

### Dry runs

`release.yml` runs as a dry run, which builds and uploads everything and tags nothing:

- on a pull request that changes `release.yml`, `.github/scripts/**`, `CHANGELOG.md` or
  `Cargo.toml`, for the version of `[workspace.package]`;
- on `workflow_dispatch` with the input `version`, which must equal the workspace version
  (once `release.yml` is on `main`).

A dry run accepts the section `## [<version>] - Unreleased`; a tag does not.

### Steps

The git and GitHub commands of the bot are `b10x-gates bot -- <git command>` and
`b10x-gates gh --repository beyond10x/gatter -- <gh command>`.

1. On the owner's order, branch `release/<version>` from `main` with one commit
   `release: gatter <version>` that holds `version` in `[workspace.package]` of `Cargo.toml`,
   `Cargo.lock` as `cargo build` rewrites it, and in `CHANGELOG.md` the date in place of
   `Unreleased` in the section of the version. `sh .github/scripts/release-check.sh <version>`
   passes and `slot task check` is green on that commit.
2. A bot pull request from the branch to `main`; its dry run of `release.yml` is green. The bot
   merges it with a merge commit when its required checks are green.
3. An annotated tag `<version>` on that merge commit, made and pushed by the bot:
   `tag -a <version> -m "gatter <version>" <commit>`, then `push origin <version>`.
4. The tag starts `Release`. Job `gate` runs `release-check.sh` and `task check`; `package`
   builds `gatter` for each target with `--remap-path-prefix` (`no-home-path.sh` refuses a
   binary that names a home directory), checks the musl binary with `static-check.sh` and runs
   its `--version` in the Alpine image pinned by digest, and writes
   `gatter-<version>-<target>.tar.gz` with `release-package.sh archive`, which refuses a binary
   that does not print `gatter <version>`; `bundle` writes `SHA256SUMS` and `notes.md` and
   uploads the artifact `gatter-<version>-release`. Wait for the run in the background, then
   download its artifact and verify it, both read-only:

   ```console
   gh run download <run> --repo beyond10x/gatter -n gatter-<version>-release -D target/release-assets
   (cd target/release-assets && sha256sum -c SHA256SUMS)
   ```

5. The bot creates the release; a refusal of the publishing gate is reported and not worked
   around:

   ```console
   b10x-gates gh --repository beyond10x/gatter -- release create <version> --verify-tag \
     --title "gatter <version>" --notes-file target/release-assets/notes.md \
     target/release-assets/gatter-<version>-x86_64-unknown-linux-gnu.tar.gz \
     target/release-assets/gatter-<version>-aarch64-unknown-linux-gnu.tar.gz \
     target/release-assets/gatter-<version>-x86_64-unknown-linux-musl.tar.gz \
     target/release-assets/SHA256SUMS
   ```

6. `sh .github/scripts/release-verify.sh <version>` exits 0; only then is the release reported
   as released. It reads the published release with `gh`, read-only: no draft and no
   prerelease, author `b10x-bot[bot]`, the three archives and `SHA256SUMS` and no other asset,
   `sha256sum -c` passes, each archive holds `gatter`, `LICENSE` and `README.md` as regular files
   and nothing else, and the gnu and musl `x86_64` binaries print `gatter <version>` (the musl
   one after `static-check.sh`). It needs `jq` and `readelf`.

A tag whose run fails because of the tree stays: it is never moved or deleted and gets no
release. The fix lands by pull request and the next patch version is cut by the same steps. A
run that failed because of the runner is started again once by the bot
(`run rerun <run>`).

### The scripts

`.github/scripts/`, POSIX sh; their cases are Rust tests in `gatter-xtask`
(`tests/release.rs` reads `release.yml`, `tests/release_scripts.rs` runs the scripts on fixture
trees with stand-in binaries and a stand-in `readelf`).

- `release-check.sh [--dry-run] <version>`: the version is the workspace version, and the
  changelog has its dated section (or, with `--dry-run`, its `Unreleased` one) with at least
  one change line under a heading.
- `release-package.sh`: `targets`, `assets <version>` and `version` name what a release is built
  for, what it carries and the workspace version; `archive`, `sums` and `notes` write the
  archive, `SHA256SUMS` and the notes. A new target is one word in `targets` and one entry in
  the matrix, and the test that pins both.
- `release-verify.sh <version>`: the checks of step 6; with `--description <file> --assets
  <directory>` it reads a release description and the assets from disk and calls no `gh`.
- `static-check.sh <binary>`: no `NEEDED` entry and no `INTERP` program header.
- `no-home-path.sh <file>`: the file names no `/home/` and no `$HOME/`.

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
