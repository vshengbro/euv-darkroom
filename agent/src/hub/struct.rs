use super::*;

/// Tracked state, cancellation token and completion payload for one background AI job.
#[derive(Clone, Data, Debug)]
pub(crate) struct JobRecord {
    /// Unique job identifier such as `"job-1"`.
    pub(crate) id: String,
    /// Root tool identifier executed by this background job.
    pub(crate) tool: String,
    /// Optional human- or agent-supplied job label.
    pub(crate) label: String,
    /// Session identifiers targeted by this job.
    pub(crate) session_ids: Vec<String>,
    /// Current job lifecycle status.
    #[get(type(copy))]
    pub(crate) status: JobStatus,
    /// Completed progress steps.
    #[get(type(copy))]
    pub(crate) progress: usize,
    /// Total expected progress steps.
    #[get(type(copy))]
    pub(crate) total: usize,
    /// Elapsed execution duration in wall-clock milliseconds.
    #[get(type(copy))]
    pub(crate) elapsed_ms: f64,
    /// Final [`AgentResponse`] once the job reaches a terminal state.
    #[get(skip)]
    pub(crate) response: Option<AgentResponse>,
    /// Cooperative atomic cancellation flag observed by worker loops.
    #[get(skip)]
    pub(crate) cancel_flag: Arc<AtomicBool>,
    /// Pending session updates produced by standalone [`AgentEngine`] detached workers.
    #[get(skip)]
    pub(crate) pending_sessions: Option<BTreeMap<String, SessionEntry>>,
    /// Session IDs closed by standalone [`AgentEngine`] detached workers.
    pub(crate) pending_removed: BTreeSet<String>,
    /// Final `next_session_num` counter produced by standalone [`AgentEngine`] detached workers.
    #[get(type(copy))]
    pub(crate) pending_next_session_num: u64,
    /// Whether standalone worker session deltas have already been committed into [`AgentEngine`].
    #[get(type(copy))]
    pub(crate) committed: bool,
}

/// Synchronized state guarded by [`JobManager`]'s internal mutex.
#[derive(Data, Debug)]
pub(crate) struct JobManagerState {
    /// Job records keyed by job ID.
    pub(crate) records: BTreeMap<String, JobRecord>,
    /// FIFO insertion order for bounded terminal history eviction.
    pub(crate) order: VecDeque<String>,
    /// Number of worker threads currently running jobs.
    #[get(type(copy))]
    pub(crate) active_workers: usize,
}

/// Bounded asynchronous background AI job queue with condition-variable await and atomic cancellation.
#[derive(Debug, Getter)]
pub(crate) struct JobManager {
    /// Synchronized job registry and active worker counter.
    #[get(pub(crate))]
    pub(crate) state: Mutex<JobManagerState>,
    /// Condition variable signaled on worker slot release and job state transitions.
    #[get(pub(crate))]
    pub(crate) condvar: Condvar,
    /// Monotonic counter allocating unique `job-N` identifiers.
    #[get(pub(crate))]
    pub(crate) next_job_num: AtomicU64,
    /// Maximum number of concurrent background worker threads allowed to run simultaneously.
    #[get(pub(crate), type(copy))]
    pub(crate) max_workers: usize,
}

/// Shared revision-keyed broadcast scopes and preview caches for [`ConcurrentAgentHub`].
#[derive(Data, Debug)]
pub(crate) struct HubCacheState {
    /// Bounded broadcast scopes cache keyed by `(session_id, revision, dims, time_bits)`.
    pub(crate) scopes_cache: BTreeMap<ScopesCacheKey, ImageScopes>,
    /// Bounded LRU cache of encoded PNG/JPEG previews with zero-copy `Arc<String>` bytes.
    pub(crate) preview_cache: BTreeMap<PreviewCacheKey, CachedPreviewEntry>,
    /// Tracked byte size across all entries currently stored in `preview_cache`.
    #[get(type(copy))]
    pub(crate) preview_cache_bytes: usize,
    /// Bounded LRU cache of rendered broadcast scopes PNG charts.
    pub(crate) scopes_png_cache: BTreeMap<ScopesPngCacheKey, CachedScopesPng>,
    /// Monotonic logical clock incremented on cache touch.
    #[get(type(copy))]
    pub(crate) cache_lru_tick: u64,
}

