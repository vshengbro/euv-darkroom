use super::*;

/// Stateless namespace for registration, stacking and wavelet operations.
pub struct Astro;

/// Controls registration, frame quality selection and combination.
#[derive(Clone, Data, Debug, Deserialize, Serialize)]
pub struct StackOptions {
    /// Registration model.
    #[get(type(copy))]
    pub(crate) registration: Registration,
    /// Robust per-pixel combiner.
    #[get(type(copy))]
    pub(crate) combine: Combine,
    /// Fraction of quality-ranked frames to retain, in `0..=1`.
    #[get(type(copy))]
    pub(crate) keep: f32,
    /// Enable multi-point local displacement refinement.
    #[get(type(copy))]
    pub(crate) local: bool,
    /// Maximum texture correlation search radius in pixels.
    #[get(type(copy))]
    pub(crate) search_radius: usize,
    /// Number of local alignment grid nodes per axis.
    #[get(type(copy))]
    pub(crate) grid_size: usize,
    /// Lower rejection threshold in standard deviations for kappa-sigma modes.
    #[get(type(copy))]
    pub(crate) kappa_low: f32,
    /// Upper rejection threshold in standard deviations for kappa-sigma modes.
    #[get(type(copy))]
    pub(crate) kappa_high: f32,
    /// Optional sky background normalization before pixel rejection.
    #[get(type(copy))]
    pub(crate) sky_norm: SkyNormalization,
    /// Interpolation kernel used when warping registered frames.
    #[get(type(copy))]
    pub(crate) resample: ResampleFilter,
}

/// Measured frame displacement from reference to input coordinates.
#[derive(Clone, Copy, Data, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Offset {
    /// Horizontal source-coordinate displacement in pixels.
    #[get(type(copy))]
    pub(crate) dx: f32,
    /// Vertical source-coordinate displacement in pixels.
    #[get(type(copy))]
    pub(crate) dy: f32,
    /// Counterclockwise rotation in radians.
    #[get(type(copy))]
    pub(crate) rotation: f32,
}

/// Frame diagnostics with a linear image by default, or `()` for analysis only.
#[derive(Clone, Data, Debug, Deserialize, Serialize)]
pub struct StackResult<T = Rgba32FImage> {
    /// Registered straight-alpha image without HDR clipping, absent for a report.
    pub(crate) image: T,
    /// Number of frames used in the final combination.
    #[get(type(copy))]
    pub(crate) used: usize,
    /// Number of frames excluded by manual selection, quality selection or blank rejection.
    #[get(type(copy))]
    pub(crate) rejected: usize,
    /// Relative sharpness score in `0..=1` for every input frame.
    pub(crate) quality: Vec<f32>,
    /// Selection decisions indexed like the original frames, not sorted by score.
    pub(crate) decisions: Vec<FrameDecision>,
    /// Global source displacements in input order; identity for blank or unregistered frames.
    pub(crate) offsets: Vec<Offset>,
}

/// Controls subpixel Drizzle supersampling reconstruction.
#[derive(Clone, Copy, Data, Debug, Deserialize, Serialize)]
pub struct DrizzleOptions {
    /// Output linear magnification factor, in `2..=3`.
    #[get(type(copy))]
    pub(crate) scale: u32,
    /// Linear pixel drop shrink factor in `0.1..=1.0`.
    #[get(type(copy))]
    pub(crate) drop_fraction: f32,
    /// Registration model used to align frames before dropping.
    #[get(type(copy))]
    pub(crate) registration: Registration,
    /// Optional sky background normalization applied prior to drizzling.
    #[get(type(copy))]
    pub(crate) sky_norm: SkyNormalization,
}

/// Controls Richardson-Lucy PSF deconvolution with optional deringing.
#[derive(Clone, Copy, Data, Debug, Deserialize, Serialize)]
pub struct DeconvolveOptions {
    /// Gaussian PSF standard deviation in pixels, in `0.4..=6.0`.
    #[get(type(copy))]
    pub(crate) psf_sigma: f32,
    /// Number of Richardson-Lucy iterations, in `1..=50`.
    #[get(type(copy))]
    pub(crate) iterations: u32,
    /// Dark and bright halo damping strength in `0..=1`.
    #[get(type(copy))]
    pub(crate) deringing: f32,
    /// Apply deconvolution strictly to OKLab luminance, preserving chroma.
    #[get(type(copy))]
    pub(crate) luma_only: bool,
}

/// Controls dual-pass star and comet stacking.
#[derive(Clone, Copy, Data, Debug, Deserialize, Serialize)]
pub struct CometOptions {
    /// Comet horizontal motion per frame index in pixels.
    #[get(type(copy))]
    pub(crate) velocity_dx: f32,
    /// Comet vertical motion per frame index in pixels.
    #[get(type(copy))]
    pub(crate) velocity_dy: f32,
    /// Rejection combiner used for both star-only and comet-only passes.
    #[get(type(copy))]
    pub(crate) combine: Combine,
    /// Background star registration model.
    #[get(type(copy))]
    pub(crate) registration: Registration,
    /// Lower/upper kappa rejection factor for separating moving bodies.
    #[get(type(copy))]
    pub(crate) kappa: f32,
}

