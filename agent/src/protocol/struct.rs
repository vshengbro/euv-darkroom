use super::*;

/// MCP 2025 behavioral annotations describing side-effect and external-world properties of a tool.
#[derive(Clone, Copy, Data, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ToolAnnotations {
    /// True when the tool does not modify session or external state.
    #[serde(rename = "readOnlyHint")]
    #[get(type(copy))]
    pub(crate) read_only_hint: bool,
    /// True when the tool may destructively alter, delete or overwrite state or files.
    #[serde(rename = "destructiveHint")]
    #[get(type(copy))]
    pub(crate) destructive_hint: bool,
    /// True when repeating the call with identical arguments produces the same resulting state.
    #[serde(rename = "idempotentHint")]
    #[get(type(copy))]
    pub(crate) idempotent_hint: bool,
    /// True when the tool interacts with external entities such as local files or external codecs.
    #[serde(rename = "openWorldHint")]
    #[get(type(copy))]
    pub(crate) open_world_hint: bool,
}

/// Self-describing metadata and JSON Schema for one AI Agent tool.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct ToolDefinition {
    /// Stable dotted tool identifier (e.g. `layer.set_props`, `video.add_mask`).
    pub(crate) name: String,
    /// Functional domain category.
    pub(crate) category: String,
    /// Concise human and LLM description of the tool's behavior.
    pub(crate) description: String,
    /// JSON Schema Draft-07 object describing accepted arguments.
    pub(crate) input_schema: Value,
    /// MCP 2025 behavioral hints for safe tool planning and execution.
    #[get(type(copy))]
    pub(crate) annotations: ToolAnnotations,
}

/// Structured invocation request accepted by [`AgentEngine::call`].
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct AgentRequest {
    /// Tool name from [`ToolCatalog::all`].
    pub(crate) tool: String,
    /// Optional target session ID (defaults to active session when omitted).
    #[serde(default)]
    #[get(skip)]
    pub(crate) session_id: Option<String>,
    /// Tool-specific JSON object arguments.
    #[serde(default)]
    pub(crate) args: Value,
}

/// Deterministic structured response envelope returned by every tool call.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct AgentResponse {
    /// Whether the tool succeeded.
    #[get(type(copy))]
    pub(crate) ok: bool,
    /// Invoked tool name.
    pub(crate) tool: String,
    /// Session ID affected or created by the call.
    #[get(skip)]
    pub(crate) session_id: Option<String>,
    /// Monotonic session revision after execution.
    #[get(type(copy))]
    pub(crate) revision: u64,
    /// Structured JSON result payload on success.
    pub(crate) result: Value,
    /// Error message when `ok` is false.
    #[get(skip)]
    pub(crate) error: Option<String>,
}

/// Stateless MCP JSON-RPC 2.0 protocol adapter over [`AgentEngine`].
pub struct McpServer;
