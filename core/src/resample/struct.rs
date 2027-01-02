/// Stateless namespace for premultiplied-alpha resampling, resizing, and geometric warping.
pub struct Resampler;

/// Contiguous slice descriptor into a flattened 1D resampling weight table.
pub(crate) struct AxisTap {
    /// First source coordinate sampled by this destination coordinate.
    pub(crate) start: usize,
    /// Starting index inside the flat weight array.
    pub(crate) offset: usize,
    /// Number of consecutive source taps.
    pub(crate) len: usize,
}

/// Flattened cache-contiguous 1D resampling weight table for one image axis.
pub(crate) struct AxisTapTable {
    /// Per-destination tap descriptors.
    pub(crate) taps: Vec<AxisTap>,
    /// Flat contiguous array of normalized filter weights.
    pub(crate) weights: Vec<f32>,
}

/// Precomputed 4-tap 1D mesh interpolation descriptor covering both bilinear and reflected Catmull-Rom.
#[derive(Clone, Copy)]
pub(crate) struct MeshTap1D {
    /// Grid vertex indices sampled along one mesh axis.
    pub(crate) idx: [usize; 4],
    /// Normalized weights summing to `1.0`.
    pub(crate) w: [f32; 4],
}
