//! One test per file of `spec/atoms/`: the declaration is the kernel's kind, and every scenario
//! passes through `step`.

use gatter_core::{Catalog, Document, Untrained, kind_circuits, lift, run_scenarios};

use crate::support::{HandWeights, spec_document};

fn atom(path: &str, expected_scenarios: usize) {
    let Document::Kind(kind) = spec_document(path) else {
        panic!("spec/{path} is no kind declaration");
    };
    let catalog = Catalog::atoms();
    let known = catalog
        .get(kind.name.as_str())
        .unwrap_or_else(|| panic!("the kernel knows no kind `{}`", kind.name));
    assert_eq!(
        known.signature,
        kind.signature(),
        "spec/{path} and the kernel's kind differ"
    );
    let circuits =
        kind_circuits(&kind, &catalog).unwrap_or_else(|refusal| panic!("spec/{path}: {refusal}"));
    assert_eq!(circuits.len(), expected_scenarios);
    for circuit in circuits {
        assert_eq!(circuit.scenarios().len(), 1);
        let circuit = lift(circuit, &HandWeights, Untrained::Refuse)
            .unwrap_or_else(|refusal| panic!("spec/{path}: {refusal}"));
        if let Err(failure) = run_scenarios(&circuit) {
            panic!("spec/{path}: {failure:?}");
        }
    }
}

#[test]
fn atoms_and() {
    atom("atoms/and.yaml", 3);
}

#[test]
fn atoms_or() {
    atom("atoms/or.yaml", 3);
}

#[test]
fn atoms_not() {
    atom("atoms/not.yaml", 3);
}

#[test]
fn atoms_register() {
    atom("atoms/register.yaml", 3);
}

#[test]
fn atoms_fsm() {
    atom("atoms/fsm.yaml", 3);
}

#[test]
fn atoms_xor() {
    atom("atoms/xor.yaml", 3);
}

#[test]
fn atoms_mux() {
    atom("atoms/mux.yaml", 3);
}

#[test]
fn atoms_compare() {
    atom("atoms/compare.yaml", 10);
}

#[test]
fn atoms_map() {
    atom("atoms/map.yaml", 5);
}

#[test]
fn atoms_pack() {
    atom("atoms/pack.yaml", 3);
}

#[test]
fn atoms_unpack() {
    atom("atoms/unpack.yaml", 3);
}

#[test]
fn atoms_merge() {
    atom("atoms/merge.yaml", 3);
}

#[test]
fn atoms_counter() {
    atom("atoms/counter.yaml", 4);
}

#[test]
fn atoms_timer() {
    atom("atoms/timer.yaml", 5);
}

#[test]
fn atoms_sequence() {
    atom("atoms/sequence.yaml", 6);
}

#[test]
fn atoms_fallback() {
    atom("atoms/fallback.yaml", 6);
}

#[test]
fn atoms_parallel() {
    atom("atoms/parallel.yaml", 6);
}

#[test]
fn atoms_decorator() {
    atom("atoms/decorator.yaml", 10);
}

#[test]
fn atoms_condition() {
    atom("atoms/condition.yaml", 2);
}

#[test]
fn atoms_action() {
    atom("atoms/action.yaml", 3);
}

/// An opaque kind (rule `opaque`): the declaration, its outcomes included, is the kernel's
/// kind, and every scenario passes with the answers its ticks give.
#[test]
fn atoms_harness_node() {
    atom("atoms/harness_node.yaml", 3);
}

#[test]
fn atoms_encode() {
    atom("atoms/encode.yaml", 5);
}

#[test]
fn atoms_decode() {
    atom("atoms/decode.yaml", 5);
}

/// A learned node lifted by the stand-in of `support`, the hand weights of the committed
/// checkpoint: the tick reads its features, not its target, and an absent feature is absent.
/// The same scenarios over modelspec and the checkpoint file run in `gatter-modelspec`.
#[test]
fn atoms_learned() {
    atom("atoms/learned.yaml", 3);
}

#[test]
fn atoms_llm_node() {
    atom("atoms/llm_node.yaml", 3);
}

/// The kernel knows exactly the kinds of `spec/atoms/`, in the order of rule `read`: the
/// twenty-three atoms, then the two opaque kinds.
#[test]
fn the_kernel_knows_the_kinds_of_spec_atoms() {
    let catalog = Catalog::atoms();
    let names: Vec<&str> = catalog
        .kinds()
        .iter()
        .map(|kind| kind.signature.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "and",
            "or",
            "not",
            "xor",
            "mux",
            "compare",
            "map",
            "pack",
            "unpack",
            "merge",
            "register",
            "counter",
            "timer",
            "fsm",
            "sequence",
            "fallback",
            "parallel",
            "decorator",
            "condition",
            "action",
            "encode",
            "decode",
            "learned",
            "harness_node",
            "llm_node"
        ]
    );
}
