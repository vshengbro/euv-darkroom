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
