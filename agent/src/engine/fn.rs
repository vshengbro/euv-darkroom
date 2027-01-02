use super::*;

/// Returns the default macro schema version (`1`) for serde deserialization.
///
/// # Returns
/// `u32` - Default version number `1`.
pub(crate) fn default_macro_version() -> u32 {
    DEFAULT_MACRO_VERSION
}

/// Starts a monotonic wall-clock timer token for `pipeline.benchmark`.
///
/// # Returns
/// `BenchTimer` - Platform-appropriate start timestamp.
pub(crate) fn bench_start() -> BenchTimer {
    #[cfg(not(target_arch = "wasm32"))]
    {
        Instant::now()
    }
    #[cfg(target_arch = "wasm32")]
    {}
}

/// Computes elapsed wall-clock milliseconds since `start` (`0.0` on `wasm32`).
///
/// # Arguments
/// - `BenchTimer` - Start timestamp returned by [`bench_start`].
///
/// # Returns
/// `f64` - Non-negative elapsed milliseconds.
pub(crate) fn bench_elapsed_ms(start: BenchTimer) -> f64 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        start.elapsed().as_secs_f64() * 1000.0
    }
    #[cfg(target_arch = "wasm32")]
    {
        let (): BenchTimer = start;
        0.0
    }
}

/// Builds a dry-run failure response recording `failed_step` and `dry_run: true`.
///
/// # Arguments
/// - `usize` - Zero-based step index that failed validation.
/// - `Option<String>` - Current session ID context.
/// - `String` - Pinpoint validation error message.
///
/// # Returns
/// `AgentResponse` - Failure envelope with dry-run diagnostics.
pub(crate) fn dry_run_failure(idx: usize, sid: Option<String>, msg: String) -> AgentResponse {
    let mut err_obj: Map<String, Value> = Map::new();
    err_obj.insert(KEY_STEP_INDEX.to_string(), Value::from(idx));
    err_obj.insert(KEY_DRY_RUN.to_string(), Value::Bool(true));
    err_obj.insert(KEY_ROLLED_BACK.to_string(), Value::Bool(false));
    let mut fail: AgentResponse = AgentResponse::failure(TOOL_PIPELINE_RUN.to_string(), sid, msg);
    fail.set_result(Value::Object(err_obj));
    fail
}

