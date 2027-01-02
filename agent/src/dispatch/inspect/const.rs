/// Number of entries in the CIEDE2000 hue-angle `(T, Rt_sin)` LUT over `[0.0, 360.0]`.
pub(crate) const HUE_LUT_LEN: usize = 1025;
/// Scale factor mapping `[0.0, 360.0]` degrees onto `HUE_LUT_LEN - 1` steps.
pub(crate) const HUE_LUT_SCALE: f32 = 1024.0 / 360.0;
/// Exact `25^7` constant in CIEDE2000 chroma weighting.
pub(crate) const POW25_7_F32: f32 = 6_103_515_625.0;
/// Radian-to-degree conversion constant (`180 / pi`).
pub(crate) const RAD_TO_DEG_F32: f32 = 57.295_78;
/// Pixel count threshold above which `inspect.compare_snapshots` uses the tiled parallel histogram fast path.
pub(crate) const LARGE_QA_PIXEL_THRESHOLD: usize = 65_536;
/// Number of fine bins in the per-strip CIEDE2000 P95 histogram (`200 / 4096 = 0.0488` dE resolution).
pub(crate) const DE_HIST_BINS: usize = 4096;
/// Upper Delta-E bound covered by the fine P95 histogram.
pub(crate) const DE_HIST_MAX: f64 = 200.0;
/// D65-normalized linear sRGB to CIE XYZ matrix row X (`SRGB_TO_XYZ[0] / 0.95047`).
pub(crate) const SRGB_TO_XYZ_D65_X: [f32; 3] = [
    0.412_456_4 / 0.950_47,
    0.357_576_1 / 0.950_47,
    0.180_437_5 / 0.950_47,
];
/// D65-normalized linear sRGB to CIE XYZ matrix row Y (`SRGB_TO_XYZ[1] / 1.0`).
pub(crate) const SRGB_TO_XYZ_D65_Y: [f32; 3] = [0.212_672_9, 0.715_152_2, 0.072_175];
/// D65-normalized linear sRGB to CIE XYZ matrix row Z (`SRGB_TO_XYZ[2] / 1.08883`).
pub(crate) const SRGB_TO_XYZ_D65_Z: [f32; 3] = [
    0.019_333_9 / 1.088_83,
    0.119_192 / 1.088_83,
    0.950_304_1 / 1.088_83,
];
/// SSIM stability constant C1 (`(0.01 * 1.0)^2`).
pub(crate) const SSIM_C1: f64 = 0.0001;
/// SSIM stability constant C2 (`(0.03 * 1.0)^2`).
pub(crate) const SSIM_C2: f64 = 0.0009;
/// Degree-5 least-squares polynomial coefficients for `1.055 * t^(5/3) - 0.055` (`t = x^(1/4)`, error `< 4.3e-5`).
pub(crate) const SRGB_POLY_C0: f32 = -0.062_523_45;
/// Degree-1 coefficient of the `t = x^(1/4)` sRGB transfer polynomial.
pub(crate) const SRGB_POLY_C1: f32 = 0.173_080_15;
/// Degree-2 coefficient of the `t = x^(1/4)` sRGB transfer polynomial.
pub(crate) const SRGB_POLY_C2: f32 = 1.216_524;
/// Degree-3 coefficient of the `t = x^(1/4)` sRGB transfer polynomial.
pub(crate) const SRGB_POLY_C3: f32 = -0.512_655_14;
/// Degree-4 coefficient of the `t = x^(1/4)` sRGB transfer polynomial.
pub(crate) const SRGB_POLY_C4: f32 = 0.237_929_36;
/// Degree-5 coefficient of the `t = x^(1/4)` sRGB transfer polynomial.
pub(crate) const SRGB_POLY_C5: f32 = -0.052_358_76;
/// Label emitted for changed clip field `timeline_start_sec` in `session.diff_summary`.
pub(crate) const F_CLIP_TIMELINE_START: &str = "timeline_start_sec";
/// Label emitted for changed clip field `source_in_sec` in `session.diff_summary`.
pub(crate) const F_CLIP_SOURCE_IN: &str = "source_in_sec";
/// Label emitted for changed clip field `source_out_sec` in `session.diff_summary`.
pub(crate) const F_CLIP_SOURCE_OUT: &str = "source_out_sec";
/// Label emitted for changed clip field `speed` in `session.diff_summary`.
pub(crate) const F_CLIP_SPEED: &str = "speed";
/// Label emitted for changed clip field `opacity` in `session.diff_summary`.
pub(crate) const F_CLIP_OPACITY: &str = "opacity";
/// Label emitted for changed clip field `blend` in `session.diff_summary`.
pub(crate) const F_CLIP_BLEND: &str = "blend";
/// Label emitted for changed clip field `reversed` in `session.diff_summary`.
pub(crate) const F_CLIP_REVERSED: &str = "reversed";
/// Label emitted for changed clip field `transform` in `session.diff_summary`.
pub(crate) const F_CLIP_TRANSFORM: &str = "transform";
/// Label emitted for changed clip field `crop` in `session.diff_summary`.
pub(crate) const F_CLIP_CROP: &str = "crop";
/// Label emitted for changed clip field `grade` in `session.diff_summary`.
pub(crate) const F_CLIP_GRADE: &str = "grade";
/// Label emitted for changed clip field `masks` in `session.diff_summary`.
pub(crate) const F_CLIP_MASKS: &str = "masks";
/// Label emitted for changed clip field `transitions` in `session.diff_summary`.
pub(crate) const F_CLIP_TRANSITIONS: &str = "transitions";
/// OpenAPI specification version emitted by `catalog.export_openapi`.
pub(crate) const OPENAPI_VERSION: &str = "3.1.0";
/// Default API title for `catalog.export_openapi`.
pub(crate) const OPENAPI_DEFAULT_TITLE: &str = "Darkroom Agent API";
/// Default API version for `catalog.export_openapi`.
pub(crate) const OPENAPI_DEFAULT_VERSION: &str = "1.0.0";
/// Default API description for `catalog.export_openapi`.
pub(crate) const OPENAPI_DEFAULT_DESC: &str =
    "Self-describing OpenAPI 3.1 specification for the Darkroom AI Agent tool catalog.";
