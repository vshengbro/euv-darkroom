use super::*;

/// Arena storage backing active and vacant cache nodes within a single shard.
pub(crate) type ShardSlotArena<K, V> = Vec<Option<CacheNode<K, V>>>;

/// Fast SplitMix64-keyed map from `owner_id` to per-owner shard lookup and LRU state.
pub(crate) type OwnerStateMap<K> = HashMap<u64, OwnerShardState<K>, OwnerHashBuilder>;