/// Internal thread-safe state shared by [`ConcurrentAgentHub`] clones.
#[derive(Debug, Getter)]
pub(crate) struct HubInner {
    /// Per-session read-write locked session registry enabling parallel multi-project execution.
    #[get(pub(crate))]
    pub(crate) sessions: RwLock<SessionRegistryMap>,
    /// Currently selected default session ID.
    #[get(pub(crate))]
    pub(crate) active_session: RwLock<Option<String>>,
    /// Atomic monotonic counter for allocating unique session IDs.
    #[get(pub(crate))]
    pub(crate) next_session_num: AtomicU64,
    /// Security sandbox allowlist and resource budget policy.
    #[get(pub(crate))]
    pub(crate) sandbox: RwLock<AgentSandboxConfig>,
    /// Saved multi-step presets shared across concurrent callers.
    #[get(pub(crate))]
    pub(crate) presets: RwLock<BTreeMap<String, AgentPreset>>,
    /// Saved portable macros shared across concurrent callers.
    #[get(pub(crate))]
    pub(crate) macros: RwLock<BTreeMap<String, AgentMacro>>,
    /// Active macro recording buffer when `macro.record_start` is active.
    #[get(pub(crate))]
    pub(crate) active_recording: Mutex<Option<MacroRecording>>,
    /// Bidirectional UI-agnostic Studio bridge handle.
    #[get(pub(crate))]
    pub(crate) ui_bridge: Arc<Mutex<Box<dyn AgentUiBridge>>>,
    /// Active MCP RFC 5424 server log level.
    #[get(pub(crate))]
    pub(crate) mcp_log_level: RwLock<String>,
    /// Cancelled MCP JSON-RPC request IDs awaiting acknowledgement.
    #[get(pub(crate))]
    pub(crate) cancelled_requests: Mutex<BTreeSet<String>>,
    /// Shared preview and scopes caches guarded by a leaf mutex.
    #[get(pub(crate))]
    pub(crate) cache: Mutex<HubCacheState>,
    /// Bounded asynchronous background job manager shared by all hub threads.
    #[get(pub(crate))]
    pub(crate) job_manager: Arc<JobManager>,
}

/// Thread-safe multi-project AI runtime with per-session read-write locks and deadlock-free cross-project execution.
#[derive(Clone, Debug, Getter)]
pub struct ConcurrentAgentHub {
    /// Reference-counted shared hub state.
    #[get(pub(crate))]
    pub(crate) inner: Arc<HubInner>,
}

/// Zero-sized namespace for the concurrent MCP 2025 JSON-RPC 2.0 server backed by [`ConcurrentAgentHub`].
#[derive(Clone, Copy, Debug, Default)]
pub struct SharedMcpServer;

/// Panic-safe RAII guard temporarily moving a [`SessionEntry`] into an ephemeral [`AgentEngine`] with zero pixel copies.
pub(crate) struct SessionRestoreGuard<'a> {
    /// Held exclusive per-session write lock guard.
    pub(crate) guard: RwLockWriteGuard<'a, SessionEntry>,
    /// Ephemeral single-session engine executing the tool call.
    pub(crate) engine: AgentEngine,
    /// Session identifier moved out of `guard`.
    pub(crate) sid: String,
    /// Whether the session entry has already been explicitly restored.
    pub(crate) restored: bool,
}

/// Panic-safe RAII guard temporarily moving multiple [`SessionEntry`] values into an ephemeral [`AgentEngine`].
pub(crate) struct MultiSessionRestoreGuard<'a> {
    /// Held per-session read or write lock guards acquired in ascending lexicographical order.
    pub(crate) guards: Vec<(String, OrderedSessionGuard<'a>)>,
    /// Ephemeral multi-session engine executing the tool call.
    pub(crate) engine: AgentEngine,
    /// Whether all write-locked sessions have already been explicitly finalized.
    pub(crate) restored: bool,
}

/// Aggregated results extracted from one locked multi-session dispatch block before releasing per-session locks.
pub(crate) struct MultiSessionRunOutcome {
    /// Emitted outbound MCP progress notifications.
    pub(crate) notifs: Vec<String>,
    /// Structured tool response envelope.
    pub(crate) resp: AgentResponse,
    /// Newly created auxiliary sessions to insert under hub sandbox budgets.
    pub(crate) aux_sessions: BTreeMap<String, SessionEntry>,
    /// Existing sessions whose revision changed and require cache eviction.
    pub(crate) mutated_sids: Vec<String>,
    /// Locked sessions closed during execution to remove from the hub registry after lock release.
    pub(crate) closed_sids: BTreeSet<String>,
    /// Final monotonic session counter observed on the ephemeral engine.
    pub(crate) next_session_num: u64,
    /// Pre-call preset map snapshot for delta merging when presets changed.
    pub(crate) presets_before: BTreeMap<String, AgentPreset>,
    /// Post-call preset map snapshot when presets changed on success.
    pub(crate) presets_after: Option<BTreeMap<String, AgentPreset>>,
    /// Pre-call macro map snapshot for delta merging when macros changed.
    pub(crate) macros_before: BTreeMap<String, AgentMacro>,
    /// Post-call macro map snapshot when macros changed on success.
    pub(crate) macros_after: Option<BTreeMap<String, AgentMacro>>,
    /// Newly created session ID that became active inside the ephemeral engine.
    pub(crate) activated_aux_sid: Option<String>,
}

/// Shared concurrency flags and counters passed to each parallel hub lane.
#[derive(Getter)]
pub(crate) struct HubParallelCtx {
    /// Whether `fail_fast` is enabled.
    #[get(pub(crate), type(copy))]
    pub(crate) fail_fast: bool,
    /// Whether `atomic_per_session` rollback is enabled.
    #[get(pub(crate), type(copy))]
    pub(crate) atomic_per_session: bool,
    /// Optional cooperative job cancellation token.
    #[get(skip)]
    pub(crate) cancel_flag: Option<Arc<AtomicBool>>,
    /// Shared `fail_fast` abort signal.
    #[get(pub(crate))]
    pub(crate) fail_flag: AtomicBool,
    /// Active concurrent lane counter.
    #[get(pub(crate))]
    pub(crate) active_ctr: AtomicUsize,
    /// Peak observed concurrent lane counter.
    #[get(pub(crate))]
    pub(crate) max_par_ctr: AtomicUsize,
}
