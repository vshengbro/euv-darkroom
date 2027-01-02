pub(crate) const EMPTY_IMAGE_ERROR: &str = "image must be non-empty";
pub(crate) const SIGMA_ERROR: &str = "hot_sigma and cold_sigma must be finite and in 0.0..=20.0";
pub(crate) const DEFECT_LEN_ERROR: &str = "defect_map length must equal width * height";
pub(crate) const DIM_MISMATCH_ERROR: &str = "calibration master dimensions must match light frame";
pub(crate) const DARK_SCALE_ERROR: &str = "dark_scale bounds must be finite and in 0.0..=10.0";
pub(crate) const PEDESTAL_ERROR: &str =
    "read_pedestal and output_pedestal must be finite and in 0.0..=1.0";
pub(crate) const FLAT_ZERO_ERROR: &str = "master flat has near-zero channel median";
pub(crate) const SAMPLE_CAP: usize = 32_768;
pub(crate) const MAD_TO_SIGMA: f32 = 1.4826;
pub(crate) const MAD_TO_SIGMA_F64: f64 = 1.4826;
pub(crate) const MIN_FLAT_FLOOR: f32 = 1.0e-4;
pub(crate) const MIN_FLAT_MEDIAN: f64 = 1.0e-7;
pub(crate) const EPSILON: f64 = 1.0e-12;
