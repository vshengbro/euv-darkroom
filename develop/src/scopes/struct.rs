use super::*;

/// Complete multi-dimensional photo and video telemetry scopes for a linear RGBA32F frame.
#[derive(Clone, Debug, Deserialize, Getter, PartialEq, Serialize)]
pub struct ImageScopes {
    /// 256-bin display sRGB histograms in `[R, G, B, Luma]` order.
    pub(crate) histograms: [Vec<u32>; 4],
    /// Display sRGB luminance percentiles `[P01, P05, P25, P50, P75, P95, P99]` in `0..=1`.
    #[get(type(copy))]
    pub(crate) percentiles_luma: [f32; 7],
    /// Estimated visible dynamic range in EV stops between P01 and P99 linear luminance.
    #[get(type(copy))]
    pub(crate) dynamic_range_ev: f32,
    /// Linear `<0` and `>1` HDR excursion counts across visible pixels.
    #[get(type(copy))]
    pub(crate) linear_range: LinearRange,
    /// Ansel Adams 11-zone exposure distribution (`Zone 0..=X`) as fractions summing to `1.0`.
    #[get(type(copy))]
    pub(crate) zones: [f32; 11],
    /// Horizontal bin count of `waveform` and each `parade` trace.
    #[get(type(copy))]
    pub(crate) scope_width: usize,
    /// Vertical level count of `waveform` and each `parade` trace (row 0 = top / highlight 1.0).
    #[get(type(copy))]
    pub(crate) scope_height: usize,
    /// Normalized Luma Waveform density grid (`scope_height * scope_width`) in `0..=1`.
    pub(crate) waveform: Vec<f32>,
    /// Normalized RGB Parade density grids `[R, G, B]` (`scope_height * scope_width` each) in `0..=1`.
    pub(crate) parade: [Vec<f32>; 3],
    /// Side length of the square Cb/Cr Vectorscope grid.
    #[get(type(copy))]
    pub(crate) vectorscope_size: usize,
    /// Normalized Cb/Cr Vectorscope density grid (`size * size`) in `0..=1`.
    pub(crate) vectorscope: Vec<f32>,
    /// Mean chrominance magnitude across visible pixels in `0..=1`.
    #[get(type(copy))]
    pub(crate) mean_chroma: f32,
    /// Dominant hue angle in degrees (`0..360`) weighted by pixel saturation.
    #[get(type(copy))]
    pub(crate) dominant_hue_deg: f32,
}

/// Thread-local parallel accumulator merged across row stripes inside `Develop::compute_scopes`.
pub(crate) struct ScopeAccum {
    /// 256-bin R/G/B/Luma display histograms.
    pub(crate) histograms: [[u32; 256]; 4],
    /// Ansel Adams 11-zone counts.
    pub(crate) zones_raw: [u64; 11],
    /// Raw waveform density grid.
    pub(crate) wave_raw: Vec<u32>,
    /// Raw RGB parade density grids.
    pub(crate) parade_raw: [Vec<u32>; 3],
    /// Raw vectorscope density grid.
    pub(crate) vec_raw: Vec<u32>,
    /// Strided positive linear luminance samples for dynamic range EV.
    pub(crate) luma_samples: Vec<f32>,
    /// Visible pixel count.
    pub(crate) visible_count: u64,
    /// Cumulative chrominance sum.
    pub(crate) chroma_sum: f64,
    /// Cumulative hue X projection weighted by chroma.
    pub(crate) hue_cos: f64,
    /// Cumulative hue Y projection weighted by chroma.
    pub(crate) hue_sin: f64,
    /// Below-zero linear channel excursion counts.
    pub(crate) below: [u64; 3],
    /// Above-one linear channel excursion counts.
    pub(crate) above: [u64; 3],
    /// Distinct pixels with any channel below zero.
    pub(crate) shadows: u64,
    /// Distinct pixels with any channel above one.
    pub(crate) highlights: u64,
}
