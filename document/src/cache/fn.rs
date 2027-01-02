use super::*;

/// Allocates a unique nonzero monotonic document identifier for sharded cache isolation.
///
/// # Returns
///
/// - `u64` - Unique document identifier.
pub(crate) fn allocate_doc_id() -> u64 {
    NEXT_DOC_ID.fetch_add(1, Ordering::Relaxed)
}

/// Allocates a shared RAII cache-partition ownership guard with a fresh unique document identifier.
///
/// # Returns
///
/// - `Arc<DocCacheGuard>` - Reference-counted cache owner auto-evicting on final drop.
pub(crate) fn allocate_doc_cache_owner() -> Arc<DocCacheGuard> {
    Arc::new(DocCacheGuard {
        doc_id: allocate_doc_id(),
    })
}

/// Maps a document identifier to its shard index in `0..RENDER_CACHE_SHARDS`.
///
/// # Arguments
///
/// - `u64` - Document identifier.
///
/// # Returns
///
/// - `usize` - Shard slot index.
fn shard_index(doc_id: u64) -> usize {
    (doc_id as usize) & (RENDER_CACHE_SHARDS - 1)
}

/// Returns a reference to the initialized 16-way sharded process-wide render cache.
///
/// # Returns
///
/// - `&'static ShardedRenderCache` - Global sharded render cache.
fn sharded_render_cache() -> &'static ShardedRenderCache {
    RENDER_CACHE.get_or_init(|| ShardedRenderCache {
        shards: from_fn(|_: usize| Mutex::new(CacheShard::default())),
        budget_bytes: AtomicUsize::new(MAX_CACHE_TOTAL_BYTES),
        global_bytes: AtomicUsize::new(0),
        global_entries: AtomicUsize::new(0),
        active_docs: AtomicUsize::new(0),
        global_hits: AtomicU64::new(0),
        global_misses: AtomicU64::new(0),
        global_evictions: AtomicU64::new(0),
    })
}

/// Records a cache hit for `doc_id` in both per-document and global telemetry.
///
/// # Arguments
///
/// - `&ShardedRenderCache` - Global sharded cache.
/// - `&mut CacheShard` - Locked owning shard.
/// - `u64` - Owning document identifier.
fn record_hit(cache: &ShardedRenderCache, shard: &mut CacheShard, doc_id: u64) {
    let st: &mut DocCacheStats = shard.doc_stats.entry(doc_id).or_default();
    st.hits = st.hits.saturating_add(1);
    cache.global_hits.fetch_add(1, Ordering::Relaxed);
}

/// Records a cache miss for `doc_id` in both per-document and global telemetry.
///
/// # Arguments
///
/// - `&ShardedRenderCache` - Global sharded cache.
/// - `&mut CacheShard` - Locked owning shard.
/// - `u64` - Owning document identifier.
fn record_miss(cache: &ShardedRenderCache, shard: &mut CacheShard, doc_id: u64) {
    let st: &mut DocCacheStats = shard.doc_stats.entry(doc_id).or_default();
    st.misses = st.misses.saturating_add(1);
    cache.global_misses.fetch_add(1, Ordering::Relaxed);
}

/// Accounts for one newly inserted entry of `bytes` belonging to `doc_id`.
///
/// # Arguments
///
/// - `&ShardedRenderCache` - Global sharded cache.
/// - `&mut CacheShard` - Locked owning shard.
/// - `u64` - Owning document identifier.
/// - `usize` - Payload byte footprint.
fn record_insert(cache: &ShardedRenderCache, shard: &mut CacheShard, doc_id: u64, bytes: usize) {
    let st: &mut DocCacheStats = shard.doc_stats.entry(doc_id).or_default();
    if st.bytes == 0 && bytes > 0 {
        cache.active_docs.fetch_add(1, Ordering::Relaxed);
    }
    st.bytes = st.bytes.saturating_add(bytes);
    st.entries = st.entries.saturating_add(1);
    shard.shard_bytes = shard.shard_bytes.saturating_add(bytes);
    shard.shard_entries = shard.shard_entries.saturating_add(1);
    cache.global_bytes.fetch_add(bytes, Ordering::Relaxed);
    cache.global_entries.fetch_add(1, Ordering::Relaxed);
}

/// Accounts for one removed or evicted entry of `bytes` belonging to `doc_id`.
///
/// # Arguments
///
/// - `&ShardedRenderCache` - Global sharded cache.
/// - `&mut CacheShard` - Locked owning shard.
/// - `u64` - Owning document identifier.
/// - `usize` - Payload byte footprint removed.
/// - `bool` - Whether removal counts as an eviction.
fn record_remove(
    cache: &ShardedRenderCache,
    shard: &mut CacheShard,
    doc_id: u64,
    bytes: usize,
    is_eviction: bool,
) {
    if let Some(st) = shard.doc_stats.get_mut(&doc_id) {
        let was_active: bool = st.bytes > 0;
        st.bytes = st.bytes.saturating_sub(bytes);
        st.entries = st.entries.saturating_sub(1);
        if was_active && st.bytes == 0 {
            cache.active_docs.fetch_sub(1, Ordering::Relaxed);
        }
    }
    shard.shard_bytes = shard.shard_bytes.saturating_sub(bytes);
    shard.shard_entries = shard.shard_entries.saturating_sub(1);
    cache.global_bytes.fetch_sub(bytes, Ordering::Relaxed);
    cache.global_entries.fetch_sub(1, Ordering::Relaxed);
    if is_eviction {
        cache.global_evictions.fetch_add(1, Ordering::Relaxed);
    }
}

