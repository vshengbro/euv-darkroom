use super::*;

/// Acquires a shared read guard on an [`RwLock`], recovering transparently if poisoned.
///
/// # Arguments
/// - `&'a RwLock<T>` - Target read-write lock.
///
/// # Returns
/// `RwLockReadGuard<'a, T>` - Active shared read guard.
pub(crate) fn read_lock_unpoisoned<'a, T>(lock: &'a RwLock<T>) -> RwLockReadGuard<'a, T> {
    match lock.read() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// Acquires an exclusive write guard on an [`RwLock`], recovering transparently if poisoned.
///
/// # Arguments
/// - `&'a RwLock<T>` - Target read-write lock.
///
/// # Returns
/// `RwLockWriteGuard<'a, T>` - Active exclusive write guard.
pub(crate) fn write_lock_unpoisoned<'a, T>(lock: &'a RwLock<T>) -> RwLockWriteGuard<'a, T> {
    match lock.write() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// Acquires an exclusive mutex guard on a [`Mutex`], recovering transparently if poisoned.
///
/// # Arguments
/// - `&'a Mutex<T>` - Target mutex.
///
/// # Returns
/// `MutexGuard<'a, T>` - Active mutex guard.
pub(crate) fn mutex_lock_unpoisoned<'a, T>(lock: &'a Mutex<T>) -> MutexGuard<'a, T> {
    match lock.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// Constructs an infallible zero-pixel placeholder [`SessionEntry`] used during O(1) swap-out mutations.
///
/// # Arguments
/// - `&str` - Placeholder session identifier.
///
/// # Returns
/// `SessionEntry` - Minimal zero-pixel placeholder entry.
pub(crate) fn make_placeholder_entry(sid: &str) -> SessionEntry {
    let proj: TimelineProject = TimelineProject::new(String::new(), 1, 1, 30.0);
    SessionEntry {
        id: sid.to_string(),
        payload: SessionPayload::Video(Box::new(VideoSession::new(proj))),
        revision: 0,
        saved_revision: 0,
        source_path: None,
        checkpoints: BTreeMap::new(),
    }
}

/// Estimates total pixel memory bytes for one [`SessionEntry`] including all stored checkpoints.
///
/// # Arguments
/// - `&SessionEntry` - Session entry to measure.
///
/// # Returns
/// `usize` - Total estimated footprint in bytes.
pub(crate) fn estimate_entry_total_bytes(entry: &SessionEntry) -> usize {
    let mut total: usize = sandbox::estimate_payload_bytes(entry.get_payload());
    for cp in entry.get_checkpoints().values() {
        total = total.saturating_add(sandbox::estimate_payload_bytes(cp.get_payload()));
    }
    total
}

/// Reports whether a tool is handled natively by [`ConcurrentAgentHub`] registry/orchestration paths.
///
/// # Arguments
/// - `&str` - Dotted tool identifier.
///
/// # Returns
/// `bool` - `true` when dispatched directly by hub-native logic.
pub(crate) fn tool_is_hub_native(tool: &str) -> bool {
    if tool.starts_with(HK_PRESET_PREFIX) {
        return true;
    }
    if tool.starts_with(HK_MACRO_PREFIX) && tool != TOOL_MACRO_PLAY {
        return true;
    }
    matches!(
        tool,
        TOOL_PARALLEL_EXECUTE
            | TOOL_PARALLEL_MAP_SESSIONS
            | TOOL_WORKSPACE_OPEN_MANY
            | TOOL_WORKSPACE_LIST_PROJECTS
            | TOOL_WORKSPACE_MEMORY_STATS
            | TOOL_WORKSPACE_TRANSFER_LAYER
            | TOOL_WORKSPACE_TRANSFER_GRADE
            | TOOL_JOBS_SUBMIT
            | TOOL_JOBS_STATUS
            | TOOL_JOBS_AWAIT
            | TOOL_JOBS_CANCEL
            | TOOL_JOBS_LIST
            | TOOL_SESSION_LIST
            | TOOL_SESSION_CREATE_PHOTO
            | TOOL_SESSION_OPEN_FILE
            | TOOL_SESSION_CLOSE
            | TOOL_DEVELOP_RAW_OPEN
            | TOOL_FORMATS_RAW_PREVIEW
            | TOOL_FORMATS_DECODE_TIFF_MULTIPAGE
            | TOOL_VIDEO_CREATE
            | TOOL_VIDEO_OPEN_PROJECT
            | TOOL_VIDEO_IMPORT_EDL
    )
}

