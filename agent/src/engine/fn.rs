use super::*;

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

/// Validates any filesystem path arguments in a pipeline step during `dry_run`.
///
/// # Arguments
/// - `&AgentSandboxConfig` - Active sandbox configuration.
/// - `&str` - Step tool identifier.
/// - `&Value` - Step argument object.
///
/// # Returns
/// `Result<(), String>` - `Ok(())` when all referenced paths satisfy the sandbox policy.
pub(crate) fn validate_step_sandbox_paths(
    sandbox: &AgentSandboxConfig,
    tool: &str,
    args: &Value,
) -> Result<(), String> {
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
    if let Some(inputs) = args.get(KEY_ARG_INPUTS).and_then(Value::as_array) {
        for item in inputs {
            if let Some(p) = item.as_str() {
                let _: PathBuf = sandbox.validate_read_path(p)?;
            }
        }
    }
    Ok(())
}
