//! Sparse structural variants of a gatter circuit and the `exhaustive` search over them
//! (design § 7.2, § 7.3; rule `search` of `spec/meta/semantics.yaml`), IO-free like the rest of
//! the kernel (design § 2, G1).
//!
//! [`Search::new`] admits a document's search: the base composite through `check`, its
//! mutation points against the base, and the product of their value counts, refused over
//! [`gatter_core::SEARCH_LIMIT`] before any variant exists. A [`Variant`] is the base composite
//! plus a sparse delta; [`Search::apply`] builds its composite, which goes through `check`
//! again, so a stillborn variant carries `check`'s own refusal. [`Search::run`] hands every
//! variant to a host's [`Executor`] and puts the results back in enumeration order; the crate
//! starts no thread and ships the [`Sequential`] executor.

mod executor;
mod point;
mod references;
mod search;

pub use executor::{Executor, Sequential, Variant, VariantResult};
pub use search::{Search, SearchError, search};
