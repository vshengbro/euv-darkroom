use super::*;

/// Handles one incoming MCP 2025 JSON-RPC 2.0 message line and returns outbound notifications plus reply.
///
/// # Arguments
/// - `&mut AgentEngine` - Active stateful agent engine.
/// - `&str` - Raw JSON-RPC line.
///
/// # Returns
/// `(Vec<String>, Option<String>)` - Queued server notifications and optional JSON-RPC response.
pub(crate) fn handle_mcp_line_with_notifications(
    engine: &mut AgentEngine,
    line: &str,
) -> (Vec<String>, Option<String>) {
    let parsed: Value = match from_str(line) {
        Ok(v) => v,
        Err(_) => {
            return (
                Vec::new(),
                Some(rpc_error(Value::Null, ERR_RPC_PARSE_CODE, ERR_JSON_PARSE)),
            );
        }
    };
    if let Value::Array(items) = parsed {
        return handle_mcp_batch_on_engine(engine, &items);
    }
    handle_mcp_single_value(engine, &parsed)
}

/// Dispatches a JSON-RPC 2.0 batch array against [`AgentEngine`], parallelizing disjoint single-session calls.
///
/// # Arguments
/// - `&mut AgentEngine` - Active stateful agent engine.
/// - `&[Value]` - Ordered batch request array.
///
/// # Returns
/// `(Vec<String>, Option<String>)` - Aggregated server notifications and optional serialized JSON array response.
fn handle_mcp_batch_on_engine(
    engine: &mut AgentEngine,
    items: &[Value],
) -> (Vec<String>, Option<String>) {
    if items.is_empty() {
        return (
            Vec::new(),
            Some(rpc_error(
                Value::Null,
                ERR_RPC_INVALID_REQ_CODE,
                ERR_EMPTY_BATCH,
            )),
        );
    }
    let mut all_parallel_safe: bool = items.len() > 1;
    let mut session_lanes: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut stateless_indices: Vec<usize> = Vec::new();
    if all_parallel_safe {
        for (idx, item) in items.iter().enumerate() {
            if !item.is_object() {
                stateless_indices.push(idx);
                continue;
            }
            let method: &str = item.get(KEY_METHOD).and_then(Value::as_str).unwrap_or("");
            if item.get("id").is_none() || method == METHOD_INITIALIZED {
                stateless_indices.push(idx);
                continue;
            }
            if method == METHOD_CANCELLED || method == METHOD_LOGGING_SET_LEVEL {
                all_parallel_safe = false;
                break;
            }
            if matches!(
                method,
                METHOD_INITIALIZE
                    | METHOD_PING
                    | METHOD_TOOLS_LIST
                    | METHOD_RESOURCES_TEMPLATES_LIST
                    | METHOD_PROMPTS_LIST
                    | METHOD_PROMPTS_GET
            ) {
                stateless_indices.push(idx);
                continue;
            }
            if method == METHOD_TOOLS_CALL {
                let params: &Value = item.get(KEY_PARAMS).unwrap_or(&Value::Null);
                let tool_name: &str = params.get(KEY_NAME).and_then(Value::as_str).unwrap_or("");
                let tool_args: Value = params
                    .get(KEY_ARGUMENTS)
                    .cloned()
                    .unwrap_or_else(|| Value::Object(Map::new()));
                let sid_opt: Option<&str> = tool_args.get(KEY_SESSION_ID).and_then(Value::as_str);
                if let Some(sid) = sid_opt
                    && engine.get_sessions().contains_key(sid)
                    && !hub::tool_requires_hub_or_multi(tool_name, &tool_args)
                {
                    session_lanes.entry(sid.to_string()).or_default().push(idx);
                    continue;
                }
            }
            all_parallel_safe = false;
            break;
        }
    }
    if all_parallel_safe && session_lanes.len() >= 2 {
        let mut extracted: Vec<(String, SessionEntry, Vec<usize>)> =
            Vec::with_capacity(session_lanes.len());
        for (sid, indices) in session_lanes {
            if let Some(entry) = engine.get_mut_sessions().remove(&sid) {
                extracted.push((sid, entry, indices));
            }
        }
        let sandbox_snap: AgentSandboxConfig = engine.get_sandbox().clone();
        let presets_snap: BTreeMap<String, AgentPreset> = engine.get_presets().clone();
        let macros_snap: BTreeMap<String, AgentMacro> = engine.get_macros().clone();
        let log_level: String = engine.mcp_log_level().to_string();
        let ui_bridge: Arc<Mutex<Box<dyn AgentUiBridge>>> = Arc::clone(engine.get_ui_bridge());
        let lane_results: Vec<hub::BatchSessionLaneResult> = {
            #[cfg(not(target_arch = "wasm32"))]
            {
                extracted
                    .into_par_iter()
                    .map(|lane: (String, SessionEntry, Vec<usize>)| {
                        run_engine_batch_lane(
                            lane,
                            items,
                            &sandbox_snap,
                            &presets_snap,
                            &macros_snap,
                            &log_level,
                            &ui_bridge,
                        )
                    })
                    .collect()
            }
            #[cfg(target_arch = "wasm32")]
            {
                extracted
                    .into_iter()
                    .map(|lane: (String, SessionEntry, Vec<usize>)| {
                        run_engine_batch_lane(
                            lane,
                            items,
                            &sandbox_snap,
                            &presets_snap,
                            &macros_snap,
                            &log_level,
                            &ui_bridge,
                        )
                    })
                    .collect()
            }
        };
        let mut ordered: Vec<(Vec<String>, Option<String>)> = vec![(Vec::new(), None); items.len()];
        for (sid, updated_opt, outs) in lane_results {
            engine.evict_scopes_for_session(&sid);
            if let Some(entry) = updated_opt {
                engine.get_mut_sessions().insert(sid, entry);
            }
            for (idx, ns, rep) in outs {
                ordered[idx] = (ns, rep);
            }
        }
        for idx in stateless_indices {
            ordered[idx] = handle_mcp_single_value(engine, &items[idx]);
        }
        return collect_batch_replies(ordered);
    }
    let mut ordered: Vec<(Vec<String>, Option<String>)> = Vec::with_capacity(items.len());
    for item in items {
        ordered.push(handle_mcp_single_value(engine, item));
    }
    collect_batch_replies(ordered)
}

