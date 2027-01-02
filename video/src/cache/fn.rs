use super::*;

/// Computes the deterministic shard index in `0..WORKSPACE_CACHE_SHARDS` for `key`.
///
/// # Arguments
/// - `WorkspaceCacheKey` - Composite `(project_id, cache_epoch, timestamp_ms)` key.
///
/// # Returns
/// - `usize` - Shard index in `0..16`.
pub(crate) fn workspace_shard_index(key: WorkspaceCacheKey) -> usize {
    let mut h: u64 = key.project_id.wrapping_mul(SHARD_HASH_MIX_A);
    h ^= key.cache_epoch.wrapping_mul(SHARD_HASH_MIX_B);
    h ^= key.timestamp_ms.wrapping_mul(SHARD_HASH_MIX_C);
    h ^= h >> 30;
    h = h.wrapping_mul(SHARD_HASH_MIX_B);
    h ^= h >> 27;
    h = h.wrapping_mul(SHARD_HASH_MIX_C);
    h ^= h >> 31;
    (h as usize) & (WORKSPACE_CACHE_SHARDS - 1)
}

/// Locks a [`CacheShard`] mutex, recovering cleanly from poison if necessary.
///
/// # Arguments
/// - `&Mutex<CacheShard>` - Target shard mutex.
///
/// # Returns
/// - `MutexGuard<'_, CacheShard>` - Active shard guard.
fn lock_shard(shard: &Mutex<CacheShard>) -> MutexGuard<'_, CacheShard> {
    shard
        .lock()
        .unwrap_or_else(|e: PoisonError<MutexGuard<'_, CacheShard>>| e.into_inner())
}

/// Detaches node `idx` from the doubly-linked LRU list of `shard` without removing its slot.
///
/// # Arguments
/// - `&mut CacheShard` - Target shard.
/// - `usize` - Live arena slot index to unlink.
fn shard_unlink(shard: &mut CacheShard, idx: usize) {
    let (prev, next): (Option<usize>, Option<usize>) = match shard.slots[idx].as_ref() {
        Some(node) => (node.prev, node.next),
        None => return,
    };
    if let Some(p) = prev {
        if let Some(p_node) = shard.slots[p].as_mut() {
            p_node.next = next;
        }
    } else {
        shard.head = next;
    }
    if let Some(n) = next {
        if let Some(n_node) = shard.slots[n].as_mut() {
            n_node.prev = prev;
        }
    } else {
        shard.tail = prev;
    }
    if let Some(node) = shard.slots[idx].as_mut() {
        node.prev = None;
        node.next = None;
    }
}

/// Appends detached node `idx` to the MRU tail of `shard`.
///
/// # Arguments
/// - `&mut CacheShard` - Target shard.
/// - `usize` - Detached arena slot index to link at tail.
fn shard_push_tail(shard: &mut CacheShard, idx: usize) {
    let old_tail: Option<usize> = shard.tail;
    if let Some(t) = old_tail {
        if let Some(t_node) = shard.slots[t].as_mut() {
            t_node.next = Some(idx);
        }
    } else {
        shard.head = Some(idx);
    }
    if let Some(node) = shard.slots[idx].as_mut() {
        node.prev = old_tail;
        node.next = None;
    }
    shard.tail = Some(idx);
}

/// Looks up `key` inside `shard`, promoting it to MRU and stamping `access_seq` in O(1).
///
/// # Arguments
/// - `&mut CacheShard` - Target shard.
/// - `WorkspaceCacheKey` - Composite frame key.
/// - `u64` - Global monotonic access sequence number.
///
/// # Returns
/// - `Option<Arc<Rgba32FImage>>` - Shared cached frame on hit.
fn shard_get(
    shard: &mut CacheShard,
    key: WorkspaceCacheKey,
    access_seq: u64,
) -> Option<Arc<Rgba32FImage>> {
    let idx: usize = *shard.index.get(&key)?;
    if shard.tail != Some(idx) {
        shard_unlink(shard, idx);
        shard_push_tail(shard, idx);
    }
    let node: &mut LruNode = shard.slots[idx].as_mut()?;
    node.access_seq = access_seq;
    Some(Arc::clone(&node.frame))
}

