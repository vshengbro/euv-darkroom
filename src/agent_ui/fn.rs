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

/// Locks Studio's persistent [`AgentEngine`] without panicking on lock poisoning.
///
/// # Arguments
///
/// - `&Arc<Mutex<AgentEngine>>` - Shared engine mutex handle.
///
/// # Returns
///
/// - `MutexGuard<'_, AgentEngine>`: Guard granting exclusive access to the engine.
fn lock_engine(engine: &Arc<Mutex<AgentEngine>>) -> MutexGuard<'_, AgentEngine> {
    match engine.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// Creates a paired persistent [`InMemoryUiBridge`] and [`AgentEngine`] connected via [`StudioUiBridge`].
///
/// # Returns
///
/// - `(Arc<Mutex<InMemoryUiBridge>>, Arc<Mutex<AgentEngine>>)`: Connected bridge and persistent engine.
pub(crate) fn create_live_engine_pair() -> (Arc<Mutex<InMemoryUiBridge>>, Arc<Mutex<AgentEngine>>) {
    let bridge: Arc<Mutex<InMemoryUiBridge>> = Arc::new(Mutex::new(InMemoryUiBridge::new()));
    let mut engine: AgentEngine = AgentEngine::new();
    engine.set_ui_bridge(Box::new(StudioUiBridge::new(bridge.clone())));
    (bridge, Arc::new(Mutex::new(engine)))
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
                let _: bool = d.extras.workspace.set_if_changed(WorkspaceMode::Scopes);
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
/// - `&AgentEngine` - Engine holding the UI bridge event queue.
/// - `u64` - Highest event sequence observed before tool execution.
///
/// # Returns
///
/// - `Option<UiBridgeDelta>`: Target view state and `[view, panel, tool, comparison]` mask when any UI event occurred.
fn collect_ui_bridge_delta(engine: &AgentEngine, prev_seq: u64) -> Option<UiBridgeDelta> {
    let mut mask: [bool; 4] = [false; 4];
    for ev in engine.peek_ui_events() {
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
        Some((engine.ui_bridge_state(), mask))
    } else {
        None
    }
}

/// Remove a closed tab's `proj-{tab_id}` session from Studio's persistent [`AgentEngine`].
///
/// # Arguments
///
/// - `Desk` - Active Studio signals.
/// - `u64` - Closed `DocumentTab::id`.
pub(crate) fn remove_tab_session(d: Desk, tab_id: u64) {
    let shared: Arc<Mutex<AgentEngine>> = d.extras.agent_engine.get_untracked();
    let mut engine: MutexGuard<'_, AgentEngine> = lock_engine(&shared);
    let sid: String = format!("{PROJ_SID_PREFIX}{tab_id}");
    let _: Option<SessionEntry> = engine.get_mut_sessions().remove(&sid);
}

/// Hydrates Studio's persistent [`AgentEngine`] in-place across all open project tabs (`proj-{id}` + live aliases).
///
/// # Arguments
///
/// - `Desk` - Active Studio signals.
/// - `&mut AgentEngine` - Persistent engine guard.
///
/// # Returns
///
/// - `HydrateSnapshot`: Live revisions, UI event sequence, and per-tab revisions before dispatch.
fn hydrate_engine_from_desk(d: Desk, engine: &mut AgentEngine) -> HydrateSnapshot {
    d.sync_active_tab();
    let prev_active: Option<String> = engine.active_session().map(str::to_owned);
    if let Some(snap) = d.shot.try_get_untracked() {
        let same_snap: bool = d
            .extras
            .hydrated_photo_snap
            .get_untracked()
            .and_then(|w: Weak<Snapshot>| w.upgrade())
            .is_some_and(|prev: Arc<Snapshot>| Arc::ptr_eq(&prev, &snap));
        let updated_in_place: bool = if let Some(entry) =
            engine.get_mut_sessions().get_mut(LIVE_PHOTO_SID)
            && let SessionPayload::Photo(slot) = entry.get_mut_payload()
        {
            if !same_snap {
                *slot = snap.doc.clone();
                let _: u64 = entry.bump_revision();
            }
            true
        } else {
            false
        };
        if !updated_in_place {
            engine.attach_photo(LIVE_PHOTO_SID.to_owned(), snap.doc.clone());
        }
        if !same_snap || !updated_in_place {
            let _: bool = d
                .extras
                .hydrated_photo_snap
                .set(Some(Arc::downgrade(&snap)));
        }
    }
    let vs: VideoSession = d.extras.video.get_untracked();
    let video_in_place: bool = if let Some(entry) =
        engine.get_mut_sessions().get_mut(LIVE_VIDEO_SID)
        && let SessionPayload::Video(slot) = entry.get_mut_payload()
    {
        let video_changed: bool = slot.get_revision() != vs.get_revision()
            || slot.get_cache_epoch() != vs.get_cache_epoch()
            || slot.get_project() != vs.get_project();
        if video_changed {
            **slot = vs.clone();
            let _: u64 = entry.bump_revision();
        }
        true
    } else {
        false
    };
    if !video_in_place {
        engine.attach_video(LIVE_VIDEO_SID.to_owned(), vs);
    }
    let open_tabs: Vec<DocumentTab> = d
        .extras
        .tabs
        .with_ref(|tabs: &Vec<DocumentTab>| tabs.clone());
    let mut tab_revs: BTreeMap<u64, (ProjectKind, u64)> = BTreeMap::new();
    let mut tab_snaps: BTreeMap<u64, Weak<Snapshot>> = d.extras.hydrated_tab_snaps.get_untracked();
    let mut tab_snaps_dirty: bool = false;
    for tab in open_tabs {
        let sid: String = format!("{PROJ_SID_PREFIX}{}", tab.id);
        match tab.kind {
            ProjectKind::Photo => {
                let same_tab: bool = tab_snaps
                    .get(&tab.id)
                    .and_then(Weak::upgrade)
                    .is_some_and(|prev: Arc<Snapshot>| Arc::ptr_eq(&prev, &tab.snapshot));
                let in_place: bool = if let Some(entry) = engine.get_mut_sessions().get_mut(&sid)
                    && let SessionPayload::Photo(slot) = entry.get_mut_payload()
                {
                    if !same_tab {
                        *slot = tab.snapshot.doc.clone();
                        let _: u64 = entry.bump_revision();
                    }
                    true
                } else {
                    false
                };
                if !in_place {
                    engine.attach_photo(sid.clone(), tab.snapshot.doc.clone());
                }
                if !same_tab || !in_place {
                    let _: Option<Weak<Snapshot>> =
                        tab_snaps.insert(tab.id, Arc::downgrade(&tab.snapshot));
                    tab_snaps_dirty = true;
                }
            }
            ProjectKind::Video => {
                if let Some(tvs) = tab.video {
                    let in_place: bool = if let Some(entry) =
                        engine.get_mut_sessions().get_mut(&sid)
                        && let SessionPayload::Video(slot) = entry.get_mut_payload()
                    {
                        let changed: bool = slot.get_revision() != tvs.get_revision()
                            || slot.get_cache_epoch() != tvs.get_cache_epoch()
                            || slot.get_project() != tvs.get_project();
                        if changed {
                            **slot = tvs.clone();
                            let _: u64 = entry.bump_revision();
                        }
                        true
                    } else {
                        false
                    };
                    if !in_place {
                        engine.attach_video(sid.clone(), tvs);
                    }
                }
            }
        }
        let rev: u64 = engine
            .get_sessions()
            .get(&sid)
            .map_or(0, |e: &SessionEntry| e.get_revision());
        let _: Option<(ProjectKind, u64)> = tab_revs.insert(tab.id, (tab.kind, rev));
    }
    if tab_snaps_dirty {
        let _: bool = d.extras.hydrated_tab_snaps.set(tab_snaps);
    }
    let keep_custom: bool = prev_active.as_deref().is_some_and(|sid: &str| {
        sid != LIVE_PHOTO_SID
            && sid != LIVE_VIDEO_SID
            && !sid.starts_with(PROJ_SID_PREFIX)
            && engine.get_sessions().contains_key(sid)
    });
    if keep_custom {
        engine.set_active_session(prev_active);
    } else {
        let preferred: &str = if d.extras.workspace.get_untracked() == WorkspaceMode::VideoStudio {
            LIVE_VIDEO_SID
        } else {
            LIVE_PHOTO_SID
        };
        engine.set_active_session(Some(preferred.to_owned()));
    }
    let cur_ui: UiViewState = engine.ui_bridge_state();
    let gui_ui: UiViewState = desk_to_ui_view_state(d, &cur_ui);
    if ui_state_differs(&gui_ui, &cur_ui) {
        engine.sync_external_ui_state(gui_ui);
    }
    let photo_rev: u64 = engine
        .get_sessions()
        .get(LIVE_PHOTO_SID)
        .map_or(0, |e: &SessionEntry| e.get_revision());
    let video_rev: u64 = engine
        .get_sessions()
        .get(LIVE_VIDEO_SID)
        .map_or(0, |e: &SessionEntry| e.get_revision());
    let last_event_seq: u64 = engine
        .peek_ui_events()
        .last()
        .map_or(0, |ev: &UiBridgeEvent| ev.get_seq());
    (photo_rev, video_rev, last_event_seq, tab_revs)
}

/// Apply collected per-tab session mutations back into `Desk` with optional ABA-safe anchor refresh.
///
/// # Arguments
///
/// - `Desk` - Mounted GUI editor signals.
/// - `Vec<TabMutation>` - Mutated project tab payloads to install.
/// - `bool` - `true` when mutations originated from Studio's persistent `AgentEngine`, `false` for detached worker runs.
fn apply_tab_mutations(d: Desk, mutations: Vec<TabMutation>, mark_hydrated: bool) {
    if mutations.is_empty() {
        return;
    }
    let active_id: u64 = d.active_tab_id();
    let mut snap_map: BTreeMap<u64, Weak<Snapshot>> = d.extras.hydrated_tab_snaps.get_untracked();
    let mut updated_snaps: bool = false;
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
                    d.apply_tab_video(tid, vs, buf);
                }
            }
        }
    }
    if updated_snaps {
        let _: bool = d.extras.hydrated_tab_snaps.set(snap_map);
    }
}