/// Executes one disjoint per-session lane inside a JSON-RPC 2.0 batch on standalone [`AgentEngine`].
///
/// # Arguments
/// - `(String, SessionEntry, Vec<usize>)` - Session ID, owned session entry, and ordered batch item indices.
/// - `&[Value]` - Full JSON-RPC batch request slice.
/// - `&AgentSandboxConfig` - Cloned sandbox policy.
/// - `&BTreeMap<String, AgentPreset>` - Preset snapshot.
/// - `&BTreeMap<String, AgentMacro>` - Macro snapshot.
/// - `&str` - Active MCP log level.
/// - `&Arc<Mutex<Box<dyn AgentUiBridge>>>` - Shared Studio UI bridge.
///
/// # Returns
/// `hub::BatchSessionLaneResult` - Updated session entry and ordered batch replies.
fn run_engine_batch_lane(
    lane: (String, SessionEntry, Vec<usize>),
    items: &[Value],
    sandbox_snap: &AgentSandboxConfig,
    presets_snap: &BTreeMap<String, AgentPreset>,
    macros_snap: &BTreeMap<String, AgentMacro>,
    log_level: &str,
    ui_bridge: &Arc<Mutex<Box<dyn AgentUiBridge>>>,
) -> hub::BatchSessionLaneResult {
    let (sid, entry, indices): (String, SessionEntry, Vec<usize>) = lane;
    let mut worker: AgentEngine = AgentEngine::with_sandbox(sandbox_snap.clone());
    worker.set_presets(presets_snap.clone());
    worker.set_macros(macros_snap.clone());
    worker.set_mcp_log_level(log_level.to_string());
    *worker.get_mut_ui_bridge() = Arc::clone(ui_bridge);
    worker.get_mut_sessions().insert(sid.clone(), entry);
    worker.set_active_session(Some(sid.clone()));
    let mut out: Vec<hub::BatchItemReply> = Vec::with_capacity(indices.len());
    for idx in indices {
        let (ns, rep): (Vec<String>, Option<String>) =
            handle_mcp_single_value(&mut worker, &items[idx]);
        out.push((idx, ns, rep));
    }
    let updated: Option<SessionEntry> = worker.get_mut_sessions().remove(&sid);
    (sid, updated, out)
}

/// Joins ordered per-item batch notifications and JSON-RPC responses into a JSON array reply.
///
/// # Arguments
/// - `Vec<(Vec<String>, Option<String>)>` - Ordered per-item notification lists and optional JSON-RPC responses.
///
/// # Returns
/// `(Vec<String>, Option<String>)` - Combined notifications and optional JSON array (`None` when all items were notifications).
pub(crate) fn collect_batch_replies(
    ordered: Vec<(Vec<String>, Option<String>)>,
) -> (Vec<String>, Option<String>) {
    let mut all_notifs: Vec<String> = Vec::new();
    let mut replies: Vec<String> = Vec::new();
    for (ns, rep_opt) in ordered {
        all_notifs.extend(ns);
        if let Some(rep) = rep_opt {
            replies.push(rep);
        }
    }
    if replies.is_empty() {
        return (all_notifs, None);
    }
    let joined: String = format!("[{}]", replies.join(","));
    (all_notifs, Some(joined))
}

/// Handles one parsed JSON-RPC 2.0 request object against [`AgentEngine`].
///
/// # Arguments
/// - `&mut AgentEngine` - Active stateful agent engine.
/// - `&Value` - Parsed JSON-RPC value.
///
/// # Returns
/// `(Vec<String>, Option<String>)` - Queued server notifications and optional JSON-RPC response.
fn handle_mcp_single_value(
    engine: &mut AgentEngine,
    parsed: &Value,
) -> (Vec<String>, Option<String>) {
    if !parsed.is_object() {
        return (
            Vec::new(),
            Some(rpc_error(
                Value::Null,
                ERR_RPC_INVALID_REQ_CODE,
                ERR_INVALID_REQUEST_OBJ,
            )),
        );
    }
    let id: Option<Value> = parsed.get("id").cloned();
    let method: &str = parsed.get(KEY_METHOD).and_then(Value::as_str).unwrap_or("");
    let params: Value = parsed.get(KEY_PARAMS).cloned().unwrap_or(Value::Null);
    if method == METHOD_CANCELLED {
        if let Some(cancel_id) = params.get(KEY_REQUEST_ID) {
            engine.cancel_request(canonical_id_key(cancel_id));
        }
        return (Vec::new(), None);
    }
    if id.is_none() || method == METHOD_INITIALIZED {
        return (Vec::new(), None);
    }
    let req_id: Value = id.unwrap_or(Value::Null);
    let req_id_key: String = canonical_id_key(&req_id);
    if engine.take_cancelled(&req_id_key) {
        return (
            Vec::new(),
            Some(rpc_error(
                req_id,
                ERR_RPC_CANCELLED_CODE,
                ERR_REQUEST_CANCELLED,
            )),
        );
    }
    let _: Vec<String> = engine.drain_notifications();
    let reply: String = match method {
        METHOD_INITIALIZE => rpc_ok(req_id, build_initialize_result()),
        METHOD_PING => rpc_ok(req_id, Value::Object(Map::new())),
        METHOD_TOOLS_LIST => handle_tools_list(req_id),
        METHOD_TOOLS_CALL => handle_tools_call(engine, req_id, &params),
        METHOD_RESOURCES_LIST => handle_resources_list(engine, req_id),
        METHOD_RESOURCES_TEMPLATES_LIST => handle_resource_templates_list(req_id),
        METHOD_RESOURCES_READ => handle_resources_read(engine, req_id, &params),
        METHOD_PROMPTS_LIST => handle_prompts_list(req_id),
        METHOD_PROMPTS_GET => handle_prompts_get(req_id, &params),
        METHOD_LOGGING_SET_LEVEL => handle_logging_set_level(engine, req_id, &params),
        METHOD_COMPLETION_COMPLETE => handle_completion_complete(engine, req_id, &params),
        _ => rpc_error(req_id, ERR_RPC_METHOD_CODE, ERR_METHOD_UNKNOWN),
    };
    let notifs: Vec<String> = engine.drain_notifications();
    (notifs, Some(reply))
}

/// Formats a structured MCP `notifications/progress` JSON-RPC notification line.
///
/// # Arguments
/// - `Value` - Client-supplied progress token.
/// - `usize` - Completed progress units.
/// - `usize` - Total expected units.
/// - `&str` - Progress step description.
///
/// # Returns
/// `String` - Compact JSON-RPC 2.0 notification line.
pub(crate) fn format_progress_notification(
    token: Value,
    progress: usize,
    total: usize,
    message: &str,
) -> String {
    let mut params: Map<String, Value> = Map::new();
    params.insert(KEY_PROGRESS_TOKEN.to_string(), token);
    params.insert(KEY_PROGRESS.to_string(), Value::from(progress));
    params.insert(KEY_TOTAL.to_string(), Value::from(total));
    params.insert(KEY_MESSAGE.to_string(), Value::String(message.to_string()));
    let mut obj: Map<String, Value> = Map::new();
    obj.insert(
        KEY_JSONRPC.to_string(),
        Value::String(JSONRPC_VERSION.to_string()),
    );
    obj.insert(
        KEY_METHOD.to_string(),
        Value::String(METHOD_PROGRESS.to_string()),
    );
    obj.insert(KEY_PARAMS.to_string(), Value::Object(params));
    to_string(&Value::Object(obj)).unwrap_or_default()
}

