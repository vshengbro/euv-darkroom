/// Error reported when a point curve has fewer than two knots.
pub(crate) const ERROR_CURVE_MIN_POINTS: &str = "point curve requires at least two control knots";
/// Error reported when a point curve contains non-finite coordinates.
pub(crate) const ERROR_CURVE_NONFINITE: &str = "point curve coordinates must be finite";
/// Error reported when two point curve knots share the same X coordinate.
pub(crate) const ERROR_CURVE_DUPLICATE_X: &str =
    "point curve knots must have strictly distinct X coordinates";
/// Minimum separation between consecutive point curve knot X coordinates.
pub(crate) const MIN_KNOT_DX: f32 = 1.0e-6;
/// Maximum parametric band amplitude preserving strict monotonicity.
pub(crate) const PARAMETRIC_MAX_AMP: f32 = 0.11;
/// Lookup table resolution for fast parallel tone-curve application.
pub(crate) const CURVE_LUT_LEN: usize = 4096;
