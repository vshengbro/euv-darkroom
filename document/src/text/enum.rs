use super::*;

/// Horizontal alignment applied to each laid-out line of a [`TextLayerData`].
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign {
    /// Align every line flush left to `origin.0`.
    #[default]
    Left,
    /// Center each line horizontally around `origin.0` (or `origin.0 + wrap_width / 2`).
    Center,
    /// Align each line flush right to `origin.0` (or `origin.0 + wrap_width`).
    Right,
}
