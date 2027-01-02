use super::*;

/// Locks a shared [`InMemoryUiBridge`] without panicking on lock poisoning.
///
/// # Arguments
///
/// - `&Arc<Mutex<InMemoryUiBridge>>` - Shared UI bridge mutex handle.
///
/// # Returns
///
/// - `MutexGuard<'_, InMemoryUiBridge>`: Guard granting exclusive access to the bridge.
pub(crate) fn lock_bridge(
    bridge: &Arc<Mutex<InMemoryUiBridge>>,
) -> MutexGuard<'_, InMemoryUiBridge> {
    match bridge.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// Creates a paired persistent [`InMemoryUiBridge`] and [`ConcurrentAgentHub`] connected via [`StudioUiBridge`].
///
/// # Returns
///
/// - `(Arc<Mutex<InMemoryUiBridge>>, Arc<ConcurrentAgentHub>)`: Connected bridge and persistent concurrent hub.
pub(crate) fn create_live_hub_pair() -> (Arc<Mutex<InMemoryUiBridge>>, Arc<ConcurrentAgentHub>) {
    let bridge: Arc<Mutex<InMemoryUiBridge>> = Arc::new(Mutex::new(InMemoryUiBridge::new()));
    let hub: ConcurrentAgentHub = ConcurrentAgentHub::new();
    hub.set_ui_bridge(Box::new(StudioUiBridge::new(bridge.clone())));
    (bridge, Arc::new(hub))
}

/// Queries the authoritative list of AI Pro Recipe goals live from `ToolCatalog::find("agent.plan_recipe")`.
///
/// # Returns
///
/// - `Vec<String>`: Ordered live recipe goal identifiers registered in `darkroom-agent`.
pub(crate) fn live_recipe_goals() -> Vec<String> {
    let from_catalog: Vec<String> = ToolCatalog::find(AGENT_TOOL_PLAN)
        .and_then(|def: ToolDefinition| {
            def.get_input_schema()
                .get(AGENT_KEY_PROPERTIES)?
                .get(AGENT_KEY_GOAL)?
                .get(AGENT_KEY_ENUM)?
                .as_array()
                .map(|arr: &Vec<Value>| {
                    arr.iter()
                        .filter_map(|v: &Value| v.as_str().map(str::to_owned))
                        .collect()
                })
        })
        .unwrap_or_default();
    if !from_catalog.is_empty() {
        return from_catalog;
    }
    AGENT_RECIPE_LABELS
        .iter()
        .map(|(goal, _, _): &(&str, &str, &str)| (*goal).to_owned())
        .collect()
}

/// Resolves a localized display caption for a live AI Pro Recipe goal identifier.
///
/// # Arguments
///
/// - `&str` - Recipe goal identifier from `live_recipe_goals`.
/// - `StudioLocale` - Active interface locale.
///
/// # Returns
///
/// - `String`: Localized bilingual label or formatted goal name fallback.
fn recipe_caption(goal: &str, loc: StudioLocale) -> String {
    if let Some((_, zh, en)) = AGENT_RECIPE_LABELS
        .iter()
        .find(|(g, _, _): &&(&str, &str, &str)| *g == goal)
    {
        return match loc {
            StudioLocale::Zh => (*zh).to_owned(),
            StudioLocale::En => (*en).to_owned(),
        };
    }
    goal.to_owned()
}

/// Computes an O(1) structural identity fingerprint for a photo [`Document`] without copying pixels.
///
/// # Arguments
///
/// - `&Document` - Photo document reference.
///
/// # Returns
///
/// - `PhotoFingerprint`: Structural identity tuple for mutation detection.
fn photo_doc_fingerprint(doc: &Document) -> PhotoFingerprint {
    (
        doc.doc_id(),
        doc.layers().as_ptr() as usize,
        doc.layers().len(),
        doc.active(),
        doc.history_position(),
        doc.selection().map(|s: &[f32]| s.as_ptr() as usize),
        doc.active_image().as_raw().as_ptr() as usize,
        doc.layer_comps().len(),
        doc.groups().len(),
    )
}

/// Computes a structural identity fingerprint for a [`VideoSession`] without rendering frames.
///
/// # Arguments
///
/// - `&VideoSession` - Video timeline session reference.
///
/// # Returns
///
/// - `VideoFingerprint`: Revision, cache epoch, and project metadata snapshot.
fn video_session_fingerprint(vs: &VideoSession) -> VideoFingerprint {
    (
        vs.get_revision(),
        vs.get_cache_epoch(),
        vs.get_project().clone(),
    )
}

/// Checks whether a macro recording is currently active on [`ConcurrentAgentHub`] without recording a step.
///
/// # Arguments
///
/// - `&ConcurrentAgentHub` - Active concurrent hub.
///
/// # Returns
///
/// - `bool`: `true` when `macro.record_start` is active.
fn hub_is_recording(hub: &ConcurrentAgentHub) -> bool {
    let resp: AgentResponse = hub.call(AgentRequest::new(
        AGENT_TOOL_MACRO_LIST.to_owned(),
        None,
        Value::Object(Map::new()),
    ));
    resp.get_ok()
        && !resp
            .get_result()
            .get(AGENT_KEY_RECORDING)
            .is_none_or(Value::is_null)
}

/// Reads exact session revisions from [`ConcurrentAgentHub`] via `session.list` (call only when not recording macros).
///
/// # Arguments
///
/// - `&ConcurrentAgentHub` - Active concurrent hub.
///
/// # Returns
///
/// - `BTreeMap<String, u64>`: Session revision counter per open session ID.
fn read_hub_revisions(hub: &ConcurrentAgentHub) -> BTreeMap<String, u64> {
    let mut revs: BTreeMap<String, u64> = BTreeMap::new();
    let resp: AgentResponse = hub.call(AgentRequest::new(
        AGENT_TOOL_SESSION_LIST.to_owned(),
        None,
        Value::Object(Map::new()),
    ));
    if let Some(arr) = resp
        .get_result()
        .get(AGENT_KEY_SESSIONS)
        .and_then(Value::as_array)
    {
        for item in arr {
            if let Some(sid) = item.get(AGENT_KEY_SID).and_then(Value::as_str) {
                let rev: u64 = item
                    .get(AGENT_KEY_REVISION)
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                let _: Option<u64> = revs.insert(sid.to_owned(), rev);
            }
        }
    }
    revs
}

