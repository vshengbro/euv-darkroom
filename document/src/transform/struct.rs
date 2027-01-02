use super::*;

/// Single brush stroke specification inside a commercial Liquify displacement session.
#[derive(Clone, Data, Debug, Deserialize, New, PartialEq, Serialize)]
pub struct LiquifyStroke {
    /// Ordered polyline stroke coordinates `(x, y)` in pixel space.
    pub(crate) points: Vec<(f32, f32)>,
    /// Active Liquify displacement tool mode.
    #[get(type(copy))]
    pub(crate) mode: LiquifyMode,
    /// Brush outer radius in pixels (`(0, 512]`).
    #[get(type(copy))]
    pub(crate) radius: f32,
    /// Radial falloff concentration in `0..=1` (`0` soft bell, `1` dense plateau).
    #[get(type(copy))]
    pub(crate) density: f32,
    /// Displacement intensity in `0..=1` (`0` produces exact identity).
    #[get(type(copy))]
    pub(crate) pressure: f32,
}

/// Shared immutable context for tiled parallel Liquify backward warping.
#[derive(Clone, Copy)]
pub(crate) struct LiquifyWarpCtx<'a> {
    /// Source full-canvas RGBA pixel slice.
    pub(crate) src_px: &'a [[f32; 4]],
    /// Full canvas dimensions `(width, height)`.
    pub(crate) dims: (usize, usize),
    /// Dirty horizontal span `(min_x, bw)`.
    pub(crate) span: (usize, usize),
    /// Optional full-canvas selection coverage.
    pub(crate) sel_ref: Option<&'a [f32]>,
    /// Reconstruction interpolation filter.
    pub(crate) filter: ResampleFilter,
    /// Layer transparency lock flag.
    pub(crate) lock_alpha: bool,
}