/// Handles MCP `tools/list` by emitting every registered tool and its full nested inputSchema.
///
/// # Arguments
/// - `Value` - Request ID.
///
/// # Returns
/// `String` - Serialized JSON-RPC response.
pub(crate) fn handle_tools_list(req_id: Value) -> String {
    let tools: Vec<Value> = ToolCatalog::all()
        .into_iter()
        .map(|def: ToolDefinition| {
            let mut obj: Map<String, Value> = Map::new();
            obj.insert(KEY_NAME.to_string(), Value::String(def.get_name().clone()));
            obj.insert(
                KEY_DESCRIPTION.to_string(),
                Value::String(def.get_description().clone()),
            );
            obj.insert(KEY_INPUT_SCHEMA.to_string(), def.get_input_schema().clone());
            obj.insert(
                KEY_ANNOTATIONS.to_string(),
                to_value(def.get_annotations()).unwrap_or(Value::Null),
            );
            Value::Object(obj)
        })
        .collect();
    let mut res: Map<String, Value> = Map::new();
    res.insert(KEY_TOOLS.to_string(), Value::Array(tools));
    rpc_ok(req_id, Value::Object(res))
}

/// Handles MCP `tools/call` with multimodal image content blocks and progress-token propagation.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Value` - Request ID.
/// - `&Value` - MCP call params (`name`, `arguments`, optional `_meta.progressToken`).
///
/// # Returns
/// `String` - Serialized JSON-RPC response.
fn handle_tools_call(engine: &mut AgentEngine, req_id: Value, params: &Value) -> String {
    let name: String = match params.get(KEY_NAME).and_then(Value::as_str) {
        Some(n) => n.to_string(),
        None => {
            return rpc_error(req_id, ERR_RPC_PARAMS_CODE, ERR_MISSING_TOOL_NAME);
        }
    };
    let args: Value = params
        .get(KEY_ARGUMENTS)
        .cloned()
        .unwrap_or_else(|| Value::Object(Map::new()));
    let session_id: Option<String> = args
        .get(KEY_SESSION_ID)
        .and_then(Value::as_str)
        .map(str::to_string);
    let progress_token: Option<Value> = params
        .get(KEY_META)
        .and_then(|meta: &Value| meta.get(KEY_PROGRESS_TOKEN))
        .cloned();
    engine.set_active_progress_token(progress_token);
    let resp: AgentResponse = engine.call(AgentRequest::new(name, session_id, args));
    engine.set_active_progress_token(None);
    format_tools_call_reply(req_id, &resp)
}

/// Formats an [`AgentResponse`] into an MCP 2025 `tools/call` JSON-RPC response with multimodal image blocks.
///
/// # Arguments
/// - `Value` - Request ID.
/// - `&AgentResponse` - Executed tool response envelope.
///
/// # Returns
/// `String` - Serialized JSON-RPC response.
pub(crate) fn format_tools_call_reply(req_id: Value, resp: &AgentResponse) -> String {
    let text: String = to_string(resp).unwrap_or_default();
    let mut text_item: Map<String, Value> = Map::new();
    text_item.insert(KEY_TYPE.to_string(), Value::String(KEY_TEXT.to_string()));
    text_item.insert(KEY_TEXT.to_string(), Value::String(text));
    let mut content: Vec<Value> = vec![Value::Object(text_item)];
    if resp.get_ok()
        && let Some(b64) = resp
            .get_result()
            .get(KEY_DATA_BASE64)
            .and_then(Value::as_str)
        && let Some(mime) = resp
            .get_result()
            .get(KEY_MIME_TYPE_SNAKE)
            .and_then(Value::as_str)
    {
        let mut img_item: Map<String, Value> = Map::new();
        img_item.insert(KEY_TYPE.to_string(), Value::String(KEY_IMAGE.to_string()));
        img_item.insert(KEY_DATA.to_string(), Value::String(b64.to_string()));
        img_item.insert(KEY_MIME_TYPE.to_string(), Value::String(mime.to_string()));
        content.push(Value::Object(img_item));
    }
    let mut res: Map<String, Value> = Map::new();
    res.insert(KEY_CONTENT.to_string(), Value::Array(content));
    res.insert(KEY_IS_ERROR.to_string(), Value::Bool(!resp.get_ok()));
    rpc_ok(req_id, Value::Object(res))
}

/// Handles MCP `resources/list` emitting JSON summary, preview.png and scopes.png per open session.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Value` - Request ID.
///
/// # Returns
/// `String` - Serialized JSON-RPC response.
fn handle_resources_list(engine: &AgentEngine, req_id: Value) -> String {
    let mut resources: Vec<Value> = Vec::new();
    for sid in engine.session_ids() {
        let mut summary_obj: Map<String, Value> = Map::new();
        summary_obj.insert(
            "uri".to_string(),
            Value::String(format!("{RESOURCE_URI_PREFIX}{sid}")),
        );
        summary_obj.insert(KEY_NAME.to_string(), Value::String(sid.clone()));
        summary_obj.insert(
            KEY_MIME_TYPE.to_string(),
            Value::String(MIME_APPLICATION_JSON.to_string()),
        );
        resources.push(Value::Object(summary_obj));
        let mut preview_obj: Map<String, Value> = Map::new();
        preview_obj.insert(
            "uri".to_string(),
            Value::String(format!(
                "{RESOURCE_URI_PREFIX}{sid}{RESOURCE_SUFFIX_PREVIEW}"
            )),
        );
        preview_obj.insert(
            KEY_NAME.to_string(),
            Value::String(format!("{sid}{RESOURCE_SUFFIX_PREVIEW}")),
        );
        preview_obj.insert(
            KEY_MIME_TYPE.to_string(),
            Value::String(MIME_IMAGE_PNG.to_string()),
        );
        resources.push(Value::Object(preview_obj));
        let mut scopes_obj: Map<String, Value> = Map::new();
        scopes_obj.insert(
            "uri".to_string(),
            Value::String(format!(
                "{RESOURCE_URI_PREFIX}{sid}{RESOURCE_SUFFIX_SCOPES}"
            )),
        );
        scopes_obj.insert(
            KEY_NAME.to_string(),
            Value::String(format!("{sid}{RESOURCE_SUFFIX_SCOPES}")),
        );
        scopes_obj.insert(
            KEY_MIME_TYPE.to_string(),
            Value::String(MIME_IMAGE_PNG.to_string()),
        );
        resources.push(Value::Object(scopes_obj));
    }
    let mut res: Map<String, Value> = Map::new();
    res.insert(KEY_RESOURCES.to_string(), Value::Array(resources));
    rpc_ok(req_id, Value::Object(res))
}

