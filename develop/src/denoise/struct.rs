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

/// Immutable image and patch parameters passed to one Darbon NLM tile pass.
#[derive(Clone, Copy)]
pub(crate) struct NlmTileSpec {
    /// Full image width.
    pub(crate) w: usize,
    /// Full image height.
    pub(crate) h: usize,
    /// Search window half-width.
    pub(crate) sr: usize,
    /// Patch half-width.
    pub(crate) pr: usize,
    /// Precomputed inverse decay `1 / (h^2 * patch_area)`.
    pub(crate) inv_h2: f32,
}

/// Thread-local reusable buffers for L1-tiled Darbon Integral-Image NLM.
pub(crate) struct NlmTileScratch {
    /// Clamped padded tile samples.
    pub(crate) src_pad: Vec<f32>,
    /// Per-shift 2D summed-area table in capped `f32`.
    pub(crate) sat: Vec<f32>,
    /// Weighted pixel value accumulator for the active tile.
    pub(crate) sum: Vec<f32>,
    /// Total neighbor weight accumulator for the active tile.
    pub(crate) w_sum: Vec<f32>,
    /// Maximum neighbor weight seen per pixel for self-weight assignment.
    pub(crate) max_w: Vec<f32>,
}