/// Controls spherical planetary derotation across timestamped frames.
#[derive(Clone, Data, Debug, Deserialize, Serialize)]
pub struct DerotationOptions {
    /// Capture timestamp in seconds for each input frame.
    pub(crate) timestamps_sec: Vec<f32>,
    /// Sidereal rotation period of the planet in seconds (nonzero).
    #[get(type(copy))]
    pub(crate) rotation_period_sec: f32,
    /// Planet spin-axis position angle in radians.
    #[get(type(copy))]
    pub(crate) axial_tilt_rad: f32,
    /// Soft limb fade width as a fraction of the disc radius, in `0..=0.5`.
    #[get(type(copy))]
    pub(crate) limb_softness: f32,
    /// Per-pixel combiner for derotated samples.
    #[get(type(copy))]
    pub(crate) combine: Combine,
}

/// Per-star photometric and optical quality measurements.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct StarMetric {
    /// Subpixel horizontal centroid in canvas coordinates.
    #[get(type(copy))]
    pub(crate) x: f32,
    /// Subpixel vertical centroid in canvas coordinates.
    #[get(type(copy))]
    pub(crate) y: f32,
    /// Integrated sky-subtracted aperture flux.
    #[get(type(copy))]
    pub(crate) flux: f32,
    /// Peak sky-subtracted intensity.
    #[get(type(copy))]
    pub(crate) peak: f32,
    /// Full Width at Half Maximum in pixels derived from second moments.
    #[get(type(copy))]
    pub(crate) fwhm: f32,
    /// Half-Flux Radius in pixels.
    #[get(type(copy))]
    pub(crate) hfr: f32,
    /// Eccentricity in `0..=1`, where zero is circular.
    #[get(type(copy))]
    pub(crate) eccentricity: f32,
    /// Peak signal-to-noise ratio above sky noise.
    #[get(type(copy))]
    pub(crate) snr: f32,
}

/// Aggregate star field diagnostics for focusing and subframe grading.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct StarFieldReport {
    /// Number of valid stars measured.
    #[get(type(copy))]
    pub(crate) count: usize,
    /// Median FWHM across measured stars in pixels.
    #[get(type(copy))]
    pub(crate) median_fwhm: f32,
    /// Median HFR across measured stars in pixels.
    #[get(type(copy))]
    pub(crate) median_hfr: f32,
    /// Median eccentricity across measured stars.
    #[get(type(copy))]
    pub(crate) median_eccentricity: f32,
    /// Global sky background luminance median.
    #[get(type(copy))]
    pub(crate) sky_background: f32,
    /// Robust sky noise standard deviation estimate.
    #[get(type(copy))]
    pub(crate) sky_noise: f32,
    /// Individual star measurements sorted by descending flux.
    pub(crate) stars: Vec<StarMetric>,
}

/// Controls multi-scale starless extraction and smooth background inpainting.
#[derive(Clone, Copy, Data, Debug, Deserialize, Serialize)]
pub struct StarlessOptions {
    /// Star detection threshold in robust sky noise sigmas, in `2.0..=12.0`.
    #[get(type(copy))]
    pub(crate) sigma: f32,
    /// Number of a-trous B3 wavelet scales analyzed for star extraction, in `2..=6`.
    #[get(type(copy))]
    pub(crate) scales: u32,
    /// Morphological mask dilation radius in pixels covering star halos, in `1..=8`.
    #[get(type(copy))]
    pub(crate) dilation: u32,
    /// Smooth harmonic diffusion iterations filling removed star footprints, in `2..=32`.
    #[get(type(copy))]
    pub(crate) inpaint_iters: u32,
}

/// Controls Generalized Hyperbolic Stretch (GHS) non-linear tone mapping.
#[derive(Clone, Copy, Data, Debug, Deserialize, Serialize)]
pub struct GhsOptions {
    /// Stretch factor `D` in `0.0..=20.0`, where `0.0` is identity.
    #[get(type(copy))]
    pub(crate) stretch_factor: f32,
    /// Local intensity parameter `b` in `-5.0..=15.0`.
    #[get(type(copy))]
    pub(crate) local_intensity: f32,
    /// Symmetry point `SP` in `0.0..=1.0`, concentrating peak stretch slope.
    #[get(type(copy))]
    pub(crate) symmetry_point: f32,
    /// Highlight protection point `HP` in `SP..=1.0`.
    #[get(type(copy))]
    pub(crate) highlight_protect: f32,
    /// Shadow protection point `LP` in `0.0..=SP`.
    #[get(type(copy))]
    pub(crate) shadow_protect: f32,
    /// Stretch luminance and preserve RGB chroma ratios when true.
    #[get(type(copy))]
    pub(crate) color_stretch: bool,
}

/// Controls automatic Screen Transfer Function (STF) background stretching.
#[derive(Clone, Copy, Data, Debug, Deserialize, Serialize)]
pub struct AutoStfOptions {
    /// Target median background brightness after stretch, in `0.01..=0.5`.
    #[get(type(copy))]
    pub(crate) target_background: f32,
    /// Shadow clip offset in MAD sigma units below median, in `-10.0..=0.0`.
    #[get(type(copy))]
    pub(crate) shadows_clip: f32,
    /// Share one stretch across RGB channels when true, or fit independently per channel.
    #[get(type(copy))]
    pub(crate) linked: bool,
}

