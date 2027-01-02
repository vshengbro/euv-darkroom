/// Maximum search radius for Non-Local Means denoising.
pub(crate) const MAX_NLM_SEARCH: u32 = 8;
/// Maximum spatial radius for Guided Filter and Bilateral denoising.
pub(crate) const MAX_DENOISE_RADIUS: u32 = 16;
/// Tile side length for L1-cache-resident Darbon Integral-Image NLM.
pub(crate) const NLM_TILE_SIZE: usize = 64;
/// Maximum range bins in the Paris & Durand quantized bilateral grid.
pub(crate) const MAX_BILATERAL_DEPTH: usize = 96;
/// Padding cells on each boundary of the 3D bilateral grid.
pub(crate) const BILATERAL_PAD: usize = 2;
/// Normalized 5-tap Gaussian kernel (`sigma = 1.0`) for bilateral grid filtering.
pub(crate) const GAUSS_5_TAP: [f32; 5] = [0.061_36, 0.244_77, 0.387_74, 0.244_77, 0.061_36];
/// Key name for Non-Local Means denoising.
pub(crate) const KEY_NLM: &str = "nlm";
/// Key name for multi-scale wavelet BayesShrink denoising.
pub(crate) const KEY_WAVELET: &str = "wavelet";
/// Key name for linear-time guided-filter denoising.
pub(crate) const KEY_GUIDED: &str = "guided";
/// Key name for true Gaussian-spatial bilateral denoising.
pub(crate) const KEY_BILATERAL: &str = "bilateral";
