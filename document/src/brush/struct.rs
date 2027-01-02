use super::*;

/// Evaluated brush dab instance along a rasterized stroke path.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BrushDab {
    /// Dab center X in document pixel space.
    pub(crate) cx: f32,
    /// Dab center Y in document pixel space.
    pub(crate) cy: f32,
    /// Effective dab major radius in pixels.
    pub(crate) radius: f32,
    /// Cosine of tip rotation angle.
    pub(crate) cos_a: f32,
    /// Sine of tip rotation angle.
    pub(crate) sin_a: f32,
    /// Inverse tip roundness (`1 / roundness`).
    pub(crate) inv_roundness: f32,
    /// Tip hardness in `0..=1`.
    pub(crate) hardness: f32,
    /// Effective dab flow weight in `0..=1`.
    pub(crate) flow: f32,
    /// Effective dab opacity cap in `0..=1`.
    pub(crate) opacity: f32,
}

/// Commercial Photoshop brush preset controlling tip geometry, dynamics, blend, and tonal range.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct BrushPreset {
    /// Nominal brush tip radius in pixels (`0.5..=256`).
    #[get(type(copy))]
    pub(crate) radius: f32,
    /// Radial tip hardness in `0..=1`.
    #[get(type(copy))]
    pub(crate) hardness: f32,
    /// Elliptical tip minor-to-major aspect ratio in `0.05..=1`.
    #[get(type(copy))]
    pub(crate) roundness: f32,
    /// Tip rotation angle in degrees (`-360..=360`).
    #[get(type(copy))]
    pub(crate) angle_deg: f32,
    /// Dab spacing expressed as a multiple of brush diameter (`0.05..=5`).
    #[get(type(copy))]
    pub(crate) spacing: f32,
    /// Perpendicular scatter distance expressed as a multiple of radius (`0..=5`).
    #[get(type(copy))]
    pub(crate) scatter: f32,
    /// Random per-dab size reduction jitter in `0..=1`.
    #[get(type(copy))]
    pub(crate) size_jitter: f32,
    /// Random per-dab opacity jitter in `0..=1`.
    #[get(type(copy))]
    pub(crate) opacity_jitter: f32,
    /// Random per-dab flow jitter in `0..=1`.
    #[get(type(copy))]
    pub(crate) flow_jitter: f32,
    /// Stroke opacity cap in `0..=1`.
    #[get(type(copy))]
    pub(crate) opacity: f32,
    /// Per-dab flow deposition rate in `0..=1`.
    #[get(type(copy))]
    pub(crate) flow: f32,
    /// Stroke blend mode (any non-`PassThrough` blend mode).
    #[get(type(copy))]
    pub(crate) blend: Blend,
    /// Tonal weighting targeted by Dodge and Burn strokes.
    #[get(type(copy))]
    pub(crate) tonal_range: TonalRange,
    /// Deterministic PRNG seed for scatter and dynamics jitter.
    #[get(type(copy))]
    pub(crate) seed: u64,
}

/// Configuration for the wet paint-reservoir Mixer Brush tool.
#[derive(Clone, Copy, Data, Debug, Deserialize, New, PartialEq, Serialize)]
pub struct MixerBrushConfig {
    /// Underlying tip geometry and dynamics preset.
    #[get(type(copy))]
    pub(crate) preset: BrushPreset,
    /// Canvas color pickup wetness in `0..=1`.
    #[get(type(copy))]
    pub(crate) wetness: f32,
    /// Reservoir refill rate from `pickup_color` in `0..=1`.
    #[get(type(copy))]
    pub(crate) load: f32,
    /// Mixing balance between loaded pigment and canvas pickup in `0..=1`.
    #[get(type(copy))]
    pub(crate) mix: f32,
    /// Initial linear RGBA pigment loaded on the brush bristles.
    #[get(type(copy))]
    pub(crate) pickup_color: [f32; 4],
}
