use super::*;

/// Configuration options for [`Develop::stitch_panorama`].
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct PanoramaOptions {
    /// Output projection surface (`Planar`, `Cylindrical`, or `Spherical`).
    #[get(type(copy))]
    pub(crate) projection: PanoramaProjection,
    /// Seam blending strategy (`MultiBand` or `Feather`).
    #[get(type(copy))]
    pub(crate) blend_mode: PanoramaBlendMode,
    /// Camera focal length in pixels (`<= 0.0` auto-estimates `0.9 * max(w, h)`).
    #[get(type(copy))]
    pub(crate) focal_length_px: f32,
    /// Number of pyramid bands for multi-band blending (`1..=7`).
    #[get(type(copy))]
    pub(crate) blend_bands: u32,
    /// RANSAC reprojection inlier threshold in pixels (`0.5..=16.0`).
    #[get(type(copy))]
    pub(crate) ransac_threshold_px: f32,
    /// Enable automatic exposure gain equalization across overlapping frames.
    #[get(type(copy))]
    pub(crate) exposure_compensate: bool,
}

/// Detected Harris corner keypoint with multi-scale normalized 64-element patch descriptor.
#[derive(Clone, Debug)]
pub(crate) struct PanoKeypoint {
    /// Horizontal position in projected frame coordinates.
    pub(crate) x: f32,
    /// Vertical position in projected frame coordinates.
    pub(crate) y: f32,
    /// Zero-mean unit-L2 multi-scale contextual patch descriptor.
    pub(crate) desc: [f32; 64],
}

/// Projected intermediate frame with per-pixel validity mask for panorama registration.
#[derive(Clone, Debug)]
pub(crate) struct ProjectedFrame {
    /// Warped or original linear RGBA32F pixels.
    pub(crate) image: Rgba32FImage,
    /// Valid source-coverage mask (`true` inside warped source bounds).
    pub(crate) valid: Vec<bool>,
}