/// Removes `key` from `shard` in O(1), returning the removed [`LruNode`] for counter accounting and out-of-lock drop.
///
/// # Arguments
/// - `&mut CacheShard` - Target shard.
/// - `WorkspaceCacheKey` - Composite frame key to remove.
///
/// # Returns
/// - `Option<LruNode>` - Removed arena node if present.
fn shard_remove(shard: &mut CacheShard, key: WorkspaceCacheKey) -> Option<LruNode> {
    let idx: usize = shard.index.remove(&key)?;
    shard_unlink(shard, idx);
    let node: LruNode = shard.slots[idx].take()?;
    shard.free_slots.push(idx);
    Some(node)
}

/// Inserts or replaces `key` at the MRU tail of `shard`, returning any replaced [`LruNode`].
///
/// # Arguments
/// - `&mut CacheShard` - Target shard.
/// - `WorkspaceCacheKey` - Composite frame key.
/// - `Arc<Rgba32FImage>` - Shared linear frame payload.
/// - `usize` - Exact byte footprint of `frame`.
/// - `Arc<AtomicUsize>` - Exact per-project byte counter on which `bytes` was reserved.
/// - `u64` - Global monotonic access sequence number.
///
/// # Returns
/// - `Option<LruNode>` - Previous node if `key` was already present.
fn shard_insert(
    shard: &mut CacheShard,
    key: WorkspaceCacheKey,
    frame: Arc<Rgba32FImage>,
    bytes: usize,
    proj_counter: Arc<AtomicUsize>,
    access_seq: u64,
) -> Option<LruNode> {
    let replaced: Option<LruNode> = shard_remove(shard, key);
    let node: LruNode = LruNode {
        key,
        frame,
        bytes,
        proj_counter,
        access_seq,
        prev: None,
        next: None,
    };
    let idx: usize = if let Some(slot) = shard.free_slots.pop() {
        shard.slots[slot] = Some(node);
        slot
    } else {
        let next_idx: usize = shard.slots.len();
        shard.slots.push(Some(node));
        next_idx
    };
    shard.index.insert(key, idx);
    shard_push_tail(shard, idx);
    replaced
}

/// Finds the oldest (lowest `access_seq`) entry inside `shard` satisfying `predicate`.
///
/// # Arguments
/// - `&CacheShard` - Target shard.
/// - `F` - Predicate testing candidate `project_id`.
///
/// # Returns
/// - `Option<(WorkspaceCacheKey, u64)>` - Oldest matching key and its access stamp.
fn shard_peek_oldest_matching<F>(
    shard: &CacheShard,
    predicate: F,
) -> Option<(WorkspaceCacheKey, u64)>
where
    F: Fn(u64) -> bool,
{
    let mut cursor: Option<usize> = shard.head;
    while let Some(idx) = cursor {
        let Some(node) = shard.slots[idx].as_ref() else {
            break;
        };
        if predicate(node.key.project_id) {
            return Some((node.key, node.access_seq));
        }
        cursor = node.next;
    }
    None
}

/// Removes all entries in `shard` belonging to `project_id` with `cache_epoch < min_epoch` (or all if `min_epoch` is `None`).
///
/// # Arguments
/// - `&mut CacheShard` - Target shard.
/// - `u64` - Target project identifier.
/// - `Option<u64>` - Optional exclusive upper bound on `cache_epoch`.
///
/// # Returns
/// - `Vec<LruNode>` - Removed nodes carrying their exact reservation counters for atomic accounting and out-of-lock drop.
fn shard_remove_project(
    shard: &mut CacheShard,
    project_id: u64,
    min_epoch: Option<u64>,
) -> Vec<LruNode> {
    let victims: Vec<WorkspaceCacheKey> = shard
        .index
        .keys()
        .copied()
        .filter(|k: &WorkspaceCacheKey| {
            k.project_id == project_id && min_epoch.is_none_or(|ep: u64| k.cache_epoch < ep)
        })
        .collect();
    let mut removed: Vec<LruNode> = Vec::with_capacity(victims.len());
    for k in victims {
        if let Some(node) = shard_remove(shard, k) {
            removed.push(node);
        }
    }
    removed
}

