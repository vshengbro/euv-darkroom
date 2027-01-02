use super::*;

/// Cache-line aligned atomic 64-bit unsigned counter preventing cross-core false sharing.
#[repr(align(64))]
#[derive(Debug, Getter)]
pub(crate) struct PaddedAtomicU64 {
    /// Underlying atomic 64-bit counter value.
    #[get(pub(crate))]
    pub(crate) value: AtomicU64,
}

/// Cache-line aligned atomic pointer-sized counter preventing cross-core false sharing.
#[repr(align(64))]
#[derive(Debug, Getter)]
pub(crate) struct PaddedAtomicUsize {
    /// Underlying atomic counter value.
    #[get(pub(crate))]
    pub(crate) value: AtomicUsize,
}

/// Zero-allocation deterministic `BuildHasher` for internal `u64` owner-ID hash maps.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct OwnerHashBuilder;

/// Fast SplitMix64 `Hasher` for internal `u64` owner-ID hash tables.
#[derive(Clone, Copy, Debug, Default, Getter, Setter)]
pub(crate) struct OwnerHasher {
    /// Running 64-bit mixed hash state.
    #[get(pub(crate), type(copy))]
    #[set(pub(crate))]
    pub(crate) state: u64,
}

/// Per-owner atomic byte usage record shared between one cache shard and lock-free readers.
#[derive(Debug, Getter)]
pub(crate) struct OwnerEntry {
    /// Exact total cached bytes currently owned by this owner.
    #[get(pub(crate))]
    pub(crate) bytes: PaddedAtomicU64,
}

/// One intrusive LRU node stored inside a single shard arena.
#[derive(Data)]
pub(crate) struct CacheNode<K, V> {
    /// Owning project or session identifier.
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    #[set(skip)]
    pub(crate) owner_id: u64,
    /// Shared immutable key reference stored in both the node and owner lookup table.
    #[get(pub(crate))]
    #[get_mut(skip)]
    #[set(skip)]
    pub(crate) key: Arc<K>,
    /// Cached payload value.
    #[get(pub(crate))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) value: V,
    /// Accounted byte footprint of this entry.
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) bytes: u64,
    /// Monotonic access timestamp used for cross-shard global LRU fallback.
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) clock: u64,
    /// Previous (more-recent) slot index in the shard-wide LRU list.
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) global_prev: usize,
    /// Next (older) slot index in the shard-wide LRU list.
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) global_next: usize,
    /// Previous (more-recent) slot index in the per-owner LRU list within this shard.
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) owner_prev: usize,
    /// Next (older) slot index in the per-owner LRU list within this shard.
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) owner_next: usize,
}

/// Per-owner O(1) lookup table and intrusive LRU list inside its dedicated cache shard.
#[derive(Data)]
pub(crate) struct OwnerShardState<K> {
    /// Key-to-slot map supporting zero-clone lookup by `&K` via `Arc<K>: Borrow<K>`.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(skip)]
    pub(crate) entries: HashMap<Arc<K>, usize>,
    /// Most-recently-used slot index for this owner.
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) head: usize,
    /// Least-recently-used slot index for this owner.
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) tail: usize,
    /// Exact resident bytes held by this owner.
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) bytes: u64,
    /// Shared reference to the owner's lock-free readable atomic byte counter.
    #[get(pub(crate))]
    #[get_mut(skip)]
    #[set(skip)]
    pub(crate) entry: Arc<OwnerEntry>,
}

/// Mutable state protected by one shard mutex inside [`ShardedOwnerCache`].
#[derive(Data)]
pub(crate) struct CacheShard<K, V> {
    /// Arena storing active nodes and vacant slots.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(skip)]
    pub(crate) slots: Vec<Option<CacheNode<K, V>>>,
    /// Stack of reusable vacant slot indices in `slots`.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(skip)]
    pub(crate) free_slots: Vec<usize>,
    /// Active per-owner lookup maps and intrusive LRU lists assigned to this shard.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(skip)]
    pub(crate) owners: HashMap<u64, OwnerShardState<K>, OwnerHashBuilder>,
    /// Most-recently-used slot index across all owners in this shard.
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) global_head: usize,
    /// Least-recently-used slot index across all owners in this shard.
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) global_tail: usize,
    /// Number of live entries currently resident in this shard.
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) live_count: usize,
    /// Shard-local new-insert tick counter amortizing coarse global clock updates.
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) insert_ticks: u64,
}

/// Cache-line aligned shard wrapper pairing one shard mutex with local atomic telemetry.
#[repr(align(64))]
#[derive(Getter)]
pub(crate) struct CacheShardSlot<K, V> {
    /// Mutex guarding this shard's O(1) index and intrusive LRU lists.
    #[get(pub(crate))]
    pub(crate) state: Mutex<CacheShard<K, V>>,
    /// Lock-free shard-local cache hit counter (single-writer inside shard lock).
    #[get(pub(crate))]
    pub(crate) hits: AtomicU64,
    /// Lock-free shard-local cache miss counter (single-writer inside shard lock).
    #[get(pub(crate))]
    pub(crate) misses: AtomicU64,
    /// Lock-free shard-local capacity/quota eviction counter (single-writer inside shard lock).
    #[get(pub(crate))]
    pub(crate) evictions: AtomicU64,
    /// Lock-free shard-local live entry counter (single-writer inside shard lock).
    #[get(pub(crate))]
    pub(crate) entry_count: AtomicUsize,
    /// Lock-free oldest access clock across all entries in this shard.
    #[get(pub(crate))]
    pub(crate) global_tail_clock: AtomicU64,
}