/// Evicts the single oldest entry owned exclusively by `doc_id` from `shard`.
///
/// # Arguments
///
/// - `&ShardedRenderCache` - Global sharded cache.
/// - `&mut CacheShard` - Locked shard.
/// - `u64` - Target document identifier to evict from.
///
/// # Returns
///
/// - `bool` - `true` when an entry was evicted.
fn evict_oldest_for_doc(cache: &ShardedRenderCache, shard: &mut CacheShard, doc_id: u64) -> bool {
    if let Some(pos) = shard
        .composites
        .iter()
        .position(|e: &CompositeCacheEntry| e.doc_id == doc_id)
        && let Some(old) = shard.composites.remove(pos)
    {
        record_remove(cache, shard, doc_id, old.bytes, true);
        return true;
    }
    if let Some(pos) = shard
        .style_halos
        .iter()
        .position(|e: &StyleHalosCacheEntry| e.doc_id == doc_id)
        && let Some(old) = shard.style_halos.remove(pos)
    {
        record_remove(cache, shard, doc_id, old.halos.bytes, true);
        return true;
    }
    if let Some(pos) = shard
        .smarts
        .iter()
        .position(|e: &SmartCacheEntry| e.doc_id == doc_id)
        && let Some(old) = shard.smarts.remove(pos)
    {
        record_remove(cache, shard, doc_id, old.bytes, true);
        return true;
    }
    if let Some(pos) = shard
        .shapes
        .iter()
        .position(|e: &ShapeCacheEntry| e.doc_id == doc_id)
        && let Some(old) = shard.shapes.remove(pos)
    {
        record_remove(cache, shard, doc_id, old.bytes, true);
        return true;
    }
    if let Some(pos) = shard
        .texts
        .iter()
        .position(|e: &TextCacheEntry| e.doc_id == doc_id)
        && let Some(old) = shard.texts.remove(pos)
    {
        record_remove(cache, shard, doc_id, old.bytes, true);
        return true;
    }
    if let Some(pos) = shard
        .vector_masks
        .iter()
        .position(|e: &VectorMaskCacheEntry| e.doc_id == doc_id)
        && let Some(old) = shard.vector_masks.remove(pos)
    {
        record_remove(cache, shard, doc_id, old.bytes, true);
        return true;
    }
    if let Some(pos) = shard
        .feathered_masks
        .iter()
        .position(|e: &FeatheredMaskCacheEntry| e.doc_id == doc_id)
        && let Some(old) = shard.feathered_masks.remove(pos)
    {
        record_remove(cache, shard, doc_id, old.bytes, true);
        return true;
    }
    false
}

/// Drains every cached entry across all 16 shards as evictions when the global budget reaches zero.
///
/// # Arguments
///
/// - `&ShardedRenderCache` - Global sharded cache.
fn drain_all_cached_entries_as_evictions(cache: &ShardedRenderCache) {
    for shard_lock in &cache.shards {
        if let Ok(mut shard) = shard_lock.lock() {
            let drained_bytes: usize = shard.shard_bytes;
            let drained_entries: usize = shard.shard_entries;
            let mut drained_active: usize = 0;
            for st in shard.doc_stats.values_mut() {
                if st.bytes > 0 {
                    drained_active = drained_active.saturating_add(1);
                }
                st.bytes = 0;
                st.entries = 0;
            }
            shard.vector_masks.clear();
            shard.feathered_masks.clear();
            shard.shapes.clear();
            shard.texts.clear();
            shard.smarts.clear();
            shard.style_halos.clear();
            shard.composites.clear();
            shard.shard_bytes = 0;
            shard.shard_entries = 0;
            if drained_bytes > 0 {
                cache
                    .global_bytes
                    .fetch_sub(drained_bytes, Ordering::Relaxed);
            }
            if drained_entries > 0 {
                cache
                    .global_entries
                    .fetch_sub(drained_entries, Ordering::Relaxed);
                cache
                    .global_evictions
                    .fetch_add(drained_entries as u64, Ordering::Relaxed);
            }
            if drained_active > 0 {
                cache
                    .active_docs
                    .fetch_sub(drained_active, Ordering::Relaxed);
            }
        }
    }
}

/// Evicts oldest entries from the globally largest consuming documents until total footprint fits the budget.
///
/// Implements work-conserving max-min water-filling fairness across all 16 shards while acquiring at most
/// one shard lock at a time so smaller or well-behaved projects are never evicted by a heavier sibling.
///
/// # Arguments
///
/// - `&ShardedRenderCache` - Global sharded cache.
/// - `Option<u64>` - Document identifier preferred as tie-breaker when multiple documents share the maximum footprint.
fn evict_over_quota_globally(cache: &ShardedRenderCache, prefer_doc_id: Option<u64>) {
    let mut consecutive_misses: usize = 0;
    loop {
        let budget: usize = cache.budget_bytes.load(Ordering::Relaxed);
        if budget == 0 {
            drain_all_cached_entries_as_evictions(cache);
            return;
        }
        if cache.global_bytes.load(Ordering::Relaxed) <= budget {
            return;
        }
        let mut max_bytes: usize = 0;
        let mut max_count: usize = 0;
        let mut second_max_bytes: usize = 0;
        for shard_lock in &cache.shards {
            if let Ok(shard) = shard_lock.lock() {
                for st in shard.doc_stats.values() {
                    if st.bytes > max_bytes {
                        second_max_bytes = max_bytes;
                        max_bytes = st.bytes;
                        max_count = 1;
                    } else if st.bytes == max_bytes && max_bytes > 0 {
                        max_count = max_count.saturating_add(1);
                    } else if st.bytes < max_bytes && st.bytes > second_max_bytes {
                        second_max_bytes = st.bytes;
                    }
                }
            }
        }
        if max_bytes == 0 {
            return;
        }
        let target_floor: usize = if max_count > 1 {
            max_bytes.saturating_sub(1)
        } else {
            second_max_bytes
        };
        let start_shard: usize = prefer_doc_id.map_or(0, shard_index);
        let mut evicted_any: bool = false;
        for offset in 0..RENDER_CACHE_SHARDS {
            let cur_budget: usize = cache.budget_bytes.load(Ordering::Relaxed);
            if cur_budget == 0 {
                drain_all_cached_entries_as_evictions(cache);
                return;
            }
            if cache.global_bytes.load(Ordering::Relaxed) <= cur_budget {
                return;
            }
            let s_idx: usize = (start_shard + offset) & (RENDER_CACHE_SHARDS - 1);
            if let Ok(mut shard) = cache.shards[s_idx].lock() {
                let mut victims: Vec<u64> = shard
                    .doc_stats
                    .iter()
                    .filter_map(|(&id, st): (&u64, &DocCacheStats)| {
                        (st.bytes >= max_bytes).then_some(id)
                    })
                    .collect();
                if let Some(pref) = prefer_doc_id
                    && let Some(pos) = victims.iter().position(|&id: &u64| id == pref)
                {
                    victims.swap(0, pos);
                }
                for id in victims {
                    let mut doc_evicted: bool = false;
                    while cache.global_bytes.load(Ordering::Relaxed)
                        > cache.budget_bytes.load(Ordering::Relaxed)
                    {
                        let cur_doc_bytes: usize = shard
                            .doc_stats
                            .get(&id)
                            .map_or(0, |st: &DocCacheStats| st.bytes);
                        if cur_doc_bytes == 0 || (doc_evicted && cur_doc_bytes <= target_floor) {
                            break;
                        }
                        if !evict_oldest_for_doc(cache, &mut shard, id) {
                            break;
                        }
                        doc_evicted = true;
                        evicted_any = true;
                    }
                    if cache.global_bytes.load(Ordering::Relaxed)
                        <= cache.budget_bytes.load(Ordering::Relaxed)
                    {
                        return;
                    }
                }
            }
        }
        if evicted_any {
            consecutive_misses = 0;
        } else {
            consecutive_misses += 1;
            if consecutive_misses >= RENDER_CACHE_SHARDS {
                return;
            }
        }
    }
}

