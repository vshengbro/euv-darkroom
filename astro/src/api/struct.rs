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
