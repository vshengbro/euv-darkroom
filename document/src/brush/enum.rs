use super::*;

/// Luminance tonal range targeted by Dodge and Burn brush presets.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TonalRange {
    /// Emphasize dark shadow tones (`(1 - L)^2`).
    Shadows,
    /// Emphasize midtone values (`4 L (1 - L)`).
    #[default]
    Midtones,
    /// Emphasize bright highlight tones (`L^2`).
    Highlights,
}