/// Clears all cached raster, mask, style-halo, and composite entries across all 16 shards.
pub(crate) fn clear_global_render_cache() {
    let cache: &ShardedRenderCache = sharded_render_cache();
    for shard_lock in &cache.shards {
        if let Ok(mut shard) = shard_lock.lock() {
            let drained_bytes: usize = shard.shard_bytes;
            let drained_entries: usize = shard.shard_entries;
            let drained_active: usize = shard
                .doc_stats
                .values()
                .filter(|st: &&DocCacheStats| st.bytes > 0)
                .count();
            shard.vector_masks.clear();
            shard.feathered_masks.clear();
            shard.shapes.clear();
            shard.texts.clear();
            shard.smarts.clear();
            shard.style_halos.clear();
            shard.composites.clear();
            shard.doc_stats.clear();
            shard.shard_bytes = 0;
            shard.shard_entries = 0;
            if drained_bytes > 0 {
                cache
                    .global_bytes
                    .fetch_sub(drained_bytes, Ordering::Relaxed);
            }
            if drained_entries > 0 {
                cache
                    .global_entries
                    .fetch_sub(drained_entries, Ordering::Relaxed);
            }
            if drained_active > 0 {
                cache
                    .active_docs
                    .fetch_sub(drained_active, Ordering::Relaxed);
            }
        }
    }
    cache.global_hits.store(0, Ordering::Relaxed);
    cache.global_misses.store(0, Ordering::Relaxed);
    cache.global_evictions.store(0, Ordering::Relaxed);
}

/// Removes all cached entries owned by `doc_id` from its locked shard and updates counters.
///
/// # Arguments
///
/// - `&ShardedRenderCache` - Global sharded cache.
/// - `&mut CacheShard` - Locked owning shard.
/// - `u64` - Owning document identifier.
/// - `bool` - Whether to also delete the telemetry slot from `doc_stats`.
fn purge_doc_from_shard(
    cache: &ShardedRenderCache,
    shard: &mut CacheShard,
    doc_id: u64,
    drop_stats: bool,
) {
    let has_entries: bool = shard
        .doc_stats
        .get(&doc_id)
        .is_some_and(|st: &DocCacheStats| st.entries > 0 || st.bytes > 0);
    if has_entries {
        let mut removed_bytes: usize = 0;
        let mut removed_entries: usize = 0;
        shard.vector_masks.retain(|e: &VectorMaskCacheEntry| {
            if e.doc_id == doc_id {
                removed_bytes = removed_bytes.saturating_add(e.bytes);
                removed_entries = removed_entries.saturating_add(1);
                false
            } else {
                true
            }
        });
        shard.feathered_masks.retain(|e: &FeatheredMaskCacheEntry| {
            if e.doc_id == doc_id {
                removed_bytes = removed_bytes.saturating_add(e.bytes);
                removed_entries = removed_entries.saturating_add(1);
                false
            } else {
                true
            }
        });
        shard.shapes.retain(|e: &ShapeCacheEntry| {
            if e.doc_id == doc_id {
                removed_bytes = removed_bytes.saturating_add(e.bytes);
                removed_entries = removed_entries.saturating_add(1);
                false
            } else {
                true
            }
        });
        shard.texts.retain(|e: &TextCacheEntry| {
            if e.doc_id == doc_id {
                removed_bytes = removed_bytes.saturating_add(e.bytes);
                removed_entries = removed_entries.saturating_add(1);
                false
            } else {
                true
            }
        });
        shard.smarts.retain(|e: &SmartCacheEntry| {
            if e.doc_id == doc_id {
                removed_bytes = removed_bytes.saturating_add(e.bytes);
                removed_entries = removed_entries.saturating_add(1);
                false
            } else {
                true
            }
        });
        shard.style_halos.retain(|e: &StyleHalosCacheEntry| {
            if e.doc_id == doc_id {
                removed_bytes = removed_bytes.saturating_add(e.halos.bytes);
                removed_entries = removed_entries.saturating_add(1);
                false
            } else {
                true
            }
        });
        shard.composites.retain(|e: &CompositeCacheEntry| {
            if e.doc_id == doc_id {
                removed_bytes = removed_bytes.saturating_add(e.bytes);
                removed_entries = removed_entries.saturating_add(1);
                false
            } else {
                true
            }
        });
        if let Some(st) = shard.doc_stats.get_mut(&doc_id) {
            if st.bytes > 0 {
                cache.active_docs.fetch_sub(1, Ordering::Relaxed);
            }
            st.bytes = 0;
            st.entries = 0;
        }
        if removed_bytes > 0 {
            shard.shard_bytes = shard.shard_bytes.saturating_sub(removed_bytes);
            cache
                .global_bytes
                .fetch_sub(removed_bytes, Ordering::Relaxed);
        }
        if removed_entries > 0 {
            shard.shard_entries = shard.shard_entries.saturating_sub(removed_entries);
            cache
                .global_entries
                .fetch_sub(removed_entries, Ordering::Relaxed);
        }
    }
    if drop_stats {
        shard.doc_stats.remove(&doc_id);
    }
}

/// Evicts all render cache entries belonging exclusively to `doc_id` without locking sibling shards.
///
/// # Arguments
///
/// - `u64` - Owning document identifier.
pub(crate) fn evict_doc_render_cache(doc_id: u64) {
    let Some(cache) = RENDER_CACHE.get() else {
        return;
    };
    let idx: usize = shard_index(doc_id);
    if let Ok(mut shard) = cache.shards[idx].lock() {
        purge_doc_from_shard(cache, &mut shard, doc_id, false);
    }
}

/// Evicts all cached entries and drops telemetry metadata when a document owner is destroyed.
///
/// # Arguments
///
/// - `u64` - Destroyed document identifier.
pub(crate) fn release_doc_render_cache(doc_id: u64) {
    let Some(cache) = RENDER_CACHE.get() else {
        return;
    };
    let idx: usize = shard_index(doc_id);
    if let Ok(mut shard) = cache.shards[idx].lock() {
        if !shard.doc_stats.contains_key(&doc_id) {
            return;
        }
        purge_doc_from_shard(cache, &mut shard, doc_id, true);
    }
}

/// Updates the global single-process render cache byte budget and immediately trims over-quota entries.
///
/// # Arguments
///
/// - `usize` - Maximum global cache footprint in bytes.
pub(crate) fn set_global_render_cache_budget(max_bytes: usize) {
    let cache: &ShardedRenderCache = sharded_render_cache();
    cache.budget_bytes.store(max_bytes, Ordering::Relaxed);
    evict_over_quota_globally(cache, None);
}