/// Controls Photometric Color Calibration (PCC) via detected field stars.
#[derive(Clone, Copy, Data, Debug, Deserialize, Serialize)]
pub struct PccOptions {
    /// Reference white blackbody temperature in Kelvin, in `2500.0..=15000.0`.
    #[get(type(copy))]
    pub(crate) white_reference_kelvin: f32,
    /// Star detection threshold in sky noise sigmas, in `2.0..=12.0`.
    #[get(type(copy))]
    pub(crate) star_sigma: f32,
    /// Upper unsaturated pixel threshold; brighter stars are excluded, in `0.05..=1.0e6`.
    #[get(type(copy))]
    pub(crate) saturation_limit: f32,
    /// Iterative outlier rejection threshold in robust color-ratio sigmas, in `1.0..=5.0`.
    #[get(type(copy))]
    pub(crate) outlier_sigma: f32,
    /// Neutralize sky background color cast before applying photometric gains.
    #[get(type(copy))]
    pub(crate) neutralize_background: bool,
}

/// Controls hot/cold pixel, defect-map, and bad-column/row cosmetic repair.
#[derive(Clone, Data, Debug, Deserialize, Serialize)]
pub struct CosmeticOptions {
    /// Hot pixel auto-detection threshold in local MAD sigmas (`0.0` disables), in `0.0..=20.0`.
    #[get(type(copy))]
    pub(crate) hot_sigma: f32,
    /// Cold pixel auto-detection threshold in local MAD sigmas (`0.0` disables), in `0.0..=20.0`.
    #[get(type(copy))]
    pub(crate) cold_sigma: f32,
    /// Optional row-major defect mask marking defective sensor pixels.
    pub(crate) defect_map: Option<Vec<bool>>,
    /// Known defective sensor column indices repaired by horizontal interpolation.
    pub(crate) bad_columns: Vec<u32>,
    /// Known defective sensor row indices repaired by vertical interpolation.
    pub(crate) bad_rows: Vec<u32>,
}

/// Controls automatic dark-current scaling optimization and pedestal calibration.
#[derive(Clone, Copy, Data, Debug, Deserialize, Serialize)]
pub struct CalibrationOptions {
    /// Automatically solve optimal dark-current scale factor minimizing residual noise.
    #[get(type(copy))]
    pub(crate) optimize_dark: bool,
    /// Manual dark-current scale factor when `optimize_dark` is false, in `0.0..=10.0`.
    #[get(type(copy))]
    pub(crate) dark_scale: f32,
    /// Lower search bound for dark-current scale optimization, in `0.0..=10.0`.
    #[get(type(copy))]
    pub(crate) dark_scale_min: f32,
    /// Upper search bound for dark-current scale optimization, in `dark_scale_min..=10.0`.
    #[get(type(copy))]
    pub(crate) dark_scale_max: f32,
    /// Read-noise pedestal subtracted from the light frame before calibration, in `0.0..=1.0`.
    #[get(type(copy))]
    pub(crate) read_pedestal: f32,
    /// Output pedestal added after calibration to prevent negative clipping, in `0.0..=1.0`.
    #[get(type(copy))]
    pub(crate) output_pedestal: f32,
}

/// Controls 2D local scale and additive gradient normalization between frames.
#[derive(Clone, Copy, Data, Debug, Deserialize, Serialize)]
pub struct LocalNormOptions {
    /// Tile spacing scale in pixels, in `16..=512`.
    #[get(type(copy))]
    pub(crate) scale_px: u32,
    /// Sigma rejection threshold excluding stars and transients per tile, in `1.5..=6.0`.
    #[get(type(copy))]
    pub(crate) reject_sigma: f32,
    /// Fit multiplicative local transmission scale in addition to additive gradient.
    #[get(type(copy))]
    pub(crate) match_scale: bool,
    /// Lower multiplicative scale clamp, in `0.1..=1.0`.
    #[get(type(copy))]
    pub(crate) min_scale: f32,
    /// Upper multiplicative scale clamp, in `1.0..=10.0`.
    #[get(type(copy))]
    pub(crate) max_scale: f32,
}

/// Controls multi-panel astrophotography mosaic registration and blending.
#[derive(Clone, Copy, Data, Debug, Deserialize, Serialize)]
pub struct MosaicOptions {
    /// Distance feather width in pixels along panel overlap borders, in `4.0..=512.0`.
    #[get(type(copy))]
    pub(crate) feather_px: f32,
    /// Match linear sky gradients across panel overlaps before blending.
    #[get(type(copy))]
    pub(crate) match_background: bool,
    /// Minimum matched star count required to accept an overlap edge, in `3..=64`.
    #[get(type(copy))]
    pub(crate) min_star_matches: usize,
    /// Resampling kernel used when warping panels onto the mosaic canvas.
    #[get(type(copy))]
    pub(crate) resample: ResampleFilter,
}

