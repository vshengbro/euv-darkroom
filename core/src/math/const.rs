/// Error reported when an image has zero width or height.
pub(crate) const ERROR_EMPTY_IMAGE: &str = "image dimensions must be positive";
/// Error reported when any RGBA channel contains NaN or infinity.
pub(crate) const ERROR_NON_FINITE_PIXEL: &str = "image pixels must be finite";
/// Error reported when an alpha sample falls outside `[0, 1]`.
pub(crate) const ERROR_ALPHA_RANGE: &str = "image alpha must lie in [0, 1]";
/// SplitMix64 golden-ratio increment.
pub(crate) const SPLITMIX_GAMMA: u64 = 0x9e37_79b9_7f4a_7c15;
/// SplitMix64 multiplier 1.
pub(crate) const SPLITMIX_M1: u64 = 0xbf58_476d_1ce4_e5b9;
/// SplitMix64 multiplier 2.
pub(crate) const SPLITMIX_M2: u64 = 0x94d0_49bb_1331_11eb;
/// Minimum pixel count before parallelizing image validation.
pub(crate) const VALIDATE_PAR_THRESHOLD: usize = 16_384;
/// Pixels validated per Rayon chunk.
pub(crate) const VALIDATE_PAR_CHUNK: usize = 16_384;
/// Error reported when a scalar plane buffer length does not match `width * height`.
pub(crate) const ERROR_PLANE_MISMATCH: &str = "plane length must equal width * height";
/// Minimum pixel count before parallelizing spatial plane primitives.
pub(crate) const MATH_PAR_THRESHOLD: usize = 16_384;
/// Square L1 cache tile edge for tiled plane transposes.
pub(crate) const TRANSPOSE_TILE: usize = 32;
/// Blur radius threshold below which exact separable Gaussian convolution replaces 3-pass box blur.
pub(crate) const BOX_BLUR_SMALL_RADIUS: f32 = 2.0;
/// Row height of each Rayon strip in fused separable plane convolution.
pub(crate) const CONV_STRIP_ROWS: usize = 32;
/// Column tile width keeping vertical accumulation L1-resident.
pub(crate) const CONV_TILE_W: usize = 64;
/// Maximum vertical kernel length using strip-fused intermediate buffers before 2-pass fallback.
pub(crate) const CONV_MAX_STRIP_KERNEL: usize = 129;
