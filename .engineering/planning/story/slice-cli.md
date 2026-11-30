---
format: aep.planning-md/3
id: story:slice-cli
kind: story
status: implemented
title: The four commands end to end
summary: gatter check, run, explore, search over the slice example from a file.
relations:
- decomposes: epic:kernel-v0-1
- depends_on: story:slice-variant
scope:
- confidence: inferred
  path: Cargo.lock
- confidence: inferred
  path: Cargo.toml
- confidence: inferred
  path: README.md
- confidence: inferred
  path: crates/gatter-cli
revision: 6
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T00:55:03Z", actor: "human:operator", revision: 4, decided_on: {"recorded":{"review_outcome":1}}}
- {from: "proposed", to: "active", at: "2026-11-30T02:08:48Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":1}}}
- {from: "active", to: "implemented", at: "2026-11-30T02:57:47Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"test_result":1,"review_outcome":1}}}
---
# The four commands end to end

The last layer of the slice (design § 10.1): `gatter-cli`, the one crate that does IO.

## What

- `crates/gatter-cli`, binary `gatter`: `check <file>`, `run <file>` (the file's scenarios),
  `explore <file>`, `search <file>`. Each reads the file, calls the kernel and prints its result
  as YAML on stdout; a refusal or a failing scenario exits non-zero and names the word or the
  tick and port on stderr.
- `search` runs variants on threads through the executor trait of `gatter-variant`.
- Documented in `README.md` (how to run the four commands over the example).

## Acceptance

`gatter check`, `run`, `explore` and `search` over `spec/examples/confirm.yaml` exit 0 and print
results equal to what the file states.

## Done when

- Each document in `spec/refusals/` makes the command it names (`check`, `explore` or `search`)
  exit non-zero naming its word and instance path.
- One integration test binary (`crates/gatter-cli/tests/main.rs`) runs the built `gatter` binary
  for each command and compares the parsed output with the file's expected results.
- `search` prints the same table with 1 and with 4 threads.
- The test step of `task check` stays under 120 s; the ten slowest tests are in the story's
  report.

## Surfaces

`crates/gatter-cli/**`, `Cargo.toml` (workspace members), `Cargo.lock`, `README.md`.
