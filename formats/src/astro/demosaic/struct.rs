/// Parameters for single-pass L1/L2 strip-fused Bayer `u16` to oriented linear RGBA32F development.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FusedBayerParams {
    /// Full sensor width in samples.
    pub(crate) full_w: usize,
    /// Full sensor height in samples.
    pub(crate) full_h: usize,
    /// ActiveArea origin column in full sensor coordinates.
    pub(crate) active_x: usize,
    /// ActiveArea origin row in full sensor coordinates.
    pub(crate) active_y: usize,
    /// ActiveArea width in samples.
    pub(crate) active_w: usize,
    /// ActiveArea height in samples.
    pub(crate) active_h: usize,
    /// DefaultCrop origin column in full sensor coordinates.
    pub(crate) crop_x: usize,
    /// DefaultCrop origin row in full sensor coordinates.
    pub(crate) crop_y: usize,
    /// DefaultCrop width in samples.
    pub(crate) crop_w: usize,
    /// DefaultCrop height in samples.
    pub(crate) crop_h: usize,
    /// 2x2 Bayer CFA channel map (`0 = R`, `1 = G`, `2 = B`) indexed by `(y & 1) * 2 + (x & 1)`.
    pub(crate) tile: [usize; 4],
    /// Per-phase sensor black level offsets indexed by `[y & 1][x & 1]`.
    pub(crate) black_2x2: [[f32; 2]; 2],
    /// Pre-multiplied `(wb_gain / range)` scales indexed by `[y & 1][x & 1]`.
    pub(crate) scale_2x2: [[f32; 2]; 2],
    /// Upper clip limit applied to linearized white-balanced CFA samples (`1.0` or `f32::INFINITY`).
    pub(crate) clip_limit: f32,
    /// Camera-RGB to Linear-sRGB 3x3 calibration matrix.
    pub(crate) cam2rgb: [[f32; 3]; 3],
    /// Output orientation flags `(transpose, flip_horizontal, flip_vertical)`.
    pub(crate) flips: (bool, bool, bool),
    /// Enable same-color 4-neighbor Bayer hot/dead pixel impulse suppression before demosaic.
    pub(crate) hot_pixel: bool,
}