/// Handles MCP `resources/templates/list` exposing session JSON, preview.png and scopes.png templates.
///
/// # Arguments
/// - `Value` - Request ID.
///
/// # Returns
/// `String` - Serialized JSON-RPC response.
pub(crate) fn handle_resource_templates_list(req_id: Value) -> String {
    let entries: [(&str, &str, &str, &str); 3] = [
        (
            RESOURCE_TEMPLATE_SUMMARY,
            RESOURCE_NAME_SUMMARY,
            RESOURCE_DESC_SUMMARY,
            MIME_APPLICATION_JSON,
        ),
        (
            RESOURCE_TEMPLATE_PREVIEW,
            RESOURCE_NAME_PREVIEW,
            RESOURCE_DESC_PREVIEW,
            MIME_IMAGE_PNG,
        ),
        (
            RESOURCE_TEMPLATE_SCOPES,
            RESOURCE_NAME_SCOPES,
            RESOURCE_DESC_SCOPES,
            MIME_IMAGE_PNG,
        ),
    ];
    let templates: Vec<Value> = entries
        .iter()
        .map(|&(uri_tpl, name, desc, mime): &(&str, &str, &str, &str)| {
            let mut m: Map<String, Value> = Map::new();
            m.insert(
                KEY_URI_TEMPLATE.to_string(),
                Value::String(uri_tpl.to_string()),
            );
            m.insert(KEY_NAME.to_string(), Value::String(name.to_string()));
            m.insert(KEY_DESCRIPTION.to_string(), Value::String(desc.to_string()));
            m.insert(KEY_MIME_TYPE.to_string(), Value::String(mime.to_string()));
            Value::Object(m)
        })
        .collect();
    let mut res: Map<String, Value> = Map::new();
    res.insert(KEY_RESOURCE_TEMPLATES.to_string(), Value::Array(templates));
    rpc_ok(req_id, Value::Object(res))
}

/// Handles MCP `resources/read` for session JSON summaries and binary PNG preview/scopes blobs.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Value` - Request ID.
/// - `&Value` - Params containing `uri`.
///
/// # Returns
/// `String` - Serialized JSON-RPC response.
fn handle_resources_read(engine: &mut AgentEngine, req_id: Value, params: &Value) -> String {
    let uri: &str = params.get("uri").and_then(Value::as_str).unwrap_or("");
    let Some(rest) = uri.strip_prefix(RESOURCE_URI_PREFIX) else {
        return rpc_error(req_id, ERR_RPC_PARAMS_CODE, ERR_UNKNOWN_RESOURCE);
    };
    if let Some(sid) = rest.strip_suffix(RESOURCE_SUFFIX_PREVIEW) {
        let blob: String = match dispatch::render_session_preview_png_base64(engine, sid, 512) {
            Ok(b) => b,
            Err(err) => return rpc_error(req_id, ERR_RPC_PARAMS_CODE, &err),
        };
        return rpc_blob_resource(req_id, uri, MIME_IMAGE_PNG, blob);
    }
    if let Some(sid) = rest.strip_suffix(RESOURCE_SUFFIX_SCOPES) {
        let blob: String = match dispatch::render_session_scopes_png_base64(engine, sid) {
            Ok(b) => b,
            Err(err) => return rpc_error(req_id, ERR_RPC_PARAMS_CODE, &err),
        };
        return rpc_blob_resource(req_id, uri, MIME_IMAGE_PNG, blob);
    }
    if rest.contains('/') {
        return rpc_error(req_id, ERR_RPC_PARAMS_CODE, ERR_UNKNOWN_RESOURCE);
    }
    let resp: AgentResponse = engine.call(AgentRequest::new(
        TOOL_INSPECT_SUMMARY.to_string(),
        Some(rest.to_string()),
        Value::Object(Map::new()),
    ));
    if !resp.get_ok() {
        return rpc_error(
            req_id,
            ERR_RPC_PARAMS_CODE,
            resp.error().unwrap_or(ERR_UNKNOWN_RESOURCE),
        );
    }
    let text: String = to_string(resp.get_result()).unwrap_or_default();
    let mut item: Map<String, Value> = Map::new();
    item.insert("uri".to_string(), Value::String(uri.to_string()));
    item.insert(
        KEY_MIME_TYPE.to_string(),
        Value::String(MIME_APPLICATION_JSON.to_string()),
    );
    item.insert(KEY_TEXT.to_string(), Value::String(text));
    let mut res: Map<String, Value> = Map::new();
    res.insert(
        KEY_CONTENTS.to_string(),
        Value::Array(vec![Value::Object(item)]),
    );
    rpc_ok(req_id, Value::Object(res))
}

/// Formats an MCP `resources/read` binary blob response payload.
///
/// # Arguments
/// - `Value` - Request ID.
/// - `&str` - Resource URI.
/// - `&str` - MIME type.
/// - `String` - Base64-encoded binary content.
///
/// # Returns
/// `String` - Serialized JSON-RPC response.
pub(crate) fn rpc_blob_resource(req_id: Value, uri: &str, mime: &str, blob: String) -> String {
    let mut item: Map<String, Value> = Map::new();
    item.insert("uri".to_string(), Value::String(uri.to_string()));
    item.insert(KEY_MIME_TYPE.to_string(), Value::String(mime.to_string()));
    item.insert(KEY_BLOB.to_string(), Value::String(blob));
    let mut res: Map<String, Value> = Map::new();
    res.insert(
        KEY_CONTENTS.to_string(),
        Value::Array(vec![Value::Object(item)]),
    );
    rpc_ok(req_id, Value::Object(res))
}

