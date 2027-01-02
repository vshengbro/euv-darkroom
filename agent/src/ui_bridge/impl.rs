use super::*;

/// Default Studio UI state starting at 100% fit zoom on the Develop panel with Select tool.
impl Default for UiViewState {
    /// Builds a default [`UiViewState`] matching Studio startup defaults.
    ///
    /// # Returns
    /// `Self` - Initial Studio UI view state.
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
            fit_mode: DEFAULT_UI_FIT_MODE.to_string(),
            active_panel: DEFAULT_UI_PANEL.to_string(),
            panel_expanded: true,
            active_tool: DEFAULT_UI_TOOL.to_string(),
            brush_size: 24.0,
            brush_hardness: 0.5,
            comparison_mode: DEFAULT_UI_COMPARISON_MODE.to_string(),
            comparison_split: 0.5,
            comparison_checkpoint: None,
            comparison_session_id: None,
            active_session_id: None,
            theme: DEFAULT_UI_THEME.to_string(),
            revision: 0,
        }
    }
}

/// Inherent accessors for optional string fields on [`UiViewState`].
impl UiViewState {
    /// Borrows the optional comparison reference checkpoint name.
    ///
    /// # Returns
    /// `Option<&str>` - Checkpoint identifier when configured.
    pub fn comparison_checkpoint(&self) -> Option<&str> {
        let Self {
            comparison_checkpoint,
            ..
        } = self;
        comparison_checkpoint.as_deref()
    }

    /// Borrows the optional comparison reference session ID.
    ///
    /// # Returns
    /// `Option<&str>` - Reference session ID when configured.
    pub fn comparison_session_id(&self) -> Option<&str> {
        let Self {
            comparison_session_id,
            ..
        } = self;
        comparison_session_id.as_deref()
    }

    /// Borrows the optional session ID bound to the active Studio viewport.
    ///
    /// # Returns
    /// `Option<&str>` - Active viewport session ID when set.
    pub fn active_session_id(&self) -> Option<&str> {
        let Self {
            active_session_id, ..
        } = self;
        active_session_id.as_deref()
    }
}

/// Default empty in-memory Studio UI bridge.
impl Default for InMemoryUiBridge {
    /// Builds an [`InMemoryUiBridge`] with default view state and an empty event queue.
    ///
    /// # Returns
    /// `Self` - Headless UI bridge instance.
    fn default() -> Self {
        Self {
            state: UiViewState::default(),
            events: VecDeque::new(),
            next_seq: 0,
        }
    }
}

/// Inherent helpers for [`InMemoryUiBridge`].
impl InMemoryUiBridge {
    /// Creates a new headless [`InMemoryUiBridge`].
    ///
    /// # Returns
    /// `Self` - Fresh UI bridge with default state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends one UI event to the bounded queue, dropping the oldest event when full.
    ///
    /// # Arguments
    /// - `&str` - Event type identifier.
    /// - `Value` - Event payload JSON object.
    fn push_event(&mut self, event_type: &str, payload: Value) {
        let seq: u64 = self.get_next_seq().saturating_add(1);
        self.set_next_seq(seq);
        if self.get_events().len() >= MAX_UI_BRIDGE_EVENTS {
            let _: Option<UiBridgeEvent> = self.get_mut_events().pop_front();
        }
        self.get_mut_events().push_back(UiBridgeEvent {
            seq,
            event_type: event_type.to_string(),
            payload,
        });
    }
}

/// Implementation of [`AgentUiBridge`] for headless [`InMemoryUiBridge`].
impl AgentUiBridge for InMemoryUiBridge {
    /// Returns a cloned snapshot of the current UI state.
    ///
    /// # Returns
    /// `UiViewState` - Current UI state snapshot.
    fn get_state(&self) -> UiViewState {
        self.get_state().clone()
    }

