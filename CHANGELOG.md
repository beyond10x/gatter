# Changelog

All notable changes to this project are documented in this file.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
A release is the workspace version at a bare tag such as `0.1.0`, with Linux archives of the
`gatter` binary and their checksums. A section dated `Unreleased` has no tag yet; it gets its
date when the release is cut.

## [0.1.0] - Unreleased

### Added

- The `gatter/1` document format and its meta-spec in `spec/`: the ESS domain `gatter.kernel` with its 17 entities, the types, the semantics, the constants and the refusals a document can get
- Components with typed contracts, composed into composites when their contracts fit, and composites nested inside composites, over every type of `spec/meta/types.yaml`
- 20 deterministic atoms in `spec/atoms/`: logic gates (`and`, `or`, `not`, `xor`), `compare`, `mux`, `map`, `pack`, `unpack`, `merge`, `register`, `counter`, `timer`, `fsm` and the six behaviour-tree atoms below
- Behaviour-tree atoms (`sequence`, `fallback`, `parallel`, `decorator`, `condition`, `action`) that compile to `fsm` (`spec/examples/behaviour-tree.yaml`)
- Opaque nodes `harness_node` and `llm_node` that take one answer per tick from an oracle, declared by their possible outcomes; exploration enumerates those outcomes (`spec/examples/llm-route.yaml`)
- Learned nodes: the type `tensor`, the atoms `encode`, `decode` and `learned`, lowered to modelspec `.mspec` text, lifted from a modelspec checkpoint and evaluated on modelspec's CPU interpreter (`spec/examples/learned.yaml`)
- `gatter check`: checks a composite and prints its obligations, or the refusal with its word and place
- `gatter run`: runs the scenarios of a composite or a kind tick by tick and prints the ones that passed, or the first failure with its tick, port, expected and actual value
- `gatter explore`: explores a finite circuit exhaustively within the file's bound and prints the reachable states and each invariant's verdict with the shortest failing trace
- `gatter search`: searches the sparse structural variants of a composite exhaustively on several threads, or with `--genetic` by a seeded genetic algorithm whose result does not depend on the thread count
- `gatter kpi`: KPIs declared on a composite, derived from its structure and measured over its scenarios side by side, with the Pareto front of a search
- `gatter learn`: records the scenarios of each learned node and trains it with `modelspec train`
- `gatter --version` prints `gatter <version>`
- The kernel crates do no IO; a boundary test holds it, and `gatter-cli` is the one crate that reads files, starts threads and runs processes
- A release workflow that builds `gatter` for `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu` and `x86_64-unknown-linux-musl` (static) into `gatter-<version>-<target>.tar.gz` archives with `SHA256SUMS`
- A documentation site at https://beyond10x.github.io/gatter/: getting started, concepts, the commands with recorded sessions, and one page per example with its circuit, exploration and search drawn from the kernel's own runs