/// Validates any filesystem path arguments in a pipeline step during `dry_run` with recursion depth checks.
///
/// # Arguments
/// - `&AgentSandboxConfig` - Active sandbox configuration.
/// - `&str` - Step tool identifier.
/// - `&Value` - Step argument object.
/// - `usize` - Current pipeline nesting depth.
///
/// # Returns
/// `Result<(), String>` - `Ok(())` when all referenced paths satisfy the sandbox policy.
pub(crate) fn validate_step_sandbox_paths(
    sandbox: &AgentSandboxConfig,
    tool: &str,
    args: &Value,
    depth: usize,
) -> Result<(), String> {
    if depth >= MAX_CALL_DEPTH {
        return Err(format!("{ERR_MAX_CALL_DEPTH} (max={MAX_CALL_DEPTH})"));
    }
    let is_write: bool = tool == TOOL_SESSION_SAVE_PROJECT
        || tool == TOOL_SESSION_EXPORT_IMAGE
        || tool == TOOL_VIDEO_SAVE_PROJECT
        || tool == TOOL_VIDEO_EXPORT;
    if let Some(p) = args.get(KEY_ARG_PATH).and_then(Value::as_str) {
        if is_write {
            let _: PathBuf = sandbox.validate_write_path(p)?;
        } else {
            let _: PathBuf = sandbox.validate_read_path(p)?;
        }
    }
    if let Some(p) = args.get(KEY_ARG_OUTPUT_PATH).and_then(Value::as_str) {
        let _: PathBuf = sandbox.validate_write_path(p)?;
    }
    if let Some(p) = args.get(KEY_ARG_OUTPUT_DIR).and_then(Value::as_str) {
        let _: PathBuf = sandbox.validate_write_path(p)?;
    }
    if let Some(p) = args.get(KEY_ARG_EXPORT_PATH).and_then(Value::as_str) {
        let _: PathBuf = sandbox.validate_write_path(p)?;
    }
    if let Some(inputs) = args.get(KEY_ARG_INPUTS).and_then(Value::as_array) {
        for item in inputs {
            if let Some(p) = item.as_str() {
                let _: PathBuf = sandbox.validate_read_path(p)?;
            }
        }
    }
    if tool == TOOL_VIDEO_ADD_CLIP
        && let Some(kind_obj) = args.get(KEY_ARG_KIND).and_then(Value::as_object)
    {
        for variant_key in [KEY_CLIP_VIDEO_FILE, KEY_CLIP_IMAGE_FILE] {
            if let Some(p) = kind_obj
                .get(variant_key)
                .and_then(|v: &Value| v.get(KEY_ARG_PATH))
                .and_then(Value::as_str)
            {
                let _: PathBuf = sandbox.validate_read_path(p)?;
            }
        }
    }
    if tool == TOOL_VIDEO_OPEN_PROJECT {
        validate_video_project_arg_paths(sandbox, args)?;
    }
    if (tool == TOOL_BATCH_RUN
        || tool == TOOL_PIPELINE_RUN
        || tool == TOOL_PIPELINE_BENCHMARK
        || tool == TOOL_MACRO_PLAY)
        && let Some(nested_steps) = args.get(KEY_STEPS).and_then(Value::as_array)
    {
        for nested in nested_steps {
            if let Some(nested_tool) = nested.get(KEY_TOOL).and_then(Value::as_str) {
                let nested_args: Value = nested
                    .get(KEY_ARGS)
                    .cloned()
                    .unwrap_or_else(|| Value::Object(Map::new()));
                validate_step_sandbox_paths(sandbox, nested_tool, &nested_args, depth + 1)?;
            }
        }
    }
    if tool == TOOL_WORKSPACE_OPEN_MANY
        && let Some(files) = args.get(KEY_ARG_FILES).and_then(Value::as_array)
    {
        for entry in files {
            if let Some(p) = entry.get(KEY_ARG_PATH).and_then(Value::as_str) {
                let _: PathBuf = sandbox.validate_read_path(p)?;
            }
        }
    }
    if tool == TOOL_PARALLEL_EXECUTE
        && let Some(tasks) = args.get(KEY_ARG_TASKS).and_then(Value::as_array)
    {
        for task in tasks {
            if let Some(task_tool) = task.get(KEY_TOOL).and_then(Value::as_str) {
                let task_args: Value = task
                    .get(KEY_ARGS)
                    .cloned()
                    .unwrap_or_else(|| Value::Object(Map::new()));
                validate_step_sandbox_paths(sandbox, task_tool, &task_args, depth + 1)?;
            }
        }
    }
    if (tool == TOOL_PARALLEL_MAP_SESSIONS || tool == TOOL_JOBS_SUBMIT)
        && let Some(inner_tool) = args.get(KEY_TOOL).and_then(Value::as_str)
    {
        let inner_args: Value = args
            .get(KEY_ARGS)
            .cloned()
            .unwrap_or_else(|| Value::Object(Map::new()));
        validate_step_sandbox_paths(sandbox, inner_tool, &inner_args, depth + 1)?;
    }
    Ok(())
}

/// Validates embedded media paths inside a `video.open_project` step during `dry_run`.
///
/// # Arguments
/// - `&AgentSandboxConfig` - Active sandbox configuration.
/// - `&Value` - Step argument object containing `text` and/or `path`.
///
/// # Returns
/// `Result<(), String>` - `Ok(())` when all referenced clip paths satisfy sandbox rules.
fn validate_video_project_arg_paths(
    sandbox: &AgentSandboxConfig,
    args: &Value,
) -> Result<(), String> {
    let path_opt: Option<&str> = args.get(KEY_ARG_PATH).and_then(Value::as_str);
    let text_opt: Option<String> =
        if let Some(inline) = args.get(KEY_ARG_TEXT).and_then(Value::as_str) {
            Some(inline.to_string())
        } else if let Some(p) = path_opt {
            dispatch::read_sandboxed_file(sandbox, p)
                .ok()
                .and_then(|bytes: Vec<u8>| String::from_utf8(bytes).ok())
        } else {
            None
        };
    let Some(text) = text_opt else {
        return Ok(());
    };
    let is_dcut: bool = path_opt
        .and_then(|p: &str| p.rsplit('.').next())
        .is_some_and(|e: &str| e.eq_ignore_ascii_case(EXT_DCUT))
        || !text.trim_start().starts_with('{');
    let proj: TimelineProject = if is_dcut {
        TimelineProject::from_legacy_dcut(&text)?
    } else {
        TimelineProject::from_json(&text)?
    };
    sandbox::validate_timeline_project_paths(sandbox, &proj)
}

