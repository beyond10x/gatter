//! The generator of the genetic search (rule `prng` of `spec/meta/semantics.yaml`): SplitMix64
//! over unsigned 64-bit integers with wrapping arithmetic, so that two hosts draw the same
//! numbers from one seed. Nothing else is random in a search.

/// SplitMix64: its state is a `u64` that starts as the seed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prng {
    state: u64,
}

impl Prng {
    /// The generator seeded with `seed`.
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// One draw: the state advances by the golden gamma and is mixed.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform below `n`, for `n` at least 1: draws until one is at least `2^64 mod n` and
    /// gives it modulo `n`; `below(1)` takes one draw and gives 0. `below(0)` draws nothing and
    /// gives 0 (the search never asks for it).
    pub fn below(&mut self, n: u64) -> u64 {
        if n == 0 {
            return 0;
        }
        let rejected = n.wrapping_neg() % n;
        loop {
            let draw = self.next_u64();
            if draw >= rejected {
                return draw % n;
            }
        }
    }

    /// [`Prng::below`] over a count of things held in memory.
    pub(crate) fn index(&mut self, n: usize) -> usize {
        let drawn = self.below(u64::try_from(n).unwrap_or(u64::MAX));
        usize::try_from(drawn).unwrap_or(0)
    }

    /// A chance of `percent` percent: one `below(100)`, less than `percent`.
    pub fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }
}
