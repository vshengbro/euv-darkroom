/// Maximum blur radius allowed for drop shadows and outer glows.
pub(crate) const MAX_STYLE_BLUR: u32 = 128;
/// Maximum stroke thickness allowed for layer stroke styles.
pub(crate) const MAX_STYLE_STROKE: u32 = 64;
/// Error reported when a layer adjustment contains invalid numeric parameters.
pub(crate) const ERROR_ADJUSTMENT_INVALID: &str =
    "adjustment parameters must be finite and in range";
/// Error reported when a layer style contains invalid numeric parameters.
pub(crate) const ERROR_STYLE_INVALID: &str = "layer style parameters must be finite and in range";
