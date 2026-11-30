---
format: aep.planning-md/3
id: story:slice-core
kind: story
status: implemented
title: gatter-core over the slice
summary: Read gatter/1, check (rule 1, fan-in, loops), step, scenario runner, IO-free boundary test.
relations:
- decomposes: epic:kernel-v0-1
- depends_on: story:slice-spec
- depends_on: story:forge-gate
scope:
- confidence: inferred
  path: Cargo.lock
- confidence: inferred
  path: Cargo.toml
- confidence: inferred
  path: crates/gatter-core
revision: 6
transitions:
- {from: "draft", to: "proposed", at: "2026-11-30T00:55:03Z", actor: "human:operator", revision: 4, decided_on: {"recorded":{"review_outcome":1}}}
- {from: "proposed", to: "active", at: "2026-11-30T01:27:48Z", actor: "human:operator", revision: 5, decided_on: {"recorded":{"review_outcome":1}}}
- {from: "active", to: "implemented", at: "2026-11-30T02:57:47Z", actor: "human:operator", revision: 6, decided_on: {"recorded":{"test_result":1,"review_outcome":1}}}
---
# `gatter-core` over the slice

Design § 10 story 2, thin: as much of `gatter-core` as the slice in `spec/` needs, and the IO-free
boundary of design § 8.

## What

- `crates/gatter-core`: reads a `gatter/1` document from a `&str` (refuses any other `format`);
  the types `bool`, `tri`, `enum`; the atoms `and`, `or`, `not`, `register`, `fsm`; composites of
  them; `check`: compatibility rule 1, the fan-in refusal (rule 3), the combinational-loop check
  (T1), unknown kind and port, each refusal naming its word and instance path; a connection into a
  port that carries an assumption is admitted with an obligation recorded on the composite, since
  rule 2 is not decided yet (design § 3.4: never admitted silently); `step`: one tick as a pure
  function of (circuit, state, inputs) to (outputs, next state); a scenario runner that reports
  the first failing tick, port, expected and actual value.
- The IO-free boundary test (design § 8): the crate's declared and transitive dependencies
  against a forbidden list, and a scan of its sources for `std::fs`, `std::net`, `std::time`,
  `std::env`, `std::process`, `std::thread`; each half with a positive control that it fails on.

## Acceptance

Every scenario in `spec/atoms/` and `spec/examples/confirm.yaml` passes through `step`.

## Done when

- Each of the 5 `check` refusal documents in `spec/refusals/` is refused by `check` with the word
  and instance path it names.
- A test that changes one expected output of one scenario makes the runner report that tick and
  port.
- The boundary test passes on `gatter-core` and fails on each positive control.
- Tests are in one test binary (`tests/main.rs` with modules); no test over 5 s; `task check`
  exits 0.

## Surfaces

`crates/gatter-core/**`, `Cargo.toml` (workspace members), `Cargo.lock`.
