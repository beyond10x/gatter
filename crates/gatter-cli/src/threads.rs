//! The host's executor of a search (design § 7.3): the variants of a batch on scoped threads,
//! each thread taking the next variant not yet taken until none is left.

use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicUsize, Ordering};

use gatter_variant::{Executor, Variant, VariantResult};

/// Runs a batch on up to `count` scoped threads; never more threads than variants.
#[derive(Clone, Copy, Debug)]
pub struct Threads {
    count: NonZeroUsize,
}

impl Threads {
    /// `count` threads, or the host's available parallelism (1 when unknown).
    pub fn new(count: Option<NonZeroUsize>) -> Self {
        let count = count
            .or_else(|| std::thread::available_parallelism().ok())
            .unwrap_or(NonZeroUsize::MIN);
        Self { count }
    }
}

impl Executor for Threads {
    fn execute(
        &self,
        batch: Vec<Variant>,
        evaluate: &(dyn Fn(&Variant) -> VariantResult + Sync),
    ) -> Vec<VariantResult> {
        let next = AtomicUsize::new(0);
        let workers = self.count.get().min(batch.len());
        let take = || {
            let mut results = Vec::new();
            while let Some(variant) = batch.get(next.fetch_add(1, Ordering::Relaxed)) {
                results.push(evaluate(variant));
            }
            results
        };
        std::thread::scope(|scope| {
            let handles: Vec<_> = (0..workers).map(|_| scope.spawn(take)).collect();
            handles
                .into_iter()
                .flat_map(|handle| {
                    handle
                        .join()
                        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
                })
                .collect()
        })
    }
}