/// Handles MCP `prompts/list` returning all 5 built-in commercial workflow prompt definitions.
///
/// # Arguments
/// - `Value` - Request ID.
///
/// # Returns
/// `String` - Serialized JSON-RPC response.
pub(crate) fn handle_prompts_list(req_id: Value) -> String {
    let prompts: Vec<Value> = vec![
        build_prompt_meta(
            PROMPT_RAW_PORTRAIT,
            PROMPT_DESC_RAW_PORTRAIT,
            &[
                (ARG_PATH, DESC_ARG_PATH, true),
                (ARG_SKIN_SMOOTH, DESC_ARG_SKIN_SMOOTH, false),
                (ARG_WARMTH, DESC_ARG_WARMTH, false),
            ],
        ),
        build_prompt_meta(
            PROMPT_ASTRO_STACK,
            PROMPT_DESC_ASTRO_STACK,
            &[
                (KEY_SESSION_ID, DESC_ARG_SESSION, false),
                (ARG_STRETCH, DESC_ARG_STRETCH, false),
                (ARG_WAVELET, DESC_ARG_WAVELET, false),
            ],
        ),
        build_prompt_meta(
            PROMPT_VIDEO_GRADE,
            PROMPT_DESC_VIDEO_GRADE,
            &[
                (KEY_SESSION_ID, DESC_ARG_SESSION, false),
                (ARG_LOOK, DESC_ARG_LOOK, false),
                (ARG_ASPECT, DESC_ARG_ASPECT, false),
            ],
        ),
        build_prompt_meta(
            PROMPT_ECOMMERCE,
            PROMPT_DESC_ECOMMERCE,
            &[
                (ARG_PATH, DESC_ARG_PATH, true),
                (ARG_OUTPUT_PATH, DESC_ARG_OUTPUT_PATH, false),
            ],
        ),
        build_prompt_meta(
            PROMPT_HDR_LANDSCAPE,
            PROMPT_DESC_HDR_LANDSCAPE,
            &[
                (KEY_SESSION_ID, DESC_ARG_SESSION, false),
                (ARG_TONE_MAP, DESC_ARG_TONE_MAP, false),
                (ARG_VIBRANCE, DESC_ARG_VIBRANCE, false),
            ],
        ),
    ];
    let mut res: Map<String, Value> = Map::new();
    res.insert(KEY_PROMPTS.to_string(), Value::Array(prompts));
    rpc_ok(req_id, Value::Object(res))
}

/// Builds one MCP prompt descriptor JSON object.
///
/// # Arguments
/// - `&str` - Prompt identifier.
/// - `&str` - Prompt description.
/// - `&[(&str, &str, bool)]` - Prompt arguments `(name, description, required)`.
///
/// # Returns
/// `Value` - Serialized prompt descriptor.
fn build_prompt_meta(name: &str, description: &str, args: &[(&str, &str, bool)]) -> Value {
    let arg_vals: Vec<Value> = args
        .iter()
        .map(|&(aname, adesc, req): &(&str, &str, bool)| {
            let mut m: Map<String, Value> = Map::new();
            m.insert(KEY_NAME.to_string(), Value::String(aname.to_string()));
            m.insert(
                KEY_DESCRIPTION.to_string(),
                Value::String(adesc.to_string()),
            );
            m.insert(KEY_REQUIRED.to_string(), Value::Bool(req));
            Value::Object(m)
        })
        .collect();
    let mut out: Map<String, Value> = Map::new();
    out.insert(KEY_NAME.to_string(), Value::String(name.to_string()));
    out.insert(
        KEY_DESCRIPTION.to_string(),
        Value::String(description.to_string()),
    );
    out.insert(KEY_ARGUMENTS.to_string(), Value::Array(arg_vals));
    Value::Object(out)
}

/// Extracts a stringified argument value from MCP `prompts/get` arguments map.
///
/// # Arguments
/// - `&Value` - Prompt arguments JSON object.
/// - `&str` - Argument key name.
///
/// # Returns
/// `Option<String>` - Stringified value when present.
fn prompt_arg(args: &Value, key: &str) -> Option<String> {
    args.get(key).and_then(|v: &Value| match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    })
}

