/// Error returned when tracking or stabilization receives an empty frame sequence.
pub(crate) const ERR_TRACK_EMPTY: &str = "tracking requires at least one frame";
/// Error returned when a tracking patch has invalid normalized dimensions.
pub(crate) const ERR_TRACK_PATCH: &str = "invalid normalized tracking patch dimensions";
/// Error returned when tracking pair frames have zero or mismatched dimensions.
pub(crate) const ERR_TRACK_DIMS: &str = "tracking frames must share identical non-zero dimensions";
/// Variance and curvature floor preventing division by zero in NCC and subpixel fitting.
pub(crate) const TRACK_EPSILON: f64 = 1.0e-8;
/// Minimum luminance standard deviation required for phase-correlation matching.
pub(crate) const FFT_MIN_STD: f64 = 1.0e-6;
/// Minimum patch dimension in pixels required for 2D FFT phase correlation.
pub(crate) const FFT_MIN_PATCH_DIM: usize = 4;
/// Maximum axis length before box-downsampling coarse FFT phase correlation windows.
pub(crate) const FFT_MAX_WINDOW_DIM: usize = 192;
/// Native-resolution centered crop edge used for subpixel FFT refinement after coarse downsampling.
pub(crate) const FFT_REFINE_WINDOW: usize = 128;
/// Minimum match confidence required for a quadrant patch to contribute to 4-DOF similarity fit.
pub(crate) const STAB_MIN_CONFIDENCE: f32 = 0.15;
/// Fractional quadrant patch edge length relative to frame dimensions for 4-DOF tracking.
pub(crate) const STAB_QUAD_SIZE_FRAC: f32 = 0.28;
/// Minimum estimated inter-frame scale ratio allowed during 4-DOF stabilization.
pub(crate) const STAB_MIN_SCALE: f32 = 0.5;
/// Maximum estimated inter-frame scale ratio allowed during 4-DOF stabilization.
pub(crate) const STAB_MAX_SCALE: f32 = 2.0;
/// Maximum absolute inter-frame rotation in degrees accepted by 4-DOF motion estimation.
pub(crate) const STAB_MAX_ROT_DEG: f32 = 45.0;
/// Number of quantization bins per RGB/luma histogram channel during scene-cut detection.
pub(crate) const SCENE_HIST_BINS: usize = 16;
/// Spatial grid resolution per axis used alongside histograms for scene-cut detection.
pub(crate) const SCENE_GRID_DIM: usize = 4;
/// Default scene-cut threshold when caller passes a non-finite value.
pub(crate) const DEFAULT_SCENE_THRESHOLD: f32 = 0.35;
