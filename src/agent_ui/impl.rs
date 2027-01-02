use super::*;

/// Live bidirectional [`AgentUiBridge`] implementation delegating into Studio's shared bridge state.
impl AgentUiBridge for StudioUiBridge {
    /// Returns a cloned snapshot of the current Studio UI view state.
    ///
    /// # Returns
    ///
    /// - `UiViewState`: Current synchronized Studio UI view state.
    fn get_state(&self) -> UiViewState {
        let guard: MutexGuard<'_, InMemoryUiBridge> = lock_bridge(self.get_inner());
        guard.get_state().clone()
    }

    /// Validates and updates viewport zoom, pan coordinates, fit mode and optional active session ID.
    ///
    /// # Arguments
    ///
    /// - `Option<f64>` - Optional zoom multiplier (`0.05..=64.0`).
    /// - `Option<f64>` - Optional horizontal pan offset in logical pixels.
    /// - `Option<f64>` - Optional vertical pan offset in logical pixels.
    /// - `Option<&str>` - Optional fit mode string (`"fit"`, `"fill"`, `"actual_pixels"`, `"custom"`).
    /// - `Option<&str>` - Optional active session ID.
    ///
    /// # Returns
    ///
    /// - `Result<UiViewState, String>`: Updated UI state snapshot or validation error.
    fn apply_view(
        &mut self,
        zoom: Option<f64>,
        pan_x: Option<f64>,
        pan_y: Option<f64>,
        fit_mode: Option<&str>,
        session_id: Option<&str>,
    ) -> Result<UiViewState, String> {
        let (resolved_zoom, resolved_px, resolved_py): (Option<f64>, Option<f64>, Option<f64>) =
            match (zoom, fit_mode) {
                (None, Some(UI_FIT_ACTUAL | UI_FIT_FIT)) => {
                    (Some(1.0), pan_x.or(Some(0.0)), pan_y.or(Some(0.0)))
                }
                (None, Some(UI_FIT_FILL)) => (Some(1.25), pan_x.or(Some(0.0)), pan_y.or(Some(0.0))),
                _ => (zoom, pan_x, pan_y),
            };
        let mut guard: MutexGuard<'_, InMemoryUiBridge> = lock_bridge(self.get_inner());
        guard.apply_view(
            resolved_zoom,
            resolved_px,
            resolved_py,
            fit_mode,
            session_id,
        )
    }

    /// Validates and focuses a named Studio workspace or inspector panel.
    ///
    /// # Arguments
    ///
    /// - `&str` - Target panel identifier.
    /// - `Option<bool>` - Optional panel expanded state.
    ///
    /// # Returns
    ///
    /// - `Result<UiViewState, String>`: Updated UI state snapshot or validation error.
    fn focus_panel(&mut self, panel: &str, expanded: Option<bool>) -> Result<UiViewState, String> {
        let mut guard: MutexGuard<'_, InMemoryUiBridge> = lock_bridge(self.get_inner());
        guard.focus_panel(panel, expanded)
    }

    /// Validates and selects an interactive Studio canvas tool with optional brush size and hardness.
    ///
    /// # Arguments
    ///
    /// - `&str` - Target tool identifier.
    /// - `Option<f64>` - Optional brush size in pixels.
    /// - `Option<f64>` - Optional brush hardness (`0.0..=1.0`).
    ///
    /// # Returns
    ///
    /// - `Result<UiViewState, String>`: Updated UI state snapshot or validation error.
    fn select_tool(
        &mut self,
        tool: &str,
        brush_size: Option<f64>,
        brush_hardness: Option<f64>,
    ) -> Result<UiViewState, String> {
        let mut guard: MutexGuard<'_, InMemoryUiBridge> = lock_bridge(self.get_inner());
        guard.select_tool(tool, brush_size, brush_hardness)
    }

    /// Configures Studio's before/after comparison overlay and reference snapshot.
    ///
    /// # Arguments
    ///
    /// - `&str` - Comparison mode (`"off"`, `"split_wipe"`, `"side_by_side"`, `"toggle_before"`).
    /// - `Option<f64>` - Optional split divider position (`0.0..=1.0`).
    /// - `Option<&str>` - Optional reference checkpoint name.
    /// - `Option<&str>` - Optional reference session ID.
    ///
    /// # Returns
    ///
    /// - `Result<UiViewState, String>`: Updated UI state snapshot or validation error.
    fn show_comparison(
        &mut self,
        mode: &str,
        split_position: Option<f64>,
        reference_checkpoint: Option<&str>,
        reference_session_id: Option<&str>,
    ) -> Result<UiViewState, String> {
        let mut guard: MutexGuard<'_, InMemoryUiBridge> = lock_bridge(self.get_inner());
        guard.show_comparison(
            mode,
            split_position,
            reference_checkpoint,
            reference_session_id,
        )
    }

    /// Synchronizes an externally updated Studio UI state snapshot into the bridge.
    ///
    /// # Arguments
    ///
    /// - `UiViewState` - Latest GUI state captured from Studio signals.
    fn sync_external_state(&mut self, state: UiViewState) {
        let mut guard: MutexGuard<'_, InMemoryUiBridge> = lock_bridge(self.get_inner());
        guard.sync_external_state(state);
    }

    /// Drains and returns all queued UI transition events in FIFO order.
    ///
    /// # Returns
    ///
    /// - `Vec<UiBridgeEvent>`: Drained UI transition events.
    fn drain_events(&mut self) -> Vec<UiBridgeEvent> {
        let mut guard: MutexGuard<'_, InMemoryUiBridge> = lock_bridge(self.get_inner());
        guard.drain_events()
    }

    /// Returns a cloned snapshot of queued UI transition events without clearing them.
    ///
    /// # Returns
    ///
    /// - `Vec<UiBridgeEvent>`: Queued UI transition events.
    fn peek_events(&self) -> Vec<UiBridgeEvent> {
        let guard: MutexGuard<'_, InMemoryUiBridge> = lock_bridge(self.get_inner());
        guard.peek_events()
    }
}