/// Drains all live [`LruNode`] entries from `shard` for atomic counter accounting and out-of-lock drop.
///
/// # Arguments
/// - `&mut CacheShard` - Target shard to drain.
///
/// # Returns
/// - `Vec<LruNode>` - Drained arena nodes carrying their exact reservation counters.
fn shard_drain_all(shard: &mut CacheShard) -> Vec<LruNode> {
    let drained: Vec<LruNode> = shard.slots.drain(..).flatten().collect();
    shard.free_slots.clear();
    shard.index.clear();
    shard.head = None;
    shard.tail = None;
    drained
}

/// Retrieves or lazily creates the per-project atomic byte counter for `project_id`.
///
/// # Arguments
/// - `&VideoWorkspaceCache` - Parent workspace cache.
/// - `u64` - Project identifier.
///
/// # Returns
/// - `Arc<AtomicUsize>` - Shared atomic byte counter for `project_id`.
fn get_or_create_project_counter(cache: &VideoWorkspaceCache, project_id: u64) -> Arc<AtomicUsize> {
    {
        let reader: RwLockReadGuard<'_, HashMap<u64, Arc<AtomicUsize>>> =
            cache.project_usage.read().unwrap_or_else(
                |e: PoisonError<RwLockReadGuard<'_, HashMap<u64, Arc<AtomicUsize>>>>| {
                    e.into_inner()
                },
            );
        if let Some(counter) = reader.get(&project_id) {
            return Arc::clone(counter);
        }
    }
    let mut writer: RwLockWriteGuard<'_, HashMap<u64, Arc<AtomicUsize>>> =
        cache.project_usage.write().unwrap_or_else(
            |e: PoisonError<RwLockWriteGuard<'_, HashMap<u64, Arc<AtomicUsize>>>>| e.into_inner(),
        );
    Arc::clone(
        writer
            .entry(project_id)
            .or_insert_with(|| Arc::new(AtomicUsize::new(0))),
    )
}

/// Looks up the existing per-project atomic byte counter for `project_id` without allocating.
///
/// # Arguments
/// - `&VideoWorkspaceCache` - Parent workspace cache.
/// - `u64` - Project identifier.
///
/// # Returns
/// - `Option<Arc<AtomicUsize>>` - Existing atomic byte counter if registered.
fn find_project_counter(cache: &VideoWorkspaceCache, project_id: u64) -> Option<Arc<AtomicUsize>> {
    let reader: RwLockReadGuard<'_, HashMap<u64, Arc<AtomicUsize>>> =
        cache.project_usage.read().unwrap_or_else(
            |e: PoisonError<RwLockReadGuard<'_, HashMap<u64, Arc<AtomicUsize>>>>| e.into_inner(),
        );
    reader.get(&project_id).cloned()
}

/// Snapshots current per-project byte usage across all registered projects without holding any shard lock.
///
/// # Arguments
/// - `&VideoWorkspaceCache` - Parent workspace cache.
///
/// # Returns
/// - `HashMap<u64, usize>` - Current resident bytes per project identifier.
fn snapshot_project_usage(cache: &VideoWorkspaceCache) -> HashMap<u64, usize> {
    let reader: RwLockReadGuard<'_, HashMap<u64, Arc<AtomicUsize>>> =
        cache.project_usage.read().unwrap_or_else(
            |e: PoisonError<RwLockReadGuard<'_, HashMap<u64, Arc<AtomicUsize>>>>| e.into_inner(),
        );
    let mut snap: HashMap<u64, usize> = HashMap::with_capacity(reader.len());
    for (&pid, counter) in reader.iter() {
        let b: usize = counter.load(Ordering::Acquire);
        if b > 0 {
            snap.insert(pid, b);
        }
    }
    snap
}

/// Atomically reserves `add` bytes in `counter` if the resulting total does not exceed `limit`.
///
/// # Arguments
/// - `&AtomicUsize` - Target byte usage counter.
/// - `usize` - Bytes to reserve.
/// - `usize` - Inclusive upper budget limit in bytes.
///
/// # Returns
/// - `bool` - True when reservation succeeded.
fn try_reserve_atomic(counter: &AtomicUsize, add: usize, limit: usize) -> bool {
    let mut cur: usize = counter.load(Ordering::Acquire);
    loop {
        let Some(next) = cur.checked_add(add) else {
            return false;
        };
        if next > limit {
            return false;
        }
        match counter.compare_exchange_weak(cur, next, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => return true,
            Err(actual) => cur = actual,
        }
    }
}

