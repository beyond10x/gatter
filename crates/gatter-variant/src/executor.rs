//! Parallelism through the host (design § 7.3, G1): the kernel hands a batch of variants and a
//! pure evaluation to an [`Executor`]; the host chooses threads. The crate spawns nothing.

use gatter_core::{Edit, SearchResultRow};

use crate::search::SearchError;

/// A variant: the base composite plus a sparse delta (design § 7.2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variant {
    /// Its place in the batch: in an `exhaustive` search its position in the enumeration order,
    /// from 0, the base circuit 0; in a genetic search its position in the batch.
    pub index: usize,
    /// The points whose value is not the base value, in point order; `[]` is the base circuit.
    pub delta: Vec<Edit>,
}

/// The evaluation of one variant, as an executor hands it back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VariantResult {
    /// The variant's [`Variant::index`].
    pub index: usize,
    /// Its row, or what stopped its evaluation: a refusal ([`SearchError::Refused`], an
    /// exploration's `NonFiniteType`) or a learned node that could not be evaluated
    /// ([`SearchError::Broken`]).
    pub row: Result<SearchResultRow, SearchError>,
}

/// Runs a batch of variants for a search. An implementation calls `evaluate` once for every
/// variant of the batch and returns every result, in any order and from any thread; the search
/// puts them back in variant order.
pub trait Executor {
    /// Evaluates every variant of `batch` with `evaluate`.
    fn execute(
        &self,
        batch: Vec<Variant>,
        evaluate: &(dyn Fn(&Variant) -> VariantResult + Sync),
    ) -> Vec<VariantResult>;
}

/// The executor of the kernel: the batch in order, on the calling thread.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sequential;

impl Executor for Sequential {
    fn execute(
        &self,
        batch: Vec<Variant>,
        evaluate: &(dyn Fn(&Variant) -> VariantResult + Sync),
    ) -> Vec<VariantResult> {
        batch.iter().map(evaluate).collect()
    }
}
