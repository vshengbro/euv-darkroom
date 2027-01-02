use super::*;

/// Cached 256-entry 8-bit sRGB to linear-light lookup table.
pub(crate) static SRGB_U8_TO_LINEAR_LUT: OnceLock<[f32; SRGB_U8_LUT_LEN]> = OnceLock::new();
/// Cached 65536-entry 16-bit sRGB to linear-light lookup table.
pub(crate) static SRGB_U16_TO_LINEAR_LUT: OnceLock<Vec<f32>> = OnceLock::new();
/// Cached 65536-entry linear-light to 8-bit sRGB lookup table.
pub(crate) static LINEAR_TO_SRGB_U8_LUT: OnceLock<Vec<u8>> = OnceLock::new();
/// Cached piecewise-linear IEEE-754 power-curve table for bit-exact 16-bit sRGB quantization.
pub(crate) static SRGB_U16_CURVE_TABLE: OnceLock<Vec<f64>> = OnceLock::new();
/// Cached D50 CIE XYZ to linear sRGB (D65) combined Bradford + XYZ matrix.
pub(crate) static D50_XYZ_TO_LINEAR_SRGB: OnceLock<[[f32; 3]; 3]> = OnceLock::new();
