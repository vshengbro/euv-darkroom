pub(crate) const MCP_PROTOCOL_VERSION: &str = "2025-03-26";
pub(crate) const MCP_SERVER_NAME: &str = "euv-darkroom";
pub(crate) const MCP_SERVER_VERSION: &str = "0.1.0";
pub(crate) const JSONRPC_VERSION: &str = "2.0";
pub(crate) const METHOD_INITIALIZE: &str = "initialize";
pub(crate) const METHOD_INITIALIZED: &str = "notifications/initialized";
pub(crate) const METHOD_CANCELLED: &str = "notifications/cancelled";
pub(crate) const METHOD_PROGRESS: &str = "notifications/progress";
pub(crate) const METHOD_PING: &str = "ping";
pub(crate) const METHOD_TOOLS_LIST: &str = "tools/list";
pub(crate) const METHOD_TOOLS_CALL: &str = "tools/call";
pub(crate) const METHOD_RESOURCES_LIST: &str = "resources/list";
pub(crate) const METHOD_RESOURCES_TEMPLATES_LIST: &str = "resources/templates/list";
pub(crate) const METHOD_RESOURCES_READ: &str = "resources/read";
pub(crate) const METHOD_PROMPTS_LIST: &str = "prompts/list";
pub(crate) const METHOD_PROMPTS_GET: &str = "prompts/get";
pub(crate) const METHOD_LOGGING_SET_LEVEL: &str = "logging/setLevel";
pub(crate) const METHOD_COMPLETION_COMPLETE: &str = "completion/complete";
pub(crate) const RESOURCE_URI_PREFIX: &str = "darkroom://session/";
pub(crate) const RESOURCE_SUFFIX_PREVIEW: &str = "/preview.png";
pub(crate) const RESOURCE_SUFFIX_SCOPES: &str = "/scopes.png";
pub(crate) const RESOURCE_TEMPLATE_SUMMARY: &str = "darkroom://session/{id}";
pub(crate) const RESOURCE_TEMPLATE_PREVIEW: &str = "darkroom://session/{id}/preview.png";
pub(crate) const RESOURCE_TEMPLATE_SCOPES: &str = "darkroom://session/{id}/scopes.png";
pub(crate) const RESOURCE_NAME_SUMMARY: &str = "Session Summary";
pub(crate) const RESOURCE_NAME_PREVIEW: &str = "Session Preview Image";
pub(crate) const RESOURCE_NAME_SCOPES: &str = "Session Broadcast Scopes";
pub(crate) const RESOURCE_DESC_SUMMARY: &str =
    "JSON structural summary of an open Darkroom photo or video session.";
pub(crate) const RESOURCE_DESC_PREVIEW: &str =
    "Downscaled PNG visual preview rendered from an open Darkroom session.";
pub(crate) const RESOURCE_DESC_SCOPES: &str =
    "Composite PNG broadcast scopes chart (RGB histogram, waveform, parade, vectorscope).";