/// Empirical elliptical Moffat Point Spread Function estimated from field stars.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct MoffatPsf {
    /// Core scale parameter `alpha` along the major axis in pixels.
    #[get(type(copy))]
    pub(crate) alpha: f32,
    /// Wing shape exponent `beta`, typically in `1.5..=6.0`.
    #[get(type(copy))]
    pub(crate) beta: f32,
    /// Full Width at Half Maximum in pixels derived from `(alpha, beta)`.
    #[get(type(copy))]
    pub(crate) fwhm: f32,
    /// Minor-to-major axis ratio in `0.2..=1.0` (`1.0` is circular).
    #[get(type(copy))]
    pub(crate) axis_ratio: f32,
    /// Major-axis orientation angle in radians.
    #[get(type(copy))]
    pub(crate) position_angle: f32,
    /// Number of unsaturated isolated field stars combined in the estimate.
    #[get(type(copy))]
    pub(crate) stars_used: usize,
    /// Odd side length of the synthesized square 2D PSF kernel.
    #[get(type(copy))]
    pub(crate) kernel_size: usize,
    /// Unit-sum row-major 2D PSF kernel of length `kernel_size * kernel_size`.
    pub(crate) kernel: Vec<f32>,
}

/// Controls regularized Richardson-Lucy PSF deconvolution with star-support deringing.
#[derive(Clone, Data, Debug, Deserialize, Serialize)]
pub struct DeconvolveRegularizedOptions {
    /// Optional pre-estimated empirical Moffat PSF; auto-estimated or Gaussian fallback when `None`.
    pub(crate) psf: Option<MoffatPsf>,
    /// Fallback Gaussian PSF standard deviation in pixels when no PSF is available, in `0.4..=6.0`.
    #[get(type(copy))]
    pub(crate) psf_sigma: f32,
    /// Number of Richardson-Lucy iterations, in `1..=50`.
    #[get(type(copy))]
    pub(crate) iterations: u32,
    /// Regularization penalty strength in `0.0..=1.0` (`0.0` disables regularization).
    #[get(type(copy))]
    pub(crate) regularization_weight: f32,
    /// Regularization family (`TotalVariation` or `Wavelet`).
    #[get(type(copy))]
    pub(crate) regularization: RlRegularization,
    /// Dark-ring halo suppression strength around bright stars in `0.0..=1.0`.
    #[get(type(copy))]
    pub(crate) deringing_dark: f32,
    /// Bright-overshoot halo damping strength in `0.0..=1.0`.
    #[get(type(copy))]
    pub(crate) deringing_bright: f32,
    /// Apply deconvolution strictly to OKLab luminance while preserving chromaticity.
    #[get(type(copy))]
    pub(crate) luma_only: bool,
}

/// Controls native Bayer CFA Drizzle supersampling without prior demosaicing.
#[derive(Clone, Copy, Data, Debug, Deserialize, Serialize)]
pub struct BayerDrizzleOptions {
    /// Output linear magnification factor, in `1..=3`.
    #[get(type(copy))]
    pub(crate) scale: u32,
    /// Linear pixel drop shrink factor in `0.1..=1.0`.
    #[get(type(copy))]
    pub(crate) drop_fraction: f32,
    /// Sensor 2x2 Bayer CFA mosaic pattern.
    #[get(type(copy))]
    pub(crate) pattern: BayerPattern,
    /// Registration model applied to demosaiced proxy frames before CFA splatting.
    #[get(type(copy))]
    pub(crate) registration: Registration,
    /// Optional per-channel sky background normalization applied before dropping.
    #[get(type(copy))]
    pub(crate) sky_norm: SkyNormalization,
}

/// Single contrast-driven local Alignment Point (AP) for planetary and lunar stacking.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct AlignmentPoint {
    /// Horizontal center coordinate in reference pixels.
    #[get(type(copy))]
    pub(crate) x: f32,
    /// Vertical center coordinate in reference pixels.
    #[get(type(copy))]
    pub(crate) y: f32,
    /// Local correlation patch half-width in pixels.
    #[get(type(copy))]
    pub(crate) radius: u32,
    /// Measured local detail contrast score.
    #[get(type(copy))]
    pub(crate) contrast: f32,
}

/// Controls AutoStakkert-style adaptive multi-scale Alignment Point placement and stacking.
#[derive(Clone, Copy, Data, Debug, Deserialize, Serialize)]
pub struct AdaptiveApOptions {
    /// Minimum alignment box width in pixels for fine high-contrast detail, in `8..=256`.
    #[get(type(copy))]
    pub(crate) min_ap_size: u32,
    /// Maximum alignment box width in pixels for smooth regions, in `min_ap_size..=256`.
    #[get(type(copy))]
    pub(crate) max_ap_size: u32,
    /// Minimum local contrast threshold required to place an AP, in `0.0..=1.0`.
    #[get(type(copy))]
    pub(crate) min_contrast: f32,
    /// Maximum number of retained Alignment Points, in `1..=1024`.
    #[get(type(copy))]
    pub(crate) max_points: usize,
    /// Maximum local patch search radius in pixels, in `1..=64`.
    #[get(type(copy))]
    pub(crate) search_radius: usize,
    /// Fraction of quality-ranked frames retained for stacking, in `0.0..=1.0`.
    #[get(type(copy))]
    pub(crate) keep: f32,
    /// Per-pixel combiner for locally aligned frames.
    #[get(type(copy))]
    pub(crate) combine: Combine,
}