/// Reads the configured global single-process render cache byte budget.
///
/// # Returns
///
/// - `usize` - Configured global byte limit.
pub(crate) fn get_global_render_cache_budget() -> usize {
    sharded_render_cache().budget_bytes.load(Ordering::Relaxed)
}

/// Returns atomic global telemetry paired with exact per-document stats for `doc_id`.
///
/// # Arguments
///
/// - `u64` - Queried document identifier.
///
/// # Returns
///
/// - `RenderCacheStats` - Global and per-document render cache snapshot.
pub(crate) fn query_render_cache_stats(doc_id: u64) -> RenderCacheStats {
    let cache: &ShardedRenderCache = sharded_render_cache();
    let idx: usize = shard_index(doc_id);
    let doc_st: DocCacheStats = cache.shards[idx]
        .lock()
        .ok()
        .and_then(|shard: MutexGuard<'_, CacheShard>| shard.doc_stats.get(&doc_id).copied())
        .unwrap_or_default();
    RenderCacheStats {
        global_bytes: cache.global_bytes.load(Ordering::Relaxed),
        global_hits: cache.global_hits.load(Ordering::Relaxed),
        global_misses: cache.global_misses.load(Ordering::Relaxed),
        global_evictions: cache.global_evictions.load(Ordering::Relaxed),
        global_entries: cache.global_entries.load(Ordering::Relaxed),
        active_documents: cache.active_docs.load(Ordering::Relaxed),
        doc_id,
        doc_bytes: doc_st.bytes,
        doc_hits: doc_st.hits,
        doc_misses: doc_st.misses,
        doc_entries: doc_st.entries,
    }
}

/// Compares two optional mask `Arc` handles by pointer identity.
///
/// # Arguments
///
/// - `&Option<Arc<[f32]>>` - First mask handle.
/// - `&Option<Arc<[f32]>>` - Second mask handle.
///
/// # Returns
///
/// - `bool` - `true` when both are `None` or point to the identical allocation.
fn opt_mask_arc_eq(a: &Option<Arc<[f32]>>, b: &Option<Arc<[f32]>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => Arc::ptr_eq(x, y),
        _ => false,
    }
}

/// Compares two [`LayerFingerprint`] snapshots for exact render equality.
///
/// # Arguments
///
/// - `&LayerFingerprint` - First fingerprint.
/// - `&LayerFingerprint` - Second fingerprint.
///
/// # Returns
///
/// - `bool` - `true` when every render-affecting property matches bit-for-bit.
fn layer_fp_eq(a: &LayerFingerprint, b: &LayerFingerprint) -> bool {
    Arc::ptr_eq(&a.image_arc, &b.image_arc)
        && opt_mask_arc_eq(&a.mask_arc, &b.mask_arc)
        && a.visible == b.visible
        && a.opacity_bits == b.opacity_bits
        && a.blend == b.blend
        && a.clipped == b.clipped
        && a.mask_enabled == b.mask_enabled
        && a.mask_density_bits == b.mask_density_bits
        && a.mask_feather_bits == b.mask_feather_bits
        && a.curves_bits == b.curves_bits
        && a.fill_opacity_bits == b.fill_opacity_bits
        && a.blend_if_bits == b.blend_if_bits
        && a.blend_if_config == b.blend_if_config
        && a.group_id == b.group_id
        && a.adjustment == b.adjustment
        && a.style == b.style
        && a.style_visible == b.style_visible
        && a.vector_mask == b.vector_mask
}

/// Compares two [`GroupFingerprint`] snapshots for exact render equality.
///
/// # Arguments
///
/// - `&GroupFingerprint` - First fingerprint.
/// - `&GroupFingerprint` - Second fingerprint.
///
/// # Returns
///
/// - `bool` - `true` when every group render property matches.
fn group_fp_eq(a: &GroupFingerprint, b: &GroupFingerprint) -> bool {
    a.id == b.id
        && a.parent_group_id == b.parent_group_id
        && a.visible == b.visible
        && a.opacity_bits == b.opacity_bits
        && a.blend == b.blend
        && a.clipped == b.clipped
        && opt_mask_arc_eq(&a.mask_arc, &b.mask_arc)
        && a.mask_enabled == b.mask_enabled
}

/// Compares two [`CompositeCacheKey`] snapshots for exact equality.
///
/// # Arguments
///
/// - `&CompositeCacheKey` - First key.
/// - `&CompositeCacheKey` - Second key.
///
/// # Returns
///
/// - `bool` - `true` when dimensions, groups, and all layers match.
fn composite_key_eq(a: &CompositeCacheKey, b: &CompositeCacheKey) -> bool {
    a.doc_dims == b.doc_dims
        && a.layers.len() == b.layers.len()
        && a.groups.len() == b.groups.len()
        && a.layers
            .iter()
            .zip(b.layers.iter())
            .all(|(x, y): (&LayerFingerprint, &LayerFingerprint)| layer_fp_eq(x, y))
        && a.groups
            .iter()
            .zip(b.groups.iter())
            .all(|(x, y): (&GroupFingerprint, &GroupFingerprint)| group_fp_eq(x, y))
}

/// Compares two [`StyleHalosKey`] snapshots for exact silhouette and style equality.
///
/// # Arguments
///
/// - `&StyleHalosKey` - First key.
/// - `&StyleHalosKey` - Second key.
///
/// # Returns
///
/// - `bool` - `true` when silhouette inputs and style parameters match identically.
fn style_halos_key_eq(a: &StyleHalosKey, b: &StyleHalosKey) -> bool {
    a.doc_dims == b.doc_dims
        && Arc::ptr_eq(&a.image_arc, &b.image_arc)
        && opt_mask_arc_eq(&a.mask_arc, &b.mask_arc)
        && a.mask_enabled == b.mask_enabled
        && a.mask_density_bits == b.mask_density_bits
        && a.mask_feather_bits == b.mask_feather_bits
        && a.opacity_bits == b.opacity_bits
        && a.adjustment == b.adjustment
        && a.vector_mask == b.vector_mask
        && a.style == b.style
}

/// Builds a [`CompositeCacheKey`] for the full document snapshot.
///
/// # Arguments
///
/// - `&State` - Document snapshot.
/// - `(u32, u32)` - Document dimensions `(width, height)`.
///
/// # Returns
///
/// - `CompositeCacheKey` - Full-stack fingerprint key.
pub(crate) fn build_composite_key(state: &State, doc_dims: (u32, u32)) -> CompositeCacheKey {
    CompositeCacheKey {
        layers: state
            .get_layers()
            .iter()
            .map(LayerFingerprint::from_layer)
            .collect(),
        groups: state
            .get_groups()
            .iter()
            .map(GroupFingerprint::from_group)
            .collect(),
        doc_dims,
    }
}

