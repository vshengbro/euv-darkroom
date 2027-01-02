use super::*;

/// Supported Photoshop layer blend modes covering all 27 standard modes.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum PsdBlend {
    /// Source and destination are combined with source alpha.
    Normal,
    /// Stochastic alpha dissolve.
    Dissolve,
    /// Keep the darker color channel.
    Darken,
    /// Multiply color channels.
    Multiply,
    /// Darken toward the source color.
    ColorBurn,
    /// Linearly burn destination by source.
    LinearBurn,
    /// Choose the pixel with lower luminance.
    DarkerColor,
    /// Keep the lighter color channel.
    Lighten,
    /// Screen color channels.
    Screen,
    /// Brighten toward the source color.
    ColorDodge,
    /// Add source and destination channels.
    LinearDodge,
    /// Choose the pixel with higher luminance.
    LighterColor,
    /// Overlay color channels.
    Overlay,
    /// Apply a soft overlay transfer.
    SoftLight,
    /// Apply a hard overlay transfer.
    HardLight,
    /// Combine Color Dodge and Color Burn at midpoint.
    VividLight,
    /// Combine Linear Dodge and Linear Burn at midpoint.
    LinearLight,
    /// Replace extremes depending on source luminance.
    PinLight,
    /// Threshold sum of source and destination.
    HardMix,
    /// Take the absolute channel difference.
    Difference,
    /// Exclude overlapping color channels.
    Exclusion,
    /// Subtract source from destination.
    Subtract,
    /// Divide destination by source.
    Divide,
    /// Preserve destination saturation and luminance with source hue.
    Hue,
    /// Preserve destination hue and luminance with source saturation.
    Saturation,
    /// Preserve destination luminance with source hue and saturation.
    Color,
    /// Preserve destination hue and saturation with source luminance.
    Luminosity,
}

/// Photoshop layer folder group section divider marker from the `lsct` block.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum PsdSectionDivider {
    /// Regular pixel layer rather than a folder divider.
    #[default]
    Normal,
    /// Open layer group folder header.
    OpenFolder,
    /// Closed layer group folder header.
    ClosedFolder,
    /// Hidden bounding divider marking the bottom end of a layer group.
    BoundingSectionDivider,
}