/// Lucky-imaging seeing quality curve and retention recommendation telemetry.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct LuckyTelemetry {
    /// Total number of analyzed input frames.
    #[get(type(copy))]
    pub(crate) frame_count: usize,
    /// Original frame indices sorted from sharpest to softest.
    pub(crate) sorted_indices: Vec<usize>,
    /// Normalized sharpness scores in `0.0..=1.0` corresponding to `sorted_indices`.
    pub(crate) sorted_scores: Vec<f32>,
    /// Unnormalized sharpness scores in original input frame order.
    pub(crate) raw_scores: Vec<f32>,
    /// Arithmetic mean of normalized quality scores.
    #[get(type(copy))]
    pub(crate) mean_quality: f32,
    /// Median of normalized quality scores.
    #[get(type(copy))]
    pub(crate) median_quality: f32,
    /// 90th-percentile quality score (top 10% seeing tier).
    #[get(type(copy))]
    pub(crate) p90_quality: f32,
    /// Number of frames reaching at least 50% of peak sharpness.
    #[get(type(copy))]
    pub(crate) frames_above_50pct: usize,
    /// Number of frames reaching at least 75% of peak sharpness.
    #[get(type(copy))]
    pub(crate) frames_above_75pct: usize,
    /// Seeing-adaptive recommended keep fraction in `0.1..=1.0`.
    #[get(type(copy))]
    pub(crate) recommended_keep: f32,
}

/// Controls planetary and lunar Region-of-Interest (ROI) stabilization and centering.
#[derive(Clone, Copy, Data, Debug, Deserialize, Serialize)]
pub struct RoiStabilizeOptions {
    /// Registration model tracking subject drift across frames.
    #[get(type(copy))]
    pub(crate) registration: Registration,
    /// Output crop width in pixels (`0` auto-sizes from detected planetary disc plus padding).
    #[get(type(copy))]
    pub(crate) crop_width: u32,
    /// Output crop height in pixels (`0` auto-sizes from detected planetary disc plus padding).
    #[get(type(copy))]
    pub(crate) crop_height: u32,
    /// Extra border margin around an auto-sized planetary disc in pixels.
    #[get(type(copy))]
    pub(crate) padding: u32,
    /// Global correlation search radius in pixels for surface tracking, in `1..=128`.
    #[get(type(copy))]
    pub(crate) search_radius: usize,
    /// Resampling kernel used to recenter each frame.
    #[get(type(copy))]
    pub(crate) resample: ResampleFilter,
}

/// Controls timestamped starless-pass ephemeris comet stacking with zero star trails.
#[derive(Clone, Data, Debug, Deserialize, Serialize)]
pub struct CometEphemerisOptions {
    /// Capture timestamp in seconds for each input frame.
    pub(crate) timestamps_sec: Vec<f32>,
    /// Ephemeris comet horizontal drift rate in pixels per second.
    #[get(type(copy))]
    pub(crate) rate_dx_per_sec: f32,
    /// Ephemeris comet vertical drift rate in pixels per second.
    #[get(type(copy))]
    pub(crate) rate_dy_per_sec: f32,
    /// Target comet alignment epoch in seconds (`None` defaults to mid-epoch).
    #[get(type(copy))]
    pub(crate) epoch_sec: Option<f32>,
    /// Background star registration model.
    #[get(type(copy))]
    pub(crate) registration: Registration,
    /// Per-pixel combiner used for both star and starless comet stacks.
    #[get(type(copy))]
    pub(crate) combine: Combine,
    /// Kappa rejection factor in `0.5..=10.0`.
    #[get(type(copy))]
    pub(crate) kappa: f32,
    /// Starless extraction configuration removing stars prior to comet-frame shifting.
    #[get(type(copy))]
    pub(crate) starless: StarlessOptions,
    /// Blending mode recomposing sharp stationary stars over the stacked starless comet.
    #[get(type(copy))]
    pub(crate) recompose_mode: StarRecomposeMode,
}

/// Controls oblate spheroid mid-epoch planetary derotation with sub-Earth latitude geometry.
#[derive(Clone, Data, Debug, Deserialize, Serialize)]
pub struct OblateDerotationOptions {
    /// Capture timestamp in seconds for each input frame.
    pub(crate) timestamps_sec: Vec<f32>,
    /// Target derotation epoch in seconds (`None` defaults to mid-epoch).
    #[get(type(copy))]
    pub(crate) target_epoch_sec: Option<f32>,
    /// Planet sidereal rotation period in seconds (nonzero).
    #[get(type(copy))]
    pub(crate) rotation_period_sec: f32,
    /// Spin-axis position angle in radians on the image plane.
    #[get(type(copy))]
    pub(crate) axial_tilt_rad: f32,
    /// Sub-Earth planetocentric latitude `B0` in radians, in `(-pi/2, pi/2)`.
    #[get(type(copy))]
    pub(crate) sub_earth_lat_rad: f32,
    /// Polar flattening `(r_eq - r_pol) / r_eq` in `0.0..=0.3` (e.g. `0.06487` for Jupiter).
    #[get(type(copy))]
    pub(crate) flattening: f32,
    /// Soft limb fade width as a fraction of limb cosine, in `0.0..=0.5`.
    #[get(type(copy))]
    pub(crate) limb_softness: f32,
    /// Per-pixel combiner for derotated frames.
    #[get(type(copy))]
    pub(crate) combine: Combine,
}

