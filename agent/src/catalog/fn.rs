use super::*;

/// Looks up a named reusable nested JSON Schema fragment for inline catalog expansion.
///
/// # Arguments
/// - `&str` - Schema reference identifier.
///
/// # Returns
/// `Option<&'static str>` - Raw JSON Schema text when found.
pub(crate) fn lookup_nested_schema(name: &str) -> Option<&'static str> {
    NESTED_SCHEMAS
        .iter()
        .find(|&&(k, _): &&(&str, &str)| k == name)
        .map(|&(_, v): &(&str, &str)| v)
}

/// Parses and expands a tool's Draft-07 JSON Schema with all nested domain schemas inlined.
///
/// # Arguments
/// - `&str` - Raw JSON Schema string from `TOOL_SPECS`.
///
/// # Returns
/// `Value` - Complete self-contained JSON Schema object.
pub(crate) fn build_tool_schema(raw: &str) -> Value {
    let parsed: Value = from_str(raw).unwrap_or_else(|_| Value::Object(Map::new()));
    validation::expand_schema_refs(&parsed)
}

/// Derives canonical MCP 2025 [`ToolAnnotations`] behavioral hints for a registered tool name.
///
/// # Arguments
/// - `&str` - Dotted tool identifier.
///
/// # Returns
/// `ToolAnnotations` - Classified read-only, destructive, idempotent and open-world hints.
pub(crate) fn classify_tool_annotations(name: &str) -> ToolAnnotations {
    let read_only: bool = matches!(
        name,
        TOOL_SYSTEM_CAPABILITIES
            | TOOL_CATALOG_SEARCH
            | TOOL_CATALOG_EXPORT_OPENAPI
            | TOOL_AGENT_PLAN_RECIPE
            | TOOL_PRESET_LIST
            | TOOL_MACRO_LIST
            | TOOL_MACRO_EXPORT_JSON
            | TOOL_CHECKPOINT_LIST
            | TOOL_SESSION_LIST
            | TOOL_SESSION_DIFF_SUMMARY
            | TOOL_LAYER_LIST
            | TOOL_ASTRO_ANALYZE
            | TOOL_ASTRO_MEASURE_STARS
            | TOOL_VIDEO_PROBE
            | TOOL_INSPECT_SUMMARY
            | TOOL_INSPECT_SCOPES
            | TOOL_INSPECT_PROBE_COLOR
            | TOOL_INSPECT_LIGHT_METER
            | TOOL_INSPECT_COVERAGE
            | TOOL_INSPECT_METADATA
            | TOOL_INSPECT_PREVIEW_IMAGE
            | TOOL_INSPECT_COMPARE_SNAPSHOTS
            | TOOL_UI_GET_STATE
    );
    let destructive: bool = !read_only
        && matches!(
            name,
            TOOL_BATCH_RUN
                | TOOL_PRESET_DELETE
                | TOOL_CHECKPOINT_RESTORE
                | TOOL_CHECKPOINT_DELETE
                | TOOL_SESSION_SAVE_PROJECT
                | TOOL_SESSION_EXPORT_IMAGE
                | TOOL_SESSION_CLOSE
                | TOOL_SESSION_UNDO
                | TOOL_SESSION_REDO
                | TOOL_LAYER_REMOVE
                | TOOL_LAYER_MERGE_DOWN
                | TOOL_LAYER_FLATTEN
                | TOOL_TRANSFORM_CROP
                | TOOL_TRANSFORM_RESIZE
                | TOOL_TRANSFORM_CANVAS_SIZE
                | TOOL_VIDEO_SAVE_PROJECT
                | TOOL_VIDEO_REMOVE_CLIP
                | TOOL_VIDEO_EXPORT
                | TOOL_PIPELINE_RUN
                | TOOL_MACRO_PLAY
        );
    let idempotent: bool = read_only
        || matches!(
            name,
            TOOL_PRESET_SAVE
                | TOOL_CHECKPOINT_SAVE
                | TOOL_MACRO_IMPORT_JSON
                | TOOL_LAYER_SELECT
                | TOOL_LAYER_SET_PROPS
                | TOOL_LAYER_SET_STYLE
                | TOOL_VIDEO_SET_AUDIO_TRACK
                | TOOL_VIDEO_SET_CLIP_PROPS
                | TOOL_VIDEO_SET_CLIP_GRADE
                | TOOL_VIDEO_TRIM_CLIP
                | TOOL_UI_SET_VIEW
                | TOOL_UI_FOCUS_PANEL
                | TOOL_UI_SELECT_TOOL
                | TOOL_UI_SHOW_COMPARISON
                | TOOL_PIPELINE_BENCHMARK
        );
    let open_world: bool = matches!(
        name,
        TOOL_BATCH_RUN
            | TOOL_MACRO_PLAY
            | TOOL_SESSION_OPEN_FILE
            | TOOL_SESSION_SAVE_PROJECT
            | TOOL_SESSION_EXPORT_IMAGE
            | TOOL_DEVELOP_APPLY_LUT
            | TOOL_DEVELOP_RAW_OPEN
            | TOOL_LAYER_ADD
            | TOOL_VIDEO_OPEN_PROJECT
            | TOOL_VIDEO_SAVE_PROJECT
            | TOOL_VIDEO_PROBE
            | TOOL_VIDEO_ADD_CLIP
            | TOOL_VIDEO_ADD_AUDIO_CLIP
            | TOOL_VIDEO_EXPORT
            | TOOL_INSPECT_METADATA
    );
    ToolAnnotations {
        read_only_hint: read_only,
        destructive_hint: destructive,
        idempotent_hint: idempotent,
        open_world_hint: open_world,
    }
}