pub(crate) const MIME_APPLICATION_JSON: &str = "application/json";
pub(crate) const MIME_IMAGE_PNG: &str = "image/png";
pub(crate) const KEY_JSONRPC: &str = "jsonrpc";
pub(crate) const KEY_METHOD: &str = "method";
pub(crate) const KEY_PARAMS: &str = "params";
pub(crate) const KEY_RESULT: &str = "result";
pub(crate) const KEY_ERROR: &str = "error";
pub(crate) const KEY_CODE: &str = "code";
pub(crate) const KEY_MESSAGE: &str = "message";
pub(crate) const KEY_NAME: &str = "name";
pub(crate) const KEY_ARGUMENTS: &str = "arguments";
pub(crate) const KEY_SESSION_ID: &str = "session_id";
pub(crate) const KEY_CONTENT: &str = "content";
pub(crate) const KEY_TYPE: &str = "type";
pub(crate) const KEY_TEXT: &str = "text";
pub(crate) const KEY_IMAGE: &str = "image";
pub(crate) const KEY_DATA: &str = "data";
pub(crate) const KEY_BLOB: &str = "blob";
pub(crate) const KEY_IS_ERROR: &str = "isError";
pub(crate) const KEY_TOOLS: &str = "tools";
pub(crate) const KEY_DESCRIPTION: &str = "description";
pub(crate) const KEY_INPUT_SCHEMA: &str = "inputSchema";
pub(crate) const KEY_PROTOCOL_VERSION: &str = "protocolVersion";
pub(crate) const KEY_CAPABILITIES: &str = "capabilities";
pub(crate) const KEY_RESOURCES: &str = "resources";
pub(crate) const KEY_RESOURCE_TEMPLATES: &str = "resourceTemplates";
pub(crate) const KEY_URI_TEMPLATE: &str = "uriTemplate";
pub(crate) const KEY_PROMPTS: &str = "prompts";
pub(crate) const KEY_LOGGING: &str = "logging";
pub(crate) const KEY_COMPLETIONS: &str = "completions";
pub(crate) const KEY_COMPLETION: &str = "completion";
pub(crate) const KEY_ANNOTATIONS: &str = "annotations";
pub(crate) const KEY_ARGUMENT: &str = "argument";
pub(crate) const KEY_VALUE: &str = "value";
pub(crate) const KEY_VALUES: &str = "values";
pub(crate) const KEY_HAS_MORE: &str = "hasMore";
pub(crate) const REF_PROMPT: &str = "ref/prompt";
pub(crate) const REF_RESOURCE: &str = "ref/resource";
pub(crate) const REF_TOOL: &str = "ref/tool";
pub(crate) const MAX_COMPLETION_VALUES: usize = 100;
pub(crate) const ERR_INVALID_COMPLETION_PARAMS: &str =
    "completion/complete requires ref and argument objects";