/// Builds a [`StyleHalosKey`] for one unclipped layer with an active style.
///
/// # Arguments
///
/// - `&Layer` - Source layer.
/// - `&LayerStyle` - Active layer style.
/// - `(u32, u32)` - Full document dimensions `(width, height)`.
///
/// # Returns
///
/// - `StyleHalosKey` - Content-addressed style halo cache key.
pub(crate) fn build_style_halos_key(
    layer: &Layer,
    style: &LayerStyle,
    doc_dims: (u32, u32),
) -> StyleHalosKey {
    StyleHalosKey {
        image_arc: Arc::clone(layer.get_image()),
        adjustment: layer
            .get_adjustment()
            .filter(|adj: &&LayerAdjustment| adj.is_fill_layer())
            .cloned(),
        mask_arc: layer.mask.as_ref().map(Arc::clone),
        mask_enabled: layer.get_mask_enabled(),
        mask_density_bits: layer.get_mask_density().to_bits(),
        mask_feather_bits: layer.get_mask_feather().to_bits(),
        vector_mask: layer
            .get_vector_mask()
            .filter(|vm: &&VectorMask| vm.get_enabled())
            .cloned(),
        opacity_bits: layer.get_opacity().to_bits(),
        doc_dims,
        style: style.clone(),
    }
}

/// Looks up an already-cached full-frame [`VectorMask`] coverage plane without computing on miss.
///
/// # Arguments
///
/// - `u64` - Owning document identifier.
/// - `&VectorMask` - Vector mask definition.
/// - `(u32, u32)` - Full document `(width, height)`.
///
/// # Returns
///
/// - `Option<Arc<[f32]>>` - Cached full-frame plane when present.
pub(crate) fn lookup_vector_mask_cached(
    doc_id: u64,
    mask: &VectorMask,
    dims: (u32, u32),
) -> Option<Arc<[f32]>> {
    let cache: &ShardedRenderCache = sharded_render_cache();
    let mut shard: MutexGuard<'_, CacheShard> = cache.shards[shard_index(doc_id)].lock().ok()?;
    let Some(pos) = shard
        .vector_masks
        .iter()
        .position(|e: &VectorMaskCacheEntry| {
            e.doc_id == doc_id && e.dims == dims && e.mask == *mask
        })
    else {
        record_miss(cache, &mut shard, doc_id);
        return None;
    };
    let entry: VectorMaskCacheEntry = shard.vector_masks.remove(pos)?;
    let plane: Arc<[f32]> = Arc::clone(&entry.plane);
    shard.vector_masks.push_back(entry);
    record_hit(cache, &mut shard, doc_id);
    Some(plane)
}

/// Looks up or computes and caches a full-frame [`VectorMask`] coverage plane.
///
/// # Arguments
///
/// - `u64` - Owning document identifier.
/// - `&VectorMask` - Vector mask definition.
/// - `(u32, u32)` - Full document `(width, height)`.
///
/// # Returns
///
/// - `Arc<[f32]>` - Full-frame linear coverage plane.
pub(crate) fn cached_vector_mask(doc_id: u64, mask: &VectorMask, dims: (u32, u32)) -> Arc<[f32]> {
    if let Some(hit) = lookup_vector_mask_cached(doc_id, mask, dims) {
        return hit;
    }
    let computed: Arc<[f32]> = Arc::from(rasterize_vector_mask(mask, dims));
    let bytes: usize = computed.len() * 4;
    let cache: &ShardedRenderCache = sharded_render_cache();
    let mut needs_global_trim: bool = false;
    if bytes > 0
        && let Ok(mut shard) = cache.shards[shard_index(doc_id)].lock()
    {
        let budget: usize = cache.budget_bytes.load(Ordering::Relaxed);
        let exists: bool = shard.vector_masks.iter().any(|e: &VectorMaskCacheEntry| {
            e.doc_id == doc_id && e.dims == dims && e.mask == *mask
        });
        if !exists && bytes <= budget {
            while shard
                .vector_masks
                .iter()
                .filter(|e: &&VectorMaskCacheEntry| e.doc_id == doc_id)
                .count()
                >= MAX_VECTOR_MASK_CACHE
            {
                if let Some(pos) = shard
                    .vector_masks
                    .iter()
                    .position(|e: &VectorMaskCacheEntry| e.doc_id == doc_id)
                    && let Some(old) = shard.vector_masks.remove(pos)
                {
                    record_remove(cache, &mut shard, doc_id, old.bytes, true);
                }
            }
            record_insert(cache, &mut shard, doc_id, bytes);
            shard.vector_masks.push_back(VectorMaskCacheEntry {
                doc_id,
                dims,
                mask: mask.clone(),
                plane: Arc::clone(&computed),
                bytes,
            });
            needs_global_trim = cache.global_bytes.load(Ordering::Relaxed) > budget;
        }
    }
    if needs_global_trim {
        evict_over_quota_globally(cache, Some(doc_id));
    }
    computed
}

/// Looks up an already-cached full-frame feathered raster mask without computing on miss.
///
/// # Arguments
///
/// - `u64` - Owning document identifier.
/// - `&Arc<[f32]>` - Raw raster mask allocation.
/// - `(u32, u32)` - Full document `(width, height)`.
/// - `f32` - Feather radius in pixels.
///
/// # Returns
///
/// - `Option<Arc<[f32]>>` - Cached feathered mask plane when present.
pub(crate) fn lookup_feathered_mask_cached(
    doc_id: u64,
    src_arc: &Arc<[f32]>,
    dims: (u32, u32),
    feather: f32,
) -> Option<Arc<[f32]>> {
    let fbits: u32 = feather.to_bits();
    let cache: &ShardedRenderCache = sharded_render_cache();
    let mut shard: MutexGuard<'_, CacheShard> = cache.shards[shard_index(doc_id)].lock().ok()?;
    let Some(pos) = shard
        .feathered_masks
        .iter()
        .position(|e: &FeatheredMaskCacheEntry| {
            e.doc_id == doc_id
                && e.dims == dims
                && e.feather_bits == fbits
                && Arc::ptr_eq(&e.src_arc, src_arc)
        })
    else {
        record_miss(cache, &mut shard, doc_id);
        return None;
    };
    let entry: FeatheredMaskCacheEntry = shard.feathered_masks.remove(pos)?;
    let plane: Arc<[f32]> = Arc::clone(&entry.plane);
    shard.feathered_masks.push_back(entry);
    record_hit(cache, &mut shard, doc_id);
    Some(plane)
}