/// Handles MCP `prompts/get` interpolating arguments into actionable Darkroom tool workflows.
///
/// # Arguments
/// - `Value` - Request ID.
/// - `&Value` - Params containing `name` and optional `arguments`.
///
/// # Returns
/// `String` - Serialized JSON-RPC response.
pub(crate) fn handle_prompts_get(req_id: Value, params: &Value) -> String {
    let name: &str = params.get(KEY_NAME).and_then(Value::as_str).unwrap_or("");
    let args: &Value = params.get(KEY_ARGUMENTS).unwrap_or(&Value::Null);
    let (description, body): (&str, String) = match name {
        PROMPT_RAW_PORTRAIT => {
            let Some(path) = prompt_arg(args, ARG_PATH) else {
                return rpc_error(
                    req_id,
                    ERR_RPC_PARAMS_CODE,
                    &format!("{ERR_MISSING_PROMPT_ARG}: {ARG_PATH}"),
                );
            };
            let smooth: String =
                prompt_arg(args, ARG_SKIN_SMOOTH).unwrap_or_else(|| DEFAULT_SMOOTH_VAL.to_string());
            let warmth: String =
                prompt_arg(args, ARG_WARMTH).unwrap_or_else(|| DEFAULT_WARMTH_VAL.to_string());
            (
                PROMPT_DESC_RAW_PORTRAIT,
                format!(
                    "Execute RAW portrait retouch workflow on '{path}':\n\
                     1. Call `develop.raw_open` with path='{path}', white_balance='AsShot', highlight_mode='Reconstruct'.\n\
                     2. Call `checkpoint.save` with name='raw_base' and inspect telemetry via `inspect.scopes` and `inspect.preview_image`.\n\
                     3. Call `develop.adjust` with temperature={warmth}, subtle highlights recovery (-0.2), shadows lift (+0.15).\n\
                     4. Call `layer.frequency_separation` (radius=6) and `develop.denoise` (guided_filter, luma_strength={smooth}) on the low-frequency layer.\n\
                     5. Compare against 'raw_base' with `inspect.compare_snapshots` and inspect final `inspect.preview_image`."
                ),
            )
        }
        PROMPT_ASTRO_STACK => {
            let sid: String = prompt_arg(args, KEY_SESSION_ID)
                .unwrap_or_else(|| DEFAULT_ACTIVE_LABEL.to_string());
            let stretch: String =
                prompt_arg(args, ARG_STRETCH).unwrap_or_else(|| DEFAULT_STRETCH_VAL.to_string());
            let wav: String =
                prompt_arg(args, ARG_WAVELET).unwrap_or_else(|| DEFAULT_WAVELET_VAL.to_string());
            (
                PROMPT_DESC_ASTRO_STACK,
                format!(
                    "Execute deep-sky astrophotography workflow on session '{sid}':\n\
                     1. Call `astro.analyze` to inspect per-frame sharpness and registration offsets.\n\
                     2. Call `astro.stack` with registration='Stars', combine='Winsorized', sky_norm='Additive', resample='lanczos3'.\n\
                     3. Call `checkpoint.save` with name='stacked_linear', then `develop.extract_background` (degree=2, subtract=true).\n\
                     4. Call `develop.adjust` with stretch={stretch} and `astro.star_mask` (sigma=5.0) to protect compact stars.\n\
                     5. Call `astro.wavelets` (mode='oklab', gains=[{wav}, 0.15, 0.08, 0.0, 0.0, 0.0]), measure FWHM via `astro.measure_stars`, and review `inspect.preview_image`."
                ),
            )
        }
        PROMPT_VIDEO_GRADE => {
            let sid: String = prompt_arg(args, KEY_SESSION_ID)
                .unwrap_or_else(|| DEFAULT_ACTIVE_LABEL.to_string());
            let look: String =
                prompt_arg(args, ARG_LOOK).unwrap_or_else(|| DEFAULT_LOOK_VAL.to_string());
            let aspect: String =
                prompt_arg(args, ARG_ASPECT).unwrap_or_else(|| DEFAULT_ASPECT_VAL.to_string());
            (
                PROMPT_DESC_VIDEO_GRADE,
                format!(
                    "Execute multi-track video edit and '{look}' grade on session '{sid}' (aspect {aspect}):\n\
                     1. Call `inspect.summary` and `checkpoint.save` with name='cut_base'.\n\
                     2. Reframe clips with `video.set_clip_props` using aspect='{aspect}' and smooth crossfade transitions.\n\
                     3. Apply `video.set_clip_grade` with filmic tone_map='aces', balanced 3-way color wheels for '{look}', and mild temporal_denoise=0.2.\n\
                     4. Inspect rendered timeline frames with `inspect.preview_image` (include_scopes_overlay=true) and `inspect.scopes` before `video.export`."
                ),
            )
        }
        PROMPT_ECOMMERCE => {
            let Some(path) = prompt_arg(args, ARG_PATH) else {
                return rpc_error(
                    req_id,
                    ERR_RPC_PARAMS_CODE,
                    &format!("{ERR_MISSING_PROMPT_ARG}: {ARG_PATH}"),
                );
            };
            let out_path: String =
                prompt_arg(args, ARG_OUTPUT_PATH).unwrap_or_else(|| DEFAULT_OUTPUT_VAL.to_string());
            (
                PROMPT_DESC_ECOMMERCE,
                format!(
                    "Execute e-commerce product cleanup on '{path}' -> '{out_path}':\n\
                     1. Call `session.open_file` with path='{path}' and save checkpoint 'original'.\n\
                     2. Sample background color with `inspect.probe_color` and isolate backdrop via `selection.magic_wand` + `selection.refine` (edge_refine).\n\
                     3. Normalize tone with `develop.adjust` (auto_levels=true) and crisp edge polish via `develop.sharpen` (mode='unsharp', amount=0.8).\n\
                     4. Verify ΔE color fidelity with `inspect.compare_snapshots` and export sRGB PNG/JPEG to '{out_path}' via `session.export_image`."
                ),
            )
        }
        PROMPT_HDR_LANDSCAPE => {
            let sid: String = prompt_arg(args, KEY_SESSION_ID)
                .unwrap_or_else(|| DEFAULT_ACTIVE_LABEL.to_string());
            let tm: String =
                prompt_arg(args, ARG_TONE_MAP).unwrap_or_else(|| DEFAULT_TONE_MAP_VAL.to_string());
            let vib: String =
                prompt_arg(args, ARG_VIBRANCE).unwrap_or_else(|| DEFAULT_VIBRANCE_VAL.to_string());
            (
                PROMPT_DESC_HDR_LANDSCAPE,
                format!(
                    "Execute HDR landscape merge on session '{sid}':\n\
                     1. Call `checkpoint.save` with name='brackets' and run `develop.hdr_merge` (fusion=true or explicit ev_offsets).\n\
                     2. Inspect dynamic range via `inspect.scopes` and apply `develop.color_grade` with tone_map='{tm}'.\n\
                     3. Apply `develop.adjust` with vibrance={vib}, clarity=0.2, dehaze=0.15, and check clipping via `inspect.preview_image` (include_scopes_overlay=true)."
                ),
            )
        }
        _ => {
            return rpc_error(
                req_id,
                ERR_RPC_PARAMS_CODE,
                &format!("{ERR_UNKNOWN_PROMPT}: {name}"),
            );
        }
    };
    let mut content: Map<String, Value> = Map::new();
    content.insert(KEY_TYPE.to_string(), Value::String(KEY_TEXT.to_string()));
    content.insert(KEY_TEXT.to_string(), Value::String(body));
    let mut msg: Map<String, Value> = Map::new();
    msg.insert(KEY_ROLE.to_string(), Value::String(KEY_USER.to_string()));
    msg.insert(KEY_CONTENT.to_string(), Value::Object(content));
    let mut res: Map<String, Value> = Map::new();
    res.insert(
        KEY_DESCRIPTION.to_string(),
        Value::String(description.to_string()),
    );
    res.insert(
        KEY_MESSAGES.to_string(),
        Value::Array(vec![Value::Object(msg)]),
    );
    rpc_ok(req_id, Value::Object(res))
}

/// Handles MCP `logging/setLevel` validating RFC 5424 severity level names.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Value` - Request ID.
/// - `&Value` - Params containing `level`.
///
/// # Returns
/// `String` - Serialized JSON-RPC response.
fn handle_logging_set_level(engine: &mut AgentEngine, req_id: Value, params: &Value) -> String {
    let Some(level) = params.get(KEY_LEVEL).and_then(Value::as_str) else {
        return rpc_error(req_id, ERR_RPC_PARAMS_CODE, ERR_INVALID_LOG_LEVEL);
    };
    let normalized: String = level.to_ascii_lowercase();
    if !VALID_LOG_LEVELS.contains(&normalized.as_str()) {
        return rpc_error(
            req_id,
            ERR_RPC_PARAMS_CODE,
            &format!("{ERR_INVALID_LOG_LEVEL}: {level}"),
        );
    }
    engine.set_mcp_log_level(normalized);
    rpc_ok(req_id, Value::Object(Map::new()))
}