/// Default server URL for `catalog.export_openapi`.
pub(crate) const OPENAPI_DEFAULT_SERVER: &str = "http://localhost:8080";
/// Argument key `title` for `catalog.export_openapi`.
pub(crate) const K_OA_TITLE: &str = "title";
/// Argument key `server_url` for `catalog.export_openapi`.
pub(crate) const K_OA_SERVER_URL: &str = "server_url";
/// Argument key `include_mcp_annotations` for `catalog.export_openapi`.
pub(crate) const K_OA_INCLUDE_ANN: &str = "include_mcp_annotations";
/// OpenAPI key `openapi`.
pub(crate) const K_OA_OPENAPI: &str = "openapi";
/// OpenAPI key `info`.
pub(crate) const K_OA_INFO: &str = "info";
/// OpenAPI key `servers`.
pub(crate) const K_OA_SERVERS: &str = "servers";
/// OpenAPI key `tags`.
pub(crate) const K_OA_TAGS: &str = "tags";
/// OpenAPI key `paths`.
pub(crate) const K_OA_PATHS: &str = "paths";
/// OpenAPI key `components`.
pub(crate) const K_OA_COMPONENTS: &str = "components";
/// OpenAPI key `schemas`.
pub(crate) const K_OA_SCHEMAS: &str = "schemas";
/// OpenAPI key `post`.
pub(crate) const K_OA_POST: &str = "post";
/// OpenAPI key `operationId`.
pub(crate) const K_OA_OPERATION_ID: &str = "operationId";
/// OpenAPI key `summary`.
pub(crate) const K_OA_SUMMARY: &str = "summary";
/// OpenAPI key `requestBody`.
pub(crate) const K_OA_REQUEST_BODY: &str = "requestBody";
/// OpenAPI key `required`.
pub(crate) const K_OA_REQUIRED: &str = "required";
/// OpenAPI key `content`.
pub(crate) const K_OA_CONTENT: &str = "content";
/// OpenAPI key `schema`.
pub(crate) const K_OA_SCHEMA: &str = "schema";
/// OpenAPI key `responses`.
pub(crate) const K_OA_RESPONSES: &str = "responses";
/// OpenAPI vendor extension key for MCP 2025 tool annotations.
pub(crate) const K_OA_X_MCP_ANN: &str = "x-mcp-annotations";
/// OpenAPI component schema name `AgentRequest`.
pub(crate) const OA_SCHEMA_REQUEST: &str = "AgentRequest";
/// OpenAPI component schema name `AgentResponse`.
pub(crate) const OA_SCHEMA_RESPONSE: &str = "AgentResponse";
/// OpenAPI component schema name `ToolAnnotations`.
pub(crate) const OA_SCHEMA_ANNOTATIONS: &str = "ToolAnnotations";
/// OpenAPI component schema reference to `AgentResponse`.
pub(crate) const OA_REF_RESPONSE: &str = "#/components/schemas/AgentResponse";
/// OpenAPI HTTP 200 status key.
pub(crate) const OA_HTTP_200: &str = "200";
/// OpenAPI HTTP 400 status key.
pub(crate) const OA_HTTP_400: &str = "400";
/// OpenAPI HTTP 200 response description.
pub(crate) const OA_DESC_200: &str = "Tool execution envelope";
/// OpenAPI HTTP 400 response description.
pub(crate) const OA_DESC_400: &str = "Schema validation or execution error envelope";
/// OpenAPI path prefix for tool endpoints.
pub(crate) const OA_TOOL_PATH_PREFIX: &str = "/tools/";
/// OpenAPI component JSON schema for `AgentRequest`.
pub(crate) const OA_AGENT_REQUEST_JSON: &str = r#"{"type":"object","required":["tool"],"properties":{"tool":{"type":"string"},"session_id":{"type":["string","null"]},"args":{"type":"object","additionalProperties":true}}}"#;
/// OpenAPI component JSON schema for `AgentResponse`.
pub(crate) const OA_AGENT_RESPONSE_JSON: &str = r#"{"type":"object","required":["ok","tool","revision","result"],"properties":{"ok":{"type":"boolean"},"tool":{"type":"string"},"session_id":{"type":["string","null"]},"revision":{"type":"integer","minimum":0},"result":{},"error":{"type":["string","null"]}}}"#;
/// OpenAPI component JSON schema for `ToolAnnotations`.
pub(crate) const OA_TOOL_ANNOTATIONS_JSON: &str = r#"{"type":"object","required":["readOnlyHint","destructiveHint","idempotentHint","openWorldHint"],"properties":{"readOnlyHint":{"type":"boolean"},"destructiveHint":{"type":"boolean"},"idempotentHint":{"type":"boolean"},"openWorldHint":{"type":"boolean"}}}"#;
