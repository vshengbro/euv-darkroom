use super::*;

/// Bidirectional snapshot of the Studio viewport, active panel, active tool and comparison bar.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct UiViewState {
    /// Current viewport zoom multiplier (`0.05..=64.0`).
    #[get(type(copy))]
    pub(crate) zoom: f64,
    /// Horizontal viewport pan offset in logical pixels.
    #[get(type(copy))]
    pub(crate) pan_x: f64,
    /// Vertical viewport pan offset in logical pixels.
    #[get(type(copy))]
    pub(crate) pan_y: f64,
    /// Viewport fitting mode (`"fit"`, `"fill"`, `"actual_pixels"`, `"custom"`).
    pub(crate) fit_mode: String,
    /// Focused inspector or dock panel identifier.
    pub(crate) active_panel: String,
    /// Whether the focused panel drawer is expanded.
    #[get(type(copy))]
    pub(crate) panel_expanded: bool,
    /// Active interactive canvas tool identifier.
    pub(crate) active_tool: String,
    /// Active brush tool diameter in pixels.
    #[get(type(copy))]
    pub(crate) brush_size: f64,
    /// Active brush hardness (`0.0..=1.0`).
    #[get(type(copy))]
    pub(crate) brush_hardness: f64,
    /// Before/after comparison display mode (`"off"`, `"split_wipe"`, `"side_by_side"`, `"toggle_before"`).
    pub(crate) comparison_mode: String,
    /// Normalized split-wipe divider position (`0.0..=1.0`).
    #[get(type(copy))]
    pub(crate) comparison_split: f64,
    /// Optional reference checkpoint name shown on the before side of comparison.
    #[serde(default)]
    #[get(skip)]
    pub(crate) comparison_checkpoint: Option<String>,
    /// Optional reference session ID shown on the before side of comparison.
    #[serde(default)]
    #[get(skip)]
    pub(crate) comparison_session_id: Option<String>,
    /// Optional session ID bound to the active viewport.
    #[serde(default)]
    #[get(skip)]
    pub(crate) active_session_id: Option<String>,
    /// Active studio theme identifier (`"dark"` or `"light"`).
    pub(crate) theme: String,
    /// Monotonic UI state revision incremented on every view or tool change.
    #[get(type(copy))]
    pub(crate) revision: u64,
}

/// Ordered UI synchronization event emitted by an [`AgentUiBridge`] implementation.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct UiBridgeEvent {
    /// Monotonic event sequence number starting at `1`.
    #[get(type(copy))]
    pub(crate) seq: u64,
    /// Event discriminator (`"view_changed"`, `"panel_focused"`, `"tool_selected"`, `"comparison_changed"`, `"state_synced"`).
    pub(crate) event_type: String,
    /// Structured JSON payload describing the UI state transition.
    pub(crate) payload: Value,
}

/// Headless in-memory [`AgentUiBridge`] implementation with a bounded FIFO event queue.
#[derive(Clone, Data, Debug)]
pub struct InMemoryUiBridge {
    /// Current tracked Studio UI state.
    pub(crate) state: UiViewState,
    /// Bounded queue of unread UI transition events.
    pub(crate) events: VecDeque<UiBridgeEvent>,
    /// Monotonic sequence counter for emitted events.
    #[get(type(copy))]
    pub(crate) next_seq: u64,
}
