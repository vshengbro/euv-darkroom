use super::*;

/// Nine-point anchor alignment for Canvas Size extensions and crops.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CanvasAnchor {
    /// Align existing content to top-left corner.
    TopLeft,
    /// Align existing content to top center.
    TopCenter,
    /// Align existing content to top-right corner.
    TopRight,
    /// Align existing content to middle-left edge.
    CenterLeft,
    /// Center existing content in the resized canvas.
    #[default]
    Center,
    /// Align existing content to middle-right edge.
    CenterRight,
    /// Align existing content to bottom-left corner.
    BottomLeft,
    /// Align existing content to bottom center.
    BottomCenter,
    /// Align existing content to bottom-right corner.
    BottomRight,
}

/// Photoshop Liquify displacement brush mode.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LiquifyMode {
    /// Forward warp pushing pixels along the brush trajectory (alias for `ForwardWarp`).
    Push,
    /// Forward warp pushing pixels smoothly along the brush trajectory.
    ForwardWarp,
    /// Local displacement-field relaxation restoring warped pixels toward original positions.
    Reconstruct,
    /// Radial outward expansion from the stroke centers.
    Bloat,
    /// Radial inward contraction toward the stroke centers.
    Pucker,
    /// Clockwise rotational swirl around the stroke centers.
    TwirlCw,
    /// Counter-clockwise rotational swirl around the stroke centers.
    TwirlCcw,
}
