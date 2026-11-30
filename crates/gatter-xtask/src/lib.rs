//! Repository tasks of gatter. A tool crate, not a kernel crate: it reads files and starts
//! processes. It has no dependencies, so CI builds its path classifier in seconds.

pub mod budget_proof;
pub mod classify;
pub mod junit;
pub mod nextest_config;
pub mod step;
pub mod workflow;
