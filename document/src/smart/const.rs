pub(crate) const SMART_IDENTITY_MATRIX: [[f64; 3]; 3] =
    [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
pub(crate) const MAX_SMART_FILTERS: usize = 64;
pub(crate) const MAX_SMART_BLUR_RADIUS: f32 = 256.0;
pub(crate) const MAX_SMART_MOTION_DIST: f32 = 256.0;
pub(crate) const MAX_SMART_MEDIAN_RADIUS: u32 = 16;
pub(crate) const MAX_SMART_EMBOSS_HEIGHT: u32 = 32;
pub(crate) const MAX_SMART_USM_AMOUNT: f32 = 5.0;
pub(crate) const MAX_SMART_NOISE_AMOUNT: f32 = 2.0;
pub(crate) const MAX_SMART_RADIAL_AMOUNT: f32 = 100.0;
pub(crate) const ERROR_SMART_FILTER_INVALID: &str = "invalid smart filter parameters";
pub(crate) const ERROR_SMART_FILTER_INDEX: &str = "smart filter index out of range";
pub(crate) const ERROR_SMART_FILTER_LIMIT: &str = "smart filter stack limit exceeded";
pub(crate) const ERROR_NOT_SMART_OBJECT: &str = "active layer is not a smart object";
pub(crate) const ERROR_ALREADY_SMART_OBJECT: &str = "active layer is already a smart object";
pub(crate) const ERROR_SMART_TRANSFORM_INVALID: &str = "invalid smart object transform";
