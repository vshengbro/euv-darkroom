use super::*;

/// Linear-light landscape and astrophotography controls.
#[derive(Clone, Copy, Debug, Default, Deserialize, Getter, PartialEq, Serialize, Setter)]
pub struct Adjustments {
    /// Exposure in stops; negative darkens and positive brightens.
    #[get(type(copy))]
    pub(crate) exposure: f32,
    /// Linear contrast around the scene-referred middle gray pivot.
    #[get(type(copy))]
    pub(crate) contrast: f32,
    /// Highlight recovery or brightening strength.
    #[get(type(copy))]
    pub(crate) highlights: f32,
    /// Shadow lift or deepening strength.
    #[get(type(copy))]
    pub(crate) shadows: f32,
    /// High-luminance white-point adjustment strength.
    #[get(type(copy))]
    pub(crate) whites: f32,
    /// Black-point lift or crush strength.
    #[get(type(copy))]
    pub(crate) blacks: f32,
    /// Warmth or coolth of the white balance.
    #[get(type(copy))]
    pub(crate) temperature: f32,
    /// Magenta or green tint strength.
    #[get(type(copy))]
    pub(crate) tint: f32,
    /// Global saturation adjustment strength.
    #[get(type(copy))]
    pub(crate) saturation: f32,
    /// Selective saturation boost for muted colors.
    #[get(type(copy))]
    pub(crate) vibrance: f32,
    /// Fine-scale halo-free edge-aware surface texture enhancement strength (`-1..=1`).
    #[serde(default)]
    #[get(type(copy))]
    pub(crate) texture: f32,
    /// Midtone local-contrast strength.
    #[get(type(copy))]
    pub(crate) clarity: f32,
    /// Atmospheric haze reduction strength.
    #[get(type(copy))]
    pub(crate) dehaze: f32,
    /// Radial optical darkening strength.
    #[get(type(copy))]
    pub(crate) vignette: f32,
    /// Luminance-only unsharp-mask strength.
    #[get(type(copy))]
    pub(crate) sharpen: f32,
    /// Edge-aware bilateral denoising strength.
    #[get(type(copy))]
    pub(crate) denoise: f32,
    /// Luminance-preserving chroma-only bilateral denoising strength.
    #[get(type(copy))]
    pub(crate) chroma_noise: f32,
    /// Isolated single-channel hot-pixel repair, from zero (off) to one (local median).
    #[get(type(copy))]
    pub(crate) hot_pixel: f32,
    /// Astrophotography asinh stretch strength.
    #[get(type(copy))]
    pub(crate) stretch: f32,
    /// Top-edge sky-darkening strength.
    #[get(type(copy))]
    pub(crate) gradient: f32,
}
