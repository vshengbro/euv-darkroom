pub(crate) const DEFAULT_UI_FIT_MODE: &str = "fit";
pub(crate) const DEFAULT_UI_PANEL: &str = "develop";
pub(crate) const DEFAULT_UI_TOOL: &str = "select";
pub(crate) const DEFAULT_UI_COMPARISON_MODE: &str = "off";
pub(crate) const DEFAULT_UI_THEME: &str = "dark";
pub(crate) const MAX_UI_BRIDGE_EVENTS: usize = 256;
pub(crate) const UI_EVENT_VIEW_CHANGED: &str = "view_changed";
pub(crate) const UI_EVENT_PANEL_FOCUSED: &str = "panel_focused";
pub(crate) const UI_EVENT_TOOL_SELECTED: &str = "tool_selected";
pub(crate) const UI_EVENT_COMPARISON_CHANGED: &str = "comparison_changed";
pub(crate) const UI_EVENT_STATE_SYNCED: &str = "state_synced";
pub(crate) const VALID_UI_FIT_MODES: &[&str] = &["fit", "fill", "actual_pixels", "custom"];
pub(crate) const VALID_UI_PANELS: &[&str] = &[
    "develop",
    "layers",
    "scopes",
    "astro",
    "video",
    "export",
    "info",
    "agent",
    "timeline",
    "navigator",
];
pub(crate) const VALID_UI_TOOLS: &[&str] = &[
    "select",
    "move",
    "crop",
    "brush",
    "eraser",
    "healing",
    "clone",
    "lasso",
    "magic_wand",
    "eyedropper",
    "zoom",
    "hand",
    "text",
    "shape",
];
pub(crate) const VALID_UI_COMPARISON_MODES: &[&str] =
    &["off", "split_wipe", "side_by_side", "toggle_before"];
pub(crate) const ERR_UI_INVALID_ZOOM: &str = "UI zoom must be finite within 0.05..=64.0";
pub(crate) const ERR_UI_INVALID_FIT_MODE: &str = "unsupported UI fit_mode value";
pub(crate) const ERR_UI_INVALID_PANEL: &str = "unsupported UI panel name";
pub(crate) const ERR_UI_INVALID_TOOL: &str = "unsupported UI tool name";
pub(crate) const ERR_UI_INVALID_COMPARISON: &str = "unsupported UI comparison mode";
pub(crate) const ERR_UI_INVALID_SPLIT: &str = "comparison split_position must be within 0.0..=1.0";
pub(crate) const UI_KEY_ZOOM: &str = "zoom";
pub(crate) const UI_KEY_PAN_X: &str = "pan_x";
pub(crate) const UI_KEY_PAN_Y: &str = "pan_y";
pub(crate) const UI_KEY_FIT_MODE: &str = "fit_mode";
pub(crate) const UI_KEY_PANEL: &str = "panel";
pub(crate) const UI_KEY_EXPANDED: &str = "expanded";
pub(crate) const UI_KEY_TOOL: &str = "tool";
pub(crate) const UI_KEY_BRUSH_SIZE: &str = "brush_size";
pub(crate) const UI_KEY_BRUSH_HARDNESS: &str = "brush_hardness";
pub(crate) const UI_KEY_MODE: &str = "mode";
pub(crate) const UI_KEY_SPLIT_POSITION: &str = "split_position";
pub(crate) const UI_KEY_REF_CHECKPOINT: &str = "reference_checkpoint";
pub(crate) const UI_KEY_REF_SESSION: &str = "reference_session_id";
pub(crate) const UI_KEY_SESSION_ID: &str = "session_id";
pub(crate) const UI_KEY_REVISION: &str = "revision";
