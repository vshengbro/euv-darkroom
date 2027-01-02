use super::*;

/// Single circular brush dab inside a [`LocalMask::BrushMask`].
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct BrushDab {
    /// Horizontal center in normalized `[0, 1]` coordinates.
    #[get(type(copy))]
    pub(crate) x: f32,
    /// Vertical center in normalized `[0, 1]` coordinates.
    #[get(type(copy))]
    pub(crate) y: f32,
    /// Dab radius relative to the shorter image dimension (`> 0`).
    #[get(type(copy))]
    pub(crate) radius: f32,
    /// Dab core hardness in `0..=1` (`0` soft, `1` hard).
    #[get(type(copy))]
    pub(crate) hardness: f32,
    /// Dab accumulation flow in `0..=1`.
    #[get(type(copy))]
    pub(crate) flow: f32,
}

/// One non-destructive local adjustment layer combining a [`LocalMask`] with [`Adjustments`] and [`ColorGrade`] deltas.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct LocalAdjustment {
    /// Spatial or pixel-range selection mask.
    pub(crate) mask: LocalMask,
    /// Linear-light development delta applied inside the mask.
    #[get(type(copy))]
    pub(crate) adjustments: Adjustments,
    /// Commercial color grading delta applied inside the mask.
    #[get(type(copy))]
    pub(crate) color_grade: ColorGrade,
    /// Whether this local adjustment layer is active.
    #[get(type(copy))]
    pub(crate) enabled: bool,
}
