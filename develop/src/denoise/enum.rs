use super::*;

/// Selectable noise reduction algorithms for photography and video frames.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DenoiseMethod {
    /// Patch-based Non-Local Means in perceptual OKLab space (highest texture retention).
    #[default]
    NonLocalMeans,
    /// Four-scale B3-spline à trous Wavelet BayesShrink soft thresholding.
    WaveletBayes,
    /// Linear-time He-Sun-Tang edge-preserving guided filter.
    GuidedFilter,
    /// True Gaussian spatial-and-range bilateral filter with configurable radius.
    GaussianBilateral,
}
