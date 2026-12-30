use super::*;

/// Reconstruction filter kernel for premultiplied-alpha image resizing and warping.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResampleFilter {
    /// Nearest pixel center without interpolation.
    Nearest,
    /// Linear tent kernel (support radius 1).
    Bilinear,
    /// Catmull-Rom cubic kernel (support radius 2).
    Bicubic,
    /// Three-lobe windowed sinc kernel (support radius 3), ideal for crisp photography and astro.
    #[default]
    Lanczos3,
}