/// Star optical sharpness statistics for one cell of a 3x3 sensor field grid.
#[derive(Clone, Copy, Data, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct TiltZoneMetric {
    /// Number of detected stars falling inside this grid zone.
    #[get(type(copy))]
    pub(crate) count: usize,
    /// Median Full Width at Half Maximum in pixels inside this zone.
    #[get(type(copy))]
    pub(crate) median_fwhm: f32,
    /// Median Half-Flux Radius in pixels inside this zone.
    #[get(type(copy))]
    pub(crate) median_hfr: f32,
    /// Median star eccentricity in `0.0..=1.0` inside this zone.
    #[get(type(copy))]
    pub(crate) median_eccentricity: f32,
}

/// 3x3 optical sensor tilt and field curvature inspection report.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct StarTiltReport {
    /// Nine row-major zone metrics from top-left (`0`) through center (`4`) to bottom-right (`8`).
    pub(crate) zones: [TiltZoneMetric; 9],
    /// Total number of stars measured across all nine zones.
    #[get(type(copy))]
    pub(crate) total_stars: usize,
    /// Median FWHM of the central zone (`zones[4]`) in pixels.
    #[get(type(copy))]
    pub(crate) center_fwhm: f32,
    /// Mean median-FWHM across the four populated corner zones in pixels.
    #[get(type(copy))]
    pub(crate) corner_mean_fwhm: f32,
    /// Corner-to-corner focus spread percentage `(max_corner - min_corner) / mean_corner * 100`.
    #[get(type(copy))]
    pub(crate) tilt_percent: f32,
    /// Radial corner-minus-center softness percentage `(corner_mean - center) / center * 100`.
    #[get(type(copy))]
    pub(crate) field_curvature_percent: f32,
    /// Signed horizontal HFR tilt gradient (right mean minus left mean) in pixels.
    #[get(type(copy))]
    pub(crate) tilt_x_hfr: f32,
    /// Signed vertical HFR tilt gradient (bottom mean minus top mean) in pixels.
    #[get(type(copy))]
    pub(crate) tilt_y_hfr: f32,
}

/// Controls narrowband false-color palette mapping and HaRGB continuum blending.
#[derive(Clone, Copy, Data, Debug, Deserialize, Serialize)]
pub struct NarrowbandOptions {
    /// Narrowband palette mapping rule.
    #[get(type(copy))]
    pub(crate) palette: NarrowbandPalette,
    /// Hydrogen-alpha channel weight or continuum injection strength, in `0.0..=5.0`.
    #[get(type(copy))]
    pub(crate) ha_weight: f32,
    /// Doubly ionized oxygen (OIII) channel gain multiplier, in `0.0..=5.0`.
    #[get(type(copy))]
    pub(crate) oiii_weight: f32,
    /// Singly ionized sulfur (SII) channel gain multiplier, in `0.0..=5.0`.
    #[get(type(copy))]
    pub(crate) sii_weight: f32,
    /// Broadband red continuum subtraction scale for `HaRgbContinuum`, in `0.0..=2.0`.
    #[get(type(copy))]
    pub(crate) continuum_scale: f32,
    /// Post-blend SCNR green suppression strength in `0.0..=1.0`.
    #[get(type(copy))]
    pub(crate) scnr_amount: f32,
    /// Blend broadband RGB star colors into detected star footprints when `rgb` is supplied.
    #[get(type(copy))]
    pub(crate) preserve_star_color: bool,
}

/// User-specified sky background sample point for [`Astro::extract_background_dbe`].
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct DbeSamplePoint {
    /// Horizontal sample center coordinate in pixels.
    #[get(type(copy))]
    pub(crate) x: f32,
    /// Vertical sample center coordinate in pixels.
    #[get(type(copy))]
    pub(crate) y: f32,
    /// Relative sample fitting weight in `0.01..=10.0`.
    #[get(type(copy))]
    pub(crate) weight: f32,
}

/// Controls Dynamic Background Extraction (DBE) sky modeling and gradient removal.
#[derive(Clone, Data, Debug, Deserialize, Serialize)]
pub struct DbeOptions {
    /// Correction operation (`Subtraction` for light pollution or `Division` for vignetting).
    #[get(type(copy))]
    pub(crate) mode: DbeMode,
    /// Automatic sample grid columns in `2..=32` when `samples` is empty.
    #[get(type(copy))]
    pub(crate) grid_cols: u32,
    /// Automatic sample grid rows in `2..=32` when `samples` is empty.
    #[get(type(copy))]
    pub(crate) grid_rows: u32,
    /// Half-width in pixels of each square background sampling box, in `2..=64`.
    #[get(type(copy))]
    pub(crate) sample_radius: u32,
    /// Sigma-rejection tolerance excluding stars and bright nebula from samples, in `0.5..=10.0`.
    #[get(type(copy))]
    pub(crate) tolerance: f32,
    /// Thin-plate spline RBF regularization smoothing factor in `0.0..=10.0`.
    #[get(type(copy))]
    pub(crate) smoothing: f32,
    /// Preserves median sky pedestal on subtraction and median flux scale on division.
    #[get(type(copy))]
    pub(crate) normalize: bool,
    /// Optional explicit sample coordinates overriding automatic grid placement when non-empty.
    pub(crate) samples: Vec<DbeSamplePoint>,
}