/// Handles MCP 2025 `completion/complete` for tools, recipes, live sessions, presets, macros and schema enums.
///
/// # Arguments
/// - `&AgentEngine` - Engine state providing live sessions, presets, macros and checkpoints.
/// - `Value` - Request ID.
/// - `&Value` - Completion params containing `ref` and `argument`.
///
/// # Returns
/// `String` - Serialized JSON-RPC response containing `completion: {values, total, hasMore}`.
pub(crate) fn handle_completion_complete(
    engine: &AgentEngine,
    req_id: Value,
    params: &Value,
) -> String {
    let Some(ref_obj) = params.get("ref").and_then(Value::as_object) else {
        return rpc_error(req_id, ERR_RPC_PARAMS_CODE, ERR_INVALID_COMPLETION_PARAMS);
    };
    let Some(arg_obj) = params.get(KEY_ARGUMENT).and_then(Value::as_object) else {
        return rpc_error(req_id, ERR_RPC_PARAMS_CODE, ERR_INVALID_COMPLETION_PARAMS);
    };
    let ref_type: &str = ref_obj.get(KEY_TYPE).and_then(Value::as_str).unwrap_or("");
    let ref_name: &str = ref_obj.get(KEY_NAME).and_then(Value::as_str).unwrap_or("");
    let arg_name: &str = arg_obj.get(KEY_NAME).and_then(Value::as_str).unwrap_or("");
    let arg_val: &str = arg_obj.get(KEY_VALUE).and_then(Value::as_str).unwrap_or("");
    let mut candidates: BTreeSet<String> = BTreeSet::new();
    match ref_type {
        REF_RESOURCE => {
            for sid in engine.session_ids() {
                candidates.insert(sid);
            }
        }
        REF_PROMPT => {
            collect_prompt_completion_candidates(engine, arg_name, &mut candidates);
        }
        REF_TOOL => {
            collect_tool_completion_candidates(engine, ref_name, arg_name, &mut candidates);
        }
        _ => {
            collect_tool_completion_candidates(engine, ref_name, arg_name, &mut candidates);
        }
    }
    let query_lower: String = arg_val.to_ascii_lowercase();
    let mut prefix_matches: Vec<String> = Vec::new();
    let mut substr_matches: Vec<String> = Vec::new();
    for cand in candidates {
        let lower: String = cand.to_ascii_lowercase();
        if query_lower.is_empty() || lower.starts_with(&query_lower) {
            prefix_matches.push(cand);
        } else if lower.contains(&query_lower) {
            substr_matches.push(cand);
        }
    }
    prefix_matches.extend(substr_matches);
    let total: usize = prefix_matches.len();
    let has_more: bool = total > MAX_COMPLETION_VALUES;
    let values: Vec<Value> = prefix_matches
        .into_iter()
        .take(MAX_COMPLETION_VALUES)
        .map(Value::String)
        .collect();
    let mut comp: Map<String, Value> = Map::new();
    comp.insert(KEY_VALUES.to_string(), Value::Array(values));
    comp.insert(KEY_TOTAL.to_string(), Value::from(total));
    comp.insert(KEY_HAS_MORE.to_string(), Value::Bool(has_more));
    let mut res: Map<String, Value> = Map::new();
    res.insert(KEY_COMPLETION.to_string(), Value::Object(comp));
    rpc_ok(req_id, Value::Object(res))
}

/// Collects candidate completion strings for MCP `ref/prompt` arguments.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `&str` - Prompt argument name.
/// - `&mut BTreeSet<String>` - Output deduplicated candidate set.
fn collect_prompt_completion_candidates(
    engine: &AgentEngine,
    arg_name: &str,
    out: &mut BTreeSet<String>,
) {
    if arg_name == KEY_SESSION_ID || arg_name == "id" {
        for sid in engine.session_ids() {
            out.insert(sid);
        }
    } else if arg_name == ARG_LOOK {
        for &v in COMPLETION_LOOKS {
            out.insert(v.to_string());
        }
    } else if arg_name == ARG_ASPECT {
        for &v in COMPLETION_ASPECTS {
            out.insert(v.to_string());
        }
    } else if arg_name == ARG_TONE_MAP {
        for &v in COMPLETION_TONE_MAPS {
            out.insert(v.to_string());
        }
    } else if arg_name == KEY_ARG_FORMAT {
        for &v in COMPLETION_FORMATS {
            out.insert(v.to_string());
        }
    } else {
        for p in [
            PROMPT_RAW_PORTRAIT,
            PROMPT_ASTRO_STACK,
            PROMPT_VIDEO_GRADE,
            PROMPT_ECOMMERCE,
            PROMPT_HDR_LANDSCAPE,
        ] {
            out.insert(p.to_string());
        }
    }
}

/// Collects candidate completion strings for MCP `ref/tool` arguments from engine state and JSON Schema enums.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `&str` - Target tool name from `ref.name`.
/// - `&str` - Target argument name.
/// - `&mut BTreeSet<String>` - Output deduplicated candidate set.
fn collect_tool_completion_candidates(
    engine: &AgentEngine,
    tool_name: &str,
    arg_name: &str,
    out: &mut BTreeSet<String>,
) {
    let mut schema_enums: BTreeSet<String> = BTreeSet::new();
    if let Some(def) = ToolCatalog::find(tool_name) {
        collect_schema_enum_for_key(def.get_input_schema(), arg_name, &mut schema_enums);
    }
    let has_schema_enums: bool = !schema_enums.is_empty();
    out.extend(schema_enums);
    if matches!(
        arg_name,
        KEY_SESSION_ID | "id" | KEY_ARG_SRC_SESSION | KEY_ARG_DST_SESSION
    ) {
        for sid in engine.session_ids() {
            out.insert(sid);
        }
    }
    if !has_schema_enums && (arg_name == KEY_ARG_TOOL || arg_name == KEY_ARG_TOOL_NAME) {
        for def in ToolCatalog::all() {
            out.insert(def.get_name().clone());
        }
    }
    if arg_name == KEY_ARG_GOAL || arg_name == KEY_ARG_RECIPE {
        for &goal in COMPLETION_RECIPES {
            out.insert(goal.to_string());
        }
    }
    if arg_name == KEY_ARG_CATEGORY {
        for def in ToolCatalog::all() {
            out.insert(def.get_category().clone());
        }
    }
    let is_preset_arg: bool = arg_name == KEY_ARG_PRESET
        || arg_name == KEY_ARG_PRESET_NAME
        || (arg_name == KEY_NAME && tool_name.starts_with(PREFIX_PRESET_DOT));
    if is_preset_arg {
        for k in engine.get_presets().keys() {
            out.insert(k.clone());
        }
    }
    let is_macro_arg: bool = arg_name == KEY_ARG_MACRO
        || arg_name == KEY_ARG_MACRO_NAME
        || (arg_name == KEY_NAME && tool_name.starts_with(PREFIX_MACRO_DOT));
    if is_macro_arg {
        for k in engine.get_macros().keys() {
            out.insert(k.clone());
        }
    }
    let is_cp_arg: bool = matches!(
        arg_name,
        KEY_ARG_CHECKPOINT
            | KEY_ARG_SRC_CHECKPOINT
            | KEY_ARG_DST_CHECKPOINT
            | KEY_ARG_REF_CHECKPOINT
    ) || (arg_name == KEY_NAME
        && tool_name.starts_with(PREFIX_CHECKPOINT_DOT));
    if arg_name == KEY_ARG_JOB_ID {
        for jid in engine.get_job_manager().all_job_ids() {
            out.insert(jid);
        }
    }
    if is_cp_arg {
        for entry in engine.get_sessions().values() {
            for cp_name in entry.get_checkpoints().keys() {
                out.insert(cp_name.clone());
            }
        }
    }
}

