use super::*;

/// Security sandbox and resource budget configuration enforced by [`AgentEngine`].
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct AgentSandboxConfig {
    /// Optional allowlist of canonical root directories permitted for local file I/O.
    #[get(skip)]
    pub(crate) allowed_roots: Option<Vec<PathBuf>>,
    /// Maximum number of simultaneously open photo and video sessions.
    #[get(type(copy))]
    pub(crate) max_sessions: usize,
    /// Maximum estimated pixel-buffer memory budget across sessions and checkpoints in bytes.
    #[get(type(copy))]
    pub(crate) max_memory_bytes: usize,
}
