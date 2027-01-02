use super::*;

/// Single re-editable filter entry in a [`SmartObject`] filter stack.
#[derive(Clone, Copy, Data, Debug, Deserialize, New, PartialEq, Serialize)]
pub struct SmartFilter {
    /// Filter algorithm and parameters.
    #[get(type(copy))]
    pub(crate) kind: SmartFilterKind,
    /// Blend mode combining filtered output over the pre-filter image.
    #[get(type(copy))]
    pub(crate) blend: Blend,
    /// Filter opacity in `0..=1`.
    #[get(type(copy))]
    pub(crate) opacity: f32,
    /// Whether this filter executes during Smart Object evaluation.
    #[get(type(copy))]
    pub(crate) enabled: bool,
}

/// Non-destructive Smart Object storing immutable source pixels, cumulative transform, and filter stack.
#[derive(Clone, Data, Debug)]
pub struct SmartObject {
    /// Immutable original linear RGBA32F source image.
    #[get(pub(crate))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) source: Arc<Rgba32FImage>,
    /// Cumulative 3x3 forward homography mapping source pixels to canvas pixels.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) transform: [[f64; 3]; 3],
    /// Resampling kernel used when evaluating `transform`.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) resample_filter: ResampleFilter,
    /// Ordered re-editable Smart Filter stack evaluated after geometric transform.
    #[get(skip)]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) filters: Vec<SmartFilter>,
}
