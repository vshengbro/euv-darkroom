use super::*;

/// Complete luminance and chrominance noise reduction specification.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct DenoiseProfile {
    /// Selected denoising algorithm.
    #[get(type(copy))]
    pub(crate) method: DenoiseMethod,
    /// Luminance noise reduction strength in `0..=1`.
    #[get(type(copy))]
    pub(crate) luma_strength: f32,
    /// Chrominance noise reduction strength in `0..=1`.
    #[get(type(copy))]
    pub(crate) chroma_strength: f32,
    /// Detail preservation factor in `0..=1` (higher retains micro-contrast).
    #[get(type(copy))]
    pub(crate) detail_preserve: f32,
    /// Spatial filter radius or NLM search radius in pixels (`1..=16`).
    #[get(type(copy))]
    pub(crate) radius: u32,
}

/// Commercial Unsharp Mask sharpening parameters.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct UnsharpMask {
    /// Sharpening gain (`0..=5`).
    #[get(type(copy))]
    pub(crate) amount: f32,
    /// Blur radius in pixels (`1..=32`).
    #[get(type(copy))]
    pub(crate) radius: u32,
    /// Minimum local contrast delta before sharpening engages (`0..=1`).
    #[get(type(copy))]
    pub(crate) threshold: f32,
}