/// Reports whether a tool call requires a video timeline session given its argument payload.
///
/// # Arguments
/// - `&str` - Dotted tool identifier.
/// - `&Value` - Tool argument object.
///
/// # Returns
/// `bool` - `true` when the tool targets a [`VideoSession`].
pub(crate) fn tool_expects_video(tool: &str, args: &Value) -> bool {
    if !tool.starts_with(PREFIX_VIDEO_TOOL) {
        return false;
    }
    if matches!(
        tool,
        TOOL_VIDEO_CREATE
            | TOOL_VIDEO_OPEN_PROJECT
            | TOOL_VIDEO_IMPORT_EDL
            | TOOL_VIDEO_PROBE
            | TOOL_VIDEO_MEASURE_LOUDNESS_LUFS
            | TOOL_VIDEO_AUDIO_WAVEFORM
            | TOOL_VIDEO_DETECT_SILENCE_REGIONS
            | TOOL_VIDEO_EXTRACT_FILMSTRIP
            | TOOL_VIDEO_NORMALIZE_LOUDNESS
            | TOOL_VIDEO_DETECT_BEATS
            | TOOL_VIDEO_MIXDOWN_AUDIO
            | TOOL_VIDEO_MATCH_CLIP_COLOR
    ) {
        return false;
    }
    if tool == TOOL_VIDEO_AUDIO_DSP
        && args.get(KEY_ARG_PCM_SAMPLES).is_some()
        && args.get(KEY_ARG_FILTERS).is_some()
    {
        return false;
    }
    if tool == TOOL_VIDEO_GENERATE_PROXY {
        return args.get(KEY_ARG_ATTACH_CLIP_ID).is_some();
    }
    if tool == TOOL_VIDEO_DETECT_SCENE_CUTS {
        return args.get(KEY_ARG_PATH).is_none();
    }
    true
}

/// Reports whether a tool call requires a photo document session given its argument payload.
///
/// # Arguments
/// - `&str` - Dotted tool identifier.
/// - `&Value` - Tool argument object.
///
/// # Returns
/// `bool` - `true` when the tool targets a photo [`Document`].
pub(crate) fn tool_expects_photo(tool: &str, args: &Value) -> bool {
    if matches!(
        tool,
        TOOL_DEVELOP_RAW_OPEN
            | TOOL_DEVELOP_EXPORT_CUBE_LUT
            | TOOL_ASTRO_WCS_TRANSFORM
            | TOOL_ASTRO_PROJECT_CATALOG_OBJECTS
            | TOOL_ASTRO_REPROJECT_WCS_MOSAIC
    ) {
        return false;
    }
    if tool.starts_with(PREFIX_LAYER_TOOL)
        || tool.starts_with(PREFIX_PAINT_TOOL)
        || tool.starts_with(PREFIX_SELECTION_TOOL)
        || tool.starts_with(PREFIX_SELECT_TOOL)
        || tool.starts_with(PREFIX_TRANSFORM_TOOL)
        || tool.starts_with(PREFIX_RETOUCH_TOOL)
        || tool.starts_with(PREFIX_FILTER_TOOL)
        || tool.starts_with(PREFIX_MASK_TOOL)
        || tool.starts_with(PREFIX_VECTOR_TOOL)
        || tool.starts_with(PREFIX_TEXT_TOOL)
        || tool.starts_with(PREFIX_SMART_TOOL)
        || tool.starts_with(PREFIX_LAYOUT_TOOL)
        || tool.starts_with(PREFIX_COMP_TOOL)
        || tool.starts_with(PREFIX_EXPORT_TOOL)
        || tool.starts_with(PREFIX_DEVELOP_TOOL)
        || tool.starts_with(PREFIX_ASTRO_TOOL)
    {
        return true;
    }
    if tool == TOOL_FORMATS_ENCODE_TIFF_MULTIPAGE {
        return args.get(KEY_ARG_SOURCE_SESSION_IDS).is_none();
    }
    matches!(
        tool,
        TOOL_SESSION_SAVE_PROJECT
            | TOOL_SESSION_EXPORT_IMAGE
            | TOOL_INSPECT_LAYER_OPAQUE_BOUNDS
            | TOOL_INSPECT_LIGHT_METER
            | TOOL_INSPECT_COVERAGE
            | TOOL_FORMATS_EXPORT_PDF
            | TOOL_FORMATS_EXPORT_SVG
            | TOOL_FORMATS_EXPORT_ANIMATION
            | TOOL_FORMATS_ENCODE_EXR
            | TOOL_FORMATS_ENCODE_DNG
            | TOOL_FORMATS_ENCODE_CMYK_TIFF
            | TOOL_FORMATS_ENCODE_PSD_ICC
    )
}

