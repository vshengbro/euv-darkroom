pub(crate) const SCALE_ERROR: &str = "drizzle scale must be in 1..=3";
pub(crate) const DROP_ERROR: &str = "drop_fraction must be a finite value in 0.1..=1.0";
pub(crate) const MAX_DRIZZLE_PIXELS: u64 = 134_217_728;
pub(crate) const SIZE_LIMIT_ERROR: &str = "drizzled output exceeds pixel limit";
pub(crate) const WEIGHT_EPSILON: f64 = 1.0e-12;
pub(crate) const DRIZZLE_MAD_SIGMA: f64 = 1.4826;
pub(crate) const DRIZZLE_REJECT_KAPPA: f64 = 3.0;
