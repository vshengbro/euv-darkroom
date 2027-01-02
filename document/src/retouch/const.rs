/// Maximum brush radius allowed for healing and retouching strokes.
pub(crate) const MAX_RETOUCH_RADIUS: f32 = 512.0;
/// Error reported when a retouch stroke radius is invalid.
pub(crate) const ERROR_RETOUCH_RADIUS: &str = "retouch radius must be finite in (0, 512]";
/// Error reported when a retouch strength, hardness, or flow parameter is outside `[0, 1]`.
pub(crate) const ERROR_RETOUCH_UNIT: &str = "retouch parameter must be finite in [0, 1]";
/// Error reported when a retouch path is empty or contains non-finite coordinates.
pub(crate) const ERROR_RETOUCH_PATH: &str = "retouch path must have valid finite points";
/// Error reported when a healing source point falls outside the document.
pub(crate) const ERROR_HEAL_BOUNDS: &str = "healing coordinate must lie inside the document";
/// Error reported when trying to paint on a pixel-locked layer.
pub(crate) const ERROR_PIXELS_LOCKED: &str = "active layer pixels are locked";
/// Maximum blur radius allowed for frequency separation.
pub(crate) const MAX_FREQ_SEP_RADIUS: u32 = 64;
/// Error reported when frequency separation radius is out of bounds.
pub(crate) const ERROR_FREQ_SEP_RADIUS: &str = "frequency separation radius must be in 1..=64";
/// Layer name assigned to the low-frequency color/tone layer.
pub(crate) const LAYER_FREQ_LOW: &str = "Low Frequency";
/// Layer name assigned to the high-frequency texture layer.
pub(crate) const LAYER_FREQ_HIGH: &str = "High Frequency";
/// Error reported when frequency separation would exceed the maximum layer limit.
pub(crate) const ERROR_FREQ_LAYER_LIMIT: &str = "layer limit exceeded";
/// Error reported when Content-Aware Fill is invoked without a valid partial selection.
pub(crate) const ERROR_CAF_SELECTION: &str =
    "content-aware fill requires a non-empty selection with surrounding source pixels";
/// Maximum SOR iterations per pyramid level for harmonic Poisson seamless cloning.
pub(crate) const POISSON_MAX_ITERS: usize = 96;
/// Convergence tolerance for Red-Black SOR harmonic Poisson solver.
pub(crate) const POISSON_TOLERANCE: f32 = 1.0e-5;
/// Threshold above which a selection weight is treated as part of the Content-Aware Fill hole.
pub(crate) const CAF_HOLE_THRESHOLD: f32 = 0.05;
/// Minimum dab center spacing fraction for Clone Stamp and Healing Brush strokes.
pub(crate) const MIN_STAMP_SPACING: f32 = 0.05;
/// Maximum dab center spacing fraction for Clone Stamp and Healing Brush strokes.
pub(crate) const MAX_STAMP_SPACING: f32 = 2.0;
/// Group name wrapping generated frequency-separation layers.
pub(crate) const LAYER_FREQ_GROUP: &str = "Frequency Separation";
/// Deterministic initial seed for PatchMatch randomized search.
pub(crate) const PATCHMATCH_SEED: u64 = 0x517c_c1b7_2722_0a95;
/// Error reported when Match Color parameters are outside valid finite ranges.
pub(crate) const ERROR_MATCH_COLOR_PARAM: &str =
    "match color requires luminance/color_intensity in 0..=2 and fade in 0..=1";