/// Looks up or computes and caches a full-frame feathered raster mask plane.
///
/// # Arguments
///
/// - `u64` - Owning document identifier.
/// - `&Arc<[f32]>` - Raw raster mask allocation.
/// - `(u32, u32)` - Full document `(width, height)`.
/// - `f32` - Feather radius in pixels.
///
/// # Returns
///
/// - `Arc<[f32]>` - Full-frame blurred mask plane.
pub(crate) fn cached_feathered_mask(
    doc_id: u64,
    src_arc: &Arc<[f32]>,
    dims: (u32, u32),
    feather: f32,
) -> Arc<[f32]> {
    if let Some(hit) = lookup_feathered_mask_cached(doc_id, src_arc, dims, feather) {
        return hit;
    }
    let fbits: u32 = feather.to_bits();
    let computed: Arc<[f32]> = Arc::from(fast_blur_plane(src_arc, dims, feather));
    let bytes: usize = computed.len() * 4;
    let cache: &ShardedRenderCache = sharded_render_cache();
    let mut needs_global_trim: bool = false;
    if bytes > 0
        && let Ok(mut shard) = cache.shards[shard_index(doc_id)].lock()
    {
        let budget: usize = cache.budget_bytes.load(Ordering::Relaxed);
        let exists: bool = shard
            .feathered_masks
            .iter()
            .any(|e: &FeatheredMaskCacheEntry| {
                e.doc_id == doc_id
                    && e.dims == dims
                    && e.feather_bits == fbits
                    && Arc::ptr_eq(&e.src_arc, src_arc)
            });
        if !exists && bytes <= budget {
            while shard
                .feathered_masks
                .iter()
                .filter(|e: &&FeatheredMaskCacheEntry| e.doc_id == doc_id)
                .count()
                >= MAX_FEATHERED_MASK_CACHE
            {
                if let Some(pos) = shard
                    .feathered_masks
                    .iter()
                    .position(|e: &FeatheredMaskCacheEntry| e.doc_id == doc_id)
                    && let Some(old) = shard.feathered_masks.remove(pos)
                {
                    record_remove(cache, &mut shard, doc_id, old.bytes, true);
                }
            }
            record_insert(cache, &mut shard, doc_id, bytes);
            shard.feathered_masks.push_back(FeatheredMaskCacheEntry {
                doc_id,
                src_arc: Arc::clone(src_arc),
                dims,
                feather_bits: fbits,
                plane: Arc::clone(&computed),
                bytes,
            });
            needs_global_trim = cache.global_bytes.load(Ordering::Relaxed) > budget;
        }
    }
    if needs_global_trim {
        evict_over_quota_globally(cache, Some(doc_id));
    }
    computed
}

/// Looks up or computes and caches a rasterized [`ShapeLayer`] image.
///
/// # Arguments
///
/// - `u64` - Owning document identifier.
/// - `&ShapeLayer` - Shape specification.
/// - `(u32, u32)` - Target canvas `(width, height)`.
///
/// # Returns
///
/// - `Rgba32FImage` - Rasterized shape image.
pub(crate) fn cached_shape_raster(
    doc_id: u64,
    shape: &ShapeLayer,
    dims: (u32, u32),
) -> Rgba32FImage {
    let cache: &ShardedRenderCache = sharded_render_cache();
    if let Ok(mut shard) = cache.shards[shard_index(doc_id)].lock() {
        if let Some(pos) = shard.shapes.iter().position(|e: &ShapeCacheEntry| {
            e.doc_id == doc_id && e.dims == dims && e.shape == *shape
        }) && let Some(entry) = shard.shapes.remove(pos)
        {
            let hit: Arc<Rgba32FImage> = Arc::clone(&entry.image);
            shard.shapes.push_back(entry);
            record_hit(cache, &mut shard, doc_id);
            return hit.as_ref().clone();
        }
        record_miss(cache, &mut shard, doc_id);
    }
    let rendered: Rgba32FImage = rasterize_shape_layer(shape, dims);
    let bytes: usize = rendered.as_raw().len() * 4;
    let mut needs_global_trim: bool = false;
    if bytes > 0
        && let Ok(mut shard) = cache.shards[shard_index(doc_id)].lock()
    {
        let budget: usize = cache.budget_bytes.load(Ordering::Relaxed);
        let exists: bool = shard
            .shapes
            .iter()
            .any(|e: &ShapeCacheEntry| e.doc_id == doc_id && e.dims == dims && e.shape == *shape);
        if !exists && bytes <= budget {
            while shard
                .shapes
                .iter()
                .filter(|e: &&ShapeCacheEntry| e.doc_id == doc_id)
                .count()
                >= MAX_SHAPE_CACHE
            {
                if let Some(pos) = shard
                    .shapes
                    .iter()
                    .position(|e: &ShapeCacheEntry| e.doc_id == doc_id)
                    && let Some(old) = shard.shapes.remove(pos)
                {
                    record_remove(cache, &mut shard, doc_id, old.bytes, true);
                }
            }
            record_insert(cache, &mut shard, doc_id, bytes);
            shard.shapes.push_back(ShapeCacheEntry {
                doc_id,
                dims,
                shape: shape.clone(),
                image: Arc::new(rendered.clone()),
                bytes,
            });
            needs_global_trim = cache.global_bytes.load(Ordering::Relaxed) > budget;
        }
    }
    if needs_global_trim {
        evict_over_quota_globally(cache, Some(doc_id));
    }
    rendered
}

/// Looks up or computes and caches a rasterized [`TextLayerData`] image.
///
/// # Arguments
///
/// - `u64` - Owning document identifier.
/// - `&TextLayerData` - Typography specification.
/// - `(u32, u32)` - Target canvas `(width, height)`.
///
/// # Returns
///
/// - `Rgba32FImage` - Rasterized text image.
pub(crate) fn cached_text_raster(
    doc_id: u64,
    data: &TextLayerData,
    dims: (u32, u32),
) -> Rgba32FImage {
    let cache: &ShardedRenderCache = sharded_render_cache();
    if let Ok(mut shard) = cache.shards[shard_index(doc_id)].lock() {
        if let Some(pos) = shard
            .texts
            .iter()
            .position(|e: &TextCacheEntry| e.doc_id == doc_id && e.dims == dims && e.text == *data)
            && let Some(entry) = shard.texts.remove(pos)
        {
            let hit: Arc<Rgba32FImage> = Arc::clone(&entry.image);
            shard.texts.push_back(entry);
            record_hit(cache, &mut shard, doc_id);
            return hit.as_ref().clone();
        }
        record_miss(cache, &mut shard, doc_id);
    }
    let rendered: Rgba32FImage = rasterize_text_layer(data, dims);
    let bytes: usize = rendered.as_raw().len() * 4;
    let mut needs_global_trim: bool = false;
    if bytes > 0
        && let Ok(mut shard) = cache.shards[shard_index(doc_id)].lock()
    {
        let budget: usize = cache.budget_bytes.load(Ordering::Relaxed);
        let exists: bool = shard
            .texts
            .iter()
            .any(|e: &TextCacheEntry| e.doc_id == doc_id && e.dims == dims && e.text == *data);
        if !exists && bytes <= budget {
            while shard
                .texts
                .iter()
                .filter(|e: &&TextCacheEntry| e.doc_id == doc_id)
                .count()
                >= MAX_TEXT_CACHE
            {
                if let Some(pos) = shard
                    .texts
                    .iter()
                    .position(|e: &TextCacheEntry| e.doc_id == doc_id)
                    && let Some(old) = shard.texts.remove(pos)
                {
                    record_remove(cache, &mut shard, doc_id, old.bytes, true);
                }
            }
            record_insert(cache, &mut shard, doc_id, bytes);
            shard.texts.push_back(TextCacheEntry {
                doc_id,
                dims,
                text: data.clone(),
                image: Arc::new(rendered.clone()),
                bytes,
            });
            needs_global_trim = cache.global_bytes.load(Ordering::Relaxed) > budget;
        }
    }
    if needs_global_trim {
        evict_over_quota_globally(cache, Some(doc_id));
    }
    rendered
}

