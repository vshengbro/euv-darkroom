use super::*;

/// Default 512 MiB global / 128 MiB per-project sharded multi-project workspace cache.
impl Default for VideoWorkspaceCache {
    /// Creates a [`VideoWorkspaceCache`] with default global and per-project memory budgets.
    ///
    /// # Returns
    /// - `Self` - Default sharded workspace cache.
    fn default() -> Self {
        Self::new(
            DEFAULT_WORKSPACE_CACHE_BYTES,
            DEFAULT_WORKSPACE_PROJECT_QUOTA,
        )
    }
}

/// Inherent implementation of [`VideoWorkspaceCache`].
impl VideoWorkspaceCache {
    /// Creates a 16-way sharded multi-project frame cache bounded by `max_bytes` globally and `max_project_bytes` per project.
    ///
    /// # Arguments
    /// - `usize` - Global resident RAM cap in bytes.
    /// - `usize` - Fair per-project RAM quota in bytes (clamped to `<= max_bytes`).
    ///
    /// # Returns
    /// - `Self` - Thread-safe sharded multi-project cache.
    pub fn new(max_bytes: usize, max_project_bytes: usize) -> Self {
        workspace_cache_new(max_bytes, max_project_bytes)
    }

    /// Returns the number of independent lock shards backing this cache (`16`).
    ///
    /// # Returns
    /// - `usize` - Fixed shard count.
    pub fn shard_count(&self) -> usize {
        WORKSPACE_CACHE_SHARDS
    }

    /// Looks up a rendered frame keyed by `(project_id, cache_epoch, timestamp_ms)` via O(1) zero-copy [`Arc`] sharing.
    ///
    /// # Arguments
    /// - `u64` - Owning project identifier.
    /// - `u64` - Cache invalidation epoch of the project.
    /// - `u64` - Rounded timeline timestamp in milliseconds.
    ///
    /// # Returns
    /// - `Option<Arc<Rgba32FImage>>` - Shared cached frame on hit.
    pub fn get(
        &self,
        project_id: u64,
        cache_epoch: u64,
        timestamp_ms: u64,
    ) -> Option<Arc<Rgba32FImage>> {
        workspace_cache_get(self, project_id, cache_epoch, timestamp_ms)
    }

    /// Inserts a rendered frame for `(project_id, cache_epoch, timestamp_ms)` while enforcing fair per-project and global budgets.
    ///
    /// # Arguments
    /// - `u64` - Owning project identifier.
    /// - `u64` - Cache invalidation epoch of the project.
    /// - `u64` - Rounded timeline timestamp in milliseconds.
    /// - `Arc<Rgba32FImage>` - Shared rendered linear RGBA32F frame.
    ///
    /// # Returns
    /// - `bool` - True when cached; false if rejected because the frame exceeds budget.
    pub fn insert(
        &self,
        project_id: u64,
        cache_epoch: u64,
        timestamp_ms: u64,
        frame: Arc<Rgba32FImage>,
    ) -> bool {
        workspace_cache_insert(self, project_id, cache_epoch, timestamp_ms, frame)
    }

    /// Evicts all cached frames belonging to `project_id` across every shard (e.g. on project tab close).
    ///
    /// # Arguments
    /// - `u64` - Project identifier to evict.
    ///
    /// # Returns
    /// - `usize` - Total number of frames evicted.
    pub fn evict_project(&self, project_id: u64) -> usize {
        workspace_cache_evict_project(self, project_id, None)
    }

    /// Evicts cached frames for `project_id` belonging to stale epochs strictly earlier than `min_epoch`.
    ///
    /// # Arguments
    /// - `u64` - Project identifier.
    /// - `u64` - Minimum valid cache epoch to keep.
    ///
    /// # Returns
    /// - `usize` - Number of stale frames evicted.
    pub fn evict_project_before_epoch(&self, project_id: u64, min_epoch: u64) -> usize {
        workspace_cache_evict_project(self, project_id, Some(min_epoch))
    }

    /// Removes all cached frames across every project and resets hit, miss and eviction counters.
    pub fn clear(&self) {
        workspace_cache_clear(self);
    }

    /// Returns a point-in-time [`WorkspaceCacheStats`] snapshot of global cache telemetry.
    ///
    /// # Returns
    /// - `WorkspaceCacheStats` - Current atomic telemetry counters and budgets.
    pub fn stats(&self) -> WorkspaceCacheStats {
        workspace_cache_stats(self)
    }

    /// Returns cumulative cache hits across all projects.
    ///
    /// # Returns
    /// - `u64` - Total hits.
    pub fn hits(&self) -> u64 {
        workspace_cache_stats(self).get_hits()
    }

    /// Returns cumulative cache misses across all projects.
    ///
    /// # Returns
    /// - `u64` - Total misses.
    pub fn misses(&self) -> u64 {
        workspace_cache_stats(self).get_misses()
    }

    /// Returns cumulative cache evictions across all projects.
    ///
    /// # Returns
    /// - `u64` - Total evictions.
    pub fn evictions(&self) -> u64 {
        workspace_cache_stats(self).get_evictions()
    }

    /// Returns current global resident pixel memory across all shards in bytes.
    ///
    /// # Returns
    /// - `usize` - Resident pixel memory in bytes.
    pub fn used_bytes(&self) -> usize {
        workspace_cache_stats(self).get_used_bytes()
    }

    /// Returns current total resident frame count across all shards.
    ///
    /// # Returns
    /// - `usize` - Total cached frames.
    pub fn entry_count(&self) -> usize {
        workspace_cache_stats(self).get_entry_count()
    }

    /// Returns current resident pixel memory attributed to `project_id` in bytes.
    ///
    /// # Arguments
    /// - `u64` - Project identifier to inspect.
    ///
    /// # Returns
    /// - `usize` - Resident pixel bytes currently cached for `project_id`.
    pub fn project_bytes(&self, project_id: u64) -> usize {
        workspace_cache_project_bytes(self, project_id)
    }
}
