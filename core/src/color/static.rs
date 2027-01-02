use super::*;

/// Cached 256-entry lookup table mapping 8-bit sRGB codes to linear light.
pub(crate) static SRGB_U8_TO_LINEAR_LUT: OnceLock<[f32; 256]> = OnceLock::new();
/// Cached 65536-entry lookup table mapping 16-bit sRGB codes to linear light.
pub(crate) static SRGB_U16_TO_LINEAR_LUT: OnceLock<Box<[f32; 65536]>> = OnceLock::new();
/// Cached exact 0-ULP bucket-and-threshold table mapping linear light to 8-bit sRGB.
pub(crate) static LINEAR_TO_SRGB_U8_LUT: OnceLock<SrgbU8Lut> = OnceLock::new();
/// Cached IEEE-754 float-bit lookup table mapping linear light to display sRGB `[0, 1]`.
pub(crate) static LINEAR_TO_SRGB_F32_LUT: OnceLock<Box<[f32; SRGB_F32_LUT_LEN]>> = OnceLock::new();
/// Cached uniform lookup table mapping display sRGB power segment to linear light.
pub(crate) static SRGB_TO_LINEAR_F32_LUT: OnceLock<Box<[f32; SRGB_DEC_LUT_LEN]>> = OnceLock::new();
