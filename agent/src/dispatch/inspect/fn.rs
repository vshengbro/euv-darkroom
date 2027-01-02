use super::*;

/// Dispatches system capability discovery, catalog search, session diff and all visual inspection/QA tools.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&str` - Tool identifier.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments.
///
/// # Returns
/// `Option<DispatchOutcome>` - Dispatched result when handled.
pub(crate) fn dispatch_inspect(
    engine: &mut AgentEngine,
    tool: &str,
    sid: Option<&str>,
    args: &Value,
) -> Option<DispatchOutcome> {
    match tool {
        TOOL_SYSTEM_CAPABILITIES => Some(Ok(system_capabilities())),
        TOOL_CATALOG_SEARCH => Some(Ok(catalog_search(args))),
        TOOL_CATALOG_EXPORT_OPENAPI => Some(Ok(catalog_export_openapi(args))),
        TOOL_SESSION_DIFF_SUMMARY => Some(session_diff_summary(engine, sid, args)),
        TOOL_INSPECT_SUMMARY => Some(inspect_summary(engine, sid)),
        TOOL_INSPECT_SCOPES => Some(inspect_scopes(engine, sid, args)),
        TOOL_INSPECT_PROBE_COLOR => Some(inspect_probe_color(engine, sid, args)),
        TOOL_INSPECT_LIGHT_METER => Some(inspect_light_meter(engine, sid)),
        TOOL_INSPECT_COVERAGE => Some(inspect_coverage(engine, sid)),
        TOOL_INSPECT_METADATA => Some(inspect_metadata(engine, args)),
        TOOL_INSPECT_PREVIEW_IMAGE => Some(inspect_preview_image(engine, sid, args)),
        TOOL_INSPECT_COMPARE_SNAPSHOTS => Some(inspect_compare_snapshots(engine, sid, args)),
        _ => None,
    }
}

/// Searches and filters the registered Darkroom AI Agent tool catalog by category and keyword.
///
/// # Arguments
/// - `&Value` - Arguments (`category`, `keyword`, `include_schema`, `limit`).
///
/// # Returns
/// `(Option<String>, u64, Value)` - Filtered tool summaries, counts and available categories.
fn catalog_search(args: &Value) -> (Option<String>, u64, Value) {
    let all_defs: Vec<ToolDefinition> = ToolCatalog::all();
    let total_catalog: usize = all_defs.len();
    let categories_set: BTreeSet<String> = all_defs
        .iter()
        .map(|d: &ToolDefinition| d.get_category().clone())
        .collect();
    let filter_cat: Option<String> = opt_str(args, K_CATEGORY)
        .map(|s: &str| s.trim().to_ascii_lowercase())
        .filter(|s: &String| !s.is_empty());
    let tokens: Vec<String> = opt_str(args, K_KEYWORD)
        .map(|kw: &str| {
            kw.split_whitespace()
                .map(str::to_ascii_lowercase)
                .filter(|t: &String| !t.is_empty())
                .collect::<Vec<String>>()
        })
        .unwrap_or_default();
    let include_schema: bool = opt_bool(args, K_INCLUDE_SCHEMA, false);
    let limit_opt: Option<usize> = args
        .get(K_LIMIT)
        .and_then(Value::as_u64)
        .map(|v: u64| v as usize);
    let matched_defs: Vec<&ToolDefinition> = all_defs
        .iter()
        .filter(|def: &&ToolDefinition| {
            if let Some(ref cat) = filter_cat
                && !def.get_category().eq_ignore_ascii_case(cat)
            {
                return false;
            }
            if tokens.is_empty() {
                return true;
            }
            let name_l: String = def.get_name().to_ascii_lowercase();
            let cat_l: String = def.get_category().to_ascii_lowercase();
            let desc_l: String = def.get_description().to_ascii_lowercase();
            tokens.iter().all(|tok: &String| {
                name_l.contains(tok) || cat_l.contains(tok) || desc_l.contains(tok)
            })
        })
        .collect();
    let matched: usize = matched_defs.len();
    let take_count: usize = limit_opt.map_or(matched, |lim: usize| lim.min(matched));
    let tools_json: Vec<Value> = matched_defs
        .into_iter()
        .take(take_count)
        .map(|def: &ToolDefinition| {
            let mut obj: Map<String, Value> = Map::new();
            obj.insert(K_NAME.to_string(), Value::String(def.get_name().clone()));
            obj.insert(
                K_CATEGORY.to_string(),
                Value::String(def.get_category().clone()),
            );
            obj.insert(
                K_DESCRIPTION.to_string(),
                Value::String(def.get_description().clone()),
            );
            obj.insert(
                K_ANNOTATIONS.to_string(),
                to_value(def.get_annotations()).unwrap_or(Value::Null),
            );
            if include_schema {
                obj.insert(K_INPUT_SCHEMA.to_string(), def.get_input_schema().clone());
            }
            Value::Object(obj)
        })
        .collect();
    let cats_json: Vec<Value> = categories_set.into_iter().map(Value::String).collect();
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_TOTAL_CATALOG.to_string(), Value::from(total_catalog));
    out.insert(K_MATCHED.to_string(), Value::from(matched));
    out.insert(K_RETURNED.to_string(), Value::from(tools_json.len()));
    out.insert(K_CATEGORIES.to_string(), Value::Array(cats_json));
    out.insert(K_TOOLS.to_string(), Value::Array(tools_json));
    (None, 0, Value::Object(out))
}

/// Exports a valid OpenAPI 3.1.0 JSON specification covering registered AI Agent tools and schemas.
///
/// # Arguments
/// - `&Value` - Optional export arguments (`title`, `version`, `server_url`, `category`, `include_mcp_annotations`).
///
/// # Returns
/// `(Option<String>, u64, Value)` - Complete OpenAPI 3.1.0 JSON document.
fn catalog_export_openapi(args: &Value) -> (Option<String>, u64, Value) {
    let title: &str = opt_str(args, K_OA_TITLE).unwrap_or(OPENAPI_DEFAULT_TITLE);
    let version: &str = opt_str(args, KEY_VERSION).unwrap_or(OPENAPI_DEFAULT_VERSION);
    let server_url: &str = opt_str(args, K_OA_SERVER_URL).unwrap_or(OPENAPI_DEFAULT_SERVER);
    let filter_cat: Option<String> = opt_str(args, K_CATEGORY)
        .map(|s: &str| s.trim().to_ascii_lowercase())
        .filter(|s: &String| !s.is_empty());
    let include_ann: bool = opt_bool(args, K_OA_INCLUDE_ANN, true);
    let all_defs: Vec<ToolDefinition> = ToolCatalog::all();
    let mut tag_set: BTreeSet<String> = BTreeSet::new();
    let mut paths: Map<String, Value> = Map::new();
    for def in &all_defs {
        if let Some(ref cat) = filter_cat
            && !def.get_category().eq_ignore_ascii_case(cat)
        {
            continue;
        }
        tag_set.insert(def.get_category().clone());
        let mut req_media: Map<String, Value> = Map::new();
        req_media.insert(K_OA_SCHEMA.to_string(), def.get_input_schema().clone());
        let mut req_content: Map<String, Value> = Map::new();
        req_content.insert(MIME_APPLICATION_JSON.to_string(), Value::Object(req_media));
        let mut req_body: Map<String, Value> = Map::new();
        req_body.insert(K_OA_REQUIRED.to_string(), Value::Bool(true));
        req_body.insert(K_OA_CONTENT.to_string(), Value::Object(req_content));
        let mut ref_schema: Map<String, Value> = Map::new();
        ref_schema.insert(
            "$ref".to_string(),
            Value::String(OA_REF_RESPONSE.to_string()),
        );
        let mut resp_media: Map<String, Value> = Map::new();
        resp_media.insert(K_OA_SCHEMA.to_string(), Value::Object(ref_schema));
        let mut resp_content: Map<String, Value> = Map::new();
        resp_content.insert(MIME_APPLICATION_JSON.to_string(), Value::Object(resp_media));
        let mut resp_200: Map<String, Value> = Map::new();
        resp_200.insert(
            K_DESCRIPTION.to_string(),
            Value::String(OA_DESC_200.to_string()),
        );
        resp_200.insert(
            K_OA_CONTENT.to_string(),
            Value::Object(resp_content.clone()),
        );
        let mut resp_400: Map<String, Value> = Map::new();
        resp_400.insert(
            K_DESCRIPTION.to_string(),
            Value::String(OA_DESC_400.to_string()),
        );
        resp_400.insert(K_OA_CONTENT.to_string(), Value::Object(resp_content));
        let mut responses: Map<String, Value> = Map::new();
        responses.insert(OA_HTTP_200.to_string(), Value::Object(resp_200));
        responses.insert(OA_HTTP_400.to_string(), Value::Object(resp_400));
        let mut post_op: Map<String, Value> = Map::new();
        post_op.insert(
            K_OA_OPERATION_ID.to_string(),
            Value::String(def.get_name().replace('.', "_")),
        );
        post_op.insert(
            K_OA_SUMMARY.to_string(),
            Value::String(def.get_description().clone()),
        );
        post_op.insert(
            K_OA_TAGS.to_string(),
            Value::Array(vec![Value::String(def.get_category().clone())]),
        );
        post_op.insert(K_OA_REQUEST_BODY.to_string(), Value::Object(req_body));
        post_op.insert(K_OA_RESPONSES.to_string(), Value::Object(responses));
        if include_ann {
            post_op.insert(
                K_OA_X_MCP_ANN.to_string(),
                to_value(def.get_annotations()).unwrap_or(Value::Null),
            );
        }
        let mut path_item: Map<String, Value> = Map::new();
        path_item.insert(K_OA_POST.to_string(), Value::Object(post_op));
        paths.insert(
            format!("{OA_TOOL_PATH_PREFIX}{}", def.get_name()),
            Value::Object(path_item),
        );
    }
    let tags: Vec<Value> = tag_set
        .into_iter()
        .map(|cat: String| {
            let mut tm: Map<String, Value> = Map::new();
            tm.insert(K_NAME.to_string(), Value::String(cat));
            Value::Object(tm)
        })
        .collect();
    let mut info: Map<String, Value> = Map::new();
    info.insert(K_OA_TITLE.to_string(), Value::String(title.to_string()));
    info.insert(KEY_VERSION.to_string(), Value::String(version.to_string()));
    info.insert(
        K_DESCRIPTION.to_string(),
        Value::String(OPENAPI_DEFAULT_DESC.to_string()),
    );
    let mut server: Map<String, Value> = Map::new();
    server.insert("url".to_string(), Value::String(server_url.to_string()));
    let mut schemas: Map<String, Value> = Map::new();
    schemas.insert(
        OA_SCHEMA_REQUEST.to_string(),
        from_str(OA_AGENT_REQUEST_JSON).unwrap_or(Value::Null),
    );
    schemas.insert(
        OA_SCHEMA_RESPONSE.to_string(),
        from_str(OA_AGENT_RESPONSE_JSON).unwrap_or(Value::Null),
    );
    schemas.insert(
        OA_SCHEMA_ANNOTATIONS.to_string(),
        from_str(OA_TOOL_ANNOTATIONS_JSON).unwrap_or(Value::Null),
    );
    let mut components: Map<String, Value> = Map::new();
    components.insert(K_OA_SCHEMAS.to_string(), Value::Object(schemas));
    let mut doc: Map<String, Value> = Map::new();
    doc.insert(
        K_OA_OPENAPI.to_string(),
        Value::String(OPENAPI_VERSION.to_string()),
    );
    doc.insert(K_OA_INFO.to_string(), Value::Object(info));
    doc.insert(
        K_OA_SERVERS.to_string(),
        Value::Array(vec![Value::Object(server)]),
    );
    doc.insert(K_OA_TAGS.to_string(), Value::Array(tags));
    doc.insert(K_OA_PATHS.to_string(), Value::Object(paths));
    doc.insert(K_OA_COMPONENTS.to_string(), Value::Object(components));
    (None, 0, Value::Object(doc))
}

/// Computes a structural diff summary between any two photo or video sessions or named checkpoints.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional fallback session ID.
/// - `&Value` - Arguments (`source_session_id`, `source_checkpoint`, `target_session_id`, `target_checkpoint`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Structured layer or timeline diff report.
fn session_diff_summary(
    engine: &AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let src_sid_opt: Option<&str> = opt_str(args, K_SOURCE_SESSION_ID).or(sid);
    let src_cp: Option<&str> = opt_str(args, K_SOURCE_CHECKPOINT);
    let dst_sid_opt: Option<&str> = opt_str(args, K_TARGET_SESSION_ID).or(src_sid_opt);
    let dst_cp: Option<&str> = opt_str(args, K_TARGET_CHECKPOINT);
    let (src_sid, src_rev, src_payload): (String, u64, &SessionPayload) =
        resolve_payload_ref(engine, src_sid_opt, src_cp)?;
    let (_, dst_rev, dst_payload): (String, u64, &SessionPayload) =
        resolve_payload_ref(engine, dst_sid_opt, dst_cp)?;
    let diff: Value = match (src_payload, dst_payload) {
        (SessionPayload::Photo(doc_a), SessionPayload::Photo(doc_b)) => {
            diff_photo_documents(doc_a, src_rev, doc_b, dst_rev)
        }
        (SessionPayload::Video(vs_a), SessionPayload::Video(vs_b)) => {
            diff_video_sessions(vs_a, src_rev, vs_b, dst_rev)
        }
        _ => return Err(ERR_KIND_MISMATCH.to_string()),
    };
    Ok((Some(src_sid), dst_rev, diff))
}