/// Prunes zeroed, unreferenced per-project counters from `cache.project_usage` without holding any shard lock.
///
/// # Arguments
/// - `&VideoWorkspaceCache` - Parent workspace cache.
/// - `Option<u64>` - Specific `project_id` to prune, or `None` to prune all idle zeroed projects.
fn prune_unused_project_counters(cache: &VideoWorkspaceCache, specific_pid: Option<u64>) {
    let mut writer: RwLockWriteGuard<'_, HashMap<u64, Arc<AtomicUsize>>> =
        cache.project_usage.write().unwrap_or_else(
            |e: PoisonError<RwLockWriteGuard<'_, HashMap<u64, Arc<AtomicUsize>>>>| e.into_inner(),
        );
    if let Some(pid) = specific_pid {
        let should_remove: bool = writer
            .get_mut(&pid)
            .is_some_and(|c: &mut Arc<AtomicUsize>| {
                Arc::get_mut(c).is_some() && c.load(Ordering::Acquire) == 0
            });
        if should_remove {
            writer.remove(&pid);
        }
    } else {
        writer.retain(|_: &u64, c: &mut Arc<AtomicUsize>| {
            Arc::get_mut(c).is_none() || c.load(Ordering::Acquire) > 0
        });
    }
}

/// Evicts the globally oldest entry across all 16 shards satisfying `predicate` without nesting locks.
///
/// # Arguments
/// - `&VideoWorkspaceCache` - Parent workspace cache.
/// - `F` - Predicate selecting eligible victim `project_id`s.
///
/// # Returns
/// - `Option<bool>` - `Some(true)` if evicted, `Some(false)` if another thread concurrently removed the chosen victim, or `None` if no matching entry existed.
fn evict_oldest_matching<F>(cache: &VideoWorkspaceCache, predicate: F) -> Option<bool>
where
    F: Fn(u64) -> bool,
{
    let mut best: Option<(usize, WorkspaceCacheKey, u64)> = None;
    for (shard_idx, shard_mutex) in cache.shards.iter().enumerate() {
        let guard: MutexGuard<'_, CacheShard> = lock_shard(shard_mutex);
        if let Some((key, seq)) = shard_peek_oldest_matching(&guard, &predicate) {
            let is_older: bool = match best {
                Some((_, _, best_seq)) => seq < best_seq,
                None => true,
            };
            if is_older {
                best = Some((shard_idx, key, seq));
            }
        }
    }
    let (victim_shard, victim_key, _): (usize, WorkspaceCacheKey, u64) = best?;
    let (removed_node, emptied_project): (Option<LruNode>, bool) = {
        let mut guard: MutexGuard<'_, CacheShard> = lock_shard(&cache.shards[victim_shard]);
        let rem: Option<LruNode> = shard_remove(&mut guard, victim_key);
        let mut became_zero: bool = false;
        if let Some(node) = rem.as_ref() {
            let _: usize = cache.entry_count.fetch_sub(1, Ordering::AcqRel);
            let _: usize = cache.used_bytes.fetch_sub(node.bytes, Ordering::AcqRel);
            let prev: usize = node.proj_counter.fetch_sub(node.bytes, Ordering::AcqRel);
            became_zero = prev == node.bytes;
            let _: u64 = cache.evictions.fetch_add(1, Ordering::Relaxed);
        }
        (rem, became_zero)
    };
    let evicted: bool = removed_node.is_some();
    drop(removed_node);
    if emptied_project {
        prune_unused_project_counters(cache, Some(victim_key.project_id));
    }
    if evicted { Some(true) } else { Some(false) }
}

