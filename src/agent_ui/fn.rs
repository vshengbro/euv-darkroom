use super::*;

/// Creates a live [`AgentEngine`] hydrated with the active GUI Photo `Document` and `VideoSession`.
///
/// # Arguments
/// - `Desk` - Active GUI editor state.
///
/// # Returns
/// `AgentEngine` - Hydrated agent engine synchronized to the mounted GUI.
fn build_live_engine(d: Desk) -> AgentEngine {
    let mut engine: AgentEngine = AgentEngine::new();
    if let Some(snap) = d.shot.try_get_untracked() {
        engine.attach_photo(LIVE_PHOTO_SID.to_owned(), snap.doc.clone());
    }
    let vs: VideoSession = d.extras.video.get_untracked();
    engine.attach_video(LIVE_VIDEO_SID.to_owned(), vs);
    let preferred: &str = if d.extras.workspace.get_untracked() == WorkspaceMode::VideoStudio {
        LIVE_VIDEO_SID
    } else {
        LIVE_PHOTO_SID
    };
    engine.set_active_session(Some(preferred.to_owned()));
    engine
}

/// Commits any mutations made by an [`AgentEngine`] back into the live GUI `Desk`.
///
/// # Arguments
/// - `Desk` - Mounted GUI editor signals.
/// - `&mut AgentEngine` - Engine after tool execution.
fn sync_back_from_engine(d: Desk, engine: &mut AgentEngine) {
    let photo_changed: bool = engine
        .get_sessions()
        .get(LIVE_PHOTO_SID)
        .is_some_and(|e: &SessionEntry| e.get_revision() > 0);
    if photo_changed && let Some(doc) = engine.take_photo(LIVE_PHOTO_SID) {
        let mode: ScreenMapping = d.screen_mapping();
        let next: Arc<Snapshot> = compose_result(doc, mode, None);
        d.accept(next, false);
    }
    let video_changed: bool = engine
        .get_sessions()
        .get(LIVE_VIDEO_SID)
        .is_some_and(|e: &SessionEntry| e.get_revision() > 0);
    if video_changed && let Some(mut vs) = engine.take_video(LIVE_VIDEO_SID) {
        let t: f64 = vs.get_project().get_playhead_sec();
        if let Ok(frame) = vs.render_frame_at(t) {
            let buf: ImageBuffer = video_studio::rgba32f_to_buffer(&frame);
            d.extras.video_frame.set(Some(buf));
        }
        d.extras.video.set(vs);
    }
}

/// Executes an `AgentRequest` JSON payload live against the mounted GUI `Desk`.
///
/// # Arguments
/// - `Desk` - Active GUI editor signals.
/// - `&str` - JSON-encoded `AgentRequest`.
///
/// # Returns
/// `String` - Serialized `AgentResponse` JSON.
pub(crate) fn dispatch_live_json(d: Desk, request_json: &str) -> String {
    let mut engine: AgentEngine = build_live_engine(d);
    let reply: String = engine.dispatch_json(request_json);
    sync_back_from_engine(d, &mut engine);
    reply
}

/// Executes an MCP JSON-RPC 2.0 line live against the mounted GUI `Desk`.
///
/// # Arguments
/// - `Desk` - Active GUI editor signals.
/// - `&str` - Incoming JSON-RPC 2.0 line.
///
/// # Returns
/// `Option<String>` - JSON-RPC response line or `None` for notifications.
pub(crate) fn dispatch_live_mcp(d: Desk, line: &str) -> Option<String> {
    let mut engine: AgentEngine = build_live_engine(d);
    let reply: Option<String> = McpServer::handle_line(&mut engine, line);
    sync_back_from_engine(d, &mut engine);
    reply
}

