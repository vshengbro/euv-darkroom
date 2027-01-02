use super::*;

/// Parsed metadata, chromaticity primaries, and transfer characteristics of an ICC profile.
#[derive(Clone, Debug, Deserialize, Getter, PartialEq, Serialize)]
pub struct IccProfileInfo {
    /// Human-readable profile description parsed from `desc` (ICC v2) or `mluc` (ICC v4).
    pub(crate) description: String,
    /// Data color space signature trimmed (for example `"RGB"`, `"CMYK"`, `"GRAY"`, `"Lab"`).
    pub(crate) color_space: String,
    /// Profile Connection Space signature trimmed (`"XYZ"` or `"Lab"`).
    pub(crate) pcs: String,
    /// Media white point CIE XYZ coordinates from the `wtpt` tag.
    #[get(type(copy))]
    pub(crate) white_point_xyz: [f32; 3],
    /// Red primary CIE 1931 `(x, y)` chromaticity coordinates.
    #[get(type(copy))]
    pub(crate) red_xy: [f32; 2],
    /// Green primary CIE 1931 `(x, y)` chromaticity coordinates.
    #[get(type(copy))]
    pub(crate) green_xy: [f32; 2],
    /// Blue primary CIE 1931 `(x, y)` chromaticity coordinates.
    #[get(type(copy))]
    pub(crate) blue_xy: [f32; 2],
    /// Effective scalar transfer curve gamma parsed or estimated from `rTRC`.
    #[get(type(copy))]
    pub(crate) trc_gamma: f32,
}
