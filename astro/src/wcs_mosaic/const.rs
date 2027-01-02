pub(crate) const WCS_MOSAIC_EMPTY_ERROR: &str = "at least one WCS panel is required";
pub(crate) const WCS_MOSAIC_FEATHER_ERROR: &str = "feather_px must be finite and in 4.0..=512.0";
pub(crate) const WCS_MOSAIC_PANEL_SIZE_ERROR: &str = "every panel must be at least 2 by 2 pixels";
pub(crate) const WCS_MOSAIC_FINITE_ERROR: &str = "all panel pixels must be finite";
pub(crate) const WCS_MOSAIC_BOUNDS_ERROR: &str =
    "reprojected WCS mosaic dimensions must be in 2..=16384 and under 67M pixels";
pub(crate) const WCS_MOSAIC_HEMISPHERE_ERROR: &str =
    "WCS panels span opposite hemispheres or fail to project onto the output tangent plane";
pub(crate) const WCS_CATALOG_DIM_ERROR: &str = "image width and height must be positive";
pub(crate) const WCS_CATALOG_ENTRY_ERROR: &str =
    "catalog entries must have finite RA, Dec in -90..=90, and non-negative finite radius_arcmin";
pub(crate) const WCS_MOSAIC_MAX_DIM: u32 = 16_384;
pub(crate) const WCS_MOSAIC_MAX_PIXELS: u64 = 67_108_864;
pub(crate) const WCS_HORIZON_EPS: f64 = 1.0e-9;
pub(crate) const WCS_BORDER_SAMPLES: usize = 32;
pub(crate) const WCS_BG_STRIDE: usize = 4;
