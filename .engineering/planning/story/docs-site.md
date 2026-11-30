---
format: aep.planning-md/3
id: story:docs-site
kind: story
status: draft
title: The documentation site with animations recorded from real runs
relations:
- decomposes: epic:public-docs-and-binaries
revision: 1
---
# The documentation site with animations recorded from real runs

## What

- `website/`: a Docusaurus project site on the shared docs system (pinned commit), base URL
  `/gatter/`, a product landing page (`website/product.json`, `b10x-product-landing/1`) with a
  terminal hero recorded from real `gatter` output.
- Pages: getting started (download a release archive, verify `SHA256SUMS`, run the examples),
  concepts (ticks, types, atoms, composites, contracts, oracles, learned nodes), commands
  (`check`, `run`, `explore`, `search`, `search --genetic`, `kpi`, `learn`), and one page per
  example in `spec/examples/`.
- Animations, as repository-local React components fed by generated data:
  - a circuit view of `spec/examples/confirm.yaml`: atoms and wires, signal values changing tick by
    tick through each scenario;
  - an exploration view: reached states appearing level by level, the failing property's shortest
    trace highlighted;
  - a search view: the variant rows appearing with their verdicts (passes, fails, stillborn);
  - typed terminal sessions (`Terminal animate`) for each command;
  - motion is off under `prefers-reduced-motion`.
- `crates/gatter-docs`: a Rust generator that runs the kernel crates on the examples and writes
  every data file under `website/data/` (terminal sessions in `b10x-terminal/1`, circuit traces,
  state graphs, search rows); `gatter-docs generate --check` fails on drift and runs in `task check`.
- Workflows `pages.yml` ("Documentation validation", job `Build documentation`) and
  `b10x-docs-site.yml` ("Documentation site", route `/gatter/`), copied from the newest sibling.
- `gatter-xtask classify-paths` learns `website/**`; README links the site URL.

## Acceptance

`npm --prefix website run build` exits 0 with broken links and anchors refused, and the built site
shows the three animations from data that `gatter-docs generate --check` reports current.

## Done when

- `task check` runs `gatter-docs generate --check` and exits 0 within the test budget.
- Changing an example's expected output makes `gatter-docs generate --check` fail (a test shows it).
- The built site contains no absolute local path.
- The owner has seen the site served locally; publishing is a separate order.

## Surfaces

`website/**`, `crates/gatter-docs/**`, `Cargo.toml`, `Cargo.lock`, `Taskfile.yml`,
`.github/workflows/{pages,b10x-docs-site}.yml`, `crates/gatter-xtask/src/classify.rs`, `README.md`,
`.gitignore`.
