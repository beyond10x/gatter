---
title: Overview
description: What gatter is, what it does today, and where to read on.
---

# Overview

Gatter describes behaviour as a circuit: small components with typed inputs and outputs, wired
together when their contracts fit, from logic gates up to state machines and behaviour trees.
Some parts are deterministic. Some are dynamic, such as an LLM call or a run of an agent harness,
and are declared by their possible outcomes. Some are small models trained through
[modelspec](https://github.com/beyond10x/modelspec).

The name is German for logic gate. A *Schaltnetz* is a combinational circuit (output = f(input)),
a *Schaltwerk* a sequential one (output = f(input, state)). Gatter has both.

## What the kernel does

The kernel is a Rust library that does no IO. It takes text and values and returns text and
values; a host program supplies time, randomness, files, threads and GPUs. The `gatter` command
line is that host for one file at a time:

| command | what it does |
|---|---|
| [`gatter check`](commands.mdx#gatter-check) | admits a composite or refuses it with a word and a place |
| [`gatter run`](commands.mdx#gatter-run) | runs its scenarios tick by tick |
| [`gatter explore`](commands.mdx#gatter-explore) | reaches every state and checks every invariant on every tick |
| [`gatter search`](commands.mdx#gatter-search) | evaluates sparse variants of the circuit, exhaustively or by a genetic search |
| [`gatter kpi`](commands.mdx#gatter-kpi) | derives and measures the KPIs of a composite side by side |
| [`gatter learn`](commands.mdx#gatter-learn) | trains each learned node with `modelspec train` |

Each command reads one `gatter/1` file and prints YAML in the shape of the file's own `expect`
block, so what a file states and what the kernel computes can be compared line by line.

## Read on

- [Get started](getting-started.mdx): install `gatter` and run the examples.
- [Concepts](concepts.md): ticks, types, atoms, composites, contracts, oracles, learned nodes and
  KPIs.
- [Commands](commands.mdx): every command with a recorded session and the exit codes.
- [Examples](examples/index.md): one page per file of `spec/examples/`, with the circuit, its
  exploration and its search drawn from the kernel's own runs.

The design is
[`docs/design/gatter-v0.1.md`](https://github.com/beyond10x/gatter/blob/main/docs/design/gatter-v0.1.md)
in the repository; the format and its semantics are in
[`spec/meta/`](https://github.com/beyond10x/gatter/tree/main/spec/meta).
