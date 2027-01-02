use super::*;

/// Configuration for multi-dab aligned or non-aligned Clone Stamp and Healing Brush strokes.
#[derive(Clone, Copy, Data, Debug, Deserialize, New, PartialEq, Serialize)]
pub struct StampStrokeConfig {
    /// Source sample anchor `(x, y)` in pixel coordinates.
    #[get(type(copy))]
    pub(crate) source: (f32, f32),
    /// Outer brush radius in pixels (`(0, 512]`).
    #[get(type(copy))]
    pub(crate) radius: f32,
    /// Brush edge hardness in `0..=1` (`0` soft, `1` hard).
    #[get(type(copy))]
    pub(crate) hardness: f32,
    /// Stroke blend opacity in `(0, 1]`.
    #[get(type(copy))]
    pub(crate) opacity: f32,
    /// Dab center spacing as a fraction of brush diameter (`0.05..=2.0`).
    #[get(type(copy))]
    pub(crate) spacing: f32,
    /// Keeps one continuous offset across multiple strokes when `true`, or resets to `source` per stroke when `false`.
    #[get(type(copy))]
    pub(crate) aligned: bool,
    /// Samples the full visible document composite when `true`, or only the active layer when `false`.
    #[get(type(copy))]
    pub(crate) sample_all: bool,
}

/// Working pyramid level grid for PatchMatch Content-Aware Fill synthesis.
pub(crate) struct PatchGrid {
    /// Grid width in pixels.
    pub(crate) w: usize,
    /// Grid height in pixels.
    pub(crate) h: usize,
    /// Half-radius of the square comparison patch (`(2 * pr + 1)^2`).
    pub(crate) pr: usize,
    /// Row-major linear RGB pixels (known outside hole, synthesized inside hole).
    pub(crate) rgb: Vec<[f32; 3]>,
    /// Row-major hole membership flags.
    pub(crate) hole: Vec<bool>,
    /// Row-major indicator of valid source patch centers outside the hole.
    pub(crate) valid_src: Vec<bool>,
    /// Flat list of valid source coordinates `(sx, sy)` for O(1) random initialization.
    pub(crate) src_list: Vec<(usize, usize)>,
}

/// Nearest-neighbor field mapping target pixels to valid source patch centers and costs.
pub(crate) struct PatchNnf {
    /// Target source X coordinate per pixel.
    pub(crate) sx: Vec<usize>,
    /// Target source Y coordinate per pixel.
    pub(crate) sy: Vec<usize>,
    /// Squared patch distance at the current match.
    pub(crate) dist: Vec<f32>,
}
