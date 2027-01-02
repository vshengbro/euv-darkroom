/// Error returned when tracking or stabilization receives an empty frame sequence.
pub(crate) const ERR_TRACK_EMPTY: &str = "tracking requires at least one frame";
/// Error returned when a tracking patch has invalid normalized dimensions.
pub(crate) const ERR_TRACK_PATCH: &str = "invalid normalized tracking patch dimensions";
/// Variance and curvature floor preventing division by zero in NCC and parabolic subpixel fitting.
pub(crate) const TRACK_EPSILON: f64 = 1.0e-8;
/// Minimum NCC match confidence required for a quadrant patch to contribute to 4-DOF similarity fit.
pub(crate) const STAB_MIN_CONFIDENCE: f32 = 0.15;
/// Fractional quadrant patch edge length relative to frame dimensions for 4-DOF tracking.
pub(crate) const STAB_QUAD_SIZE_FRAC: f32 = 0.28;
/// Minimum estimated inter-frame scale ratio allowed during 4-DOF stabilization.
pub(crate) const STAB_MIN_SCALE: f32 = 0.5;
/// Maximum estimated inter-frame scale ratio allowed during 4-DOF stabilization.
pub(crate) const STAB_MAX_SCALE: f32 = 2.0;
/// Maximum absolute inter-frame rotation in degrees accepted by 4-DOF motion estimation.
pub(crate) const STAB_MAX_ROT_DEG: f32 = 45.0;
