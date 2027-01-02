use super::*;

/// Frame-level decision, independent of per-pixel rejection by the combiner.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum FrameDecision {
    /// Entered the final pixel combination.
    Used,
    /// Eligible, but outside the retained fraction after automatic quality ranking.
    BelowCut,
    /// Eligible, but manually unchecked before stacking.
    Excluded,
    /// Insufficient luminance variation for the requested registration.
    Blank,
}

/// Registration model used to place frames in the reference coordinate system.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum Registration {
    /// Centroid and limb fitting of a compact planetary disc.
    Planet,
    /// Star detection, invariant pair matching, rotation and translation.
    Stars,
    /// Multi-point texture correlation and blended local displacement.
    Surface,
    /// Identity registration; input order and pixels are preserved.
    #[default]
    None,
}

/// Per-pixel combination after quality selection and robust rejection.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum Combine {
    /// Arithmetic mean of retained samples.
    #[default]
    Mean,
    /// Mean after shared RGB median absolute-deviation sigma clipping.
    Sigma,
    /// Component-wise median after per-channel MAD sigma clipping.
    Median,
    /// Brightest retained value per channel after MAD sigma clipping.
    Maximum,
    /// Per-channel lightening without rejection, retaining short-lived star trails.
    Trail,
    /// Iterative Winsorized sigma clipping followed by coverage-weighted mean.
    Winsorized,
    /// Iterative asymmetric kappa-sigma clipping with configurable low and high bounds.
    KappaSigma,
    /// Per-frame linear-fit regression against the reference before residual clipping.
    LinearFit,
    /// Quality-weighted mean with robust outlier rejection.
    WeightedMean,
}

/// Sky background normalization applied to frames before pixel rejection.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum SkyNormalization {
    /// Keep original frame sky levels without normalization.
    #[default]
    None,
    /// Shift each frame's sky median additively to match the reference frame.
    Additive,
    /// Scale each frame multiplicatively so its sky median matches the reference frame.
    Multiplicative,
}

/// Calibration master frame category for [`Astro::build_master`].
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum MasterKind {
    /// Zero-exposure read-noise bias master.
    Bias,
    /// Thermal dark-current master.
    #[default]
    Dark,
    /// Multiplicatively normalized flat-field master scaled to unit channel median.
    Flat,
}

/// HDR-safe blending rule used by [`Astro::recompose_stars`].
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum StarRecomposeMode {
    /// SDR screen blend `1 - (1 - a) * (1 - b)` with linear highlight extension above `1.0`.
    #[default]
    Screen,
    /// Direct physical linear flux addition `starless + strength * stars`.
    LinearAdd,
    /// Background-compensated HDR-safe unscreen blend `a + s / (1 + a)`.
    Unscreen,
}

/// Target color channel suppressed by [`Astro::scnr`].
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum ScnrChannel {
    /// Red channel.
    Red,
    /// Green channel, standard for astrophotography green-cast removal.
    #[default]
    Green,
    /// Blue channel.
    Blue,
}

/// Neutral protection method used by [`Astro::scnr`].
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum ScnrMethod {
    /// Caps the target channel at the mean of the other two channels.
    #[default]
    AverageNeutral,
    /// Caps the target channel at the maximum of the other two channels.
    MaximumNeutral,
    /// Caps the target channel at the minimum of the other two channels.
    MinimumNeutral,
}

/// Regularization penalty used by [`Astro::deconvolve_rl_regularized`].
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum RlRegularization {
    /// Dey et al. Total Variation divergence regularization preserving sharp edges.
    #[default]
    TotalVariation,
    /// Multi-scale B3 wavelet soft-thresholding on deconvolution residuals.
    Wavelet,
}

/// Bayer Color Filter Array (CFA) 2x2 photosite mosaic layout.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum BayerPattern {
    /// Red at `(0, 0)`, Green at `(1, 0)` and `(0, 1)`, Blue at `(1, 1)`.
    #[default]
    Rggb,
    /// Blue at `(0, 0)`, Green at `(1, 0)` and `(0, 1)`, Red at `(1, 1)`.
    Bggr,
    /// Green at `(0, 0)` and `(1, 1)`, Red at `(1, 0)`, Blue at `(0, 1)`.
    Grbg,
    /// Green at `(0, 0)` and `(1, 1)`, Blue at `(1, 0)`, Red at `(0, 1)`.
    Gbrg,
}

/// Narrowband color mapping palette used by [`Astro::blend_narrowband`].
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum NarrowbandPalette {
    /// Classic Hubble palette mapping SII to Red, Ha to Green and OIII to Blue.
    #[default]
    ShoHubble,
    /// Bi-color emission palette mapping Ha to Red and OIII to Green and Blue.
    HooBicolor,
    /// Dynamic nonlinear Foraxx palette weighting SII, Ha and OIII by local ionized strength.
    Foraxx,
    /// Continuum-subtracted Ha emission injected into broadband RGB Red.
    HaRgbContinuum,
}

/// Background correction mode used by [`Astro::extract_background_dbe`].
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum DbeMode {
    /// Subtracts additive light-pollution sky gradients from the linear image.
    #[default]
    Subtraction,
    /// Divides multiplicative optical vignetting illumination gradients out of the linear image.
    Division,
}