/// Evicts one victim to restore global RAM budget while protecting projects at or below their fair share.
///
/// # Arguments
/// - `&VideoWorkspaceCache` - Parent workspace cache.
/// - `u64` - Incoming project identifier requesting space.
/// - `usize` - Incoming frame footprint in bytes.
///
/// # Returns
/// - `Option<bool>` - `Some(true)` if evicted, `Some(false)` if raced, or `None` when callers should yield briefly.
fn evict_one_global_fair(
    cache: &VideoWorkspaceCache,
    incoming_pid: u64,
    frame_bytes: usize,
) -> Option<bool> {
    let usage: HashMap<u64, usize> = snapshot_project_usage(cache);
    let mut active_projects: usize = usage.len();
    if !usage.contains_key(&incoming_pid) {
        active_projects += 1;
    }
    let fair_share: usize = cache.max_bytes / active_projects.max(1);
    let has_over_share: bool = usage.iter().any(|(&pid, &bytes): (&u64, &usize)| {
        let effective: usize = if pid == incoming_pid {
            bytes.saturating_add(frame_bytes)
        } else {
            bytes
        };
        effective > fair_share
    });
    match evict_oldest_matching(cache, |pid: u64| {
        let base: usize = usage.get(&pid).copied().unwrap_or(0);
        let effective: usize = if pid == incoming_pid {
            base.saturating_add(frame_bytes)
        } else {
            base
        };
        effective > fair_share
    }) {
        Some(made_eviction) => return Some(made_eviction),
        None if has_over_share => return None,
        None => {}
    }
    evict_oldest_matching(cache, |_: u64| true)
}

/// Constructs an initialized [`VideoWorkspaceCache`] with 16 shards and normalized byte caps.
///
/// # Arguments
/// - `usize` - Global RAM cap in bytes.
/// - `usize` - Per-project fair quota in bytes (clamped to `<= max_bytes`).
///
/// # Returns
/// - `VideoWorkspaceCache` - Ready sharded multi-project frame cache.
pub(crate) fn workspace_cache_new(
    max_bytes: usize,
    max_project_bytes: usize,
) -> VideoWorkspaceCache {
    let clamped_project_cap: usize = max_project_bytes.min(max_bytes);
    let shards: [Mutex<CacheShard>; WORKSPACE_CACHE_SHARDS] =
        from_fn(|_: usize| Mutex::new(CacheShard::default()));
    VideoWorkspaceCache {
        shards,
        max_bytes,
        max_project_bytes: clamped_project_cap,
        used_bytes: AtomicUsize::new(0),
        entry_count: AtomicUsize::new(0),
        hits: AtomicU64::new(0),
        misses: AtomicU64::new(0),
        evictions: AtomicU64::new(0),
        access_clock: AtomicU64::new(0),
        project_usage: RwLock::new(HashMap::new()),
    }
}

/// Looks up `(project_id, cache_epoch, timestamp_ms)` in `cache`, updating LRU recency and hit/miss counters.
///
/// # Arguments
/// - `&VideoWorkspaceCache` - Shared workspace cache.
/// - `u64` - Owning project identifier.
/// - `u64` - Cache invalidation epoch.
/// - `u64` - Timeline timestamp in milliseconds.
///
/// # Returns
/// - `Option<Arc<Rgba32FImage>>` - Shared cached frame on hit.
pub(crate) fn workspace_cache_get(
    cache: &VideoWorkspaceCache,
    project_id: u64,
    cache_epoch: u64,
    timestamp_ms: u64,
) -> Option<Arc<Rgba32FImage>> {
    let key: WorkspaceCacheKey = WorkspaceCacheKey {
        project_id,
        cache_epoch,
        timestamp_ms,
    };
    let shard_idx: usize = workspace_shard_index(key);
    let seq: u64 = cache.access_clock.fetch_add(1, Ordering::Relaxed) + 1;
    let found: Option<Arc<Rgba32FImage>> = {
        let mut guard: MutexGuard<'_, CacheShard> = lock_shard(&cache.shards[shard_idx]);
        shard_get(&mut guard, key, seq)
    };
    if found.is_some() {
        let _: u64 = cache.hits.fetch_add(1, Ordering::Relaxed);
    } else {
        let _: u64 = cache.misses.fetch_add(1, Ordering::Relaxed);
    }
    found
}