/// Controls non-destructive morphological star size reduction.
#[derive(Clone, Copy, Data, Debug, Deserialize, Serialize)]
pub struct StarReduceOptions {
    /// Blending strength between original and eroded star footprints, in `0.0..=1.0`.
    #[get(type(copy))]
    pub(crate) amount: f32,
    /// Circular morphological structuring element radius in pixels, in `1..=6`.
    #[get(type(copy))]
    pub(crate) radius: u32,
    /// Star detection threshold in sky noise sigmas, in `2.0..=12.0`.
    #[get(type(copy))]
    pub(crate) sigma: f32,
    /// Restricts morphological erosion strictly to detected compact star footprints.
    #[get(type(copy))]
    pub(crate) preserve_nebula: bool,
}

/// Controls saturated star-core chromatic restoration and elongation circularization.
#[derive(Clone, Copy, Data, Debug, Deserialize, Serialize)]
pub struct StarRepairOptions {
    /// Linear channel clip threshold identifying saturated cores, in `0.5..=1.0e6`.
    #[get(type(copy))]
    pub(crate) clip_threshold: f32,
    /// Chromatic halo-to-core restoration blend strength in `0.0..=1.0`.
    #[get(type(copy))]
    pub(crate) chroma_strength: f32,
    /// Anisotropic elongation circularization strength in `0.0..=1.0`.
    #[get(type(copy))]
    pub(crate) roundness_strength: f32,
    /// Minimum star eccentricity in `0.0..=0.95` above which circularization applies.
    #[get(type(copy))]
    pub(crate) max_eccentricity: f32,
    /// Star detection threshold in sky noise sigmas, in `2.0..=12.0`.
    #[get(type(copy))]
    pub(crate) sigma: f32,
}

/// FITS WCS gnomonic (`TAN`) plate solution with optional SIP polynomial distortion.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct WcsSolution {
    /// Reference Right Ascension (`CRVAL1`) in degrees.
    #[get(type(copy))]
    pub(crate) crval1: f64,
    /// Reference Declination (`CRVAL2`) in degrees, in `-90.0..=90.0`.
    #[get(type(copy))]
    pub(crate) crval2: f64,
    /// Reference pixel horizontal coordinate (`CRPIX1`).
    #[get(type(copy))]
    pub(crate) crpix1: f64,
    /// Reference pixel vertical coordinate (`CRPIX2`).
    #[get(type(copy))]
    pub(crate) crpix2: f64,
    /// Linear plate matrix element `CD1_1` in degrees per pixel.
    #[get(type(copy))]
    pub(crate) cd1_1: f64,
    /// Linear plate matrix element `CD1_2` in degrees per pixel.
    #[get(type(copy))]
    pub(crate) cd1_2: f64,
    /// Linear plate matrix element `CD2_1` in degrees per pixel.
    #[get(type(copy))]
    pub(crate) cd2_1: f64,
    /// Linear plate matrix element `CD2_2` in degrees per pixel.
    #[get(type(copy))]
    pub(crate) cd2_2: f64,
    /// Forward SIP X polynomial maximum order (`A_ORDER`), in `0..=9`.
    #[get(type(copy))]
    pub(crate) a_order: u32,
    /// Forward SIP Y polynomial maximum order (`B_ORDER`), in `0..=9`.
    #[get(type(copy))]
    pub(crate) b_order: u32,
    /// Sparse forward SIP `A_p_q` polynomial terms as `(p, q, coeff)`.
    pub(crate) a_coeffs: Vec<(u32, u32, f64)>,
    /// Sparse forward SIP `B_p_q` polynomial terms as `(p, q, coeff)`.
    pub(crate) b_coeffs: Vec<(u32, u32, f64)>,
    /// Inverse SIP X polynomial maximum order (`AP_ORDER`), in `0..=9`.
    #[get(type(copy))]
    pub(crate) ap_order: u32,
    /// Inverse SIP Y polynomial maximum order (`BP_ORDER`), in `0..=9`.
    #[get(type(copy))]
    pub(crate) bp_order: u32,
    /// Sparse inverse SIP `AP_p_q` polynomial terms as `(p, q, coeff)`.
    pub(crate) ap_coeffs: Vec<(u32, u32, f64)>,
    /// Sparse inverse SIP `BP_p_q` polynomial terms as `(p, q, coeff)`.
    pub(crate) bp_coeffs: Vec<(u32, u32, f64)>,
}

