use super::*;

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
}

/// Stateful multi-session AI Agent execution engine usable from MCP, CLI, GUI and WebAssembly.
#[derive(Clone, Data, Debug, Default)]
pub struct AgentEngine {
    /// Open sessions keyed by session ID.
    pub(crate) sessions: BTreeMap<String, SessionEntry>,
    /// Currently selected default session ID.
    #[get(skip)]
    pub(crate) active_session: Option<String>,
    /// Monotonic counter for generated session IDs.
    #[get(type(copy))]
    pub(crate) next_session_num: u64,
}
