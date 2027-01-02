pub(crate) const NB_EMPTY_ERROR: &str = "narrowband input images must be non-empty";
pub(crate) const NB_DIM_ERROR: &str =
    "all provided narrowband and RGB images must match dimensions";
pub(crate) const NB_WEIGHT_ERROR: &str = "narrowband weights must be finite and in 0.0..=5.0";
pub(crate) const NB_CONTINUUM_ERROR: &str = "continuum_scale must be finite and in 0.0..=2.0";
pub(crate) const NB_SCNR_ERROR: &str = "scnr_amount must be finite and in 0.0..=1.0";
pub(crate) const NB_OIII_REQ_ERROR: &str = "oiii image is required for selected narrowband palette";
pub(crate) const NB_SII_REQ_ERROR: &str = "sii image is required for selected narrowband palette";
pub(crate) const NB_RGB_REQ_ERROR: &str = "rgb image is required for HaRgbContinuum palette";
pub(crate) const NB_SKY_SAMPLES: usize = 16_384;