/// Commits any document, video, per-tab, selective UI bridge, and macro mutations back into the live GUI `Desk`.
///
/// # Arguments
///
/// - `Desk` - Mounted GUI editor signals.
/// - `&mut AgentEngine` - Engine after tool execution.
/// - `HydrateSnapshot` - Revisions and UI event sequence recorded before execution.
fn sync_back_from_engine(d: Desk, engine: &mut AgentEngine, before: HydrateSnapshot) {
    let mode: ScreenMapping = d.screen_mapping();
    let (next_snap, next_video, next_ui, recording, tab_muts): AgentEngineUpdates =
        extract_engine_updates(engine, mode, before);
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
    if let Some((vs, buf)) = next_video {
        if let Some(frame_buf) = buf {
            d.extras.video_frame.set(Some(frame_buf));
        }
        d.extras.video.set(vs);
        d.sync_active_tab();
    }
    apply_tab_mutations(d, tab_muts, true);
    if let Some((after_ui, mask)) = next_ui {
        apply_ui_state_to_desk(d, &after_ui, mask);
    }
    let _: bool = d.extras.macro_recording.set_if_changed(recording);
}

/// Executes an `AgentRequest` JSON payload live against the mounted GUI `Desk`.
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
    let shared: Arc<Mutex<AgentEngine>> = d.extras.agent_engine.get_untracked();
    let mut engine: MutexGuard<'_, AgentEngine> = lock_engine(&shared);
    let before: HydrateSnapshot = hydrate_engine_from_desk(d, &mut engine);
    let reply: String = engine.dispatch_json(request_json);
    sync_back_from_engine(d, &mut engine, before);
    reply
}

