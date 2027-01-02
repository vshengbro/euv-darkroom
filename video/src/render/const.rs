/// Default LRU frame cache entry capacity.
pub(crate) const DEFAULT_CACHE_CAPACITY: usize = 32;
/// Default LRU frame cache resident memory budget (256 MiB).
pub(crate) const DEFAULT_CACHE_MAX_BYTES: usize = 256 * 1024 * 1024;
/// Maximum cached parsed 3D `.cube` LUT entries per session.
pub(crate) const MAX_LUT_CACHE_ENTRIES: usize = 16;
/// Error returned when a clip references an unregistered memory frame source.
pub(crate) const ERR_MEMORY_SOURCE_MISSING: &str = "registered memory video source not found";
/// Error returned when a render timestamp is negative or non-finite.
pub(crate) const ERR_RENDER_TIME: &str = "render timestamp must be finite and non-negative";
/// Error returned when loading a still image clip fails.
pub(crate) const ERR_IMAGE_LOAD: &str = "failed to load image clip file";
/// Motion-aware bilateral temporal denoise range sigma.
pub(crate) const TEMPORAL_SIGMA: f32 = 0.08;
/// Base ASCII glyph bitmap width in cells.
pub(crate) const FONT_GLYPH_W: usize = 5;
/// Base ASCII glyph bitmap height in cells.
pub(crate) const FONT_GLYPH_H: usize = 7;
/// CJK wide glyph bitmap grid width and height in cells.
pub(crate) const CJK_GLYPH_DIM: usize = 9;
/// Supersampling grid factor per output axis for anti-aliased text rasterization.
pub(crate) const TEXT_SUPERSAMPLE: usize = 2;
/// Minimum normalized motion magnitude distinguishing moving foreground from static background.
pub(crate) const FLOW_MOTION_EPS: f32 = 0.75;
/// Luminance mismatch threshold triggering occlusion-aware optical flow disambiguation.
pub(crate) const FLOW_OCCLUSION_DIFF: f32 = 0.25;
