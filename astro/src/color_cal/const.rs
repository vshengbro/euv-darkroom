pub(crate) const EMPTY_IMAGE_ERROR: &str = "image must be non-empty";
pub(crate) const UPPER_LIMIT_ERROR: &str = "upper_limit must be finite and positive";
pub(crate) const NO_BG_PIXELS_ERROR: &str = "no visible background pixels found below upper_limit";
pub(crate) const KELVIN_ERROR: &str =
    "white_reference_kelvin must be finite and in 2500.0..=15000.0";
pub(crate) const SIGMA_ERROR: &str = "star_sigma must be finite and in 2.0..=12.0";
pub(crate) const SATURATION_ERROR: &str = "saturation_limit must be finite and in 0.05..=1.0e6";
pub(crate) const OUTLIER_ERROR: &str = "outlier_sigma must be finite and in 1.0..=5.0";
pub(crate) const FEW_STARS_ERROR: &str = "at least 3 unsaturated field stars are required for PCC";
pub(crate) const SAMPLE_CAP: usize = 65_536;
pub(crate) const PCC_STAR_CAP: usize = 256;
pub(crate) const MAD_TO_SIGMA: f64 = 1.4826;
pub(crate) const EPSILON: f64 = 1.0e-7;
