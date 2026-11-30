//! The layers of the circuit view.

use gatter_docs::circuit::layers;

#[test]
fn an_instance_follows_its_deepest_driver() {
    // held -> both -> ctl, no_req -> ctl: the instances of spec/examples/confirm.yaml.
    let edges = [(0, 1), (2, 3), (1, 3)];
    assert_eq!(
        layers(4, &edges, &[true, false, false, false]),
        [1, 2, 1, 3]
    );
}

#[test]
fn a_cycle_is_cut_after_a_register() {
    // a -> r -> b -> a, r of latency 1: the wire out of r is cut.
    let edges = [(0, 1), (1, 2), (2, 0)];
    assert_eq!(layers(3, &edges, &[false, true, false]), [2, 3, 1]);
}

#[test]
fn a_cycle_through_a_composite_is_cut_at_its_first_instance() {
    // t -> lvl -> full -> done -> t, t a nested composite: the wire into t is cut.
    let edges = [(0, 1), (1, 2), (2, 3), (3, 0)];
    assert_eq!(layers(4, &edges, &[false; 4]), [1, 2, 3, 4]);
}
