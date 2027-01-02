/// Error reported when a Free Transform scale or angle parameter is invalid.
pub(crate) const ERROR_TRANSFORM_PARAM: &str = "transform parameters must be finite and nonzero";
/// Error reported when a Liquify stroke has invalid radius, strength, or vertices.
pub(crate) const ERROR_LIQUIFY_PARAM: &str = "liquify radius, strength, and points must be valid";
/// Error reported when Canvas Size target dimensions are invalid.
pub(crate) const ERROR_CANVAS_SIZE: &str = "canvas size must be positive and within pixel limits";
/// Maximum mesh warp control grid columns or rows.
pub(crate) const MAX_MESH_GRID_DIM: u32 = 32;
/// Maximum puppet warp control pins.
pub(crate) const MAX_PUPPET_PINS: usize = 64;
/// Error reported when mesh warp grid dimensions or control points are invalid.
pub(crate) const ERROR_MESH_WARP_PARAM: &str =
    "mesh warp requires 2..=32 grid dimensions and finite control points";
/// Error reported when puppet warp pins or stiffness are invalid.
pub(crate) const ERROR_PUPPET_WARP_PARAM: &str =
    "puppet warp requires 1..=64 finite pins and stiffness in 0.5..=4.0";
/// Error reported when perspective warp quad corners are non-finite, collinear, or self-intersecting.
pub(crate) const ERROR_PERSPECTIVE_QUAD: &str =
    "perspective warp quad must be finite, non-degenerate, and convex";
