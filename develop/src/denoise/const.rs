/// Maximum search radius for Non-Local Means denoising.
pub(crate) const MAX_NLM_SEARCH: u32 = 8;
/// Maximum spatial radius for Guided Filter and Bilateral denoising.
pub(crate) const MAX_DENOISE_RADIUS: u32 = 16;
/// Key name for Non-Local Means denoising.
pub(crate) const KEY_NLM: &str = "nlm";
/// Key name for multi-scale wavelet BayesShrink denoising.
pub(crate) const KEY_WAVELET: &str = "wavelet";
/// Key name for linear-time guided-filter denoising.
pub(crate) const KEY_GUIDED: &str = "guided";
/// Key name for true Gaussian-spatial bilateral denoising.
pub(crate) const KEY_BILATERAL: &str = "bilateral";