/// Looks up or evaluates and caches a rendered [`SmartObject`] canvas image.
///
/// # Arguments
///
/// - `u64` - Owning document identifier.
/// - `&SmartObject` - Smart Object descriptor.
/// - `(u32, u32)` - Target canvas `(width, height)`.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Rendered canvas image or error.
pub(crate) fn cached_smart_raster(
    doc_id: u64,
    smart: &SmartObject,
    dims: (u32, u32),
) -> Result<Rgba32FImage, String> {
    let source_arc: &Arc<Rgba32FImage> = smart.source_arc();
    let mat: [[f64; 3]; 3] = smart.get_transform();
    let transform_bits: [[u64; 3]; 3] = [
        [
            mat[0][0].to_bits(),
            mat[0][1].to_bits(),
            mat[0][2].to_bits(),
        ],
        [
            mat[1][0].to_bits(),
            mat[1][1].to_bits(),
            mat[1][2].to_bits(),
        ],
        [
            mat[2][0].to_bits(),
            mat[2][1].to_bits(),
            mat[2][2].to_bits(),
        ],
    ];
    let filter_kind: ResampleFilter = smart.get_resample_filter();
    let filters: &[SmartFilter] = smart.get_filters();
    let cache: &ShardedRenderCache = sharded_render_cache();
    if let Ok(mut shard) = cache.shards[shard_index(doc_id)].lock() {
        if let Some(pos) = shard.smarts.iter().position(|e: &SmartCacheEntry| {
            e.doc_id == doc_id
                && e.dims == dims
                && e.transform_bits == transform_bits
                && e.resample_filter == filter_kind
                && Arc::ptr_eq(&e.source_arc, source_arc)
                && e.filters.as_slice() == filters
        }) && let Some(entry) = shard.smarts.remove(pos)
        {
            let hit: Arc<Rgba32FImage> = Arc::clone(&entry.image);
            shard.smarts.push_back(entry);
            record_hit(cache, &mut shard, doc_id);
            return Ok(hit.as_ref().clone());
        }
        record_miss(cache, &mut shard, doc_id);
    }
    let rendered: Rgba32FImage = render_smart_object(smart, dims)?;
    let bytes: usize = rendered.as_raw().len() * 4;
    let mut needs_global_trim: bool = false;
    if bytes > 0
        && let Ok(mut shard) = cache.shards[shard_index(doc_id)].lock()
    {
        let budget: usize = cache.budget_bytes.load(Ordering::Relaxed);
        let exists: bool = shard.smarts.iter().any(|e: &SmartCacheEntry| {
            e.doc_id == doc_id
                && e.dims == dims
                && e.transform_bits == transform_bits
                && e.resample_filter == filter_kind
                && Arc::ptr_eq(&e.source_arc, source_arc)
                && e.filters.as_slice() == filters
        });
        if !exists && bytes <= budget {
            while shard
                .smarts
                .iter()
                .filter(|e: &&SmartCacheEntry| e.doc_id == doc_id)
                .count()
                >= MAX_SMART_CACHE
            {
                if let Some(pos) = shard
                    .smarts
                    .iter()
                    .position(|e: &SmartCacheEntry| e.doc_id == doc_id)
                    && let Some(old) = shard.smarts.remove(pos)
                {
                    record_remove(cache, &mut shard, doc_id, old.bytes, true);
                }
            }
            record_insert(cache, &mut shard, doc_id, bytes);
            shard.smarts.push_back(SmartCacheEntry {
                doc_id,
                source_arc: Arc::clone(source_arc),
                dims,
                transform_bits,
                resample_filter: filter_kind,
                filters: filters.to_vec(),
                image: Arc::new(rendered.clone()),
                bytes,
            });
            needs_global_trim = cache.global_bytes.load(Ordering::Relaxed) > budget;
        }
    }
    if needs_global_trim {
        evict_over_quota_globally(cache, Some(doc_id));
    }
    Ok(rendered)
}

/// Looks up precomputed full-frame [`CachedStyleHalos`] for an unclipped styled layer without computing on miss.
///
/// # Arguments
///
/// - `u64` - Owning document identifier.
/// - `&StyleHalosKey` - Content-addressed silhouette and style key.
///
/// # Returns
///
/// - `Option<Arc<CachedStyleHalos>>` - Cached full-frame halos when present.
pub(crate) fn lookup_style_halos_full(
    doc_id: u64,
    key: &StyleHalosKey,
) -> Option<Arc<CachedStyleHalos>> {
    let cache: &ShardedRenderCache = sharded_render_cache();
    let mut shard: MutexGuard<'_, CacheShard> = cache.shards[shard_index(doc_id)].lock().ok()?;
    let Some(pos) = shard
        .style_halos
        .iter()
        .position(|e: &StyleHalosCacheEntry| e.doc_id == doc_id && style_halos_key_eq(&e.key, key))
    else {
        record_miss(cache, &mut shard, doc_id);
        return None;
    };
    let entry: StyleHalosCacheEntry = shard.style_halos.remove(pos)?;
    let halos: Arc<CachedStyleHalos> = Arc::clone(&entry.halos);
    shard.style_halos.push_back(entry);
    record_hit(cache, &mut shard, doc_id);
    Some(halos)
}

