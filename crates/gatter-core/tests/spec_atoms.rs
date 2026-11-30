//! One test per file of `spec/atoms/`: the declaration is the kernel's kind, and every scenario
//! passes through `step`.

use gatter_core::{Catalog, Document, kind_circuits, run_scenarios};

use crate::support::spec_document;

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
    for circuit in &circuits {
        assert_eq!(circuit.scenarios().len(), 1);
        if let Err(failure) = run_scenarios(circuit) {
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
