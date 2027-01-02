pub(crate) const TIMESTAMPS_ERROR: &str = "timestamps_sec length must match frames";
pub(crate) const PERIOD_ERROR: &str = "rotation_period_sec must be finite and nonzero";
pub(crate) const TILT_ERROR: &str = "axial_tilt_rad must be finite";
pub(crate) const SOFTNESS_ERROR: &str = "limb_softness must be finite and in 0.0..=0.5";
pub(crate) const EPOCH_ERROR: &str = "target_epoch_sec must be finite";
pub(crate) const SUB_EARTH_ERROR: &str =
    "sub_earth_lat_rad must be finite and strictly within (-pi/2, pi/2)";
pub(crate) const FLATTENING_ERROR: &str = "flattening must be finite and in 0.0..=0.3";
pub(crate) const DISC_ERROR: &str = "could not locate planetary disc in frame";
pub(crate) const MIN_RADIUS: f32 = 2.0;
pub(crate) const MAX_SUB_EARTH_LAT: f32 = 1.56;
pub(crate) const DISC_THRESHOLD_FRAC: f32 = 0.08;
pub(crate) const OBLATE_EPSILON: f32 = 1.0e-6;
