pub(crate) const WCS_NONFINITE_ERROR: &str = "WCS parameters and coordinates must be finite";
pub(crate) const WCS_DEC_ERROR: &str = "declination must be finite and in -90.0..=90.0 degrees";
pub(crate) const WCS_SINGULAR_CD_ERROR: &str = "WCS CD matrix determinant is singular";
pub(crate) const WCS_SIP_ORDER_ERROR: &str = "WCS SIP polynomial order must be in 0..=9";
pub(crate) const WCS_SIP_COEFF_ERROR: &str =
    "WCS SIP coefficients must be finite with p + q <= order";
pub(crate) const WCS_HEMISPHERE_ERROR: &str =
    "sky coordinate lies on or behind the gnomonic tangent horizon";
pub(crate) const WCS_SIP_CONVERGE_ERROR: &str = "inverse SIP distortion solver failed to converge";
pub(crate) const WCS_DET_EPSILON: f64 = 1.0e-24;
pub(crate) const WCS_HORIZON_EPSILON: f64 = 1.0e-12;
pub(crate) const WCS_MAX_SIP_ORDER: u32 = 9;
pub(crate) const WCS_SIP_MAX_ITERS: usize = 32;
pub(crate) const WCS_SIP_TOL: f64 = 1.0e-12;
pub(crate) const WCS_SIP_VERIFY_TOL: f64 = 1.0e-5;