/// Reports whether a tool call operates without touching any open session payloads.
///
/// # Arguments
/// - `&str` - Dotted tool identifier.
/// - `&Value` - Tool argument object.
///
/// # Returns
/// `bool` - `true` when no session lock is needed.
pub(crate) fn tool_is_stateless(tool: &str, args: &Value) -> bool {
    if tool.starts_with(HK_UI_PREFIX) {
        return true;
    }
    if tool == TOOL_VIDEO_AUDIO_DSP
        && args.get(KEY_ARG_PCM_SAMPLES).is_some()
        && args.get(KEY_ARG_FILTERS).is_some()
    {
        return true;
    }
    if tool == TOOL_VIDEO_DETECT_SCENE_CUTS && args.get(KEY_ARG_PATH).is_some() {
        return true;
    }
    if tool == TOOL_VIDEO_GENERATE_PROXY && args.get(KEY_ARG_ATTACH_CLIP_ID).is_none() {
        return true;
    }
    matches!(
        tool,
        TOOL_SYSTEM_CAPABILITIES
            | TOOL_CATALOG_SEARCH
            | TOOL_CATALOG_EXPORT_OPENAPI
            | TOOL_BATCH_RUN
            | TOOL_FORMATS_INSPECT_ICC
            | TOOL_FORMATS_INSPECT_XMP
            | TOOL_FORMATS_INSPECT_BIGTIFF
            | TOOL_FORMATS_INSPECT_ISOBMFF
            | TOOL_DEVELOP_EXPORT_CUBE_LUT
            | TOOL_ASTRO_WCS_TRANSFORM
            | TOOL_ASTRO_PROJECT_CATALOG_OBJECTS
            | TOOL_VIDEO_PROBE
            | TOOL_VIDEO_MEASURE_LOUDNESS_LUFS
            | TOOL_VIDEO_AUDIO_WAVEFORM
            | TOOL_VIDEO_DETECT_SILENCE_REGIONS
            | TOOL_VIDEO_EXTRACT_FILMSTRIP
            | TOOL_VIDEO_NORMALIZE_LOUDNESS
            | TOOL_VIDEO_DETECT_BEATS
            | TOOL_VIDEO_MIXDOWN_AUDIO
            | TOOL_INSPECT_METADATA
    )
}

/// Collects every session ID referenced directly or transitively by a tool invocation.
///
/// # Arguments
/// - `&str` - Dotted tool identifier.
/// - `Option<&str>` - Explicit top-level session ID.
/// - `&Value` - Tool argument object.
/// - `Option<&str>` - Fallback active session ID when needed.
///
/// # Returns
/// `BTreeSet<String>` - Sorted unique referenced session IDs.
pub(crate) fn collect_referenced_session_ids(
    tool: &str,
    sid: Option<&str>,
    args: &Value,
    active_sid: Option<&str>,
) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = BTreeSet::new();
    collect_referenced_session_ids_depth(tool, sid, args, active_sid, 0, &mut out);
    out
}

