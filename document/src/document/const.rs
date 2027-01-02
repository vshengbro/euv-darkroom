use super::*;

pub(crate) const MAX_LAYERS: usize = 256;
pub(crate) const MAX_PIXELS: u64 = 67_108_864;
/// Fixed measurement partitions preserve summation order across worker counts.
pub(super) const METER_BLOCK: usize = 16_384;
pub(crate) const MAX_LUMINOSITY_SAMPLES: usize = 131_072;
pub(crate) const HISTORY_LIMIT: usize = 64;
pub(crate) const PROJECT_MAGIC: &[u8; 8] = b"DRKDOC01";
pub(crate) const ERROR_TRUNCATED: &str = "truncated project";
pub(crate) const MAX_NAME_BYTES: usize = 1024;
pub(crate) const COPY_SUFFIX: &str = " copy";
pub(crate) const PROJECT_VERSION: u32 = 3;
pub(crate) const PROJECT_VERSION_V4: u32 = 4;
pub(crate) const MAX_FEATHER_RADIUS: f32 = 512.0;
pub(crate) const HISTORY_INITIAL: &str = "Initial";
pub(crate) const LAYER_DEFAULT_NAME: &str = "Layer 1";
pub(crate) const LAYER_FLATTENED_NAME: &str = "Flattened";
pub(crate) const ERROR_FEATHER_RADIUS: &str = "feather radius must be finite in 0..=512";
pub(crate) const ERROR_MASK_DENSITY: &str = "mask density must be finite in 0..=1";
pub(crate) const ERROR_BLEND_IF: &str = "blend-if stops must be finite and ordered in 0..=1";
pub(crate) const ERROR_FILL_OPACITY: &str = "fill opacity must be in 0..=1";
pub(crate) const ERROR_GROUP_MISSING: &str = "layer group not found";
pub(crate) const ERROR_GROUP_CYCLE: &str = "layer group hierarchy cannot contain cycles";
pub(crate) const ERROR_GROUP_LAYER_BOUNDS: &str = "group layer index out of bounds";
pub(crate) const COMPOSITOR_STRIP_LEN: usize = 256;
pub(crate) const COMPOSITOR_MIN_ROWS: usize = 4;
pub(crate) const HISTORY_ALIGN: &str = "Align Layers";
pub(crate) const HISTORY_REPLACE: &str = "Replace Pixels";
pub(crate) const HISTORY_FILTER: &str = "Filter Layer";
pub(crate) const HISTORY_DUPLICATE: &str = "Duplicate Layer";
pub(crate) const HISTORY_DELETE: &str = "Delete Layer";
pub(crate) const HISTORY_UP: &str = "Move Layer Up";
pub(crate) const HISTORY_DOWN: &str = "Move Layer Down";
pub(crate) const HISTORY_TOGGLE: &str = "Toggle Visibility";
pub(crate) const HISTORY_CLIPPING: &str = "Toggle Clipping";
pub(crate) const HISTORY_SOLO: &str = "Solo Layer";
pub(crate) const HISTORY_OTHERS: &str = "Show Other Layers";
pub(crate) const HISTORY_FLATTEN: &str = "Flatten Image";
pub(crate) const HISTORY_MERGE_DOWN: &str = "Merge Down";
pub(crate) const HISTORY_ROTATE: &str = "Rotate 90";
pub(crate) const HISTORY_FLIP_X: &str = "Flip Horizontal";
pub(crate) const HISTORY_FLIP_Y: &str = "Flip Vertical";
pub(crate) const HISTORY_TRIM: &str = "Trim Opaque";
pub(crate) const HISTORY_RECT: &str = "Rectangle Selection";
pub(crate) const HISTORY_ELLIPSE: &str = "Ellipse Selection";
pub(crate) const HISTORY_GRADIENT_SEL: &str = "Gradient Selection";
pub(crate) const HISTORY_COLOR_RANGE: &str = "Color Range";
pub(crate) const HISTORY_DESELECT: &str = "Deselect";
pub(crate) const HISTORY_INVERT_SEL: &str = "Invert Selection";
pub(crate) const HISTORY_COVERAGE: &str = "Coverage Selection";
pub(crate) const HISTORY_LUMINOSITY: &str = "Luminosity Selection";
pub(crate) const HISTORY_REVEAL_SEL: &str = "Selection to Mask";
pub(crate) const HISTORY_LOAD_MASK: &str = "Load Mask";
pub(crate) const HISTORY_LAYER_SEL: &str = "Layer Selection";
pub(crate) const HISTORY_ALPHA_MASK: &str = "Alpha Mask";
pub(crate) const HISTORY_LAYER_MASK: &str = "Layer Mask";
pub(crate) const HISTORY_CURVES: &str = "Tone Curves";
pub(crate) const HISTORY_STROKE: &str = "Brush Stroke";
pub(crate) const HISTORY_STAMP: &str = "Clone Stamp";
pub(crate) const HISTORY_FILL: &str = "Fill";
pub(crate) const HISTORY_WAND: &str = "Magic Wand";
pub(crate) const HISTORY_GRADIENT: &str = "Gradient Fill";
pub(crate) const HISTORY_ADJUST: &str = "Edit Adjustment";
pub(crate) const HISTORY_STYLE: &str = "Layer Style";
pub(crate) const HISTORY_LOCK_ALPHA: &str = "Toggle Lock Alpha";
pub(crate) const HISTORY_LOCK_PIXELS: &str = "Toggle Lock Pixels";
pub(crate) const HISTORY_BLEND_IF: &str = "Blend-If";
pub(crate) const HISTORY_GROUP: &str = "Layer Group";
pub(crate) const HISTORY_UNGROUP: &str = "Ungroup Layers";
pub(crate) const HISTORY_GROUP_PROPS: &str = "Edit Group Properties";
pub(crate) const HISTORY_GROUP_EXPAND: &str = "Toggle Group Expanded";
pub(crate) const HISTORY_GROUP_MASK: &str = "Group Mask";
pub(crate) const HISTORY_MASK_DENSITY: &str = "Mask Density";
pub(crate) const HISTORY_MASK_FEATHER: &str = "Mask Feather";
pub(crate) const HISTORY_MASK_LINKED: &str = "Toggle Mask Link";
pub(crate) const HISTORY_SPOT_HEAL: &str = "Spot Heal";
pub(crate) const HISTORY_HEAL: &str = "Healing Brush";
pub(crate) const HISTORY_CONTENT_AWARE_FILL: &str = "Content-Aware Fill";
pub(crate) const HISTORY_RETOUCH: &str = "Retouch Stroke";
pub(crate) const HISTORY_TRANSFORM: &str = "Free Transform";
pub(crate) const HISTORY_PERSPECTIVE: &str = "Perspective Transform";
pub(crate) const HISTORY_PERSPECTIVE_WARP: &str = "Perspective Warp";
pub(crate) const HISTORY_MATCH_COLOR: &str = "Match Color";
pub(crate) const HISTORY_LIQUIFY: &str = "Liquify";
pub(crate) const HISTORY_LASSO: &str = "Lasso Selection";
pub(crate) const HISTORY_VECTOR_MASK: &str = "Vector Mask";
pub(crate) const HISTORY_STROKE_PATH: &str = "Stroke Path";
pub(crate) const HISTORY_PATH_SEL: &str = "Path to Selection";
pub(crate) const HISTORY_TEXT_UPDATE: &str = "Update Text Layer";
pub(crate) const HISTORY_TEXT_RASTERIZE: &str = "Rasterize Text Layer";
pub(crate) const HISTORY_SMART_CONVERT: &str = "Convert to Smart Object";
pub(crate) const HISTORY_SMART_FILTER_ADD: &str = "Add Smart Filter";
pub(crate) const HISTORY_SMART_FILTER_UPDATE: &str = "Update Smart Filter";
pub(crate) const HISTORY_SMART_FILTER_REMOVE: &str = "Remove Smart Filter";
pub(crate) const HISTORY_SMART_RASTERIZE: &str = "Rasterize Smart Object";
pub(crate) const HISTORY_BRUSH_PRESET: &str = "Preset Brush Stroke";
pub(crate) const HISTORY_FLOOD_FILL: &str = "Flood Fill";
pub(crate) const HISTORY_MIXER_BRUSH: &str = "Mixer Brush";
pub(crate) const HISTORY_PATTERN_STAMP: &str = "Pattern Stamp";
pub(crate) const HISTORY_DECONTAMINATE: &str = "Edge Decontaminate";
pub(crate) const HISTORY_QUICK_SELECT: &str = "Quick Select";
pub(crate) const HISTORY_SELECT_SUBJECT: &str = "Select Subject";
pub(crate) const HISTORY_MESH_WARP: &str = "Mesh Warp";
pub(crate) const HISTORY_PUPPET_WARP: &str = "Puppet Warp";
pub(crate) const HISTORY_GUIDE: &str = "Edit Guides";
pub(crate) const HISTORY_GRID: &str = "Grid Config";
pub(crate) const HISTORY_ARTBOARD: &str = "Edit Artboards";
pub(crate) const HISTORY_SLICE: &str = "Edit Slices";
pub(crate) const MAX_GUIDES: usize = 512;
pub(crate) const MAX_ARTBOARDS: usize = 128;
pub(crate) const MAX_SLICES: usize = 512;
pub(crate) const ERROR_GUIDE_INVALID: &str = "invalid guide configuration";
pub(crate) const ERROR_GUIDE_INDEX: &str = "guide index out of range";
pub(crate) const ERROR_GRID_INVALID: &str = "invalid grid configuration";
pub(crate) const ERROR_ARTBOARD_INVALID: &str = "invalid artboard configuration";
pub(crate) const ERROR_ARTBOARD_MISSING: &str = "artboard not found";
pub(crate) const ERROR_SLICE_INVALID: &str = "invalid slice configuration";
pub(crate) const ERROR_SLICE_MISSING: &str = "slice not found";
pub(crate) const ALL_BLENDS: [Blend; 27] = [
    Blend::Normal,
    Blend::Dissolve,
    Blend::Darken,
    Blend::Multiply,
    Blend::ColorBurn,
    Blend::LinearBurn,
    Blend::DarkerColor,
    Blend::Lighten,
    Blend::Screen,
    Blend::ColorDodge,
    Blend::LinearDodge,
    Blend::LighterColor,
    Blend::Overlay,
    Blend::SoftLight,
    Blend::HardLight,
    Blend::VividLight,
    Blend::LinearLight,
    Blend::PinLight,
    Blend::HardMix,
    Blend::Difference,
    Blend::Exclusion,
    Blend::Subtract,
    Blend::Divide,
    Blend::Hue,
    Blend::Saturation,
    Blend::Color,
    Blend::Luminosity,
];
pub(crate) const ALL_GROUP_BLENDS: [Blend; 28] = [
    Blend::PassThrough,
    Blend::Normal,
    Blend::Dissolve,
    Blend::Darken,
    Blend::Multiply,
    Blend::ColorBurn,
    Blend::LinearBurn,
    Blend::DarkerColor,
    Blend::Lighten,
    Blend::Screen,
    Blend::ColorDodge,
    Blend::LinearDodge,
    Blend::LighterColor,
    Blend::Overlay,
    Blend::SoftLight,
    Blend::HardLight,
    Blend::VividLight,
    Blend::LinearLight,
    Blend::PinLight,
    Blend::HardMix,
    Blend::Difference,
    Blend::Exclusion,
    Blend::Subtract,
    Blend::Divide,
    Blend::Hue,
    Blend::Saturation,
    Blend::Color,
    Blend::Luminosity,
];
pub(crate) const ERROR_LAYER_LIMIT: &str = "layer limit reached";
pub(crate) const MAX_PROJECT_BYTES: usize = 1_073_741_824;
pub(crate) const MAX_STROKE_POINTS: usize = 1_000_000;
pub(crate) const ERROR_PROJECT_SIZE: &str = "project exceeds the size limit";
pub(crate) const ERROR_OPACITY_RANGE: &str = "opacity must be in 0..=1";
pub(crate) const ERROR_RECTANGLE_OVERFLOW: &str = "rectangle overflow";
pub(crate) const IDENTITY_CURVES: [[f32; 5]; 4] = [[0.0, 0.25, 0.5, 0.75, 1.0]; 4];
pub(super) const LAYER_PRIOR: &str = "layer combination requires a selection";
pub(super) const LAYER_EMPTY: &str = "layer combination produced no covered pixels";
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
pub(super) const COLOR_PARAMS: &str = "color tolerance and falloff must be in 0..=1";
pub(super) const COLOR_SAMPLE: &str = "sample a visible pixel inside the image";
pub(super) const COLOR_PREVIOUS: &str = "color combination requires a selection";
pub(super) const COLOR_EMPTY: &str = "color selection produced no covered pixels";
pub(crate) const ERROR_GRADIENT_BOUNDS: &str =
    "gradient selection endpoints must lie inside the document";
pub(crate) const ERROR_GRADIENT_IDENTICAL: &str = "gradient selection endpoints must differ";
pub(crate) const ERROR_GRADIENT_SELECTION_MISSING: &str =
    "gradient selection combination requires a selection";
/// Error reported when a requested layer index exceeds the document layer stack.
pub(crate) const ERROR_LAYER_INDEX: &str = "layer index out of bounds";
/// Error reported when an image has zero width or height.
pub(crate) const ERROR_IMAGE_ZERO_DIMS: &str = "image dimensions must be nonzero";
/// Error reported when an image exceeds the maximum supported pixel count.
pub(crate) const ERROR_IMAGE_LIMIT: &str = "image exceeds the pixel limit";
/// Error reported when an image contains NaN or infinite channel values.
pub(crate) const ERROR_IMAGE_NONFINITE: &str = "image contains non-finite samples";
/// Error reported when an image contains alpha samples outside `0..=1`.
pub(crate) const ERROR_IMAGE_ALPHA: &str = "image alpha must be in 0..=1";
pub(crate) const ERROR_GRADIENT_EMPTY: &str = "gradient selection produced no covered pixels";
