use super::*;

/// Cached 4096-entry linear-to-sRGB 8-bit lookup table (4 KB L1-resident).
pub(crate) static SRGB_U8_LUT: OnceLock<[u8; SRGB_LUT_LEN]> = OnceLock::new();
/// Cached 4097-entry fixed-point `u16` chrominance magnitude table indexed by `(cb^2 + cr^2) >> 3`.
pub(crate) static CHROMA_U16_LUT: OnceLock<[u16; CHROMA_LUT_LEN]> = OnceLock::new();
/// Cached 4096-entry `ln(1 + c)` table for fast density normalization.
pub(crate) static LOG1P_LUT: OnceLock<[f32; LOG1P_LUT_LEN]> = OnceLock::new();
/// Cached 256-entry sRGB byte to Ansel Adams Zone index (`0..=10`) table.
pub(crate) static ZONE_LUT: OnceLock<[u8; 256]> = OnceLock::new();