/// Resolves an immutable [`SessionPayload`] reference for either a live session or one of its checkpoints.
///
/// # Arguments
/// - `&'a AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `Option<&str>` - Optional checkpoint name.
///
/// # Returns
/// `Result<(String, u64, &'a SessionPayload), String>` - Resolved session ID, revision and payload reference.
fn resolve_payload_ref<'a>(
    engine: &'a AgentEngine,
    sid: Option<&str>,
    checkpoint: Option<&str>,
) -> Result<(String, u64, &'a SessionPayload), String> {
    let target_sid: String = engine.resolve_session_id(sid)?;
    let entry: &SessionEntry = engine
        .get_sessions()
        .get(&target_sid)
        .ok_or_else(|| ERR_NO_SESSION.to_string())?;
    if let Some(cp_name) = checkpoint {
        let cp: &SessionCheckpoint = entry
            .get_checkpoints()
            .get(cp_name)
            .ok_or_else(|| format!("{ERR_CHECKPOINT_NOT_FOUND}: {cp_name}"))?;
        return Ok((target_sid, cp.get_revision(), cp.get_payload()));
    }
    Ok((target_sid, entry.get_revision(), entry.get_payload()))
}

/// Computes a structural layer, property, dimension and pixel diff between two photo [`Document`] snapshots.
///
/// # Arguments
/// - `&Document` - Source photo document.
/// - `u64` - Source revision.
/// - `&Document` - Target photo document.
/// - `u64` - Target revision.
///
/// # Returns
/// `Value` - Structured photo diff summary JSON object.
fn diff_photo_documents(doc_a: &Document, rev_a: u64, doc_b: &Document, rev_b: u64) -> Value {
    let (wa, ha): (u32, u32) = doc_a.active_image().dimensions();
    let (wb, hb): (u32, u32) = doc_b.active_image().dimensions();
    let dims_changed: bool = wa != wb || ha != hb;
    let sel_changed: bool = doc_a.selection() != doc_b.selection();
    let layers_a: &[Layer] = doc_a.layers();
    let layers_b: &[Layer] = doc_b.layers();
    let shared: usize = layers_a.len().min(layers_b.len());
    let mut added: Vec<Value> = Vec::new();
    let mut removed: Vec<Value> = Vec::new();
    let mut modified: Vec<Value> = Vec::new();
    let mut pixels_changed: bool = dims_changed;
    for (idx, layer) in layers_b.iter().enumerate().skip(shared) {
        let mut m: Map<String, Value> = Map::new();
        m.insert(K_INDEX.to_string(), Value::from(idx));
        m.insert(
            K_NAME.to_string(),
            Value::String(layer.get_name_ref().clone()),
        );
        added.push(Value::Object(m));
        pixels_changed = true;
    }
    for (idx, layer) in layers_a.iter().enumerate().skip(shared) {
        let mut m: Map<String, Value> = Map::new();
        m.insert(K_INDEX.to_string(), Value::from(idx));
        m.insert(
            K_NAME.to_string(),
            Value::String(layer.get_name_ref().clone()),
        );
        removed.push(Value::Object(m));
        pixels_changed = true;
    }
    for idx in 0..shared {
        let la: &Layer = &layers_a[idx];
        let lb: &Layer = &layers_b[idx];
        let mut fields: Vec<Value> = Vec::new();
        if la.get_name_ref() != lb.get_name_ref() {
            fields.push(Value::String(K_NAME.to_string()));
        }
        if la.get_visible() != lb.get_visible() {
            fields.push(Value::String(K_VISIBLE.to_string()));
        }
        if (la.get_opacity() - lb.get_opacity()).abs() > 1.0e-6 {
            fields.push(Value::String(K_OPACITY.to_string()));
        }
        if (la.get_fill_opacity() - lb.get_fill_opacity()).abs() > 1.0e-6 {
            fields.push(Value::String(K_FILL_OPACITY.to_string()));
        }
        if la.get_blend() != lb.get_blend() {
            fields.push(Value::String(K_BLEND.to_string()));
        }
        if la.get_clipped() != lb.get_clipped() {
            fields.push(Value::String(K_CLIPPED.to_string()));
        }
        if la.get_lock_alpha() != lb.get_lock_alpha() {
            fields.push(Value::String(K_LOCK_ALPHA.to_string()));
        }
        if la.get_lock_pixels() != lb.get_lock_pixels() {
            fields.push(Value::String(K_LOCK_PIXELS.to_string()));
        }
        if la.get_mask_enabled() != lb.get_mask_enabled() || la.mask() != lb.mask() {
            fields.push(Value::String(K_MASK.to_string()));
        }
        if la.try_get_group_id() != lb.try_get_group_id() {
            fields.push(Value::String(K_GROUP_ID.to_string()));
        }
        let adj_a: Option<&LayerAdjustment> = la.get_adjustment();
        let adj_b: Option<&LayerAdjustment> = lb.get_adjustment();
        if adj_a != adj_b {
            fields.push(Value::String(K_ADJUSTMENT.to_string()));
        }
        let style_a: Option<&LayerStyle> = la.get_style();
        let style_b: Option<&LayerStyle> = lb.get_style();
        if style_a != style_b {
            fields.push(Value::String(K_STYLE.to_string()));
        }
        if la.source_image().as_raw() != lb.source_image().as_raw() {
            fields.push(Value::String(K_PIXELS.to_string()));
            pixels_changed = true;
        }
        if !fields.is_empty() {
            let mut m: Map<String, Value> = Map::new();
            m.insert(K_INDEX.to_string(), Value::from(idx));
            m.insert(
                K_NAME_BEFORE.to_string(),
                Value::String(la.get_name_ref().clone()),
            );
            m.insert(
                K_NAME_AFTER.to_string(),
                Value::String(lb.get_name_ref().clone()),
            );
            m.insert(K_CHANGED_FIELDS.to_string(), Value::Array(fields));
            modified.push(Value::Object(m));
        }
    }
    let has_changes: bool = dims_changed
        || sel_changed
        || !added.is_empty()
        || !removed.is_empty()
        || !modified.is_empty()
        || doc_a.active() != doc_b.active();
    let mut src_info: Map<String, Value> = Map::new();
    src_info.insert(K_WIDTH.to_string(), Value::from(wa));
    src_info.insert(K_HEIGHT.to_string(), Value::from(ha));
    src_info.insert(K_LAYER_COUNT.to_string(), Value::from(layers_a.len()));
    src_info.insert(K_REVISION.to_string(), Value::from(rev_a));
    let mut dst_info: Map<String, Value> = Map::new();
    dst_info.insert(K_WIDTH.to_string(), Value::from(wb));
    dst_info.insert(K_HEIGHT.to_string(), Value::from(hb));
    dst_info.insert(K_LAYER_COUNT.to_string(), Value::from(layers_b.len()));
    dst_info.insert(K_REVISION.to_string(), Value::from(rev_b));
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_KIND.to_string(), Value::String(K_PHOTO.to_string()));
    out.insert(K_HAS_CHANGES.to_string(), Value::Bool(has_changes));
    out.insert(K_DIMENSIONS_CHANGED.to_string(), Value::Bool(dims_changed));
    out.insert(K_SELECTION_CHANGED.to_string(), Value::Bool(sel_changed));
    out.insert(K_PIXELS_CHANGED.to_string(), Value::Bool(pixels_changed));
    out.insert(K_SOURCE_INFO.to_string(), Value::Object(src_info));
    out.insert(K_TARGET_INFO.to_string(), Value::Object(dst_info));
    out.insert(K_ADDED_LAYERS.to_string(), Value::Array(added));
    out.insert(K_REMOVED_LAYERS.to_string(), Value::Array(removed));
    out.insert(K_MODIFIED_LAYERS.to_string(), Value::Array(modified));
    Value::Object(out)
}

/// Computes a structural track, clip, grade and duration diff between two [`VideoSession`] snapshots.
///
/// # Arguments
/// - `&VideoSession` - Source video session.
/// - `u64` - Source revision.
/// - `&VideoSession` - Target video session.
/// - `u64` - Target revision.
///
/// # Returns
/// `Value` - Structured video diff summary JSON object.
fn diff_video_sessions(vs_a: &VideoSession, rev_a: u64, vs_b: &VideoSession, rev_b: u64) -> Value {
    let pa: &TimelineProject = vs_a.get_project();
    let pb: &TimelineProject = vs_b.get_project();
    let dims_changed: bool = pa.get_width() != pb.get_width()
        || pa.get_height() != pb.get_height()
        || (pa.get_fps() - pb.get_fps()).abs() > 1.0e-6;
    let dur_delta: f64 = pb.duration_sec() - pa.duration_sec();
    let clips_a: BTreeMap<u64, &VideoClip> = pa
        .get_video_tracks()
        .iter()
        .flat_map(|t: &VideoTrack| t.get_clips().iter())
        .map(|c: &VideoClip| (c.get_id(), c))
        .collect();
    let clips_b: BTreeMap<u64, &VideoClip> = pb
        .get_video_tracks()
        .iter()
        .flat_map(|t: &VideoTrack| t.get_clips().iter())
        .map(|c: &VideoClip| (c.get_id(), c))
        .collect();
    let mut added: Vec<Value> = Vec::new();
    let mut removed: Vec<Value> = Vec::new();
    let mut modified: Vec<Value> = Vec::new();
    for (&cid, clip) in &clips_b {
        if !clips_a.contains_key(&cid) {
            let mut m: Map<String, Value> = Map::new();
            m.insert(K_CLIP_ID.to_string(), Value::from(cid));
            m.insert(K_NAME.to_string(), Value::String(clip.get_name().clone()));
            m.insert(
                K_START_SEC.to_string(),
                Value::from(clip.get_timeline_start_sec()),
            );
            m.insert(
                K_DURATION_SEC.to_string(),
                Value::from(clip.timeline_duration_sec()),
            );
            added.push(Value::Object(m));
        }
    }
    for (&cid, clip) in &clips_a {
        if !clips_b.contains_key(&cid) {
            let mut m: Map<String, Value> = Map::new();
            m.insert(K_CLIP_ID.to_string(), Value::from(cid));
            m.insert(K_NAME.to_string(), Value::String(clip.get_name().clone()));
            removed.push(Value::Object(m));
        }
    }
    for (&cid, ca) in &clips_a {
        let Some(&cb) = clips_b.get(&cid) else {
            continue;
        };
        let mut fields: Vec<Value> = Vec::new();
        if ca.get_name() != cb.get_name() {
            fields.push(Value::String(K_NAME.to_string()));
        }
        if (ca.get_timeline_start_sec() - cb.get_timeline_start_sec()).abs() > 1.0e-6 {
            fields.push(Value::String(F_CLIP_TIMELINE_START.to_string()));
        }
        if (ca.get_source_in_sec() - cb.get_source_in_sec()).abs() > 1.0e-6 {
            fields.push(Value::String(F_CLIP_SOURCE_IN.to_string()));
        }
        if (ca.get_source_out_sec() - cb.get_source_out_sec()).abs() > 1.0e-6 {
            fields.push(Value::String(F_CLIP_SOURCE_OUT.to_string()));
        }
        if (ca.get_speed() - cb.get_speed()).abs() > 1.0e-6 {
            fields.push(Value::String(F_CLIP_SPEED.to_string()));
        }
        if (ca.get_opacity() - cb.get_opacity()).abs() > 1.0e-6 {
            fields.push(Value::String(F_CLIP_OPACITY.to_string()));
        }
        if ca.get_blend() != cb.get_blend() {
            fields.push(Value::String(F_CLIP_BLEND.to_string()));
        }
        if ca.get_reversed() != cb.get_reversed() {
            fields.push(Value::String(F_CLIP_REVERSED.to_string()));
        }
        if to_value(ca.get_transform()).ok() != to_value(cb.get_transform()).ok() {
            fields.push(Value::String(F_CLIP_TRANSFORM.to_string()));
        }
        if to_value(ca.get_crop()).ok() != to_value(cb.get_crop()).ok() {
            fields.push(Value::String(F_CLIP_CROP.to_string()));
        }
        if to_value(ca.get_grade()).ok() != to_value(cb.get_grade()).ok() {
            fields.push(Value::String(F_CLIP_GRADE.to_string()));
        }
        if to_value(ca.get_masks()).ok() != to_value(cb.get_masks()).ok() {
            fields.push(Value::String(F_CLIP_MASKS.to_string()));
        }
        if to_value(ca.get_transition_in()).ok() != to_value(cb.get_transition_in()).ok()
            || to_value(ca.get_transition_out()).ok() != to_value(cb.get_transition_out()).ok()
        {
            fields.push(Value::String(F_CLIP_TRANSITIONS.to_string()));
        }
        if !fields.is_empty() {
            let mut m: Map<String, Value> = Map::new();
            m.insert(K_CLIP_ID.to_string(), Value::from(cid));
            m.insert(K_NAME.to_string(), Value::String(cb.get_name().clone()));
            m.insert(K_CHANGED_FIELDS.to_string(), Value::Array(fields));
            modified.push(Value::Object(m));
        }
    }
    let audio_changed: bool =
        to_value(pa.get_audio_tracks()).ok() != to_value(pb.get_audio_tracks()).ok();
    let tracks_changed: bool = pa.get_video_tracks().len() != pb.get_video_tracks().len()
        || pa.get_audio_tracks().len() != pb.get_audio_tracks().len();
    let has_changes: bool = dims_changed
        || tracks_changed
        || audio_changed
        || !added.is_empty()
        || !removed.is_empty()
        || !modified.is_empty();
    let mut src_info: Map<String, Value> = Map::new();
    src_info.insert(K_WIDTH.to_string(), Value::from(pa.get_width()));
    src_info.insert(K_HEIGHT.to_string(), Value::from(pa.get_height()));
    src_info.insert(K_DURATION_SEC.to_string(), Value::from(pa.duration_sec()));
    src_info.insert(
        K_VIDEO_TRACK_COUNT.to_string(),
        Value::from(pa.get_video_tracks().len()),
    );
    src_info.insert(
        K_AUDIO_TRACK_COUNT.to_string(),
        Value::from(pa.get_audio_tracks().len()),
    );
    src_info.insert(K_REVISION.to_string(), Value::from(rev_a));
    let mut dst_info: Map<String, Value> = Map::new();
    dst_info.insert(K_WIDTH.to_string(), Value::from(pb.get_width()));
    dst_info.insert(K_HEIGHT.to_string(), Value::from(pb.get_height()));
    dst_info.insert(K_DURATION_SEC.to_string(), Value::from(pb.duration_sec()));
    dst_info.insert(
        K_VIDEO_TRACK_COUNT.to_string(),
        Value::from(pb.get_video_tracks().len()),
    );
    dst_info.insert(
        K_AUDIO_TRACK_COUNT.to_string(),
        Value::from(pb.get_audio_tracks().len()),
    );
    dst_info.insert(K_REVISION.to_string(), Value::from(rev_b));
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_KIND.to_string(), Value::String(K_VIDEO.to_string()));
    out.insert(K_HAS_CHANGES.to_string(), Value::Bool(has_changes));
    out.insert(K_DIMENSIONS_CHANGED.to_string(), Value::Bool(dims_changed));
    out.insert(K_DURATION_DELTA_SEC.to_string(), Value::from(dur_delta));
    out.insert(K_SOURCE_INFO.to_string(), Value::Object(src_info));
    out.insert(K_TARGET_INFO.to_string(), Value::Object(dst_info));
    out.insert(K_ADDED_CLIPS.to_string(), Value::Array(added));
    out.insert(K_REMOVED_CLIPS.to_string(), Value::Array(removed));
    out.insert(K_MODIFIED_CLIPS.to_string(), Value::Array(modified));
    Value::Object(out)
}

