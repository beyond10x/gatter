//! Rule `lowering`: the `.mspec` text of a learned node, a pure function of its parameters.

use gatter_modelspec::{instance_stem, lower, lowered_file};

use crate::support::{spec_node, spec_text};

/// The lowering of `brain` of `spec/examples/learned.yaml` is
/// `spec/examples/learned.brain.mspec`, byte for byte, the file named as the rule names it.
#[test]
fn the_lowering_of_the_example_is_its_mspec_file_byte_for_byte() {
    let node = spec_node("examples/learned.yaml", "brain");
    let name = lowered_file("learned", "brain");
    assert_eq!(name, "learned.brain.mspec");
    assert_eq!(lower(&node), spec_text(&format!("examples/{name}")));
}

#[test]
fn a_nested_instance_is_named_with_its_path_dots_for_slashes() {
    assert_eq!(instance_stem("t/e/brain"), "t.e.brain");
    assert_eq!(
        lowered_file("policy", "t/e/brain"),
        "policy.t.e.brain.mspec"
    );
}

/// `lr` in plain decimal notation with at least one digit after the point, never an exponent.
#[test]
fn the_learning_rate_is_plain_decimal_with_a_point() {
    let mut node = spec_node("examples/learned.yaml", "brain");
    for (lr, spelled) in [
        (0.5, "0.5"),
        (2.0, "2.0"),
        (0.000001, "0.000001"),
        (1000.0, "1000.0"),
        (0.1, "0.1"),
        (0.0000015, "0.0000015"),
    ] {
        node.training.lr = lr;
        let text = lower(&node);
        assert!(
            text.contains(&format!("    optimizer = sgd(lr = {spelled});\n")),
            "{lr}: {text}"
        );
    }
}

/// The features in the order of `features`, not of the ports, and every model line indented
/// by four spaces unless it is empty; a model with no final line feed gives the same text.
#[test]
fn features_keep_their_order_and_model_lines_are_indented() {
    let mut node = spec_node("examples/learned.yaml", "brain");
    let with_feed = lower(&node);
    node.model = node.model.trim_end_matches('\n').to_owned();
    assert_eq!(lower(&node), with_feed);
    assert!(
        with_feed.contains("model Node {\n    param w"),
        "{with_feed}"
    );
    assert!(with_feed.contains(";\n\n    fn forward"), "{with_feed}");
    assert!(!with_feed.contains('\t') && !with_feed.contains('\r'));
    let x = node.training.features[0].clone();
    let mut two = node.clone();
    two.inputs.push(gatter_core::Port {
        name: gatter_core::Name::new("a").expect("a name"),
        ty: two.inputs[0].ty.clone(),
    });
    two.training.features = vec![gatter_core::Name::new("a").expect("a name"), x];
    let text = lower(&two);
    assert!(
        text.contains(
            "    input a: Tensor<f32, [1, 3]>;\n    input x: Tensor<f32, [1, 3]>;\n    target \
             y_true: Tensor<f32, [1, 3]>;\n    loss = mse(model.forward(a, x), y_true);\n"
        ),
        "{text}"
    );
}
