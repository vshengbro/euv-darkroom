pub(crate) const PSF_EMPTY_ERROR: &str = "image must be non-empty";
pub(crate) const PSF_SMALL_ERROR: &str =
    "image must be at least 15 by 15 pixels for PSF estimation";
pub(crate) const PSF_SIGMA_ERROR: &str = "sigma must be finite and in 2.0..=12.0";
pub(crate) const PSF_NO_STARS_ERROR: &str = "no isolated stars detected for Moffat PSF estimation";
pub(crate) const DECONV_SIGMA_ERROR: &str = "psf_sigma must be finite and in 0.4..=6.0";
pub(crate) const WIENER_SIGMA_ERROR: &str = "psf_sigma must be finite and in 0.4..=12.0";
pub(crate) const WIENER_NSR_ERROR: &str = "noise_to_signal must be finite and in 0.0..=10.0";
pub(crate) const DECONV_ITERS_ERROR: &str = "iterations must be in 1..=50";
pub(crate) const DECONV_REG_ERROR: &str = "regularization_weight must be finite and in 0.0..=1.0";
pub(crate) const DECONV_DERING_ERROR: &str = "deringing parameters must be finite and in 0.0..=1.0";
pub(crate) const DECONV_KERNEL_ERROR: &str =
    "custom MoffatPsf kernel must be odd square, finite, non-negative and positive sum";
pub(crate) const FFT_RL_MIN_KSIZE: usize = 21;
pub(crate) const FFT_RL_MIN_PIXELS: usize = 256;
pub(crate) const FFT_RL_COST_RATIO: u64 = 20;
pub(crate) const FFT_HDR_SCALE_THRESHOLD: f64 = 1.0e12;
pub(crate) const STAMP_RAD: i32 = 7;
pub(crate) const STAMP_SIZE: usize = 15;
pub(crate) const STAMP_LEN: usize = 225;
pub(crate) const MAX_PSF_STARS: usize = 32;
pub(crate) const ISOLATION_DIST: f32 = 10.0;
pub(crate) const FLOOR_EPSILON: f32 = 1.0e-6;
pub(crate) const MAD_TO_SIGMA: f32 = 1.4826;
pub(crate) const SAMPLE_CAP: usize = 16_384;
pub(crate) const B3_K0: f32 = 1.0 / 16.0;
pub(crate) const B3_K1: f32 = 4.0 / 16.0;
pub(crate) const B3_K2: f32 = 6.0 / 16.0;
pub(crate) const BETA_GRID: [f64; 12] = [
    1.5, 1.75, 2.0, 2.25, 2.5, 2.75, 3.0, 3.5, 4.0, 4.5, 5.0, 6.0,
];
