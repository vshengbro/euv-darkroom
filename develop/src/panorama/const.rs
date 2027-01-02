/// Key string for planar projective panorama projection.
pub(crate) const PROJ_PLANAR: &str = "planar";
/// Key string for cylindrical panorama projection.
pub(crate) const PROJ_CYLINDRICAL: &str = "cylindrical";
/// Key string for spherical equirectangular panorama projection.
pub(crate) const PROJ_SPHERICAL: &str = "spherical";
/// Key string for multi-band Laplacian pyramid seam blending.
pub(crate) const BLEND_MULTIBAND: &str = "multi_band";
/// Key string for distance-weighted feather seam blending.
pub(crate) const BLEND_FEATHER: &str = "feather";
/// Error reported when fewer than two valid non-empty frames are passed to panorama stitching.
pub(crate) const ERROR_PANO_FRAMES: &str =
    "panorama stitching requires at least two non-empty frames";
/// Error reported when adjacent panorama frames cannot be geometrically registered.
pub(crate) const ERROR_PANO_ALIGN: &str =
    "failed to align panorama frames due to insufficient feature overlap";
/// Error reported when estimated transforms produce a degenerate or oversized canvas.
pub(crate) const ERROR_PANO_CANVAS: &str = "estimated panorama canvas exceeds safe bounds";
/// Maximum keypoints retained per frame after spatial grid non-maximum suppression.
pub(crate) const PANO_MAX_KEYPOINTS: usize = 320;
/// Maximum RANSAC iterations for 4-point homography estimation.
pub(crate) const PANO_RANSAC_ITERS: usize = 400;
/// Minimum overlap ZNCC score required to accept a pairwise registration.
pub(crate) const PANO_MIN_ZNCC: f64 = 0.25;
/// Maximum safe output canvas dimension in pixels.
pub(crate) const PANO_MAX_DIM: usize = 16_384;
/// Maximum safe output canvas total pixel budget.
pub(crate) const PANO_MAX_PIXELS: usize = 64_000_000;
