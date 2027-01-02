use super::*;

/// Complete set of 27 Photoshop-compatible HDR-safe compositing blend modes.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BlendMode {
    /// Standard Porter-Duff source-over compositing.
    #[default]
    Normal,
    /// Deterministic stochastic pixel selection driven by effective opacity.
    Dissolve,
    /// Per-channel minimum of source and backdrop.
    Darken,
    /// Per-channel product of source and backdrop.
    Multiply,
    /// Darkens the backdrop to reflect the source via inverted division.
    ColorBurn,
    /// Subtractive linear darkening (`d + s - 1`).
    LinearBurn,
    /// Keeps whichever pixel has lower Rec. 709 luminance without mixing channels.
    DarkerColor,
    /// Per-channel maximum of source and backdrop.
    Lighten,
    /// HDR-safe inverse multiplication brightening.
    Screen,
    /// Brightens the backdrop to reflect the source via safe division.
    ColorDodge,
    /// Additive linear brightening (`d + s`).
    LinearDodge,
    /// Keeps whichever pixel has higher Rec. 709 luminance without mixing channels.
    LighterColor,
    /// Multiplies dark backdrop values and screens bright backdrop values.
    Overlay,
    /// HDR-safe W3C soft-light contrast blend without negative square-root NaNs.
    SoftLight,
    /// Multiplies dark source values and screens bright source values.
    HardLight,
    /// Color burn for dark sources and color dodge for bright sources.
    VividLight,
    /// Linear burn for dark sources and linear dodge for bright sources.
    LinearLight,
    /// Darkens with dark sources and lightens with bright sources.
    PinLight,
    /// High-contrast per-channel threshold of linear light sum.
    HardMix,
    /// Per-channel absolute difference between source and backdrop.
    Difference,
    /// Lower-contrast symmetric inversion (`d + s - 2*d*s`).
    Exclusion,
    /// Per-channel subtraction (`d - s`).
    Subtract,
    /// Per-channel HDR-bounded division (`d / s`).
    Divide,
    /// Source hue combined with backdrop saturation and luminance.
    Hue,
    /// Source saturation combined with backdrop hue and luminance.
    Saturation,
    /// Source hue and saturation combined with backdrop luminance.
    Color,
    /// Source luminance combined with backdrop hue and saturation.
    Luminosity,
    /// Non-isolated group compositing mode that lets child blends interact with the backdrop.
    PassThrough,
}