/// Recursively collects string `enum` values for a matching property name from a Draft-07 JSON Schema.
///
/// # Arguments
/// - `&Value` - JSON Schema node.
/// - `&str` - Property key to match.
/// - `&mut BTreeSet<String>` - Output set of enum string values.
fn collect_schema_enum_for_key(schema: &Value, target_key: &str, out: &mut BTreeSet<String>) {
    if let Some(props) = schema.get(KEY_SCHEMA_PROPS).and_then(Value::as_object) {
        if let Some(prop_schema) = props.get(target_key) {
            extract_enum_strings(prop_schema, out);
        }
        for sub in props.values() {
            collect_schema_enum_for_key(sub, target_key, out);
        }
    }
    if let Some(items) = schema.get(KEY_SCHEMA_ITEMS) {
        collect_schema_enum_for_key(items, target_key, out);
    }
    for branch_key in [KEY_SCHEMA_ONE_OF, KEY_SCHEMA_ANY_OF] {
        if let Some(variants) = schema.get(branch_key).and_then(Value::as_array) {
            for v in variants {
                collect_schema_enum_for_key(v, target_key, out);
            }
        }
    }
}

/// Extracts string literals from an `enum` array on a JSON Schema node or its `oneOf`/`anyOf` branches.
///
/// # Arguments
/// - `&Value` - Property JSON Schema node.
/// - `&mut BTreeSet<String>` - Output set of enum strings.
fn extract_enum_strings(schema: &Value, out: &mut BTreeSet<String>) {
    if let Some(arr) = schema.get(KEY_SCHEMA_ENUM).and_then(Value::as_array) {
        for item in arr {
            if let Some(s) = item.as_str() {
                out.insert(s.to_string());
            }
        }
    }
    for branch_key in [KEY_SCHEMA_ONE_OF, KEY_SCHEMA_ANY_OF] {
        if let Some(variants) = schema.get(branch_key).and_then(Value::as_array) {
            for v in variants {
                extract_enum_strings(v, out);
            }
        }
    }
}

/// Converts a JSON-RPC request ID (`string` or `number`) into a canonical deduplication key.
///
/// # Arguments
/// - `&Value` - JSON-RPC ID value.
///
/// # Returns
/// `String` - Canonical key string.
pub(crate) fn canonical_id_key(id: &Value) -> String {
    match id {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// Builds the MCP 2025 `initialize` result JSON object.
///
/// # Returns
/// `Value` - MCP protocol version, capabilities and serverInfo object.
pub(crate) fn build_initialize_result() -> Value {
    let mut tools_cap: Map<String, Value> = Map::new();
    tools_cap.insert(KEY_LIST_CHANGED.to_string(), Value::Bool(false));
    let mut res_cap: Map<String, Value> = Map::new();
    res_cap.insert(KEY_SUBSCRIBE.to_string(), Value::Bool(false));
    res_cap.insert(KEY_LIST_CHANGED.to_string(), Value::Bool(false));
    let mut prompts_cap: Map<String, Value> = Map::new();
    prompts_cap.insert(KEY_LIST_CHANGED.to_string(), Value::Bool(false));
    let mut caps: Map<String, Value> = Map::new();
    caps.insert(KEY_TOOLS.to_string(), Value::Object(tools_cap));
    caps.insert(KEY_RESOURCES.to_string(), Value::Object(res_cap));
    caps.insert(KEY_PROMPTS.to_string(), Value::Object(prompts_cap));
    caps.insert(KEY_LOGGING.to_string(), Value::Object(Map::new()));
    caps.insert(KEY_COMPLETIONS.to_string(), Value::Object(Map::new()));
    let mut info: Map<String, Value> = Map::new();
    info.insert(
        KEY_NAME.to_string(),
        Value::String(MCP_SERVER_NAME.to_string()),
    );
    info.insert(
        KEY_VERSION.to_string(),
        Value::String(MCP_SERVER_VERSION.to_string()),
    );
    let mut out: Map<String, Value> = Map::new();
    out.insert(
        KEY_PROTOCOL_VERSION.to_string(),
        Value::String(MCP_PROTOCOL_VERSION.to_string()),
    );
    out.insert(KEY_CAPABILITIES.to_string(), Value::Object(caps));
    out.insert(KEY_SERVER_INFO.to_string(), Value::Object(info));
    Value::Object(out)
}

/// Formats a successful JSON-RPC 2.0 response string.
///
/// # Arguments
/// - `Value` - Request ID.
/// - `Value` - Result object.
///
/// # Returns
/// `String` - Compact JSON string.
pub(crate) fn rpc_ok(id: Value, result: Value) -> String {
    let mut obj: Map<String, Value> = Map::new();
    obj.insert(
        KEY_JSONRPC.to_string(),
        Value::String(JSONRPC_VERSION.to_string()),
    );
    obj.insert("id".to_string(), id);
    obj.insert(KEY_RESULT.to_string(), result);
    to_string(&Value::Object(obj)).unwrap_or_default()
}

/// Formats a JSON-RPC 2.0 error response string.
///
/// # Arguments
/// - `Value` - Request ID.
/// - `i32` - JSON-RPC error code.
/// - `&str` - Error message.
///
/// # Returns
/// `String` - Compact JSON string.
pub(crate) fn rpc_error(id: Value, code: i32, message: &str) -> String {
    let mut err: Map<String, Value> = Map::new();
    err.insert(KEY_CODE.to_string(), Value::from(code));
    err.insert(KEY_MESSAGE.to_string(), Value::String(message.to_string()));
    let mut obj: Map<String, Value> = Map::new();
    obj.insert(
        KEY_JSONRPC.to_string(),
        Value::String(JSONRPC_VERSION.to_string()),
    );
    obj.insert("id".to_string(), id);
    obj.insert(KEY_ERROR.to_string(), Value::Object(err));
    to_string(&Value::Object(obj)).unwrap_or_default()
}
