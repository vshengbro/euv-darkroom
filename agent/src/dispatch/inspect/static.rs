use super::*;

/// Lazily initialized 1025-entry CIEDE2000 hue LUT mapping `h_bar_p` in `[0, 360]` to `(T, -sin(2*dTheta))`.
pub(crate) static CIEDE_HUE_LUT: OnceLock<Box<[(f32, f32); HUE_LUT_LEN]>> = OnceLock::new();
