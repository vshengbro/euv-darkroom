use super::*;

/// Composite cache key uniquely identifying one rendered frame across multi-project timelines.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) struct WorkspaceCacheKey {
    /// Owning [`VideoSession`] project identifier.
    pub(crate) project_id: u64,
    /// Monotonic cache invalidation epoch of the owning session.
    pub(crate) cache_epoch: u64,
    /// Rounded timeline timestamp in milliseconds.
    pub(crate) timestamp_ms: u64,
}

/// Doubly-linked arena node stored inside one [`CacheShard`] for O(1) LRU promotion and eviction.
#[derive(Debug)]
pub(crate) struct LruNode {
    /// Composite frame key.
    pub(crate) key: WorkspaceCacheKey,
    /// Shared linear RGBA32F rendered frame payload.
    pub(crate) frame: Arc<Rgba32FImage>,
    /// Exact pixel buffer footprint in bytes.
    pub(crate) bytes: usize,
    /// Shared per-project atomic byte counter matching the reservation that admitted this entry.
    pub(crate) proj_counter: Arc<AtomicUsize>,
    /// Global monotonic access clock stamp for cross-shard LRU comparison.
    pub(crate) access_seq: u64,
    /// Index of the next older node toward `head` (`None` if this node is LRU).
    pub(crate) prev: Option<usize>,
    /// Index of the next newer node toward `tail` (`None` if this node is MRU).
    pub(crate) next: Option<usize>,
}

/// Single independently locked LRU shard inside [`VideoWorkspaceCache`].
#[derive(Debug, Default)]
pub(crate) struct CacheShard {
    /// Dense slot arena holding live and vacant [`LruNode`] entries.
    pub(crate) slots: Vec<Option<LruNode>>,
    /// Recycled free slot indices inside `slots`.
    pub(crate) free_slots: Vec<usize>,
    /// O(1) lookup table mapping [`WorkspaceCacheKey`] to its slot index.
    pub(crate) index: HashMap<WorkspaceCacheKey, usize>,
    /// Least recently used (oldest) slot index.
    pub(crate) head: Option<usize>,
    /// Most recently used (newest) slot index.
    pub(crate) tail: Option<usize>,
}

/// Atomic telemetry snapshot exported by [`VideoWorkspaceCache::stats`].
#[derive(Clone, Copy, Debug, Default, Eq, Getter, PartialEq)]
pub struct WorkspaceCacheStats {
    /// Cumulative cache hits across all projects.
    #[get(type(copy))]
    pub(crate) hits: u64,
    /// Cumulative cache misses across all projects.
    #[get(type(copy))]
    pub(crate) misses: u64,
    /// Cumulative frame evictions across all projects.
    #[get(type(copy))]
    pub(crate) evictions: u64,
    /// Current resident pixel memory across all shards in bytes.
    #[get(type(copy))]
    pub(crate) used_bytes: usize,
    /// Configured global memory budget in bytes.
    #[get(type(copy))]
    pub(crate) max_bytes: usize,
    /// Configured per-project fair memory quota in bytes.
    #[get(type(copy))]
    pub(crate) max_project_bytes: usize,
    /// Current number of resident cached frames across all shards.
    #[get(type(copy))]
    pub(crate) entry_count: usize,
}

/// Thread-safe 16-way sharded multi-project LRU frame cache with global RAM budget and fair per-project quotas.
#[derive(Debug)]
pub struct VideoWorkspaceCache {
    /// Sixteen independently locked LRU shards minimizing cross-thread contention.
    pub(crate) shards: [Mutex<CacheShard>; WORKSPACE_CACHE_SHARDS],
    /// Global maximum resident pixel memory in bytes.
    pub(crate) max_bytes: usize,
    /// Per-project maximum resident pixel memory quota in bytes.
    pub(crate) max_project_bytes: usize,
    /// Atomic global resident pixel memory counter in bytes.
    pub(crate) used_bytes: AtomicUsize,
    /// Atomic global cached frame counter.
    pub(crate) entry_count: AtomicUsize,
    /// Atomic cumulative cache hit counter.
    pub(crate) hits: AtomicU64,
    /// Atomic cumulative cache miss counter.
    pub(crate) misses: AtomicU64,
    /// Atomic cumulative eviction counter.
    pub(crate) evictions: AtomicU64,
    /// Monotonic global access clock for cross-shard LRU ordering.
    pub(crate) access_clock: AtomicU64,
    /// Per-project atomic byte counters keyed by `project_id`.
    pub(crate) project_usage: RwLock<HashMap<u64, Arc<AtomicUsize>>>,
}