/// Recursively populates referenced session IDs up to `MAX_CALL_DEPTH`.
///
/// # Arguments
/// - `&str` - Tool identifier.
/// - `Option<&str>` - Explicit top-level session ID.
/// - `&Value` - Tool argument object.
/// - `Option<&str>` - Fallback active session ID.
/// - `usize` - Current recursion depth.
/// - `&mut BTreeSet<String>` - Output canonical set of session IDs.
fn collect_referenced_session_ids_depth(
    tool: &str,
    sid: Option<&str>,
    args: &Value,
    active_sid: Option<&str>,
    depth: usize,
    out: &mut BTreeSet<String>,
) {
    if depth >= MAX_CALL_DEPTH {
        return;
    }
    if let Some(s) = sid {
        out.insert(s.to_string());
    }
    for key in [
        KEY_SESSION_ID,
        HK_SRC_SESSION,
        HK_DST_SESSION,
        HK_REF_SESSION,
        HK_MAP_SESSION,
        HK_DEPTH_SESSION,
        HK_HA_SESSION,
        HK_OIII_SESSION,
        HK_SII_SESSION,
        HK_RGB_SESSION,
        HK_STARS_SESSION,
        HK_OUTPUT_SESSION,
        HK_SKY_MODEL_SESSION,
        HK_LOW_REJ_SESSION,
        HK_HIGH_REJ_SESSION,
        HK_TO_PHOTO_SESSION,
    ] {
        if let Some(s) = args.get(key).and_then(Value::as_str) {
            out.insert(s.to_string());
        }
    }
    if let Some(arr) = args.get(HK_SRC_SESSIONS).and_then(Value::as_array) {
        for item in arr {
            if let Some(s) = item.as_str() {
                out.insert(s.to_string());
            }
        }
    }
    if let Some(arr) = args.get(HK_PANELS).and_then(Value::as_array) {
        for item in arr {
            if let Some(s) = item.get(KEY_SESSION_ID).and_then(Value::as_str) {
                out.insert(s.to_string());
            }
        }
    }
    if tool == TOOL_WORKSPACE_OPEN_MANY
        && let Some(arr) = args.get(HK_FILES).and_then(Value::as_array)
    {
        for item in arr {
            if let Some(s) = item.get(KEY_SESSION_ID).and_then(Value::as_str) {
                out.insert(s.to_string());
            }
        }
    }
    if (tool == TOOL_PIPELINE_RUN || tool == TOOL_PIPELINE_BENCHMARK)
        && let Some(steps) = args.get(KEY_STEPS).and_then(Value::as_array)
    {
        for (step_idx, step) in steps.iter().enumerate() {
            if let Some(st) = step.get(KEY_TOOL).and_then(Value::as_str) {
                let s_args: Value = step
                    .get(KEY_ARGS)
                    .cloned()
                    .unwrap_or_else(|| Value::Object(Map::new()));
                let s_sid: Option<&str> = s_args.get(KEY_SESSION_ID).and_then(Value::as_str);
                let step_fallback: Option<&str> = if step_idx == 0 && sid.is_none() {
                    active_sid
                } else {
                    None
                };
                collect_referenced_session_ids_depth(
                    st,
                    s_sid,
                    &s_args,
                    step_fallback,
                    depth + 1,
                    out,
                );
            }
        }
    }
    if tool == TOOL_PARALLEL_EXECUTE
        && let Some(tasks) = args.get(KEY_ARG_TASKS).and_then(Value::as_array)
    {
        for task in tasks {
            if let Some(tt) = task.get(KEY_TOOL).and_then(Value::as_str) {
                let t_args: Value = task
                    .get(KEY_ARGS)
                    .cloned()
                    .unwrap_or_else(|| Value::Object(Map::new()));
                let t_sid: Option<&str> = task
                    .get(KEY_SESSION_ID)
                    .and_then(Value::as_str)
                    .or_else(|| t_args.get(KEY_SESSION_ID).and_then(Value::as_str));
                collect_referenced_session_ids_depth(tt, t_sid, &t_args, None, depth + 1, out);
            }
        }
    }
    if tool == TOOL_PARALLEL_MAP_SESSIONS
        && let Some(arr) = args.get(HK_SESSION_IDS).and_then(Value::as_array)
    {
        for item in arr {
            if let Some(s) = item.as_str() {
                out.insert(s.to_string());
            }
        }
    }
    if out.is_empty()
        && !tool_is_stateless(tool, args)
        && !tool_is_hub_native(tool)
        && let Some(active) = active_sid
    {
        out.insert(active.to_string());
    }
}

