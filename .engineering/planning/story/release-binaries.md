---
format: aep.planning-md/3
id: story:release-binaries
kind: story
status: implemented
title: Pre-built binaries from a release workflow
relations:
- decomposes: epic:public-docs-and-binaries
revision: 6
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T10:36:01Z", actor: "human:operator", revision: 4}
- {from: "proposed", to: "active", at: "2026-11-30T10:36:01Z", actor: "human:operator", revision: 5}
- {from: "active", to: "implemented", at: "2026-11-30T12:27:16Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"test_result":1}}}
---
# Pre-built binaries from a release workflow

## What

- `.github/workflows/release.yml`, the newest sibling's shape: on a bare-SemVer tag, or on
  `workflow_dispatch` with a version input, and on a pull request that changes its own files, as a
  dry run that tags nothing; a gate (tag
  equals the workspace version, `CHANGELOG.md` has the version's section, `task check`), a package
  matrix for `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu` and
  `x86_64-unknown-linux-musl` (the musl binary checked static and run in a pinned Alpine image), and
  a bundle of `gatter-<version>-<target>.tar.gz` archives (binary, LICENSE, README.md),
  `SHA256SUMS` and release notes from the changelog, uploaded as one artifact. It creates no
  release: a release is published by the bot on the owner's order.
- `gatter --version` prints `gatter <version>`.
- `[workspace.package]` carries the version; `CHANGELOG.md` starts.
- Release helpers in POSIX sh or Rust; their checks are Rust tests.

## Acceptance

The pull-request run of `release.yml` (triggered by its own paths, a dry run) uploads the artifact
`gatter-<version>-release` holding three archives and `SHA256SUMS`, each binary printing `gatter <version>`.

## Done when

- A Rust test reads `release.yml` and fails when its target list, archive name pattern or checksum
  file name changes from what the test states; the docs site generates its download section from
  `release.yml` (story docs-site), so the two cannot drift.
- `task check` exits 0 within the test budget.
- No tag and no release is created by this story.

## Surfaces

`.github/workflows/release.yml`, `.github/scripts/**`, `CHANGELOG.md`, `Cargo.toml`,
`Cargo.lock`, `crates/*/Cargo.toml` (the version moves to the workspace), `crates/gatter-cli/**`
(the `--version` flag), `crates/gatter-xtask/**`, `LICENSE`, `AGENTS.md` (its Release section).
