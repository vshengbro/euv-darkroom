pub(crate) const MAX_LAYERS: usize = 256;
pub(crate) const MAX_PIXELS: u64 = 67_108_864;
pub(crate) const MAX_LUMINOSITY_SAMPLES: usize = 131_072;
pub(crate) const HISTORY_LIMIT: usize = 64;
pub(crate) const PROJECT_MAGIC: &[u8; 8] = b"DRKDOC01";
pub(crate) const ERROR_TRUNCATED: &str = "truncated project";
pub(crate) const MAX_NAME_BYTES: usize = 1024;
pub(crate) const PROJECT_VERSION: u32 = 3;
pub(crate) const ERROR_LAYER_LIMIT: &str = "layer limit reached";
pub(crate) const MAX_PROJECT_BYTES: usize = 1_073_741_824;
pub(crate) const MAX_STROKE_POINTS: usize = 1_000_000;
pub(crate) const ERROR_PROJECT_SIZE: &str = "project exceeds the size limit";
pub(crate) const ERROR_OPACITY_RANGE: &str = "opacity must be in 0..=1";
pub(crate) const ERROR_RECTANGLE_OVERFLOW: &str = "rectangle overflow";
pub(crate) const IDENTITY_CURVES: [[f32; 5]; 4] = [[0.0, 0.25, 0.5, 0.75, 1.0]; 4];
pub(crate) const MASK_MISSING: &str = "no mask on this layer";
pub(crate) const MASK_INVALID: &str = "invalid layer mask";
pub(crate) const MASK_ALIGN: &str = "请先应用或移除可见图层的蒙版，再进行配准";
pub(crate) const CURVE_INVALID: &str = "curve values must lie in 0..=1";
pub(crate) const NO_OPAQUE_PIXELS: &str = "active layer has no fully covered pixels";
pub(crate) const NO_OTHER_LAYERS: &str = "no other layers to display";
pub(crate) const NO_VISIBLE_LUMINANCE: &str = "active layer has no visible finite pixels";
pub(crate) const ERROR_LUMINOSITY_RANGE: &str =
    "luminosity requires finite 0 <= low <= high <= 1 and transition in 0..=1";
pub(crate) const ERROR_SELECTION_MISSING: &str = "luminosity intersection requires a selection";
pub(crate) const ERROR_COVERAGE_DIMENSIONS: &str = "coverage dimensions do not match the document";
pub(crate) const ERROR_COVERAGE_RANGE: &str = "coverage values must be finite and in 0..=1";
pub(crate) const ERROR_COVERAGE_SELECTION_MISSING: &str =
    "coverage intersection requires a selection";
pub(crate) const ERROR_FILTER_DIMENSIONS: &str = "filter dimensions do not match the document";
pub(crate) const ERROR_REVEAL_SELECTION: &str = "reveal selection requires a selection";
pub(crate) const ERROR_GRADIENT_BOUNDS: &str =
    "gradient selection endpoints must lie inside the document";
pub(crate) const ERROR_GRADIENT_IDENTICAL: &str = "gradient selection endpoints must differ";
pub(crate) const ERROR_GRADIENT_SELECTION_MISSING: &str =
    "gradient selection combination requires a selection";
pub(crate) const ERROR_GRADIENT_EMPTY: &str = "gradient selection produced no covered pixels";
