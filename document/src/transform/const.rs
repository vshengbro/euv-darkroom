/// Error reported when a Free Transform scale or angle parameter is invalid.
pub(crate) const ERROR_TRANSFORM_PARAM: &str = "transform parameters must be finite and nonzero";
/// Error reported when a Liquify stroke has invalid radius, strength, or vertices.
pub(crate) const ERROR_LIQUIFY_PARAM: &str = "liquify radius, strength, and points must be valid";
/// Error reported when Canvas Size target dimensions are invalid.
pub(crate) const ERROR_CANVAS_SIZE: &str = "canvas size must be positive and within pixel limits";
