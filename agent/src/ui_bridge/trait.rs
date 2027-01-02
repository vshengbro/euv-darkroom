use super::*;

/// UI-agnostic bidirectional Studio bridge trait enabling zero-dependency GUI/Web bindings.
pub trait AgentUiBridge: Debug + Send + Sync {
    /// Returns a snapshot of the current Studio UI view, panel, tool and comparison state.
    ///
    /// # Returns
    /// `UiViewState` - Current UI state snapshot.
    fn get_state(&self) -> UiViewState;

    /// Updates viewport zoom, pan coordinates, fit mode and optional bound session ID.
    ///
    /// # Arguments
    /// - `Option<f64>` - Optional zoom multiplier (`0.05..=64.0`).
    /// - `Option<f64>` - Optional horizontal pan offset.
    /// - `Option<f64>` - Optional vertical pan offset.
    /// - `Option<&str>` - Optional fit mode string.
    /// - `Option<&str>` - Optional active session ID to bind.
    ///
    /// # Returns
    /// `Result<UiViewState, String>` - Updated state or validation error.
    fn apply_view(
        &mut self,
        zoom: Option<f64>,
        pan_x: Option<f64>,
        pan_y: Option<f64>,
        fit_mode: Option<&str>,
        session_id: Option<&str>,
    ) -> Result<UiViewState, String>;

    /// Focuses a Studio inspector or workspace panel and updates its expanded flag.
    ///
    /// # Arguments
    /// - `&str` - Target panel identifier.
    /// - `Option<bool>` - Optional panel expanded state.
    ///
    /// # Returns
    /// `Result<UiViewState, String>` - Updated state or validation error.
    fn focus_panel(&mut self, panel: &str, expanded: Option<bool>) -> Result<UiViewState, String>;

    /// Selects an interactive Studio canvas tool with optional brush parameters.
    ///
    /// # Arguments
    /// - `&str` - Target tool identifier.
    /// - `Option<f64>` - Optional brush size in pixels.
    /// - `Option<f64>` - Optional brush hardness (`0.0..=1.0`).
    ///
    /// # Returns
    /// `Result<UiViewState, String>` - Updated state or validation error.
    fn select_tool(
        &mut self,
        tool: &str,
        brush_size: Option<f64>,
        brush_hardness: Option<f64>,
    ) -> Result<UiViewState, String>;

    /// Configures the Studio before/after visual comparison mode and reference target.
    ///
    /// # Arguments
    /// - `&str` - Comparison mode (`"off"`, `"split_wipe"`, `"side_by_side"`, `"toggle_before"`).
    /// - `Option<f64>` - Optional split divider position (`0.0..=1.0`).
    /// - `Option<&str>` - Optional reference checkpoint name.
    /// - `Option<&str>` - Optional reference session ID.
    ///
    /// # Returns
    /// `Result<UiViewState, String>` - Updated state or validation error.
    fn show_comparison(
        &mut self,
        mode: &str,
        split_position: Option<f64>,
        reference_checkpoint: Option<&str>,
        reference_session_id: Option<&str>,
    ) -> Result<UiViewState, String>;

    /// Replaces the bridge's state from an external UI frame or rollback snapshot.
    ///
    /// # Arguments
    /// - `UiViewState` - Authoritative external UI state snapshot.
    fn sync_external_state(&mut self, state: UiViewState);

    /// Returns a cloned snapshot of all currently queued UI bridge events without clearing them.
    ///
    /// # Returns
    /// `Vec<UiBridgeEvent>` - Queued events in FIFO order.
    fn peek_events(&self) -> Vec<UiBridgeEvent>;

    /// Drains and returns all queued UI bridge events in FIFO order.
    ///
    /// # Returns
    /// `Vec<UiBridgeEvent>` - Drained events in FIFO order.
    fn drain_events(&mut self) -> Vec<UiBridgeEvent>;
}
