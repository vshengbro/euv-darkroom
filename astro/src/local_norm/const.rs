pub(crate) const EMPTY_IMAGE_ERROR: &str = "images must be non-empty";
pub(crate) const DIM_MISMATCH_ERROR: &str =
    "reference and target images must have identical dimensions";
pub(crate) const SCALE_PX_ERROR: &str = "scale_px must be in 16..=512";
pub(crate) const REJECT_SIGMA_ERROR: &str = "reject_sigma must be finite and in 1.5..=6.0";
pub(crate) const SCALE_BOUNDS_ERROR: &str =
    "min_scale must be in 0.1..=1.0 and max_scale in 1.0..=10.0";
pub(crate) const TILE_SAMPLE_CAP: usize = 2_048;
pub(crate) const MAD_TO_SIGMA: f64 = 1.4826;
pub(crate) const MIN_CORR_R2: f64 = 0.25;
pub(crate) const EPSILON: f64 = 1.0e-10;