/// Panic-safe RAII lease holding reserved global cache bytes until committed into a shard.
#[derive(Getter, Setter)]
pub(crate) struct GlobalByteLease<'a> {
    /// Global cache byte counter to release on rollback.
    #[get(pub(crate))]
    #[set(skip)]
    pub(crate) global_used: &'a AtomicU64,
    /// Reserved byte count still held by this lease (`0` once disarmed).
    #[get(pub(crate), type(copy))]
    #[set(pub(crate))]
    pub(crate) reserved: u64,
}

/// Atomic telemetry snapshot returned by [`ShardedOwnerCache::stats`].
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Getter, PartialEq, Serialize)]
pub struct CacheStats {
    /// Total cache hits recorded across all shards.
    #[get(type(copy))]
    pub(crate) hits: u64,
    /// Total cache misses recorded across all shards.
    #[get(type(copy))]
    pub(crate) misses: u64,
    /// Total capacity-driven and quota-driven LRU evictions across all shards.
    #[get(type(copy))]
    pub(crate) evictions: u64,
    /// Exact total cached bytes currently accounted across all shards.
    #[get(type(copy))]
    pub(crate) used_bytes: u64,
    /// Configured global byte ceiling across all owners.
    #[get(type(copy))]
    pub(crate) max_total_bytes: u64,
    /// Effective per-owner byte quota ceiling (clamped to `max_total_bytes`).
    #[get(type(copy))]
    pub(crate) max_owner_bytes: u64,
    /// Total live cached entries across all shards.
    #[get(type(copy))]
    pub(crate) entry_count: usize,
    /// Number of independent lock stripes (`16`).
    #[get(type(copy))]
    pub(crate) shard_count: usize,
}

/// 16-way sharded per-owner bounded LRU cache with fair per-owner byte quotas and atomic telemetry.
#[derive(Getter)]
pub struct ShardedOwnerCache<K, V> {
    /// Global byte cap across all owners.
    #[get(pub(crate), type(copy))]
    pub(crate) max_total_bytes: u64,
    /// Fair per-owner byte quota ceiling (clamped to `max_total_bytes`).
    #[get(pub(crate), type(copy))]
    pub(crate) max_owner_bytes: u64,
    /// Exact total cached bytes currently reserved or resident across all shards.
    #[get(pub(crate))]
    pub(crate) used_bytes: PaddedAtomicU64,
    /// Coarse global access clock advanced only on new-key insertions for cross-shard fallback.
    #[get(pub(crate))]
    pub(crate) clock: PaddedAtomicU64,
    /// Sixteen cache-line aligned lock stripes storing entries and local telemetry.
    #[get(pub(crate))]
    pub(crate) shards: Box<[CacheShardSlot<K, V>; SHARD_COUNT]>,
    /// Sixteen sharded per-owner accounting tables enabling lock-free byte telemetry.
    #[get(pub(crate))]
    pub(crate) owner_tables: [RwLock<HashMap<u64, Arc<OwnerEntry>, OwnerHashBuilder>>; SHARD_COUNT],
}

/// Telemetry snapshot returned by [`MemoryBudget::stats`].
#[derive(Clone, Copy, Debug, Default, Deserialize, Getter, PartialEq, Serialize)]
pub struct MemoryBudgetStats {
    /// Current reserved bytes across all owners.
    #[get(type(copy))]
    pub(crate) used_bytes: u64,
    /// Configured global byte limit.
    #[get(type(copy))]
    pub(crate) max_bytes: u64,
    /// Highest simultaneous reserved bytes observed since creation.
    #[get(type(copy))]
    pub(crate) peak_bytes: u64,
    /// Normalized utilization ratio in `[0.0, 1.0]` (`1.0` when `max_bytes == 0`).
    #[get(type(copy))]
    pub(crate) pressure_ratio: f64,
    /// Total successful reservations granted.
    #[get(type(copy))]
    pub(crate) reservations: u64,
    /// Total reservation attempts rejected due to budget exhaustion.
    #[get(type(copy))]
    pub(crate) rejections: u64,
    /// Number of owners currently holding non-zero byte reservations.
    #[get(type(copy))]
    pub(crate) active_owners: usize,
}

