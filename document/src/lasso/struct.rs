use super::*;

/// Full configuration for pro multi-stop gradient fills with OKLab/Linear interpolation and dithering.
#[derive(Clone, Data, Debug, Deserialize, New, PartialEq, Serialize)]
pub struct GradientFillOptions {
    /// Start coordinate `(x0, y0)` in pixel space.
    #[get(type(copy))]
    pub(crate) start: (f32, f32),
    /// End coordinate `(x1, y1)` in pixel space.
    #[get(type(copy))]
    pub(crate) end: (f32, f32),
    /// Gradient geometry (`Linear`, `Radial`, `Angle`, `Reflected`, `Diamond`).
    #[get(type(copy))]
    pub(crate) kind: GradientType,
    /// Color stops `(position in 0..=1, linear RGBA)`.
    pub(crate) stops: Vec<(f32, [f32; 4])>,
    /// Overall gradient opacity in `0..=1`.
    #[get(type(copy))]
    pub(crate) opacity: f32,
    /// Compositing blend mode.
    #[get(type(copy))]
    pub(crate) blend: Blend,
    /// Stop color interpolation space (`Linear` or `Oklab`).
    #[new(skip)]
    #[get(type(copy))]
    pub(crate) interpolation: GradientInterpolation,
    /// Enables high-frequency zero-mean triangular dithering to eliminate banding.
    #[new(skip)]
    #[get(type(copy))]
    pub(crate) dither: bool,
}
