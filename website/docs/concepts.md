---
title: Concepts
description: Ticks and latency, types, atoms, composites and nesting, contracts and compatibility, oracles, learned nodes and KPIs.
---

# Concepts

A `gatter/1` document is YAML whose first key is `format: gatter/1`. It holds one top composite,
the composites it uses, and what each command must print about it. The rules below are stated in
full in [`spec/meta/semantics.yaml`](https://github.com/beyond10x/gatter/blob/main/spec/meta/semantics.yaml);
this page is the short form.

## Ticks and latency

Gatter uses the synchronous model of hardware and of synchronous languages such as Lustre and
Esterel. At each tick every exposed input has a value, the instances of latency 0 compute their
outputs in an order where every driver comes first, and then every instance with state takes its
next state. A run is a sequence of ticks from the initial state. A circuit is deterministic given
its inputs, its oracle answers and its seed.

- **Latency.** An instance of latency 0 reads its inputs in the tick it writes its outputs:
  gates, `mux`, `map`, `fsm`, the behaviour-tree atoms, oracles and learned nodes. An instance of
  latency 1 writes from its state at the start of the tick: `register`, `counter` and `timer`.
- **Loops (rule T1).** A cycle in the connections must pass through an instance of latency 1 or
  more. Any other cycle is refused as `CombinationalLoop`. An `fsm` is a Mealy machine, latency 0,
  so a cycle through gates and an `fsm` and no register is a loop.
- **Absence (rule T2).** A port that carries nothing at a tick carries `absent`. Gates, `map`,
  `pack`, `unpack`, `encode` and `decode` are strict: any absent input makes every output absent.
  `register`, `fsm`, `mux`, `merge`, `counter` and `timer` take `absent` as a value.
- **Properties.** A property is an invariant: a predicate over the ports at any depth and the
  states at the start of the tick, checked on every tick. Reachability targets and "within n
  ticks" properties are not built yet.

## Types

Every port has a type, from
[`spec/meta/types.yaml`](https://github.com/beyond10x/gatter/blob/main/spec/meta/types.yaml):

| type | written | values |
|---|---|---|
| `bool` | `bool` | `false`, `true` |
| `tri` | `tri` | `false`, `unknown`, `true` (Kleene logic) |
| `int` | `{int: [0, 7]}` | lo to hi, both included |
| `enum` | `{enum: [idle, armed, fired]}` | the names in declared order |
| `bits` | `{bits: 4}` | `"0000"` to `"1111"` |
| `record` | `{record: [{name: a, type: bool}]}` | one present value per field |
| `option` | `{option: bool}` | `none` or a value of the held type |
| `list` | `{list: [bool, 4]}` | 0 to max present values; not finite |
| `text`, `bytes` | `text` | unbounded; not finite |
| `tensor` | `{tensor: [f32, [1, 3]]}` | a dense array of `f32` or `i32`; not finite |

A type is finite when exhaustive exploration can enumerate it. A port of a type that is not
finite makes a circuit refused by `explore` and `search` (`NonFiniteType`), except a tensor on a
wire inside the circuit or on an exposed output. `schema<id>` for payloads checked by JSON Schema
is in the design and not in v0.1.

## Atoms

The kernel knows 23 atoms and 2 opaque kinds, each with its contract and its scenarios in
[`spec/atoms/`](https://github.com/beyond10x/gatter/tree/main/spec/atoms):

| group | atoms |
|---|---|
| gates | `and`, `or`, `not`, `xor`, over `bool` or `tri` |
| combinational | `mux` (select by an enum), `compare`, `map` (a table), `pack` and `unpack` (records), `merge` (fan-in with a priority) |
| sequential | `register` (one-tick delay), `counter`, `timer` (counts ticks, no wall clock), `fsm` (states, guarded transitions in priority order, outputs per transition) |
| behaviour tree | `sequence`, `fallback`, `parallel` (k of n), `decorator` (`invert`, `retry` n, `timeout` n), `condition`, `action` |
| learned | `encode`, `decode` (enum to and from a tensor) and `learned` |
| opaque | `harness_node`, `llm_node` (see [Oracles](#oracles)) |

A behaviour-tree atom outputs the status `{enum: [success, failure, running]}` and compiles to an
`fsm` over its children's statuses, so it needs no evaluation rule of its own. Every node of a
tree is an instance and every child a wire; see the [behaviour-tree example](examples/behaviour-tree.mdx).

## Composites and nesting

A composite is a set of instances, connections and exposed ports, and it is a component: an
entry of `composites` can be instantiated by a later entry or by the top composite. Composites
nest to any depth. An instance path names an instance through every level:
`meter/t/e/was_low.a` is input `a` of `was_low` inside `e` inside `t` of `meter`. Below the top
composite the same instance is `t/e/was_low`, the form scenarios, states and properties use.

The flattened circuit has at most 65,536 atom instances. `check` counts them per composite
without flattening and refuses a larger circuit as `CircuitTooLarge`; the
[flatten-at-limit example](examples/flatten-at-limit.mdx) holds exactly 65,536.

A cycle through a nested composite is a loop only when it passes no element of latency 1 or more
inside it: a composite's latency is derived per pair of ports. The
[nested example](examples/nested.mdx) closes such a cycle through a counter.

## Contracts and compatibility

Every component has a contract: the types of its ports, its latency, its state, and what it
assumes of its inputs. A connection from an output `o` to an input `i` is admitted when:

1. **Rule 1:** the type of `o` is a subtype of the type of `i`: an int range inside the other, an
   enum subset, a record with every required field, `bool` into `tri`, a type into an `option` of
   it. Otherwise `TypeMismatch` at the input. A record crossing a connection keeps only the fields
   the input's type has.
2. **Rule 2:** what the source guarantees implies what the input assumes. In v0.1 rule 2 is not
   decided: a connection into an input whose kind assumes something is admitted with an
   *obligation* that `check` prints and a passing conformance scenario discharges. The design
   decides it by enumeration over finite domains up to 65,536 assignments; that is not built. No
   atom of `spec/atoms/` assumes anything, so the examples have no obligation.
3. **Rule 3:** every input is driven by exactly one connection. Two are `UnmergedFanIn`, none is
   `UndrivenInput`. Fan-in goes through a `merge` atom. Fan-out is free.

`check` gives the first refusal in a fixed order of words: `CircuitTooLarge`, `UnknownKind`,
`InvalidParameter`, `UnknownInstance`, `UnknownPort`, `UnmergedFanIn`, `UndrivenInput`,
`TypeMismatch`, `CombinationalLoop`. Every word is in
[`spec/meta/refusals.yaml`](https://github.com/beyond10x/gatter/blob/main/spec/meta/refusals.yaml).

## Oracles

A dynamic part, such as an LLM call, a person or an external API, is an *oracle*: an opaque kind
declared by its outcomes. The kernel never computes its output. At every tick each opaque
instance has one answer, the name of one of its outcomes or `absent`, and its outputs are that
outcome's `out`.

- In a scenario the answers are written per tick under `oracle`, never defaulted.
- In exhaustive exploration every outcome of every opaque instance is enumerated at every tick.
- In a host the host reports the answer; the kind's scenarios say what a conforming host reports.

The two opaque kinds of `spec/atoms/` are `harness_node`, a real agent harness run by the host
(outcomes `completed`, `budget`, `killed`, `error`, `steer-halt`), and `llm_node`, one direct
model call, whose `account` input admits no subscription credential. The
[llm-route example](examples/llm-route.mdx) is the first consumer circuit built from them. A
distribution and a cost per outcome are in the design and not in v0.1, and so are seeded random
walks over large circuits.

## Learned nodes

A `learned` atom is a small model trained by modelspec:

- **Ports:** tensors only. `encode` turns an enum into a one-hot row or an index, `decode` takes
  the variant at the greatest element of a row, or at an index.
- **Model:** the `.mspec` text of a modelspec model, carried in the document, and the function
  that is the node's forward.
- **Weights:** a checkpoint by its blake3 digest, the `.msckpt` file beside the document, or none.
- **Training:** the feature ports, the target signal (a signal of the circuit, not a port of the
  node), the loss, the optimizer, the steps and the seed.

`gatter learn` lowers each node to `.mspec`, records its features and its target from the
scenarios, runs `modelspec train` and prints the new digest. `run`, `explore`, `search` and `kpi`
lift the checkpoint and evaluate the node on modelspec's CPU interpreter, with no tolerance: a
scenario states decoded variants, not floats. Training is per node; no gradient crosses a gate in
v0.1. See the [learned example](examples/learned.mdx).

## KPIs

A composite may declare KPIs: a name, a unit, `better: lower | higher`, optional bounds `min`
and `max`, and how the KPI composes.

- **Derived** from the composite's declared `structure`, a term of `series`, `parallel`,
  `fallback` and `mux` (with integer weights) over its instances, and a figure per kind:
  - `additive`: a sum everywhere (cost, tokens, gate count);
  - `critical`: a sum in series, the greatest in parallel and fallback (latency, depth);
  - `reliability`: a product in series and parallel, 1 − Π(1 − r) over a fallback (success
    probability, assuming independent failures);
  - a `mux` is the weighted expectation of its branches.
- **Measured** over the scenarios by a `measure`: `count` of ticks where a predicate holds, or
  its `share`. The word `measured` has no derived value.

`gatter kpi` prints both values side by side. A gap between them beyond the KPI's `tolerance`,
or a value outside its bounds, is a *finding*: a result, exit 0. In a search a variant outside a
bound is `out-of-bounds`, and the variants that pass form a Pareto front over their KPI vectors.
See the [kpi example](examples/kpi.mdx).
