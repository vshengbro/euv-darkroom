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
pub(crate) const LAYER_FREQ_LOW: &str = "Freq Low";
/// Layer name assigned to the high-frequency texture layer.
pub(crate) const LAYER_FREQ_HIGH: &str = "Freq High";
/// Error reported when frequency separation would exceed the maximum layer limit.
pub(crate) const ERROR_FREQ_LAYER_LIMIT: &str = "layer limit exceeded";
