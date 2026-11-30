//! `gatter-docs`: the generator of every file under `website/data/`, the data the documentation
//! site draws. It is a tool crate that does IO, not a kernel crate.
//!
//! The data come from real runs only. The circuit traces, the state graphs and the search tables
//! are computed here by the kernel crates over the examples of `spec/examples/`, and each result
//! is first held to the `expect` block of its example: a site never shows what the file it
//! documents does not state. The terminal sessions are recorded by running the `gatter` binary
//! from the repository root. The download section is read from `.github/workflows/release.yml`.
//!
//! [`site::expected`] gives every generated file by its path below the repository root;
//! `gatter-docs generate` writes them, `gatter-docs generate --check` names the first that
//! differs from the tree, and [`verify::verify_build`] checks that a built site mounts the
//! animations over the same files.

pub mod circuit;
pub mod drawing;
pub mod examples;
pub mod explore;
pub mod json;
pub mod release;
pub mod search;
pub mod site;
pub mod status;
pub mod terminal;
pub mod verify;