/// Returns complete Darkroom engine capabilities, supported blend modes, combiners, color spaces and codecs.
///
/// # Returns
/// `(Option<String>, u64, Value)` - Capability descriptor JSON.
fn system_capabilities() -> (Option<String>, u64, Value) {
    let blends: Vec<Value> = BlendMode::all()
        .iter()
        .map(|b: &BlendMode| Value::String(b.key().to_string()))
        .collect();
    let combiners: Vec<Value> = vec![
        Value::String(V_MEAN.to_string()),
        Value::String(V_SIGMA.to_string()),
        Value::String(V_MEDIAN.to_string()),
        Value::String(V_MAXIMUM.to_string()),
        Value::String(V_TRAIL.to_string()),
        Value::String(V_WINSORIZED.to_string()),
        Value::String(V_KAPPA_SIGMA.to_string()),
        Value::String(V_LINEAR_FIT.to_string()),
        Value::String(V_WEIGHTED_MEAN.to_string()),
    ];
    let spaces: Vec<Value> = vec![
        Value::String(K_LINEAR_SRGB.to_string()),
        Value::String(K_DISPLAY_P3.to_string()),
        Value::String(K_ADOBE_RGB.to_string()),
        Value::String(K_ACES_CG.to_string()),
        Value::String(K_REC_2020.to_string()),
    ];
    let codecs: Vec<Value> = vec![
        Value::String(K_H264.to_string()),
        Value::String(K_H265.to_string()),
        Value::String("vp9".to_string()),
        Value::String(K_PRORES.to_string()),
        Value::String("av1".to_string()),
        Value::String(K_DNXHR.to_string()),
        Value::String("gif".to_string()),
        Value::String(K_PNG_SEQ.to_string()),
        Value::String(K_AUDIO_WAV.to_string()),
        Value::String(K_AUDIO_AAC.to_string()),
        Value::String(K_AUDIO_FLAC.to_string()),
    ];
    let mut out: Map<String, Value> = Map::new();
    out.insert(
        K_ENGINE.to_string(),
        Value::String(MCP_SERVER_NAME.to_string()),
    );
    out.insert(
        KEY_VERSION.to_string(),
        Value::String(MCP_SERVER_VERSION.to_string()),
    );
    out.insert(
        K_TOOL_COUNT.to_string(),
        Value::from(ToolCatalog::all().len()),
    );
    out.insert(K_BLEND_MODES.to_string(), Value::Array(blends));
    out.insert(K_STACK_COMBINERS.to_string(), Value::Array(combiners));
    out.insert(K_COLOR_SPACES.to_string(), Value::Array(spaces));
    out.insert(K_VIDEO_CODECS.to_string(), Value::Array(codecs));
    (None, 0, Value::Object(out))
}

/// Returns a complete structural summary of the target photo or video session.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Detailed session summary JSON.
fn inspect_summary(
    engine: &AgentEngine,
    sid: Option<&str>,
) -> Result<(Option<String>, u64, Value), String> {
    let target_sid: String = engine.resolve_session_id(sid)?;
    let entry: &SessionEntry = engine
        .get_sessions()
        .get(&target_sid)
        .ok_or_else(|| ERR_NO_SESSION.to_string())?;
    let rev: u64 = entry.get_revision();
    let mut out: Map<String, Value> = Map::new();
    out.insert(
        KEY_SESSION_ID.to_string(),
        Value::String(target_sid.clone()),
    );
    out.insert(K_REVISION.to_string(), Value::from(rev));
    out.insert(K_DIRTY.to_string(), Value::Bool(entry.is_dirty()));
    out.insert(
        K_CHECKPOINT_COUNT.to_string(),
        Value::from(entry.get_checkpoints().len()),
    );
    match entry.get_payload() {
        SessionPayload::Photo(doc) => {
            let (w, h): (u32, u32) = doc.active_image().dimensions();
            let history: Vec<Value> = doc
                .history_entries()
                .iter()
                .map(|s: &String| Value::String(s.clone()))
                .collect();
            let channels: Vec<Value> = doc
                .saved_channels()
                .into_iter()
                .map(Value::String)
                .collect();
            out.insert(K_KIND.to_string(), Value::String(K_PHOTO.to_string()));
            out.insert(K_WIDTH.to_string(), Value::from(w));
            out.insert(K_HEIGHT.to_string(), Value::from(h));
            out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
            out.insert(
                K_HAS_SELECTION.to_string(),
                Value::Bool(doc.selection().is_some()),
            );
            out.insert(K_LAYERS.to_string(), photo::layers_json(doc));
            out.insert(K_GROUP_COUNT.to_string(), Value::from(doc.groups().len()));
            out.insert(K_GUIDE_COUNT.to_string(), Value::from(doc.guides().len()));
            out.insert(
                K_ARTBOARD_COUNT.to_string(),
                Value::from(doc.artboards().len()),
            );
            out.insert(K_SLICE_COUNT.to_string(), Value::from(doc.slices().len()));
            out.insert(K_HISTORY.to_string(), Value::Array(history));
            out.insert(K_CHANNELS.to_string(), Value::Array(channels));
        }
        SessionPayload::Video(vs) => {
            let proj: &TimelineProject = vs.get_project();
            out.insert(K_KIND.to_string(), Value::String(K_VIDEO.to_string()));
            out.insert(K_WIDTH.to_string(), Value::from(proj.get_width()));
            out.insert(K_HEIGHT.to_string(), Value::from(proj.get_height()));
            out.insert("fps".to_string(), Value::from(proj.get_fps()));
            out.insert(
                K_PLAYHEAD_SEC.to_string(),
                Value::from(proj.get_playhead_sec()),
            );
            out.insert(K_DURATION_SEC.to_string(), Value::from(proj.duration_sec()));
            out.insert(
                K_TRACK_COUNT.to_string(),
                Value::from(proj.get_video_tracks().len()),
            );
            out.insert(
                K_AUDIO_TRACK_COUNT.to_string(),
                Value::from(proj.get_audio_tracks().len()),
            );
            out.insert(
                K_SUBTITLE_TRACK_COUNT.to_string(),
                Value::from(proj.get_subtitle_tracks().len()),
            );
            out.insert(
                K_MARKER_COUNT.to_string(),
                Value::from(proj.get_markers().len()),
            );
            out.insert(
                K_USE_PROXIES.to_string(),
                Value::Bool(proj.get_use_proxies()),
            );
            out.insert(K_PROJECT.to_string(), to_value(proj).unwrap_or(Value::Null));
        }
    }
    Ok((Some(target_sid), rev, Value::Object(out)))
}

/// Computes or retrieves cached multi-dimensional scopes (histogram, waveform, parade, vectorscope, zones).
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`scope_width`, `scope_height`, `vectorscope_size`, optional `time_sec`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Serialized `ImageScopes`.
fn inspect_scopes(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let sw: usize = opt_u32(args, K_SCOPE_WIDTH, 128).clamp(16, 512) as usize;
    let sh: usize = opt_u32(args, K_SCOPE_HEIGHT, 64).clamp(16, 256) as usize;
    let vsize: usize = opt_u32(args, K_VECTORSCOPE_SIZE, 64).clamp(16, 256) as usize;
    let time_opt: Option<f64> = args.get(K_TIME_SEC).and_then(Value::as_f64);
    let (target_sid, rev, scopes): (String, u64, ImageScopes) =
        get_or_compute_scopes(engine, sid, sw, sh, vsize, time_opt)?;
    let val: Value = to_value(&scopes).map_err(|_| ERR_INVALID_ARG.to_string())?;
    Ok((Some(target_sid), rev, val))
}

/// Probes complete multi-space color telemetry (Linear, sRGB8/16, Hex, HSL, HSV, Lab, OKLab, CMYK, EV) at `(x, y)`.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`x`, `y`, optional `radius`, `time_sec`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Serialized `ColorSample`.
fn inspect_probe_color(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let x: u32 = req_u32(args, "x")?;
    let y: u32 = req_u32(args, "y")?;
    let radius: u32 = opt_u32(args, K_RADIUS, 0);
    let time_opt: Option<f64> = args.get(K_TIME_SEC).and_then(Value::as_f64);
    let (target_sid, rev, img): (String, u64, Rgba32FImage) =
        render_snapshot_image(engine, sid, None, time_opt)?;
    let sample: ColorSample =
        Develop::probe_color(&img, x, y, radius).ok_or_else(|| ERR_NO_PIXEL.to_string())?;
    let val: Value = to_value(&sample).map_err(|_| ERR_INVALID_ARG.to_string())?;
    let mut out: Map<String, Value> = Map::new();
    out.insert("x".to_string(), Value::from(x));
    out.insert("y".to_string(), Value::from(y));
    out.insert(K_SAMPLE.to_string(), val);
    Ok((Some(target_sid), rev, Value::Object(out)))
}

/// Computes linear region metering stats for canvas and active selection on a photo session.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Canvas and selection metering JSON.
fn inspect_light_meter(
    engine: &AgentEngine,
    sid: Option<&str>,
) -> Result<(Option<String>, u64, Value), String> {
    read_photo(engine, sid, |doc: &Document| {
        let meter: LightMeter = doc.meter();
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_CANVAS.to_string(),
            meter.get_canvas().map_or(Value::Null, light_stats_json),
        );
        out.insert(
            K_SELECTION.to_string(),
            meter.get_selection().map_or(Value::Null, light_stats_json),
        );
        Ok(Value::Object(out))
    })
}