pub(crate) const KEY_ARG_TOOL: &str = "tool";
pub(crate) const KEY_ARG_TOOL_NAME: &str = "tool_name";
pub(crate) const KEY_ARG_GOAL: &str = "goal";
pub(crate) const KEY_ARG_RECIPE: &str = "recipe";
pub(crate) const KEY_ARG_PRESET: &str = "preset";
pub(crate) const KEY_ARG_PRESET_NAME: &str = "preset_name";
pub(crate) const KEY_ARG_MACRO: &str = "macro";
pub(crate) const KEY_ARG_MACRO_NAME: &str = "macro_name";
pub(crate) const KEY_ARG_CHECKPOINT: &str = "checkpoint";
pub(crate) const KEY_ARG_SRC_SESSION: &str = "source_session_id";
pub(crate) const KEY_ARG_DST_SESSION: &str = "target_session_id";
pub(crate) const KEY_ARG_SRC_CHECKPOINT: &str = "source_checkpoint";
pub(crate) const KEY_ARG_DST_CHECKPOINT: &str = "target_checkpoint";
pub(crate) const KEY_ARG_REF_CHECKPOINT: &str = "reference_checkpoint";
pub(crate) const KEY_ARG_CATEGORY: &str = "category";
pub(crate) const KEY_ARG_FORMAT: &str = "format";
pub(crate) const KEY_SCHEMA_PROPS: &str = "properties";
pub(crate) const KEY_SCHEMA_ENUM: &str = "enum";
pub(crate) const KEY_SCHEMA_ITEMS: &str = "items";
pub(crate) const KEY_SCHEMA_ONE_OF: &str = "oneOf";
pub(crate) const KEY_SCHEMA_ANY_OF: &str = "anyOf";
pub(crate) const PREFIX_PRESET_DOT: &str = "preset.";
pub(crate) const PREFIX_MACRO_DOT: &str = "macro.";
pub(crate) const PREFIX_CHECKPOINT_DOT: &str = "checkpoint.";
pub(crate) const COMPLETION_LOOKS: &[&str] = &[
    "cinematic",
    "teal_orange",
    "filmic_warm",
    "bleach_bypass",
    "monochrome",
];
pub(crate) const COMPLETION_ASPECTS: &[&str] = &["free", "16:9", "9:16", "2.39:1", "4:3", "1:1"];
pub(crate) const COMPLETION_TONE_MAPS: &[&str] = &["none", "reinhard", "aces", "ag_x", "filmic"];
pub(crate) const COMPLETION_FORMATS: &[&str] = &[
    "png", "jpeg", "tiff", "webp", "exr", "fits", "hdr", "pfm", "dng", "psd", "psb", "mp4", "mov",
    "edl", "fcpxml",
];
pub(crate) const COMPLETION_RECIPES: &[&str] = &[
    "portrait_retouch",
    "portrait_studio",
    "landscape_enhance",
    "raw_landscape_hdr",
    "astro_stretch",
    "astro_narrowband",
    "astro_planetary",
    "product_cleanup",
    "product_white_bg",
    "color_grade_cinematic",
    "low_light_denoise",
    "hdr_tone_map",
    "video_social_cut",
    "video_cinema_grade",
    "video_shorts_9x16",
    "batch_web_export",
    "print_soft_proof",
    "focus_macro_stack",
    "social_thumbnails",
    "film_portra_portrait",
    "astro_sho_narrowband",
    "video_auto_jumpcut",
    "video_grid_2x2",
    "raw_to_dng_archive",
    "portrait_pro_retouch",
    "astro_deep_sky_master",
    "video_chroma_master",
    "video_beat_sync_reel",
    "print_cmyk_package",
    "cinema_lut_authoring",
];
pub(crate) const KEY_LIST_CHANGED: &str = "listChanged";
pub(crate) const KEY_SUBSCRIBE: &str = "subscribe";
pub(crate) const KEY_SERVER_INFO: &str = "serverInfo";
pub(crate) const KEY_VERSION: &str = "version";
pub(crate) const KEY_CONTENTS: &str = "contents";
pub(crate) const KEY_MIME_TYPE: &str = "mimeType";
pub(crate) const KEY_MESSAGES: &str = "messages";
pub(crate) const KEY_ROLE: &str = "role";
pub(crate) const KEY_USER: &str = "user";
pub(crate) const KEY_REQUIRED: &str = "required";
pub(crate) const KEY_LEVEL: &str = "level";
pub(crate) const KEY_REQUEST_ID: &str = "requestId";
pub(crate) const KEY_META: &str = "_meta";
pub(crate) const KEY_PROGRESS_TOKEN: &str = "progressToken";
pub(crate) const KEY_PROGRESS: &str = "progress";
pub(crate) const KEY_TOTAL: &str = "total";
pub(crate) const KEY_DATA_BASE64: &str = "data_base64";
pub(crate) const KEY_MIME_TYPE_SNAKE: &str = "mime_type";
pub(crate) const ERR_JSON_PARSE: &str = "invalid JSON payload";
pub(crate) const ERR_INVALID_REQUEST_OBJ: &str = "JSON-RPC request must be a JSON object";
pub(crate) const ERR_METHOD_UNKNOWN: &str = "unsupported JSON-RPC method";
pub(crate) const ERR_MISSING_TOOL_NAME: &str = "missing tool name in tools/call";
pub(crate) const ERR_UNKNOWN_RESOURCE: &str = "unknown session resource URI";
pub(crate) const ERR_UNKNOWN_PROMPT: &str = "unknown MCP prompt name";
pub(crate) const ERR_MISSING_PROMPT_ARG: &str = "missing required prompt argument";
pub(crate) const ERR_INVALID_LOG_LEVEL: &str = "invalid RFC 5424 MCP log level";
pub(crate) const ERR_REQUEST_CANCELLED: &str = "request was cancelled by client notification";
pub(crate) const ERR_EMPTY_BATCH: &str = "JSON-RPC batch array must not be empty";
pub(crate) const KEY_ARG_JOB_ID: &str = "job_id";
pub(crate) const ERR_RPC_PARSE_CODE: i32 = -32700;
pub(crate) const ERR_RPC_INVALID_REQ_CODE: i32 = -32600;
pub(crate) const ERR_RPC_METHOD_CODE: i32 = -32601;
pub(crate) const ERR_RPC_PARAMS_CODE: i32 = -32602;
pub(crate) const ERR_RPC_CANCELLED_CODE: i32 = -32800;
pub(crate) const VALID_LOG_LEVELS: &[&str] = &[
    "debug",
    "info",
    "notice",
    "warning",
    "error",
    "critical",
    "alert",
    "emergency",
];
pub(crate) const PROMPT_RAW_PORTRAIT: &str = "raw_portrait_retouch";
pub(crate) const PROMPT_ASTRO_STACK: &str = "astro_deep_sky_stack";
pub(crate) const PROMPT_VIDEO_GRADE: &str = "video_color_grade_cut";
pub(crate) const PROMPT_ECOMMERCE: &str = "ecommerce_product_cleanup";
pub(crate) const PROMPT_HDR_LANDSCAPE: &str = "hdr_landscape_merge";
pub(crate) const PROMPT_DESC_RAW_PORTRAIT: &str = "Develop a camera RAW/DNG portrait, balance skin tones, apply frequency separation retouching and verify with preview & scopes.";
pub(crate) const PROMPT_DESC_ASTRO_STACK: &str = "Align and stack astrophotography subframes, extract sky gradient, run OKLab wavelets, protect stars and measure FWHM.";
pub(crate) const PROMPT_DESC_VIDEO_GRADE: &str = "Trim and color-grade a multi-track video timeline with VideoPsGrade, aspect reframing and broadcast scope verification.";
pub(crate) const PROMPT_DESC_ECOMMERCE: &str = "Clean studio product shot: neutral gray-card WB, clean backdrop isolation, sharpness polish and color-accurate sRGB export.";
pub(crate) const PROMPT_DESC_HDR_LANDSCAPE: &str = "Merge bracketed exposure layers into linear HDR, apply filmic tone mapping, enhance local clarity and check dynamic range.";
pub(crate) const ARG_PATH: &str = "path";
pub(crate) const ARG_SKIN_SMOOTH: &str = "skin_smoothness";
pub(crate) const ARG_WARMTH: &str = "warmth";
pub(crate) const ARG_STRETCH: &str = "stretch";
pub(crate) const ARG_WAVELET: &str = "wavelet_strength";
pub(crate) const ARG_LOOK: &str = "look";
pub(crate) const ARG_ASPECT: &str = "aspect";
pub(crate) const ARG_OUTPUT_PATH: &str = "output_path";
pub(crate) const ARG_TONE_MAP: &str = "tone_map";
pub(crate) const ARG_VIBRANCE: &str = "vibrance";
pub(crate) const DESC_ARG_PATH: &str = "Local path to source RAW or image file.";
pub(crate) const DESC_ARG_SKIN_SMOOTH: &str = "Optional retouch denoise strength (0.0..=1.0).";
pub(crate) const DESC_ARG_WARMTH: &str = "Optional white-balance warmth shift (-0.5..=0.5).";
pub(crate) const DESC_ARG_SESSION: &str = "Optional existing Darkroom session ID.";
pub(crate) const DESC_ARG_STRETCH: &str = "Optional asinh stretch intensity (0.0..=30.0).";
pub(crate) const DESC_ARG_WAVELET: &str = "Optional fine-scale wavelet gain (0.0..=1.0).";
pub(crate) const DESC_ARG_LOOK: &str = "Optional grading look (cinematic, neutral, vibrant).";
pub(crate) const DESC_ARG_ASPECT: &str = "Optional target aspect preset (16:9, 9:16, 1:1).";
pub(crate) const DESC_ARG_OUTPUT_PATH: &str = "Optional output export path.";
pub(crate) const DESC_ARG_TONE_MAP: &str =
    "Optional filmic tone map (aces, ag_x, filmic, reinhard).";
pub(crate) const DESC_ARG_VIBRANCE: &str = "Optional vibrance boost (0.0..=1.0).";
pub(crate) const DEFAULT_ACTIVE_LABEL: &str = "active";
pub(crate) const DEFAULT_SMOOTH_VAL: &str = "0.35";
pub(crate) const DEFAULT_WARMTH_VAL: &str = "0.08";
pub(crate) const DEFAULT_STRETCH_VAL: &str = "12.0";
pub(crate) const DEFAULT_WAVELET_VAL: &str = "0.25";
pub(crate) const DEFAULT_LOOK_VAL: &str = "cinematic";
pub(crate) const DEFAULT_ASPECT_VAL: &str = "16:9";
pub(crate) const DEFAULT_TONE_MAP_VAL: &str = "aces";
pub(crate) const DEFAULT_VIBRANCE_VAL: &str = "0.25";
pub(crate) const DEFAULT_OUTPUT_VAL: &str = "product_clean.png";
