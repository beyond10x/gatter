//! The tests of `gatter-docs`, one binary: the drift check over a copy of the repository, the
//! release data, the circuit layout and the check of a built site over a fixture directory. No
//! test builds the site.

mod check;
mod layout;
mod release;
mod support;
mod verify_build;
