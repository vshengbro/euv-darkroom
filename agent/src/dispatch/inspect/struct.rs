use super::*;

/// Parallel per-strip visual QA metric accumulator merged across Rayon worker threads.
#[derive(Clone, Data, Debug)]
pub(crate) struct QaStripStats {
    /// Sum of squared sRGB channel differences.
    #[get(type(copy))]
    pub(crate) sq_sum: f64,
    /// Sum of absolute sRGB channel differences.
    #[get(type(copy))]
    pub(crate) abs_sum: f64,
    /// Maximum single-channel sRGB difference.
    #[get(type(copy))]
    pub(crate) max_delta: f64,
    /// Sum of CIEDE2000 perceptual color differences.
    #[get(type(copy))]
    pub(crate) de_sum: f64,
    /// Maximum CIEDE2000 perceptual color difference.
    #[get(type(copy))]
    pub(crate) de_max: f64,
    /// Sum of 8x8 windowed SSIM scores.
    #[get(type(copy))]
    pub(crate) ssim_sum: f64,
    /// Number of 8x8 SSIM windows accumulated.
    #[get(type(copy))]
    pub(crate) ssim_windows: usize,
    /// Fine histogram of CIEDE2000 values in `[0.0, DE_HIST_MAX]` for O(1)-merge P95 estimation.
    pub(crate) de_hist: Vec<u32>,
    /// Last accumulated histogram bin index for run-length coalescing.
    #[get(type(copy))]
    pub(crate) last_bin: usize,
    /// Pending coalesced count for `last_bin` to avoid back-to-back store-to-load stalls.
    #[get(type(copy))]
    pub(crate) last_run: u32,
}

/// Finalized visual QA metric aggregates packaged into the JSON response of `inspect.compare_snapshots`.
#[derive(Clone, Copy, Data, Debug)]
pub(crate) struct QaMetricsSummary {
    /// Image width in pixels.
    #[get(type(copy))]
    pub(crate) width: u32,
    /// Image height in pixels.
    #[get(type(copy))]
    pub(crate) height: u32,
    /// Total evaluated pixels.
    #[get(type(copy))]
    pub(crate) count: usize,
    /// Evaluated channel count (`3` or `4`).
    #[get(type(copy))]
    pub(crate) channels: usize,
    /// Sum of squared channel errors.
    #[get(type(copy))]
    pub(crate) sq_sum: f64,
    /// Sum of absolute channel errors.
    #[get(type(copy))]
    pub(crate) abs_sum: f64,
    /// Maximum channel error.
    #[get(type(copy))]
    pub(crate) max_delta: f64,
    /// Mean windowed SSIM score.
    #[get(type(copy))]
    pub(crate) ssim: f64,
    /// Mean CIEDE2000 perceptual difference.
    #[get(type(copy))]
    pub(crate) de_mean: f64,
    /// 95th-percentile CIEDE2000 perceptual difference.
    #[get(type(copy))]
    pub(crate) de_p95: f64,
    /// Maximum CIEDE2000 perceptual difference.
    #[get(type(copy))]
    pub(crate) de_max: f64,
}

/// Shared read-only buffers and lookup tables passed to per-pixel QA accumulation.
#[derive(Clone, Copy, Data, Debug)]
pub(crate) struct QaPixelContext<'a> {
    /// Raw RGBA32F slice of reference image.
    #[get(type(copy))]
    pub(crate) raw_a: &'a [f32],
    /// Raw RGBA32F slice of target image.
    #[get(type(copy))]
    pub(crate) raw_b: &'a [f32],
    /// True when zero-alpha pixels in `raw_a` mask RGB to zero.
    #[get(type(copy))]
    pub(crate) mask_a: bool,
    /// True when zero-alpha pixels in `raw_b` mask RGB to zero.
    #[get(type(copy))]
    pub(crate) mask_b: bool,
    /// True when alpha participates in MSE/MAE/Max Delta.
    #[get(type(copy))]
    pub(crate) include_alpha: bool,
    /// Linear-to-sRGB f32 lookup table.
    #[get(type(copy))]
    pub(crate) srgb_lut: &'a [f32; 16385],
    /// CIEDE2000 hue `(T, -sin(2*dTheta))` lookup table.
    #[get(type(copy))]
    pub(crate) hue_lut: &'a [(f32, f32); HUE_LUT_LEN],
    /// Fine histogram bin scale factor.
    #[get(type(copy))]
    pub(crate) hist_scale: f32,
}