/// Executes an MCP JSON-RPC 2.0 line live against the mounted GUI `Desk`.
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
    let shared: Arc<Mutex<AgentEngine>> = d.extras.agent_engine.get_untracked();
    let mut engine: MutexGuard<'_, AgentEngine> = lock_engine(&shared);
    let before: HydrateSnapshot = hydrate_engine_from_desk(d, &mut engine);
    let reply: Option<String> = McpServer::handle_line(&mut engine, line);
    sync_back_from_engine(d, &mut engine, before);
    reply
}

/// Collect photo, video, selective UI bridge, and macro mutations from an executed [`AgentEngine`] without removing sessions.
///
/// # Arguments
///
/// - `&mut AgentEngine` - Engine after execution.
/// - `ScreenMapping` - Active photo screen mapping mode.
/// - `HydrateSnapshot` - Revisions and UI event sequence captured before execution.
///
/// # Returns
///
/// - `AgentEngineUpdates`: Updated photo, video, UI bridge, and recording states.
fn extract_engine_updates(
    engine: &mut AgentEngine,
    mode: ScreenMapping,
    before: HydrateSnapshot,
) -> AgentEngineUpdates {
    let (prev_photo_rev, prev_video_rev, prev_event_seq, tab_revs): HydrateSnapshot = before;
    let photo_changed: bool = engine
        .get_sessions()
        .get(LIVE_PHOTO_SID)
        .is_some_and(|e: &SessionEntry| e.get_revision() != prev_photo_rev);
    let next_snap: Option<Arc<Snapshot>> = if photo_changed {
        engine
            .photo_document(LIVE_PHOTO_SID)
            .cloned()
            .map(|doc: Document| compose_result(doc, mode, None))
    } else {
        None
    };
    let video_changed: bool = engine
        .get_sessions()
        .get(LIVE_VIDEO_SID)
        .is_some_and(|e: &SessionEntry| e.get_revision() != prev_video_rev);
    let next_video: Option<AgentVideoUpdate> = if video_changed {
        engine
            .video_session(LIVE_VIDEO_SID)
            .cloned()
            .map(|mut vs: VideoSession| {
                let t: f64 = vs.get_project().get_playhead_sec();
                let buf: Option<ImageBuffer> = vs
                    .render_frame_at(t)
                    .ok()
                    .map(|f: Rgba32FImage| video_studio::rgba32f_to_buffer(&f));
                (vs, buf)
            })
    } else {
        None
    };
    let mut tab_muts: Vec<TabMutation> = Vec::new();
    for (tid, (kind, prev_rev)) in tab_revs {
        let sid: String = format!("{PROJ_SID_PREFIX}{tid}");
        let changed: bool = engine
            .get_sessions()
            .get(&sid)
            .is_some_and(|e: &SessionEntry| e.get_revision() != prev_rev);
        if !changed {
            continue;
        }
        match kind {
            ProjectKind::Photo => {
                if let Some(doc) = engine.photo_document(&sid).cloned() {
                    let snap: Arc<Snapshot> = compose_result(doc, mode, None);
                    tab_muts.push((tid, kind, Some(snap), None));
                }
            }
            ProjectKind::Video => {
                if let Some(mut vs) = engine.video_session(&sid).cloned() {
                    let t: f64 = vs.get_project().get_playhead_sec();
                    let buf: Option<ImageBuffer> = vs
                        .render_frame_at(t)
                        .ok()
                        .map(|f: Rgba32FImage| video_studio::rgba32f_to_buffer(&f));
                    tab_muts.push((tid, kind, None, Some((vs, buf))));
                }
            }
        }
    }
    let ui_update: Option<UiBridgeDelta> = collect_ui_bridge_delta(engine, prev_event_seq);
    let recording: bool = engine.active_recording().is_some();
    (next_snap, next_video, ui_update, recording, tab_muts)
}

