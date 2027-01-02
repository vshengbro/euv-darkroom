use super::*;

/// Geometric projection surface used when stitching panorama frames.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PanoramaProjection {
    /// Planar projective homography mosaic.
    Planar,
    /// Cylindrical surface projection suited for horizontal panoramic pans.
    #[default]
    Cylindrical,
    /// Spherical equirectangular projection suited for multi-row or wide-FOV panoramas.
    Spherical,
}

/// Seam blending strategy used to composite warped panorama frames.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PanoramaBlendMode {
    /// Multi-band Burt-Adelson Laplacian pyramid seam blending.
    #[default]
    MultiBand,
    /// Distance-from-border linear feather blending.
    Feather,
}
