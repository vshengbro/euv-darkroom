use super::*;

/// Lazily initialized 65536-entry linear-to-sRGB 8-bit lookup table for fast preview encoding.
pub(crate) static LINEAR_TO_SRGB_U8_LUT: OnceLock<Box<[u8; 65536]>> = OnceLock::new();

/// Lazily initialized 16385-entry linear-to-sRGB f32 lookup table for sub-microsecond QA comparisons.
pub(crate) static LINEAR_TO_SRGB_F32_LUT: OnceLock<Box<[f32; 16385]>> = OnceLock::new();