/// Lists saved `(name, description)` checkpoint metadata for one session on [`ConcurrentAgentHub`].
///
/// # Arguments
///
/// - `&ConcurrentAgentHub` - Active concurrent hub.
/// - `&str` - Session identifier.
///
/// # Returns
///
/// - `Vec<(String, String)>`: Saved checkpoint names and descriptions.
fn hub_checkpoint_meta(hub: &ConcurrentAgentHub, sid: &str) -> Vec<(String, String)> {
    let resp: AgentResponse = hub.call(AgentRequest::new(
        AGENT_TOOL_CHECKPOINT_LIST.to_owned(),
        Some(sid.to_owned()),
        Value::Object(Map::new()),
    ));
    resp.get_result()
        .get(AGENT_KEY_CHECKPOINTS)
        .and_then(Value::as_array)
        .map(|arr: &Vec<Value>| {
            arr.iter()
                .filter_map(|v: &Value| {
                    let name: String = v.get(AGENT_KEY_NAME)?.as_str()?.to_owned();
                    let desc: String = v
                        .get(AGENT_KEY_DESCRIPTION)
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned();
                    Some((name, desc))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Extracts all saved checkpoints and current payload for one session from [`ConcurrentAgentHub`].
///
/// # Arguments
///
/// - `&ConcurrentAgentHub` - Active concurrent hub.
/// - `&str` - Session identifier.
///
/// # Returns
///
/// - `Option<(SessionPayload, Vec<SavedCheckpointTuple>)>`: Current payload and every named checkpoint.
fn extract_hub_session_and_checkpoints(
    hub: &ConcurrentAgentHub,
    sid: &str,
) -> Option<(SessionPayload, Vec<SavedCheckpointTuple>)> {
    let orig_payload: SessionPayload = hub
        .with_photo_document(sid, |doc: &Document| SessionPayload::Photo(doc.clone()))
        .or_else(|| {
            hub.with_video_session(sid, |vs: &VideoSession| {
                SessionPayload::Video(Box::new(vs.clone()))
            })
        })?;
    let cp_meta: Vec<(String, String)> = hub_checkpoint_meta(hub, sid);
    let mut saved: Vec<SavedCheckpointTuple> = Vec::with_capacity(cp_meta.len());
    for (cp_name, cp_desc) in cp_meta {
        let mut r_args: Map<String, Value> = Map::new();
        let _: Option<Value> =
            r_args.insert(AGENT_KEY_NAME.to_owned(), Value::String(cp_name.clone()));
        let restored: AgentResponse = hub.call(AgentRequest::new(
            AGENT_TOOL_CHECKPOINT_RESTORE.to_owned(),
            Some(sid.to_owned()),
            Value::Object(r_args),
        ));
        if restored.get_ok() {
            let cp_payload: Option<SessionPayload> = hub
                .with_photo_document(sid, |doc: &Document| SessionPayload::Photo(doc.clone()))
                .or_else(|| {
                    hub.with_video_session(sid, |vs: &VideoSession| {
                        SessionPayload::Video(Box::new(vs.clone()))
                    })
                });
            if let Some(p) = cp_payload {
                saved.push((cp_name, cp_desc, p));
            }
        }
    }
    Some((orig_payload, saved))
}

/// Replaces one GUI-edited session payload on [`ConcurrentAgentHub`] while preserving all saved checkpoints, sessions, and macros.
///
/// # Arguments
///
/// - `&ConcurrentAgentHub` - Existing concurrent hub with zero active background jobs.
/// - `&Arc<Mutex<InMemoryUiBridge>>` - Shared Studio UI bridge handle.
/// - `&str` - Session identifier receiving the GUI edit.
/// - `SessionPayload` - New photo or video payload from Studio GUI.
///
/// # Returns
///
/// - `Arc<ConcurrentAgentHub>`: Rebuilt concurrent hub with checkpoints preserved and stale caches evicted.
fn rebuild_hub_preserving_checkpoints(
    hub: &ConcurrentAgentHub,
    bridge: &Arc<Mutex<InMemoryUiBridge>>,
    target_sid: &str,
    replacement: SessionPayload,
) -> Arc<ConcurrentAgentHub> {
    let mut eng: AgentEngine = AgentEngine::with_sandbox(hub.sandbox_config());
    eng.set_mcp_log_level(hub.mcp_log_level());
    let prev_active: Option<String> = hub.active_session();
    let macro_list_resp: AgentResponse = hub.call(AgentRequest::new(
        AGENT_TOOL_MACRO_LIST.to_owned(),
        None,
        Value::Object(Map::new()),
    ));
    if let Some(macros) = macro_list_resp
        .get_result()
        .get(AGENT_KEY_MACROS)
        .and_then(Value::as_array)
    {
        for m in macros {
            if let Some(mname) = m.get(AGENT_KEY_NAME).and_then(Value::as_str) {
                let mut ex_args: Map<String, Value> = Map::new();
                let _: Option<Value> =
                    ex_args.insert(AGENT_KEY_NAME.to_owned(), Value::String(mname.to_owned()));
                let ex_resp: AgentResponse = hub.call(AgentRequest::new(
                    AGENT_TOOL_MACRO_EXPORT.to_owned(),
                    None,
                    Value::Object(ex_args),
                ));
                if let Some(json_str) = ex_resp
                    .get_result()
                    .get(AGENT_KEY_JSON)
                    .and_then(Value::as_str)
                {
                    let mut im_args: Map<String, Value> = Map::new();
                    let _: Option<Value> = im_args.insert(
                        AGENT_KEY_JSON.to_owned(),
                        Value::String(json_str.to_owned()),
                    );
                    let _: Option<Value> =
                        im_args.insert(AGENT_KEY_OVERWRITE.to_owned(), Value::Bool(true));
                    let _: AgentResponse = eng.call(AgentRequest::new(
                        AGENT_TOOL_MACRO_IMPORT.to_owned(),
                        None,
                        Value::Object(im_args),
                    ));
                }
            }
        }
    }
    let preset_list_resp: AgentResponse = hub.call(AgentRequest::new(
        AGENT_TOOL_PRESET_LIST.to_owned(),
        None,
        Value::Object(Map::new()),
    ));
    if let Some(presets) = preset_list_resp
        .get_result()
        .get(AGENT_KEY_PRESETS)
        .and_then(Value::as_array)
    {
        for p in presets {
            let Some(pname) = p.get(AGENT_KEY_NAME).and_then(Value::as_str) else {
                continue;
            };
            let Some(steps) = p.get(AGENT_KEY_STEPS).cloned() else {
                continue;
            };
            let mut ps_args: Map<String, Value> = Map::new();
            let _: Option<Value> =
                ps_args.insert(AGENT_KEY_NAME.to_owned(), Value::String(pname.to_owned()));
            if let Some(desc) = p.get(AGENT_KEY_DESCRIPTION).and_then(Value::as_str) {
                let _: Option<Value> = ps_args.insert(
                    AGENT_KEY_DESCRIPTION.to_owned(),
                    Value::String(desc.to_owned()),
                );
            }
            if let Some(cat) = p.get(AGENT_KEY_CATEGORY).and_then(Value::as_str) {
                let _: Option<Value> =
                    ps_args.insert(AGENT_KEY_CATEGORY.to_owned(), Value::String(cat.to_owned()));
            }
            let _: Option<Value> = ps_args.insert(AGENT_KEY_STEPS.to_owned(), steps);
            let _: Option<Value> =
                ps_args.insert(AGENT_KEY_OVERWRITE.to_owned(), Value::Bool(true));
            let _: AgentResponse = eng.call(AgentRequest::new(
                AGENT_TOOL_PRESET_SAVE.to_owned(),
                None,
                Value::Object(ps_args),
            ));
        }
    }
    let mut repl_opt: Option<SessionPayload> = Some(replacement);
    for sid in hub.session_ids() {
        let Some((orig_payload, saved_cps)) = extract_hub_session_and_checkpoints(hub, &sid) else {
            continue;
        };
        let final_payload: SessionPayload = if sid == target_sid {
            repl_opt.take().unwrap_or(orig_payload)
        } else {
            orig_payload
        };
        match final_payload {
            SessionPayload::Photo(doc) => eng.attach_photo(sid.clone(), doc),
            SessionPayload::Video(vs) => eng.attach_video(sid.clone(), *vs),
        }
        if !saved_cps.is_empty() {
            let final_copy: Option<SessionPayload> = eng
                .get_sessions()
                .get(&sid)
                .map(|e: &SessionEntry| e.get_payload().clone());
            for (cp_name, cp_desc, cp_payload) in saved_cps {
                if let Some(entry) = eng.get_mut_sessions().get_mut(&sid) {
                    *entry.get_mut_payload() = cp_payload;
                }
                let mut cp_args: Map<String, Value> = Map::new();
                let _: Option<Value> =
                    cp_args.insert(AGENT_KEY_NAME.to_owned(), Value::String(cp_name));
                let _: Option<Value> =
                    cp_args.insert(AGENT_KEY_DESCRIPTION.to_owned(), Value::String(cp_desc));
                let _: Option<Value> =
                    cp_args.insert(AGENT_KEY_OVERWRITE.to_owned(), Value::Bool(true));
                let _: AgentResponse = eng.call(AgentRequest::new(
                    AGENT_TOOL_CHECKPOINT_SAVE.to_owned(),
                    Some(sid.clone()),
                    Value::Object(cp_args),
                ));
            }
            if let (Some(entry), Some(fp)) = (eng.get_mut_sessions().get_mut(&sid), final_copy) {
                *entry.get_mut_payload() = fp;
                let _: u64 = entry.bump_revision();
            }
        }
    }
    eng.set_active_session(prev_active);
    let next_hub: ConcurrentAgentHub = ConcurrentAgentHub::from_engine(eng);
    next_hub.set_ui_bridge(Box::new(StudioUiBridge::new(bridge.clone())));
    Arc::new(next_hub)
}

/// Maps Studio's active tool index onto the canonical `AgentUiBridge` tool identifier.
///
/// # Arguments
///
/// - `usize` - Active `Desk::tool` index.
///
/// # Returns
///
/// - `&'static str`: Canonical `AgentUiBridge` tool name.
fn tool_index_to_bridge_name(idx: usize) -> &'static str {
    match idx {
        0 => UI_TOOL_HAND,
        1 => UI_TOOL_BRUSH,
        2 => UI_TOOL_ERASER,
        8 => UI_TOOL_CROP,
        9 => UI_TOOL_MOVE,
        10 => UI_TOOL_TEXT,
        11 => UI_TOOL_EYEDROPPER,
        12 | 13 => UI_TOOL_SHAPE,
        14 => UI_TOOL_CLONE,
        15 => UI_TOOL_LASSO,
        16 => UI_TOOL_MAGIC_WAND,
        17 => UI_TOOL_HEALING,
        _ => UI_TOOL_SELECT,
    }
}

/// Maps a canonical `AgentUiBridge` tool identifier onto Studio's `Desk::tool` index.
///
/// # Arguments
///
/// - `&str` - Canonical `AgentUiBridge` tool identifier.
///
/// # Returns
///
/// - `usize`: Matching Studio tool index.
fn bridge_name_to_tool_index(name: &str) -> usize {
    match name {
        UI_TOOL_HAND | UI_TOOL_ZOOM => 0,
        UI_TOOL_BRUSH => 1,
        UI_TOOL_ERASER => 2,
        UI_TOOL_CROP => 8,
        UI_TOOL_MOVE => 9,
        UI_TOOL_TEXT => 10,
        UI_TOOL_EYEDROPPER => 11,
        UI_TOOL_SHAPE => 12,
        UI_TOOL_CLONE => 14,
        UI_TOOL_LASSO => 15,
        UI_TOOL_MAGIC_WAND => 16,
        UI_TOOL_HEALING => 17,
        _ => 6,
    }
}

/// Maps Studio's active workspace and inspector tab onto the canonical `AgentUiBridge` panel name.
///
/// # Arguments
///
/// - `Desk` - Active Studio signals.
///
/// # Returns
///
/// - `&'static str`: Canonical panel identifier.
fn desk_active_panel_name(d: Desk) -> &'static str {
    match d.extras.workspace.get_untracked() {
        WorkspaceMode::VideoStudio => UI_PANEL_VIDEO,
        WorkspaceMode::Scopes => UI_PANEL_SCOPES,
        WorkspaceMode::Agent => UI_PANEL_AGENT,
        WorkspaceMode::Photo => match d.tab.get_untracked() {
            2 => UI_PANEL_LAYERS,
            3 => UI_PANEL_ASTRO,
            5 if d.library.get_untracked() == DATA_PAGE => UI_PANEL_INFO,
            5 => UI_PANEL_EXPORT,
            _ => UI_PANEL_DEVELOP,
        },
    }
}

/// Snapshots live Studio GUI signals into a [`UiViewState`] while preserving unchanged metadata fields.
///
/// # Arguments
///
/// - `Desk` - Active Studio signals.
/// - `&UiViewState` - Previous bridge state snapshot.
///
/// # Returns
///
/// - `UiViewState`: Synchronized view state reflecting live GUI signals.
fn desk_to_ui_view_state(d: Desk, prev: &UiViewState) -> UiViewState {
    let mut state: UiViewState = prev.clone();
    let ws: WorkspaceMode = d.extras.workspace.get_untracked();
    let (zoom, pan): (f32, (f32, f32)) = if ws == WorkspaceMode::VideoStudio {
        (
            d.extras.video_zoom.get_untracked(),
            d.extras.video_pan.get_untracked(),
        )
    } else {
        (d.zoom.get_untracked(), d.pan.get_untracked())
    };
    let cmp_mode: &str = match d.extras.compare_mode.get_untracked() {
        CompareMode::SplitWipe => UI_CMP_SPLIT,
        CompareMode::SideBySide => UI_CMP_SIDE,
        CompareMode::Original => UI_CMP_BEFORE,
        CompareMode::Off if d.compare.get_untracked() => UI_CMP_BEFORE,
        CompareMode::Off => UI_CMP_OFF,
    };
    let theme_name: &str = if d.extras.light_theme.get_untracked() {
        UI_THEME_LIGHT
    } else {
        UI_THEME_DARK
    };
    let sid: &str = if ws == WorkspaceMode::VideoStudio {
        LIVE_VIDEO_SID
    } else {
        LIVE_PHOTO_SID
    };
    let _: &mut UiViewState = state
        .set_zoom(f64::from(zoom))
        .set_pan_x(f64::from(pan.0))
        .set_pan_y(f64::from(pan.1))
        .set_active_panel(desk_active_panel_name(d).to_owned())
        .set_active_tool(tool_index_to_bridge_name(d.tool.get_untracked()).to_owned())
        .set_brush_size(f64::from(d.radius.get_untracked()))
        .set_brush_hardness(f64::from(d.stamp_hardness.get_untracked()))
        .set_comparison_mode(cmp_mode.to_owned())
        .set_comparison_split(f64::from(d.extras.split_wipe_x.get_untracked()))
        .set_theme(theme_name.to_owned())
        .set_active_session_id(Some(sid.to_owned()));
    state
}

/// Checks whether external GUI changes diverged from the current bridge snapshot.
///
/// # Arguments
///
/// - `&UiViewState` - Snapshot captured from live Studio signals.
/// - `&UiViewState` - Snapshot currently stored inside `AgentUiBridge`.
///
/// # Returns
///
/// - `bool`: `true` when any observable GUI field differs.
fn ui_state_differs(gui: &UiViewState, cur: &UiViewState) -> bool {
    (gui.get_zoom() - cur.get_zoom()).abs() > 1.0e-3
        || (gui.get_pan_x() - cur.get_pan_x()).abs() > 1.0e-2
        || (gui.get_pan_y() - cur.get_pan_y()).abs() > 1.0e-2
        || gui.get_active_panel() != cur.get_active_panel()
        || gui.get_active_tool() != cur.get_active_tool()
        || (gui.get_brush_size() - cur.get_brush_size()).abs() > 1.0e-2
        || (gui.get_brush_hardness() - cur.get_brush_hardness()).abs() > 1.0e-3
        || gui.get_comparison_mode() != cur.get_comparison_mode()
        || (gui.get_comparison_split() - cur.get_comparison_split()).abs() > 1.0e-3
        || gui.get_theme() != cur.get_theme()
}

/// Formats a concise ASCII status readout summarizing the live `UiViewState`.
///
/// # Arguments
///
/// - `&UiViewState` - Active bridge state snapshot.
///
/// # Returns
///
/// - `String`: Short badge string suitable for the inspector UI.
fn format_bridge_badge(state: &UiViewState) -> String {
    format!(
        "Bridge · {} · {} · {:.0}% · {}",
        state.get_active_panel(),
        state.get_active_tool(),
        state.get_zoom() * 100.0,
        state.get_comparison_mode()
    )
}

/// Applies only the changed [`UiViewState`] domains emitted by `AgentUiBridge` live onto Studio GUI signals.
///
/// # Arguments
///
/// - `Desk` - Active Studio signals.
/// - `&UiViewState` - Target state snapshot to apply.
/// - `[bool; 4]` - Selective update flags `[view, panel, tool, comparison]`.
fn apply_ui_state_to_desk(d: Desk, state: &UiViewState, mask: [bool; 4]) {
    let [chg_view, chg_panel, chg_tool, chg_cmp]: [bool; 4] = mask;
    if chg_panel {
        let panel: &str = state.get_active_panel().as_str();
        match panel {
            UI_PANEL_DEVELOP => {
                let _: bool = d.extras.workspace.set_if_changed(WorkspaceMode::Photo);
                let _: bool = d.tab.set_if_changed(0);
                let _: bool = d.extras.pro_grade.set_if_changed(false);
            }
            UI_PANEL_LAYERS => {
                let _: bool = d.extras.workspace.set_if_changed(WorkspaceMode::Photo);
                let _: bool = d.tab.set_if_changed(2);
            }
            UI_PANEL_ASTRO => {
                let _: bool = d.extras.workspace.set_if_changed(WorkspaceMode::Photo);
                let _: bool = d.tab.set_if_changed(COLOR_TAB);
            }
            UI_PANEL_EXPORT => {
                let _: bool = d.extras.workspace.set_if_changed(WorkspaceMode::Photo);
                let _: bool = d.tab.set_if_changed(FILE_TAB);
                let _: bool = d.library.set_if_changed(0);
            }
            UI_PANEL_INFO => {
                let _: bool = d.extras.workspace.set_if_changed(WorkspaceMode::Photo);
                let _: bool = d.tab.set_if_changed(FILE_TAB);
                let _: bool = d.library.set_if_changed(DATA_PAGE);
            }
            UI_PANEL_SCOPES => {
                d.enter_scopes_workspace();
                scopes_ui::refresh_scopes(d);
            }
            UI_PANEL_VIDEO | UI_PANEL_TIMELINE => {
                let _: bool = d
                    .extras
                    .workspace
                    .set_if_changed(WorkspaceMode::VideoStudio);
                if d.extras.video_frame.get_untracked().is_none() {
                    video_studio::refresh_video_frame_sync(d);
                }
            }
            UI_PANEL_AGENT => {
                let _: bool = d.extras.workspace.set_if_changed(WorkspaceMode::Agent);
            }
            UI_PANEL_NAVIGATOR => {
                let _: bool = d
                    .extras
                    .show_navigator
                    .set_if_changed(state.get_panel_expanded());
            }
            _ => {}
        }
    }
    if chg_view {
        let target_zoom: f32 = (state.get_zoom() as f32).clamp(0.05, 64.0);
        let target_pan: (f32, f32) = (state.get_pan_x() as f32, state.get_pan_y() as f32);
        if d.extras.workspace.get_untracked() == WorkspaceMode::VideoStudio {
            let _: bool = d.extras.video_zoom.set_if_changed(target_zoom);
            let _: bool = d.extras.video_pan.set_if_changed(target_pan);
        } else {
            let _: bool = d.zoom.set_if_changed(target_zoom);
            let _: bool = d.pan.set_if_changed(target_pan);
        }
    }
    if chg_tool {
        let tool_idx: usize = bridge_name_to_tool_index(state.get_active_tool().as_str());
        let _: bool = d.tool.set_if_changed(tool_idx);
        let _: bool = d
            .radius
            .set_if_changed((state.get_brush_size() as f32).clamp(1.0, 512.0));
        let _: bool = d
            .stamp_hardness
            .set_if_changed((state.get_brush_hardness() as f32).clamp(0.0, 1.0));
    }
    if chg_cmp {
        let split: f32 = (state.get_comparison_split() as f32).clamp(0.05, 0.95);
        let _: bool = d.extras.split_wipe_x.set_if_changed(split);
        match state.get_comparison_mode().as_str() {
            UI_CMP_SPLIT => {
                let _: bool = d.compare.set_if_changed(false);
                let _: bool = d.extras.compare_mode.set_if_changed(CompareMode::SplitWipe);
            }
            UI_CMP_SIDE => {
                let _: bool = d.compare.set_if_changed(false);
                let _: bool = d
                    .extras
                    .compare_mode
                    .set_if_changed(CompareMode::SideBySide);
            }
            UI_CMP_BEFORE => {
                let _: bool = d.compare.set_if_changed(true);
                let _: bool = d.extras.compare_mode.set_if_changed(CompareMode::Original);
            }
            _ => {
                let _: bool = d.compare.set_if_changed(false);
                let _: bool = d.extras.compare_mode.set_if_changed(CompareMode::Off);
            }
        }
    }
    let _: bool = d
        .extras
        .ui_bridge_badge
        .set(Some(format_bridge_badge(state)));
}

/// Computes the selective UI domain mask from newly emitted bridge events since `prev_seq`.
///
/// # Arguments
///
/// - `&Arc<Mutex<InMemoryUiBridge>>` - Shared UI bridge holding the event queue.
/// - `u64` - Highest event sequence observed before tool execution.
///
/// # Returns
///
/// - `Option<UiBridgeDelta>`: Target view state and `[view, panel, tool, comparison]` mask when any UI event occurred.
fn collect_ui_bridge_delta(
    bridge: &Arc<Mutex<InMemoryUiBridge>>,
    prev_seq: u64,
) -> Option<UiBridgeDelta> {
    let guard: MutexGuard<'_, InMemoryUiBridge> = lock_bridge(bridge);
    let mut mask: [bool; 4] = [false; 4];
    for ev in guard.peek_events() {
        if ev.get_seq() <= prev_seq {
            continue;
        }
        match ev.get_event_type().as_str() {
            UI_EVT_VIEW => mask[0] = true,
            UI_EVT_PANEL => mask[1] = true,
            UI_EVT_TOOL => mask[2] = true,
            UI_EVT_CMP => mask[3] = true,
            _ => {}
        }
    }
    if mask.iter().any(|changed: &bool| *changed) {
        Some((guard.get_state().clone(), mask))
    } else {
        None
    }
}

/// Closes a closed tab's `proj-{tab_id}` session on Studio's persistent [`ConcurrentAgentHub`].
///
/// # Arguments
///
/// - `Desk` - Active Studio signals.
/// - `u64` - Closed `DocumentTab::id`.
pub(crate) fn remove_tab_session(d: Desk, tab_id: u64) {
    let hub: Arc<ConcurrentAgentHub> = d.extras.agent_hub.get_untracked();
    let sid: String = format!("{PROJ_SID_PREFIX}{tab_id}");
    if !hub_is_recording(&hub) && hub.session_ids().iter().any(|s: &String| s == &sid) {
        let _: AgentResponse = hub.call(AgentRequest::new(
            AGENT_TOOL_SESSION_CLOSE.to_owned(),
            Some(sid.clone()),
            Value::Object(Map::new()),
        ));
    }
    let _: bool = d
        .extras
        .hub_synced_revs
        .update(|revs: &mut BTreeMap<String, u64>| revs.remove(&sid).is_some());
}

/// Replaces `live-video` on [`ConcurrentAgentHub`] with the active idle video session when closing a Video tab.
///
/// # Arguments
///
/// - `Desk` - Active Studio signals.
pub(crate) fn reset_live_video_session(d: Desk) {
    let hub: Arc<ConcurrentAgentHub> = d.extras.agent_hub.get_untracked();
    if hub
        .session_ids()
        .iter()
        .any(|s: &String| s == LIVE_VIDEO_SID)
    {
        let vs: VideoSession = d.extras.video.get_untracked();
        let next_vfp: VideoFingerprint = video_session_fingerprint(&vs);
        hub.attach_video(LIVE_VIDEO_SID.to_owned(), vs);
        let _: bool = d.extras.hydrated_video_fp.set(Some(next_vfp));
        let _: bool = d
            .extras
            .hub_synced_revs
            .update(|revs: &mut BTreeMap<String, u64>| {
                let _: Option<u64> = revs.insert(LIVE_VIDEO_SID.to_owned(), 0);
                true
            });
    } else {
        let _: bool = d.extras.hydrated_video_fp.set(None);
    }
}

/// Hydrates Studio's persistent [`ConcurrentAgentHub`] across all open project tabs (`proj-{id}` + live aliases).
///
/// # Arguments
///
/// - `Desk` - Active Studio signals.
///
/// # Returns
///
/// - `(Arc<ConcurrentAgentHub>, HydrateSnapshot)`: Active hub handle and pre-dispatch state snapshot.
fn hydrate_hub_from_desk(d: Desk) -> (Arc<ConcurrentAgentHub>, HydrateSnapshot) {
    d.sync_active_tab();
    let mut hub: Arc<ConcurrentAgentHub> = d.extras.agent_hub.get_untracked();
    let bridge: Arc<Mutex<InMemoryUiBridge>> = d.extras.ui_bridge.get_untracked();
    let recording: bool = hub_is_recording(&hub);
    let prev_active: Option<String> = hub.active_session();
    let existing_ids: Vec<String> = hub.session_ids();
    let mut synced_revs: BTreeMap<String, u64> = d.extras.hub_synced_revs.get_untracked();
    let mut revs_dirty: bool = false;
    if let Some(snap) = d.shot.try_get_untracked() {
        let same_snap: bool = d
            .extras
            .hydrated_photo_snap
            .get_untracked()
            .and_then(|w: Weak<Snapshot>| w.upgrade())
            .is_some_and(|prev: Arc<Snapshot>| Arc::ptr_eq(&prev, &snap));
        let exists: bool = existing_ids.iter().any(|s: &String| s == LIVE_PHOTO_SID);
        if !exists {
            hub.attach_photo(LIVE_PHOTO_SID.to_owned(), snap.doc.clone());
            let _: Option<u64> = synced_revs.insert(LIVE_PHOTO_SID.to_owned(), 0);
            revs_dirty = true;
        } else if !same_snap {
            if !recording
                && hub.active_job_count() == 0
                && !hub_checkpoint_meta(&hub, LIVE_PHOTO_SID).is_empty()
            {
                hub = rebuild_hub_preserving_checkpoints(
                    &hub,
                    &bridge,
                    LIVE_PHOTO_SID,
                    SessionPayload::Photo(snap.doc.clone()),
                );
                let _: bool = d.extras.agent_hub.set(Arc::clone(&hub));
                synced_revs = read_hub_revisions(&hub);
                revs_dirty = true;
            } else {
                hub.attach_photo(LIVE_PHOTO_SID.to_owned(), snap.doc.clone());
                let _: Option<u64> = synced_revs.insert(LIVE_PHOTO_SID.to_owned(), 0);
                revs_dirty = true;
            }
        }
        if !same_snap || !exists {
            let _: bool = d
                .extras
                .hydrated_photo_snap
                .set(Some(Arc::downgrade(&snap)));
        }
    }
    let vs: VideoSession = d.extras.video.get_untracked();
    let cur_live_vfp: VideoFingerprint = video_session_fingerprint(&vs);
    let same_live_video: bool = d
        .extras
        .hydrated_video_fp
        .get_untracked()
        .as_ref()
        .is_some_and(|prev: &VideoFingerprint| prev == &cur_live_vfp);
    let vid_exists: bool = hub
        .session_ids()
        .iter()
        .any(|s: &String| s == LIVE_VIDEO_SID);
    if !vid_exists {
        hub.attach_video(LIVE_VIDEO_SID.to_owned(), vs);
        let _: Option<u64> = synced_revs.insert(LIVE_VIDEO_SID.to_owned(), 0);
        revs_dirty = true;
    } else if !same_live_video {
        if !recording
            && hub.active_job_count() == 0
            && !hub_checkpoint_meta(&hub, LIVE_VIDEO_SID).is_empty()
        {
            hub = rebuild_hub_preserving_checkpoints(
                &hub,
                &bridge,
                LIVE_VIDEO_SID,
                SessionPayload::Video(Box::new(vs)),
            );
            let _: bool = d.extras.agent_hub.set(Arc::clone(&hub));
            synced_revs = read_hub_revisions(&hub);
            revs_dirty = true;
        } else {
            hub.attach_video(LIVE_VIDEO_SID.to_owned(), vs);
            let _: Option<u64> = synced_revs.insert(LIVE_VIDEO_SID.to_owned(), 0);
            revs_dirty = true;
        }
    }
    if !same_live_video || !vid_exists {
        let _: bool = d.extras.hydrated_video_fp.set(Some(cur_live_vfp));
    }
    let open_tabs: Vec<DocumentTab> = d
        .extras
        .tabs
        .with_ref(|tabs: &Vec<DocumentTab>| tabs.clone());
    let mut tab_snaps: BTreeMap<u64, Weak<Snapshot>> = d.extras.hydrated_tab_snaps.get_untracked();
    let mut tab_snaps_dirty: bool = false;
    let mut tab_video_fps: BTreeMap<u64, VideoFingerprint> =
        d.extras.hydrated_tab_video_fps.get_untracked();
    let mut tab_video_fps_dirty: bool = false;
    let cur_ids: Vec<String> = hub.session_ids();
    for tab in &open_tabs {
        let sid: String = format!("{PROJ_SID_PREFIX}{}", tab.id);
        let tab_exists: bool = cur_ids.iter().any(|s: &String| s == &sid);
        match tab.kind {
            ProjectKind::Photo => {
                let same_tab: bool = tab_snaps
                    .get(&tab.id)
                    .and_then(Weak::upgrade)
                    .is_some_and(|prev: Arc<Snapshot>| Arc::ptr_eq(&prev, &tab.snapshot));
                if !tab_exists {
                    hub.attach_photo(sid.clone(), tab.snapshot.doc.clone());
                    let _: Option<u64> = synced_revs.insert(sid, 0);
                    revs_dirty = true;
                } else if !same_tab {
                    if !recording
                        && hub.active_job_count() == 0
                        && !hub_checkpoint_meta(&hub, &sid).is_empty()
                    {
                        hub = rebuild_hub_preserving_checkpoints(
                            &hub,
                            &bridge,
                            &sid,
                            SessionPayload::Photo(tab.snapshot.doc.clone()),
                        );
                        let _: bool = d.extras.agent_hub.set(Arc::clone(&hub));
                        synced_revs = read_hub_revisions(&hub);
                        revs_dirty = true;
                    } else {
                        hub.attach_photo(sid.clone(), tab.snapshot.doc.clone());
                        let _: Option<u64> = synced_revs.insert(sid, 0);
                        revs_dirty = true;
                    }
                }
                if !same_tab || !tab_exists {
                    let _: Option<Weak<Snapshot>> =
                        tab_snaps.insert(tab.id, Arc::downgrade(&tab.snapshot));
                    tab_snaps_dirty = true;
                }
            }
            ProjectKind::Video => {
                if let Some(tvs) = tab.video.as_ref() {
                    let cur_tab_vfp: VideoFingerprint = video_session_fingerprint(tvs);
                    let same_tab_video: bool = tab_video_fps
                        .get(&tab.id)
                        .is_some_and(|prev: &VideoFingerprint| prev == &cur_tab_vfp);
                    if !tab_exists {
                        hub.attach_video(sid.clone(), (**tvs).clone());
                        let _: Option<u64> = synced_revs.insert(sid, 0);
                        revs_dirty = true;
                    } else if !same_tab_video {
                        if !recording
                            && hub.active_job_count() == 0
                            && !hub_checkpoint_meta(&hub, &sid).is_empty()
                        {
                            hub = rebuild_hub_preserving_checkpoints(
                                &hub,
                                &bridge,
                                &sid,
                                SessionPayload::Video(Box::new((**tvs).clone())),
                            );
                            let _: bool = d.extras.agent_hub.set(Arc::clone(&hub));
                            synced_revs = read_hub_revisions(&hub);
                            revs_dirty = true;
                        } else {
                            hub.attach_video(sid.clone(), (**tvs).clone());
                            let _: Option<u64> = synced_revs.insert(sid, 0);
                            revs_dirty = true;
                        }
                    }
                    if !same_tab_video || !tab_exists {
                        let _: Option<VideoFingerprint> = tab_video_fps.insert(tab.id, cur_tab_vfp);
                        tab_video_fps_dirty = true;
                    }
                }
            }
        }
    }
    if tab_snaps_dirty {
        let _: bool = d.extras.hydrated_tab_snaps.set(tab_snaps);
    }
    if tab_video_fps_dirty {
        let _: bool = d.extras.hydrated_tab_video_fps.set(tab_video_fps);
    }
    let final_ids: Vec<String> = hub.session_ids();
    let keep_custom: bool = prev_active.as_deref().is_some_and(|sid: &str| {
        sid != LIVE_PHOTO_SID
            && sid != LIVE_VIDEO_SID
            && !sid.starts_with(PROJ_SID_PREFIX)
            && final_ids.iter().any(|s: &String| s == sid)
    });
    if keep_custom {
        hub.set_active_session(prev_active);
    } else {
        let preferred: &str = if d.extras.workspace.get_untracked() == WorkspaceMode::VideoStudio {
            LIVE_VIDEO_SID
        } else {
            LIVE_PHOTO_SID
        };
        hub.set_active_session(Some(preferred.to_owned()));
    }
    let cur_ui: UiViewState = hub.ui_bridge_state();
    let gui_ui: UiViewState = desk_to_ui_view_state(d, &cur_ui);
    if ui_state_differs(&gui_ui, &cur_ui) {
        lock_bridge(&bridge).sync_external_state(gui_ui);
    }
    let mut tab_entries: BTreeMap<u64, TabHydrateEntry> = BTreeMap::new();
    for tab in &open_tabs {
        let sid: String = format!("{PROJ_SID_PREFIX}{}", tab.id);
        let rev: u64 = synced_revs.get(&sid).copied().unwrap_or(0);
        let p_fp: Option<PhotoFingerprint> = if tab.kind == ProjectKind::Photo {
            hub.with_photo_document(&sid, photo_doc_fingerprint)
        } else {
            None
        };
        let v_fp: Option<VideoFingerprint> = if tab.kind == ProjectKind::Video {
            hub.with_video_session(&sid, video_session_fingerprint)
        } else {
            None
        };
        let _: Option<TabHydrateEntry> = tab_entries.insert(tab.id, (tab.kind, rev, p_fp, v_fp));
    }
    if revs_dirty {
        let _: bool = d.extras.hub_synced_revs.set(synced_revs.clone());
    }
    let photo_rev: u64 = synced_revs.get(LIVE_PHOTO_SID).copied().unwrap_or(0);
    let video_rev: u64 = synced_revs.get(LIVE_VIDEO_SID).copied().unwrap_or(0);
    let photo_fp: Option<PhotoFingerprint> =
        hub.with_photo_document(LIVE_PHOTO_SID, photo_doc_fingerprint);
    let video_fp: Option<VideoFingerprint> =
        hub.with_video_session(LIVE_VIDEO_SID, video_session_fingerprint);
    let last_event_seq: u64 = lock_bridge(&bridge)
        .peek_events()
        .last()
        .map_or(0, |ev: &UiBridgeEvent| ev.get_seq());
    (
        hub,
        (
            photo_rev,
            video_rev,
            last_event_seq,
            photo_fp,
            video_fp,
            tab_entries,
        ),
    )
}

/// Apply collected per-tab session mutations back into `Desk` with optional ABA-safe anchor refresh.
///
/// # Arguments
///
/// - `Desk` - Mounted GUI editor signals.
/// - `Vec<TabMutation>` - Mutated project tab payloads to install.
/// - `bool` - `true` when mutations originated from Studio's persistent [`ConcurrentAgentHub`].
fn apply_tab_mutations(d: Desk, mutations: Vec<TabMutation>, mark_hydrated: bool) {
    if mutations.is_empty() {
        return;
    }
    let active_id: u64 = d.active_tab_id();
    let mut snap_map: BTreeMap<u64, Weak<Snapshot>> = d.extras.hydrated_tab_snaps.get_untracked();
    let mut updated_snaps: bool = false;
    let mut video_fp_map: BTreeMap<u64, VideoFingerprint> =
        d.extras.hydrated_tab_video_fps.get_untracked();
    let mut updated_video_fps: bool = false;
    for (tid, kind, snap_opt, vid_opt) in mutations {
        match kind {
            ProjectKind::Photo => {
                if let Some(next_snap) = snap_opt {
                    let weak: Weak<Snapshot> = Arc::downgrade(&next_snap);
                    d.apply_tab_snapshot(tid, next_snap);
                    if mark_hydrated {
                        let _: Option<Weak<Snapshot>> = snap_map.insert(tid, weak);
                        updated_snaps = true;
                        if tid == active_id {
                            let _: bool = d.extras.hydrated_photo_snap.set(None);
                        }
                    }
                }
            }
            ProjectKind::Video => {
                if let Some((vs, buf)) = vid_opt {
                    let next_vfp: VideoFingerprint = video_session_fingerprint(&vs);
                    d.apply_tab_video(tid, vs, buf);
                    if mark_hydrated {
                        let _: Option<VideoFingerprint> = video_fp_map.insert(tid, next_vfp);
                        updated_video_fps = true;
                        if tid == active_id {
                            let _: bool = d.extras.hydrated_video_fp.set(None);
                        }
                    }
                }
            }
        }
    }
    if updated_snaps {
        let _: bool = d.extras.hydrated_tab_snaps.set(snap_map);
    }
    if updated_video_fps {
        let _: bool = d.extras.hydrated_tab_video_fps.set(video_fp_map);
    }
}

/// Merges newly synced session revisions into `d.extras.hub_synced_revs`.
///
/// # Arguments
///
/// - `Desk` - Mounted GUI editor signals.
/// - `BTreeMap<String, u64>` - Session revisions synced back from [`ConcurrentAgentHub`].
fn merge_synced_revs(d: Desk, updates: BTreeMap<String, u64>) {
    if updates.is_empty() {
        return;
    }
    let _: bool = d
        .extras
        .hub_synced_revs
        .update(|revs: &mut BTreeMap<String, u64>| {
            for (sid, rev) in updates {
                let _: Option<u64> = revs.insert(sid, rev);
            }
            true
        });
}

/// Commits any document, video, per-tab, selective UI bridge, and macro mutations back into the live GUI `Desk`.
///
/// # Arguments
///
/// - `Desk` - Mounted GUI editor signals.
/// - `&ConcurrentAgentHub` - Hub after tool execution.
/// - `HydrateSnapshot` - Revisions, fingerprints, and UI event sequence recorded before execution.
fn sync_back_from_hub(d: Desk, hub: &ConcurrentAgentHub, before: HydrateSnapshot) {
    let mode: ScreenMapping = d.screen_mapping();
    let bridge: Arc<Mutex<InMemoryUiBridge>> = d.extras.ui_bridge.get_untracked();
    let v_cache: Arc<VideoWorkspaceCache> = d.extras.video_cache.get_untracked();
    let v_pool: Arc<StreamingDecoderPool> = d.extras.video_pool.get_untracked();
    let (next_snap, next_video, next_ui, recording, tab_muts, rev_updates): AgentHubUpdates =
        extract_hub_updates(hub, &bridge, &v_cache, &v_pool, mode, before);
    merge_synced_revs(d, rev_updates);
    if let Some(next) = next_snap {
        let active_id: u64 = d.active_tab_id();
        let next_weak: Weak<Snapshot> = Arc::downgrade(&next);
        d.accept(next, false);
        let _: bool = d.extras.hydrated_photo_snap.set(Some(next_weak));
        let _: bool = d
            .extras
            .hydrated_tab_snaps
            .update(|snaps: &mut BTreeMap<u64, Weak<Snapshot>>| snaps.remove(&active_id).is_some());
    }
    if let Some((mut vs, buf)) = next_video {
        let active_id: u64 = d.active_tab_id();
        d.attach_shared_video_pools(&mut vs);
        let next_vfp: VideoFingerprint = video_session_fingerprint(&vs);
        if let Some(frame_buf) = buf {
            d.extras.video_frame.set(Some(frame_buf));
        }
        d.extras.video.set(vs);
        d.sync_active_tab();
        let _: bool = d.extras.hydrated_video_fp.set(Some(next_vfp));
        let _: bool = d
            .extras
            .hydrated_tab_video_fps
            .update(|fps: &mut BTreeMap<u64, VideoFingerprint>| fps.remove(&active_id).is_some());
    }
    apply_tab_mutations(d, tab_muts, true);
    if let Some((after_ui, mask)) = next_ui {
        apply_ui_state_to_desk(d, &after_ui, mask);
    }
    let _: bool = d.extras.macro_recording.set_if_changed(recording);
}

/// Executes an `AgentRequest` JSON payload live against Studio's [`ConcurrentAgentHub`] and syncs GUI signals.
///
/// # Arguments
///
/// - `Desk` - Active GUI editor signals.
/// - `&str` - JSON-encoded `AgentRequest`.
///
/// # Returns
///
/// - `String`: Serialized `AgentResponse` JSON.
pub(crate) fn dispatch_live_json(d: Desk, request_json: &str) -> String {
    let (hub, before): (Arc<ConcurrentAgentHub>, HydrateSnapshot) = hydrate_hub_from_desk(d);
    let reply: String = hub.dispatch_json(request_json);
    sync_back_from_hub(d, &hub, before);
    reply
}

/// Executes an MCP JSON-RPC 2.0 line (single request or parallel batch) live via [`SharedMcpServer`].
///
/// # Arguments
///
/// - `Desk` - Active GUI editor signals.
/// - `&str` - Incoming JSON-RPC 2.0 line.
///
/// # Returns
///
/// - `Option<String>`: JSON-RPC response line or `None` for notifications.
pub(crate) fn dispatch_live_mcp(d: Desk, line: &str) -> Option<String> {
    let (hub, before): (Arc<ConcurrentAgentHub>, HydrateSnapshot) = hydrate_hub_from_desk(d);
    let reply: Option<String> = SharedMcpServer::handle_line(&hub, line);
    sync_back_from_hub(d, &hub, before);
    reply
}

/// Collect photo, video, selective UI bridge, and macro mutations from an executed [`ConcurrentAgentHub`].
///
/// # Arguments
///
/// - `&ConcurrentAgentHub` - Hub after execution.
/// - `&Arc<Mutex<InMemoryUiBridge>>` - Shared UI bridge handle.
/// - `&Arc<VideoWorkspaceCache>` - Shared multi-project video frame cache.
/// - `&Arc<StreamingDecoderPool>` - Shared streaming decoder pool.
/// - `ScreenMapping` - Active photo screen mapping mode.
/// - `HydrateSnapshot` - Revisions, fingerprints, and UI event sequence captured before execution.
///
/// # Returns
///
/// - `AgentHubUpdates`: Updated photo, video, UI bridge, recording, per-tab, and revision states.
fn extract_hub_updates(
    hub: &ConcurrentAgentHub,
    bridge: &Arc<Mutex<InMemoryUiBridge>>,
    video_cache: &Arc<VideoWorkspaceCache>,
    video_pool: &Arc<StreamingDecoderPool>,
    mode: ScreenMapping,
    before: HydrateSnapshot,
) -> AgentHubUpdates {
    let (prev_photo_rev, prev_video_rev, prev_event_seq, prev_photo_fp, prev_video_fp, tab_entries):
        HydrateSnapshot = before;
    let recording: bool = hub_is_recording(hub);
    let after_revs: Option<BTreeMap<String, u64>> = (!recording).then(|| read_hub_revisions(hub));
    let mut rev_updates: BTreeMap<String, u64> = BTreeMap::new();
    let photo_changed: bool = match &after_revs {
        Some(revs) => revs
            .get(LIVE_PHOTO_SID)
            .is_some_and(|&r: &u64| r != prev_photo_rev),
        None => hub
            .with_photo_document(LIVE_PHOTO_SID, photo_doc_fingerprint)
            .is_some_and(|fp: PhotoFingerprint| Some(fp) != prev_photo_fp),
    };
    let next_snap: Option<Arc<Snapshot>> = if photo_changed {
        if let Some(revs) = &after_revs
            && let Some(&r) = revs.get(LIVE_PHOTO_SID)
        {
            let _: Option<u64> = rev_updates.insert(LIVE_PHOTO_SID.to_owned(), r);
        }
        hub.with_photo_document(LIVE_PHOTO_SID, Clone::clone)
            .map(|doc: Document| compose_result(doc, mode, None))
    } else {
        None
    };
    let video_changed: bool = match &after_revs {
        Some(revs) => revs
            .get(LIVE_VIDEO_SID)
            .is_some_and(|&r: &u64| r != prev_video_rev),
        None => hub
            .with_video_session(LIVE_VIDEO_SID, video_session_fingerprint)
            .is_some_and(|fp: VideoFingerprint| Some(fp) != prev_video_fp),
    };
    let next_video: Option<AgentVideoUpdate> = if video_changed {
        if let Some(revs) = &after_revs
            && let Some(&r) = revs.get(LIVE_VIDEO_SID)
        {
            let _: Option<u64> = rev_updates.insert(LIVE_VIDEO_SID.to_owned(), r);
        }
        hub.with_video_session(LIVE_VIDEO_SID, Clone::clone)
            .map(|mut vs: VideoSession| {
                vs.attach_shared_cache(Arc::clone(video_cache));
                vs.attach_stream_pool(Arc::clone(video_pool));
                let t: f64 = vs.get_project().get_playhead_sec();
                let buf: Option<ImageBuffer> = vs
                    .render_frame_cached_at(t)
                    .ok()
                    .map(|f: Arc<Rgba32FImage>| video_studio::rgba32f_to_buffer(&f));
                (vs, buf)
            })
    } else {
        None
    };
    let mut tab_muts: Vec<TabMutation> = Vec::new();
    for (tid, (kind, prev_rev, prev_p_fp, prev_v_fp)) in tab_entries {
        let sid: String = format!("{PROJ_SID_PREFIX}{tid}");
        let changed: bool = match &after_revs {
            Some(revs) => revs.get(&sid).is_some_and(|&r: &u64| r != prev_rev),
            None => match kind {
                ProjectKind::Photo => hub
                    .with_photo_document(&sid, photo_doc_fingerprint)
                    .is_some_and(|fp: PhotoFingerprint| Some(fp) != prev_p_fp),
                ProjectKind::Video => hub
                    .with_video_session(&sid, video_session_fingerprint)
                    .is_some_and(|fp: VideoFingerprint| Some(fp) != prev_v_fp),
            },
        };
        if !changed {
            continue;
        }
        if let Some(revs) = &after_revs
            && let Some(&r) = revs.get(&sid)
        {
            let _: Option<u64> = rev_updates.insert(sid.clone(), r);
        }
        match kind {
            ProjectKind::Photo => {
                if let Some(doc) = hub.with_photo_document(&sid, Clone::clone) {
                    let snap: Arc<Snapshot> = compose_result(doc, mode, None);
                    tab_muts.push((tid, kind, Some(snap), None));
                }
            }
            ProjectKind::Video => {
                if let Some(mut vs) = hub.with_video_session(&sid, Clone::clone) {
                    vs.attach_shared_cache(Arc::clone(video_cache));
                    vs.attach_stream_pool(Arc::clone(video_pool));
                    let t: f64 = vs.get_project().get_playhead_sec();
                    let buf: Option<ImageBuffer> = vs
                        .render_frame_cached_at(t)
                        .ok()
                        .map(|f: Arc<Rgba32FImage>| video_studio::rgba32f_to_buffer(&f));
                    tab_muts.push((tid, kind, None, Some((vs, buf))));
                }
            }
        }
    }
    let ui_update: Option<UiBridgeDelta> = collect_ui_bridge_delta(bridge, prev_event_seq);
    (
        next_snap,
        next_video,
        ui_update,
        recording,
        tab_muts,
        rev_updates,
    )
}

/// Applies the completed background agent outcome back onto Studio's live GUI signals.
///
/// # Arguments
///
/// - `Desk` - Active Studio signals.
/// - `AgentRunOutcome` - Worker output tuple.
/// - `(&'static str, &'static str)` - Bilingual completion status message.
fn apply_agent_outcome(d: Desk, outcome: AgentRunOutcome, msg: (&'static str, &'static str)) {
    let (reply, next_snap, next_video, next_ui, recording, tab_muts, rev_updates): AgentRunOutcome =
        outcome;
    merge_synced_revs(d, rev_updates);
    if let Some(snap) = next_snap {
        let active_id: u64 = d.active_tab_id();
        let snap_weak: Weak<Snapshot> = Arc::downgrade(&snap);
        d.accept(snap, false);
        let _: bool = d.extras.hydrated_photo_snap.set(Some(snap_weak));
        let _: bool = d
            .extras
            .hydrated_tab_snaps
            .update(|snaps: &mut BTreeMap<u64, Weak<Snapshot>>| snaps.remove(&active_id).is_some());
    }
    if let Some((mut vs, buf)) = next_video {
        let active_id: u64 = d.active_tab_id();
        d.attach_shared_video_pools(&mut vs);
        let next_vfp: VideoFingerprint = video_session_fingerprint(&vs);
        if let Some(frame_buf) = buf {
            d.extras.video_frame.set(Some(frame_buf));
        }
        d.extras.video.set(vs);
        d.sync_active_tab();
        let _: bool = d.extras.hydrated_video_fp.set(Some(next_vfp));
        let _: bool = d
            .extras
            .hydrated_tab_video_fps
            .update(|fps: &mut BTreeMap<u64, VideoFingerprint>| fps.remove(&active_id).is_some());
    }
    apply_tab_mutations(d, tab_muts, true);
    if let Some((ui_state, mask)) = next_ui {
        apply_ui_state_to_desk(d, &ui_state, mask);
    }
    let _: bool = d.extras.macro_recording.set_if_changed(recording);
    let preview: String = reply.chars().take(1200).collect();
    d.extras.agent_output.set(preview);
    d.message(i18n::t_untracked(d, msg));
}

/// Displays truthful status and toast feedback after executing a Macro toolbar request.
///
/// # Arguments
///
/// - `Desk` - Active Studio signals.
/// - `String` - Raw serialized `AgentResponse` JSON.
/// - `(&'static str, &'static str)` - Bilingual status message shown only when `ok == true`.
fn apply_macro_reply(d: Desk, reply: String, ok_msg: (&'static str, &'static str)) {
    d.extras
        .agent_output
        .set(reply.chars().take(1200).collect());
    let parsed: Option<Value> = from_str::<Value>(&reply).ok();
    let is_ok: bool = parsed
        .as_ref()
        .and_then(|v: &Value| v.get(AGENT_KEY_OK))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if is_ok {
        d.message(i18n::t_untracked(d, ok_msg));
    } else {
        let err_msg: String = parsed
            .as_ref()
            .and_then(|v: &Value| v.get(AGENT_KEY_ERROR))
            .and_then(Value::as_str)
            .unwrap_or(AGENT_ERR_PARSE)
            .to_owned();
        d.message(&err_msg);
        show_toast(d, &err_msg, EuvTone::Destructive);
    }
}

/// Executes a JSON payload from the interactive Agent Console off the UI thread on [`ConcurrentAgentHub`].
///
/// # Arguments
///
/// - `Desk` - Active GUI editor signals.
/// - `String` - JSON request string.
fn run_console_request(d: Desk, payload: String) {
    d.extras.agent_input.set(payload.clone());
    let (hub, before): (Arc<ConcurrentAgentHub>, HydrateSnapshot) = hydrate_hub_from_desk(d);
    let bridge: Arc<Mutex<InMemoryUiBridge>> = d.extras.ui_bridge.get_untracked();
    let v_cache: Arc<VideoWorkspaceCache> = d.extras.video_cache.get_untracked();
    let v_pool: Arc<StreamingDecoderPool> = d.extras.video_pool.get_untracked();
    let mode: ScreenMapping = d.screen_mapping();
    run_cancellable_job(
        d,
        i18n::t_untracked(d, AGENT_RUN),
        move |_cancel: Arc<AtomicBool>| {
            let reply: String = hub.dispatch_json(&payload);
            let (next_snap, next_video, next_ui, recording, tab_muts, rev_updates): AgentHubUpdates =
                extract_hub_updates(&hub, &bridge, &v_cache, &v_pool, mode, before);
            Ok((
                reply,
                next_snap,
                next_video,
                next_ui,
                recording,
                tab_muts,
                rev_updates,
            ))
        },
        move |outcome: AgentRunOutcome| {
            apply_agent_outcome(d, outcome, AGENT_EXECUTED);
        },
    );
}

/// Build a serialized JSON `AgentRequest` payload from tool name, optional session ID, and args map.
///
/// # Arguments
///
/// - `&str` - Registered tool identifier.
/// - `Option<&str>` - Optional target session ID.
/// - `Map<String, Value>` - Tool argument map.
///
/// # Returns
///
/// - `String`: Compact JSON request string.
fn encode_agent_request(tool: &str, sid: Option<&str>, args: Map<String, Value>) -> String {
    let mut root: Map<String, Value> = Map::new();
    let _: Option<Value> = root.insert(AGENT_KEY_TOOL.to_owned(), Value::String(tool.to_owned()));
    if let Some(id) = sid {
        let _: Option<Value> = root.insert(AGENT_KEY_SID.to_owned(), Value::String(id.to_owned()));
    }
    let _: Option<Value> = root.insert(AGENT_KEY_ARGS.to_owned(), Value::Object(args));
    Value::Object(root).to_string()
}

/// Plan and optionally execute one of the live commercial AI Pro Recipes off the UI thread on [`ConcurrentAgentHub`].
///
/// # Arguments
///
/// - `Desk` - Active GUI editor signals.
/// - `String` - Recipe goal identifier.
/// - `bool` - When `true`, returns the validated plan without mutating the live canvas.
fn run_pro_recipe(d: Desk, goal: String, dry_run: bool) {
    let (hub, before): (Arc<ConcurrentAgentHub>, HydrateSnapshot) = hydrate_hub_from_desk(d);
    let bridge: Arc<Mutex<InMemoryUiBridge>> = d.extras.ui_bridge.get_untracked();
    let v_cache: Arc<VideoWorkspaceCache> = d.extras.video_cache.get_untracked();
    let v_pool: Arc<StreamingDecoderPool> = d.extras.video_pool.get_untracked();
    let mode: ScreenMapping = d.screen_mapping();
    let sid: &str = if goal.starts_with(AGENT_VIDEO_PREFIX) {
        LIVE_VIDEO_SID
    } else {
        LIVE_PHOTO_SID
    };
    let mut plan_args: Map<String, Value> = Map::new();
    let _: Option<Value> = plan_args.insert(AGENT_KEY_GOAL.to_owned(), Value::String(goal));
    let _: Option<Value> = plan_args.insert(AGENT_KEY_VALIDATE.to_owned(), Value::Bool(true));
    let plan_req: String = encode_agent_request(AGENT_TOOL_PLAN, Some(sid), plan_args);
    let sid_owned: String = sid.to_owned();
    d.extras.agent_input.set(plan_req.clone());
    run_cancellable_job(
        d,
        i18n::t_untracked(d, i18n::L_AGENT_RUN_RECIPE),
        move |_cancel: Arc<AtomicBool>| {
            let plan_reply: String = hub.dispatch_json(&plan_req);
            if dry_run {
                let rec: bool = hub_is_recording(&hub);
                return Ok((
                    plan_reply,
                    None,
                    None,
                    None,
                    rec,
                    Vec::new(),
                    BTreeMap::new(),
                ));
            }
            let parsed: Value = from_str::<Value>(&plan_reply)
                .ok()
                .ok_or_else(|| AGENT_ERR_PARSE.to_owned())?;
            let steps: Value = parsed
                .get(AGENT_KEY_RESULT)
                .and_then(|r: &Value| r.get(AGENT_KEY_STEPS))
                .cloned()
                .unwrap_or(Value::Array(Vec::new()));
            let mut pipe_args: Map<String, Value> = Map::new();
            let _: Option<Value> = pipe_args.insert(AGENT_KEY_STEPS.to_owned(), steps);
            let pipe_req: String =
                encode_agent_request(AGENT_TOOL_PIPE, Some(&sid_owned), pipe_args);
            let exec_reply: String = hub.dispatch_json(&pipe_req);
            let (next_snap, next_video, next_ui, recording, tab_muts, rev_updates): AgentHubUpdates =
                extract_hub_updates(&hub, &bridge, &v_cache, &v_pool, mode, before);
            Ok((
                exec_reply,
                next_snap,
                next_video,
                next_ui,
                recording,
                tab_muts,
                rev_updates,
            ))
        },
        move |outcome: AgentRunOutcome| {
            let msg: (&str, &str) = if dry_run {
                AGENT_DRY_DONE
            } else {
                AGENT_EXECUTED
            };
            apply_agent_outcome(d, outcome, msg);
        },
    );
}

/// Builds one `parallel.execute` task JSON entry and metadata tuple for an open project tab.
///
/// # Arguments
///
/// - `&DocumentTab` - Open Photo or Video tab snapshot.
/// - `&'static str` - Multi-tab preset key (`"auto_tone"`, `"cinema_look"`, `"qa_audit"`).
///
/// # Returns
///
/// - `(Value, ParallelTabMeta)`: Serialized task entry for `parallel.execute` and tab metadata.
fn build_parallel_tab_task(
    tab: &DocumentTab,
    preset_key: &'static str,
) -> (Value, ParallelTabMeta) {
    let sid: String = format!("{PROJ_SID_PREFIX}{}", tab.id);
    let (tool, args, mutates): (&str, Map<String, Value>, bool) = match tab.kind {
        ProjectKind::Photo => {
            if preset_key == AGENT_MULTI_PRESET_AUDIT {
                (AGENT_TOOL_SCOPES, Map::new(), false)
            } else {
                let mut adj: Map<String, Value> = Map::new();
                if preset_key == AGENT_MULTI_PRESET_CINEMA {
                    let _: Option<Value> =
                        adj.insert(AGENT_KEY_EXPOSURE.to_owned(), Value::from(0.25));
                    let _: Option<Value> =
                        adj.insert(AGENT_KEY_CONTRAST.to_owned(), Value::from(0.20));
                    let _: Option<Value> =
                        adj.insert(AGENT_KEY_TEMPERATURE.to_owned(), Value::from(0.15));
                    let _: Option<Value> =
                        adj.insert(AGENT_KEY_SATURATION.to_owned(), Value::from(0.12));
                } else {
                    let _: Option<Value> =
                        adj.insert(AGENT_KEY_EXPOSURE.to_owned(), Value::from(0.35));
                    let _: Option<Value> =
                        adj.insert(AGENT_KEY_CONTRAST.to_owned(), Value::from(0.12));
                    let _: Option<Value> =
                        adj.insert(AGENT_KEY_VIBRANCE.to_owned(), Value::from(0.15));
                }
                let mut t_args: Map<String, Value> = Map::new();
                let _: Option<Value> =
                    t_args.insert(AGENT_KEY_ADJUSTMENTS.to_owned(), Value::Object(adj));
                (AGENT_TOOL_DEVELOP_ADJ, t_args, true)
            }
        }
        ProjectKind::Video => {
            let first_clip_id: Option<u64> =
                tab.video.as_ref().and_then(|vs: &Arc<VideoSession>| {
                    vs.get_project()
                        .get_video_tracks()
                        .iter()
                        .flat_map(|tr: &VideoTrack| tr.get_clips().iter())
                        .next()
                        .map(|c: &VideoClip| c.get_id())
                });
            if preset_key == AGENT_MULTI_PRESET_AUDIT || first_clip_id.is_none() {
                (AGENT_TOOL_SCOPES, Map::new(), false)
            } else {
                let cid: u64 = first_clip_id.unwrap_or(1);
                let mut adj: Map<String, Value> = Map::new();
                let _: Option<Value> = adj.insert(
                    AGENT_KEY_EXPOSURE.to_owned(),
                    Value::from(if preset_key == AGENT_MULTI_PRESET_CINEMA {
                        0.25
                    } else {
                        0.35
                    }),
                );
                let _: Option<Value> = adj.insert(AGENT_KEY_CONTRAST.to_owned(), Value::from(0.15));
                let mut grade_obj: Map<String, Value> = Map::new();
                let _: Option<Value> =
                    grade_obj.insert(AGENT_KEY_ADJUSTMENTS.to_owned(), Value::Object(adj));
                let mut t_args: Map<String, Value> = Map::new();
                let _: Option<Value> =
                    t_args.insert(AGENT_KEY_CLIP_ID.to_owned(), Value::from(cid));
                let _: Option<Value> =
                    t_args.insert(AGENT_KEY_GRADE.to_owned(), Value::Object(grade_obj));
                (AGENT_TOOL_VIDEO_GRADE, t_args, true)
            }
        }
    };
    let mut task_obj: Map<String, Value> = Map::new();
    let _: Option<Value> = task_obj.insert(AGENT_KEY_ID.to_owned(), Value::String(sid.clone()));
    let _: Option<Value> =
        task_obj.insert(AGENT_KEY_TOOL.to_owned(), Value::String(tool.to_owned()));
    let _: Option<Value> = task_obj.insert(AGENT_KEY_SID.to_owned(), Value::String(sid));
    let _: Option<Value> = task_obj.insert(AGENT_KEY_ARGS.to_owned(), Value::Object(args));
    (
        Value::Object(task_obj),
        (tab.id, tab.title.clone(), tab.kind, mutates),
    )
}

/// Executes the chosen AI preset across all open project tabs via [`ConcurrentAgentHub`] `jobs.submit` + `parallel.execute`.
///
/// # Arguments
///
/// - `Desk` - Active GUI editor signals.
/// - `usize` - Preset index into `AGENT_MULTI_PRESETS`.
fn run_parallel_all_tabs_ai(d: Desk, preset_idx: usize) {
    let (hub, _before): (Arc<ConcurrentAgentHub>, HydrateSnapshot) = hydrate_hub_from_desk(d);
    let idx: usize = preset_idx.min(AGENT_MULTI_PRESETS.len() - 1);
    let (preset_key, zh_lbl, en_lbl): (&'static str, &'static str, &'static str) =
        AGENT_MULTI_PRESETS[idx];
    let preset_label: String = match d.extras.locale.get_untracked() {
        StudioLocale::Zh => zh_lbl.to_owned(),
        StudioLocale::En => en_lbl.to_owned(),
    };
    let built: Vec<(Value, ParallelTabMeta)> = d.extras.tabs.with_ref(|tabs: &Vec<DocumentTab>| {
        tabs.iter()
            .map(|t: &DocumentTab| build_parallel_tab_task(t, preset_key))
            .collect()
    });
    if built.is_empty() {
        return;
    }
    let mut task_vals: Vec<Value> = Vec::with_capacity(built.len());
    let mut metas: Vec<ParallelTabMeta> = Vec::with_capacity(built.len());
    for (tv, meta) in built {
        task_vals.push(tv);
        metas.push(meta);
    }
    let mode: ScreenMapping = d.screen_mapping();
    let v_cache: Arc<VideoWorkspaceCache> = d.extras.video_cache.get_untracked();
    let v_pool: Arc<StreamingDecoderPool> = d.extras.video_pool.get_untracked();
    let active_id: u64 = d.active_tab_id();
    let _: bool = run_tab_job(
        d,
        active_id,
        i18n::t_untracked(d, AGENT_MULTI_AI_RUN),
        move |cancel: Arc<AtomicBool>| {
            if cancel.load(Ordering::Relaxed) {
                return Err(ABORT.into());
            }
            let mut par_args: Map<String, Value> = Map::new();
            let _: Option<Value> =
                par_args.insert(AGENT_KEY_TASKS.to_owned(), Value::Array(task_vals));
            let _: Option<Value> =
                par_args.insert(AGENT_KEY_CONCURRENCY.to_owned(), Value::from(8));
            let _: Option<Value> =
                par_args.insert(AGENT_KEY_ATOMIC_SESSION.to_owned(), Value::Bool(true));
            let mut submit_args: Map<String, Value> = Map::new();
            let _: Option<Value> = submit_args.insert(
                AGENT_KEY_TOOL.to_owned(),
                Value::String(AGENT_TOOL_PARALLEL_EXEC.to_owned()),
            );
            let _: Option<Value> =
                submit_args.insert(AGENT_KEY_ARGS.to_owned(), Value::Object(par_args));
            let _: Option<Value> = submit_args.insert(
                AGENT_KEY_LABEL.to_owned(),
                Value::String(preset_key.to_owned()),
            );
            let submit_resp: AgentResponse = hub.call(AgentRequest::new(
                AGENT_TOOL_JOBS_SUBMIT.to_owned(),
                None,
                Value::Object(submit_args),
            ));
            if !submit_resp.get_ok() {
                return Err(submit_resp.error().unwrap_or(AGENT_ERR_PARSE).to_owned());
            }
            let job_id: String = submit_resp
                .get_result()
                .get(AGENT_KEY_JOB_ID)
                .and_then(Value::as_str)
                .ok_or_else(|| AGENT_ERR_PARSE.to_owned())?
                .to_owned();
            let final_job_val: Value = loop {
                if cancel.load(Ordering::Relaxed) {
                    let mut c_args: Map<String, Value> = Map::new();
                    let _: Option<Value> =
                        c_args.insert(AGENT_KEY_JOB_ID.to_owned(), Value::String(job_id.clone()));
                    let _: AgentResponse = hub.call(AgentRequest::new(
                        AGENT_TOOL_JOBS_CANCEL.to_owned(),
                        None,
                        Value::Object(c_args),
                    ));
                    return Err(ABORT.into());
                }
                let mut a_args: Map<String, Value> = Map::new();
                let _: Option<Value> =
                    a_args.insert(AGENT_KEY_JOB_ID.to_owned(), Value::String(job_id.clone()));
                let _: Option<Value> =
                    a_args.insert(AGENT_KEY_TIMEOUT_MS.to_owned(), Value::from(40u64));
                let await_resp: AgentResponse = hub.call(AgentRequest::new(
                    AGENT_TOOL_JOBS_AWAIT.to_owned(),
                    None,
                    Value::Object(a_args),
                ));
                if !await_resp.get_ok() {
                    return Err(await_resp.error().unwrap_or(AGENT_ERR_PARSE).to_owned());
                }
                let done: bool = await_resp
                    .get_result()
                    .get(AGENT_KEY_COMPLETED)
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                if done {
                    break await_resp.get_result().clone();
                }
            };
            if cancel.load(Ordering::Relaxed) {
                return Err(ABORT.into());
            }
            let par_res: &Value = final_job_val
                .get(AGENT_KEY_RESULT)
                .ok_or_else(|| AGENT_ERR_PARSE.to_owned())?;
            let wall_ms: f64 = par_res
                .get(AGENT_KEY_WALL_MS)
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let sum_task_ms: f64 = par_res
                .get(AGENT_KEY_SUM_TASK_MS)
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let speedup: f64 = par_res
                .get(AGENT_KEY_SPEEDUP)
                .and_then(Value::as_f64)
                .unwrap_or(1.0)
                .max(1.0);
            let rows: Vec<Value> = par_res
                .get(AGENT_KEY_RESULTS)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let mut entries: Vec<ParallelTabEntry> = Vec::with_capacity(metas.len());
            let mut mutations: Vec<TabMutation> = Vec::with_capacity(metas.len());
            let mut completed: usize = 0;
            for (pos, (tab_id, title_text, kind, mutates)) in metas.into_iter().enumerate() {
                let row_opt: Option<&Value> = rows.get(pos);
                let ok: bool = row_opt
                    .and_then(|v: &Value| v.get(AGENT_KEY_OK))
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let elapsed_ms: f64 = row_opt
                    .and_then(|v: &Value| v.get(AGENT_KEY_ELAPSED_MS))
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                if ok {
                    completed += 1;
                }
                let sid: String = format!("{PROJ_SID_PREFIX}{tab_id}");
                let mutation: TabMutation = if ok && mutates && !cancel.load(Ordering::Relaxed) {
                    match kind {
                        ProjectKind::Photo => {
                            let snap: Option<Arc<Snapshot>> = hub
                                .with_photo_document(&sid, Clone::clone)
                                .map(|updated: Document| compose_result(updated, mode, None));
                            (tab_id, kind, snap, None)
                        }
                        ProjectKind::Video => {
                            let v_upd: Option<AgentVideoUpdate> = hub
                                .with_video_session(&sid, Clone::clone)
                                .map(|mut vs: VideoSession| {
                                    vs.attach_shared_cache(Arc::clone(&v_cache));
                                    vs.attach_stream_pool(Arc::clone(&v_pool));
                                    let t: f64 = vs.get_project().get_playhead_sec();
                                    let buf: Option<ImageBuffer> = vs
                                        .render_frame_cached_at(t)
                                        .ok()
                                        .map(|f: Arc<Rgba32FImage>| {
                                            video_studio::rgba32f_to_buffer(&f)
                                        });
                                    (vs, buf)
                                });
                            (tab_id, kind, None, v_upd)
                        }
                    }
                } else {
                    (tab_id, kind, None, None)
                };
                let summary: String = if ok {
                    if mutates {
                        preset_key.to_owned()
                    } else {
                        AGENT_SUMMARY_AUDITED.to_owned()
                    }
                } else {
                    AGENT_SUMMARY_ERR.to_owned()
                };
                entries.push(ParallelTabEntry {
                    tab_id,
                    title: title_text,
                    kind,
                    ok,
                    elapsed_ms,
                    summary,
                });
                mutations.push(mutation);
            }
            if cancel.load(Ordering::Relaxed) {
                return Err(ABORT.into());
            }
            let total: usize = entries.len();
            let rev_updates: BTreeMap<String, u64> = if hub_is_recording(&hub) {
                BTreeMap::new()
            } else {
                read_hub_revisions(&hub)
            };
            let report: ParallelRunReport = ParallelRunReport {
                preset_label,
                completed,
                total,
                wall_ms,
                sum_task_ms,
                speedup,
                entries,
            };
            Ok((report, mutations, rev_updates))
        },
        move |_tid: u64, (report, mutations, rev_updates): ParallelBatchOutcome| {
            merge_synced_revs(d, rev_updates);
            apply_tab_mutations(d, mutations, true);
            let summary: String = format!(
                "Parallel AI ({}) {}/{} · wall {:.1}ms · sum {:.1}ms · {:.2}x",
                report.preset_label,
                report.completed,
                report.total,
                report.wall_ms,
                report.sum_task_ms,
                report.speedup
            );
            let _: bool = d.extras.multi_ai_report.set(Some(report));
            d.extras.agent_output.set(summary);
            let msg: &str = i18n::t_untracked(d, AGENT_MULTI_AI_DONE);
            d.message(msg);
            show_toast(d, msg, EuvTone::Success);
        },
    );
}

/// Compare the saved AI checkpoint against the live photo document using `inspect.compare_snapshots`.
///
/// # Arguments
///
/// - `Desk` - Active GUI editor signals.
fn run_agent_qa_compare(d: Desk) {
    let Some(live_snap) = d.shot.try_get_untracked() else {
        return;
    };
    let ref_doc: Document = d
        .extras
        .agent_checkpoint
        .get_untracked()
        .map_or_else(|| live_snap.doc.clone(), |cp: Arc<Document>| (*cp).clone());
    let live_doc: Document = live_snap.doc.clone();
    run_cancellable_job(
        d,
        i18n::t_untracked(d, i18n::L_AGENT_RUN_QA),
        move |_cancel: Arc<AtomicBool>| {
            let hub: ConcurrentAgentHub = ConcurrentAgentHub::new();
            hub.attach_photo(CP_REF_SID.to_owned(), ref_doc);
            hub.attach_photo(LIVE_PHOTO_SID.to_owned(), live_doc);
            let mut cmp_args: Map<String, Value> = Map::new();
            let _: Option<Value> = cmp_args.insert(
                AGENT_KEY_SRC_SID.to_owned(),
                Value::String(CP_REF_SID.to_owned()),
            );
            let _: Option<Value> = cmp_args.insert(
                AGENT_KEY_DST_SID.to_owned(),
                Value::String(LIVE_PHOTO_SID.to_owned()),
            );
            let req: String =
                encode_agent_request(AGENT_TOOL_COMPARE, Some(LIVE_PHOTO_SID), cmp_args);
            let reply: String = hub.dispatch_json(&req);
            let parsed: Value = from_str::<Value>(&reply)
                .ok()
                .ok_or_else(|| AGENT_ERR_PARSE.to_owned())?;
            let res: &Value = parsed
                .get(AGENT_KEY_RESULT)
                .ok_or_else(|| AGENT_ERR_PARSE.to_owned())?;
            let psnr_inf: bool = res
                .get(AGENT_KEY_PSNR_INF)
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let psnr: f64 = res
                .get(AGENT_KEY_PSNR)
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let ssim: f64 = res
                .get(AGENT_KEY_SSIM)
                .and_then(Value::as_f64)
                .unwrap_or(1.0);
            let de2000: f64 = res
                .get(AGENT_KEY_DE2000)
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let badge: String = if psnr_inf {
                format!("PSNR ∞ dB · SSIM {ssim:.4} · ΔE2000 {de2000:.2}")
            } else {
                format!("PSNR {psnr:.1} dB · SSIM {ssim:.4} · ΔE2000 {de2000:.2}")
            };
            Ok((badge, reply))
        },
        move |(badge, reply): (String, String)| {
            let _: bool = d.extras.agent_qa_badge.set(Some(badge));
            let preview: String = reply.chars().take(1200).collect();
            d.extras.agent_output.set(preview);
            d.message(i18n::t_untracked(d, AGENT_QA_DONE));
        },
    );
}

/// Renders the interactive AI Agent Console panel inside the Studio inspector backed by [`ConcurrentAgentHub`].
///
/// # Arguments
///
/// - `Desk` - Active GUI editor signals.
///
/// # Returns
///
/// - `Vec<NodeId>`: Live UI bridge card, parallel multi-tab hub runner, Action Macros toolbar, searchable tool catalog, live Pro Recipes, checkpoint QA, and JSON executor.
pub(crate) fn agent_workspace_panel(d: Desk) -> Vec<NodeId> {
    let loc: StudioLocale = d.extras.locale.get();
    let total_tools: usize = ToolCatalog::all().len();
    let live_recipes: Arc<Vec<String>> = Arc::new(live_recipe_goals());
    let total_recipes: usize = live_recipes.len().max(1);
    let subtitle: String = match loc {
        StudioLocale::Zh => {
            format!("{total_tools} 工具 · {total_recipes} 方案 · MCP 2025-03-26 · 并发 Hub")
        }
        StudioLocale::En => {
            format!("{total_tools} Tools · {total_recipes} Recipes · MCP 2025 · Live Hub")
        }
    };
    let recipes_hdr: String = match loc {
        StudioLocale::Zh => format!("{total_recipes} 套商业级 AI 方案  /  PRO RECIPES"),
        StudioLocale::En => format!("{total_recipes} PRO AI RECIPES"),
    };
    let bridge_card: NodeId = dynamic(move || {
        let cur_loc: StudioLocale = d.extras.locale.get();
        let badge: Option<String> = d.extras.ui_bridge_badge.get();
        let mut nodes: Vec<NodeId> = vec![equal_row(vec![
            button(i18n::tr(cur_loc, AGENT_BRIDGE_TEST), true, move || {
                let reply: String = dispatch_live_json(d, AGENT_JSON_BRIDGE_TEST);
                let preview: String = reply.chars().take(1200).collect();
                d.extras.agent_output.set(preview);
                d.message(i18n::t_untracked(d, AGENT_BRIDGE_SYNCED));
            }),
            button(i18n::tr(cur_loc, AGENT_BRIDGE_SYNC), false, move || {
                let req: String = encode_agent_request(AGENT_TOOL_UI_GET, None, Map::new());
                let reply: String = dispatch_live_json(d, &req);
                let shared: Arc<Mutex<InMemoryUiBridge>> = d.extras.ui_bridge.get_untracked();
                let st: UiViewState = lock_bridge(&shared).get_state().clone();
                let _: bool = d.extras.ui_bridge_badge.set(Some(format_bridge_badge(&st)));
                let preview: String = reply.chars().take(1200).collect();
                d.extras.agent_output.set(preview);
                d.message(i18n::t_untracked(d, AGENT_BRIDGE_SYNCED));
            }),
        ])];
        if let Some(text) = badge {
            nodes.push(title(&text));
        }
        nodes
    });
    let multi_ai_card: NodeId = dynamic(move || {
        let cur_loc: StudioLocale = d.extras.locale.get();
        let p_idx: usize = d
            .extras
            .multi_ai_preset
            .get()
            .min(AGENT_MULTI_PRESETS.len() - 1);
        let tab_count: usize = d.extras.tabs.with_ref(Vec::len);
        let report_opt: Option<ParallelRunReport> = d.extras.multi_ai_report.get();
        let mut preset_btns: Vec<NodeId> = Vec::with_capacity(AGENT_MULTI_PRESETS.len());
        for (i, (_, zh, en)) in AGENT_MULTI_PRESETS.iter().enumerate() {
            let txt: &str = match cur_loc {
                StudioLocale::Zh => zh,
                StudioLocale::En => en,
            };
            preset_btns.push(button(txt, i == p_idx, move || {
                let _: bool = d.extras.multi_ai_preset.set(i);
            }));
        }
        let mut nodes: Vec<NodeId> = vec![
            equal_row(preset_btns),
            button(i18n::tr(cur_loc, AGENT_MULTI_AI_RUN), true, move || {
                run_parallel_all_tabs_ai(d, d.extras.multi_ai_preset.get_untracked());
            }),
            label(&match cur_loc {
                StudioLocale::Zh => format!("已同步 {tab_count} 个项目会话 (proj-*)"),
                StudioLocale::En => format!("{tab_count} open project sessions hydrated (proj-*)"),
            }),
        ];
        if let Some(rep) = report_opt {
            let header: String = format!(
                "{}/{} · {:.1}ms wall / {:.1}ms sum · {:.2}x",
                rep.completed, rep.total, rep.wall_ms, rep.sum_task_ms, rep.speedup
            );
            nodes.push(title(&header));
            for entry in rep.entries {
                let tag: &str = if entry.ok { "✓" } else { "✕" };
                let kind_lbl: &str = match entry.kind {
                    ProjectKind::Photo => AGENT_KIND_PHOTO,
                    ProjectKind::Video => AGENT_KIND_VIDEO,
                };
                let loc_title: String = shell::localize_tab_title(&entry.title, cur_loc);
                nodes.push(label(&format!(
                    "{tag} proj-{} · {loc_title} ({kind_lbl}) · {:.1}ms · {}",
                    entry.tab_id, entry.elapsed_ms, entry.summary
                )));
            }
        }
        nodes
    });
    let macro_card: NodeId = dynamic(move || {
        let cur_loc: StudioLocale = d.extras.locale.get();
        let is_rec: bool = d.extras.macro_recording.get();
        let mut nodes: Vec<NodeId> = vec![equal_row(vec![
            button(i18n::tr(cur_loc, AGENT_MACRO_REC), is_rec, move || {
                let name: String = d.extras.macro_name.get_untracked();
                let mut args: Map<String, Value> = Map::new();
                let _: Option<Value> = args.insert(AGENT_KEY_NAME.to_owned(), Value::String(name));
                let _: Option<Value> =
                    args.insert(AGENT_KEY_OVERWRITE.to_owned(), Value::Bool(true));
                let req: String =
                    encode_agent_request(AGENT_TOOL_MACRO_START, Some(LIVE_PHOTO_SID), args);
                let reply: String = dispatch_live_json(d, &req);
                apply_macro_reply(d, reply, AGENT_MACRO_REC_ON);
            }),
            button(i18n::tr(cur_loc, AGENT_MACRO_STOP), false, move || {
                let mut args: Map<String, Value> = Map::new();
                let _: Option<Value> = args.insert(AGENT_KEY_SAVE.to_owned(), Value::Bool(true));
                let req: String = encode_agent_request(AGENT_TOOL_MACRO_STOP, None, args);
                let reply: String = dispatch_live_json(d, &req);
                apply_macro_reply(d, reply, AGENT_MACRO_SAVED);
            }),
            button(i18n::tr(cur_loc, AGENT_MACRO_PLAY), false, move || {
                let name: String = d.extras.macro_name.get_untracked();
                let mut args: Map<String, Value> = Map::new();
                let _: Option<Value> = args.insert(AGENT_KEY_NAME.to_owned(), Value::String(name));
                let req: String =
                    encode_agent_request(AGENT_TOOL_MACRO_PLAY, Some(LIVE_PHOTO_SID), args);
                let reply: String = dispatch_live_json(d, &req);
                apply_macro_reply(d, reply, AGENT_MACRO_REPLAYED);
            }),
        ])];
        if is_rec {
            nodes.push(label(i18n::tr(cur_loc, AGENT_MACRO_REC_ON)));
        }
        nodes
    });
    let recipes_arc: Arc<Vec<String>> = Arc::clone(&live_recipes);
    let recipe_card: NodeId = dynamic(move || {
        let cur_loc: StudioLocale = d.extras.locale.get();
        let count: usize = recipes_arc.len().max(1);
        let idx: usize = d.extras.agent_recipe.get().min(count - 1);
        let dry: bool = d.extras.agent_dry_run.get();
        let goal: String = recipes_arc
            .get(idx)
            .cloned()
            .unwrap_or_else(|| AGENT_RECIPE_LABELS[0].0.to_owned());
        let caption: String = recipe_caption(&goal, cur_loc);
        let run_goal: String = goal.clone();
        vec![
            row(vec![
                button("◀", false, move || {
                    let prev: usize = if idx == 0 { count - 1 } else { idx - 1 };
                    let _: bool = d.extras.agent_recipe.set(prev);
                }),
                title(&format!("{}/{count} · {caption}", idx + 1)),
                spacer(),
                button("▶", false, move || {
                    let next: usize = (idx + 1) % count;
                    let _: bool = d.extras.agent_recipe.set(next);
                }),
            ]),
            label(&goal),
            equal_row(vec![
                button(i18n::tr(cur_loc, i18n::L_AGENT_DRY_RUN), dry, move || {
                    let next: bool = !d.extras.agent_dry_run.get_untracked();
                    let _: bool = d.extras.agent_dry_run.set(next);
                }),
                button(
                    i18n::tr(cur_loc, i18n::L_AGENT_RUN_RECIPE),
                    true,
                    move || {
                        run_pro_recipe(d, run_goal.clone(), d.extras.agent_dry_run.get_untracked());
                    },
                ),
            ]),
        ]
    });
    let qa_card: NodeId = dynamic(move || {
        let cur_loc: StudioLocale = d.extras.locale.get();
        let has_cp: bool = d.extras.agent_checkpoint.get().is_some();
        let badge: Option<String> = d.extras.agent_qa_badge.get();
        let mut items: Vec<NodeId> = vec![equal_row(vec![
            button(
                i18n::tr(cur_loc, i18n::L_AGENT_SAVE_CP),
                has_cp,
                move || {
                    if let Some(snap) = d.shot.try_get_untracked() {
                        let _: bool = d
                            .extras
                            .agent_checkpoint
                            .set(Some(Arc::new(snap.doc.clone())));
                        d.message(i18n::t_untracked(d, AGENT_CP_SAVED));
                    }
                },
            ),
            button(
                i18n::tr(cur_loc, i18n::L_AGENT_RESTORE_CP),
                false,
                move || {
                    if let Some(cp) = d.extras.agent_checkpoint.get_untracked() {
                        let mode: ScreenMapping = d.screen_mapping();
                        let snap: Arc<Snapshot> = compose_result((*cp).clone(), mode, None);
                        d.accept(snap, false);
                        d.message(i18n::t_untracked(d, AGENT_CP_RESTORED));
                    } else {
                        d.message(i18n::t_untracked(d, AGENT_CP_EMPTY));
                    }
                },
            ),
            button(i18n::tr(cur_loc, i18n::L_AGENT_RUN_QA), false, move || {
                run_agent_qa_compare(d);
            }),
        ])];
        if let Some(text) = badge {
            items.push(title(&text));
        }
        items
    });
    let tool_list: NodeId = dynamic(move || {
        let query: String = d.extras.agent_search.get().trim().to_ascii_lowercase();
        let cat_idx: usize = d.extras.agent_category.get().min(CAT_KEYS.len() - 1);
        let key: &str = CAT_KEYS[cat_idx];
        let all: Vec<ToolDefinition> = ToolCatalog::all();
        let filtered: Vec<ToolDefinition> = all
            .into_iter()
            .filter(|def: &ToolDefinition| {
                if !query.is_empty() {
                    def.get_name().to_ascii_lowercase().contains(&query)
                        || def.get_description().to_ascii_lowercase().contains(&query)
                        || def.get_category().to_ascii_lowercase().contains(&query)
                } else {
                    def.get_category() == key || (cat_idx == 0 && def.get_category() == CAT_SESSION)
                }
            })
            .collect();
        let mut items: Vec<NodeId> =
            vec![label(&format!("{} / {total_tools} tools", filtered.len()))];
        for def in filtered.into_iter().take(24) {
            let name: String = def.get_name().clone();
            let desc: String = def.get_description().clone();
            let seed: String =
                format!(r#"{{"tool":"{name}","session_id":"{LIVE_PHOTO_SID}","args":{{}}}}"#);
            items.push(row(vec![
                button(&name, false, move || {
                    d.extras.agent_input.set(seed.clone());
                }),
                spacer(),
            ]));
            items.push(label(&desc));
        }
        items
    });
    let output_box: NodeId = Context::current()
        .reactive_text(label_style(11.5, readout_fg(theme())), move || {
            d.extras.agent_output.get()
        });
    Context::current().bind_style(output_box, move || {
        label_style(11.5, readout_fg(live_theme()))
    });
    vec![
        title(i18n::tr(loc, AGENT_TITLE)),
        label(&subtitle),
        equal_row(vec![
            button(i18n::tr(loc, AGENT_BACK), false, move || {
                d.extras.workspace.set(WorkspaceMode::Photo);
            }),
            button(i18n::tr(loc, AGENT_SHOW_SCHEMA), false, move || {
                let count: usize = ToolCatalog::all().len();
                let summary: String = format!(
                    "Catalog ready: {count} tools · {total_recipes} recipes (MCP 2025-03-26)"
                );
                d.extras.agent_output.set(summary);
            }),
        ]),
        title(i18n::tr(loc, AGENT_BRIDGE_HDR)),
        bridge_card,
        title(i18n::tr(loc, AGENT_MULTI_AI_HDR)),
        multi_ai_card,
        title(i18n::tr(loc, AGENT_MACROS_HDR)),
        macro_card,
        title(&recipes_hdr),
        recipe_card,
        title(i18n::tr(loc, AGENT_QA_HDR)),
        qa_card,
        equal_row(vec![
            button(i18n::tr(loc, AGENT_PRESET_AUDIT), false, move || {
                run_console_request(d, AGENT_JSON_AUDIT.to_owned());
            }),
            button(i18n::tr(loc, AGENT_PRESET_CINEMA), false, move || {
                run_console_request(d, AGENT_JSON_CINEMA.to_owned());
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, AGENT_PRESET_ASTRO), false, move || {
                run_console_request(d, AGENT_JSON_ASTRO.to_owned());
            }),
            button(i18n::tr(loc, AGENT_PRESET_VIDEO), false, move || {
                d.extras.workspace.set(WorkspaceMode::VideoStudio);
                run_console_request(d, AGENT_JSON_VIDEO.to_owned());
            }),
        ]),
        field(d.extras.agent_input, i18n::tr(loc, AGENT_INPUT_HINT)),
        button(i18n::tr(loc, AGENT_RUN), true, move || {
            let payload: String = d.extras.agent_input.get_untracked();
            run_console_request(d, payload);
        }),
        output_box,
        title(i18n::tr(loc, AGENT_CATALOG_HDR)),
        field(d.extras.agent_search, i18n::tr(loc, AGENT_SEARCH_HINT)),
        button(i18n::tr(loc, i18n::L_AGENT_SEARCH), false, move || {
            let kw: String = d.extras.agent_search.get_untracked();
            let mut s_args: Map<String, Value> = Map::new();
            let _: Option<Value> = s_args.insert(AGENT_KEY_KEYWORD.to_owned(), Value::String(kw));
            let _: Option<Value> = s_args.insert(AGENT_KEY_LIMIT.to_owned(), Value::from(24));
            let req: String = encode_agent_request(AGENT_TOOL_SEARCH, None, s_args);
            run_console_request(d, req);
        }),
        tabs(
            match loc {
                StudioLocale::Zh => &AGENT_CATS,
                StudioLocale::En => &AGENT_CATS_EN,
            },
            d.extras.agent_category,
        ),
        tool_list,
    ]
}