/// Executes a JSON payload from the interactive Agent Console off the UI thread with cancel support.
///
/// # Arguments
///
/// - `Desk` - Active GUI editor signals.
/// - `String` - JSON request string.
fn run_console_request(d: Desk, payload: String) {
    d.extras.agent_input.set(payload.clone());
    let mut engine: AgentEngine = build_live_engine(d);
    let mode: ScreenMapping = d.screen_mapping();
    run_cancellable_job(
        d,
        AGENT_RUN,
        move |_cancel: Arc<AtomicBool>| {
            let reply: String = engine.dispatch_json(&payload);
            let photo_changed: bool = engine
                .get_sessions()
                .get(LIVE_PHOTO_SID)
                .is_some_and(|e: &SessionEntry| e.get_revision() > 0);
            let next_snap: Option<Arc<Snapshot>> = if photo_changed {
                engine
                    .take_photo(LIVE_PHOTO_SID)
                    .map(|doc: Document| compose_result(doc, mode, None))
            } else {
                None
            };
            let video_changed: bool = engine
                .get_sessions()
                .get(LIVE_VIDEO_SID)
                .is_some_and(|e: &SessionEntry| e.get_revision() > 0);
            let next_video: Option<AgentVideoUpdate> = if video_changed {
                engine
                    .take_video(LIVE_VIDEO_SID)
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
            Ok((reply, next_snap, next_video))
        },
        move |(reply, next_snap, next_video): AgentRunOutcome| {
            if let Some(snap) = next_snap {
                d.accept(snap, false);
            }
            if let Some((vs, buf)) = next_video {
                if let Some(frame_buf) = buf {
                    d.extras.video_frame.set(Some(frame_buf));
                }
                d.extras.video.set(vs);
            }
            let preview: String = reply.chars().take(1200).collect();
            d.extras.agent_output.set(preview);
            d.message(AGENT_EXECUTED);
        },
    );
}

/// Renders the interactive AI Agent Console panel inside the Studio inspector.
///
/// # Arguments
/// - `Desk` - Active GUI editor signals.
///
/// # Returns
/// `Vec<NodeId>` - Preset workflows, tool catalog browser, JSON executor and output viewer.
pub(crate) fn agent_workspace_panel(d: Desk) -> Vec<NodeId> {
    let tool_list: NodeId = dynamic(move || {
        let cat_idx: usize = d.extras.agent_category.get().min(CAT_KEYS.len() - 1);
        let key: &str = CAT_KEYS[cat_idx];
        let mut items: Vec<NodeId> = Vec::new();
        for def in ToolCatalog::all() {
            if def.get_category() == key || (cat_idx == 0 && def.get_category() == CAT_SESSION) {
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
        title(AGENT_TITLE),
        label(AGENT_HINT),
        equal_row(vec![
            button(AGENT_BACK, false, move || {
                d.extras.workspace.set(WorkspaceMode::Photo);
            }),
            button(AGENT_SHOW_SCHEMA, false, move || {
                let count: usize = ToolCatalog::all().len();
                let summary: String = format!("Catalog ready: {count} tools (MCP 2024-11-05)");
                d.extras.agent_output.set(summary);
            }),
        ]),
        equal_row(vec![
            button(AGENT_PRESET_AUDIT, false, move || {
                run_console_request(d, AGENT_JSON_AUDIT.to_owned());
            }),
            button(AGENT_PRESET_CINEMA, false, move || {
                run_console_request(d, AGENT_JSON_CINEMA.to_owned());
            }),
        ]),
        equal_row(vec![
            button(AGENT_PRESET_ASTRO, false, move || {
                run_console_request(d, AGENT_JSON_ASTRO.to_owned());
            }),
            button(AGENT_PRESET_VIDEO, false, move || {
                d.extras.workspace.set(WorkspaceMode::VideoStudio);
                run_console_request(d, AGENT_JSON_VIDEO.to_owned());
            }),
        ]),
        field(d.extras.agent_input, AGENT_INPUT_HINT),
        button(AGENT_RUN, true, move || {
            let payload: String = d.extras.agent_input.get_untracked();
            run_console_request(d, payload);
        }),
        output_box,
        tabs(&AGENT_CATS, d.extras.agent_category),
        tool_list,
    ]
}
