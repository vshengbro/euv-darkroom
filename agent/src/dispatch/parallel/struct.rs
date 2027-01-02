use super::*;

/// Parsed execution task inside `parallel.execute` or `parallel.map_sessions`.
#[derive(Clone, Data, Debug)]
pub(crate) struct ParsedParallelTask {
    /// Original zero-based position in the input task array for deterministic response ordering.
    #[get(type(copy))]
    pub(crate) index: usize,
    /// Caller-supplied or generated task identifier.
    pub(crate) id: String,
    /// Tool name to invoke (`agent.plan_recipe` + `pipeline.run` when `recipe` is set).
    pub(crate) tool: String,
    /// Optional target session ID for this task.
    #[get(skip)]
    pub(crate) session_id: Option<String>,
    /// JSON arguments object passed to the tool.
    pub(crate) args: Value,
    /// Optional deterministic recipe name executed via plan + pipeline when set.
    #[get(skip)]
    pub(crate) recipe: Option<String>,
    /// Recipe intensity multiplier (`0.0..=2.0`) when `recipe` is set.
    #[get(type(copy))]
    pub(crate) recipe_intensity: f64,
}

/// Ordered per-task outcome produced by `parallel.execute` or `parallel.map_sessions`.
#[derive(Clone, Data, Debug)]
pub(crate) struct ParallelTaskRow {
    /// Original zero-based task index.
    #[get(type(copy))]
    pub(crate) index: usize,
    /// Task identifier.
    pub(crate) id: String,
    /// Executed tool or recipe name.
    pub(crate) tool: String,
    /// Affected session ID if any.
    #[get(skip)]
    pub(crate) session_id: Option<String>,
    /// Whether the task succeeded.
    #[get(type(copy))]
    pub(crate) ok: bool,
    /// Resulting session revision.
    #[get(type(copy))]
    pub(crate) revision: u64,
    /// Structured JSON result payload.
    pub(crate) result: Value,
    /// Optional error message when `ok` is false.
    #[get(skip)]
    pub(crate) error: Option<String>,
    /// Whether the target session was rolled back due to `atomic_per_session`.
    #[get(type(copy))]
    pub(crate) rolled_back: bool,
    /// Per-task execution wall-clock duration in milliseconds.
    #[get(type(copy))]
    pub(crate) elapsed_ms: f64,
}

/// Lock-free decoded media file waiting to be attached into a workspace session.
#[derive(Data, Debug)]
pub(crate) struct DecodedWorkspaceFile {
    /// Original input file index.
    #[get(type(copy))]
    pub(crate) index: usize,
    /// Original path string supplied by the caller.
    pub(crate) path: String,
    /// Optional explicit session ID requested by the caller.
    #[get(skip)]
    pub(crate) requested_sid: Option<String>,
    /// Decoded photo document or video timeline payload.
    pub(crate) payload: SessionPayload,
    /// Domain label (`"photo"` or `"video"`).
    pub(crate) kind: String,
    /// Estimated pixel memory footprint in bytes.
    #[get(type(copy))]
    pub(crate) estimated_bytes: usize,
    /// Optional RAW decode mode metadata (`"demosaic"` or `"embedded_preview"`).
    #[get(skip)]
    pub(crate) raw_mode: Option<String>,
}

/// Shared read-only context and concurrency counters passed to each parallel engine worker lane.
#[derive(Getter)]
pub(crate) struct EngineLaneCtx {
    /// Cloned sandbox policy.
    #[get(pub(crate))]
    pub(crate) sandbox: AgentSandboxConfig,
    /// Cloned preset map.
    #[get(pub(crate))]
    pub(crate) presets: BTreeMap<String, AgentPreset>,
    /// Cloned macro map.
    #[get(pub(crate))]
    pub(crate) macros: BTreeMap<String, AgentMacro>,
    /// Active MCP RFC 5424 log level.
    #[get(pub(crate))]
    pub(crate) log_level: String,
    /// Shared Studio UI bridge handle.
    #[get(pub(crate))]
    pub(crate) ui_bridge: Arc<Mutex<Box<dyn AgentUiBridge>>>,
    /// Shared monotonic session ID counter preventing auto-ID collisions across parallel lanes.
    #[get(pub(crate))]
    pub(crate) next_session_num: Arc<AtomicU64>,
    /// Optional cooperative job cancellation flag.
    #[get(skip)]
    pub(crate) parent_cancel: Option<Arc<AtomicBool>>,
    /// Shared `fail_fast` abort signal.
    #[get(pub(crate))]
    pub(crate) fail_flag: AtomicBool,
    /// Live active concurrent lane counter.
    #[get(pub(crate))]
    pub(crate) active_ctr: AtomicUsize,
    /// Peak observed concurrent lane counter.
    #[get(pub(crate))]
    pub(crate) max_par_ctr: AtomicUsize,
    /// Whether `fail_fast` is enabled.
    #[get(pub(crate), type(copy))]
    pub(crate) fail_fast: bool,
    /// Whether `atomic_per_session` rollback is enabled.
    #[get(pub(crate), type(copy))]
    pub(crate) atomic_per_session: bool,
}
