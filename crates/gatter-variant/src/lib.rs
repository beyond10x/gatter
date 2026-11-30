//! Sparse structural variants of a gatter circuit, the `exhaustive` search and the genetic
//! search over them (design § 7.2 to § 7.4; rules `search`, `front`, `prng` and `genetic` of
//! `spec/meta/semantics.yaml`), IO-free like the rest of the kernel (design § 2, G1).
//!
//! [`Search::new`] admits a document's search: the base composite through `check`, its
//! mutation points against the base, its KPIs when it declares them, and the product of the
//! points' value counts, refused over [`gatter_core::SEARCH_LIMIT`] before any variant exists.
//! A [`Variant`] is the base composite plus a sparse delta; [`Search::apply`] builds its
//! composite, which goes through `check` again, so a stillborn variant carries `check`'s own
//! refusal. [`Search::run`] hands every variant to a host's [`Executor`] and puts the results
//! back in enumeration order, with the Pareto front when the composite declares KPIs.
//!
//! [`genetic`] searches the same space by a seeded genetic algorithm ([`Prng`]): it draws on
//! the calling thread only and hands each batch of genomes to the executor, so its result is
//! the same for every executor. The crate starts no thread and ships the [`Sequential`]
//! executor.

mod executor;
mod front;
mod genetic;
mod point;
mod prng;
mod references;
mod search;

pub use executor::{Executor, Sequential, Variant, VariantResult};
pub use genetic::{Genetic, genetic};
pub use prng::Prng;
pub use search::{Search, SearchError, search};
