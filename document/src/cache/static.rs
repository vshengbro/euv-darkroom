use super::*;

/// Monotonic unique document identifier generator for sharded cache ownership.
pub(crate) static NEXT_DOC_ID: AtomicU64 = AtomicU64::new(1);
/// Process-wide 16-way sharded bounded thread-safe revision-keyed raster and layer-style cache.
pub(crate) static RENDER_CACHE: OnceLock<ShardedRenderCache> = OnceLock::new();
