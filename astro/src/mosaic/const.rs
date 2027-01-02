pub(crate) const EMPTY_PANELS_ERROR: &str = "at least one panel is required for mosaic stitching";
pub(crate) const PANEL_SIZE_ERROR: &str = "mosaic panels must be at least 2 by 2 pixels";
pub(crate) const PANEL_FINITE_ERROR: &str = "mosaic panel pixels must be finite";
pub(crate) const FEATHER_ERROR: &str = "feather_px must be finite and in 4.0..=512.0";
pub(crate) const MIN_MATCHES_ERROR: &str = "min_star_matches must be in 3..=64";
pub(crate) const DISCONNECTED_ERROR: &str =
    "could not register all mosaic panels via overlapping stars";
pub(crate) const CANVAS_LIMIT_ERROR: &str = "stitched mosaic canvas exceeds maximum pixel limit";
pub(crate) const MAX_MOSAIC_PIXELS: u64 = 67_108_864;
pub(crate) const MOSAIC_STAR_LIMIT: usize = 160;
pub(crate) const MOSAIC_TRI_STARS: usize = 120;
pub(crate) const MOSAIC_TRI_KNN: usize = 7;
pub(crate) const OVERLAP_SAMPLES: usize = 3_000;
pub(crate) const RIDGE_LAMBDA: f64 = 1.0e-4;
pub(crate) const MAD_TO_SIGMA: f64 = 1.4826;
