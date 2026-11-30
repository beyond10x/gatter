---
format: aep.planning-md/3
id: epic:public-docs-and-binaries
kind: epic
status: implemented
title: Public documentation site and pre-built binaries
revision: 5
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T10:36:01Z", actor: "human:operator", revision: 3}
- {from: "proposed", to: "active", at: "2026-11-30T10:36:01Z", actor: "human:operator", revision: 4}
- {from: "active", to: "implemented", at: "2026-11-30T12:30:26Z", actor: "human:operator", revision: 5}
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

## Gated on the owner's word

- Publishing the site, setting the repository homepage (the sidebar link), enabling Pages, tagging
  and creating a release: in scope, each done by the bot after the owner approves the local preview.

## Out of scope

- A registry entry in another repository (none is needed for a project site).
