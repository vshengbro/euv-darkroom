use super::*;

/// Orthonormal 3D tangent-plane frame `(center, east, north)` for fast trig-free TAN reprojection.
#[derive(Clone, Copy)]
pub(crate) struct TangentBasis {
    pub(crate) center: [f64; 3],
    pub(crate) east: [f64; 3],
    pub(crate) north: [f64; 3],
}

/// Precomputed output-to-panel tangent projection and bounding box for one mosaic panel.
pub(crate) struct PanelProj<'a> {
    pub(crate) pixels: &'a [[f32; 4]],
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) wcs: &'a WcsSolution,
    pub(crate) inv_det: f64,
    pub(crate) basis: TangentBasis,
    pub(crate) has_fwd_sip: bool,
    pub(crate) has_inv_sip: bool,
    pub(crate) min_x: usize,
    pub(crate) max_x: usize,
    pub(crate) min_y: usize,
    pub(crate) max_y: usize,
    pub(crate) bg_offset: [f64; 3],
}
