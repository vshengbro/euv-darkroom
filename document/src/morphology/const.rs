pub(crate) const MAX_SELECTION_RADIUS: u32 = 32;
pub(crate) const MORPHOLOGY_MIN_TASK_PIXELS: usize = 16_384;
pub(crate) const ERROR_SELECTION_RADIUS: &str = "circular selection radius must be in 1..=32";
pub(crate) const ERROR_SELECTION_OPERATION_MISSING: &str =
    "circular selection edit requires a selection";
pub(crate) const ERROR_SELECTION_EMPTY_RESULT: &str =
    "circular selection edit produced an empty selection";