/// Inserts a rendered frame into `cache` while enforcing strict per-project quota and global RAM limits.
///
/// # Arguments
/// - `&VideoWorkspaceCache` - Shared workspace cache.
/// - `u64` - Owning project identifier.
/// - `u64` - Cache invalidation epoch.
/// - `u64` - Timeline timestamp in milliseconds.
/// - `Arc<Rgba32FImage>` - Shared linear RGBA32F frame.
///
/// # Returns
/// - `bool` - True when the frame was stored; false if rejected by zero/oversize budget.
pub(crate) fn workspace_cache_insert(
    cache: &VideoWorkspaceCache,
    project_id: u64,
    cache_epoch: u64,
    timestamp_ms: u64,
    frame: Arc<Rgba32FImage>,
) -> bool {
    let frame_bytes: usize = frame.as_raw().len() * size_of::<f32>();
    if frame_bytes == 0
        || cache.max_bytes == 0
        || cache.max_project_bytes == 0
        || frame_bytes > cache.max_bytes
        || frame_bytes > cache.max_project_bytes
    {
        return false;
    }
    let key: WorkspaceCacheKey = WorkspaceCacheKey {
        project_id,
        cache_epoch,
        timestamp_ms,
    };
    let target_shard: usize = workspace_shard_index(key);
    let proj_counter: Arc<AtomicUsize> = get_or_create_project_counter(cache, project_id);
    let old_node: Option<LruNode> = {
        let mut guard: MutexGuard<'_, CacheShard> = lock_shard(&cache.shards[target_shard]);
        let rem: Option<LruNode> = shard_remove(&mut guard, key);
        if let Some(node) = rem.as_ref() {
            let _: usize = cache.entry_count.fetch_sub(1, Ordering::AcqRel);
            let _: usize = cache.used_bytes.fetch_sub(node.bytes, Ordering::AcqRel);
            let _: usize = node.proj_counter.fetch_sub(node.bytes, Ordering::AcqRel);
        }
        rem
    };
    drop(old_node);
    let mut reserved: bool = false;
    let mut stalls: usize = 0;
    while stalls < MAX_EVICT_STALLS {
        if !try_reserve_atomic(&proj_counter, frame_bytes, cache.max_project_bytes) {
            match evict_oldest_matching(cache, |pid: u64| pid == project_id) {
                Some(true) => {
                    stalls = 0;
                    continue;
                }
                Some(false) => {
                    stalls += 1;
                    continue;
                }
                None => {
                    stalls += 1;
                    thread::yield_now();
                    continue;
                }
            }
        }
        if try_reserve_atomic(&cache.used_bytes, frame_bytes, cache.max_bytes) {
            reserved = true;
            break;
        }
        let _: usize = proj_counter.fetch_sub(frame_bytes, Ordering::AcqRel);
        match evict_one_global_fair(cache, project_id, frame_bytes) {
            Some(true) => {
                stalls = 0;
            }
            Some(false) => {
                stalls += 1;
            }
            None => {
                stalls += 1;
                thread::yield_now();
            }
        }
    }
    if !reserved {
        return false;
    }
    let seq: u64 = cache.access_clock.fetch_add(1, Ordering::Relaxed) + 1;
    let replaced_node: Option<LruNode> = {
        let mut guard: MutexGuard<'_, CacheShard> = lock_shard(&cache.shards[target_shard]);
        let replaced: Option<LruNode> = shard_insert(
            &mut guard,
            key,
            frame,
            frame_bytes,
            Arc::clone(&proj_counter),
            seq,
        );
        if let Some(old) = replaced.as_ref() {
            let _: usize = cache.used_bytes.fetch_sub(old.bytes, Ordering::AcqRel);
            let _: usize = old.proj_counter.fetch_sub(old.bytes, Ordering::AcqRel);
        } else {
            let _: usize = cache.entry_count.fetch_add(1, Ordering::AcqRel);
        }
        replaced
    };
    drop(replaced_node);
    true
}

