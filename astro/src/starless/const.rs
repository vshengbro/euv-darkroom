pub(crate) const EMPTY_IMAGE_ERROR: &str = "image must be non-empty";
pub(crate) const SIGMA_ERROR: &str = "sigma must be finite and in 2.0..=12.0";
pub(crate) const SCALES_ERROR: &str = "scales must be in 2..=6";
pub(crate) const DILATION_ERROR: &str = "dilation must be in 1..=8";
pub(crate) const INPAINT_ERROR: &str = "inpaint_iters must be in 2..=32";
pub(crate) const DIM_MISMATCH_ERROR: &str =
    "starless and stars images must have identical dimensions";
pub(crate) const STRENGTH_ERROR: &str = "strength must be finite and in 0.0..=5.0";
pub(crate) const K0: f32 = 1.0 / 16.0;
pub(crate) const K1: f32 = 4.0 / 16.0;
pub(crate) const K2: f32 = 6.0 / 16.0;
pub(crate) const NOISE_SAMPLE_CAP: usize = 32_768;
pub(crate) const MAD_TO_SIGMA: f32 = 1.4826;
