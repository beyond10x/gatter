//! Constants of the kernel (`spec/meta/constants.yaml`). They are not options: two hosts decide
//! the same documents the same way (design § 9.1, Q4).

/// The most variants an `exhaustive` search evaluates; a larger product is `SearchTooLarge`.
pub const SEARCH_LIMIT: u64 = 4096;

/// The most assignments over which rule 2 is decided by enumeration; the slice records every
/// assumption as an obligation and does not use it.
pub const IMPLICATION_LIMIT: u64 = 65536;
