pub(crate) const VELOCITY_ERROR: &str = "comet velocity components must be finite";
pub(crate) const KAPPA_RANGE_ERROR: &str = "comet kappa must be finite and in 0.5..=10.0";
pub(crate) const EPHEMERIS_TIMESTAMPS_ERROR: &str =
    "timestamps_sec length must match frames and contain only finite values";
pub(crate) const EPOCH_ERROR: &str = "epoch_sec must be finite";
pub(crate) const SKY_SAMPLE_LIMIT: usize = 8_192;
