/// Number of independent lock shards partitioning [`VideoWorkspaceCache`] (power of two).
pub(crate) const WORKSPACE_CACHE_SHARDS: usize = 16;
/// Default global resident memory budget for [`VideoWorkspaceCache`] (512 MiB).
pub(crate) const DEFAULT_WORKSPACE_CACHE_BYTES: usize = 512 * 1024 * 1024;
/// Default per-project fair quota for [`VideoWorkspaceCache`] (128 MiB).
pub(crate) const DEFAULT_WORKSPACE_PROJECT_QUOTA: usize = 128 * 1024 * 1024;
/// Maximum eviction retries per cache insert to prevent livelock under extreme thread contention.
pub(crate) const MAX_EVICT_RETRIES: usize = 256;
/// Maximum yield retries when waiting on concurrent in-flight byte reservations.
pub(crate) const MAX_TRANSIENT_YIELDS: usize = 16;
/// Golden-ratio 64-bit mixing multiplier for shard hashing.
pub(crate) const SHARD_HASH_MIX_A: u64 = 0x9e37_79b9_7f4a_7c15;
/// SplitMix64 primary avalanche multiplier for shard hashing.
pub(crate) const SHARD_HASH_MIX_B: u64 = 0xbf58_476d_1ce4_e5b9;
/// SplitMix64 secondary avalanche multiplier for shard hashing.
pub(crate) const SHARD_HASH_MIX_C: u64 = 0x94d0_49bb_1331_11eb;
