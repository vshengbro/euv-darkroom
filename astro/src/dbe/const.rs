pub(crate) const DBE_EMPTY_ERROR: &str = "image must be non-empty for background extraction";
pub(crate) const DBE_GRID_ERROR: &str = "DBE grid dimensions must be in 2..=32";
pub(crate) const DBE_RADIUS_ERROR: &str = "DBE sample radius must be in 2..=64";
pub(crate) const DBE_TOLERANCE_ERROR: &str = "DBE tolerance must be finite and in 0.5..=10.0";
pub(crate) const DBE_SMOOTHING_ERROR: &str = "DBE smoothing must be finite and in 0.0..=10.0";
pub(crate) const DBE_SAMPLE_ERROR: &str =
    "DBE sample points must have finite coords and weight in 0.01..=10.0";
pub(crate) const DBE_MAD_TO_SIGMA: f64 = 1.4826;
pub(crate) const DBE_MAX_BOX_SAMPLES: usize = 256;
pub(crate) const DBE_MAX_RBF_CENTERS: usize = 256;
pub(crate) const DBE_COARSE_STEP: usize = 4;
