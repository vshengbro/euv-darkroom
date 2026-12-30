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
