use super::*;

/// Maximum primary hue rotation angle in radians (`45 deg`).
pub(crate) const MAX_PRIMARY_HUE_RAD: f32 = PI * 0.25;
/// Reciprocal square root of 3 for the normalized neutral gray rotation axis `[1, 1, 1]`.
pub(crate) const INV_SQRT_3: f32 = 0.577_350_26;
/// Upper linear luminance cutoff for shadow tint attenuation.
pub(crate) const SHADOW_TINT_CUTOFF: f32 = 0.35;
/// Stop-domain gain for shadow green/magenta tinting.
pub(crate) const SHADOW_TINT_GAIN: f32 = 0.25;