/// Registers any virtual photo or video sessions produced by a step during `pipeline.run(dry_run: true)`.
///
/// # Arguments
/// - `usize` - Step index for deterministic virtual ID generation.
/// - `&str` - Step tool identifier.
/// - `&Value` - Step arguments object.
/// - `Option<&str>` - Resolved target session ID for the step.
/// - `&mut Option<String>` - Active pipeline session cursor updated when a step switches sessions.
/// - `&mut BTreeMap<String, bool>` - Virtual session domain map (`true` = photo, `false` = video).
///
/// # Returns
/// `Result<(), String>` - `Ok(())` or collision error (e.g., overwriting a video session with a photo output).
pub(crate) fn register_dry_run_virtual_sessions(
    idx: usize,
    step_tool: &str,
    step_args: &Value,
    step_sid: Option<&str>,
    current_sid: &mut Option<String>,
    session_is_photo: &mut BTreeMap<String, bool>,
) -> Result<(), String> {
    if matches!(
        step_tool,
        TOOL_SESSION_CREATE_PHOTO
            | TOOL_SESSION_OPEN_FILE
            | TOOL_DEVELOP_RAW_OPEN
            | TOOL_FORMATS_DECODE_TIFF_MULTIPAGE
    ) {
        let virtual_sid: String = step_sid
            .map(str::to_string)
            .unwrap_or_else(|| format!("{PREFIX_PHOTO_SESSION}dry-{idx}"));
        session_is_photo.insert(virtual_sid.clone(), true);
        *current_sid = Some(virtual_sid);
        return Ok(());
    }
    if step_tool == TOOL_VIDEO_CREATE
        || step_tool == TOOL_VIDEO_OPEN_PROJECT
        || step_tool == TOOL_VIDEO_IMPORT_EDL
    {
        let virtual_sid: String = step_sid
            .map(str::to_string)
            .unwrap_or_else(|| format!("{PREFIX_VIDEO_SESSION}dry-{idx}"));
        session_is_photo.insert(virtual_sid.clone(), false);
        *current_sid = Some(virtual_sid);
        return Ok(());
    }
    if step_tool == TOOL_ASTRO_REPROJECT_WCS_MOSAIC {
        let virtual_sid: String = step_args
            .get(KEY_ARG_OUTPUT_SESSION)
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| format!("{PREFIX_PHOTO_SESSION}dry-{idx}"));
        session_is_photo.insert(virtual_sid.clone(), true);
        *current_sid = Some(virtual_sid);
        return Ok(());
    }
    if step_tool == TOOL_VIDEO_MATCH_CLIP_COLOR {
        let target_is_video: bool = step_sid
            .and_then(|s: &str| session_is_photo.get(s))
            .is_some_and(|&is_photo: &bool| !is_photo);
        if let Some(out_sid) = step_args
            .get(KEY_ARG_OUTPUT_SESSION)
            .and_then(Value::as_str)
        {
            let out_is_video: bool = session_is_photo
                .get(out_sid)
                .is_some_and(|&is_photo: &bool| !is_photo);
            if out_is_video || (target_is_video && step_sid == Some(out_sid)) {
                return Err(ERR_DRY_VIDEO_OVERWRITE.to_string());
            }
            session_is_photo.insert(out_sid.to_string(), true);
            *current_sid = Some(out_sid.to_string());
        } else if target_is_video {
            let virtual_sid: String = format!("{PREFIX_PHOTO_SESSION}dry-{idx}");
            session_is_photo.insert(virtual_sid.clone(), true);
            *current_sid = Some(virtual_sid);
        }
        return Ok(());
    }
    if step_tool == TOOL_WORKSPACE_OPEN_MANY
        && let Some(files) = step_args.get(KEY_ARG_FILES).and_then(Value::as_array)
    {
        for (fidx, item) in files.iter().enumerate() {
            let kind_opt: Option<&str> = item.get(KEY_ARG_KIND).and_then(Value::as_str);
            let path_str: &str = item.get(KEY_ARG_PATH).and_then(Value::as_str).unwrap_or("");
            let ext: String = path_str
                .rsplit('.')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            let is_video: bool = kind_opt == Some(KEY_ARG_VIDEO)
                || (kind_opt != Some(KEY_ARG_PHOTO)
                    && VIDEO_MEDIA_EXTENSIONS.contains(&ext.as_str()));
            let prefix: &str = if is_video {
                PREFIX_VIDEO_SESSION
            } else {
                PREFIX_PHOTO_SESSION
            };
            let virtual_sid: String = item
                .get(KEY_SESSION_ID)
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| format!("{prefix}dry-{idx}-{fidx}"));
            session_is_photo.insert(virtual_sid.clone(), !is_video);
            *current_sid = Some(virtual_sid);
        }
        return Ok(());
    }
    if step_tool == TOOL_SESSION_CLONE
        && let Some(src) = step_sid
        && let Some(&is_photo) = session_is_photo.get(src)
        && let Some(dst) = step_args
            .get(KEY_ARG_TARGET_SESSION)
            .and_then(Value::as_str)
    {
        session_is_photo.insert(dst.to_string(), is_photo);
    }
    if step_tool == TOOL_SESSION_CLOSE
        && let Some(closed_sid) = step_sid
    {
        let _: Option<bool> = session_is_photo.remove(closed_sid);
        if current_sid.as_deref() == Some(closed_sid) {
            *current_sid = session_is_photo.keys().next().cloned();
        }
    }
    for aux_key in [
        KEY_ARG_OUTPUT_SESSION,
        KEY_ARG_SKY_MODEL_SESSION,
        KEY_ARG_STARS_SESSION,
        KEY_ARG_LOW_REJ_SESSION,
        KEY_ARG_HIGH_REJ_SESSION,
        KEY_ARG_TO_PHOTO_SESSION,
    ] {
        if let Some(aux_sid) = step_args.get(aux_key).and_then(Value::as_str) {
            session_is_photo.insert(aux_sid.to_string(), true);
        }
    }
    Ok(())
}

