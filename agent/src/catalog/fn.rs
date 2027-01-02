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
            | TOOL_COMP_LIST
            | TOOL_ASTRO_ANALYZE
            | TOOL_ASTRO_MEASURE_STARS
            | TOOL_ASTRO_LUCKY_TELEMETRY
            | TOOL_ASTRO_STAR_TILT_DIAGNOSTICS
            | TOOL_FORMATS_INSPECT_ICC
            | TOOL_FORMATS_INSPECT_XMP
            | TOOL_FORMATS_INSPECT_BIGTIFF
            | TOOL_FORMATS_INSPECT_ISOBMFF
            | TOOL_VIDEO_PROBE
            | TOOL_VIDEO_MEASURE_LOUDNESS_LUFS
            | TOOL_VIDEO_AUDIO_WAVEFORM
            | TOOL_VIDEO_DETECT_SCENE_CUTS
            | TOOL_VIDEO_DETECT_SILENCE_REGIONS
            | TOOL_INSPECT_SUMMARY
            | TOOL_INSPECT_SCOPES
            | TOOL_INSPECT_PROBE_COLOR
            | TOOL_INSPECT_LIGHT_METER
            | TOOL_INSPECT_COVERAGE
            | TOOL_INSPECT_METADATA
            | TOOL_INSPECT_PREVIEW_IMAGE
            | TOOL_INSPECT_COMPARE_SNAPSHOTS
            | TOOL_INSPECT_LAYER_OPAQUE_BOUNDS
            | TOOL_DEVELOP_ESTIMATE_HORIZON_ANGLE
            | TOOL_DEVELOP_CIE_1931_GAMUT
            | TOOL_ASTRO_PROJECT_CATALOG_OBJECTS
            | TOOL_ASTRO_WCS_TRANSFORM
            | TOOL_ASTRO_ESTIMATE_PSF
            | TOOL_VIDEO_DETECT_BEATS
            | TOOL_VIDEO_AUDIT_HEALTH
            | TOOL_UI_GET_STATE
            | TOOL_WORKSPACE_LIST_PROJECTS
            | TOOL_WORKSPACE_MEMORY_STATS
            | TOOL_JOBS_STATUS
            | TOOL_JOBS_LIST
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
                | TOOL_LAYER_UNGROUP
                | TOOL_COMP_REMOVE
                | TOOL_TEXT_RASTERIZE_LAYER
                | TOOL_SMART_REMOVE_FILTER
                | TOOL_SMART_RASTERIZE_LAYER
                | TOOL_RETOUCH_CONTENT_AWARE_FILL
                | TOOL_TRANSFORM_CROP
                | TOOL_TRANSFORM_RESIZE
                | TOOL_TRANSFORM_CANVAS_SIZE
                | TOOL_FORMATS_EXPORT_PDF
                | TOOL_FORMATS_EXPORT_SVG
                | TOOL_FORMATS_EXPORT_ANIMATION
                | TOOL_FORMATS_ENCODE_EXR
                | TOOL_FORMATS_ENCODE_DNG
                | TOOL_FORMATS_ENCODE_TIFF_MULTIPAGE
                | TOOL_FORMATS_ENCODE_CMYK_TIFF
                | TOOL_FORMATS_ENCODE_PSD_ICC
                | TOOL_EXPORT_ARTBOARDS
                | TOOL_EXPORT_SLICES
                | TOOL_DEVELOP_EXPORT_CUBE_LUT
                | TOOL_VIDEO_SAVE_PROJECT
                | TOOL_VIDEO_REMOVE_CLIP
                | TOOL_VIDEO_EXPORT
                | TOOL_VIDEO_EXPORT_SUBTITLES
                | TOOL_VIDEO_EXPORT_EDL
                | TOOL_VIDEO_EXPORT_FCPXML
                | TOOL_VIDEO_EXPORT_CHAPTERS
                | TOOL_VIDEO_GENERATE_PROXY
                | TOOL_PIPELINE_RUN
                | TOOL_MACRO_PLAY
                | TOOL_PARALLEL_EXECUTE
                | TOOL_PARALLEL_MAP_SESSIONS
                | TOOL_JOBS_SUBMIT
                | TOOL_JOBS_CANCEL
        );
    let idempotent: bool = read_only
        || matches!(
            name,
            TOOL_PRESET_SAVE
                | TOOL_CHECKPOINT_SAVE
                | TOOL_MACRO_IMPORT_JSON
                | TOOL_LAYER_SELECT
                | TOOL_LAYER_SET_PROPS
                | TOOL_LAYER_SET_GROUP_PROPS
                | TOOL_LAYER_SET_BLEND_IF
                | TOOL_LAYER_SET_STYLE
                | TOOL_LAYER_SET_STYLE_VISIBLE
                | TOOL_COMP_SAVE
                | TOOL_COMP_APPLY
                | TOOL_MASK_SET_PROPERTIES
                | TOOL_VECTOR_SET_MASK
                | TOOL_TEXT_UPDATE_LAYER
                | TOOL_SMART_UPDATE_FILTER
                | TOOL_LAYOUT_SET_GUIDES
                | TOOL_VIDEO_SET_AUDIO_TRACK
                | TOOL_VIDEO_SET_CLIP_PROPS
                | TOOL_VIDEO_SET_CLIP_GRADE
                | TOOL_VIDEO_TRIM_CLIP
                | TOOL_VIDEO_SET_KEYFRAME
                | TOOL_VIDEO_SET_SPEED_RAMP
                | TOOL_VIDEO_AUDIO_DSP
                | TOOL_VIDEO_SET_TRANSITION
                | TOOL_VIDEO_SET_PROXY
                | TOOL_VIDEO_APPLY_LAYOUT_PRESET
                | TOOL_VIDEO_NORMALIZE_LOUDNESS
                | TOOL_VIDEO_MIXDOWN_AUDIO
                | TOOL_UI_SET_VIEW
                | TOOL_UI_FOCUS_PANEL
                | TOOL_UI_SELECT_TOOL
                | TOOL_UI_SHOW_COMPARISON
                | TOOL_PIPELINE_BENCHMARK
                | TOOL_JOBS_AWAIT
                | TOOL_JOBS_CANCEL
        );
    let open_world: bool = matches!(
        name,
        TOOL_BATCH_RUN
            | TOOL_MACRO_PLAY
            | TOOL_SESSION_OPEN_FILE
            | TOOL_SESSION_SAVE_PROJECT
            | TOOL_SESSION_EXPORT_IMAGE
            | TOOL_DEVELOP_APPLY_LUT
            | TOOL_DEVELOP_APPLY_LUT_FILE
            | TOOL_DEVELOP_FUSED_GRADE
            | TOOL_DEVELOP_RAW_OPEN
            | TOOL_FORMATS_RAW_PREVIEW
            | TOOL_FORMATS_INSPECT_ICC
            | TOOL_FORMATS_INSPECT_XMP
            | TOOL_FORMATS_INSPECT_BIGTIFF
            | TOOL_FORMATS_INSPECT_ISOBMFF
            | TOOL_FORMATS_EXPORT_PDF
            | TOOL_FORMATS_EXPORT_SVG
            | TOOL_FORMATS_EXPORT_ANIMATION
            | TOOL_FORMATS_ENCODE_EXR
            | TOOL_FORMATS_ENCODE_DNG
            | TOOL_FORMATS_ENCODE_TIFF_MULTIPAGE
            | TOOL_FORMATS_DECODE_TIFF_MULTIPAGE
            | TOOL_FORMATS_ENCODE_CMYK_TIFF
            | TOOL_FORMATS_ENCODE_PSD_ICC
            | TOOL_EXPORT_ARTBOARDS
            | TOOL_EXPORT_SLICES
            | TOOL_DEVELOP_EXPORT_CUBE_LUT
            | TOOL_LAYER_ADD
            | TOOL_VIDEO_OPEN_PROJECT
            | TOOL_VIDEO_SAVE_PROJECT
            | TOOL_VIDEO_PROBE
            | TOOL_VIDEO_ADD_CLIP
            | TOOL_VIDEO_ADD_AUDIO_CLIP
            | TOOL_VIDEO_EXPORT
            | TOOL_VIDEO_MEASURE_LOUDNESS_LUFS
            | TOOL_VIDEO_AUDIO_WAVEFORM
            | TOOL_VIDEO_IMPORT_SUBTITLES
            | TOOL_VIDEO_EXPORT_SUBTITLES
            | TOOL_VIDEO_EXPORT_EDL
            | TOOL_VIDEO_IMPORT_EDL
            | TOOL_VIDEO_EXPORT_FCPXML
            | TOOL_VIDEO_EXPORT_CHAPTERS
            | TOOL_VIDEO_DETECT_SCENE_CUTS
            | TOOL_VIDEO_DETECT_SILENCE_REGIONS
            | TOOL_VIDEO_EXTRACT_FILMSTRIP
            | TOOL_VIDEO_GENERATE_PROXY
            | TOOL_VIDEO_SET_PROXY
            | TOOL_VIDEO_MULTICAM_SWITCH
            | TOOL_VIDEO_RIPPLE_INSERT
            | TOOL_INSPECT_METADATA
            | TOOL_PARALLEL_EXECUTE
            | TOOL_PARALLEL_MAP_SESSIONS
            | TOOL_WORKSPACE_OPEN_MANY
            | TOOL_JOBS_SUBMIT
    );
    ToolAnnotations {
        read_only_hint: read_only,
        destructive_hint: destructive,
        idempotent_hint: idempotent,
        open_world_hint: open_world,
    }
}
