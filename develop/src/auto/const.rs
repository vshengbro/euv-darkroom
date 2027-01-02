/// Minkowski norm exponent for Shades-of-Grey illuminant estimation (Finlayson & Trezzi 2004).
pub(crate) const SHADES_OF_GREY_P: i32 = 6;
/// Blend weight assigned to Grey-World (`L1`) illuminant estimate.
pub(crate) const AWB_WEIGHT_GW: f64 = 0.25;
/// Blend weight assigned to Shades-of-Grey (`L6`) illuminant estimate.
pub(crate) const AWB_WEIGHT_SOG: f64 = 0.50;
/// Blend weight assigned to Robust White-Patch (top-2% luminance) illuminant estimate.
pub(crate) const AWB_WEIGHT_WP: f64 = 0.25;
/// Target scene-referred middle-gray luminance for automatic exposure metering.
pub(crate) const AUTO_TONE_TARGET_MID: f32 = 0.18;
/// Maximum automatic exposure shift in EV stops.
pub(crate) const AUTO_TONE_MAX_EV: f32 = 3.0;
/// Minimum channel value considered valid for white-balance illuminant sampling.
pub(crate) const AWB_MIN_LUMA: f32 = 1.0e-4;
/// Maximum working dimension for fast automatic horizon tilt analysis.
pub(crate) const HORIZON_MAX_DIM: usize = 256;
/// Coarse angular sweep step count spanning `[-45, +45)` degrees at `0.5` degree resolution.
pub(crate) const HORIZON_COARSE_STEPS: usize = 180;
/// Maximum sparse edge points retained for coherent Radon horizon projection.
pub(crate) const HORIZON_MAX_EDGES: usize = 8_192;
/// Maximum absolute horizon tilt angle reported in degrees.
pub(crate) const HORIZON_MAX_ANGLE_DEG: f32 = 15.0;
/// Minimum peak-to-mean directional dominance ratio required to accept a horizon tilt.
pub(crate) const HORIZON_MIN_PEAK_RATIO: f64 = 1.8;
/// Upper finite luminance cap applied during auto-tone statistics to prevent extreme HDR overflow.
pub(crate) const AUTO_TONE_HDR_CAP: f32 = 1.0e12;
