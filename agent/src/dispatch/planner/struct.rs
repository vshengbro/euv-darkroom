use super::*;

/// Extracted session image/timeline telemetry consumed by the deterministic recipe planner.
#[derive(Clone, Data, Debug)]
pub(crate) struct PlannerTelemetry {
    /// Serialized JSON telemetry snapshot returned alongside the planned recipe.
    pub(crate) json: Value,
    /// True when the inspected session is a video timeline.
    #[get(type(copy))]
    pub(crate) is_video: bool,
    /// Source canvas width in pixels.
    #[get(type(copy))]
    pub(crate) width: u32,
    /// Source canvas height in pixels.
    #[get(type(copy))]
    pub(crate) height: u32,
    /// Number of layers in a photo session (`0` for video or no open session).
    #[get(type(copy))]
    pub(crate) layer_count: usize,
    /// First clip ID discovered on a video timeline, if any.
    #[get(type(copy))]
    pub(crate) first_clip_id: Option<u64>,
    /// Ordered video clip IDs discovered on the timeline (up to 4 for multi-clip layouts).
    pub(crate) clip_ids: Vec<u64>,
    /// Timeline `(start_sec, end_sec)` span of the first discovered video clip, if any.
    #[get(type(copy))]
    pub(crate) first_clip_span: Option<(f64, f64)>,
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
    /// Optional measured atmospheric RGB dispersion offsets when `astro_planetary` detects 2D structure.
    #[get(type(copy))]
    pub(crate) rgb_dispersion: Option<[f32; 4]>,
}

/// Deterministic parameters for generating a video clip reframing and grading recipe.
#[derive(Clone, Copy, Data, Debug)]
pub(crate) struct VideoRecipeSpec<'a> {
    /// Target video clip identifier.
    #[get(type(copy))]
    pub(crate) clip_id: u64,
    /// Target aspect preset key.
    #[get(type(copy))]
    pub(crate) aspect: &'a str,
    /// Tone mapping operator name.
    #[get(type(copy))]
    pub(crate) tone_map: &'a str,
    /// Clamped intensity multiplier.
    #[get(type(copy))]
    pub(crate) intensity: f64,
    /// Whether to include subtle cinema film grain.
    #[get(type(copy))]
    pub(crate) with_grain: bool,
    /// Whether to attach fade-in and fade-out transitions.
    #[get(type(copy))]
    pub(crate) with_fades: bool,
}
