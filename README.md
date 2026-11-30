# Gatter

Gatter describes behaviour as a circuit: small components with typed inputs and outputs, wired
together when their contracts fit, from logic gates up to state machines and behaviour trees.
Some parts are deterministic; some are dynamic (an LLM call, a person) and are declared by their
possible outcomes; some are small models trained on a GPU through
[modelspec](https://github.com/beyond10x/modelspec). Gatter checks a circuit, runs it tick by tick
against scenarios, explores what it can reach, and searches over slightly changed copies of it.

The kernel does no IO. It takes text and values and returns text and values; a host program
supplies time, randomness, files, threads and GPUs.

Documentation: https://beyond10x.github.io/gatter/

**Status:** the vertical slice runs end to end (design § 10.1). The `gatter` command checks,
runs, explores and searches composites of the 20 atoms of `spec/atoms/`, over every type of
`spec/meta/types.yaml`, with composites nested inside composites; the behaviour-tree atoms
compile to state machines ([`spec/examples/behaviour-tree.yaml`](spec/examples/behaviour-tree.yaml)).
Not built yet: random exploration, learned nodes, KPIs. The design is
[`docs/design/gatter-v0.1.md`](docs/design/gatter-v0.1.md).

## To try

The example [`spec/examples/confirm.yaml`](spec/examples/confirm.yaml) states what each command
must print; each command prints YAML of the same shape.

```sh
cargo run -p gatter-cli -- check spec/examples/confirm.yaml
cargo run -p gatter-cli -- run spec/examples/confirm.yaml
cargo run -p gatter-cli -- explore spec/examples/confirm.yaml
cargo run -p gatter-cli -- search spec/examples/confirm.yaml --threads 4
```

The documents in [`spec/refusals/`](spec/refusals/) are refused: each names the command, the
refusal word and the place. `cargo run -p gatter-cli -- --help` lists the commands and their exit
codes.

The name is German for logic gate.
