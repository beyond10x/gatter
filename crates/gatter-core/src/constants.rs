//! Constants of the kernel (`spec/meta/constants.yaml`). They are not options: two hosts decide
//! the same documents the same way (design § 9.1, Q4).

/// The most variants an `exhaustive` search evaluates; a larger product is `SearchTooLarge`.
pub const SEARCH_LIMIT: u64 = 4096;

/// The most input combinations of one tick exhaustive exploration enumerates; more is
/// `ExplorationTooLarge` before any tick is taken.
pub const EXPLORE_INPUT_LIMIT: u64 = 4096;

/// The most states exhaustive exploration stores, the initial one included; reaching one more
/// is `ExplorationTooLarge` before that state is stored.
pub const EXPLORE_STATE_LIMIT: u64 = 65536;

/// The most assignments over which rule 2 is decided by enumeration; the slice records every
/// assumption as an obligation and does not use it.
pub const IMPLICATION_LIMIT: u64 = 65536;

/// The most atom instances a flattened circuit has, at every depth of nesting; a larger one is
/// `CircuitTooLarge`, found by counting per composite without flattening (rule `flatten`).
pub const FLATTEN_LIMIT: u64 = 65536;

/// The greatest absolute value of a KPI figure, bound or tolerance a document may write; a larger
/// one is `MalformedDocument` at its key (rule `kpi`).
pub const KPI_VALUE_LIMIT: u64 = 1_000_000_000;