    /// Validates and updates viewport zoom, pan coordinates, fit mode and optional bound session ID.
    ///
    /// # Arguments
    /// - `Option<f64>` - Optional zoom multiplier (`0.05..=64.0`).
    /// - `Option<f64>` - Optional horizontal pan offset.
    /// - `Option<f64>` - Optional vertical pan offset.
    /// - `Option<&str>` - Optional fit mode string.
    /// - `Option<&str>` - Optional active session ID.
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
    ) -> Result<UiViewState, String> {
        if let Some(z) = zoom
            && (!z.is_finite() || !(0.05..=64.0).contains(&z))
        {
            return Err(ERR_UI_INVALID_ZOOM.to_string());
        }
        if let Some(fm) = fit_mode
            && !VALID_UI_FIT_MODES.contains(&fm)
        {
            return Err(format!("{ERR_UI_INVALID_FIT_MODE}: {fm}"));
        }
        let next_rev: u64 = self.get_state().get_revision().saturating_add(1);
        let state: &mut UiViewState = self.get_mut_state();
        if let Some(z) = zoom {
            state.set_zoom(z);
        }
        if let Some(px) = pan_x
            && px.is_finite()
        {
            state.set_pan_x(px);
        }
        if let Some(py) = pan_y
            && py.is_finite()
        {
            state.set_pan_y(py);
        }
        if let Some(fm) = fit_mode {
            state.set_fit_mode(fm.to_string());
        }
        if let Some(sid) = session_id {
            state.set_active_session_id(Some(sid.to_string()));
        }
        state.set_revision(next_rev);
        let snapshot: UiViewState = state.clone();
        let mut payload: Map<String, Value> = Map::new();
        payload.insert(UI_KEY_ZOOM.to_string(), Value::from(snapshot.get_zoom()));
        payload.insert(UI_KEY_PAN_X.to_string(), Value::from(snapshot.get_pan_x()));
        payload.insert(UI_KEY_PAN_Y.to_string(), Value::from(snapshot.get_pan_y()));
        payload.insert(
            UI_KEY_FIT_MODE.to_string(),
            Value::String(snapshot.get_fit_mode().clone()),
        );
        if let Some(sid) = snapshot.active_session_id() {
            payload.insert(
                UI_KEY_SESSION_ID.to_string(),
                Value::String(sid.to_string()),
            );
        }
        payload.insert(UI_KEY_REVISION.to_string(), Value::from(next_rev));
        self.push_event(UI_EVENT_VIEW_CHANGED, Value::Object(payload));
        Ok(snapshot)
    }

    /// Validates and focuses a Studio panel.
    ///
    /// # Arguments
    /// - `&str` - Target panel identifier.
    /// - `Option<bool>` - Optional panel expanded state.
    ///
    /// # Returns
    /// `Result<UiViewState, String>` - Updated state or validation error.
    fn focus_panel(&mut self, panel: &str, expanded: Option<bool>) -> Result<UiViewState, String> {
        if !VALID_UI_PANELS.contains(&panel) {
            return Err(format!("{ERR_UI_INVALID_PANEL}: {panel}"));
        }
        let next_rev: u64 = self.get_state().get_revision().saturating_add(1);
        let state: &mut UiViewState = self.get_mut_state();
        state.set_active_panel(panel.to_string());
        if let Some(exp) = expanded {
            state.set_panel_expanded(exp);
        }
        state.set_revision(next_rev);
        let snapshot: UiViewState = state.clone();
        let mut payload: Map<String, Value> = Map::new();
        payload.insert(UI_KEY_PANEL.to_string(), Value::String(panel.to_string()));
        payload.insert(
            UI_KEY_EXPANDED.to_string(),
            Value::Bool(snapshot.get_panel_expanded()),
        );
        payload.insert(UI_KEY_REVISION.to_string(), Value::from(next_rev));
        self.push_event(UI_EVENT_PANEL_FOCUSED, Value::Object(payload));
        Ok(snapshot)
    }

    /// Validates and selects an interactive Studio tool.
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
    ) -> Result<UiViewState, String> {
        if !VALID_UI_TOOLS.contains(&tool) {
            return Err(format!("{ERR_UI_INVALID_TOOL}: {tool}"));
        }
        let next_rev: u64 = self.get_state().get_revision().saturating_add(1);
        let state: &mut UiViewState = self.get_mut_state();
        state.set_active_tool(tool.to_string());
        if let Some(sz) = brush_size
            && sz.is_finite()
        {
            state.set_brush_size(sz.clamp(0.5, 1024.0));
        }
        if let Some(hd) = brush_hardness
            && hd.is_finite()
        {
            state.set_brush_hardness(hd.clamp(0.0, 1.0));
        }
        state.set_revision(next_rev);
        let snapshot: UiViewState = state.clone();
        let mut payload: Map<String, Value> = Map::new();
        payload.insert(UI_KEY_TOOL.to_string(), Value::String(tool.to_string()));
        payload.insert(
            UI_KEY_BRUSH_SIZE.to_string(),
            Value::from(snapshot.get_brush_size()),
        );
        payload.insert(
            UI_KEY_BRUSH_HARDNESS.to_string(),
            Value::from(snapshot.get_brush_hardness()),
        );
        payload.insert(UI_KEY_REVISION.to_string(), Value::from(next_rev));
        self.push_event(UI_EVENT_TOOL_SELECTED, Value::Object(payload));
        Ok(snapshot)
    }

    /// Validates and updates the Studio before/after visual comparison configuration.
    ///
    /// # Arguments
    /// - `&str` - Comparison mode.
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
    ) -> Result<UiViewState, String> {
        if !VALID_UI_COMPARISON_MODES.contains(&mode) {
            return Err(format!("{ERR_UI_INVALID_COMPARISON}: {mode}"));
        }
        if let Some(sp) = split_position
            && (!sp.is_finite() || !(0.0..=1.0).contains(&sp))
        {
            return Err(ERR_UI_INVALID_SPLIT.to_string());
        }
        let next_rev: u64 = self.get_state().get_revision().saturating_add(1);
        let state: &mut UiViewState = self.get_mut_state();
        state.set_comparison_mode(mode.to_string());
        if let Some(sp) = split_position {
            state.set_comparison_split(sp);
        }
        state.set_comparison_checkpoint(reference_checkpoint.map(str::to_string));
        state.set_comparison_session_id(reference_session_id.map(str::to_string));
        state.set_revision(next_rev);
        let snapshot: UiViewState = state.clone();
        let mut payload: Map<String, Value> = Map::new();
        payload.insert(UI_KEY_MODE.to_string(), Value::String(mode.to_string()));
        payload.insert(
            UI_KEY_SPLIT_POSITION.to_string(),
            Value::from(snapshot.get_comparison_split()),
        );
        if let Some(cp) = snapshot.comparison_checkpoint() {
            payload.insert(
                UI_KEY_REF_CHECKPOINT.to_string(),
                Value::String(cp.to_string()),
            );
        }
        if let Some(rsid) = snapshot.comparison_session_id() {
            payload.insert(
                UI_KEY_REF_SESSION.to_string(),
                Value::String(rsid.to_string()),
            );
        }
        payload.insert(UI_KEY_REVISION.to_string(), Value::from(next_rev));
        self.push_event(UI_EVENT_COMPARISON_CHANGED, Value::Object(payload));
        Ok(snapshot)
    }

    /// Replaces the tracked state from an external UI frame or rollback snapshot.
    ///
    /// # Arguments
    /// - `UiViewState` - External Studio UI state snapshot.
    fn sync_external_state(&mut self, state: UiViewState) {
        let rev: u64 = state.get_revision();
        self.set_state(state);
        let mut payload: Map<String, Value> = Map::new();
        payload.insert(UI_KEY_REVISION.to_string(), Value::from(rev));
        self.push_event(UI_EVENT_STATE_SYNCED, Value::Object(payload));
    }

    /// Returns a cloned copy of queued UI bridge events without draining them.
    ///
    /// # Returns
    /// `Vec<UiBridgeEvent>` - Queued UI events in FIFO order.
    fn peek_events(&self) -> Vec<UiBridgeEvent> {
        self.get_events().iter().cloned().collect()
    }

    /// Drains and returns all queued UI bridge events in FIFO order.
    ///
    /// # Returns
    /// `Vec<UiBridgeEvent>` - Drained UI events in FIFO order.
    fn drain_events(&mut self) -> Vec<UiBridgeEvent> {
        self.get_mut_events().drain(..).collect()
    }
}
