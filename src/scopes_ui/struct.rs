use super::*;

/// Pre-rasterized RGBA8 textures for broadcast scopes uploaded as one GPU image per scope.
#[derive(Clone, Getter)]
pub(crate) struct ScopeTextures {
    /// 256x128 RGB + Luma log-scale histogram texture.
    pub(crate) histogram: ImageBuffer,
    /// 256x128 IRE 0–100 luma waveform texture.
    pub(crate) waveform: ImageBuffer,
    /// 256x128 3-column RGB parade texture.
    pub(crate) parade: ImageBuffer,
    /// 128x128 circular Cb/Cr vectorscope texture with skin-tone line and targets.
    pub(crate) vectorscope: ImageBuffer,
    /// 256x64 Ansel Adams 11-zone exposure distribution texture.
    pub(crate) zones: ImageBuffer,
    /// 160x160 CIE 1931 xy chromaticity gamut diagram with sRGB/P3/Rec.2020 triangles.
    pub(crate) cie_1931: ImageBuffer,
}
