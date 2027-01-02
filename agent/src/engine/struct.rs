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

/// Parameter template declaration on a portable [`AgentMacro`].
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct MacroParameter {
    /// Template variable identifier referenced via `{{name}}`.
    pub(crate) name: String,
    /// Optional default JSON value applied when omitted from `macro.play` variables.
    #[serde(default)]
    #[get(skip)]
    pub(crate) default: Option<Value>,
    /// Concise description of the parameter's effect.
    #[serde(default)]
    pub(crate) description: String,
}

/// Conditional visual quality guard evaluated during [`AgentMacro`] replay.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct MacroQualityGuard {
    /// Triggers when PSNR (dB) against the baseline or reference snapshot drops below this threshold.
    #[serde(default)]
    #[get(skip)]
    pub(crate) if_psnr_lt: Option<f64>,
    /// Triggers when peak RGB display clipping fraction exceeds this threshold (`0.0..=1.0`).
    #[serde(default)]
    #[get(skip)]
    pub(crate) if_clipped_gt: Option<f64>,
    /// Optional reference session ID used for `if_psnr_lt` comparison.
    #[serde(default)]
    #[get(skip)]
    pub(crate) reference_session_id: Option<String>,
    /// Optional reference checkpoint name used for `if_psnr_lt` comparison.
    #[serde(default)]
    #[get(skip)]
    pub(crate) reference_checkpoint: Option<String>,
    /// Action when triggered (`"run_step"`, `"stop"`, `"abort_rollback"`).
    #[serde(default)]
    #[get(skip)]
    pub(crate) on_trigger: Option<String>,
    /// Predicate combination mode (`"any"` default or `"all"`).
    #[serde(default)]
    #[get(skip)]
    pub(crate) mode: Option<String>,
}

/// One recorded or authored step inside a portable [`AgentMacro`].
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct MacroStep {
    /// Dotted tool identifier to execute.
    pub(crate) tool: String,
    /// JSON arguments object (may contain `{{var}}` placeholders).
    #[serde(default)]
    pub(crate) args: Value,
    /// Optional conditional quality guard controlling execution or rollback for this step.
    #[serde(default)]
    #[get(skip)]
    pub(crate) guard: Option<MacroQualityGuard>,
}

/// Portable versioned action macro with `{{var}}` parameter templates and visual quality guards.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct AgentMacro {
    /// Schema format version (currently `1`).
    #[serde(default = "default_macro_version")]
    #[get(type(copy))]
    pub(crate) version: u32,
    /// Unique macro identifier.
    pub(crate) name: String,
    /// Human-readable description of the workflow.
    #[serde(default)]
    pub(crate) description: String,
    /// Optional template variable declarations with defaults.
    #[serde(default)]
    pub(crate) parameters: Vec<MacroParameter>,
    /// Ordered sequence of recorded or templated action steps.
    pub(crate) steps: Vec<MacroStep>,
    /// Optional post-macro visual quality gate evaluated after all steps finish.
    #[serde(default)]
    #[get(skip)]
    pub(crate) guard: Option<MacroQualityGuard>,
}

/// Active macro recording buffer capturing top-level tool calls on [`AgentEngine`].
#[derive(Clone, Data, Debug, PartialEq)]
pub struct MacroRecording {
    /// Target macro name to save when recording stops.
    pub(crate) name: String,
    /// Description assigned to the recorded macro.
    pub(crate) description: String,
    /// Optional session ID filter restricting which calls are captured.
    #[get(skip)]
    pub(crate) session_id: Option<String>,
    /// Whether stopping may overwrite an existing macro of the same name.
    #[get(type(copy))]
    pub(crate) overwrite: bool,
    /// Captured steps in execution order.
    pub(crate) steps: Vec<MacroStep>,
}

