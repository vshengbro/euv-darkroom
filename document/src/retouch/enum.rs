use super::*;

/// Extended Photoshop retouching brush tool variants.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RetouchBrush {
    /// Standard paint brush with configurable hardness and flow.
    Brush,
    /// Opacity-aware eraser with configurable hardness and flow.
    Eraser,
    /// Tonal lightening brush.
    Dodge,
    /// Tonal darkening brush.
    Burn,
    /// Local Gaussian blur brush.
    Blur,
    /// Local unsharp-mask sharpening brush.
    Sharpen,
    /// Smudge brush carrying sampled color along the stroke trajectory.
    Smudge,
    /// Sponge brush increasing local saturation.
    SpongeSaturate,
    /// Sponge brush decreasing local saturation.
    SpongeDesaturate,
    /// Layer mask hiding brush.
    Mask,
    /// Layer mask revealing brush.
    Reveal,
}
