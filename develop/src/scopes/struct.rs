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

/// Thread-local parallel accumulator merged across disjoint column bands inside `Develop::compute_scopes`.
pub(crate) struct ScopeAccum {
    /// 256-bin R/G/B/Luma display histograms.
    pub(crate) histograms: [[u32; 256]; 4],
    /// Raw vectorscope density grid (`vec_pad`).
    pub(crate) vec_raw: Vec<u32>,
    /// Strided positive linear luminance samples for dynamic range EV.
    pub(crate) luma_samples: Vec<f32>,
    /// Visible pixel count.
    pub(crate) visible_count: u64,
    /// Cumulative fixed-point chrominance sum (`0..=65535` per pixel).
    pub(crate) chroma_sum_u64: u64,
    /// Cumulative integer hue X projection (`2*R - G - B`) weighted by chroma.
    pub(crate) hue_cos_i: i64,
    /// Cumulative integer hue Y projection (`G - B`) weighted by chroma.
    pub(crate) hue_sin_i: i64,
    /// Below-zero linear channel excursion counts.
    pub(crate) below: [u64; 3],
    /// Above-one linear channel excursion counts.
    pub(crate) above: [u64; 3],
    /// Distinct pixels with any channel below zero.
    pub(crate) shadows: u64,
    /// Distinct pixels with any channel above one.
    pub(crate) highlights: u64,
}

/// Compact thread-local horizontal-stripe accumulator for standard `sh_pad == 128`, `vs == 128` broadcast scopes.
pub(crate) struct Fast128Accum {
    /// 256-bin R/G/B/Luma display histograms.
    pub(crate) histograms: [[u32; 256]; 4],
    /// Interleaved `[sx][plane][wy]` 16-bit density bins (`sw` columns of 4 planes × 128 `u16`s).
    pub(crate) grid: Vec<[[u16; 128]; 4]>,
    /// Raw 128x128 vectorscope density grid (`16,384` `u32` bins).
    pub(crate) vec_raw: Vec<u32>,
    /// Strided positive linear luminance samples for dynamic range EV.
    pub(crate) luma_samples: Vec<f32>,
    /// Visible pixel count.
    pub(crate) visible_count: u64,
    /// Below-zero linear channel excursion counts.
    pub(crate) below: [u64; 3],
    /// Above-one linear channel excursion counts.
    pub(crate) above: [u64; 3],
    /// Distinct pixels with any channel below zero.
    pub(crate) shadows: u64,
    /// Distinct pixels with any channel above one.
    pub(crate) highlights: u64,
}
