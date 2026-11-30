---
format: aep.planning-md/3
id: story:forge-gate
kind: story
status: implemented
title: The gate and the CI job
summary: task check with a 60 s test kill and 120 s step bound; a CI job that runs it and passes planning-only changes without a build.
relations:
- decomposes: epic:kernel-v0-1
scope:
- confidence: inferred
  path: .config/nextest.toml
- confidence: inferred
  path: .github/workflows/check.yml
- confidence: inferred
  path: .gitignore
- confidence: inferred
  path: Cargo.lock
- confidence: inferred
  path: Cargo.toml
- confidence: inferred
  path: Taskfile.yml
- confidence: inferred
  path: crates/gatter-xtask
- confidence: inferred
  path: rust-toolchain.toml
revision: 8
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T00:55:03Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":3}}}
- {from: "proposed", to: "active", at: "2026-11-30T00:55:04Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"review_outcome":3}}}
- {from: "active", to: "implemented", at: "2026-11-30T01:40:54Z", actor: "human:operator", revision: 8, decided_on: {"recorded":{"test_result":1,"review_outcome":4}}}
---
# The gate and the CI job

## Why now

Every later story is held to `task check` locally and to the same check on the forge. Today
`task check` checks four files and the absence of Python; the forge runs only the organization's
shared source gates (`.github/workflows/shared-gates.yml`). The test budget (each test at most
60 s, the test step at most 120 s) has no runner that enforces it, and a pull request that changes
only planning or prose files would run the full gate.

## What

- `rust-toolchain.toml` pins one rustc; the local gate and CI both read it.
- A Cargo workspace at the root (`Cargo.toml`, `Cargo.lock`) with one tool crate,
  `crates/gatter-xtask` (not a kernel crate; it may do IO).
- `.config/nextest.toml`: a test running past 60 s is killed and fails (`slow-timeout` with
  `terminate-after`), in the default profile and in the profile CI uses.
- `Taskfile.yml` `check`: the existing file and no-Python checks, `cargo fmt --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`, and a `test` task. The test step is
  `gatter-xtask test`, in Rust: it runs `cargo nextest run --workspace` under a deadline of
  120 s (lowered only by its own `--deadline` flag), fails when the deadline passes, and prints
  the ten slowest tests. A `slow` task exists and is empty.
- `gatter-xtask budget-proof` (its own task `budget-proof`; neither `check` nor `slow` calls it): runs two
  `#[ignore]` tests of `gatter-xtask` through the test step and exits 0 only when (a) a test that
  sleeps 65 s ends as killed by the 60 s limit and (b) the step run with `--deadline 2` over a
  test that sleeps 3 s fails on its deadline.
- `.github/workflows/check.yml`: one job, `check`, on pull requests and on pushes to `main`. It
  lists the changed paths, asks `gatter-xtask classify-paths` whether every one is a planning or
  prose path (`.engineering/**`, `*.md`; there is no built docs site), and if so exits 0 without
  building or testing; otherwise it installs the pinned toolchain and `cargo-nextest` and runs
  `task check`. The ESS pin and its install step are `story:slice-spec`'s, which lands after this
  story.

## Acceptance

A test that runs past 60 s is killed and fails the test step of `task check`, shown by
`task budget-proof` part (a) exiting 0.

## Done when

- `task budget-proof` exits 0, run once on this story's branch and recorded as `test_result`
  evidence; its part (b) shows the step deadline failing a step that runs past it.
- A Rust test in `gatter-xtask` reads `.config/nextest.toml` and fails unless every profile kills
  a test at or before 60 s, so the profile CI uses is held to the same limit.
- Rust tests in `gatter-xtask` cover both sides of the path list: a planning-only set
  (`.engineering/planning/story/x.md`, `README.md`) classifies as planning-only; a set with one
  code or spec path (`crates/x/src/lib.rs`, `spec/x.yaml`, `Taskfile.yml`,
  `.github/workflows/check.yml`) does not.
- `task check` exits 0 locally, and the test step prints its ten slowest tests.
- The `check` job is green on the pull request that carries this story, and on a planning-only
  pull request it exits 0 without a build (shown by its log).

## Out of scope

- Making `check` a required status check: the ruleset is the organization owner's, and is asked
  for, not changed.

## Surfaces

`rust-toolchain.toml`, `Cargo.toml`, `Cargo.lock`, `crates/gatter-xtask/**`,
`.config/nextest.toml`, `Taskfile.yml`, `.github/workflows/check.yml`, `.gitignore`.
`story:slice-spec` depends on this story and later edits `Taskfile.yml` and `check.yml`.
