use super::*;

/// Process-wide bounded thread-safe revision-keyed raster and layer-style cache.
pub(crate) static RENDER_CACHE: OnceLock<Mutex<RenderCache>> = OnceLock::new();