/// Evicts cached frames belonging to `project_id` across all 16 shards (optionally only epochs `< min_epoch`).
///
/// # Arguments
/// - `&VideoWorkspaceCache` - Shared workspace cache.
/// - `u64` - Project identifier whose entries should be removed.
/// - `Option<u64>` - Optional exclusive upper epoch bound (`None` evicts entire project).
///
/// # Returns
/// - `usize` - Total number of frames evicted.
pub(crate) fn workspace_cache_evict_project(
    cache: &VideoWorkspaceCache,
    project_id: u64,
    min_epoch: Option<u64>,
) -> usize {
    let mut total_count: usize = 0;
    for shard_mutex in &cache.shards {
        let removed_nodes: Vec<LruNode> = {
            let mut guard: MutexGuard<'_, CacheShard> = lock_shard(shard_mutex);
            let nodes: Vec<LruNode> = shard_remove_project(&mut guard, project_id, min_epoch);
            let c: usize = nodes.len();
            if c > 0 {
                let mut total_bytes: usize = 0;
                for node in &nodes {
                    total_bytes += node.bytes;
                    let _: usize = node.proj_counter.fetch_sub(node.bytes, Ordering::AcqRel);
                }
                let _: usize = cache.entry_count.fetch_sub(c, Ordering::AcqRel);
                let _: usize = cache.used_bytes.fetch_sub(total_bytes, Ordering::AcqRel);
                let _: u64 = cache.evictions.fetch_add(c as u64, Ordering::Relaxed);
            }
            nodes
        };
        total_count += removed_nodes.len();
        drop(removed_nodes);
    }
    if min_epoch.is_none() {
        prune_unused_project_counters(cache, Some(project_id));
    }
    total_count
}

/// Clears all 16 shards and resets telemetry counters safely without breaking concurrent reservations.
///
/// # Arguments
/// - `&VideoWorkspaceCache` - Shared workspace cache to clear.
pub(crate) fn workspace_cache_clear(cache: &VideoWorkspaceCache) {
    for shard_mutex in &cache.shards {
        let drained: Vec<LruNode> = {
            let mut guard: MutexGuard<'_, CacheShard> = lock_shard(shard_mutex);
            let nodes: Vec<LruNode> = shard_drain_all(&mut guard);
            let c: usize = nodes.len();
            if c > 0 {
                let mut total_bytes: usize = 0;
                for node in &nodes {
                    total_bytes += node.bytes;
                    let _: usize = node.proj_counter.fetch_sub(node.bytes, Ordering::AcqRel);
                }
                let _: usize = cache.entry_count.fetch_sub(c, Ordering::AcqRel);
                let _: usize = cache.used_bytes.fetch_sub(total_bytes, Ordering::AcqRel);
            }
            nodes
        };
        drop(drained);
    }
    cache.hits.store(0, Ordering::Relaxed);
    cache.misses.store(0, Ordering::Relaxed);
    cache.evictions.store(0, Ordering::Relaxed);
    prune_unused_project_counters(cache, None);
}

/// Reads current atomic resident bytes for `project_id`.
///
/// # Arguments
/// - `&VideoWorkspaceCache` - Shared workspace cache.
/// - `u64` - Project identifier.
///
/// # Returns
/// - `usize` - Current resident bytes attributed to `project_id`.
pub(crate) fn workspace_cache_project_bytes(cache: &VideoWorkspaceCache, project_id: u64) -> usize {
    find_project_counter(cache, project_id).map_or(0, |counter: Arc<AtomicUsize>| {
        counter.load(Ordering::Acquire)
    })
}

/// Collects a point-in-time [`WorkspaceCacheStats`] telemetry snapshot.
///
/// # Arguments
/// - `&VideoWorkspaceCache` - Shared workspace cache.
///
/// # Returns
/// - `WorkspaceCacheStats` - Current hit, miss, eviction, memory and entry telemetry.
pub(crate) fn workspace_cache_stats(cache: &VideoWorkspaceCache) -> WorkspaceCacheStats {
    WorkspaceCacheStats {
        hits: cache.hits.load(Ordering::Relaxed),
        misses: cache.misses.load(Ordering::Relaxed),
        evictions: cache.evictions.load(Ordering::Relaxed),
        used_bytes: cache.used_bytes.load(Ordering::Acquire),
        max_bytes: cache.max_bytes,
        max_project_bytes: cache.max_project_bytes,
        entry_count: cache.entry_count.load(Ordering::Relaxed),
    }
}