/// Lock-free atomic single-process RAM budget guard tracking global and per-owner reservations.
#[derive(Debug, Getter)]
pub struct MemoryBudget {
    /// Global byte ceiling enforced across all concurrent projects and tasks.
    #[get(pub(crate), type(copy))]
    pub(crate) max_bytes: u64,
    /// Exact total currently reserved bytes.
    #[get(pub(crate))]
    pub(crate) used_bytes: PaddedAtomicU64,
    /// High-water mark of simultaneous reserved bytes.
    #[get(pub(crate))]
    pub(crate) peak_bytes: PaddedAtomicU64,
    /// Cumulative successful reservation counter.
    #[get(pub(crate))]
    pub(crate) reservations: PaddedAtomicU64,
    /// Cumulative rejected reservation counter.
    #[get(pub(crate))]
    pub(crate) rejections: PaddedAtomicU64,
    /// Sixteen sharded per-owner atomic byte trackers.
    #[get(pub(crate))]
    pub(crate) owners: [RwLock<HashMap<u64, Arc<PaddedAtomicU64>, OwnerHashBuilder>>; SHARD_COUNT],
}

/// RAII reservation guard returning reserved bytes to its [`MemoryBudget`] on drop.
#[derive(Debug, Getter, Setter)]
pub struct MemoryReservation<'a> {
    /// Parent budget holding the reservation.
    #[get(pub(crate))]
    #[set(skip)]
    pub(crate) budget: &'a MemoryBudget,
    /// Owning project or task identifier.
    #[get(pub(crate), type(copy))]
    #[set(skip)]
    pub(crate) owner_id: u64,
    /// Reserved byte count to release on drop (`0` if disarmed via `into_raw`).
    #[get(pub(crate), type(copy))]
    #[set(pub(crate))]
    pub(crate) bytes: u64,
}

/// Telemetry snapshot returned by [`ParallelScheduler::stats`].
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Getter, PartialEq, Serialize)]
pub struct SchedulerStats {
    /// Bounded Rayon worker count configured for this scheduler.
    #[get(type(copy))]
    pub(crate) max_workers: usize,
    /// Maximum simultaneous top-level jobs permitted before queueing or load shedding.
    #[get(type(copy))]
    pub(crate) max_concurrent_jobs: usize,
    /// Number of top-level jobs currently executing.
    #[get(type(copy))]
    pub(crate) active_jobs: usize,
    /// Peak simultaneous top-level jobs observed since creation.
    #[get(type(copy))]
    pub(crate) peak_active_jobs: usize,
    /// Total top-level jobs completed without unwinding.
    #[get(type(copy))]
    pub(crate) completed_jobs: u64,
    /// Total non-blocking `try_run_bounded` calls rejected due to full permit saturation.
    #[get(type(copy))]
    pub(crate) rejected_jobs: u64,
}

/// Bounded scoped parallel execution coordinator preventing Rayon thread oversubscription.
#[derive(Debug, Getter)]
pub struct ParallelScheduler {
    /// Unique identifier for thread-local re-entrancy tracking.
    #[get(pub(crate), type(copy))]
    pub(crate) scheduler_id: u64,
    /// Bounded worker thread count (`>= 1`).
    #[get(pub(crate), type(copy))]
    pub(crate) max_workers: usize,
    /// Maximum concurrent top-level jobs permitted (`>= 1`).
    #[get(pub(crate), type(copy))]
    pub(crate) max_concurrent_jobs: usize,
    /// Remaining job permit count guarded for condition-variable waiting.
    #[get(pub(crate))]
    pub(crate) available_permits: Mutex<usize>,
    /// Condition variable waking blocked callers when a permit is returned.
    #[get(pub(crate))]
    pub(crate) permit_ready: Condvar,
    /// Lock-free count of currently executing top-level jobs.
    #[get(pub(crate))]
    pub(crate) active_jobs: PaddedAtomicUsize,
    /// Lock-free high-water mark of simultaneous top-level jobs.
    #[get(pub(crate))]
    pub(crate) peak_active_jobs: PaddedAtomicUsize,
    /// Lock-free counter of completed top-level jobs.
    #[get(pub(crate))]
    pub(crate) completed_jobs: PaddedAtomicU64,
    /// Lock-free counter of rejected non-blocking job submissions.
    #[get(pub(crate))]
    pub(crate) rejected_jobs: PaddedAtomicU64,
    /// Optional bounded Rayon pool (`None` on `wasm32` or single-worker mode).
    #[get(skip)]
    pub(crate) pool: Option<ThreadPool>,
}

/// Panic-safe RAII permit guard releasing a [`ParallelScheduler`] slot on drop.
#[derive(Getter)]
pub(crate) struct SchedulerPermitGuard<'a> {
    /// Parent scheduler owning the permit.
    #[get(pub(crate))]
    pub(crate) scheduler: &'a ParallelScheduler,
    /// Whether this guard actually acquired a permit (`false` for re-entrant nested calls).
    #[get(pub(crate), type(copy))]
    pub(crate) owns_permit: bool,
}

/// Panic-safe RAII guard propagating active outer scheduler IDs into a Rayon worker thread's TLS.
#[derive(Getter)]
pub(crate) struct InheritedSchedulersGuard {
    /// Exact scheduler IDs pushed by this guard that must be popped on drop.
    #[get(pub(crate))]
    pub(crate) pushed_ids: Vec<u64>,
}
