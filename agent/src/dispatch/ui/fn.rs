use super::*;

/// Dispatches bidirectional Studio UI bridge inspection and control tools (`ui.*`).
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state holding the active [`AgentUiBridge`].
/// - `&str` - Tool identifier.
/// - `Option<&str>` - Optional session ID fallback.
/// - `&Value` - Tool arguments object.
///
/// # Returns
/// `Option<DispatchOutcome>` - Dispatched result when handled.
pub(crate) fn dispatch_ui(
    engine: &mut AgentEngine,
    tool: &str,
    sid: Option<&str>,
    args: &Value,
) -> Option<DispatchOutcome> {
    match tool {
        TOOL_UI_GET_STATE => Some(ui_get_state(engine, args)),
        TOOL_UI_SET_VIEW => Some(ui_set_view(engine, sid, args)),
        TOOL_UI_FOCUS_PANEL => Some(ui_focus_panel(engine, args)),
        TOOL_UI_SELECT_TOOL => Some(ui_select_tool(engine, args)),
        TOOL_UI_SHOW_COMPARISON => Some(ui_show_comparison(engine, args)),
        _ => None,
    }
}

/// Returns the current [`UiViewState`] and queued/drained [`UiBridgeEvent`] records.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&Value` - Optional `{drain_events}` flag.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Serialized UI state and events.
fn ui_get_state(
    engine: &mut AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let drain: bool = opt_bool(args, K_UI_DRAIN_EVENTS, false);
    let state: UiViewState = engine.ui_bridge_state();
    let events: Vec<UiBridgeEvent> = if drain {
        engine.drain_ui_events()
    } else {
        engine.peek_ui_events()
    };
    let rev: u64 = state.get_revision();
    let active_sid: Option<String> = state.active_session_id().map(str::to_string);
    let state_val: Value = to_value(&state).map_err(|_| ERR_UI_SERIALIZE.to_string())?;
    let events_val: Value = to_value(&events).map_err(|_| ERR_UI_SERIALIZE.to_string())?;
    let pending_count: usize = if drain { 0 } else { events.len() };
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_UI_STATE.to_string(), state_val);
    out.insert(
        K_UI_PENDING_EVENT_COUNT.to_string(),
        Value::from(pending_count),
    );
    out.insert(K_UI_EVENTS.to_string(), events_val);
    Ok((active_sid, rev, Value::Object(out)))
}

/// Updates Studio viewport zoom, pan coordinates, fit mode and optional bound session ID.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID fallback.
/// - `&Value` - View arguments (`zoom`, `pan_x`, `pan_y`, `fit_mode`, `session_id`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated UI state snapshot.
fn ui_set_view(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let zoom: Option<f64> = args.get(K_UI_ZOOM).and_then(Value::as_f64);
    let pan_x: Option<f64> = args.get(K_UI_PAN_X).and_then(Value::as_f64);
    let pan_y: Option<f64> = args.get(K_UI_PAN_Y).and_then(Value::as_f64);
    let fit_mode: Option<&str> = opt_str(args, K_UI_FIT_MODE);
    let target_sid: Option<&str> = opt_str(args, KEY_SESSION_ID).or(sid);
    let state: UiViewState = match engine.get_ui_bridge().lock() {
        Ok(mut guard) => guard.apply_view(zoom, pan_x, pan_y, fit_mode, target_sid)?,
        Err(poisoned) => poisoned
            .into_inner()
            .apply_view(zoom, pan_x, pan_y, fit_mode, target_sid)?,
    };
    pack_ui_state_response(state)
}

/// Focuses a Studio inspector or workspace panel and updates its expanded state.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&Value` - Panel arguments (`panel`, optional `expanded`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated UI state snapshot.
fn ui_focus_panel(
    engine: &mut AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let panel: &str = req_str(args, K_UI_PANEL)?;
    let expanded: Option<bool> = args.get(K_UI_EXPANDED).and_then(Value::as_bool);
    let state: UiViewState = match engine.get_ui_bridge().lock() {
        Ok(mut guard) => guard.focus_panel(panel, expanded)?,
        Err(poisoned) => poisoned.into_inner().focus_panel(panel, expanded)?,
    };
    pack_ui_state_response(state)
}

/// Selects an interactive Studio canvas tool with optional brush diameter and hardness.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&Value` - Tool arguments (`tool`, optional `brush_size`, `brush_hardness`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated UI state snapshot.
fn ui_select_tool(
    engine: &mut AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let tool: &str = req_str(args, K_TOOL)?;
    let brush_size: Option<f64> = args.get(K_UI_BRUSH_SIZE).and_then(Value::as_f64);
    let brush_hardness: Option<f64> = args.get(K_UI_BRUSH_HARDNESS).and_then(Value::as_f64);
    let state: UiViewState = match engine.get_ui_bridge().lock() {
        Ok(mut guard) => guard.select_tool(tool, brush_size, brush_hardness)?,
        Err(poisoned) => poisoned
            .into_inner()
            .select_tool(tool, brush_size, brush_hardness)?,
    };
    pack_ui_state_response(state)
}

/// Configures the Studio before/after visual comparison bar and reference snapshot.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&Value` - Comparison arguments (`mode`, optional `split_position`, `reference_checkpoint`, `reference_session_id`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated UI state snapshot.
fn ui_show_comparison(
    engine: &mut AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let mode: &str = req_str(args, K_MODE)?;
    let split_position: Option<f64> = args.get(K_UI_SPLIT_POSITION).and_then(Value::as_f64);
    let ref_cp: Option<&str> = opt_str(args, K_UI_REF_CHECKPOINT);
    let ref_sid: Option<&str> = opt_str(args, K_UI_REF_SESSION);
    let state: UiViewState = match engine.get_ui_bridge().lock() {
        Ok(mut guard) => guard.show_comparison(mode, split_position, ref_cp, ref_sid)?,
        Err(poisoned) => {
            poisoned
                .into_inner()
                .show_comparison(mode, split_position, ref_cp, ref_sid)?
        }
    };
    pack_ui_state_response(state)
}

/// Wraps a [`UiViewState`] snapshot into the standard tool response JSON envelope.
///
/// # Arguments
/// - `UiViewState` - Updated UI view state.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Session ID, UI revision and JSON payload.
fn pack_ui_state_response(state: UiViewState) -> Result<(Option<String>, u64, Value), String> {
    let rev: u64 = state.get_revision();
    let active_sid: Option<String> = state.active_session_id().map(str::to_string);
    let val: Value = to_value(&state).map_err(|_| ERR_UI_SERIALIZE.to_string())?;
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_UI_STATE.to_string(), val);
    Ok((active_sid, rev, Value::Object(out)))
}
