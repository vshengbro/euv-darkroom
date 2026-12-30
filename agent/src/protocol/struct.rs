use super::*;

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
