pub(crate) const FLAT_ZERO_ERROR: &str = "flat frame has near-zero channel median";
pub(crate) const FLAT_CAL_DIM_ERROR: &str = "flat calibration master dimensions must match flats";
pub(crate) const STAR_SIGMA_ERROR: &str = "sigma must be finite and in 2.0..=12.0";
pub(crate) const STAR_IMAGE_ERROR: &str = "image must be non-empty";
pub(crate) const SAMPLE_CAP: usize = 16_384;
pub(crate) const MIN_FLAT_MEDIAN: f64 = 1.0e-7;
pub(crate) const FWHM_FACTOR: f64 = 2.354_820_045;
pub(crate) const MAD_TO_SIGMA: f64 = 1.4826;
pub(crate) const MAX_REPORTED_STARS: usize = 512;
