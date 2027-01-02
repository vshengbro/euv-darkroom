/// Number of independent lock stripes used by [`ShardedOwnerCache`] and owner tracking tables.
pub(crate) const SHARD_COUNT: usize = 16;

/// Bitmask mapping a shard index into `0..SHARD_COUNT`.
pub(crate) const SHARD_MASK: usize = SHARD_COUNT - 1;

/// Intrusive doubly-linked list sentinel index indicating no predecessor or successor node.
pub(crate) const LRU_NONE: usize = usize::MAX;

/// Sentinel LRU tail clock indicating that a shard currently holds no entries.
pub(crate) const EMPTY_TAIL_CLOCK: u64 = u64::MAX;

/// Upper bound on consecutive stalled eviction attempts (zero entries evicted) before giving up.
pub(crate) const MAX_STALLED_EVICT_ATTEMPTS: usize = 256;

/// Upper bound on default worker threads chosen by [`ParallelScheduler::recommended`].
pub(crate) const MAX_DEFAULT_WORKERS: usize = 16;

/// SplitMix64 mixing multiplier used for fast deterministic `u64` owner-ID hashing.
pub(crate) const OWNER_MIX_MUL_A: u64 = 0xBF58_476D_1CE4_E5B9;

/// Secondary SplitMix64 avalanche multiplier for `u64` owner-ID hashing.
pub(crate) const OWNER_MIX_MUL_B: u64 = 0x94D0_49BB_1331_11EB;