/// Computes exact coverage geometry for selection, active layer alpha and active layer mask.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Coverage geometry JSON.
fn inspect_coverage(
    engine: &AgentEngine,
    sid: Option<&str>,
) -> Result<(Option<String>, u64, Value), String> {
    read_photo(engine, sid, |doc: &Document| {
        let [sel, alpha, mask]: [Option<CoverageStats>; 3] = doc.coverage_stats();
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_SELECTION.to_string(),
            sel.map_or(Value::Null, coverage_stats_json),
        );
        out.insert(
            K_ALPHA.to_string(),
            alpha.map_or(Value::Null, coverage_stats_json),
        );
        out.insert(
            K_MASK.to_string(),
            mask.map_or(Value::Null, coverage_stats_json),
        );
        Ok(Value::Object(out))
    })
}

/// Inspects structured EXIF, RAW, FITS, SER, PSD or raster file metadata under sandbox enforcement.
///
/// # Arguments
/// - `&AgentEngine` - Engine state carrying sandbox configuration.
/// - `&Value` - Tool arguments (`path`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Serialized `MediaMetadata`.
fn inspect_metadata(
    engine: &AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let path: &str = req_str(args, K_PATH)?;
    let bytes: Vec<u8> = read_sandboxed_file(engine.get_sandbox(), path)?;
    let ext: &str = path.rsplit('.').next().unwrap_or("");
    let meta: MediaMetadata = Formats::inspect_metadata(&bytes, ext);
    let val: Value = to_value(&meta).map_err(|_| ERR_INVALID_ARG.to_string())?;
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_PATH.to_string(), Value::String(path.to_string()));
    out.insert(K_METADATA.to_string(), val);
    Ok((None, 0, Value::Object(out)))
}

/// Renders a downscaled PNG or JPEG visual preview with optional scopes overlay and Base64 payload.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`max_dim`, `format`, `jpeg_quality`, `time_sec`, `include_scopes_overlay`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Structured preview metadata and Base64 bytes.
fn inspect_preview_image(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let max_dim: u32 = opt_u32(args, K_MAX_DIM, 512).clamp(16, 2048);
    let fmt: String = opt_str(args, K_FORMAT)
        .unwrap_or(K_PNG_EXT)
        .to_ascii_lowercase();
    let jpeg_q: u8 = opt_u32(args, K_JPEG_QUALITY, 85).clamp(1, 100) as u8;
    let time_opt: Option<f64> = args.get(K_TIME_SEC).and_then(Value::as_f64);
    let include_overlay: bool = opt_bool(args, K_INCLUDE_SCOPES_OVERLAY, false);
    let (target_sid, rev, entry, cache_hit): (String, u64, CachedPreviewEntry, bool) =
        get_or_render_preview_entry(
            engine,
            sid,
            max_dim,
            &fmt,
            jpeg_q,
            include_overlay,
            time_opt,
        )?;
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_WIDTH.to_string(), Value::from(entry.get_width()));
    out.insert(K_HEIGHT.to_string(), Value::from(entry.get_height()));
    out.insert(
        K_SOURCE_WIDTH.to_string(),
        Value::from(entry.get_source_width()),
    );
    out.insert(
        K_SOURCE_HEIGHT.to_string(),
        Value::from(entry.get_source_height()),
    );
    out.insert(
        K_FORMAT.to_string(),
        Value::String(entry.get_format().clone()),
    );
    out.insert(
        K_MIME_TYPE.to_string(),
        Value::String(entry.get_mime_type().clone()),
    );
    out.insert(K_BYTES.to_string(), Value::from(entry.get_encoded_bytes()));
    out.insert(
        K_INCLUDE_SCOPES_OVERLAY.to_string(),
        Value::Bool(include_overlay),
    );
    out.insert(K_CACHE_HIT.to_string(), Value::Bool(cache_hit));
    out.insert(
        K_DATA_BASE64.to_string(),
        Value::String(entry.get_data_base64().as_ref().clone()),
    );
    Ok((Some(target_sid), rev, Value::Object(out)))
}

/// Computes exact quantitative visual QA metrics (PSNR dB, SSIM, MSE, MAE, Max Delta, CIEDE2000) between snapshots.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Default session ID fallback.
/// - `&Value` - Comparison arguments (`source_session_id`, `source_checkpoint`, `target_session_id`, `target_checkpoint`, `time_sec`, `include_alpha`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Quantitative visual difference report.
fn inspect_compare_snapshots(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let src_sid: Option<&str> = opt_str(args, K_SOURCE_SESSION_ID).or(sid);
    let src_cp: Option<&str> = opt_str(args, K_SOURCE_CHECKPOINT);
    let dst_sid: Option<&str> = opt_str(args, K_TARGET_SESSION_ID).or(src_sid);
    let dst_cp: Option<&str> = opt_str(args, K_TARGET_CHECKPOINT);
    let time_opt: Option<f64> = args.get(K_TIME_SEC).and_then(Value::as_f64);
    let include_alpha: bool = opt_bool(args, K_INCLUDE_ALPHA, false);
    if let Some((resolved_src, rev, view_a)) = try_borrow_photo_snapshot(engine, src_sid, src_cp)?
        && let Some((_, _, view_b)) = try_borrow_photo_snapshot(engine, dst_sid, dst_cp)?
    {
        let (wa, ha): (u32, u32) = view_a.dimensions();
        let (wb, hb): (u32, u32) = view_b.dimensions();
        if wa != wb || ha != hb {
            return Err(format!("{ERR_DIM_MISMATCH}: ({wa}x{ha}) vs ({wb}x{hb})"));
        }
        let metrics: Value = compute_image_qa_metrics(
            view_a.image(),
            view_a.mask_zero_alpha(),
            view_b.image(),
            view_b.mask_zero_alpha(),
            include_alpha,
        );
        return Ok((Some(resolved_src), rev, metrics));
    }
    let (resolved_src, rev, img_a): (String, u64, Rgba32FImage) =
        render_snapshot_image(engine, src_sid, src_cp, time_opt)?;
    let (_, _, img_b): (String, u64, Rgba32FImage) =
        render_snapshot_image(engine, dst_sid, dst_cp, time_opt)?;
    let (wa, ha): (u32, u32) = img_a.dimensions();
    let (wb, hb): (u32, u32) = img_b.dimensions();
    if wa != wb || ha != hb {
        return Err(format!("{ERR_DIM_MISMATCH}: ({wa}x{ha}) vs ({wb}x{hb})"));
    }
    let metrics: Value = compute_image_qa_metrics(&img_a, false, &img_b, false, include_alpha);
    Ok((Some(resolved_src), rev, metrics))
}

/// Returns the lazily initialized 1025-entry CIEDE2000 hue-angle `(T, -sin(2*dTheta))` LUT over `[0, 360]`.
///
/// # Returns
/// `&'static [(f32, f32); HUE_LUT_LEN]` - Precomputed hue weighting table.
fn ciede_hue_lut() -> &'static [(f32, f32); HUE_LUT_LEN] {
    CIEDE_HUE_LUT
        .get_or_init(|| {
            let mut table: Box<[(f32, f32); HUE_LUT_LEN]> = vec![(1.0_f32, 0.0_f32); HUE_LUT_LEN]
                .into_boxed_slice()
                .try_into()
                .unwrap_or_else(|_| unreachable!());
            for (idx, slot) in table.iter_mut().enumerate() {
                let h: f64 = (idx as f64) * 360.0 / ((HUE_LUT_LEN - 1) as f64);
                let t: f64 = 1.0 - 0.17 * (h - 30.0).to_radians().cos()
                    + 0.24 * (2.0 * h).to_radians().cos()
                    + 0.32 * (3.0 * h + 6.0).to_radians().cos()
                    - 0.20 * (4.0 * h - 63.0).to_radians().cos();
                let d_theta: f64 = 30.0 * (-((h - 275.0) / 25.0).powi(2)).exp();
                let rt_sin: f64 = -(2.0 * d_theta).to_radians().sin();
                *slot = (t as f32, rt_sin as f32);
            }
            table
        })
        .as_ref()
}

/// Evaluates positive cube root with a shift-add `/3` bit seed and one Halley iteration (`< 2.6e-5` rel err).
///
/// # Arguments
/// - `f32` - Strictly positive finite value.
///
/// # Returns
/// `f32` - Cube root `x^(1/3)`.
fn fast_cbrt_pos(x: f32) -> f32 {
    let bits: u32 = x.to_bits();
    if bits >= 0x7d00_0000 {
        return x.cbrt();
    }
    let mut q: u32 = (bits >> 2) + (bits >> 4);
    q = q.wrapping_add(q >> 4);
    q = q.wrapping_add(q >> 8);
    q = q.wrapping_add(q >> 16);
    let y0: f32 = f32::from_bits(q.wrapping_add(0x2a51_7d47));
    let y0_3: f32 = y0 * y0 * y0;
    y0 * ((y0_3 + 2.0 * x) / (2.0 * y0_3 + x))
}

/// Evaluates CIE Lab `f(t)` for 4 lanes in lockstep using branchless 1-Halley cube root (NEON autovectorizable).
///
/// # Arguments
/// - `[f32; 4]` - Four normalized tristimulus ratios.
///
/// # Returns
/// `[f32; 4]` - Four nonlinear CIE Lab transfer outputs.
fn fast_lab_f_quad(vals: [f32; 4]) -> [f32; 4] {
    let all_normal: bool = vals[0].is_finite()
        && vals[1].is_finite()
        && vals[2].is_finite()
        && vals[3].is_finite()
        && vals[0] < 1.0e28
        && vals[1] < 1.0e28
        && vals[2] < 1.0e28
        && vals[3] < 1.0e28;
    if !all_normal {
        return [
            fast_lab_f(vals[0]),
            fast_lab_f(vals[1]),
            fast_lab_f(vals[2]),
            fast_lab_f(vals[3]),
        ];
    }
    let mut out: [f32; 4] = [0.0; 4];
    for lane in 0..4_usize {
        let t: f32 = vals[lane].max(0.0);
        let t_pos: f32 = t.max(0.008_856);
        let bits: u32 = t_pos.to_bits();
        let mut q: u32 = (bits >> 2) + (bits >> 4);
        q = q.wrapping_add(q >> 4);
        q = q.wrapping_add(q >> 8);
        q = q.wrapping_add(q >> 16);
        let y0: f32 = f32::from_bits(q.wrapping_add(0x2a51_7d47));
        let y0_3: f32 = y0 * y0 * y0;
        let cb: f32 = y0 * ((y0_3 + 2.0 * t_pos) / (2.0 * y0_3 + t_pos));
        let lin: f32 = 7.787 * t + 16.0 / 116.0;
        out[lane] = if t > 0.008_856 { cb } else { lin };
    }
    out
}

