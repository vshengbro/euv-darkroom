use super::*;

/// Geometric style for Photoshop Gradient Fill tool.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GradientFillShape {
    /// Linear transition along start-to-end axis.
    #[default]
    Linear,
    /// Circular transition outward from start to end radius.
    Radial,
    /// Conical clockwise sweep around start point.
    Angle,
    /// Symmetric mirrored linear gradient around start point.
    Reflected,
    /// Manhattan-diamond radial gradient.
    Diamond,
}

/// Color interpolation space used when evaluating multi-stop gradients.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GradientInterpolation {
    /// Direct linear-light RGB channel interpolation.
    #[default]
    Linear,
    /// Perceptually uniform OKLab interpolation preserving smooth lightness and chroma transitions.
    Oklab,
}
