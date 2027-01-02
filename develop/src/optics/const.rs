/// Error reported when multi-frame photography operations receive fewer than 2 matching frames.
pub(crate) const ERROR_NEED_FRAMES: &str =
    "operation requires at least two matching non-empty frames";
/// Error reported when EV bracket count does not match frame count or contains non-finite values.
pub(crate) const ERROR_EV_OFFSETS: &str = "exposure offsets must match frame count and be finite";
/// Error reported when background polynomial degree is outside `1..=3`.
pub(crate) const ERROR_POLY_DEGREE: &str = "background polynomial degree must be in 1..=3";
/// Number of grid tiles per axis for 2D polynomial background extraction.
pub(crate) const ABE_GRID_TILES: usize = 12;
/// Maximum sampled pixels per ABE tile before striding keeps 45MP extraction sub-5ms.
pub(crate) const ABE_MAX_TILE_SAMPLES: usize = 4096;
/// Default lower and upper hue angles (degrees) for axial purple fringe removal.
pub(crate) const DEFAULT_PURPLE_HUE: [f32; 2] = [265.0, 330.0];
/// Default lower and upper hue angles (degrees) for axial green fringe removal.
pub(crate) const DEFAULT_GREEN_HUE: [f32; 2] = [95.0, 165.0];
/// Smooth hue feather margin (degrees) outside axial defringe hue bounds.
pub(crate) const DEFRINGE_HUE_FEATHER_DEG: f32 = 18.0;
/// Lower local luminance contrast edge threshold for axial defringing.
pub(crate) const DEFRINGE_EDGE_LOW: f32 = 0.12;
/// Upper local luminance contrast edge threshold for full axial defringing.
pub(crate) const DEFRINGE_EDGE_HIGH: f32 = 0.45;
