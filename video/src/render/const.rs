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
/// Maximum allowed recursion depth for nested compound timelines and multicam clips.
pub(crate) const MAX_NESTED_DEPTH: u8 = 8;
/// Error returned when nested timeline evaluation exceeds the maximum recursion depth.
pub(crate) const ERR_NESTED_DEPTH: &str = "nested timeline recursion depth exceeded";
/// Half-width of the soft edge feather band used by [`TransitionKind::FeatheredWipe`].
pub(crate) const WIPE_FEATHER_HALF: f32 = 0.12;
/// Half-width of the smooth anti-aliased edge used by [`TransitionKind::IrisCircle`].
pub(crate) const IRIS_FEATHER_HALF: f32 = 0.03;
/// Half-width of the smooth sweep edge used by [`TransitionKind::ClockWipe`].
pub(crate) const CLOCK_FEATHER_HALF: f32 = 0.02;
/// Half-width of the luminance band used by [`TransitionKind::LumaMatte`].
pub(crate) const LUMA_MATTE_FEATHER_HALF: f32 = 0.08;
/// Default entry capacity of [`VideoFrameCache`] for rendered timeline scrubbing.
pub(crate) const DEFAULT_RENDER_CACHE_CAPACITY: usize = 64;
/// Microsecond scaling factor converting timeline seconds into integer cache keys.
pub(crate) const RENDER_CACHE_US_SCALE: f64 = 1_000_000.0;
/// Minimum exposure EV clamp matching [`Develop::develop`].
pub(crate) const FUSED_MIN_EXPOSURE_EV: f32 = -10.0;
/// Maximum exposure EV clamp matching [`Develop::develop`].
pub(crate) const FUSED_MAX_EXPOSURE_EV: f32 = 10.0;
/// Scene-referred mid-gray pivot matching [`Develop::develop`].
pub(crate) const FUSED_SCENE_GRAY: f32 = 0.18;
/// Highlight smoothstep lower bound matching [`Develop::develop`].
pub(crate) const FUSED_HIGHLIGHT_START: f32 = 0.18;
/// Highlight smoothstep upper bound matching [`Develop::develop`].
pub(crate) const FUSED_HIGHLIGHT_END: f32 = 2.0;
/// Shadow smoothstep upper bound matching [`Develop::develop`].
pub(crate) const FUSED_SHADOW_END: f32 = 0.5;
/// Whites smoothstep lower bound matching [`Develop::develop`].
pub(crate) const FUSED_WHITE_START: f32 = 0.5;
/// Whites smoothstep upper bound matching [`Develop::develop`].
pub(crate) const FUSED_WHITE_END: f32 = 4.0;
/// Tonal gain multiplier matching [`Develop::develop`].
pub(crate) const FUSED_TONAL_GAIN: f32 = 1.5;
/// Blacks lift factor matching [`Develop::develop`].
pub(crate) const FUSED_BLACK_LIFT: f32 = 0.18;
/// Temperature stop gain matching [`Develop::develop`].
pub(crate) const FUSED_TEMPERATURE_GAIN: f32 = 0.6;
/// Tint stop gain matching [`Develop::develop`].
pub(crate) const FUSED_TINT_GAIN: f32 = 0.3;
/// Arcsinh stretch softness constant matching [`Develop::develop`].
pub(crate) const FUSED_STRETCH_SOFTNESS: f32 = 50.0;
/// Numerical floor matching [`Develop::develop`].
pub(crate) const FUSED_EPSILON: f32 = 1.0e-6;
