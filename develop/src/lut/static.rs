use super::*;

/// L1-resident 4097-entry linear-to-sRGB lookup table (`< 3e-7` interpolated error).
pub(crate) static LIN_TO_SRGB_4K: OnceLock<Vec<f32>> = OnceLock::new();
/// L1-resident 4097-entry linear-to-sRGB table pre-scaled by `32.0` for zero-bounds-check 33^3 LUT lookup.
pub(crate) static LIN_TO_SRGB_4K_32: OnceLock<[f32; SRGB_LUT_SEGMENTS + 1]> = OnceLock::new();
/// L1-resident 4097-entry sRGB-to-linear lookup table (`< 5e-7` interpolated error).
pub(crate) static SRGB_TO_LIN_4K: OnceLock<Vec<f32>> = OnceLock::new();
