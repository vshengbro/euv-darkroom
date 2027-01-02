/// Error reported when a target resize or warp dimension is zero.
pub(crate) const ERROR_ZERO_TARGET: &str = "target dimensions must be positive";
/// Error reported when a transform matrix is singular or non-finite.
pub(crate) const ERROR_SINGULAR_MATRIX: &str = "transform matrix must be finite and invertible";
/// Minimum premultiplied alpha denominator before returning transparent black.
pub(crate) const ALPHA_EPSILON: f32 = 1.0e-7;
/// Filter key for nearest-neighbor resampling.
pub(crate) const FILTER_NEAREST: &str = "nearest";
/// Filter key for bilinear resampling.
pub(crate) const FILTER_BILINEAR: &str = "bilinear";
/// Filter key for Catmull-Rom bicubic resampling.
pub(crate) const FILTER_BICUBIC: &str = "bicubic";
/// Filter key for Lanczos-3 resampling.
pub(crate) const FILTER_LANCZOS3: &str = "lanczos3";
/// Number of uniform intervals in the cached Lanczos-3 kernel table over `[0, 3]`.
pub(crate) const LANCZOS3_LUT_STEPS: usize = 4096;
/// Entry count (`4096 + 1`) for the cached Lanczos-3 kernel lookup table.
pub(crate) const LANCZOS3_LUT_LEN: usize = 4097;
/// Scale converting Lanczos-3 distance `ax in [0, 3]` to LUT index space.
pub(crate) const LANCZOS3_LUT_SCALE: f32 = LANCZOS3_LUT_STEPS as f32 / 3.0;
/// Row height of each parallel strip during tiled image warping.
pub(crate) const WARP_TILE_H: usize = 16;
/// Column width of each cache-localized warp tile.
pub(crate) const WARP_TILE_W: usize = 64;
/// Stack-buffer capacity for 1D filter taps (exceeds `2 * 3 * 8 + 2 = 50`).
pub(crate) const MAX_FILTER_TAPS: usize = 64;
/// Premultiplied alpha lower bound above which Catmull-Rom 2D negative-lobe ringing cannot trigger clamping.
pub(crate) const BICUBIC_SAFE_ALPHA_BOUND: f32 = 0.635;
/// Minimum pixel count before parallelizing resize passes across Rayon strips.
pub(crate) const RESAMPLE_PAR_THRESHOLD: usize = 65_536;
/// Number of rows processed per Rayon strip during separable resizing.
pub(crate) const RESIZE_STRIP_ROWS: usize = 32;
/// Maximum source rows per strip before falling back from L2 strip-fused to full-frame intermediate.
pub(crate) const RESIZE_MAX_STRIP_SPAN: usize = 256;
/// Error reported when a mesh warp grid has dimensions below `2` or length mismatch.
pub(crate) const ERROR_INVALID_MESH_GRID: &str =
    "mesh grid dimensions must be at least 2 and match displacements length";
/// Error reported when a mesh displacement entry contains NaN or infinity.
pub(crate) const ERROR_NON_FINITE_MESH: &str = "mesh displacements must be finite";
/// Row height of each Rayon strip during 2x mipmap downscaling.
pub(crate) const DOWNSCALE_STRIP_ROWS: usize = 32;
/// Minimum source pixel count before parallelizing 2x mipmap downscaling.
pub(crate) const DOWNSCALE_PAR_THRESHOLD: usize = 16_384;
