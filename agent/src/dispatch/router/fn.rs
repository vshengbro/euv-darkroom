use super::*;

/// Routes a tool name to its domain handler across Photo, Develop, Astro, Video, Inspect, Checkpoint, Automation and Planner.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&str` - Tool identifier.
/// - `Option<&str>` - Target session ID.
/// - `&Value` - Tool arguments object.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Affected session ID, revision and JSON result.
pub(crate) fn route_tool(
    engine: &mut AgentEngine,
    tool: &str,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    if let Some(res) = photo::dispatch_photo(engine, tool, sid, args) {
        return res;
    }
    if let Some(res) = document_pro::dispatch_document_pro(engine, tool, sid, args) {
        return res;
    }
    if let Some(res) = develop::dispatch_develop(engine, tool, sid, args) {
        return res;
    }
    if let Some(res) = formats::dispatch_formats(engine, tool, sid, args) {
        return res;
    }
    if let Some(res) = astro::dispatch_astro(engine, tool, sid, args) {
        return res;
    }
    if let Some(res) = astro_pro::dispatch_astro_pro(engine, tool, sid, args) {
        return res;
    }
    if let Some(res) = video::dispatch_video(engine, tool, sid, args) {
        return res;
    }
    if let Some(res) = video_pro::dispatch_video_pro(engine, tool, sid, args) {
        return res;
    }
    if let Some(res) = inspect::dispatch_inspect(engine, tool, sid, args) {
        return res;
    }
    if let Some(res) = checkpoint::dispatch_checkpoint(engine, tool, sid, args) {
        return res;
    }
    if let Some(res) = automation::dispatch_automation(engine, tool, sid, args) {
        return res;
    }
    if let Some(res) = planner::dispatch_planner(engine, tool, sid, args) {
        return res;
    }
    if let Some(res) = macros::dispatch_macros(engine, tool, sid, args) {
        return res;
    }
    if let Some(res) = ui::dispatch_ui(engine, tool, sid, args) {
        return res;
    }
    if let Some(res) = parallel::dispatch_parallel(engine, tool, sid, args) {
        return res;
    }
    Err(format!("{ERR_UNKNOWN_TOOL}: {tool}"))
}