/// Validates session existence and domain compatibility for `workspace.transfer_layer` and `workspace.transfer_grade` during `dry_run`.
///
/// # Arguments
/// - `&str` - Step or task tool identifier.
/// - `&Value` - Tool argument object.
/// - `Option<&str>` - Resolved fallback target session ID.
/// - `&BTreeMap<String, bool>` - Open and virtual session domain map (`true` = photo, `false` = video).
///
/// # Returns
/// `Result<(), (Option<String>, String)>` - `Ok(())` when valid or `(offending_session_id, error_message)`.
pub(crate) fn validate_dry_run_transfer_step(
    tool: &str,
    args: &Value,
    fallback_sid: Option<&str>,
    session_is_photo: &BTreeMap<String, bool>,
) -> Result<(), (Option<String>, String)> {
    if tool != TOOL_WORKSPACE_TRANSFER_LAYER && tool != TOOL_WORKSPACE_TRANSFER_GRADE {
        return Ok(());
    }
    let Some(src_sid) = args.get(KEY_ARG_SOURCE_SESSION).and_then(Value::as_str) else {
        return Err((None, ERR_NO_SESSION.to_string()));
    };
    let Some(&src_is_photo) = session_is_photo.get(src_sid) else {
        return Err((
            Some(src_sid.to_string()),
            format!("{ERR_NO_SESSION}: {src_sid}"),
        ));
    };
    let dst_sid_opt: Option<&str> = args
        .get(KEY_ARG_TARGET_SESSION)
        .and_then(Value::as_str)
        .or(fallback_sid);
    let Some(dst_sid) = dst_sid_opt else {
        return Err((None, ERR_NO_SESSION.to_string()));
    };
    let Some(&dst_is_photo) = session_is_photo.get(dst_sid) else {
        return Err((
            Some(dst_sid.to_string()),
            format!("{ERR_NO_SESSION}: {dst_sid}"),
        ));
    };
    if tool == TOOL_WORKSPACE_TRANSFER_LAYER {
        if !src_is_photo {
            return Err((
                Some(src_sid.to_string()),
                format!("{ERR_DOMAIN_MISMATCH}: {tool}"),
            ));
        }
        if !dst_is_photo {
            return Err((
                Some(dst_sid.to_string()),
                format!("{ERR_DOMAIN_MISMATCH}: {tool}"),
            ));
        }
    } else if tool == TOOL_WORKSPACE_TRANSFER_GRADE {
        let mode: &str = args.get(KEY_ARG_MODE).and_then(Value::as_str).unwrap_or("");
        if mode == MODE_CLIP_GRADE && (src_is_photo || dst_is_photo) {
            return Err((
                Some(dst_sid.to_string()),
                format!("{ERR_DOMAIN_MISMATCH}: {tool}"),
            ));
        }
    }
    Ok(())
}
