---
format: aep.planning-md/3
id: story:release-binaries
kind: story
status: draft
title: Pre-built binaries from a release workflow
relations:
- decomposes: epic:public-docs-and-binaries
- depends_on: story:docs-site
revision: 1
---
# Pre-built binaries from a release workflow

## What

- `.github/workflows/release.yml`, the newest sibling's shape: on a bare-SemVer tag, a gate (tag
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

A `workflow_dispatch` or a test tag run on a branch builds the three archives and `SHA256SUMS`,
and each archive's binary prints `gatter <version>`.

## Done when

- A Rust test reads `release.yml` and fails when its target list, archive name or checksum file
  disagrees with the getting-started page of the docs site.
- `task check` exits 0 within the test budget.
- No tag and no release is created by this story.

## Surfaces

`.github/workflows/release.yml`, `.github/scripts/**`, `CHANGELOG.md`, `Cargo.toml`,
`crates/gatter-cli/**` (the `--version` flag), `crates/gatter-xtask/**`.
