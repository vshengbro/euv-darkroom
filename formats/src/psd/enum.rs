/// Supported Photoshop layer blend modes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PsdBlend {
    /// Source and destination are combined with source alpha.
    Normal,
    /// Multiply color channels.
    Multiply,
    /// Screen color channels.
    Screen,
    /// Overlay color channels.
    Overlay,
    /// Keep the lighter color channel.
    Lighten,
    /// Keep the darker color channel.
    Darken,
    /// Take the absolute channel difference.
    Difference,
    /// Brighten toward the source color.
    ColorDodge,
    /// Darken toward the source color.
    ColorBurn,
    /// Apply a soft overlay transfer.
    SoftLight,
    /// Apply a hard overlay transfer.
    HardLight,
    /// Exclude overlapping color channels.
    Exclusion,
}
