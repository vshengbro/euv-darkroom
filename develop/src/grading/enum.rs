use super::*;

/// Cinema and photography HDR tone mapping curves.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ToneMapOperator {
    /// No tone mapping; retain scene-referred linear values.
    #[default]
    None,
    /// Narkowicz ACES fitted filmic curve.
    Aces,
    /// Smooth highlight-desaturating AgX filmic curve.
    AgX,
    /// Uncharted 2 / Hable filmic shoulder curve.
    Filmic,
    /// Extended Reinhard luminance-preserving curve.
    Reinhard,
}
