//! The one integration-test binary of `gatter-modelspec`: the lowering of a learned node, its
//! lifting from a checkpoint file and its evaluation on modelspec's CPU interpreter, over the
//! files of `spec/`. No test trains a model: the committed checkpoints stand in for training.

mod adversary;
mod faults;
mod lifting;
mod lowering;
mod search;
mod support;
