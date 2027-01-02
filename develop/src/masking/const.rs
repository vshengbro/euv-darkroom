/// Maximum OKLab color-range tolerance scale.
pub(crate) const COLOR_RANGE_SCALE: f32 = 0.5;
/// Maximum OKLab color-range feather rolloff width.
pub(crate) const COLOR_RANGE_FEATHER_SCALE: f32 = 0.25;
/// Maximum sRGB luminance-range feather rolloff width.
pub(crate) const LUMA_RANGE_FEATHER_SCALE: f32 = 0.25;
/// Minimum valid radial or brush radius to avoid division by zero.
pub(crate) const MIN_MASK_RADIUS: f32 = 1.0e-5;
