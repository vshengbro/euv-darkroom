use super::*;

/// Stateless namespace for registration, stacking and wavelet operations.
pub struct Astro;

/// Controls registration, frame quality selection and combination.
#[derive(Clone, Data, Debug)]
pub struct StackOptions {
    /// Registration model.
    #[get(type(copy))]
    pub(crate) registration: Registration,
    /// Robust per-pixel combiner.
    #[get(type(copy))]
    pub(crate) combine: Combine,
    /// Fraction of quality-ranked frames to retain, in `0..=1`.
    #[get(type(copy))]
    pub(crate) keep: f32,
    /// Enable multi-point local displacement refinement.
    #[get(type(copy))]
    pub(crate) local: bool,
    /// Maximum texture correlation search radius in pixels.
    #[get(type(copy))]
    pub(crate) search_radius: usize,
    /// Number of local alignment grid nodes per axis.
    #[get(type(copy))]
    pub(crate) grid_size: usize,
}

/// Measured frame displacement from reference to input coordinates.
#[derive(Clone, Copy, Data, Debug, Default, PartialEq)]
pub struct Offset {
    /// Horizontal source-coordinate displacement in pixels.
    #[get(type(copy))]
    pub(crate) dx: f32,
    /// Vertical source-coordinate displacement in pixels.
    #[get(type(copy))]
    pub(crate) dy: f32,
    /// Small-angle counterclockwise rotation in radians.
    #[get(type(copy))]
    pub(crate) rotation: f32,
}

/// Combined linear straight-alpha image and frame diagnostics.
#[derive(Clone, Data, Debug)]
pub struct StackResult {
    /// Registered and combined RGBA image, without HDR clipping.
    pub(crate) image: Rgba32FImage,
    /// Number of frames used in the final combination.
    #[get(type(copy))]
    pub(crate) used: usize,
    /// Number of frames excluded by quality selection or blank rejection.
    #[get(type(copy))]
    pub(crate) rejected: usize,
    /// Relative sharpness score in `0..=1` for every input frame.
    pub(crate) quality: Vec<f32>,
    /// Measured displacement for every input frame, in input order.
    pub(crate) offsets: Vec<Offset>,
}