/// Reports whether a tool call requires hub-native or multi-session coordination and cannot run in a 1-session lane.
///
/// # Arguments
/// - `&str` - Dotted tool identifier.
/// - `&Value` - Tool argument object.
///
/// # Returns
/// `bool` - `true` when the tool needs hub-native or cross-session coordination.
pub(crate) fn tool_requires_hub_or_multi(tool: &str, args: &Value) -> bool {
    if tool_is_hub_native(tool) || tool_is_stateless(tool, args) {
        return true;
    }
    if matches!(
        tool,
        TOOL_SESSION_TRANSFER_LAYER
            | TOOL_SESSION_TRANSFER_CLIP
            | TOOL_SESSION_CLONE
            | TOOL_SESSION_DIFF_SUMMARY
            | TOOL_INSPECT_COMPARE_SNAPSHOTS
            | TOOL_ASTRO_LOCAL_NORMALIZE
            | TOOL_ASTRO_ALIGN_SURFACE_FFT
            | TOOL_ASTRO_BLEND_NARROWBAND
            | TOOL_ASTRO_RECOMPOSE_STARS
            | TOOL_ASTRO_REPROJECT_WCS_MOSAIC
            | TOOL_VIDEO_MATCH_CLIP_COLOR
            | TOOL_FILTER_DISPLACEMENT_MAP
            | TOOL_DEVELOP_LENS_BLUR_BOKEH
            | TOOL_RETOUCH_MATCH_COLOR
            | TOOL_FORMATS_ENCODE_TIFF_MULTIPAGE
    ) {
        return true;
    }
    for aux_key in [
        HK_OUTPUT_SESSION,
        HK_SKY_MODEL_SESSION,
        HK_STARS_SESSION,
        HK_LOW_REJ_SESSION,
        HK_HIGH_REJ_SESSION,
        HK_TO_PHOTO_SESSION,
    ] {
        if args.get(aux_key).and_then(Value::as_str).is_some() {
            return true;
        }
    }
    if tool == TOOL_PIPELINE_RUN || tool == TOOL_PIPELINE_BENCHMARK {
        let refs: BTreeSet<String> = collect_referenced_session_ids(tool, None, args, None);
        if refs.len() > 1 {
            return true;
        }
        if let Some(steps) = args.get(KEY_STEPS).and_then(Value::as_array) {
            for step in steps {
                if let Some(st) = step.get(KEY_TOOL).and_then(Value::as_str) {
                    let s_args: Value = step
                        .get(KEY_ARGS)
                        .cloned()
                        .unwrap_or_else(|| Value::Object(Map::new()));
                    if tool_is_hub_native(st) || tool_requires_hub_or_multi(st, &s_args) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// Classifies how [`ConcurrentAgentHub`] should lock and route one tool invocation.
///
/// # Arguments
/// - `&str` - Dotted tool identifier.
/// - `Option<&str>` - Explicit top-level session ID.
/// - `&Value` - Tool argument object.
/// - `Option<&str>` - Active default session ID snapshot.
///
/// # Returns
/// `HubRouteKind` - Concurrency routing classification.
pub(crate) fn classify_hub_route(
    tool: &str,
    sid: Option<&str>,
    args: &Value,
    active_sid: Option<&str>,
) -> HubRouteKind {
    if tool_is_hub_native(tool) {
        return HubRouteKind::HubNative;
    }
    if tool_is_stateless(tool, args) {
        return HubRouteKind::Stateless;
    }
    if tool == TOOL_PIPELINE_RUN && args.get(KEY_DRY_RUN).and_then(Value::as_bool) == Some(true) {
        return HubRouteKind::MultiSession;
    }
    if tool == TOOL_AGENT_PLAN_RECIPE {
        let refs: BTreeSet<String> = collect_referenced_session_ids(tool, sid, args, active_sid);
        if refs.is_empty() {
            return HubRouteKind::Stateless;
        }
        return HubRouteKind::SingleSessionReadOnly;
    }
    if tool_requires_hub_or_multi(tool, args) {
        return HubRouteKind::MultiSession;
    }
    let refs: BTreeSet<String> = collect_referenced_session_ids(tool, sid, args, active_sid);
    if refs.len() > 1 {
        return HubRouteKind::MultiSession;
    }
    if refs.len() == 1 {
        let ann: ToolAnnotations = ToolCatalog::annotations_for(tool);
        if ann.get_read_only_hint() {
            return HubRouteKind::SingleSessionReadOnly;
        }
        return HubRouteKind::SingleSessionMutate;
    }
    HubRouteKind::MultiSession
}

/// Acquires per-session read or write locks strictly in ascending lexicographical session-ID order.
///
/// # Arguments
/// - `&'a [(String, SessionArc, bool)]` - Strictly sorted unique `(session_id, arc, needs_write)` tuples.
///
/// # Returns
/// `Vec<(String, OrderedSessionGuard<'a>)>` - Held session lock guards in canonical ascending order.
pub(crate) fn acquire_ordered_session_locks<'a>(
    handles: &'a [(String, SessionArc, bool)],
) -> Vec<(String, OrderedSessionGuard<'a>)> {
    let mut guards: Vec<(String, OrderedSessionGuard<'a>)> = Vec::with_capacity(handles.len());
    for (sid, arc, needs_write) in handles {
        let guard: OrderedSessionGuard<'a> = if *needs_write {
            OrderedSessionGuard::Write(write_lock_unpoisoned(arc))
        } else {
            OrderedSessionGuard::Read(read_lock_unpoisoned(arc))
        };
        guards.push((sid.clone(), guard));
    }
    guards
}

/// Extracts the target session ID referenced by a `darkroom://session/...` MCP resource URI.
///
/// # Arguments
/// - `&str` - Candidate MCP resource URI string.
///
/// # Returns
/// `Option<&str>` - Referenced session ID when the URI targets a session summary, preview, or scopes image.
pub(crate) fn extract_resource_session_id(uri: &str) -> Option<&str> {
    let rest: &str = uri.strip_prefix(HK_SESSION_PREFIX)?;
    if let Some(sid) = rest.strip_suffix(HK_PREVIEW_PNG) {
        if sid.is_empty() || sid.contains('/') {
            return None;
        }
        return Some(sid);
    }
    if let Some(sid) = rest.strip_suffix(HK_SCOPES_PNG) {
        if sid.is_empty() || sid.contains('/') {
            return None;
        }
        return Some(sid);
    }
    if rest.is_empty() || rest.contains('/') {
        return None;
    }
    Some(rest)
}

/// Applies the exact key-level delta between `before` and `after` onto a shared map without clobbering unrelated concurrent keys.
///
/// # Arguments
/// - `&mut BTreeMap<String, V>` - Shared hub map receiving merged updates.
/// - `&BTreeMap<String, V>` - Pre-call snapshot captured before ephemeral execution.
/// - `&BTreeMap<String, V>` - Post-call snapshot produced by ephemeral execution.
pub(crate) fn merge_map_delta<V>(
    target: &mut BTreeMap<String, V>,
    before: &BTreeMap<String, V>,
    after: &BTreeMap<String, V>,
) where
    V: Clone + PartialEq,
{
    for key in before.keys() {
        if !after.contains_key(key) {
            let _: Option<V> = target.remove(key);
        }
    }
    for (key, val) in after {
        if before.get(key) != Some(val) {
            target.insert(key.clone(), val.clone());
        }
    }
}
