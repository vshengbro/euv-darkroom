use super::*;

/// Slider label, CLI key, limits, adjustment setter and optional high-ISO value.
pub(crate) type Track = (
    &'static str,
    &'static str,
    (f32, f32),
    fn(&mut Adjustments, f32) -> &mut Adjustments,
    Option<f32>,
);
