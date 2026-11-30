---
format: aep.planning-md/3
id: epic:public-docs-and-binaries
kind: epic
status: draft
title: Public documentation site and pre-built binaries
revision: 1
---
# Public documentation site and pre-built binaries

Gatter gets the public documentation site its sibling repositories have (a Docusaurus project
site on the shared docs system, published under the organisation's pages at `/gatter/`), with
animations recorded from real `gatter` runs, linked from the README and the repository's sidebar;
and a release workflow that builds pre-built binaries, so the documented examples run without a
Rust toolchain.

## Outcomes

- A reader opens the site, sees what Gatter does as animations of real runs (a circuit stepping
  through a scenario, an exploration reaching its states, a search grading its variants), and
  follows a getting-started page that downloads a binary and runs the examples.
- Every animation's data is generated from the kernel and checked for drift in the gate.
- A tagged version produces checksummed archives for Linux; publishing a release stays an owner's
  order.

## Out of scope

- Publishing the site, setting the repository homepage, enabling Pages, tagging and creating a
  release: each waits for the owner's word after a local preview.
- A registry entry in another repository (none is needed for a project site).
