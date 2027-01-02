use super::*;

/// Cached 4097-entry linear-interpolated lookup table for Lanczos-3 kernel weights on `[0, 3]`.
pub(crate) static LANCZOS3_LUT: OnceLock<Box<[f32; LANCZOS3_LUT_LEN]>> = OnceLock::new();
