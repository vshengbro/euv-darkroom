/// Error reported when a lasso polygon has fewer than 3 finite vertices.
pub(crate) const ERROR_LASSO_POINTS: &str = "lasso requires at least 3 finite vertices";
/// Error reported when a magic wand coordinate or tolerance is invalid.
pub(crate) const ERROR_WAND_PARAMS: &str = "magic wand coordinate and tolerance must be valid";
/// Error reported when a saved alpha channel name is invalid or missing.
pub(crate) const ERROR_CHANNEL_MISSING: &str = "saved alpha channel not found";
/// Error reported when a gradient fill has fewer than 2 valid color stops or identical endpoints.
pub(crate) const ERROR_GRADIENT_FILL: &str =
    "gradient fill requires distinct endpoints and valid stops";
/// Maximum saved alpha channels per document.
pub(crate) const MAX_SAVED_CHANNELS: usize = 32;
/// Error reported when a selection combination requires an existing selection.
pub(crate) const ERROR_SELECTION_REQUIRED: &str =
    "selection combination requires an existing selection";
/// Error reported when edge-aware selection refinement parameters are invalid.
pub(crate) const ERROR_EDGE_REFINE_PARAMS: &str =
    "edge refine radius must be in 1..=32 and eps in (0, 1]";
/// Error reported when edge color decontamination strength is outside `0..=1`.
pub(crate) const ERROR_DECONTAMINATE_AMOUNT: &str =
    "edge decontamination amount must be finite in 0..=1";
/// Error reported when Quick Select brush parameters are invalid.
pub(crate) const ERROR_QUICK_SELECT_PARAMS: &str =
    "quick select requires valid finite stroke points and radius";
/// Maximum working resolution edge used during GrabCut subject segmentation.
pub(crate) const SUBJECT_WORK_MAX_EDGE: usize = 192;