/// Applies the completed background agent outcome back onto Studio's live GUI signals.
///
/// # Arguments
///
/// - `Desk` - Active Studio signals.
/// - `AgentRunOutcome` - Worker output tuple.
/// - `(&'static str, &'static str)` - Bilingual completion status message.
fn apply_agent_outcome(d: Desk, outcome: AgentRunOutcome, msg: (&'static str, &'static str)) {
    let (reply, next_snap, next_video, next_ui, recording, tab_muts): AgentRunOutcome = outcome;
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
    if let Some((vs, buf)) = next_video {
        if let Some(frame_buf) = buf {
            d.extras.video_frame.set(Some(frame_buf));
        }
        d.extras.video.set(vs);
        d.sync_active_tab();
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

/// Executes a JSON payload from the interactive Agent Console off the UI thread with cancel support.
///
/// # Arguments
///
/// - `Desk` - Active GUI editor signals.
/// - `String` - JSON request string.
fn run_console_request(d: Desk, payload: String) {
    d.extras.agent_input.set(payload.clone());
    let shared: Arc<Mutex<AgentEngine>> = d.extras.agent_engine.get_untracked();
    let before: HydrateSnapshot = {
        let mut engine: MutexGuard<'_, AgentEngine> = lock_engine(&shared);
        hydrate_engine_from_desk(d, &mut engine)
    };
    let mode: ScreenMapping = d.screen_mapping();
    run_cancellable_job(
        d,
        i18n::t_untracked(d, AGENT_RUN),
        move |_cancel: Arc<AtomicBool>| {
            let mut engine: MutexGuard<'_, AgentEngine> = lock_engine(&shared);
            let reply: String = engine.dispatch_json(&payload);
            let (next_snap, next_video, next_ui, recording, tab_muts): AgentEngineUpdates =
                extract_engine_updates(&mut engine, mode, before);
            Ok((reply, next_snap, next_video, next_ui, recording, tab_muts))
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

/// Plan and optionally execute one of the 19 commercial AI Pro Recipes off the UI thread.
///
/// # Arguments
///
/// - `Desk` - Active GUI editor signals.
/// - `&'static str` - Recipe goal identifier.
/// - `bool` - When `true`, returns the validated plan without mutating the live canvas.
fn run_pro_recipe(d: Desk, goal: &'static str, dry_run: bool) {
    let shared: Arc<Mutex<AgentEngine>> = d.extras.agent_engine.get_untracked();
    let before: HydrateSnapshot = {
        let mut engine: MutexGuard<'_, AgentEngine> = lock_engine(&shared);
        hydrate_engine_from_desk(d, &mut engine)
    };
    let mode: ScreenMapping = d.screen_mapping();
    let sid: &str = if goal.starts_with(AGENT_VIDEO_PREFIX) {
        LIVE_VIDEO_SID
    } else {
        LIVE_PHOTO_SID
    };
    let mut plan_args: Map<String, Value> = Map::new();
    let _: Option<Value> =
        plan_args.insert(AGENT_KEY_GOAL.to_owned(), Value::String(goal.to_owned()));
    let _: Option<Value> = plan_args.insert(AGENT_KEY_VALIDATE.to_owned(), Value::Bool(true));
    let plan_req: String = encode_agent_request(AGENT_TOOL_PLAN, Some(sid), plan_args);
    d.extras.agent_input.set(plan_req.clone());
    run_cancellable_job(
        d,
        i18n::t_untracked(d, i18n::L_AGENT_RUN_RECIPE),
        move |_cancel: Arc<AtomicBool>| {
            let mut engine: MutexGuard<'_, AgentEngine> = lock_engine(&shared);
            let plan_reply: String = engine.dispatch_json(&plan_req);
            if dry_run {
                let rec: bool = engine.active_recording().is_some();
                return Ok((plan_reply, None, None, None, rec, Vec::new()));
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
            let pipe_req: String = encode_agent_request(AGENT_TOOL_PIPE, Some(sid), pipe_args);
            let exec_reply: String = engine.dispatch_json(&pipe_req);
            let (next_snap, next_video, next_ui, recording, tab_muts): AgentEngineUpdates =
                extract_engine_updates(&mut engine, mode, before);
            Ok((
                exec_reply, next_snap, next_video, next_ui, recording, tab_muts,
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

/// Execute one detached project tab's AI operation on its own isolated [`AgentEngine`] instance.
///
/// # Arguments
///
/// - `ParallelTabWorkItem` - Detached tab payload `(tab_id, title, kind, photo_doc, video_session)`.
/// - `&'static str` - Selected multi-tab preset token (`"auto_tone"`, `"cinema_look"`, `"qa_audit"`).
/// - `ScreenMapping` - Active display mapping mode for recomposing photo snapshots.
/// - `&AtomicBool` - Cooperative cancellation flag checked before dispatch and snapshot compose.
///
/// # Returns
///
/// - `ParallelTabWorkOut`: Completion telemetry entry plus optional mutated tab payload.
fn execute_parallel_tab_ai_item(
    item: ParallelTabWorkItem,
    preset_key: &'static str,
    mode: ScreenMapping,
    cancel: &AtomicBool,
) -> ParallelTabWorkOut {
    #[cfg(not(target_arch = "wasm32"))]
    let started: Instant = Instant::now();
    let (tab_id, title_text, kind, doc, video_opt): ParallelTabWorkItem = item;
    if cancel.load(Ordering::Relaxed) {
        let entry: ParallelTabEntry = ParallelTabEntry {
            tab_id,
            title: title_text,
            kind,
            ok: false,
            elapsed_ms: 0.0,
            summary: AGENT_SUMMARY_CANCELED.to_owned(),
        };
        return (entry, (tab_id, kind, None, None));
    }
    let sid: String = format!("{PROJ_SID_PREFIX}{tab_id}");
    let mut engine: AgentEngine = AgentEngine::new();
    let (req, mutates): (String, bool) = match kind {
        ProjectKind::Photo => {
            engine.attach_photo(sid.clone(), doc);
            if preset_key == AGENT_MULTI_PRESET_AUDIT {
                (
                    encode_agent_request(AGENT_TOOL_SCOPES, Some(&sid), Map::new()),
                    false,
                )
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
                let mut args: Map<String, Value> = Map::new();
                let _: Option<Value> =
                    args.insert(AGENT_KEY_ADJUSTMENTS.to_owned(), Value::Object(adj));
                (
                    encode_agent_request(AGENT_TOOL_DEVELOP_ADJ, Some(&sid), args),
                    true,
                )
            }
        }
        ProjectKind::Video => {
            let first_clip_id: Option<u64> = video_opt.as_ref().and_then(|vs: &VideoSession| {
                vs.get_project()
                    .get_video_tracks()
                    .iter()
                    .flat_map(|tr: &VideoTrack| tr.get_clips().iter())
                    .next()
                    .map(|c: &VideoClip| c.get_id())
            });
            if let Some(vs) = video_opt {
                engine.attach_video(sid.clone(), vs);
            }
            if preset_key == AGENT_MULTI_PRESET_AUDIT || first_clip_id.is_none() {
                (
                    encode_agent_request(AGENT_TOOL_SCOPES, Some(&sid), Map::new()),
                    false,
                )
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
                let mut args: Map<String, Value> = Map::new();
                let _: Option<Value> = args.insert(AGENT_KEY_CLIP_ID.to_owned(), Value::from(cid));
                let _: Option<Value> =
                    args.insert(AGENT_KEY_GRADE.to_owned(), Value::Object(grade_obj));
                (
                    encode_agent_request(AGENT_TOOL_VIDEO_GRADE, Some(&sid), args),
                    true,
                )
            }
        }
    };
    let reply: String = engine.dispatch_json(&req);
    let ok: bool = from_str::<Value>(&reply)
        .ok()
        .and_then(|v: Value| v.get(AGENT_KEY_OK).and_then(Value::as_bool))
        .unwrap_or(false);
    let mutation: TabMutation = if ok && mutates && !cancel.load(Ordering::Relaxed) {
        match kind {
            ProjectKind::Photo => {
                let snap: Option<Arc<Snapshot>> = engine
                    .photo_document(&sid)
                    .cloned()
                    .map(|updated: Document| compose_result(updated, mode, None));
                (tab_id, kind, snap, None)
            }
            ProjectKind::Video => {
                let v_upd: Option<AgentVideoUpdate> =
                    engine
                        .video_session(&sid)
                        .cloned()
                        .map(|mut vs: VideoSession| {
                            let t: f64 = vs.get_project().get_playhead_sec();
                            let buf: Option<ImageBuffer> = vs
                                .render_frame_at(t)
                                .ok()
                                .map(|f: Rgba32FImage| video_studio::rgba32f_to_buffer(&f));
                            (vs, buf)
                        });
                (tab_id, kind, None, v_upd)
            }
        }
    } else {
        (tab_id, kind, None, None)
    };
    #[cfg(not(target_arch = "wasm32"))]
    let elapsed_ms: f64 = started.elapsed().as_secs_f64() * 1000.0;
    #[cfg(target_arch = "wasm32")]
    let elapsed_ms: f64 = 1.0;
    let summary: String = if ok {
        if mutates {
            preset_key.to_owned()
        } else {
            AGENT_SUMMARY_AUDITED.to_owned()
        }
    } else {
        AGENT_SUMMARY_ERR.to_owned()
    };
    let entry: ParallelTabEntry = ParallelTabEntry {
        tab_id,
        title: title_text,
        kind,
        ok,
        elapsed_ms,
        summary,
    };
    (entry, mutation)
}

/// Execute the chosen AI preset across all open project tabs in parallel off the UI thread.
///
/// # Arguments
///
/// - `Desk` - Active GUI editor signals.
/// - `usize` - Preset index into `AGENT_MULTI_PRESETS`.
fn run_parallel_all_tabs_ai(d: Desk, preset_idx: usize) {
    d.sync_active_tab();
    let idx: usize = preset_idx.min(AGENT_MULTI_PRESETS.len() - 1);
    let (preset_key, zh_lbl, en_lbl): (&'static str, &'static str, &'static str) =
        AGENT_MULTI_PRESETS[idx];
    let preset_label: String = match d.extras.locale.get_untracked() {
        StudioLocale::Zh => zh_lbl.to_owned(),
        StudioLocale::En => en_lbl.to_owned(),
    };
    let items: Vec<ParallelTabWorkItem> = d.extras.tabs.with_ref(|tabs: &Vec<DocumentTab>| {
        tabs.iter()
            .map(|t: &DocumentTab| {
                (
                    t.id,
                    t.title.clone(),
                    t.kind,
                    t.snapshot.doc.clone(),
                    t.video.clone(),
                )
            })
            .collect()
    });
    if items.is_empty() {
        return;
    }
    let mode: ScreenMapping = d.screen_mapping();
    let active_id: u64 = d.active_tab_id();
    let _: bool = run_tab_job(
        d,
        active_id,
        i18n::t_untracked(d, AGENT_MULTI_AI_RUN),
        move |cancel: Arc<AtomicBool>| {
            #[cfg(not(target_arch = "wasm32"))]
            let wall_start: Instant = Instant::now();
            #[cfg(not(target_arch = "wasm32"))]
            let results: Vec<ParallelTabWorkOut> = items
                .into_par_iter()
                .map(|item: ParallelTabWorkItem| {
                    execute_parallel_tab_ai_item(item, preset_key, mode, &cancel)
                })
                .collect();
            #[cfg(target_arch = "wasm32")]
            let results: Vec<ParallelTabWorkOut> = items
                .into_iter()
                .map(|item: ParallelTabWorkItem| {
                    execute_parallel_tab_ai_item(item, preset_key, mode, &cancel)
                })
                .collect();
            if cancel.load(Ordering::Relaxed) {
                return Err(ABORT.into());
            }
            #[cfg(not(target_arch = "wasm32"))]
            let wall_ms: f64 = wall_start.elapsed().as_secs_f64() * 1000.0;
            #[cfg(target_arch = "wasm32")]
            let wall_ms: f64 = 1.0;
            let mut entries: Vec<ParallelTabEntry> = Vec::with_capacity(results.len());
            let mut mutations: Vec<TabMutation> = Vec::with_capacity(results.len());
            let mut sum_task_ms: f64 = 0.0;
            let mut completed: usize = 0;
            for (entry, mutation) in results {
                if entry.ok {
                    completed += 1;
                }
                sum_task_ms += entry.elapsed_ms;
                entries.push(entry);
                mutations.push(mutation);
            }
            let total: usize = entries.len();
            let speedup: f64 = if wall_ms > 0.01 {
                (sum_task_ms / wall_ms).max(1.0)
            } else {
                1.0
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
            Ok((report, mutations))
        },
        move |_tid: u64, (report, mutations): ParallelBatchOutcome| {
            apply_tab_mutations(d, mutations, false);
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
            let mut engine: AgentEngine = AgentEngine::new();
            engine.attach_photo(CP_REF_SID.to_owned(), ref_doc);
            engine.attach_photo(LIVE_PHOTO_SID.to_owned(), live_doc);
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
            let reply: String = engine.dispatch_json(&req);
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

/// Renders the upgraded interactive AI Agent Console panel inside the Studio inspector.
///
/// # Arguments
///
/// - `Desk` - Active GUI editor signals.
///
/// # Returns
///
/// - `Vec<NodeId>`: Live UI bridge card, Action Macros toolbar, searchable 204+ tool catalog, 19 Pro Recipes, checkpoint QA, and JSON executor.
pub(crate) fn agent_workspace_panel(d: Desk) -> Vec<NodeId> {
    let loc: StudioLocale = d.extras.locale.get();
    let total_tools: usize = ToolCatalog::all().len();
    let subtitle: String = match loc {
        StudioLocale::Zh => format!("{total_tools} 工具 · MCP 2025-03-26 · 宏与双向 UI 桥接"),
        StudioLocale::En => format!("{total_tools} Tools · MCP 2025-03-26 · Macros & UI Bridge"),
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
    let recipe_card: NodeId = dynamic(move || {
        let cur_loc: StudioLocale = d.extras.locale.get();
        let idx: usize = d.extras.agent_recipe.get().min(AGENT_RECIPES.len() - 1);
        let dry: bool = d.extras.agent_dry_run.get();
        let (goal, zh, en): (&str, &str, &str) = AGENT_RECIPES[idx];
        let caption: &str = match cur_loc {
            StudioLocale::Zh => zh,
            StudioLocale::En => en,
        };
        vec![
            row(vec![
                button("◀", false, move || {
                    let prev: usize = if idx == 0 {
                        AGENT_RECIPES.len() - 1
                    } else {
                        idx - 1
                    };
                    let _: bool = d.extras.agent_recipe.set(prev);
                }),
                title(&format!("{}/19 · {caption}", idx + 1)),
                spacer(),
                button("▶", false, move || {
                    let next: usize = (idx + 1) % AGENT_RECIPES.len();
                    let _: bool = d.extras.agent_recipe.set(next);
                }),
            ]),
            label(goal),
            equal_row(vec![
                button(i18n::tr(cur_loc, i18n::L_AGENT_DRY_RUN), dry, move || {
                    let next: bool = !d.extras.agent_dry_run.get_untracked();
                    let _: bool = d.extras.agent_dry_run.set(next);
                }),
                button(
                    i18n::tr(cur_loc, i18n::L_AGENT_RUN_RECIPE),
                    true,
                    move || {
                        run_pro_recipe(d, goal, d.extras.agent_dry_run.get_untracked());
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
                let summary: String = format!("Catalog ready: {count} tools (MCP 2025-03-26)");
                d.extras.agent_output.set(summary);
            }),
        ]),
        title(i18n::tr(loc, AGENT_BRIDGE_HDR)),
        bridge_card,
        title(i18n::tr(loc, AGENT_MULTI_AI_HDR)),
        multi_ai_card,
        title(i18n::tr(loc, AGENT_MACROS_HDR)),
        macro_card,
        title(i18n::tr(loc, AGENT_RECIPES_HDR)),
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