/// Cached encoded PNG/JPEG preview payload stored inside the bounded preview LRU cache.
#[derive(Clone, Data, Debug)]
pub(crate) struct CachedPreviewEntry {
    /// Encoded preview width in pixels.
    #[get(type(copy))]
    pub(crate) width: u32,
    /// Encoded preview height in pixels.
    #[get(type(copy))]
    pub(crate) height: u32,
    /// Source session width in pixels.
    #[get(type(copy))]
    pub(crate) source_width: u32,
    /// Source session height in pixels.
    #[get(type(copy))]
    pub(crate) source_height: u32,
    /// Encoded format name (`"png"` or `"jpeg"`).
    pub(crate) format: String,
    /// MIME media type (`"image/png"` or `"image/jpeg"`).
    pub(crate) mime_type: String,
    /// Raw encoded byte length prior to Base64 encoding.
    #[get(type(copy))]
    pub(crate) encoded_bytes: usize,
    /// Shared zero-copy Base64-encoded preview bytes.
    pub(crate) data_base64: Arc<String>,
    /// Monotonic LRU access tick for eviction ordering.
    #[get(type(copy))]
    pub(crate) last_used_tick: u64,
}

/// Cached broadcast scopes PNG blob stored for MCP `resources/read` repeat reads.
#[derive(Clone, Data, Debug)]
pub(crate) struct CachedScopesPng {
    /// Shared zero-copy Base64-encoded scopes PNG chart.
    pub(crate) data_base64: Arc<String>,
    /// Monotonic LRU access tick for eviction ordering.
    #[get(type(copy))]
    pub(crate) last_used_tick: u64,
}

/// Stateful multi-session AI Agent execution engine usable from MCP, CLI, GUI and WebAssembly.
#[derive(Clone, Data, Debug)]
pub struct AgentEngine {
    /// Open sessions keyed by session ID.
    pub(crate) sessions: BTreeMap<String, SessionEntry>,
    /// Currently selected default session ID.
    #[get(skip)]
    pub(crate) active_session: Option<String>,
    /// Shared atomic monotonic counter for generated session IDs.
    #[get(skip)]
    #[get_mut(skip)]
    #[set(skip)]
    pub(crate) next_session_num: Arc<AtomicU64>,
    /// Security sandbox allowlist and resource budget policy.
    pub(crate) sandbox: AgentSandboxConfig,
    /// Saved multi-step pipeline presets/macros keyed by preset name.
    pub(crate) presets: BTreeMap<String, AgentPreset>,
    /// Saved portable action macros keyed by macro name.
    pub(crate) macros: BTreeMap<String, AgentMacro>,
    /// Active macro recording session when `macro.record_start` is in progress.
    #[get(skip)]
    pub(crate) active_recording: Option<MacroRecording>,
    /// Bidirectional UI-agnostic Studio bridge handle.
    #[set(skip)]
    pub(crate) ui_bridge: Arc<Mutex<Box<dyn AgentUiBridge>>>,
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
    /// Revision-keyed LRU cache of encoded PNG/JPEG previews with zero-copy Base64 storage.
    pub(crate) preview_cache: BTreeMap<PreviewCacheKey, CachedPreviewEntry>,
    /// Tracked byte size across all entries currently stored in `preview_cache`.
    #[get(type(copy))]
    pub(crate) preview_cache_bytes: usize,
    /// Revision-keyed LRU cache of rendered broadcast scopes PNG charts.
    pub(crate) scopes_png_cache: BTreeMap<ScopesPngCacheKey, CachedScopesPng>,
    /// Monotonic logical clock incremented on every cache touch for LRU eviction.
    #[get(type(copy))]
    pub(crate) cache_lru_tick: u64,
    /// Active nested dispatch recursion depth guard against cyclic pipelines or presets.
    #[get(type(copy))]
    pub(crate) call_depth: usize,
    /// Shared bounded async background AI job manager for `jobs.*` tools.
    #[set(skip)]
    pub(crate) job_manager: Arc<JobManager>,
    /// Optional cooperative cancellation flag checked between multi-step operations.
    #[get(skip)]
    pub(crate) cancel_flag: Option<Arc<AtomicBool>>,
}
