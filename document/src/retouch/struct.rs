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
