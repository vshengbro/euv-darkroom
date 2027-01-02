use super::*;

/// Creates a live [`AgentEngine`] hydrated with the active GUI Photo `Document` and `VideoSession`.
///
/// # Arguments
///
/// - `Desk` - Active GUI editor state.
///
/// # Returns
///
/// - `AgentEngine`: Hydrated agent engine synchronized to the mounted GUI.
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
///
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
///
/// - `Desk` - Active GUI editor signals.
/// - `&str` - JSON-encoded `AgentRequest`.
///
/// # Returns
///
/// - `String`: Serialized `AgentResponse` JSON.
pub(crate) fn dispatch_live_json(d: Desk, request_json: &str) -> String {
    let mut engine: AgentEngine = build_live_engine(d);
    let reply: String = engine.dispatch_json(request_json);
    sync_back_from_engine(d, &mut engine);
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
    let mut engine: AgentEngine = build_live_engine(d);
    let reply: Option<String> = McpServer::handle_line(&mut engine, line);
    sync_back_from_engine(d, &mut engine);
    reply
}

/// Collect photo and video mutations from an executed [`AgentEngine`] for GUI sync.
///
/// # Arguments
///
/// - `&mut AgentEngine` - Engine after execution.
/// - `ScreenMapping` - Active photo screen mapping mode.
///
/// # Returns
///
/// - `(Option<Arc<Snapshot>>, Option<AgentVideoUpdate>)`: Updated photo and video states.
fn extract_engine_updates(
    engine: &mut AgentEngine,
    mode: ScreenMapping,
) -> (Option<Arc<Snapshot>>, Option<AgentVideoUpdate>) {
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
    (next_snap, next_video)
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
        i18n::t_untracked(d, AGENT_RUN),
        move |_cancel: Arc<AtomicBool>| {
            let reply: String = engine.dispatch_json(&payload);
            let (next_snap, next_video): (Option<Arc<Snapshot>>, Option<AgentVideoUpdate>) =
                extract_engine_updates(&mut engine, mode);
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
            d.message(i18n::t_untracked(d, AGENT_EXECUTED));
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
    let mut engine: AgentEngine = build_live_engine(d);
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
            let plan_reply: String = engine.dispatch_json(&plan_req);
            if dry_run {
                return Ok((plan_reply, None, None));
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
            let (next_snap, next_video): (Option<Arc<Snapshot>>, Option<AgentVideoUpdate>) =
                extract_engine_updates(&mut engine, mode);
            Ok((exec_reply, next_snap, next_video))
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
            d.message(i18n::t_untracked(
                d,
                if dry_run {
                    AGENT_DRY_DONE
                } else {
                    AGENT_EXECUTED
                },
            ));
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
/// - `Vec<NodeId>`: Searchable catalog, 19 Pro Recipes runner, checkpoint QA badge and JSON executor.
pub(crate) fn agent_workspace_panel(d: Desk) -> Vec<NodeId> {
    let loc: StudioLocale = d.extras.locale.get();
    let total_tools: usize = ToolCatalog::all().len();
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
        label(i18n::tr(loc, AGENT_HINT)),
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
