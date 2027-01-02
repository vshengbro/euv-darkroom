pub(crate) const BAYER_SCALE_ERROR: &str = "bayer drizzle scale must be in 1..=3";
pub(crate) const BAYER_DROP_ERROR: &str = "drop_fraction must be finite and in 0.1..=1.0";
pub(crate) const BAYER_SIZE_LIMIT_ERROR: &str = "bayer drizzled output exceeds maximum pixel limit";
pub(crate) const AP_IMAGE_ERROR: &str = "image must be at least 8 by 8 pixels with finite values";
pub(crate) const AP_SIZE_ERROR: &str =
    "min_ap_size must be in 8..=256 and max_ap_size must be in min_ap_size..=256";
pub(crate) const AP_CONTRAST_ERROR: &str = "min_contrast must be finite and in 0.0..=1.0";
pub(crate) const AP_MAX_POINTS_ERROR: &str = "max_points must be in 1..=1024";
pub(crate) const AP_SEARCH_ERROR: &str = "search_radius must be in 1..=64";
pub(crate) const ROI_SEARCH_ERROR: &str = "search_radius must be in 1..=128";
pub(crate) const ROI_PADDING_ERROR: &str = "padding must be at most 512 pixels";
pub(crate) const ROI_CROP_ERROR: &str = "nonzero crop dimensions must be at least 2 pixels";
pub(crate) const MAX_BAYER_PIXELS: u64 = 16_777_216;
pub(crate) const WEIGHT_EPSILON: f64 = 1.0e-12;
pub(crate) const MAD_SIGMA: f64 = 1.4826;
pub(crate) const REJECT_KAPPA: f64 = 3.0;
pub(crate) const BAYER_SKY_SAMPLES: usize = 8_192;
pub(crate) const BAYER_REG_SEARCH: usize = 12;
pub(crate) const TELEMETRY_SAMPLE_LIMIT: usize = 65_536;