/// Controls frequency-domain FFT Wiener PSF deconvolution.
#[derive(Clone, Data, Debug, Deserialize, Serialize)]
pub struct WienerDeconvolveOptions {
    /// Optional explicit 2D point-spread function overriding automatic estimation.
    pub(crate) psf: Option<MoffatPsf>,
    /// Fallback Gaussian PSF sigma in pixels (`0.4..=12.0`) when `psf` is `None`.
    #[get(type(copy))]
    pub(crate) psf_sigma: f32,
    /// Non-negative Wiener noise-to-signal regularization ratio in `0.0..=10.0`.
    #[get(type(copy))]
    pub(crate) noise_to_signal: f32,
    /// Deconvolve luminance only (preserving OKLab chroma) when `true`, or RGB channels when `false`.
    #[get(type(copy))]
    pub(crate) luma_only: bool,
    /// Clamp negative frequency-domain ringing undershoot to zero when `true`.
    #[get(type(copy))]
    pub(crate) clamp_non_negative: bool,
}

/// Controls PixInsight-grade HDR Multiscale Transform dynamic-range core compression.
#[derive(Clone, Copy, Data, Debug, Deserialize, Serialize)]
pub struct HdrMtOptions {
    /// Number of à-trous B3 wavelet scales in `2..=8`.
    #[get(type(copy))]
    pub(crate) layers: u32,
    /// Number of iterative dynamic-range compression passes in `1..=5`.
    #[get(type(copy))]
    pub(crate) iterations: u32,
    /// Output blend strength with the input image in `0.0..=1.0` (`0.0` is exact identity).
    #[get(type(copy))]
    pub(crate) amount: f32,
    /// Compression curve strength exponent in `0.2..=4.0`.
    #[get(type(copy))]
    pub(crate) gamma: f32,
    /// Preserve exact linear RGB color ratios when `true`, or modulate OKLab lightness when `false`.
    #[get(type(copy))]
    pub(crate) preserve_hue: bool,
    /// Apply a lightness mask protecting dark sky background from noise amplification.
    #[get(type(copy))]
    pub(crate) lightness_mask: bool,
}

/// Controls astrometric FITS WCS TAN+SIP mosaic reprojection and seam blending.
#[derive(Clone, Data, Debug, Deserialize, Serialize)]
pub struct WcsMosaicOptions {
    /// Optional explicit output tangent-plane WCS; when `None`, auto-builds a North-up TAN canvas.
    pub(crate) output_wcs: Option<WcsSolution>,
    /// Explicit output width in pixels (`0` auto-computes bounding width from panel footprints).
    #[get(type(copy))]
    pub(crate) output_width: u32,
    /// Explicit output height in pixels (`0` auto-computes bounding height from panel footprints).
    #[get(type(copy))]
    pub(crate) output_height: u32,
    /// Distance-feather seam width in pixels in `4.0..=512.0`.
    #[get(type(copy))]
    pub(crate) feather_px: f32,
    /// Match additive sky background offsets across overlapping panels when `true`.
    #[get(type(copy))]
    pub(crate) match_background: bool,
    /// Subpixel interpolation kernel used when reprojecting panels.
    #[get(type(copy))]
    pub(crate) resample: ResampleFilter,
}

/// Celestial catalog object (Messier, NGC, IC or star) for WCS sky-to-pixel projection.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct SkyCatalogEntry {
    /// Catalog identifier such as `"M31"` or `"NGC 7000"`.
    pub(crate) id: String,
    /// Human-readable common name or object class label.
    pub(crate) name: String,
    /// Right Ascension (J2000) in degrees.
    #[get(type(copy))]
    pub(crate) ra_deg: f64,
    /// Declination (J2000) in degrees in `-90.0..=90.0`.
    #[get(type(copy))]
    pub(crate) dec_deg: f64,
    /// Apparent angular radius in arcminutes (`>= 0.0`).
    #[get(type(copy))]
    pub(crate) radius_arcmin: f64,
    /// Apparent visual magnitude metadata carried into projected annotations.
    #[get(type(copy))]
    pub(crate) magnitude: f32,
}

/// Projected celestial catalog annotation in image pixel coordinates.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct AnnotatedObject {
    /// Catalog identifier copied from [`SkyCatalogEntry`].
    pub(crate) id: String,
    /// Human-readable common name copied from [`SkyCatalogEntry`].
    pub(crate) name: String,
    /// Projected horizontal pixel coordinate.
    #[get(type(copy))]
    pub(crate) x: f64,
    /// Projected vertical pixel coordinate.
    #[get(type(copy))]
    pub(crate) y: f64,
    /// Projected angular radius in pixels computed from the local WCS scale.
    #[get(type(copy))]
    pub(crate) radius_px: f64,
    /// Local astrometric plate scale in arcseconds per pixel at `(x, y)`.
    #[get(type(copy))]
    pub(crate) arcsec_per_px: f64,
    /// Whether `(x, y)` lies within `[0, width) x [0, height)`.
    #[get(type(copy))]
    pub(crate) in_bounds: bool,
    /// Apparent visual magnitude copied from [`SkyCatalogEntry`].
    #[get(type(copy))]
    pub(crate) magnitude: f32,
}