/// Stores full-frame [`CachedStyleHalos`] into the sharded bounded LRU cache.
///
/// # Arguments
///
/// - `u64` - Owning document identifier.
/// - `StyleHalosKey` - Silhouette and style key.
/// - `Arc<CachedStyleHalos>` - Computed full-frame halos.
pub(crate) fn store_style_halos_full(
    doc_id: u64,
    key: StyleHalosKey,
    halos: Arc<CachedStyleHalos>,
) {
    let bytes: usize = halos.bytes;
    if bytes == 0 {
        return;
    }
    let cache: &ShardedRenderCache = sharded_render_cache();
    let mut needs_global_trim: bool = false;
    if let Ok(mut shard) = cache.shards[shard_index(doc_id)].lock() {
        let budget: usize = cache.budget_bytes.load(Ordering::Relaxed);
        let exists: bool = shard
            .style_halos
            .iter()
            .any(|e: &StyleHalosCacheEntry| e.doc_id == doc_id && style_halos_key_eq(&e.key, &key));
        if !exists && bytes <= budget {
            while shard
                .style_halos
                .iter()
                .filter(|e: &&StyleHalosCacheEntry| e.doc_id == doc_id)
                .count()
                >= MAX_STYLE_HALO_CACHE
            {
                if let Some(pos) = shard
                    .style_halos
                    .iter()
                    .position(|e: &StyleHalosCacheEntry| e.doc_id == doc_id)
                    && let Some(old) = shard.style_halos.remove(pos)
                {
                    record_remove(cache, &mut shard, doc_id, old.halos.bytes, true);
                }
            }
            record_insert(cache, &mut shard, doc_id, bytes);
            shard
                .style_halos
                .push_back(StyleHalosCacheEntry { doc_id, key, halos });
            needs_global_trim = cache.global_bytes.load(Ordering::Relaxed) > budget;
        }
    }
    if needs_global_trim {
        evict_over_quota_globally(cache, Some(doc_id));
    }
}

/// Looks up an exact cached full-frame or prefix composite image.
///
/// # Arguments
///
/// - `u64` - Owning document identifier.
/// - `&CompositeCacheKey` - Stack fingerprint key.
///
/// # Returns
///
/// - `Option<Arc<Rgba32FImage>>` - Cached composite when present.
pub(crate) fn lookup_composite_cache(
    doc_id: u64,
    key: &CompositeCacheKey,
) -> Option<Arc<Rgba32FImage>> {
    let cache: &ShardedRenderCache = sharded_render_cache();
    let mut shard: MutexGuard<'_, CacheShard> = cache.shards[shard_index(doc_id)].lock().ok()?;
    let Some(pos) = shard
        .composites
        .iter()
        .position(|e: &CompositeCacheEntry| e.doc_id == doc_id && composite_key_eq(&e.key, key))
    else {
        record_miss(cache, &mut shard, doc_id);
        return None;
    };
    let entry: CompositeCacheEntry = shard.composites.remove(pos)?;
    let img: Arc<Rgba32FImage> = Arc::clone(&entry.image);
    shard.composites.push_back(entry);
    record_hit(cache, &mut shard, doc_id);
    Some(img)
}

/// Looks up the longest cached bottom-prefix composite matching the leading layers of an ungrouped document.
///
/// # Arguments
///
/// - `u64` - Owning document identifier.
/// - `&CompositeCacheKey` - Target full-document fingerprint key.
///
/// # Returns
///
/// - `Option<(usize, Arc<Rgba32FImage>)>` - `(prefix_layer_count, cached_canvas)` when a valid prefix matches.
pub(crate) fn lookup_prefix_composite(
    doc_id: u64,
    key: &CompositeCacheKey,
) -> Option<(usize, Arc<Rgba32FImage>)> {
    if !key.groups.is_empty() || key.layers.len() < 2 {
        return None;
    }
    let cache: &ShardedRenderCache = sharded_render_cache();
    let mut shard: MutexGuard<'_, CacheShard> = cache.shards[shard_index(doc_id)].lock().ok()?;
    let mut best_idx: Option<usize> = None;
    let mut best_len: usize = 0;
    for (idx, entry) in shard.composites.iter().enumerate() {
        let k: usize = entry.key.layers.len();
        let meta_mismatch: bool = entry.doc_id != doc_id
            || !entry.key.groups.is_empty()
            || entry.key.doc_dims != key.doc_dims;
        let too_short: bool = k == 0 || k <= best_len;
        let len_mismatch: bool = too_short || k >= key.layers.len();
        if meta_mismatch || len_mismatch {
            continue;
        }
        if key.layers[k].clipped {
            continue;
        }
        let matches: bool = entry
            .key
            .layers
            .iter()
            .zip(key.layers[..k].iter())
            .all(|(a, b): (&LayerFingerprint, &LayerFingerprint)| layer_fp_eq(a, b));
        if matches {
            best_len = k;
            best_idx = Some(idx);
        }
    }
    let idx: usize = best_idx?;
    let entry: CompositeCacheEntry = shard.composites.remove(idx)?;
    let img: Arc<Rgba32FImage> = Arc::clone(&entry.image);
    shard.composites.push_back(entry);
    record_hit(cache, &mut shard, doc_id);
    Some((best_len, img))
}

/// Stores a rendered composite (full-document or bottom prefix) into the sharded bounded LRU cache.
///
/// # Arguments
///
/// - `u64` - Owning document identifier.
/// - `CompositeCacheKey` - Stack fingerprint key.
/// - `Arc<Rgba32FImage>` - Rendered linear RGBA32F image.
pub(crate) fn store_composite_cache(doc_id: u64, key: CompositeCacheKey, image: Arc<Rgba32FImage>) {
    let bytes: usize = image.as_raw().len() * 4;
    if bytes == 0 {
        return;
    }
    let cache: &ShardedRenderCache = sharded_render_cache();
    let mut needs_global_trim: bool = false;
    if let Ok(mut shard) = cache.shards[shard_index(doc_id)].lock() {
        let budget: usize = cache.budget_bytes.load(Ordering::Relaxed);
        let exists: bool = shard
            .composites
            .iter()
            .any(|e: &CompositeCacheEntry| e.doc_id == doc_id && composite_key_eq(&e.key, &key));
        if !exists && bytes <= budget {
            while shard
                .composites
                .iter()
                .filter(|e: &&CompositeCacheEntry| e.doc_id == doc_id)
                .count()
                >= MAX_COMPOSITE_CACHE
            {
                if let Some(pos) = shard
                    .composites
                    .iter()
                    .position(|e: &CompositeCacheEntry| e.doc_id == doc_id)
                    && let Some(old) = shard.composites.remove(pos)
                {
                    record_remove(cache, &mut shard, doc_id, old.bytes, true);
                }
            }
            record_insert(cache, &mut shard, doc_id, bytes);
            shard.composites.push_back(CompositeCacheEntry {
                doc_id,
                key,
                image,
                bytes,
            });
            needs_global_trim = cache.global_bytes.load(Ordering::Relaxed) > budget;
        }
    }
    if needs_global_trim {
        evict_over_quota_globally(cache, Some(doc_id));
    }
}
