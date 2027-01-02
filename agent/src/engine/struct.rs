use super::*;

/// Named branching snapshot stored on an open photo or video session.
#[derive(Clone, Data, Debug)]
pub struct SessionCheckpoint {
    /// Unique checkpoint identifier within its parent session.
    pub(crate) name: String,
    /// Optional human or agent description of this snapshot.
    pub(crate) description: String,
    /// Session revision captured when the checkpoint was created.
    #[get(type(copy))]
    pub(crate) revision: u64,
    /// Cloned photo document or video timeline snapshot.
    pub(crate) payload: SessionPayload,
}

/// Reusable multi-step pipeline preset/macro stored inside [`AgentEngine`].
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct AgentPreset {
    /// Unique preset identifier.
    pub(crate) name: String,
    /// Concise description of the macro workflow.
    pub(crate) description: String,
    /// Functional category label.
    pub(crate) category: String,
    /// Ordered array of `{tool, args}` pipeline step JSON objects.
    pub(crate) steps: Vec<Value>,
}

/// Metadata and state for one open photo or video session inside [`AgentEngine`].
#[derive(Clone, Data, Debug)]
pub struct SessionEntry {
    /// Stable session identifier.
    pub(crate) id: String,
    /// Backing photo document or video timeline.
    pub(crate) payload: SessionPayload,
    /// Monotonic revision counter bumped on every mutation.
    #[get(type(copy))]
    pub(crate) revision: u64,
    /// Saved revision for dirty tracking.
    #[get(type(copy))]
    pub(crate) saved_revision: u64,
    /// Optional source file path associated with this session.
    #[get(skip)]
    pub(crate) source_path: Option<String>,
    /// Named branching checkpoints keyed by checkpoint name.
    pub(crate) checkpoints: BTreeMap<String, SessionCheckpoint>,
}

/// Stateful multi-session AI Agent execution engine usable from MCP, CLI, GUI and WebAssembly.
#[derive(Clone, Data, Debug)]
pub struct AgentEngine {
    /// Open sessions keyed by session ID.
    pub(crate) sessions: BTreeMap<String, SessionEntry>,
    /// Currently selected default session ID.
    #[get(skip)]
    pub(crate) active_session: Option<String>,
    /// Monotonic counter for generated session IDs.
    #[get(type(copy))]
    pub(crate) next_session_num: u64,
    /// Security sandbox allowlist and resource budget policy.
    pub(crate) sandbox: AgentSandboxConfig,
    /// Saved multi-step pipeline presets/macros keyed by preset name.
    pub(crate) presets: BTreeMap<String, AgentPreset>,
    /// Active MCP RFC 5424 server log level.
    pub(crate) mcp_log_level: String,
    /// Cancelled MCP JSON-RPC request IDs awaiting acknowledgement.
    pub(crate) cancelled_requests: BTreeSet<String>,
    /// Optional MCP progress token active during the current tool invocation.
    #[get(skip)]
    pub(crate) active_progress_token: Option<Value>,
    /// Outbound MCP JSON-RPC notifications emitted during the current request.
    pub(crate) pending_notifications: Vec<String>,
    /// Bounded cache of computed broadcast scopes keyed by `(session_id, revision, dims, time_bits)`.
    pub(crate) scopes_cache: BTreeMap<ScopesCacheKey, ImageScopes>,
    /// Active nested dispatch recursion depth guard against cyclic pipelines or presets.
    #[get(type(copy))]
    pub(crate) call_depth: usize,
}
