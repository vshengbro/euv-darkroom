/// Low-rank separable 1D outer-product representation of a 2D PSF kernel and its 180-degree adjoint.
pub(crate) struct SepPsf {
    /// Forward separable `(vertical_u, horizontal_v)` 1D kernel pairs.
    pub(crate) fwd: Vec<(Vec<f32>, Vec<f32>)>,
    /// Reversed adjoint separable `(vertical_u, horizontal_v)` 1D kernel pairs.
    pub(crate) adj: Vec<(Vec<f32>, Vec<f32>)>,
}

/// Precomputed forward and adjoint 2D FFT PSF spectra for multi-iteration non-separable RL.
pub(crate) struct FftRlPlan {
    /// Power-of-two FFT width.
    pub(crate) fft_w: usize,
    /// Power-of-two FFT height.
    pub(crate) fft_h: usize,
    /// Clamp-to-edge padded spatial width.
    pub(crate) padded_w: usize,
    /// Clamp-to-edge padded spatial height.
    pub(crate) padded_h: usize,
    /// Left border pad width.
    pub(crate) pad_l: usize,
    /// Top border pad height.
    pub(crate) pad_t: usize,
    /// Precomputed 2D forward PSF complex spectrum.
    pub(crate) fwd_spec: Vec<[f32; 2]>,
    /// Precomputed 2D adjoint PSF complex spectrum.
    pub(crate) adj_spec: Vec<[f32; 2]>,
}
