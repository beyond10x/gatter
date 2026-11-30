model Node {
    param w: Tensor<f32, [3, 3]> = xavier_uniform();

    fn forward(x: Tensor<f32, [1, 3]>) -> Tensor<f32, [1, 3]> {
        return matmul(x, w);
    }
}

train Learn {
    model = Node;
    input x: Tensor<f32, [1, 3]>;
    target y_true: Tensor<f32, [1, 3]>;
    loss = mse(model.forward(x), y_true);
    optimizer = sgd(lr = 0.5);
    steps = 200;
    seed = 7;
    device = cpu;
}
