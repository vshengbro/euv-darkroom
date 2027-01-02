use super::*;

/// Extracted session image/timeline telemetry consumed by the deterministic recipe planner.
#[derive(Clone, Data, Debug)]
pub(crate) struct PlannerTelemetry {
    /// Serialized JSON telemetry snapshot returned alongside the planned recipe.
    pub(crate) json: Value,
    /// True when the inspected session is a video timeline.
    #[get(type(copy))]
    pub(crate) is_video: bool,
    /// First clip ID discovered on a video timeline, if any.
    #[get(type(copy))]
    pub(crate) first_clip_id: Option<u64>,
    /// Median sRGB luminance percentile (P50) in `0..=1`.
    #[get(type(copy))]
    pub(crate) median_luma: f64,
    /// Estimated dynamic range in EV stops between P01 and P99.
    #[get(type(copy))]
    pub(crate) dynamic_range_ev: f64,
    /// Count of linear highlight excursion pixels (`> 1.0`).
    #[get(type(copy))]
    pub(crate) clipped_highlights: u64,
    /// Mean chrominance magnitude in `0..=1`.
    #[get(type(copy))]
    pub(crate) mean_chroma: f64,
    /// Current session revision at inspection time.
    #[get(type(copy))]
    pub(crate) revision: u64,
}
