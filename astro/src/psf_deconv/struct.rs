/// Low-rank separable 1D outer-product representation of a 2D PSF kernel and its 180-degree adjoint.
pub(crate) struct SepPsf {
    /// Forward separable `(vertical_u, horizontal_v)` 1D kernel pairs.
    pub(crate) fwd: Vec<(Vec<f32>, Vec<f32>)>,
    /// Reversed adjoint separable `(vertical_u, horizontal_v)` 1D kernel pairs.
    pub(crate) adj: Vec<(Vec<f32>, Vec<f32>)>,
}