/// Evaluates linear-to-sRGB transfer for 4 lanes in lockstep using pure ALU `t = x^(1/4)` degree-5 polynomial.
///
/// # Arguments
/// - `[f32; 4]` - Four linear sRGB channel values.
///
/// # Returns
/// `[f32; 4]` - Four sRGB values in `0.0..=1.0` (max error `< 4.3e-5`, zero LUT loads).
fn fast_srgb_quad(vals: [f32; 4]) -> [f32; 4] {
    let mut out: [f32; 4] = [0.0; 4];
    for lane in 0..4_usize {
        let raw: f32 = vals[lane];
        let v: f32 = if raw.is_finite() {
            raw.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let t: f32 = v.max(0.003_130_8).sqrt().sqrt();
        let poly: f32 = SRGB_POLY_C0
            + t * (SRGB_POLY_C1
                + t * (SRGB_POLY_C2 + t * (SRGB_POLY_C3 + t * (SRGB_POLY_C4 + t * SRGB_POLY_C5))));
        let res: f32 = if v <= 0.003_130_8 { v * 12.92 } else { poly };
        out[lane] = res.clamp(0.0, 1.0);
    }
    out
}

/// Evaluates CIE Lab `f(t)` using register-only `fast_cbrt_pos` (zero LUT cache pressure, `< 3e-5` rel error).
///
/// # Arguments
/// - `f32` - Normalized tristimulus ratio.
///
/// # Returns
/// `f32` - Nonlinear Lab transfer value.
fn fast_lab_f(t: f32) -> f32 {
    if !t.is_finite() || t <= 0.008_856 {
        let clamped: f32 = if t.is_finite() { t.max(0.0) } else { 0.0 };
        return 7.787 * clamped + 16.0 / 116.0;
    }
    fast_cbrt_pos(t)
}

/// Converts a linear sRGB triplet to CIE Lab (D65) using pre-normalized matrices and register-only `fast_lab_f`.
///
/// # Arguments
/// - `[f32; 3]` - Linear sRGB pixel.
///
/// # Returns
/// `[f32; 3]` - CIE Lab `[L*, a*, b*]`.
fn fast_linear_to_lab(rgb: [f32; 3]) -> [f32; 3] {
    let r: f32 = if rgb[0].is_finite() {
        rgb[0].max(0.0)
    } else {
        0.0
    };
    let g: f32 = if rgb[1].is_finite() {
        rgb[1].max(0.0)
    } else {
        0.0
    };
    let b: f32 = if rgb[2].is_finite() {
        rgb[2].max(0.0)
    } else {
        0.0
    };
    let xn: f32 = SRGB_TO_XYZ_D65_X[0] * r + SRGB_TO_XYZ_D65_X[1] * g + SRGB_TO_XYZ_D65_X[2] * b;
    let yn: f32 = SRGB_TO_XYZ_D65_Y[0] * r + SRGB_TO_XYZ_D65_Y[1] * g + SRGB_TO_XYZ_D65_Y[2] * b;
    let zn: f32 = SRGB_TO_XYZ_D65_Z[0] * r + SRGB_TO_XYZ_D65_Z[1] * g + SRGB_TO_XYZ_D65_Z[2] * b;
    let fx: f32 = fast_lab_f(xn);
    let fy: f32 = fast_lab_f(yn);
    let fz: f32 = fast_lab_f(zn);
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

/// Evaluates `atan2(y, x)` in degrees within `[0.0, 360.0)` via a degree-9 minimax polynomial (error `< 0.005 deg`).
///
/// # Arguments
/// - `f32` - Y component (`b*`).
/// - `f32` - X component (`a*'`).
///
/// # Returns
/// `f32` - Hue angle in `[0.0, 360.0)`.
fn fast_atan2_deg(y: f32, x: f32) -> f32 {
    let ax: f32 = x.abs();
    let ay: f32 = y.abs();
    let max_v: f32 = ax.max(ay);
    if max_v <= 1.0e-12 {
        return 0.0;
    }
    let z: f32 = ax.min(ay) / max_v;
    let z2: f32 = z * z;
    let poly: f32 = z
        * (0.999_866
            + z2 * (-0.330_299_5 + z2 * (0.180_141 + z2 * (-0.085_133 + z2 * 0.020_835_1))));
    let mut rad: f32 = if ay > ax { FRAC_PI_2 - poly } else { poly };
    if x < 0.0 {
        rad = PI - rad;
    }
    if y < 0.0 {
        rad = -rad;
    }
    let deg: f32 = rad * RAD_TO_DEG_F32;
    if deg < 0.0 {
        deg + 360.0
    } else if deg >= 360.0 {
        deg - 360.0
    } else {
        deg
    }
}

/// Evaluates `atan2(y, x)` in degrees for 4 lanes in lockstep (branchless NEON autovectorizable, `< 0.005 deg` err).
///
/// # Arguments
/// - `[f32; 4]` - Four Y components (`b*`).
/// - `[f32; 4]` - Four X components (`a*'`).
///
/// # Returns
/// `[f32; 4]` - Four hue angles in `[0.0, 360.0)`.
fn fast_atan2_deg_quad(ys: [f32; 4], xs: [f32; 4]) -> [f32; 4] {
    let mut out: [f32; 4] = [0.0; 4];
    for lane in 0..4_usize {
        let x: f32 = xs[lane];
        let y: f32 = ys[lane];
        let ax: f32 = x.abs();
        let ay: f32 = y.abs();
        let max_v: f32 = ax.max(ay);
        let safe_max: f32 = max_v.max(1.0e-12);
        let z: f32 = ax.min(ay) / safe_max;
        let z2: f32 = z * z;
        let poly: f32 = z
            * (0.999_866
                + z2 * (-0.330_299_5 + z2 * (0.180_141 + z2 * (-0.085_133 + z2 * 0.020_835_1))));
        let mut rad: f32 = if ay > ax { FRAC_PI_2 - poly } else { poly };
        if x < 0.0 {
            rad = PI - rad;
        }
        if y < 0.0 {
            rad = -rad;
        }
        let deg: f32 = rad * RAD_TO_DEG_F32;
        let wrapped: f32 = if deg < 0.0 { deg + 360.0 } else { deg };
        out[lane] = if max_v <= 1.0e-12 { 0.0 } else { wrapped };
    }
    out
}

/// Computes Sharma et al. (2005) CIEDE2000 color difference for 4 pixel pairs in lockstep (planar NEON SIMD).
///
/// # Arguments
/// - `[[f32; 4]; 3]` - Planar CIE Lab `[L[4], a[4], b[4]]` for reference quad.
/// - `[[f32; 4]; 3]` - Planar CIE Lab `[L[4], a[4], b[4]]` for target quad.
/// - `&[(f32, f32); HUE_LUT_LEN]` - Pre-fetched hue `(T, -sin(2*dTheta))` table.
///
/// # Returns
/// `[f32; 4]` - Four non-negative CIEDE2000 perceptual color differences.
fn fast_ciede2000_quad(
    lab1: [[f32; 4]; 3],
    lab2: [[f32; 4]; 3],
    hue_lut: &[(f32, f32); HUE_LUT_LEN],
) -> [f32; 4] {
    let l1: [f32; 4] = lab1[0];
    let a1: [f32; 4] = lab1[1];
    let b1: [f32; 4] = lab1[2];
    let l2: [f32; 4] = lab2[0];
    let a2: [f32; 4] = lab2[1];
    let b2: [f32; 4] = lab2[2];
    let mut a1p: [f32; 4] = [0.0; 4];
    let mut a2p: [f32; 4] = [0.0; 4];
    let mut c1p: [f32; 4] = [0.0; 4];
    let mut c2p: [f32; 4] = [0.0; 4];
    for i in 0..4_usize {
        let c1: f32 = (a1[i] * a1[i] + b1[i] * b1[i]).sqrt();
        let c2: f32 = (a2[i] * a2[i] + b2[i] * b2[i]).sqrt();
        let c_bar: f32 = 0.5 * (c1 + c2);
        let c2_p: f32 = c_bar * c_bar;
        let c7: f32 = c2_p * c2_p * c2_p * c_bar;
        let g: f32 = 0.5 * (1.0 - (c7 / (c7 + POW25_7_F32)).sqrt());
        let g1: f32 = 1.0 + g;
        a1p[i] = g1 * a1[i];
        a2p[i] = g1 * a2[i];
        c1p[i] = (a1p[i] * a1p[i] + b1[i] * b1[i]).sqrt();
        c2p[i] = (a2p[i] * a2p[i] + b2[i] * b2[i]).sqrt();
    }
    let h1p: [f32; 4] = fast_atan2_deg_quad(b1, a1p);
    let h2p: [f32; 4] = fast_atan2_deg_quad(b2, a2p);
    let mut h_bar_p: [f32; 4] = [0.0; 4];
    let mut d_big_h_p: [f32; 4] = [0.0; 4];
    for i in 0..4_usize {
        let c_prod: f32 = c1p[i] * c2p[i];
        let dot: f32 = a1p[i] * a2p[i] + b1[i] * b2[i];
        let mag_dh: f32 = (2.0 * (c_prod - dot)).max(0.0).sqrt();
        let cross: f32 = a1p[i] * b2[i] - b1[i] * a2p[i];
        let signed_dh: f32 = if cross < 0.0 { -mag_dh } else { mag_dh };
        d_big_h_p[i] = if c_prod <= 1.0e-10 { 0.0 } else { signed_dh };
        let h_sum: f32 = h1p[i] + h2p[i];
        let h_avg: f32 = if (h1p[i] - h2p[i]).abs() <= 180.0 {
            0.5 * h_sum
        } else if h_sum < 360.0 {
            0.5 * (h_sum + 360.0)
        } else {
            0.5 * (h_sum - 360.0)
        };
        h_bar_p[i] = if c_prod <= 1.0e-10 { h_sum } else { h_avg };
    }
    let mut t_arr: [f32; 4] = [1.0; 4];
    let mut rt_sin_arr: [f32; 4] = [0.0; 4];
    for i in 0..4_usize {
        let h_scaled: f32 = (h_bar_p[i] * HUE_LUT_SCALE).clamp(0.0, (HUE_LUT_LEN - 2) as f32);
        let h_lo: usize = h_scaled as usize;
        let h_frac: f32 = h_scaled - (h_lo as f32);
        let (t0, r0): (f32, f32) = hue_lut[h_lo];
        let (t1, r1): (f32, f32) = hue_lut[h_lo + 1];
        t_arr[i] = t0 + h_frac * (t1 - t0);
        rt_sin_arr[i] = r0 + h_frac * (r1 - r0);
    }
    let mut out: [f32; 4] = [0.0; 4];
    for i in 0..4_usize {
        let dl_p: f32 = l2[i] - l1[i];
        let dc_p: f32 = c2p[i] - c1p[i];
        let l_bar_p: f32 = 0.5 * (l1[i] + l2[i]);
        let l_m50: f32 = l_bar_p - 50.0;
        let l_m50_sq: f32 = l_m50 * l_m50;
        let s_l: f32 = 1.0 + (0.015 * l_m50_sq) / (20.0 + l_m50_sq).sqrt();
        let c_bar_p: f32 = 0.5 * (c1p[i] + c2p[i]);
        let cp2: f32 = c_bar_p * c_bar_p;
        let cp7: f32 = cp2 * cp2 * cp2 * c_bar_p;
        let r_c: f32 = 2.0 * (cp7 / (cp7 + POW25_7_F32)).sqrt();
        let s_c: f32 = 1.0 + 0.045 * c_bar_p;
        let s_h: f32 = 1.0 + 0.015 * c_bar_p * t_arr[i];
        let r_t: f32 = rt_sin_arr[i] * r_c;
        let term_l: f32 = dl_p / s_l;
        let term_c: f32 = dc_p / s_c;
        let term_h: f32 = d_big_h_p[i] / s_h;
        out[i] = (term_l * term_l + term_c * term_c + term_h * term_h + r_t * term_c * term_h)
            .max(0.0)
            .sqrt();
    }
    out
}

/// Computes Sharma et al. (2005) CIEDE2000 color difference in `f32` with neutral fast-path and algebraic hue delta.
///
/// # Arguments
/// - `[f32; 3]` - First CIE Lab color `[L*, a*, b*]`.
/// - `[f32; 3]` - Second CIE Lab color `[L*, a*, b*]`.
/// - `&[(f32, f32); HUE_LUT_LEN]` - Pre-fetched hue `(T, -sin(2*dTheta))` table.
///
/// # Returns
/// `f32` - Accurate non-negative CIEDE2000 distance.
fn fast_ciede2000_f32(lab1: [f32; 3], lab2: [f32; 3], hue_lut: &[(f32, f32); HUE_LUT_LEN]) -> f32 {
    let l1: f32 = lab1[0];
    let a1: f32 = lab1[1];
    let b1: f32 = lab1[2];
    let l2: f32 = lab2[0];
    let a2: f32 = lab2[1];
    let b2: f32 = lab2[2];
    let dl_p: f32 = l2 - l1;
    let l_bar_p: f32 = 0.5 * (l1 + l2);
    let l_minus_50: f32 = l_bar_p - 50.0;
    let l_minus_50_sq: f32 = l_minus_50 * l_minus_50;
    let s_l: f32 = 1.0 + (0.015 * l_minus_50_sq) / (20.0 + l_minus_50_sq).sqrt();
    let c1_sq: f32 = a1 * a1 + b1 * b1;
    let c2_sq: f32 = a2 * a2 + b2 * b2;
    if c1_sq <= 1.0e-8 && c2_sq <= 1.0e-8 {
        return (dl_p / s_l).abs();
    }
    let c1: f32 = c1_sq.sqrt();
    let c2: f32 = c2_sq.sqrt();
    let c_bar: f32 = 0.5 * (c1 + c2);
    let c_bar2: f32 = c_bar * c_bar;
    let c_bar7: f32 = c_bar2 * c_bar2 * c_bar2 * c_bar;
    let g: f32 = 0.5 * (1.0 - (c_bar7 / (c_bar7 + POW25_7_F32)).sqrt());
    let a1p: f32 = (1.0 + g) * a1;
    let a2p: f32 = (1.0 + g) * a2;
    let c1p: f32 = (a1p * a1p + b1 * b1).sqrt();
    let c2p: f32 = (a2p * a2p + b2 * b2).sqrt();
    let dc_p: f32 = c2p - c1p;
    let c_prod: f32 = c1p * c2p;
    let h1p: f32 = if c1p <= 1.0e-6 {
        0.0
    } else {
        fast_atan2_deg(b1, a1p)
    };
    let h2p: f32 = if c2p <= 1.0e-6 {
        0.0
    } else {
        fast_atan2_deg(b2, a2p)
    };
    let (d_big_h_p, h_bar_p): (f32, f32) = if c_prod <= 1.0e-10 {
        (0.0, h1p + h2p)
    } else {
        let dot: f32 = a1p * a2p + b1 * b2;
        let mag_dh: f32 = (2.0 * (c_prod - dot)).max(0.0).sqrt();
        let cross: f32 = a1p * b2 - b1 * a2p;
        let d_h: f32 = if cross < 0.0 { -mag_dh } else { mag_dh };
        let h_avg: f32 = if (h1p - h2p).abs() <= 180.0 {
            0.5 * (h1p + h2p)
        } else if h1p + h2p < 360.0 {
            0.5 * (h1p + h2p + 360.0)
        } else {
            0.5 * (h1p + h2p - 360.0)
        };
        (d_h, h_avg)
    };
    let h_scaled: f32 = (h_bar_p * HUE_LUT_SCALE).clamp(0.0, (HUE_LUT_LEN - 2) as f32);
    let h_lo: usize = h_scaled as usize;
    let h_frac: f32 = h_scaled - (h_lo as f32);
    let (t0, r0): (f32, f32) = hue_lut[h_lo];
    let (t1, r1): (f32, f32) = hue_lut[h_lo + 1];
    let t: f32 = t0 + h_frac * (t1 - t0);
    let rt_sin: f32 = r0 + h_frac * (r1 - r0);
    let c_bar_p: f32 = 0.5 * (c1p + c2p);
    let c_bar_p2: f32 = c_bar_p * c_bar_p;
    let c_bar_p7: f32 = c_bar_p2 * c_bar_p2 * c_bar_p2 * c_bar_p;
    let r_c: f32 = 2.0 * (c_bar_p7 / (c_bar_p7 + POW25_7_F32)).sqrt();
    let s_c: f32 = 1.0 + 0.045 * c_bar_p;
    let s_h: f32 = 1.0 + 0.015 * c_bar_p * t;
    let r_t: f32 = rt_sin * r_c;
    let term_l: f32 = dl_p / s_l;
    let term_c: f32 = dc_p / s_c;
    let term_h: f32 = d_big_h_p / s_h;
    (term_l * term_l + term_c * term_c + term_h * term_h + r_t * term_c * term_h)
        .max(0.0)
        .sqrt()
}

/// Computes exact PSNR (dB), windowed SSIM, MSE, MAE, Max Delta and CIEDE2000 (mean/P95/max).
///
/// # Arguments
/// - `&Rgba32FImage` - Reference linear RGBA32F image.
/// - `bool` - True when zero-alpha pixels in `img_a` must mask RGB to zero.
/// - `&Rgba32FImage` - Target linear RGBA32F image of identical dimensions.
/// - `bool` - True when zero-alpha pixels in `img_b` must mask RGB to zero.
/// - `bool` - Whether alpha participates in MSE/MAE/Max Delta calculations.
///
/// # Returns
/// `Value` - Structured JSON visual QA metrics object.
pub(crate) fn compute_image_qa_metrics(
    img_a: &Rgba32FImage,
    mask_a: bool,
    img_b: &Rgba32FImage,
    mask_b: bool,
    include_alpha: bool,
) -> Value {
    let (w, h): (u32, u32) = img_a.dimensions();
    let count: usize = (w as usize).saturating_mul(h as usize).max(1);
    let channels: usize = if include_alpha { 4 } else { 3 };
    if img_a.as_raw().as_ptr() == img_b.as_raw().as_ptr() && mask_a == mask_b {
        return build_qa_metrics_json(&QaMetricsSummary {
            width: w,
            height: h,
            count,
            channels,
            sq_sum: 0.0,
            abs_sum: 0.0,
            max_delta: 0.0,
            ssim: 1.0,
            de_mean: 0.0,
            de_p95: 0.0,
            de_max: 0.0,
        });
    }
    if count <= LARGE_QA_PIXEL_THRESHOLD || w.min(h) < 8 {
        return compute_small_image_qa_metrics(img_a, mask_a, img_b, mask_b, include_alpha);
    }
    compute_large_image_qa_metrics_parallel(img_a, mask_a, img_b, mask_b, include_alpha)
}

/// Sanitizes a linear RGB channel value for visual QA comparison, clamping non-finite and negative values to zero.
///
/// # Arguments
/// - `f32` - Raw linear RGB channel sample.
///
/// # Returns
/// `f32` - Finite non-negative linear channel sample.
fn sanitize_qa_channel(v: f32) -> f32 {
    if v.is_finite() { v.max(0.0) } else { 0.0 }
}

/// Computes bit-exact small-image or thin-strip QA metrics (`<= 65536` px or `w < 8 || h < 8`) with O(N) `select_nth_unstable_by` P95.
///
/// # Arguments
/// - `&Rgba32FImage` - Reference linear RGBA32F image.
/// - `bool` - True when zero-alpha pixels in `img_a` must mask RGB to zero.
/// - `&Rgba32FImage` - Target linear RGBA32F image.
/// - `bool` - True when zero-alpha pixels in `img_b` must mask RGB to zero.
/// - `bool` - Whether alpha participates in MSE/MAE/Max Delta calculations.
///
/// # Returns
/// `Value` - Structured JSON visual QA metrics object.
fn compute_small_image_qa_metrics(
    img_a: &Rgba32FImage,
    mask_a: bool,
    img_b: &Rgba32FImage,
    mask_b: bool,
    include_alpha: bool,
) -> Value {
    let (w, h): (u32, u32) = img_a.dimensions();
    let count: usize = (w as usize).saturating_mul(h as usize).max(1);
    let channels: usize = if include_alpha { 4 } else { 3 };
    let srgb_lut: &[f32; 16385] = linear_to_srgb_f32_lut();
    let hue_lut: &[(f32, f32); HUE_LUT_LEN] = ciede_hue_lut();
    let raw_a: &[f32] = img_a.as_raw();
    let raw_b: &[f32] = img_b.as_raw();
    let mut sq_sum: f64 = 0.0;
    let mut abs_sum: f64 = 0.0;
    let mut max_delta: f64 = 0.0;
    let mut luma_a: Vec<f64> = Vec::with_capacity(count);
    let mut luma_b: Vec<f64> = Vec::with_capacity(count);
    let mut delta_es: Vec<f64> = Vec::with_capacity(count);
    let mut de_sum: f64 = 0.0;
    let mut de_max: f64 = 0.0;
    for i in 0..count {
        let base: usize = i * 4;
        let aa: f32 = if raw_a[base + 3].is_finite() {
            raw_a[base + 3].clamp(0.0, 1.0)
        } else {
            0.0
        };
        let ba: f32 = if raw_b[base + 3].is_finite() {
            raw_b[base + 3].clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (ar, ag, ab): (f32, f32, f32) = if mask_a && aa <= 0.0 {
            (0.0, 0.0, 0.0)
        } else {
            (
                sanitize_qa_channel(raw_a[base]),
                sanitize_qa_channel(raw_a[base + 1]),
                sanitize_qa_channel(raw_a[base + 2]),
            )
        };
        let (br, bg, bb): (f32, f32, f32) = if mask_b && ba <= 0.0 {
            (0.0, 0.0, 0.0)
        } else {
            (
                sanitize_qa_channel(raw_b[base]),
                sanitize_qa_channel(raw_b[base + 1]),
                sanitize_qa_channel(raw_b[base + 2]),
            )
        };
        let sa: [f64; 4] = [
            f64::from(fast_linear_to_srgb_f32(ar, srgb_lut)),
            f64::from(fast_linear_to_srgb_f32(ag, srgb_lut)),
            f64::from(fast_linear_to_srgb_f32(ab, srgb_lut)),
            f64::from(aa),
        ];
        let sb: [f64; 4] = [
            f64::from(fast_linear_to_srgb_f32(br, srgb_lut)),
            f64::from(fast_linear_to_srgb_f32(bg, srgb_lut)),
            f64::from(fast_linear_to_srgb_f32(bb, srgb_lut)),
            f64::from(ba),
        ];
        for c in 0..channels {
            let d: f64 = (sa[c] - sb[c]).abs();
            sq_sum += d * d;
            abs_sum += d;
            if d > max_delta {
                max_delta = d;
            }
        }
        luma_a.push(0.2126 * sa[0] + 0.7152 * sa[1] + 0.0722 * sa[2]);
        luma_b.push(0.2126 * sb[0] + 0.7152 * sb[1] + 0.0722 * sb[2]);
        let de: f64 = if (ar - br).abs() <= 1.0e-7
            && (ag - bg).abs() <= 1.0e-7
            && (ab - bb).abs() <= 1.0e-7
        {
            0.0
        } else {
            let la: [f32; 3] = fast_linear_to_lab([ar, ag, ab]);
            let lb: [f32; 3] = fast_linear_to_lab([br, bg, bb]);
            f64::from(fast_ciede2000_f32(la, lb, hue_lut))
        };
        de_sum += de;
        if de > de_max {
            de_max = de;
        }
        delta_es.push(de);
    }
    let ssim: f64 = compute_windowed_ssim(&luma_a, &luma_b, w as usize, h as usize);
    let p95_idx: usize = (((delta_es.len().saturating_sub(1)) as f64) * 0.95).round() as usize;
    let de_p95: f64 = if delta_es.is_empty() {
        0.0
    } else {
        let (_, nth, _): (&mut [f64], &mut f64, &mut [f64]) =
            delta_es.select_nth_unstable_by(p95_idx, |a: &f64, b: &f64| a.total_cmp(b));
        *nth
    };
    build_qa_metrics_json(&QaMetricsSummary {
        width: w,
        height: h,
        count,
        channels,
        sq_sum,
        abs_sum,
        max_delta,
        ssim,
        de_mean: de_sum / (count as f64),
        de_p95,
        de_max,
    })
}

/// Computes Rayon-parallel register-tiled 8x8 QA metrics (`> 65536` px with `w >= 8 && h >= 8`, sub-20ms on 4K with zero per-strip allocs).
///
/// # Arguments
/// - `&Rgba32FImage` - Reference linear RGBA32F image.
/// - `bool` - True when zero-alpha pixels in `img_a` must mask RGB to zero.
/// - `&Rgba32FImage` - Target linear RGBA32F image.
/// - `bool` - True when zero-alpha pixels in `img_b` must mask RGB to zero.
/// - `bool` - Whether alpha participates in MSE/MAE/Max Delta calculations.
///
/// # Returns
/// `Value` - Structured JSON visual QA metrics object.
fn compute_large_image_qa_metrics_parallel(
    img_a: &Rgba32FImage,
    mask_a: bool,
    img_b: &Rgba32FImage,
    mask_b: bool,
    include_alpha: bool,
) -> Value {
    let (w, h): (u32, u32) = img_a.dimensions();
    let wu: usize = w as usize;
    let hu: usize = h as usize;
    let count: usize = wu.saturating_mul(hu).max(1);
    let channels: usize = if include_alpha { 4 } else { 3 };
    let srgb_lut: &[f32; 16385] = linear_to_srgb_f32_lut();
    let hue_lut: &[(f32, f32); HUE_LUT_LEN] = ciede_hue_lut();
    let raw_a: &[f32] = img_a.as_raw();
    let raw_b: &[f32] = img_b.as_raw();
    let strip_count: usize = hu.div_ceil(8);
    let row_floats: usize = wu * 4;
    let block_cols: usize = wu / 8;
    let ssim_max_x: usize = block_cols * 8;
    let hist_scale_f64: f64 = ((DE_HIST_BINS - 1) as f64) / DE_HIST_MAX;
    let ctx: QaPixelContext<'_> = QaPixelContext {
        raw_a,
        raw_b,
        mask_a,
        mask_b,
        include_alpha,
        srgb_lut,
        hue_lut,
        hist_scale: hist_scale_f64 as f32,
    };
    let reduced: QaStripStats = (0..strip_count)
        .into_par_iter()
        .fold(
            || QaStripStats {
                sq_sum: 0.0,
                abs_sum: 0.0,
                max_delta: 0.0,
                de_sum: 0.0,
                de_max: 0.0,
                ssim_sum: 0.0,
                ssim_windows: 0,
                de_hist: vec![0_u32; DE_HIST_BINS],
                last_bin: 0,
                last_run: 0,
            },
            |mut acc: QaStripStats, strip_idx: usize| {
                let y0: usize = strip_idx * 8;
                let y1: usize = (y0 + 8).min(hu);
                let full_strip: bool = (y1 - y0) == 8 && block_cols > 0;
                if full_strip {
                    let inv_n: f64 = 1.0 / 64.0;
                    for bx in 0..block_cols {
                        let x0: usize = bx * 8;
                        let mut b_sa: f64 = 0.0;
                        let mut b_sb: f64 = 0.0;
                        let mut b_sa2: f64 = 0.0;
                        let mut b_sb2: f64 = 0.0;
                        let mut b_sab: f64 = 0.0;
                        let mut t_sq: f32 = 0.0;
                        let mut t_abs: f32 = 0.0;
                        let mut t_max: f32 = 0.0;
                        let mut t_de_sum: f32 = 0.0;
                        let mut t_de_max: f32 = 0.0;
                        for dy in 0..8_usize {
                            let row_off: usize = (y0 + dy) * row_floats + x0 * 4;
                            for qx in [0_usize, 4_usize] {
                                let (la_q, lb_q, sq_q, abs_q, max_q, de_q): (
                                    [f32; 4],
                                    [f32; 4],
                                    f32,
                                    f32,
                                    f32,
                                    [f32; 4],
                                ) = eval_qa_quad_f32(&ctx, row_off + qx * 4, &mut acc);
                                for lane in 0..4_usize {
                                    let la_v: f64 = f64::from(la_q[lane]);
                                    let lb_v: f64 = f64::from(lb_q[lane]);
                                    b_sa += la_v;
                                    b_sb += lb_v;
                                    b_sa2 += la_v * la_v;
                                    b_sb2 += lb_v * lb_v;
                                    b_sab += la_v * lb_v;
                                    let de_v: f32 = de_q[lane];
                                    t_de_sum += de_v;
                                    if de_v > t_de_max {
                                        t_de_max = de_v;
                                    }
                                }
                                t_sq += sq_q;
                                t_abs += abs_q;
                                if max_q > t_max {
                                    t_max = max_q;
                                }
                            }
                        }
                        acc.sq_sum += f64::from(t_sq);
                        acc.abs_sum += f64::from(t_abs);
                        if f64::from(t_max) > acc.max_delta {
                            acc.max_delta = f64::from(t_max);
                        }
                        acc.de_sum += f64::from(t_de_sum);
                        if f64::from(t_de_max) > acc.de_max {
                            acc.de_max = f64::from(t_de_max);
                        }
                        let mu_a: f64 = b_sa * inv_n;
                        let mu_b: f64 = b_sb * inv_n;
                        let var_a: f64 = (b_sa2 * inv_n - mu_a * mu_a).max(0.0);
                        let var_b: f64 = (b_sb2 * inv_n - mu_b * mu_b).max(0.0);
                        let max_cov: f64 = (var_a * var_b).sqrt();
                        let cov_ab: f64 = (b_sab * inv_n - mu_a * mu_b).clamp(-max_cov, max_cov);
                        let num: f64 = (2.0 * mu_a * mu_b + SSIM_C1) * (2.0 * cov_ab + SSIM_C2);
                        let den: f64 =
                            (mu_a * mu_a + mu_b * mu_b + SSIM_C1) * (var_a + var_b + SSIM_C2);
                        acc.ssim_sum += if den.abs() > 1.0e-12 { num / den } else { 1.0 };
                    }
                    acc.ssim_windows += block_cols;
                    if ssim_max_x < wu {
                        for y in y0..y1 {
                            let row_off: usize = y * row_floats;
                            for x in ssim_max_x..wu {
                                let (_, _, sq, abs_d, m_d, de): (f32, f32, f32, f32, f32, f32) =
                                    eval_qa_pixel_f32(&ctx, row_off + x * 4, &mut acc);
                                acc.sq_sum += f64::from(sq);
                                acc.abs_sum += f64::from(abs_d);
                                if f64::from(m_d) > acc.max_delta {
                                    acc.max_delta = f64::from(m_d);
                                }
                                acc.de_sum += f64::from(de);
                                if f64::from(de) > acc.de_max {
                                    acc.de_max = f64::from(de);
                                }
                            }
                        }
                    }
                } else {
                    for y in y0..y1 {
                        let row_off: usize = y * row_floats;
                        for x in 0..wu {
                            let (_, _, sq, abs_d, m_d, de): (f32, f32, f32, f32, f32, f32) =
                                eval_qa_pixel_f32(&ctx, row_off + x * 4, &mut acc);
                            acc.sq_sum += f64::from(sq);
                            acc.abs_sum += f64::from(abs_d);
                            if f64::from(m_d) > acc.max_delta {
                                acc.max_delta = f64::from(m_d);
                            }
                            acc.de_sum += f64::from(de);
                            if f64::from(de) > acc.de_max {
                                acc.de_max = f64::from(de);
                            }
                        }
                    }
                }
                flush_de_hist_run(&mut acc);
                acc
            },
        )
        .reduce(
            || QaStripStats {
                sq_sum: 0.0,
                abs_sum: 0.0,
                max_delta: 0.0,
                de_sum: 0.0,
                de_max: 0.0,
                ssim_sum: 0.0,
                ssim_windows: 0,
                de_hist: vec![0_u32; DE_HIST_BINS],
                last_bin: 0,
                last_run: 0,
            },
            |mut a: QaStripStats, mut b: QaStripStats| {
                flush_de_hist_run(&mut a);
                flush_de_hist_run(&mut b);
                a.sq_sum += b.sq_sum;
                a.abs_sum += b.abs_sum;
                if b.max_delta > a.max_delta {
                    a.max_delta = b.max_delta;
                }
                a.de_sum += b.de_sum;
                if b.de_max > a.de_max {
                    a.de_max = b.de_max;
                }
                a.ssim_sum += b.ssim_sum;
                a.ssim_windows += b.ssim_windows;
                for (dst, &src) in a.de_hist.iter_mut().zip(b.de_hist.iter()) {
                    *dst = dst.saturating_add(src);
                }
                a
            },
        );
    let ssim: f64 = if reduced.get_ssim_windows() == 0 {
        1.0
    } else {
        reduced.get_ssim_sum() / (reduced.get_ssim_windows() as f64)
    };
    let target_rank: u64 = (((count.saturating_sub(1)) as f64) * 0.95).round() as u64;
    let mut running: u64 = 0;
    let mut de_p95: f64 = reduced.get_de_max();
    for (bin, &freq) in reduced.get_de_hist().iter().enumerate() {
        running = running.saturating_add(u64::from(freq));
        if running > target_rank {
            de_p95 = ((bin as f64) / hist_scale_f64).min(reduced.get_de_max());
            break;
        }
    }
    build_qa_metrics_json(&QaMetricsSummary {
        width: w,
        height: h,
        count,
        channels,
        sq_sum: reduced.get_sq_sum(),
        abs_sum: reduced.get_abs_sum(),
        max_delta: reduced.get_max_delta(),
        ssim,
        de_mean: reduced.get_de_sum() / (count as f64),
        de_p95,
        de_max: reduced.get_de_max(),
    })
}

/// Flushes any pending coalesced histogram run into `acc.de_hist`.
///
/// # Arguments
/// - `&mut QaStripStats` - Thread-local strip accumulator.
fn flush_de_hist_run(acc: &mut QaStripStats) {
    if acc.last_run > 0 {
        let bin: usize = acc.last_bin;
        acc.de_hist[bin] = acc.de_hist[bin].saturating_add(acc.last_run);
        acc.last_run = 0;
    }
}

/// Converts 4 planar linear sRGB pixels `[r[4], g[4], b[4]]` to planar CIE Lab `[L[4], a[4], b[4]]`.
///
/// # Arguments
/// - `[f32; 4]` - Four linear red channels.
/// - `[f32; 4]` - Four linear green channels.
/// - `[f32; 4]` - Four linear blue channels.
///
/// # Returns
/// `[[f32; 4]; 3]` - Planar CIE Lab `[L*, a*, b*]` for all 4 pixels.
fn fast_linear_to_lab_quad(r: [f32; 4], g: [f32; 4], b: [f32; 4]) -> [[f32; 4]; 3] {
    let mut xn: [f32; 4] = [0.0; 4];
    let mut yn: [f32; 4] = [0.0; 4];
    let mut zn: [f32; 4] = [0.0; 4];
    for i in 0..4_usize {
        let rv: f32 = if r[i].is_finite() { r[i].max(0.0) } else { 0.0 };
        let gv: f32 = if g[i].is_finite() { g[i].max(0.0) } else { 0.0 };
        let bv: f32 = if b[i].is_finite() { b[i].max(0.0) } else { 0.0 };
        xn[i] = SRGB_TO_XYZ_D65_X[0] * rv + SRGB_TO_XYZ_D65_X[1] * gv + SRGB_TO_XYZ_D65_X[2] * bv;
        yn[i] = SRGB_TO_XYZ_D65_Y[0] * rv + SRGB_TO_XYZ_D65_Y[1] * gv + SRGB_TO_XYZ_D65_Y[2] * bv;
        zn[i] = SRGB_TO_XYZ_D65_Z[0] * rv + SRGB_TO_XYZ_D65_Z[1] * gv + SRGB_TO_XYZ_D65_Z[2] * bv;
    }
    let fx: [f32; 4] = fast_lab_f_quad(xn);
    let fy: [f32; 4] = fast_lab_f_quad(yn);
    let fz: [f32; 4] = fast_lab_f_quad(zn);
    let mut l_out: [f32; 4] = [0.0; 4];
    let mut a_out: [f32; 4] = [0.0; 4];
    let mut b_out: [f32; 4] = [0.0; 4];
    for i in 0..4_usize {
        l_out[i] = 116.0 * fy[i] - 16.0;
        a_out[i] = 500.0 * (fx[i] - fy[i]);
        b_out[i] = 200.0 * (fy[i] - fz[i]);
    }
    [l_out, a_out, b_out]
}

/// Evaluates 4 consecutive RGBA32F pixels in planar `f32x4` SIMD with coalesced histogram updates.
///
/// # Arguments
/// - `&QaPixelContext<'_>` - Shared read-only slices, masking flags and LUTs.
/// - `usize` - Base float offset for the 4-pixel quad (`pixel_idx * 4`).
/// - `&mut QaStripStats` - Thread-local strip accumulator.
///
/// # Returns
/// `([f32; 4], [f32; 4], f32, f32, f32, [f32; 4])` - `(luma_a, luma_b, sq_sum, abs_sum, max_delta, de_quad)`.
fn eval_qa_quad_f32(
    ctx: &QaPixelContext<'_>,
    base: usize,
    acc: &mut QaStripStats,
) -> ([f32; 4], [f32; 4], f32, f32, f32, [f32; 4]) {
    let raw_a: &[f32] = ctx.get_raw_a();
    let raw_b: &[f32] = ctx.get_raw_b();
    let mask_a: bool = ctx.get_mask_a();
    let mask_b: bool = ctx.get_mask_b();
    let mut ar: [f32; 4] = [0.0; 4];
    let mut ag: [f32; 4] = [0.0; 4];
    let mut ab: [f32; 4] = [0.0; 4];
    let mut aa: [f32; 4] = [0.0; 4];
    let mut br: [f32; 4] = [0.0; 4];
    let mut bg: [f32; 4] = [0.0; 4];
    let mut bb: [f32; 4] = [0.0; 4];
    let mut ba: [f32; 4] = [0.0; 4];
    let mut all_rgb_same: bool = true;
    for i in 0..4_usize {
        let p: usize = base + i * 4;
        let a_a: f32 = raw_a[p + 3];
        let b_a: f32 = raw_b[p + 3];
        aa[i] = if a_a.is_finite() {
            a_a.clamp(0.0, 1.0)
        } else {
            0.0
        };
        ba[i] = if b_a.is_finite() {
            b_a.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if mask_a && aa[i] <= 0.0 {
            ar[i] = 0.0;
            ag[i] = 0.0;
            ab[i] = 0.0;
        } else {
            ar[i] = sanitize_qa_channel(raw_a[p]);
            ag[i] = sanitize_qa_channel(raw_a[p + 1]);
            ab[i] = sanitize_qa_channel(raw_a[p + 2]);
        }
        if mask_b && ba[i] <= 0.0 {
            br[i] = 0.0;
            bg[i] = 0.0;
            bb[i] = 0.0;
        } else {
            br[i] = sanitize_qa_channel(raw_b[p]);
            bg[i] = sanitize_qa_channel(raw_b[p + 1]);
            bb[i] = sanitize_qa_channel(raw_b[p + 2]);
        }
        if !((ar[i] - br[i]).abs() <= 1.0e-7
            && (ag[i] - bg[i]).abs() <= 1.0e-7
            && (ab[i] - bb[i]).abs() <= 1.0e-7)
        {
            all_rgb_same = false;
        }
    }
    let sar: [f32; 4] = fast_srgb_quad(ar);
    let sag: [f32; 4] = fast_srgb_quad(ag);
    let sab: [f32; 4] = fast_srgb_quad(ab);
    let mut la_q: [f32; 4] = [0.0; 4];
    for i in 0..4_usize {
        la_q[i] = 0.2126 * sar[i] + 0.7152 * sag[i] + 0.0722 * sab[i];
    }
    let (lb_q, mut sq_sum, mut abs_sum, mut max_d, de_q): ([f32; 4], f32, f32, f32, [f32; 4]) =
        if all_rgb_same {
            if acc.last_bin == 0 {
                acc.last_run = acc.last_run.saturating_add(4);
            } else {
                flush_de_hist_run(acc);
                acc.last_bin = 0;
                acc.last_run = 4;
            }
            (la_q, 0.0, 0.0, 0.0, [0.0; 4])
        } else {
            let sbr: [f32; 4] = fast_srgb_quad(br);
            let sbg: [f32; 4] = fast_srgb_quad(bg);
            let sbb: [f32; 4] = fast_srgb_quad(bb);
            let mut lb_out: [f32; 4] = [0.0; 4];
            let mut sq: f32 = 0.0;
            let mut abs_d: f32 = 0.0;
            let mut m_d: f32 = 0.0;
            for i in 0..4_usize {
                let dr: f32 = (sar[i] - sbr[i]).abs();
                let dg: f32 = (sag[i] - sbg[i]).abs();
                let db: f32 = (sab[i] - sbb[i]).abs();
                sq += dr * dr + dg * dg + db * db;
                abs_d += dr + dg + db;
                let lm: f32 = dr.max(dg).max(db);
                if lm > m_d {
                    m_d = lm;
                }
                lb_out[i] = 0.2126 * sbr[i] + 0.7152 * sbg[i] + 0.0722 * sbb[i];
            }
            let lab_a: [[f32; 4]; 3] = fast_linear_to_lab_quad(ar, ag, ab);
            let lab_b: [[f32; 4]; 3] = fast_linear_to_lab_quad(br, bg, bb);
            let mut des: [f32; 4] = fast_ciede2000_quad(lab_a, lab_b, ctx.get_hue_lut());
            let hscale: f32 = ctx.get_hist_scale();
            for i in 0..4_usize {
                if (ar[i] - br[i]).abs() <= 1.0e-7
                    && (ag[i] - bg[i]).abs() <= 1.0e-7
                    && (ab[i] - bb[i]).abs() <= 1.0e-7
                {
                    des[i] = 0.0;
                }
                let bin: usize = ((des[i] * hscale) as usize).min(DE_HIST_BINS - 1);
                if bin == acc.last_bin {
                    acc.last_run = acc.last_run.saturating_add(1);
                } else {
                    flush_de_hist_run(acc);
                    acc.last_bin = bin;
                    acc.last_run = 1;
                }
            }
            (lb_out, sq, abs_d, m_d, des)
        };
    if ctx.get_include_alpha() {
        for i in 0..4_usize {
            let da: f32 = (aa[i] - ba[i]).abs();
            sq_sum += da * da;
            abs_sum += da;
            if da > max_d {
                max_d = da;
            }
        }
    }
    (la_q, lb_q, sq_sum, abs_sum, max_d, de_q)
}

/// Evaluates one pixel pair entirely in `f32`, coalescing consecutive histogram bins to avoid memory stalls.
///
/// # Arguments
/// - `&QaPixelContext<'_>` - Shared read-only slices, masking flags and LUTs.
/// - `usize` - Base float offset (`pixel_idx * 4`).
/// - `&mut QaStripStats` - Thread-local strip accumulator for run-length coalesced histogram updates.
///
/// # Returns
/// `(f32, f32, f32, f32, f32, f32)` - `(luma_a, luma_b, sq_err, abs_err, max_delta, ciede2000)`.
fn eval_qa_pixel_f32(
    ctx: &QaPixelContext<'_>,
    base: usize,
    acc: &mut QaStripStats,
) -> (f32, f32, f32, f32, f32, f32) {
    let raw_a: &[f32] = ctx.get_raw_a();
    let raw_b: &[f32] = ctx.get_raw_b();
    let aa_raw: f32 = raw_a[base + 3];
    let ba_raw: f32 = raw_b[base + 3];
    let (ar, ag, ab): (f32, f32, f32) =
        if ctx.get_mask_a() && (!aa_raw.is_finite() || aa_raw <= 0.0) {
            (0.0, 0.0, 0.0)
        } else {
            (
                sanitize_qa_channel(raw_a[base]),
                sanitize_qa_channel(raw_a[base + 1]),
                sanitize_qa_channel(raw_a[base + 2]),
            )
        };
    let (br, bg, bb): (f32, f32, f32) =
        if ctx.get_mask_b() && (!ba_raw.is_finite() || ba_raw <= 0.0) {
            (0.0, 0.0, 0.0)
        } else {
            (
                sanitize_qa_channel(raw_b[base]),
                sanitize_qa_channel(raw_b[base + 1]),
                sanitize_qa_channel(raw_b[base + 2]),
            )
        };
    let srgb_lut: &[f32; 16385] = ctx.get_srgb_lut();
    let sar: f32 = fast_linear_to_srgb_f32_direct(ar, srgb_lut);
    let sag: f32 = fast_linear_to_srgb_f32_direct(ag, srgb_lut);
    let sab: f32 = fast_linear_to_srgb_f32_direct(ab, srgb_lut);
    let la_v: f32 = 0.2126 * sar + 0.7152 * sag + 0.0722 * sab;
    let rgb_same: bool =
        (ar - br).abs() <= 1.0e-7 && (ag - bg).abs() <= 1.0e-7 && (ab - bb).abs() <= 1.0e-7;
    let (lb_v, mut sq, mut abs_d, mut local_max, de, bin): (f32, f32, f32, f32, f32, usize) =
        if rgb_same {
            (la_v, 0.0, 0.0, 0.0, 0.0, 0)
        } else {
            let sbr: f32 = fast_linear_to_srgb_f32_direct(br, srgb_lut);
            let sbg: f32 = fast_linear_to_srgb_f32_direct(bg, srgb_lut);
            let sbb: f32 = fast_linear_to_srgb_f32_direct(bb, srgb_lut);
            let dr: f32 = (sar - sbr).abs();
            let dg: f32 = (sag - sbg).abs();
            let db: f32 = (sab - sbb).abs();
            let la: [f32; 3] = fast_linear_to_lab([ar, ag, ab]);
            let lb: [f32; 3] = fast_linear_to_lab([br, bg, bb]);
            let de_v: f32 = fast_ciede2000_f32(la, lb, ctx.get_hue_lut());
            let b_idx: usize = ((de_v * ctx.get_hist_scale()) as usize).min(DE_HIST_BINS - 1);
            (
                0.2126 * sbr + 0.7152 * sbg + 0.0722 * sbb,
                dr * dr + dg * dg + db * db,
                dr + dg + db,
                dr.max(dg).max(db),
                de_v,
                b_idx,
            )
        };
    if bin == acc.last_bin {
        acc.last_run = acc.last_run.saturating_add(1);
    } else {
        if acc.last_run > 0 {
            let prev: usize = acc.last_bin;
            acc.de_hist[prev] = acc.de_hist[prev].saturating_add(acc.last_run);
        }
        acc.last_bin = bin;
        acc.last_run = 1;
    }
    if ctx.get_include_alpha() {
        let aa: f32 = if aa_raw.is_finite() {
            aa_raw.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let ba: f32 = if ba_raw.is_finite() {
            ba_raw.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let da: f32 = (aa - ba).abs();
        sq += da * da;
        abs_d += da;
        if da > local_max {
            local_max = da;
        }
    }
    (la_v, lb_v, sq, abs_d, local_max, de)
}

/// Packages computed visual QA metrics into the canonical JSON object returned by `inspect.compare_snapshots`.
///
/// # Arguments
/// - `&QaMetricsSummary` - Finalized visual QA metric aggregates.
///
/// # Returns
/// `Value` - Structured JSON visual QA report.
fn build_qa_metrics_json(summary: &QaMetricsSummary) -> Value {
    let denom: f64 = (summary.get_count() * summary.get_channels()) as f64;
    let mse: f64 = summary.get_sq_sum() / denom;
    let mae: f64 = summary.get_abs_sum() / denom;
    let psnr_infinite: bool = mse <= 1.0e-12;
    let psnr_db: f64 = if psnr_infinite {
        999.0
    } else {
        (10.0 * (1.0 / mse).log10()).min(999.0)
    };
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_WIDTH.to_string(), Value::from(summary.get_width()));
    out.insert(K_HEIGHT.to_string(), Value::from(summary.get_height()));
    out.insert(K_MSE.to_string(), Value::from(mse));
    out.insert(K_PSNR_DB.to_string(), Value::from(psnr_db));
    out.insert(K_PSNR_INFINITE.to_string(), Value::Bool(psnr_infinite));
    out.insert(K_SSIM.to_string(), Value::from(summary.get_ssim()));
    out.insert(K_MAE.to_string(), Value::from(mae));
    out.insert(
        K_MAX_DELTA.to_string(),
        Value::from(summary.get_max_delta()),
    );
    out.insert(
        K_CIEDE2000_MEAN.to_string(),
        Value::from(summary.get_de_mean()),
    );
    out.insert(
        K_CIEDE2000_P95.to_string(),
        Value::from(summary.get_de_p95()),
    );
    out.insert(
        K_CIEDE2000_MAX.to_string(),
        Value::from(summary.get_de_max()),
    );
    out.insert(
        K_IS_IDENTICAL.to_string(),
        Value::Bool(psnr_infinite && summary.get_max_delta() <= 1.0e-6),
    );
    Value::Object(out)
}

/// Computes Wang et al. (2004) windowed Structural Similarity Index on normalized luminance planes.
///
/// # Arguments
/// - `&[f64]` - Reference luminance plane in `0..=1`.
/// - `&[f64]` - Target luminance plane in `0..=1`.
/// - `usize` - Image width.
/// - `usize` - Image height.
///
/// # Returns
/// `f64` - Mean windowed SSIM score.
fn compute_windowed_ssim(a: &[f64], b: &[f64], width: usize, height: usize) -> f64 {
    if width == 0 || height == 0 {
        return 1.0;
    }
    let win: usize = 8.min(width).min(height).max(1);
    let stride: usize = if width <= 64 && height <= 64 {
        1
    } else {
        (win / 2).max(1)
    };
    let n: f64 = (win * win) as f64;
    let mut sum_ssim: f64 = 0.0;
    let mut windows: usize = 0;
    let mut wy: usize = 0;
    while wy + win <= height {
        let mut wx: usize = 0;
        while wx + win <= width {
            let mut sum_a: f64 = 0.0;
            let mut sum_b: f64 = 0.0;
            let mut sum_a2: f64 = 0.0;
            let mut sum_b2: f64 = 0.0;
            let mut sum_ab: f64 = 0.0;
            for dy in 0..win {
                let row: usize = (wy + dy) * width + wx;
                for dx in 0..win {
                    let va: f64 = a[row + dx];
                    let vb: f64 = b[row + dx];
                    sum_a += va;
                    sum_b += vb;
                    sum_a2 += va * va;
                    sum_b2 += vb * vb;
                    sum_ab += va * vb;
                }
            }
            let mu_a: f64 = sum_a / n;
            let mu_b: f64 = sum_b / n;
            let var_a: f64 = (sum_a2 / n - mu_a * mu_a).max(0.0);
            let var_b: f64 = (sum_b2 / n - mu_b * mu_b).max(0.0);
            let max_cov: f64 = (var_a * var_b).sqrt();
            let cov_ab: f64 = (sum_ab / n - mu_a * mu_b).clamp(-max_cov, max_cov);
            let num: f64 = (2.0 * mu_a * mu_b + SSIM_C1) * (2.0 * cov_ab + SSIM_C2);
            let den: f64 = (mu_a * mu_a + mu_b * mu_b + SSIM_C1) * (var_a + var_b + SSIM_C2);
            sum_ssim += if den.abs() > 1.0e-12 { num / den } else { 1.0 };
            windows += 1;
            wx += stride;
        }
        wy += stride;
    }
    if windows == 0 {
        1.0
    } else {
        sum_ssim / (windows as f64)
    }
}

/// Converts a [`LightStats`] snapshot into a JSON object.
///
/// # Arguments
/// - `LightStats` - Metering statistics.
///
/// # Returns
/// `Value` - Structured JSON representation.
fn light_stats_json(stats: LightStats) -> Value {
    let mut m: Map<String, Value> = Map::new();
    m.insert(K_COUNT.to_string(), Value::from(stats.get_count()));
    m.insert(K_WEIGHT.to_string(), Value::from(stats.get_weight()));
    m.insert(
        K_MEAN.to_string(),
        to_value(stats.get_mean()).unwrap_or(Value::Null),
    );
    m.insert(
        K_MINIMUM.to_string(),
        to_value(stats.get_minimum()).unwrap_or(Value::Null),
    );
    m.insert(
        K_MAXIMUM.to_string(),
        to_value(stats.get_maximum()).unwrap_or(Value::Null),
    );
    m.insert(
        K_STDDEV.to_string(),
        to_value(stats.get_stddev()).unwrap_or(Value::Null),
    );
    Value::Object(m)
}

/// Converts a [`CoverageStats`] snapshot into a JSON object.
///
/// # Arguments
/// - `CoverageStats` - Coverage geometry.
///
/// # Returns
/// `Value` - Structured JSON representation.
fn coverage_stats_json(stats: CoverageStats) -> Value {
    let mut m: Map<String, Value> = Map::new();
    m.insert(K_POSITIVE.to_string(), Value::from(stats.get_positive()));
    m.insert(K_FULL.to_string(), Value::from(stats.get_full()));
    m.insert(K_AREA.to_string(), Value::from(stats.get_area()));
    m.insert(
        K_BOUNDS.to_string(),
        to_value(stats.get_bounds()).unwrap_or(Value::Null),
    );
    m.insert(
        K_CENTER.to_string(),
        to_value(stats.get_center()).unwrap_or(Value::Null),
    );
    Value::Object(m)
}
