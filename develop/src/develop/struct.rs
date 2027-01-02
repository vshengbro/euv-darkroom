/// Stateless namespace for scene-referred image development operations.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Develop;

/// Hoisted per-image global development constants avoiding redundant per-pixel transcendental calls.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GlobalDevelopParams {
    /// Combined linear exposure and white-balance multipliers `[R, G, B]`.
    pub(crate) wb_gains: [f32; 3],
    /// Whether contrast pivot adjustment is active.
    pub(crate) has_contrast: bool,
    /// Precomputed `2.0^contrast` exponent.
    pub(crate) contrast_exp: f32,
    /// Precomputed `ln(SCENE_GRAY)`.
    pub(crate) scene_gray_ln: f32,
    /// Whether highlights, shadows, or whites tonal masking is active.
    pub(crate) has_tonal: bool,
    /// Clamped highlights slider.
    pub(crate) highlights: f32,
    /// Clamped shadows slider.
    pub(crate) shadows: f32,
    /// Clamped whites slider.
    pub(crate) whites: f32,
    /// Whether blacks offset is active.
    pub(crate) has_blacks: bool,
    /// Clamped blacks slider scaled by `BLACK_LIFT`.
    pub(crate) blacks_lift: f32,
    /// Whether saturation or vibrance adjustment is active.
    pub(crate) has_color: bool,
    /// Precomputed `1.0 + saturation`.
    pub(crate) sat_scale: f32,
    /// Clamped vibrance slider.
    pub(crate) vibrance: f32,
    /// Whether asinh stretch is active.
    pub(crate) has_stretch: bool,
    /// Clamped stretch blend factor.
    pub(crate) stretch: f32,
    /// Precomputed stretch softness factor.
    pub(crate) softness: f32,
    /// Precomputed `1.0 / softness.asinh()`.
    pub(crate) inv_norm: f32,
}
