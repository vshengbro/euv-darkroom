/// Maximum blur radius allowed for drop shadows, inner shadows, glows, and satin.
pub(crate) const MAX_STYLE_BLUR: u32 = 128;
/// Maximum stroke thickness allowed for layer stroke styles.
pub(crate) const MAX_STYLE_STROKE: u32 = 64;
/// Maximum 3D `.cube` LUT edge dimension supported by inline color lookup layers.
pub(crate) const MAX_LUT_3D_SIZE: u32 = 65;
/// Maximum 1D `.cube` LUT entry count supported by inline color lookup layers.
pub(crate) const MAX_LUT_1D_SIZE: u32 = 4096;
/// Maximum width or height allowed for pattern fill and pattern overlay tiles.
pub(crate) const MAX_PATTERN_DIM: u32 = 2048;
/// Cache-friendly column strip width for O(1) vertical sliding-window box blur.
pub(crate) const BLUR_V_STRIP: usize = 64;
/// Default global lighting angle in degrees.
pub(crate) const DEFAULT_LIGHT_ANGLE: f32 = 120.0;
/// Default global lighting altitude in degrees.
pub(crate) const DEFAULT_LIGHT_ALTITUDE: f32 = 30.0;
/// Cube LUT header keyword for human-readable title.
pub(crate) const CUBE_KEY_TITLE: &str = "TITLE";
/// Cube LUT header keyword for 3D lattice edge length.
pub(crate) const CUBE_KEY_LUT_3D: &str = "LUT_3D_SIZE";
/// Cube LUT header keyword for 1D table entry count.
pub(crate) const CUBE_KEY_LUT_1D: &str = "LUT_1D_SIZE";
/// Cube LUT header keyword for lower input domain bound.
pub(crate) const CUBE_KEY_DOMAIN_MIN: &str = "DOMAIN_MIN";
/// Cube LUT header keyword for upper input domain bound.
pub(crate) const CUBE_KEY_DOMAIN_MAX: &str = "DOMAIN_MAX";
/// Error reported when a `.cube` color lookup table cannot be parsed.
pub(crate) const ERROR_CUBE_PARSE: &str = "invalid .cube LUT format or entry count";
/// Error reported when a layer adjustment contains invalid numeric parameters.
pub(crate) const ERROR_ADJUSTMENT_INVALID: &str =
    "adjustment parameters must be finite and in range";
/// Error reported when a layer style contains invalid numeric parameters.
pub(crate) const ERROR_STYLE_INVALID: &str = "layer style parameters must be finite and in range";
