pub(crate) const SIGMA_ERROR: &str = "sigma must be finite and in 2..=12";
pub(crate) const RADIUS_ERROR: &str = "radius must be finite and in 1..=12";
pub(crate) const FEATHER_ERROR: &str = "feather must be finite and in 0..=12";
pub(crate) const STAR_MASK_DIMENSION_ERROR: &str = "image dimensions must be nonzero";
pub(crate) const STAR_MASK_SIZE_ERROR: &str = "image must not exceed 67108864 pixels";
pub(crate) const MAX_PIXELS: u64 = 67_108_864;
pub(crate) const NOISE_SAMPLES: usize = 4096;
