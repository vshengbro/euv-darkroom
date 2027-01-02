use super::*;

/// Inherent status helpers on [`JobStatus`].
impl JobStatus {
    /// Returns the canonical lowercase wire status string for this job state.
    ///
    /// # Returns
    /// `&'static str` - `"queued"`, `"running"`, `"completed"`, `"failed"`, or `"cancelled"`.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Queued => STATUS_QUEUED,
            Self::Running => STATUS_RUNNING,
            Self::Completed => STATUS_COMPLETED,
            Self::Failed => STATUS_FAILED,
            Self::Cancelled => STATUS_CANCELLED,
        }
    }

    /// Reports whether this job status is terminal (no further state transitions will occur).
    ///
    /// # Returns
    /// `bool` - `true` for `Completed`, `Failed`, or `Cancelled`.
    pub fn is_terminal(&self) -> bool {
        *self == Self::Completed || *self == Self::Failed || *self == Self::Cancelled
    }
}

/// Inherent JSON formatting and optional-field accessors on [`JobRecord`].
impl JobRecord {
    /// Borrows the completed [`AgentResponse`] if the job has reached a terminal state.
    ///
    /// # Returns
    /// `Option<&AgentResponse>` - Final response when available.
    pub(crate) fn response(&self) -> Option<&AgentResponse> {
        let Self { response, .. } = self;
        response.as_ref()
    }

    /// Clones the atomic cooperative cancellation token for this job.
    ///
    /// # Returns
    /// `Arc<AtomicBool>` - Shared cancellation flag.
    pub(crate) fn cancel_flag_arc(&self) -> Arc<AtomicBool> {
        let Self { cancel_flag, .. } = self;
        Arc::clone(cancel_flag)
    }

    /// Serializes this job record into a full `jobs.status` JSON object.
    ///
    /// # Arguments
    /// - `bool` - Whether to include the structured `result` payload.
    ///
    /// # Returns
    /// `Value` - Structured status JSON object.
    pub(crate) fn to_status_json(&self, include_result: bool) -> Value {
        let cancelled: bool = self.cancel_flag_arc().load(Ordering::SeqCst);
        let sids: Vec<Value> = self
            .get_session_ids()
            .iter()
            .map(|s: &String| Value::String(s.clone()))
            .collect();
        let mut obj: Map<String, Value> = Map::new();
        obj.insert(HK_JOB_ID.to_string(), Value::String(self.get_id().clone()));
        obj.insert(
            HK_STATUS.to_string(),
            Value::String(self.get_status().as_str().to_string()),
        );
        obj.insert(HK_TOOL.to_string(), Value::String(self.get_tool().clone()));
        obj.insert(
            HK_LABEL.to_string(),
            Value::String(self.get_label().clone()),
        );
        obj.insert(HK_SESSION_IDS.to_string(), Value::Array(sids));
        obj.insert(HK_PROGRESS.to_string(), Value::from(self.get_progress()));
        obj.insert(HK_TOTAL.to_string(), Value::from(self.get_total()));
        obj.insert(HK_CANCELLED.to_string(), Value::Bool(cancelled));
        obj.insert(
            HK_ELAPSED_MS.to_string(),
            Value::from(self.get_elapsed_ms()),
        );
        match self.response() {
            Some(resp) => {
                obj.insert(HK_OK.to_string(), Value::Bool(resp.get_ok()));
                obj.insert(HK_REVISION.to_string(), Value::from(resp.get_revision()));
                if include_result {
                    obj.insert(HK_RESULT.to_string(), resp.get_result().clone());
                }
                obj.insert(
                    HK_ERROR.to_string(),
                    resp.error()
                        .map_or(Value::Null, |e: &str| Value::String(e.to_string())),
                );
            }
            None => {
                obj.insert(HK_OK.to_string(), Value::Null);
                obj.insert(HK_REVISION.to_string(), Value::from(0));
                if include_result {
                    obj.insert(HK_RESULT.to_string(), Value::Null);
                }
                obj.insert(HK_ERROR.to_string(), Value::Null);
            }
        }
        Value::Object(obj)
    }

    /// Serializes this job record into a compact `jobs.list` summary row.
    ///
    /// # Returns
    /// `Value` - Summary row JSON object.
    pub(crate) fn to_list_row(&self) -> Value {
        self.to_status_json(false)
    }
}

/// Default empty state for [`JobManagerState`].
impl Default for JobManagerState {
    /// Constructs an empty job queue with zero active workers.
    ///
    /// # Returns
    /// `Self` - Empty job manager state.
    fn default() -> Self {
        Self {
            records: BTreeMap::new(),
            order: VecDeque::new(),
            active_workers: 0,
        }
    }
}

/// Default [`JobManager`] with bounded concurrency equal to `MAX_CONCURRENT_JOBS`.
impl Default for JobManager {
    /// Constructs a fresh bounded background job manager.
    ///
    /// # Returns
    /// `Self` - Ready job manager.
    fn default() -> Self {
        Self {
            state: Mutex::new(JobManagerState::default()),
            condvar: Condvar::new(),
            next_job_num: AtomicU64::new(0),
            max_workers: MAX_CONCURRENT_JOBS,
        }
    }
}

/// Inherent implementation of [`JobManager`].
impl JobManager {
    /// Creates a new bounded background AI job manager.
    ///
    /// # Returns
    /// `Self` - Fresh [`JobManager`] instance.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Submits a background workload to the bounded OS thread pool (or executes synchronously on `wasm32`).
    ///
    /// # Arguments
    /// - `&Arc<JobManager>` - Shared job manager handle.
    /// - `String` - Root tool identifier.
    /// - `String` - Human/agent label.
    /// - `Vec<String>` - Referenced session identifiers.
    /// - `F` - Execution closure receiving the cooperative cancellation flag and returning [`JobWorkOutput`].
    ///
    /// # Returns
    /// `Result<(String, Arc<AtomicBool>, bool), String>` - `(job_id, cancel_flag, async_mode)`.
    pub(crate) fn submit_job<F>(
        mgr: &Arc<JobManager>,
        tool: String,
        label: String,
        session_ids: Vec<String>,
        work: F,
    ) -> Result<(String, Arc<AtomicBool>, bool), String>
    where
        F: FnOnce(Arc<AtomicBool>) -> JobWorkOutput + Send + 'static,
    {
        let num: u64 = mgr.get_next_job_num().fetch_add(1, Ordering::SeqCst) + 1;
        let job_id: String = format!("{PREFIX_JOB_ID}{num}");
        let cancel_flag: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
        let record: JobRecord = JobRecord {
            id: job_id.clone(),
            tool,
            label,
            session_ids,
            status: JobStatus::Queued,
            progress: 0,
            total: 1,
            elapsed_ms: 0.0,
            response: None,
            cancel_flag: Arc::clone(&cancel_flag),
            pending_sessions: None,
            pending_removed: BTreeSet::new(),
            pending_next_session_num: 0,
            committed: false,
        };
        {
            let mut guard: MutexGuard<'_, JobManagerState> = mutex_lock_unpoisoned(mgr.get_state());
            while guard.get_order().len() >= MAX_JOB_HISTORY {
                let oldest_terminal: Option<usize> =
                    guard.get_order().iter().position(|id: &String| {
                        guard
                            .get_records()
                            .get(id)
                            .is_some_and(|r: &JobRecord| r.get_status().is_terminal())
                    });
                let Some(pos) = oldest_terminal else {
                    break;
                };
                if let Some(evict_id) = guard.get_mut_order().remove(pos) {
                    let _: Option<JobRecord> = guard.get_mut_records().remove(&evict_id);
                }
            }
            guard.get_mut_records().insert(job_id.clone(), record);
            guard.get_mut_order().push_back(job_id.clone());
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mgr_c: Arc<JobManager> = Arc::clone(mgr);
            let jid_c: String = job_id.clone();
            let flag_c: Arc<AtomicBool> = Arc::clone(&cancel_flag);
            let spawn_res: Result<thread::JoinHandle<()>, Error> =
                thread::Builder::new().name(job_id.clone()).spawn(move || {
                    let start: BenchTimer = bench_start();
                    let should_run: bool = {
                        let mut guard: MutexGuard<'_, JobManagerState> =
                            mutex_lock_unpoisoned(mgr_c.get_state());
                        while guard.get_active_workers() >= mgr_c.get_max_workers()
                            && !flag_c.load(Ordering::SeqCst)
                        {
                            guard = match mgr_c.get_condvar().wait(guard) {
                                Ok(g) => g,
                                Err(p) => p.into_inner(),
                            };
                        }
                        if flag_c.load(Ordering::SeqCst) {
                            if let Some(rec) = guard.get_mut_records().get_mut(&jid_c) {
                                rec.set_status(JobStatus::Cancelled);
                                rec.set_elapsed_ms(bench_elapsed_ms(start));
                            }
                            mgr_c.get_condvar().notify_all();
                            false
                        } else {
                            let next_w: usize = guard.get_active_workers().saturating_add(1);
                            guard.set_active_workers(next_w);
                            if let Some(rec) = guard.get_mut_records().get_mut(&jid_c) {
                                rec.set_status(JobStatus::Running);
                            }
                            mgr_c.get_condvar().notify_all();
                            true
                        }
                    };
                    if !should_run {
                        return;
                    }
                    let (resp, pending_s, pending_r, next_num): JobWorkOutput =
                        work(Arc::clone(&flag_c));
                    let elapsed: f64 = bench_elapsed_ms(start);
                    let was_cancelled: bool = flag_c.load(Ordering::SeqCst) && !resp.get_ok();
                    let final_status: JobStatus = if was_cancelled {
                        JobStatus::Cancelled
                    } else if resp.get_ok() {
                        JobStatus::Completed
                    } else {
                        JobStatus::Failed
                    };
                    let mut guard: MutexGuard<'_, JobManagerState> =
                        mutex_lock_unpoisoned(mgr_c.get_state());
                    let dec_w: usize = guard.get_active_workers().saturating_sub(1);
                    guard.set_active_workers(dec_w);
                    if let Some(rec) = guard.get_mut_records().get_mut(&jid_c) {
                        rec.set_status(final_status);
                        rec.set_progress(rec.get_total());
                        rec.set_elapsed_ms(elapsed);
                        rec.set_response(Some(resp));
                        if final_status == JobStatus::Completed {
                            rec.set_pending_sessions(pending_s);
                            rec.set_pending_removed(pending_r);
                            rec.set_pending_next_session_num(next_num);
                        }
                    }
                    mgr_c.get_condvar().notify_all();
                });
            if spawn_res.is_err() {
                let mut guard: MutexGuard<'_, JobManagerState> =
                    mutex_lock_unpoisoned(mgr.get_state());
                let _: Option<JobRecord> = guard.get_mut_records().remove(&job_id);
                return Err(ERR_JOB_SUBMIT_FAILED.to_string());
            }
            Ok((job_id, cancel_flag, true))
        }
        #[cfg(target_arch = "wasm32")]
        {
            let start: BenchTimer = bench_start();
            let (resp, pending_s, pending_r, next_num): JobWorkOutput =
                work(Arc::clone(&cancel_flag));
            let elapsed: f64 = bench_elapsed_ms(start);
            let final_status: JobStatus = if resp.get_ok() {
                JobStatus::Completed
            } else {
                JobStatus::Failed
            };
            let mut guard: MutexGuard<'_, JobManagerState> = mutex_lock_unpoisoned(mgr.get_state());
            if let Some(rec) = guard.get_mut_records().get_mut(&job_id) {
                rec.set_status(final_status);
                rec.set_progress(rec.get_total());
                rec.set_elapsed_ms(elapsed);
                rec.set_response(Some(resp));
                if final_status == JobStatus::Completed {
                    rec.set_pending_sessions(pending_s);
                    rec.set_pending_removed(pending_r);
                    rec.set_pending_next_session_num(next_num);
                }
            }
            mgr.get_condvar().notify_all();
            Ok((job_id, cancel_flag, false))
        }
    }

    /// Formats the immediate response payload returned by `jobs.submit`.
    ///
    /// # Arguments
    /// - `&str` - Newly submitted job ID.
    /// - `bool` - Whether the job runs asynchronously on a background OS thread.
    ///
    /// # Returns
    /// `Result<Value, String>` - Job submission descriptor JSON object.
    pub(crate) fn format_submit_response(
        &self,
        job_id: &str,
        async_mode: bool,
    ) -> Result<Value, String> {
        let guard: MutexGuard<'_, JobManagerState> = mutex_lock_unpoisoned(self.get_state());
        let rec: &JobRecord = guard
            .get_records()
            .get(job_id)
            .ok_or_else(|| format!("{ERR_JOB_NOT_FOUND}: {job_id}"))?;
        let sids: Vec<Value> = rec
            .get_session_ids()
            .iter()
            .map(|s: &String| Value::String(s.clone()))
            .collect();
        let mut out: Map<String, Value> = Map::new();
        out.insert(HK_JOB_ID.to_string(), Value::String(rec.get_id().clone()));
        out.insert(
            HK_STATUS.to_string(),
            Value::String(rec.get_status().as_str().to_string()),
        );
        out.insert(HK_TOOL.to_string(), Value::String(rec.get_tool().clone()));
        out.insert(HK_LABEL.to_string(), Value::String(rec.get_label().clone()));
        out.insert(HK_SESSION_IDS.to_string(), Value::Array(sids));
        out.insert(HK_ASYNC_MODE.to_string(), Value::Bool(async_mode));
        Ok(Value::Object(out))
    }

    /// Reads the current JSON status summary of a tracked background job.
    ///
    /// # Arguments
    /// - `&str` - Job identifier.
    /// - `bool` - Whether to include the structured `result` field.
    ///
    /// # Returns
    /// `Result<Value, String>` - Job status JSON object or not-found error.
    pub(crate) fn status_json(&self, job_id: &str, include_result: bool) -> Result<Value, String> {
        let guard: MutexGuard<'_, JobManagerState> = mutex_lock_unpoisoned(self.get_state());
        let rec: &JobRecord = guard
            .get_records()
            .get(job_id)
            .ok_or_else(|| format!("{ERR_JOB_NOT_FOUND}: {job_id}"))?;
        Ok(rec.to_status_json(include_result))
    }

    /// Waits on the job manager's condition variable until `job_id` reaches a terminal state or `timeout_ms` elapses.
    ///
    /// # Arguments
    /// - `&str` - Job identifier.
    /// - `u64` - Maximum wait time in milliseconds.
    ///
    /// # Returns
    /// `Result<Value, String>` - Final or timed-out status JSON object.
    pub(crate) fn await_job(&self, job_id: &str, timeout_ms: u64) -> Result<Value, String> {
        #[cfg(not(target_arch = "wasm32"))]
        let mut guard: MutexGuard<'_, JobManagerState> = mutex_lock_unpoisoned(self.get_state());
        #[cfg(target_arch = "wasm32")]
        let guard: MutexGuard<'_, JobManagerState> = mutex_lock_unpoisoned(self.get_state());
        if !guard.get_records().contains_key(job_id) {
            return Err(format!("{ERR_JOB_NOT_FOUND}: {job_id}"));
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let deadline: Instant = Instant::now() + Duration::from_millis(timeout_ms);
            loop {
                let done: bool = guard
                    .get_records()
                    .get(job_id)
                    .is_some_and(|r: &JobRecord| r.get_status().is_terminal());
                if done {
                    break;
                }
                let now: Instant = Instant::now();
                if now >= deadline {
                    break;
                }
                let rem: Duration = deadline.saturating_duration_since(now);
                let (next_guard, wait_res): (MutexGuard<'_, JobManagerState>, WaitTimeoutResult) =
                    match self.get_condvar().wait_timeout(guard, rem) {
                        Ok(pair) => pair,
                        Err(poisoned) => poisoned.into_inner(),
                    };
                guard = next_guard;
                if wait_res.timed_out() {
                    break;
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _: u64 = timeout_ms;
        let rec: &JobRecord = guard
            .get_records()
            .get(job_id)
            .ok_or_else(|| format!("{ERR_JOB_NOT_FOUND}: {job_id}"))?;
        let is_done: bool = rec.get_status().is_terminal();
        let mut val: Value = rec.to_status_json(true);
        if let Some(obj) = val.as_object_mut() {
            obj.insert(HK_TIMED_OUT.to_string(), Value::Bool(!is_done));
            obj.insert(HK_COMPLETED.to_string(), Value::Bool(is_done));
        }
        Ok(val)
    }

    /// Requests cooperative atomic cancellation of a tracked job and wakes any waiting callers.
    ///
    /// # Arguments
    /// - `&str` - Job identifier.
    ///
    /// # Returns
    /// `Result<Value, String>` - Cancellation acknowledgement JSON object.
    pub(crate) fn cancel_job(&self, job_id: &str) -> Result<Value, String> {
        let mut guard: MutexGuard<'_, JobManagerState> = mutex_lock_unpoisoned(self.get_state());
        let rec: &mut JobRecord = guard
            .get_mut_records()
            .get_mut(job_id)
            .ok_or_else(|| format!("{ERR_JOB_NOT_FOUND}: {job_id}"))?;
        let already_terminal: bool = rec.get_status().is_terminal();
        let cancel_requested: bool = !already_terminal;
        if cancel_requested {
            rec.cancel_flag_arc().store(true, Ordering::SeqCst);
            if rec.get_status() == JobStatus::Queued {
                rec.set_status(JobStatus::Cancelled);
            }
            self.get_condvar().notify_all();
        }
        let status_str: &str = rec.get_status().as_str();
        let mut out: Map<String, Value> = Map::new();
        out.insert(HK_JOB_ID.to_string(), Value::String(job_id.to_string()));
        out.insert(HK_STATUS.to_string(), Value::String(status_str.to_string()));
        out.insert(
            HK_CANCEL_REQUESTED.to_string(),
            Value::Bool(cancel_requested),
        );
        out.insert(
            HK_ALREADY_TERMINAL.to_string(),
            Value::Bool(already_terminal),
        );
        Ok(Value::Object(out))
    }

    /// Lists tracked jobs filtered by status (`all`, `active`, `queued`, `running`, `completed`, `failed`, `cancelled`).
    ///
    /// # Arguments
    /// - `&str` - Status filter string.
    /// - `usize` - Maximum number of rows returned.
    ///
    /// # Returns
    /// `Value` - Filtered job list and active counter.
    pub(crate) fn list_jobs(&self, status_filter: &str, limit: usize) -> Value {
        let guard: MutexGuard<'_, JobManagerState> = mutex_lock_unpoisoned(self.get_state());
        let mut active_count: usize = 0;
        let mut rows: Vec<Value> = Vec::new();
        for id in guard.get_order().iter().rev() {
            let Some(rec) = guard.get_records().get(id) else {
                continue;
            };
            if !rec.get_status().is_terminal() {
                active_count += 1;
            }
            let keep: bool = match status_filter {
                STATUS_ALL => true,
                STATUS_ACTIVE => !rec.get_status().is_terminal(),
                other => rec.get_status().as_str() == other,
            };
            if keep && rows.len() < limit {
                rows.push(rec.to_list_row());
            }
        }
        let mut out: Map<String, Value> = Map::new();
        out.insert(HK_COUNT.to_string(), Value::from(rows.len()));
        out.insert(HK_ACTIVE_COUNT.to_string(), Value::from(active_count));
        out.insert(
            HK_ACTIVE_WORKERS.to_string(),
            Value::from(guard.get_active_workers()),
        );
        out.insert(
            HK_MAX_WORKERS.to_string(),
            Value::from(self.get_max_workers()),
        );
        out.insert(HK_JOBS.to_string(), Value::Array(rows));
        Value::Object(out)
    }

    /// Atomically extracts uncommitted standalone [`AgentEngine`] session deltas for a finished job at most once.
    ///
    /// # Arguments
    /// - `&str` - Completed job identifier.
    ///
    /// # Returns
    /// `Option<EngineJobDelta>` - `(changed_sessions, removed_sessions, final_next_session_num)` when ready.
    pub(crate) fn take_pending_engine_delta(&self, job_id: &str) -> Option<EngineJobDelta> {
        let mut guard: MutexGuard<'_, JobManagerState> = mutex_lock_unpoisoned(self.get_state());
        let rec: &mut JobRecord = guard.get_mut_records().get_mut(job_id)?;
        if !rec.get_status().is_terminal() || rec.get_committed() {
            return None;
        }
        rec.set_committed(true);
        let next_num: u64 = rec.get_pending_next_session_num();
        let changed: BTreeMap<String, SessionEntry> = rec.get_mut_pending_sessions().take()?;
        let removed: BTreeSet<String> = take(rec.get_mut_pending_removed());
        Some((changed, removed, next_num))
    }

    /// Counts currently queued or running background jobs across the entire workspace.
    ///
    /// # Returns
    /// `usize` - Number of non-terminal jobs.
    pub(crate) fn active_job_count(&self) -> usize {
        let guard: MutexGuard<'_, JobManagerState> = mutex_lock_unpoisoned(self.get_state());
        guard
            .get_records()
            .values()
            .filter(|r: &&JobRecord| !r.get_status().is_terminal())
            .count()
    }

    /// Counts currently queued or running background jobs referencing one session ID.
    ///
    /// # Arguments
    /// - `&str` - Session identifier.
    ///
    /// # Returns
    /// `usize` - Active job count referencing `sid`.
    pub(crate) fn active_job_count_for_session(&self, sid: &str) -> usize {
        let guard: MutexGuard<'_, JobManagerState> = mutex_lock_unpoisoned(self.get_state());
        guard
            .get_records()
            .values()
            .filter(|r: &&JobRecord| {
                !r.get_status().is_terminal()
                    && r.get_session_ids().iter().any(|s: &String| s == sid)
            })
            .count()
    }

    /// Lists all tracked job IDs for MCP `completion/complete` suggestions.
    ///
    /// # Returns
    /// `Vec<String>` - Tracked job identifiers.
    pub(crate) fn all_job_ids(&self) -> Vec<String> {
        let guard: MutexGuard<'_, JobManagerState> = mutex_lock_unpoisoned(self.get_state());
        guard.get_records().keys().cloned().collect()
    }
}

/// Panic-safe restoration of the moved-out [`SessionEntry`] back into its per-session write guard.
impl Drop for SessionRestoreGuard<'_> {
    /// Restores the moved [`SessionEntry`] into the held write guard if not already explicitly restored.
    fn drop(&mut self) {
        let Self {
            guard,
            engine,
            sid,
            restored,
        } = self;
        if !*restored && let Some(entry) = engine.get_mut_sessions().remove(sid.as_str()) {
            **guard = Some(entry);
            *restored = true;
        }
    }
}

/// Panic-safe restoration of moved-out [`SessionEntry`] values back into their per-session write guards.
impl Drop for MultiSessionRestoreGuard<'_> {
    /// Restores every unreturned [`SessionEntry`] into its held write guard if not already finalized.
    fn drop(&mut self) {
        let Self {
            guards,
            engine,
            restored,
        } = self;
        if !*restored {
            for (gsid, guard) in guards.iter_mut() {
                if let OrderedSessionGuard::Write(wg) = guard
                    && let Some(entry) = engine.get_mut_sessions().remove(gsid.as_str())
                {
                    **wg = Some(entry);
                }
            }
            *restored = true;
        }
    }
}

/// Default empty shared cache state for [`HubCacheState`].
impl Default for HubCacheState {
    /// Constructs empty preview and scopes caches.
    ///
    /// # Returns
    /// `Self` - Empty cache state.
    fn default() -> Self {
        Self {
            scopes_cache: BTreeMap::new(),
            preview_cache: BTreeMap::new(),
            preview_cache_bytes: 0,
            scopes_png_cache: BTreeMap::new(),
            cache_lru_tick: 0,
        }
    }
}

/// Inherent cache management methods on [`HubCacheState`].
impl HubCacheState {
    /// Evicts all cached scopes, previews and scopes PNG entries belonging to one session ID.
    ///
    /// # Arguments
    /// - `&str` - Session identifier to evict.
    pub(crate) fn evict_session(&mut self, sid: &str) {
        self.get_mut_scopes_cache()
            .retain(|k: &ScopesCacheKey, _: &mut ImageScopes| k.0 != sid);
        let mut freed: usize = 0;
        self.get_mut_preview_cache()
            .retain(|k: &PreviewCacheKey, v: &mut CachedPreviewEntry| {
                let keep: bool = k.0 != sid;
                if !keep {
                    freed = freed.saturating_add(v.get_data_base64().len());
                }
                keep
            });
        let rem: usize = self.get_preview_cache_bytes().saturating_sub(freed);
        self.set_preview_cache_bytes(rem);
        self.get_mut_scopes_png_cache()
            .retain(|k: &ScopesPngCacheKey, _: &mut CachedScopesPng| k.0 != sid);
    }

    /// Hydrates an ephemeral [`AgentEngine`] with shared zero-copy preview and scopes caches.
    ///
    /// # Arguments
    /// - `&mut AgentEngine` - Ephemeral engine receiving cache snapshots.
    pub(crate) fn hydrate_engine(&self, eng: &mut AgentEngine) {
        eng.set_scopes_cache(self.get_scopes_cache().clone());
        eng.set_preview_cache(self.get_preview_cache().clone());
        eng.set_preview_cache_bytes(self.get_preview_cache_bytes());
        eng.set_scopes_png_cache(self.get_scopes_png_cache().clone());
        eng.set_cache_lru_tick(self.get_cache_lru_tick());
    }

    /// Merges newly populated preview and scopes cache entries from an ephemeral [`AgentEngine`] back into hub storage.
    ///
    /// # Arguments
    /// - `&AgentEngine` - Ephemeral engine whose newly rendered caches should be retained.
    pub(crate) fn absorb_from_engine(&mut self, eng: &AgentEngine) {
        if eng.get_cache_lru_tick() > self.get_cache_lru_tick() {
            self.set_cache_lru_tick(eng.get_cache_lru_tick());
        }
        for (k, v) in eng.get_scopes_cache() {
            if self.get_scopes_cache().len() >= MAX_SCOPES_CACHE_ENTRIES
                && !self.get_scopes_cache().contains_key(k)
            {
                self.get_mut_scopes_cache().clear();
            }
            self.get_mut_scopes_cache().insert(k.clone(), v.clone());
        }
        for (k, v) in eng.get_preview_cache() {
            if !self.get_preview_cache().contains_key(k) {
                let add_bytes: usize = v.get_data_base64().len();
                while !self.get_preview_cache().is_empty()
                    && (self.get_preview_cache().len() >= MAX_PREVIEW_CACHE_ENTRIES
                        || self.get_preview_cache_bytes().saturating_add(add_bytes)
                            > MAX_PREVIEW_CACHE_BYTES)
                {
                    let oldest: Option<PreviewCacheKey> = self
                        .get_preview_cache()
                        .iter()
                        .min_by_key(|(_, e): &(&PreviewCacheKey, &CachedPreviewEntry)| {
                            e.get_last_used_tick()
                        })
                        .map(|(ek, _): (&PreviewCacheKey, &CachedPreviewEntry)| ek.clone());
                    let Some(evict_k) = oldest else {
                        break;
                    };
                    if let Some(removed) = self.get_mut_preview_cache().remove(&evict_k) {
                        let sub: usize = self
                            .get_preview_cache_bytes()
                            .saturating_sub(removed.get_data_base64().len());
                        self.set_preview_cache_bytes(sub);
                    }
                }
                let next_b: usize = self.get_preview_cache_bytes().saturating_add(add_bytes);
                self.set_preview_cache_bytes(next_b);
                self.get_mut_preview_cache().insert(k.clone(), v.clone());
            }
        }
        for (k, v) in eng.get_scopes_png_cache() {
            if !self.get_scopes_png_cache().contains_key(k) {
                if self.get_scopes_png_cache().len() >= MAX_SCOPES_PNG_CACHE_ENTRIES {
                    let oldest: Option<ScopesPngCacheKey> = self
                        .get_scopes_png_cache()
                        .iter()
                        .min_by_key(|(_, e): &(&ScopesPngCacheKey, &CachedScopesPng)| {
                            e.get_last_used_tick()
                        })
                        .map(|(ek, _): (&ScopesPngCacheKey, &CachedScopesPng)| ek.clone());
                    if let Some(evict_k) = oldest {
                        self.get_mut_scopes_png_cache().remove(&evict_k);
                    }
                }
                self.get_mut_scopes_png_cache().insert(k.clone(), v.clone());
            }
        }
    }
}

/// Default empty [`ConcurrentAgentHub`] with unrestricted sandbox and `info` log level.
impl Default for ConcurrentAgentHub {
    /// Builds an empty [`ConcurrentAgentHub`] ready for concurrent multi-project execution.
    ///
    /// # Returns
    /// `Self` - Fresh concurrent hub.
    fn default() -> Self {
        Self {
            inner: Arc::new(HubInner {
                sessions: RwLock::new(BTreeMap::new()),
                active_session: RwLock::new(None),
                next_session_num: Arc::new(AtomicU64::new(0)),
                sandbox: RwLock::new(AgentSandboxConfig::default()),
                presets: RwLock::new(BTreeMap::new()),
                macros: RwLock::new(BTreeMap::new()),
                active_recording: Mutex::new(None),
                ui_bridge: Arc::new(Mutex::new(Box::new(InMemoryUiBridge::new()))),
                mcp_log_level: RwLock::new(DEFAULT_LOG_LEVEL.to_string()),
                cancelled_requests: Mutex::new(BTreeSet::new()),
                cache: Mutex::new(HubCacheState::default()),
                job_manager: Arc::new(JobManager::new()),
            }),
        }
    }
}

/// Inherent implementation of [`ConcurrentAgentHub`].
impl ConcurrentAgentHub {
    /// Creates an empty thread-safe [`ConcurrentAgentHub`] with default sandbox limits.
    ///
    /// # Returns
    /// `Self` - Empty concurrent multi-project hub.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an empty [`ConcurrentAgentHub`] configured with an explicit security sandbox.
    ///
    /// # Arguments
    /// - `AgentSandboxConfig` - Filesystem allowlist and session/memory budgets.
    ///
    /// # Returns
    /// `Self` - Sandboxed concurrent hub.
    pub fn with_sandbox(sandbox: AgentSandboxConfig) -> Self {
        let hub: Self = Self::default();
        hub.set_sandbox_config(sandbox);
        hub
    }

    /// Promotes an existing standalone [`AgentEngine`] into a thread-safe [`ConcurrentAgentHub`].
    ///
    /// # Arguments
    /// - `AgentEngine` - Existing single-threaded engine state.
    ///
    /// # Returns
    /// `Self` - Concurrent hub seeded with all open sessions, presets, macros, and sandbox config.
    pub fn from_engine(engine: AgentEngine) -> Self {
        let hub: Self = Self::with_sandbox(engine.get_sandbox().clone());
        let mut reg: RwLockWriteGuard<'_, SessionRegistryMap> =
            write_lock_unpoisoned(hub.get_inner().get_sessions());
        for (sid, entry) in engine.get_sessions() {
            reg.insert(sid.clone(), Arc::new(RwLock::new(Some(entry.clone()))));
        }
        drop(reg);
        hub.set_active_session(engine.active_session().map(str::to_string));
        hub.get_inner()
            .get_next_session_num()
            .store(engine.get_next_session_num(), Ordering::SeqCst);
        *write_lock_unpoisoned(hub.get_inner().get_presets()) = engine.get_presets().clone();
        *write_lock_unpoisoned(hub.get_inner().get_macros()) = engine.get_macros().clone();
        hub.set_mcp_log_level(engine.mcp_log_level().to_string());
        hub
    }

    /// Replaces the hub's active security sandbox and resource budget policy.
    ///
    /// # Arguments
    /// - `AgentSandboxConfig` - New sandbox configuration.
    pub fn set_sandbox_config(&self, sandbox: AgentSandboxConfig) {
        *write_lock_unpoisoned(self.get_inner().get_sandbox()) = sandbox;
    }

    /// Clones the hub's active security sandbox configuration.
    ///
    /// # Returns
    /// `AgentSandboxConfig` - Active sandbox configuration.
    pub fn sandbox_config(&self) -> AgentSandboxConfig {
        read_lock_unpoisoned(self.get_inner().get_sandbox()).clone()
    }

    /// Returns the currently configured MCP RFC 5424 log level.
    ///
    /// # Returns
    /// `String` - Active log level name.
    pub fn mcp_log_level(&self) -> String {
        read_lock_unpoisoned(self.get_inner().get_mcp_log_level()).clone()
    }

    /// Updates the active MCP RFC 5424 log level.
    ///
    /// # Arguments
    /// - `String` - Validated RFC 5424 log level string.
    pub fn set_mcp_log_level(&self, level: String) {
        *write_lock_unpoisoned(self.get_inner().get_mcp_log_level()) = level;
    }

    /// Returns sorted IDs of all open photo and video sessions.
    ///
    /// # Returns
    /// `Vec<String>` - Sorted open session identifiers.
    pub fn session_ids(&self) -> Vec<String> {
        let handles: Vec<(String, SessionArc)> = self.snapshot_session_handles();
        let mut ids: Vec<String> = Vec::with_capacity(handles.len());
        for (sid, arc) in handles {
            if read_lock_unpoisoned(&arc).is_some() {
                ids.push(sid);
            }
        }
        ids
    }

    /// Returns the currently selected default session ID.
    ///
    /// # Returns
    /// `Option<String>` - Active session identifier if any.
    pub fn active_session(&self) -> Option<String> {
        read_lock_unpoisoned(self.get_inner().get_active_session()).clone()
    }

    /// Updates the default active session ID.
    ///
    /// # Arguments
    /// - `Option<String>` - New active session ID or `None`.
    pub fn set_active_session(&self, sid: Option<String>) {
        *write_lock_unpoisoned(self.get_inner().get_active_session()) = sid;
    }

    /// Atomically allocates a unique session ID with the given prefix.
    ///
    /// # Arguments
    /// - `&str` - Prefix such as `"photo-"` or `"video-"`.
    ///
    /// # Returns
    /// `String` - Unique session identifier.
    pub fn allocate_session_id(&self, prefix: &str) -> String {
        let next: u64 = self
            .get_inner()
            .get_next_session_num()
            .fetch_add(1, Ordering::SeqCst)
            + 1;
        format!("{prefix}{next}")
    }

    /// Attaches or replaces a live photo [`Document`] under a known session ID.
    ///
    /// # Arguments
    /// - `String` - Session identifier.
    /// - `Document` - Photo document to attach.
    pub fn attach_photo(&self, id: String, document: Document) {
        let entry: SessionEntry = SessionEntry {
            id: id.clone(),
            payload: SessionPayload::Photo(document),
            revision: 0,
            saved_revision: 0,
            source_path: None,
            checkpoints: BTreeMap::new(),
        };
        mutex_lock_unpoisoned(self.get_inner().get_cache()).evict_session(&id);
        write_lock_unpoisoned(self.get_inner().get_sessions())
            .insert(id.clone(), Arc::new(RwLock::new(Some(entry))));
        self.set_active_session(Some(id));
    }

    /// Attaches or replaces a live [`VideoSession`] under a known session ID.
    ///
    /// # Arguments
    /// - `String` - Session identifier.
    /// - `VideoSession` - Video timeline session to attach.
    pub fn attach_video(&self, id: String, session: VideoSession) {
        let entry: SessionEntry = SessionEntry {
            id: id.clone(),
            payload: SessionPayload::Video(Box::new(session)),
            revision: 0,
            saved_revision: 0,
            source_path: None,
            checkpoints: BTreeMap::new(),
        };
        mutex_lock_unpoisoned(self.get_inner().get_cache()).evict_session(&id);
        write_lock_unpoisoned(self.get_inner().get_sessions())
            .insert(id.clone(), Arc::new(RwLock::new(Some(entry))));
        self.set_active_session(Some(id));
    }

    /// Runs a read-only closure against an open photo [`Document`] under its shared per-session read lock.
    ///
    /// # Arguments
    /// - `&str` - Session identifier.
    /// - `F` - Read-only closure borrowing `&Document`.
    ///
    /// # Returns
    /// `Option<R>` - Closure result when the session exists and is a photo document.
    pub fn with_photo_document<R, F>(&self, id: &str, f: F) -> Option<R>
    where
        F: FnOnce(&Document) -> R,
    {
        let arc: SessionArc = self.get_session_arc(id)?;
        let guard: RwLockReadGuard<'_, Option<SessionEntry>> = read_lock_unpoisoned(&arc);
        match guard.as_ref()?.get_payload() {
            SessionPayload::Photo(doc) => Some(f(doc)),
            SessionPayload::Video(_) => None,
        }
    }

    /// Runs a read-only closure against an open [`VideoSession`] under its shared per-session read lock.
    ///
    /// # Arguments
    /// - `&str` - Session identifier.
    /// - `F` - Read-only closure borrowing `&VideoSession`.
    ///
    /// # Returns
    /// `Option<R>` - Closure result when the session exists and is a video timeline.
    pub fn with_video_session<R, F>(&self, id: &str, f: F) -> Option<R>
    where
        F: FnOnce(&VideoSession) -> R,
    {
        let arc: SessionArc = self.get_session_arc(id)?;
        let guard: RwLockReadGuard<'_, Option<SessionEntry>> = read_lock_unpoisoned(&arc);
        match guard.as_ref()?.get_payload() {
            SessionPayload::Video(vs) => Some(f(vs)),
            SessionPayload::Photo(_) => None,
        }
    }

    /// Estimates total pixel-buffer memory bytes across all open projects and checkpoints without blocking mutations globally.
    ///
    /// # Returns
    /// `usize` - Total estimated memory footprint in bytes.
    pub fn estimated_memory_bytes(&self) -> usize {
        let handles: Vec<(String, SessionArc)> = self.snapshot_session_handles();
        let mut total: usize = 0;
        for (_, arc) in handles {
            let guard: RwLockReadGuard<'_, Option<SessionEntry>> = read_lock_unpoisoned(&arc);
            if let Some(entry) = guard.as_ref() {
                total = total.saturating_add(estimate_entry_total_bytes(entry));
            }
        }
        total
    }

    /// Replaces the hub's bidirectional Studio UI bridge implementation.
    ///
    /// # Arguments
    /// - `Box<dyn AgentUiBridge>` - Custom UI bridge handle.
    pub fn set_ui_bridge(&self, bridge: Box<dyn AgentUiBridge>) {
        *mutex_lock_unpoisoned(self.get_inner().get_ui_bridge()) = bridge;
    }

    /// Returns a snapshot of the current Studio UI view state.
    ///
    /// # Returns
    /// `UiViewState` - Current UI state snapshot.
    pub fn ui_bridge_state(&self) -> UiViewState {
        mutex_lock_unpoisoned(self.get_inner().get_ui_bridge()).get_state()
    }

    /// Drains and returns all queued Studio UI bridge events in FIFO order.
    ///
    /// # Returns
    /// `Vec<UiBridgeEvent>` - Drained UI events.
    pub fn drain_ui_events(&self) -> Vec<UiBridgeEvent> {
        mutex_lock_unpoisoned(self.get_inner().get_ui_bridge()).drain_events()
    }

    /// Returns the number of currently active (queued or running) background AI jobs.
    ///
    /// # Returns
    /// `usize` - Active background job count.
    pub fn active_job_count(&self) -> usize {
        self.get_inner().get_job_manager().active_job_count()
    }

    /// Returns the number of currently active background AI jobs targeting `sid`.
    ///
    /// # Arguments
    /// - `&str` - Session identifier.
    ///
    /// # Returns
    /// `usize` - Active job count referencing `sid`.
    pub fn active_job_count_for_session(&self, sid: &str) -> usize {
        self.get_inner()
            .get_job_manager()
            .active_job_count_for_session(sid)
    }

    /// Parses and executes a JSON-encoded [`AgentRequest`] concurrently and returns a JSON [`AgentResponse`].
    ///
    /// # Arguments
    /// - `&str` - JSON string encoding `AgentRequest`.
    ///
    /// # Returns
    /// `String` - Serialized JSON `AgentResponse`.
    pub fn dispatch_json(&self, request_json: &str) -> String {
        let req: AgentRequest = match from_str(request_json) {
            Ok(r) => r,
            Err(_) => {
                let fail: AgentResponse =
                    AgentResponse::failure(String::new(), None, ERR_INVALID_REQUEST.to_string());
                return to_string(&fail).unwrap_or_default();
            }
        };
        let resp: AgentResponse = self.call(req);
        to_string(&resp).unwrap_or_default()
    }

    /// Executes one structured [`AgentRequest`] concurrently using per-session read-write locks and canonical ordering.
    ///
    /// # Arguments
    /// - `AgentRequest` - Tool invocation request.
    ///
    /// # Returns
    /// `AgentResponse` - Structured success or error envelope.
    pub fn call(&self, req: AgentRequest) -> AgentResponse {
        let (_, resp): (Vec<String>, AgentResponse) = self.call_internal(req, None, None);
        resp
    }

    /// Executes one structured [`AgentRequest`] with optional MCP progress-token emission.
    ///
    /// # Arguments
    /// - `AgentRequest` - Tool invocation request.
    /// - `Option<Value>` - Optional MCP client progress token.
    ///
    /// # Returns
    /// `(Vec<String>, AgentResponse)` - Emitted server progress notifications and response envelope.
    pub fn call_with_notifications(
        &self,
        req: AgentRequest,
        progress_token: Option<Value>,
    ) -> (Vec<String>, AgentResponse) {
        self.call_internal(req, progress_token, None)
    }

    /// Clones a per-session [`SessionArc`] under a brief registry read lock, immediately releasing the registry lock.
    ///
    /// # Arguments
    /// - `&str` - Session identifier.
    ///
    /// # Returns
    /// `Option<SessionArc>` - Reference-counted per-session lock handle when open.
    pub(crate) fn get_session_arc(&self, sid: &str) -> Option<SessionArc> {
        read_lock_unpoisoned(self.get_inner().get_sessions())
            .get(sid)
            .map(Arc::clone)
    }

    /// Snapshots all `(session_id, SessionArc)` pairs in strict ascending lexicographical order and releases the registry lock.
    ///
    /// # Returns
    /// `Vec<(String, SessionArc)>` - Sorted session handles.
    pub(crate) fn snapshot_session_handles(&self) -> Vec<(String, SessionArc)> {
        read_lock_unpoisoned(self.get_inner().get_sessions())
            .iter()
            .map(|(k, v): (&String, &SessionArc)| (k.clone(), Arc::clone(v)))
            .collect()
    }

    /// Constructs a lightweight ephemeral [`AgentEngine`] sharing the hub's sandbox, presets, macros, UI bridge, and job manager.
    ///
    /// # Arguments
    /// - `Option<Value>` - Optional MCP progress token.
    /// - `Option<Arc<AtomicBool>>` - Optional cooperative job cancellation token.
    ///
    /// # Returns
    /// `AgentEngine` - Ephemeral worker engine ready for isolated execution.
    fn build_ephemeral_engine(
        &self,
        progress_token: Option<Value>,
        cancel_flag: Option<Arc<AtomicBool>>,
    ) -> AgentEngine {
        let mut eng: AgentEngine = AgentEngine::with_sandbox(self.sandbox_config());
        eng.set_presets(read_lock_unpoisoned(self.get_inner().get_presets()).clone());
        eng.set_macros(read_lock_unpoisoned(self.get_inner().get_macros()).clone());
        eng.set_mcp_log_level(self.mcp_log_level());
        eng.set_next_session_num_arc(Arc::clone(self.get_inner().get_next_session_num()));
        *eng.get_mut_ui_bridge() = Arc::clone(self.get_inner().get_ui_bridge());
        eng.set_job_manager_arc(Arc::clone(self.get_inner().get_job_manager()));
        eng.set_active_progress_token(progress_token);
        eng.set_cancel_flag_arc(cancel_flag);
        eng
    }

    /// Atomically validates hub-wide session-count and memory budgets and inserts new/replaced sessions under one registry write lock.
    ///
    /// # Arguments
    /// - `Vec<(String, SessionEntry)>` - Candidate `(session_id, entry)` pairs to attach atomically.
    ///
    /// # Returns
    /// `Result<(), String>` - `Ok(())` when all entries fit within sandbox limits and have been inserted.
    fn insert_sessions_checked(
        &self,
        new_entries: Vec<(String, SessionEntry)>,
    ) -> Result<(), String> {
        if new_entries.is_empty() {
            return Ok(());
        }
        let sandbox_cfg: AgentSandboxConfig = self.sandbox_config();
        let mut reg: RwLockWriteGuard<'_, SessionRegistryMap> =
            write_lock_unpoisoned(self.get_inner().get_sessions());
        let mut current_total: usize = 0;
        let mut live_count: usize = 0;
        let mut existing_bytes: BTreeMap<String, usize> = BTreeMap::new();
        for (sid, arc) in reg.iter() {
            if let Some(entry) = read_lock_unpoisoned(arc).as_ref() {
                let bytes: usize = estimate_entry_total_bytes(entry);
                current_total = current_total.saturating_add(bytes);
                existing_bytes.insert(sid.clone(), bytes);
                live_count += 1;
            }
        }
        let mut dedup_new: BTreeMap<&str, usize> = BTreeMap::new();
        for (sid, entry) in &new_entries {
            dedup_new.insert(sid.as_str(), estimate_entry_total_bytes(entry));
        }
        let mut new_count: usize = 0;
        let mut replaced_bytes: usize = 0;
        let mut added_bytes: usize = 0;
        for (sid, new_b) in dedup_new {
            added_bytes = added_bytes.saturating_add(new_b);
            match existing_bytes.get(sid) {
                Some(&old_b) => replaced_bytes = replaced_bytes.saturating_add(old_b),
                None => new_count += 1,
            }
        }
        let max_sessions: usize = sandbox_cfg.get_max_sessions();
        if live_count.saturating_add(new_count) > max_sessions {
            return Err(format!(
                "{ERR_BUDGET_SESSIONS} (max_sessions={max_sessions})"
            ));
        }
        let projected: usize = current_total
            .saturating_sub(replaced_bytes)
            .saturating_add(added_bytes);
        let max_mem: usize = sandbox_cfg.get_max_memory_bytes();
        if projected > max_mem {
            return Err(format!(
                "{ERR_BUDGET_MEMORY} (projected={projected}, max_memory_bytes={max_mem})"
            ));
        }
        for (sid, entry) in new_entries {
            mutex_lock_unpoisoned(self.get_inner().get_cache()).evict_session(&sid);
            reg.insert(sid, Arc::new(RwLock::new(Some(entry))));
        }
        Ok(())
    }

    /// Validates that adding `extra_bytes` of pixel memory stays within the hub's `max_memory_bytes` budget.
    ///
    /// # Arguments
    /// - `usize` - Additional bytes to allocate on an existing session.
    ///
    /// # Returns
    /// `Result<(), String>` - `Ok(())` when within configured memory budget.
    fn check_hub_extra_memory_budget(&self, extra_bytes: usize) -> Result<(), String> {
        let max_mem: usize = self.sandbox_config().get_max_memory_bytes();
        let projected: usize = self.estimated_memory_bytes().saturating_add(extra_bytes);
        if projected > max_mem {
            return Err(format!(
                "{ERR_BUDGET_MEMORY} (projected={projected}, max_memory_bytes={max_mem})"
            ));
        }
        Ok(())
    }

    /// Core concurrent execution dispatcher routing every tool to its optimal lock granularity.
    ///
    /// # Arguments
    /// - `AgentRequest` - Tool invocation request.
    /// - `Option<Value>` - Optional MCP progress token.
    /// - `Option<Arc<AtomicBool>>` - Optional cooperative job cancellation token.
    ///
    /// # Returns
    /// `(Vec<String>, AgentResponse)` - Emitted notifications and structured response.
    pub(crate) fn call_internal(
        &self,
        req: AgentRequest,
        progress_token: Option<Value>,
        cancel_flag: Option<Arc<AtomicBool>>,
    ) -> (Vec<String>, AgentResponse) {
        let tool: String = req.get_tool().clone();
        let req_sid: Option<String> = req.session_id().map(str::to_string).or_else(|| {
            req.get_args()
                .get(KEY_SESSION_ID)
                .and_then(Value::as_str)
                .map(str::to_string)
        });
        let args: Value = req.get_args().clone();
        if let Err(err) = validation::validate_tool_args(&tool, &args) {
            return (Vec::new(), AgentResponse::failure(tool, req_sid, err));
        }
        let active_snap: Option<String> = self.active_session();
        let route: HubRouteKind =
            classify_hub_route(&tool, req_sid.as_deref(), &args, active_snap.as_deref());
        let (notifs, resp): (Vec<String>, AgentResponse) = match route {
            HubRouteKind::HubNative => self.dispatch_hub_native(
                &tool,
                req_sid.as_deref(),
                &args,
                progress_token,
                cancel_flag,
            ),
            HubRouteKind::Stateless => {
                let mut eng: AgentEngine = self.build_ephemeral_engine(progress_token, cancel_flag);
                let resp: AgentResponse = eng.call(AgentRequest::new(
                    tool.clone(),
                    req_sid.clone(),
                    args.clone(),
                ));
                let ns: Vec<String> = eng.drain_notifications();
                (ns, resp)
            }
            HubRouteKind::SingleSessionReadOnly => {
                let target_sid: Option<String> = req_sid.clone().or(active_snap);
                match target_sid {
                    Some(sid_str) => {
                        self.dispatch_single_read(&tool, &sid_str, &args, progress_token)
                    }
                    None => (
                        Vec::new(),
                        AgentResponse::failure(tool.clone(), None, ERR_NO_SESSION.to_string()),
                    ),
                }
            }
            HubRouteKind::SingleSessionMutate => {
                let target_sid: Option<String> = req_sid.clone().or(active_snap);
                match target_sid {
                    Some(sid_str) => self.dispatch_single_mutate(
                        &tool,
                        &sid_str,
                        &args,
                        progress_token,
                        cancel_flag,
                    ),
                    None => (
                        Vec::new(),
                        AgentResponse::failure(tool.clone(), None, ERR_NO_SESSION.to_string()),
                    ),
                }
            }
            HubRouteKind::MultiSession => self.dispatch_multi_session(
                &tool,
                req_sid.as_deref(),
                &args,
                progress_token,
                cancel_flag,
            ),
        };
        if resp.get_ok() && !tool.starts_with(HK_MACRO_PREFIX) {
            let mut rec_guard: MutexGuard<'_, Option<MacroRecording>> =
                mutex_lock_unpoisoned(self.get_inner().get_active_recording());
            if let Some(rec) = rec_guard.as_mut() {
                let matches_filter: bool = match rec.session_id() {
                    Some(rec_sid) => {
                        resp.session_id() == Some(rec_sid) || req_sid.as_deref() == Some(rec_sid)
                    }
                    None => true,
                };
                if matches_filter {
                    rec.get_mut_steps().push(MacroStep {
                        tool,
                        args,
                        guard: None,
                    });
                }
            }
        }
        (notifs, resp)
    }

    /// Executes a read-only single-session tool under a shared `RwLock::read` lock so concurrent readers never block each other.
    ///
    /// # Arguments
    /// - `&str` - Dotted tool identifier.
    /// - `&str` - Target session identifier.
    /// - `&Value` - Tool argument object.
    /// - `Option<Value>` - Optional progress token.
    ///
    /// # Returns
    /// `(Vec<String>, AgentResponse)` - Notifications and response envelope.
    fn dispatch_single_read(
        &self,
        tool: &str,
        sid: &str,
        args: &Value,
        progress_token: Option<Value>,
    ) -> (Vec<String>, AgentResponse) {
        let Some(arc) = self.get_session_arc(sid) else {
            return (
                Vec::new(),
                AgentResponse::failure(
                    tool.to_string(),
                    Some(sid.to_string()),
                    ERR_NO_SESSION.to_string(),
                ),
            );
        };
        let Some(cloned_entry) = read_lock_unpoisoned(&arc).as_ref().cloned() else {
            return (
                Vec::new(),
                AgentResponse::failure(
                    tool.to_string(),
                    Some(sid.to_string()),
                    ERR_NO_SESSION.to_string(),
                ),
            );
        };
        let mut eng: AgentEngine = self.build_ephemeral_engine(progress_token, None);
        let uses_cache: bool = tool == TOOL_INSPECT_PREVIEW_IMAGE || tool == TOOL_INSPECT_SCOPES;
        if uses_cache {
            mutex_lock_unpoisoned(self.get_inner().get_cache()).hydrate_engine(&mut eng);
        }
        eng.get_mut_sessions().insert(sid.to_string(), cloned_entry);
        eng.set_active_session(Some(sid.to_string()));
        let resp: AgentResponse = eng.call(AgentRequest::new(
            tool.to_string(),
            Some(sid.to_string()),
            args.clone(),
        ));
        if uses_cache && resp.get_ok() {
            mutex_lock_unpoisoned(self.get_inner().get_cache()).absorb_from_engine(&eng);
        }
        let ns: Vec<String> = eng.drain_notifications();
        (ns, resp)
    }

    /// Executes a single-session mutating tool under ONLY that session's write lock with zero pixel copies via [`SessionRestoreGuard`].
    ///
    /// # Arguments
    /// - `&str` - Dotted tool identifier.
    /// - `&str` - Target session identifier.
    /// - `&Value` - Tool argument object.
    /// - `Option<Value>` - Optional progress token.
    /// - `Option<Arc<AtomicBool>>` - Optional cancellation flag.
    ///
    /// # Returns
    /// `(Vec<String>, AgentResponse)` - Notifications and response envelope.
    fn dispatch_single_mutate(
        &self,
        tool: &str,
        sid: &str,
        args: &Value,
        progress_token: Option<Value>,
        cancel_flag: Option<Arc<AtomicBool>>,
    ) -> (Vec<String>, AgentResponse) {
        let Some(arc) = self.get_session_arc(sid) else {
            return (
                Vec::new(),
                AgentResponse::failure(
                    tool.to_string(),
                    Some(sid.to_string()),
                    ERR_NO_SESSION.to_string(),
                ),
            );
        };
        let (notifs, resp, aux_sessions): (
            Vec<String>,
            AgentResponse,
            BTreeMap<String, SessionEntry>,
        ) = {
            let mut write_guard: RwLockWriteGuard<'_, Option<SessionEntry>> =
                write_lock_unpoisoned(&arc);
            let Some(owned_entry) = write_guard.take() else {
                return (
                    Vec::new(),
                    AgentResponse::failure(
                        tool.to_string(),
                        Some(sid.to_string()),
                        ERR_NO_SESSION.to_string(),
                    ),
                );
            };
            let mut eng: AgentEngine = self.build_ephemeral_engine(progress_token, cancel_flag);
            eng.get_mut_sessions().insert(sid.to_string(), owned_entry);
            eng.set_active_session(Some(sid.to_string()));
            let mut restore_guard: SessionRestoreGuard<'_> = SessionRestoreGuard {
                guard: write_guard,
                engine: eng,
                sid: sid.to_string(),
                restored: false,
            };
            let resp: AgentResponse = restore_guard.engine.call(AgentRequest::new(
                tool.to_string(),
                Some(sid.to_string()),
                args.clone(),
            ));
            let ns: Vec<String> = restore_guard.engine.drain_notifications();
            if let Some(updated) = restore_guard.engine.get_mut_sessions().remove(sid) {
                *restore_guard.guard = Some(updated);
                restore_guard.restored = true;
            }
            let aux: BTreeMap<String, SessionEntry> = restore_guard.engine.get_sessions().clone();
            (ns, resp, aux)
        };
        mutex_lock_unpoisoned(self.get_inner().get_cache()).evict_session(sid);
        if !aux_sessions.is_empty() {
            let entries: Vec<(String, SessionEntry)> = aux_sessions.into_iter().collect();
            if let Err(err) = self.insert_sessions_checked(entries) {
                return (
                    notifs,
                    AgentResponse::failure(tool.to_string(), Some(sid.to_string()), err),
                );
            }
        }
        (notifs, resp)
    }

    /// Executes a multi-session tool acquiring all referenced per-session locks in strict ascending lexicographical order.
    ///
    /// # Arguments
    /// - `&str` - Dotted tool identifier.
    /// - `Option<&str>` - Optional explicit target session ID.
    /// - `&Value` - Tool argument object.
    /// - `Option<Value>` - Optional progress token.
    /// - `Option<Arc<AtomicBool>>` - Optional cancellation flag.
    ///
    /// # Returns
    /// `(Vec<String>, AgentResponse)` - Notifications and response envelope.
    fn dispatch_multi_session(
        &self,
        tool: &str,
        sid: Option<&str>,
        args: &Value,
        progress_token: Option<Value>,
        cancel_flag: Option<Arc<AtomicBool>>,
    ) -> (Vec<String>, AgentResponse) {
        let active_snap: Option<String> = self.active_session();
        let ref_sids: BTreeSet<String> =
            collect_referenced_session_ids(tool, sid, args, active_snap.as_deref());
        let is_dry: bool = tool == TOOL_PIPELINE_RUN
            && args.get(KEY_DRY_RUN).and_then(Value::as_bool) == Some(true);
        let is_ro: bool = is_dry || ToolCatalog::annotations_for(tool).get_read_only_hint();
        let lock_specs: Vec<(String, SessionArc, bool)> = if is_dry {
            self.snapshot_session_handles()
                .into_iter()
                .map(|(k, arc): (String, SessionArc)| (k, arc, false))
                .collect()
        } else {
            let reg: RwLockReadGuard<'_, SessionRegistryMap> =
                read_lock_unpoisoned(self.get_inner().get_sessions());
            let mut specs: Vec<(String, SessionArc, bool)> = Vec::new();
            for rsid in &ref_sids {
                if let Some(arc) = reg.get(rsid) {
                    specs.push((rsid.clone(), Arc::clone(arc), !is_ro));
                }
            }
            specs
        };
        let outcome: MultiSessionRunOutcome = {
            let mut guards: Vec<(String, OrderedSessionGuard<'_>)> =
                acquire_ordered_session_locks(&lock_specs);
            let mut eng: AgentEngine = self.build_ephemeral_engine(progress_token, cancel_flag);
            let presets_before: BTreeMap<String, AgentPreset> = eng.get_presets().clone();
            let macros_before: BTreeMap<String, AgentMacro> = eng.get_macros().clone();
            let mut initial_revs: BTreeMap<String, u64> = BTreeMap::new();
            for (gsid, guard) in &mut guards {
                match guard {
                    OrderedSessionGuard::Read(rg) => {
                        if let Some(entry) = rg.as_ref() {
                            initial_revs.insert(gsid.clone(), entry.get_revision());
                            eng.get_mut_sessions().insert(gsid.clone(), entry.clone());
                        }
                    }
                    OrderedSessionGuard::Write(wg) => {
                        if let Some(owned) = wg.take() {
                            initial_revs.insert(gsid.clone(), owned.get_revision());
                            eng.get_mut_sessions().insert(gsid.clone(), owned);
                        }
                    }
                }
            }
            eng.set_active_session(sid.map(str::to_string).or_else(|| {
                active_snap
                    .as_ref()
                    .filter(|a: &&String| eng.get_sessions().contains_key(*a))
                    .cloned()
            }));
            let mut restore_guard: MultiSessionRestoreGuard<'_> = MultiSessionRestoreGuard {
                guards,
                engine: eng,
                restored: false,
            };
            let resp: AgentResponse = restore_guard.engine.call(AgentRequest::new(
                tool.to_string(),
                sid.map(str::to_string),
                args.clone(),
            ));
            let ns: Vec<String> = restore_guard.engine.drain_notifications();
            let mut mutated: Vec<String> = Vec::new();
            let mut closed_sids: BTreeSet<String> = BTreeSet::new();
            for (gsid, guard) in &mut restore_guard.guards {
                if let OrderedSessionGuard::Write(wg) = guard
                    && initial_revs.contains_key(gsid)
                {
                    if let Some(updated) = restore_guard
                        .engine
                        .get_mut_sessions()
                        .remove(gsid.as_str())
                    {
                        mutated.push(gsid.clone());
                        **wg = Some(updated);
                    } else {
                        closed_sids.insert(gsid.clone());
                    }
                }
            }
            restore_guard.restored = true;
            let mut aux: BTreeMap<String, SessionEntry> = BTreeMap::new();
            for (k, v) in restore_guard.engine.get_sessions() {
                if !initial_revs.contains_key(k) {
                    aux.insert(k.clone(), v.clone());
                }
            }
            let activated_aux_sid: Option<String> = if resp.get_ok() {
                restore_guard
                    .engine
                    .active_session()
                    .filter(|a: &&str| aux.contains_key(*a))
                    .map(str::to_string)
            } else {
                None
            };
            let presets_after: Option<BTreeMap<String, AgentPreset>> =
                if resp.get_ok() && restore_guard.engine.get_presets() != &presets_before {
                    Some(restore_guard.engine.get_presets().clone())
                } else {
                    None
                };
            let macros_after: Option<BTreeMap<String, AgentMacro>> =
                if resp.get_ok() && restore_guard.engine.get_macros() != &macros_before {
                    Some(restore_guard.engine.get_macros().clone())
                } else {
                    None
                };
            MultiSessionRunOutcome {
                notifs: ns,
                resp,
                aux_sessions: aux,
                mutated_sids: mutated,
                closed_sids,
                presets_before,
                presets_after,
                macros_before,
                macros_after,
                activated_aux_sid,
            }
        };
        for msid in &outcome.mutated_sids {
            mutex_lock_unpoisoned(self.get_inner().get_cache()).evict_session(msid);
        }
        if !outcome.closed_sids.is_empty() {
            {
                let mut reg: RwLockWriteGuard<'_, SessionRegistryMap> =
                    write_lock_unpoisoned(self.get_inner().get_sessions());
                for (lsid, larc, _) in &lock_specs {
                    if outcome.closed_sids.contains(lsid)
                        && reg
                            .get(lsid)
                            .is_some_and(|cur: &SessionArc| Arc::ptr_eq(cur, larc))
                    {
                        let _: Option<SessionArc> = reg.remove(lsid);
                    }
                }
            }
            for csid in &outcome.closed_sids {
                mutex_lock_unpoisoned(self.get_inner().get_cache()).evict_session(csid);
            }
            if self
                .active_session()
                .as_deref()
                .is_some_and(|a: &str| outcome.closed_sids.contains(a))
            {
                let next_active: Option<String> = self.session_ids().into_iter().next();
                self.set_active_session(next_active);
            }
        }
        if let Some(after_presets) = outcome.presets_after {
            let mut target_presets: RwLockWriteGuard<'_, BTreeMap<String, AgentPreset>> =
                write_lock_unpoisoned(self.get_inner().get_presets());
            merge_map_delta(&mut target_presets, &outcome.presets_before, &after_presets);
        }
        if let Some(after_macros) = outcome.macros_after {
            let mut target_macros: RwLockWriteGuard<'_, BTreeMap<String, AgentMacro>> =
                write_lock_unpoisoned(self.get_inner().get_macros());
            merge_map_delta(&mut target_macros, &outcome.macros_before, &after_macros);
        }
        if !outcome.aux_sessions.is_empty() {
            let entries: Vec<(String, SessionEntry)> = outcome.aux_sessions.into_iter().collect();
            if let Err(err) = self.insert_sessions_checked(entries) {
                return (
                    outcome.notifs,
                    AgentResponse::failure(tool.to_string(), sid.map(str::to_string), err),
                );
            }
            if outcome.activated_aux_sid.is_some() {
                self.set_active_session(outcome.activated_aux_sid);
            }
        }
        (outcome.notifs, outcome.resp)
    }

    /// Dispatches hub-native tools (workspace management, parallel orchestration, async jobs, session lifecycle, presets/macros).
    ///
    /// # Arguments
    /// - `&str` - Dotted tool identifier.
    /// - `Option<&str>` - Optional explicit target session ID.
    /// - `&Value` - Tool argument object.
    /// - `Option<Value>` - Optional progress token.
    /// - `Option<Arc<AtomicBool>>` - Optional cancellation flag.
    ///
    /// # Returns
    /// `(Vec<String>, AgentResponse)` - Emitted notifications and structured response.
    fn dispatch_hub_native(
        &self,
        tool: &str,
        sid: Option<&str>,
        args: &Value,
        progress_token: Option<Value>,
        cancel_flag: Option<Arc<AtomicBool>>,
    ) -> (Vec<String>, AgentResponse) {
        let outcome: Result<(Option<String>, u64, Value), String> = match tool {
            TOOL_PARALLEL_EXECUTE => self.hub_parallel_execute(args, cancel_flag),
            TOOL_PARALLEL_MAP_SESSIONS => self.hub_parallel_map_sessions(args, cancel_flag),
            TOOL_WORKSPACE_OPEN_MANY => self.hub_workspace_open_many(args),
            TOOL_WORKSPACE_LIST_PROJECTS => Ok(self.hub_workspace_list_projects(args)),
            TOOL_WORKSPACE_MEMORY_STATS => Ok(self.hub_workspace_memory_stats()),
            TOOL_WORKSPACE_TRANSFER_LAYER => self.hub_workspace_transfer_layer(sid, args),
            TOOL_WORKSPACE_TRANSFER_GRADE => self.hub_workspace_transfer_grade(sid, args),
            TOOL_JOBS_SUBMIT => self.hub_jobs_submit(sid, args),
            TOOL_JOBS_STATUS => self.hub_jobs_status(args),
            TOOL_JOBS_AWAIT => self.hub_jobs_await(args),
            TOOL_JOBS_CANCEL => self.hub_jobs_cancel(args),
            TOOL_JOBS_LIST => Ok(self.hub_jobs_list(args)),
            TOOL_SESSION_LIST => Ok(self.hub_session_list()),
            TOOL_SESSION_CLOSE => self.hub_session_close(sid),
            _ if tool.starts_with(HK_PRESET_PREFIX) => self.hub_preset_tool(tool, sid, args),
            _ if tool.starts_with(HK_MACRO_PREFIX) => self.hub_macro_meta_tool(tool, sid, args),
            _ => {
                let (ns, resp): (Vec<String>, AgentResponse) =
                    self.hub_create_or_open_session(tool, sid, args, progress_token, cancel_flag);
                return (ns, resp);
            }
        };
        let resp: AgentResponse = match outcome {
            Ok((out_sid, rev, val)) => AgentResponse::success(tool.to_string(), out_sid, rev, val),
            Err(err) => AgentResponse::failure(tool.to_string(), sid.map(str::to_string), err),
        };
        (Vec::new(), resp)
    }

    /// Executes file-decoding or session-creation tools outside any registry lock, then inserts atomically after budget check.
    ///
    /// # Arguments
    /// - `&str` - Session creation or file-open tool name.
    /// - `Option<&str>` - Optional desired session ID.
    /// - `&Value` - Tool argument object.
    /// - `Option<Value>` - Optional progress token.
    /// - `Option<Arc<AtomicBool>>` - Optional cancellation flag.
    ///
    /// # Returns
    /// `(Vec<String>, AgentResponse)` - Notifications and response envelope.
    fn hub_create_or_open_session(
        &self,
        tool: &str,
        sid: Option<&str>,
        args: &Value,
        progress_token: Option<Value>,
        cancel_flag: Option<Arc<AtomicBool>>,
    ) -> (Vec<String>, AgentResponse) {
        let mut eng: AgentEngine = self.build_ephemeral_engine(progress_token, cancel_flag);
        let allocated_sid: Option<String> = sid.map(str::to_string).or_else(|| {
            if tool == TOOL_VIDEO_CREATE
                || tool == TOOL_VIDEO_OPEN_PROJECT
                || tool == TOOL_VIDEO_IMPORT_EDL
            {
                Some(self.allocate_session_id(PREFIX_VIDEO_SESSION))
            } else if tool == TOOL_FORMATS_RAW_PREVIEW && args.get(KEY_ARG_OUTPUT_SESSION).is_none()
            {
                None
            } else {
                Some(self.allocate_session_id(PREFIX_PHOTO_SESSION))
            }
        });
        let resp: AgentResponse = eng.call(AgentRequest::new(
            tool.to_string(),
            allocated_sid,
            args.clone(),
        ));
        let ns: Vec<String> = eng.drain_notifications();
        if !resp.get_ok() {
            return (ns, resp);
        }
        let created: Vec<(String, SessionEntry)> = eng
            .get_sessions()
            .iter()
            .map(|(k, v): (&String, &SessionEntry)| (k.clone(), v.clone()))
            .collect();
        if !created.is_empty() {
            let last_id: Option<String> = created
                .last()
                .map(|(k, _): &(String, SessionEntry)| k.clone());
            if let Err(err) = self.insert_sessions_checked(created) {
                return (
                    ns,
                    AgentResponse::failure(tool.to_string(), sid.map(str::to_string), err),
                );
            }
            if last_id.is_some() {
                self.set_active_session(last_id);
            }
        }
        (ns, resp)
    }

    /// Lists all open sessions in `session.list` format using per-session read locks.
    ///
    /// # Returns
    /// `(Option<String>, u64, Value)` - Active session ID and `session.list` payload.
    fn hub_session_list(&self) -> (Option<String>, u64, Value) {
        let handles: Vec<(String, SessionArc)> = self.snapshot_session_handles();
        let mut items: Vec<Value> = Vec::with_capacity(handles.len());
        for (_, arc) in handles {
            let guard: RwLockReadGuard<'_, Option<SessionEntry>> = read_lock_unpoisoned(&arc);
            let Some(entry) = guard.as_ref() else {
                continue;
            };
            let mut m: Map<String, Value> = Map::new();
            m.insert(
                KEY_SESSION_ID.to_string(),
                Value::String(entry.get_id().clone()),
            );
            m.insert(
                dispatch::K_REVISION.to_string(),
                Value::from(entry.get_revision()),
            );
            m.insert(dispatch::K_DIRTY.to_string(), Value::Bool(entry.is_dirty()));
            match entry.get_payload() {
                SessionPayload::Photo(doc) => {
                    let (w, h): (u32, u32) = doc.active_image().dimensions();
                    m.insert(
                        dispatch::K_KIND.to_string(),
                        Value::String(dispatch::K_PHOTO.to_string()),
                    );
                    m.insert(dispatch::K_WIDTH.to_string(), Value::from(w));
                    m.insert(dispatch::K_HEIGHT.to_string(), Value::from(h));
                    m.insert(
                        dispatch::K_LAYER_COUNT.to_string(),
                        Value::from(doc.layers().len()),
                    );
                }
                SessionPayload::Video(vs) => {
                    m.insert(
                        dispatch::K_KIND.to_string(),
                        Value::String(dispatch::K_VIDEO.to_string()),
                    );
                    m.insert(
                        dispatch::K_WIDTH.to_string(),
                        Value::from(vs.get_project().get_width()),
                    );
                    m.insert(
                        dispatch::K_HEIGHT.to_string(),
                        Value::from(vs.get_project().get_height()),
                    );
                    m.insert(
                        dispatch::K_DURATION_SEC.to_string(),
                        Value::from(vs.get_project().duration_sec()),
                    );
                }
            }
            items.push(Value::Object(m));
        }
        let mut out: Map<String, Value> = Map::new();
        out.insert(dispatch::K_SESSIONS.to_string(), Value::Array(items));
        (self.active_session(), 0, Value::Object(out))
    }

    /// Closes one open session on the hub and evicts its cached artifacts.
    ///
    /// # Arguments
    /// - `Option<&str>` - Explicit or active session identifier.
    ///
    /// # Returns
    /// `Result<(Option<String>, u64, Value), String>` - Closed session summary.
    fn hub_session_close(&self, sid: Option<&str>) -> Result<(Option<String>, u64, Value), String> {
        let target: String = sid
            .map(str::to_string)
            .or_else(|| self.active_session())
            .ok_or_else(|| ERR_NO_SESSION.to_string())?;
        let removed_arc: Option<SessionArc> =
            write_lock_unpoisoned(self.get_inner().get_sessions()).remove(&target);
        let Some(arc) = removed_arc else {
            return Err(ERR_NO_SESSION.to_string());
        };
        let existed: bool = write_lock_unpoisoned(&arc).take().is_some();
        if !existed {
            return Err(ERR_NO_SESSION.to_string());
        }
        mutex_lock_unpoisoned(self.get_inner().get_cache()).evict_session(&target);
        if self.active_session().as_deref() == Some(target.as_str()) {
            let next_active: Option<String> = self.session_ids().into_iter().next();
            self.set_active_session(next_active);
        }
        let mut out: Map<String, Value> = Map::new();
        out.insert(KEY_SESSION_ID.to_string(), Value::String(target.clone()));
        out.insert(dispatch::K_CLOSED.to_string(), Value::Bool(true));
        Ok((Some(target), 0, Value::Object(out)))
    }

    /// Handles `preset.*` tools synchronized against the hub's shared preset map.
    ///
    /// # Arguments
    /// - `&str` - Preset tool name.
    /// - `Option<&str>` - Optional session ID (for `preset.apply`).
    /// - `&Value` - Tool argument object.
    ///
    /// # Returns
    /// `Result<(Option<String>, u64, Value), String>` - Preset tool outcome.
    fn hub_preset_tool(
        &self,
        tool: &str,
        sid: Option<&str>,
        args: &Value,
    ) -> Result<(Option<String>, u64, Value), String> {
        if tool == TOOL_PRESET_APPLY {
            let target_sid: String = sid
                .map(str::to_string)
                .or_else(|| self.active_session())
                .ok_or_else(|| ERR_NO_SESSION.to_string())?;
            let (_, resp): (Vec<String>, AgentResponse) =
                self.dispatch_single_mutate(tool, &target_sid, args, None, None);
            return if resp.get_ok() {
                Ok((
                    resp.session_id().map(str::to_string),
                    resp.get_revision(),
                    resp.get_result().clone(),
                ))
            } else {
                Err(resp
                    .error()
                    .unwrap_or(dispatch::ERR_INVALID_ARG)
                    .to_string())
            };
        }
        let mut eng: AgentEngine = self.build_ephemeral_engine(None, None);
        let resp: AgentResponse = eng.call(AgentRequest::new(
            tool.to_string(),
            sid.map(str::to_string),
            args.clone(),
        ));
        if resp.get_ok() {
            *write_lock_unpoisoned(self.get_inner().get_presets()) = eng.get_presets().clone();
            Ok((
                resp.session_id().map(str::to_string),
                resp.get_revision(),
                resp.get_result().clone(),
            ))
        } else {
            Err(resp
                .error()
                .unwrap_or(dispatch::ERR_INVALID_ARG)
                .to_string())
        }
    }

    /// Handles `macro.*` metadata tools synchronized against the hub's shared macro registry.
    ///
    /// # Arguments
    /// - `&str` - Macro metadata tool name.
    /// - `Option<&str>` - Optional session ID.
    /// - `&Value` - Tool argument object.
    ///
    /// # Returns
    /// `Result<(Option<String>, u64, Value), String>` - Macro metadata outcome.
    fn hub_macro_meta_tool(
        &self,
        tool: &str,
        sid: Option<&str>,
        args: &Value,
    ) -> Result<(Option<String>, u64, Value), String> {
        let mut eng: AgentEngine = self.build_ephemeral_engine(None, None);
        let saved_rec: Option<MacroRecording> =
            mutex_lock_unpoisoned(self.get_inner().get_active_recording()).clone();
        eng.set_active_recording_state(saved_rec);
        let resp: AgentResponse = eng.call(AgentRequest::new(
            tool.to_string(),
            sid.map(str::to_string),
            args.clone(),
        ));
        if resp.get_ok() {
            *write_lock_unpoisoned(self.get_inner().get_macros()) = eng.get_macros().clone();
            *mutex_lock_unpoisoned(self.get_inner().get_active_recording()) =
                eng.active_recording().cloned();
            Ok((
                resp.session_id().map(str::to_string),
                resp.get_revision(),
                resp.get_result().clone(),
            ))
        } else {
            Err(resp
                .error()
                .unwrap_or(dispatch::ERR_INVALID_ARG)
                .to_string())
        }
    }

    /// Executes `parallel.execute` directly on the hub's per-session `Arc<RwLock<SessionEntry>>` lanes concurrently.
    ///
    /// # Arguments
    /// - `&Value` - Arguments (`tasks`, optional `concurrency`, `fail_fast`, `atomic_per_session`).
    /// - `Option<Arc<AtomicBool>>` - Optional cooperative job cancellation token.
    ///
    /// # Returns
    /// `Result<(Option<String>, u64, Value), String>` - Ordered results and parallel telemetry.
    fn hub_parallel_execute(
        &self,
        args: &Value,
        cancel_flag: Option<Arc<AtomicBool>>,
    ) -> Result<(Option<String>, u64, Value), String> {
        let tasks: Vec<dispatch::ParsedParallelTask> = dispatch::parse_parallel_tasks(args)?;
        let default_conc: u32 = (tasks.len().clamp(1, 8)) as u32;
        let concurrency: usize =
            dispatch::opt_u32(args, dispatch::K_CONCURRENCY, default_conc).clamp(1, 32) as usize;
        let fail_fast: bool = dispatch::opt_bool(args, dispatch::KP_FAIL_FAST, false);
        let atomic_per_session: bool =
            dispatch::opt_bool(args, dispatch::KP_ATOMIC_PER_SESSION, true);
        self.execute_tasks_on_hub(
            &tasks,
            concurrency,
            fail_fast,
            atomic_per_session,
            None,
            cancel_flag,
        )
    }

    /// Executes `parallel.map_sessions` directly on the hub's per-session `Arc<RwLock<SessionEntry>>` lanes concurrently.
    ///
    /// # Arguments
    /// - `&Value` - Arguments (`session_ids`, `domain`, `tool`/`macro_name`/`recipe`, `concurrency`, `fail_fast`, `atomic_per_session`).
    /// - `Option<Arc<AtomicBool>>` - Optional cooperative job cancellation token.
    ///
    /// # Returns
    /// `Result<(Option<String>, u64, Value), String>` - Ordered per-session results and telemetry.
    fn hub_parallel_map_sessions(
        &self,
        args: &Value,
        cancel_flag: Option<Arc<AtomicBool>>,
    ) -> Result<(Option<String>, u64, Value), String> {
        let handles: Vec<(String, SessionArc)> = self.snapshot_session_handles();
        let mut domain_map: BTreeMap<String, bool> = BTreeMap::new();
        for (sid, arc) in handles {
            let guard: RwLockReadGuard<'_, Option<SessionEntry>> = read_lock_unpoisoned(&arc);
            let Some(entry) = guard.as_ref() else {
                continue;
            };
            let is_photo: bool = matches!(entry.get_payload(), SessionPayload::Photo(_));
            domain_map.insert(sid, is_photo);
        }
        let target_sids: Vec<String> = dispatch::resolve_map_session_ids(&domain_map, args)?;
        let tasks: Vec<dispatch::ParsedParallelTask> =
            dispatch::build_map_session_tasks(&target_sids, args)?;
        let default_conc: u32 = (tasks.len().clamp(1, 8)) as u32;
        let concurrency: usize =
            dispatch::opt_u32(args, dispatch::K_CONCURRENCY, default_conc).clamp(1, 32) as usize;
        let fail_fast: bool = dispatch::opt_bool(args, dispatch::KP_FAIL_FAST, false);
        let atomic_per_session: bool =
            dispatch::opt_bool(args, dispatch::KP_ATOMIC_PER_SESSION, true);
        self.execute_tasks_on_hub(
            &tasks,
            concurrency,
            fail_fast,
            atomic_per_session,
            Some(target_sids.len()),
            cancel_flag,
        )
    }

    /// Runs parsed tasks concurrently across per-session hub lanes with exact within-session ordering and atomic rollback.
    ///
    /// # Arguments
    /// - `&[dispatch::ParsedParallelTask]` - Ordered task descriptors.
    /// - `usize` - Bounded worker concurrency (`1..=32`).
    /// - `bool` - Whether to stop on first failure and return an error.
    /// - `bool` - Whether to roll back any single session whose task fails.
    /// - `Option<usize>` - Optional mapped session count.
    /// - `Option<Arc<AtomicBool>>` - Optional cancellation flag.
    ///
    /// # Returns
    /// `Result<(Option<String>, u64, Value), String>` - Aggregated execution telemetry and ordered rows.
    fn execute_tasks_on_hub(
        &self,
        tasks: &[dispatch::ParsedParallelTask],
        concurrency: usize,
        fail_fast: bool,
        atomic_per_session: bool,
        mapped_sessions: Option<usize>,
        cancel_flag: Option<Arc<AtomicBool>>,
    ) -> Result<(Option<String>, u64, Value), String> {
        let wall_start: BenchTimer = bench_start();
        let active_snap: Option<String> = self.active_session();
        let mut first_other_for_sid: BTreeMap<String, usize> = BTreeMap::new();
        let mut global_other_idx: Option<usize> = None;
        let mut is_single_lane_flags: Vec<bool> = Vec::with_capacity(tasks.len());
        for task in tasks {
            let single: bool = task.session_id().is_some()
                && !tool_requires_hub_or_multi(task.get_tool(), task.get_args());
            is_single_lane_flags.push(single);
            if !single {
                let refs: BTreeSet<String> = collect_referenced_session_ids(
                    task.get_tool(),
                    task.session_id(),
                    task.get_args(),
                    active_snap.as_deref(),
                );
                if refs.is_empty() {
                    global_other_idx = Some(
                        global_other_idx
                            .map_or(task.get_index(), |cur: usize| cur.min(task.get_index())),
                    );
                } else {
                    for rsid in refs {
                        first_other_for_sid
                            .entry(rsid)
                            .and_modify(|cur: &mut usize| *cur = (*cur).min(task.get_index()))
                            .or_insert(task.get_index());
                    }
                }
            }
        }
        let mut ordered_sids: BTreeSet<String> = BTreeSet::new();
        for (pos, task) in tasks.iter().enumerate() {
            if is_single_lane_flags[pos]
                && let Some(sid) = task.session_id()
            {
                let blocked_by_sid: bool = first_other_for_sid
                    .get(sid)
                    .is_some_and(|&o_idx: &usize| o_idx < task.get_index());
                let blocked_by_global: bool =
                    global_other_idx.is_some_and(|g_idx: usize| g_idx < task.get_index());
                if blocked_by_sid || blocked_by_global {
                    ordered_sids.insert(sid.to_string());
                }
            }
        }
        let mut session_lanes: BTreeMap<String, Vec<dispatch::ParsedParallelTask>> =
            BTreeMap::new();
        let mut sequential_tasks: Vec<dispatch::ParsedParallelTask> = Vec::new();
        for (pos, task) in tasks.iter().enumerate() {
            if is_single_lane_flags[pos]
                && let Some(sid) = task.session_id()
                && !ordered_sids.contains(sid)
            {
                session_lanes
                    .entry(sid.to_string())
                    .or_default()
                    .push(task.clone());
            } else {
                sequential_tasks.push(task.clone());
            }
        }
        let parallel_lanes: Vec<(String, Vec<dispatch::ParsedParallelTask>)> =
            session_lanes.into_iter().collect();
        let ctx: HubParallelCtx = HubParallelCtx {
            fail_fast,
            atomic_per_session,
            cancel_flag: cancel_flag.clone(),
            fail_flag: AtomicBool::new(false),
            active_ctr: AtomicUsize::new(0),
            max_par_ctr: AtomicUsize::new(0),
        };
        let lane_count: usize = parallel_lanes.len();
        let nested_rows: Vec<Vec<dispatch::ParallelTaskRow>> = {
            #[cfg(not(target_arch = "wasm32"))]
            if concurrency > 1 && lane_count > 1 {
                let threads: usize = concurrency.min(lane_count);
                if let Ok(pool) = ThreadPoolBuilder::new().num_threads(threads).build() {
                    pool.install(|| {
                        parallel_lanes
                            .into_par_iter()
                            .map(|lane: (String, Vec<dispatch::ParsedParallelTask>)| {
                                self.execute_hub_parallel_lane(lane, &ctx)
                            })
                            .collect()
                    })
                } else {
                    parallel_lanes
                        .into_par_iter()
                        .map(|lane: (String, Vec<dispatch::ParsedParallelTask>)| {
                            self.execute_hub_parallel_lane(lane, &ctx)
                        })
                        .collect()
                }
            } else {
                parallel_lanes
                    .into_iter()
                    .map(|lane: (String, Vec<dispatch::ParsedParallelTask>)| {
                        self.execute_hub_parallel_lane(lane, &ctx)
                    })
                    .collect()
            }
            #[cfg(target_arch = "wasm32")]
            {
                let _: usize = lane_count;
                parallel_lanes
                    .into_iter()
                    .map(|lane: (String, Vec<dispatch::ParsedParallelTask>)| {
                        self.execute_hub_parallel_lane(lane, &ctx)
                    })
                    .collect()
            }
        };
        let mut all_rows: Vec<dispatch::ParallelTaskRow> = Vec::with_capacity(tasks.len());
        for group_rows in nested_rows {
            all_rows.extend(group_rows);
        }
        let mut seq_backups: BTreeMap<String, Option<SessionEntry>> = BTreeMap::new();
        let mut seq_failed_sids: BTreeSet<String> = BTreeSet::new();
        let mut seq_rows_by_sid: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for task in &sequential_tasks {
            let task_sid_opt: Option<&str> = task.session_id();
            if atomic_per_session
                && let Some(sid) = task_sid_opt
                && seq_failed_sids.contains(sid)
            {
                all_rows.push(dispatch::ParallelTaskRow {
                    index: task.get_index(),
                    id: task.get_id().clone(),
                    tool: task.get_tool().clone(),
                    session_id: Some(sid.to_string()),
                    ok: false,
                    revision: 0,
                    result: Value::Null,
                    error: Some(ERR_LANE_ROLLED_BACK.to_string()),
                    rolled_back: true,
                    elapsed_ms: 0.0,
                });
                continue;
            }
            let cancelled: bool = cancel_flag
                .as_ref()
                .is_some_and(|f: &Arc<AtomicBool>| f.load(Ordering::SeqCst));
            if cancelled || (fail_fast && ctx.get_fail_flag().load(Ordering::SeqCst)) {
                let row_idx: usize = all_rows.len();
                all_rows.push(dispatch::ParallelTaskRow {
                    index: task.get_index(),
                    id: task.get_id().clone(),
                    tool: task.get_tool().clone(),
                    session_id: task_sid_opt.map(str::to_string),
                    ok: false,
                    revision: 0,
                    result: Value::Null,
                    error: Some(ERR_JOB_CANCELLED.to_string()),
                    rolled_back: false,
                    elapsed_ms: 0.0,
                });
                if atomic_per_session && let Some(sid) = task_sid_opt {
                    seq_rows_by_sid
                        .entry(sid.to_string())
                        .or_default()
                        .push(row_idx);
                    seq_failed_sids.insert(sid.to_string());
                    if let Some(backup) = seq_backups.remove(sid) {
                        self.restore_session_snapshot(sid, backup);
                    }
                    if let Some(indices) = seq_rows_by_sid.get(sid) {
                        for &ridx in indices {
                            all_rows[ridx].set_rolled_back(true);
                        }
                    }
                }
                continue;
            }
            if atomic_per_session
                && let Some(sid) = task_sid_opt
                && !seq_backups.contains_key(sid)
            {
                let mutates: bool = task.recipe().is_some()
                    || !ToolCatalog::annotations_for(task.get_tool()).get_read_only_hint();
                if mutates {
                    let snap: Option<SessionEntry> = self
                        .get_session_arc(sid)
                        .and_then(|arc: SessionArc| read_lock_unpoisoned(&arc).as_ref().cloned());
                    seq_backups.insert(sid.to_string(), snap);
                }
            }
            let t0: BenchTimer = bench_start();
            let resp: AgentResponse =
                self.execute_sequential_task_on_hub(task, cancel_flag.clone());
            let elapsed: f64 = bench_elapsed_ms(t0);
            if !resp.get_ok() && fail_fast {
                ctx.get_fail_flag().store(true, Ordering::SeqCst);
            }
            let row_idx: usize = all_rows.len();
            all_rows.push(dispatch::ParallelTaskRow {
                index: task.get_index(),
                id: task.get_id().clone(),
                tool: task.get_tool().clone(),
                session_id: resp
                    .session_id()
                    .map(str::to_string)
                    .or_else(|| task_sid_opt.map(str::to_string)),
                ok: resp.get_ok(),
                revision: resp.get_revision(),
                result: resp.get_result().clone(),
                error: resp.error().map(str::to_string),
                rolled_back: false,
                elapsed_ms: elapsed,
            });
            if let Some(sid) = task_sid_opt {
                seq_rows_by_sid
                    .entry(sid.to_string())
                    .or_default()
                    .push(row_idx);
                if !resp.get_ok() && atomic_per_session {
                    seq_failed_sids.insert(sid.to_string());
                    if let Some(backup) = seq_backups.remove(sid) {
                        self.restore_session_snapshot(sid, backup);
                    }
                    if let Some(indices) = seq_rows_by_sid.get(sid) {
                        for &ridx in indices {
                            all_rows[ridx].set_rolled_back(true);
                        }
                    }
                }
            }
        }
        all_rows.sort_by_key(|r: &dispatch::ParallelTaskRow| r.get_index());
        let wall_ms: f64 = bench_elapsed_ms(wall_start);
        let peak_par: usize = ctx.get_max_par_ctr().load(Ordering::SeqCst).max(1);
        if fail_fast
            && let Some(first_fail) = all_rows
                .iter()
                .find(|r: &&dispatch::ParallelTaskRow| !r.get_ok())
        {
            return Err(first_fail
                .error()
                .unwrap_or(dispatch::ERR_INVALID_ARG)
                .to_string());
        }
        let out: Value = dispatch::format_parallel_execute_result(
            &all_rows,
            concurrency,
            wall_ms,
            peak_par,
            mapped_sessions,
        );
        Ok((None, 0, out))
    }

    /// Executes one sequentially-ordered task (regular tool or recipe plan + pipeline) against [`ConcurrentAgentHub`].
    ///
    /// # Arguments
    /// - `&dispatch::ParsedParallelTask` - Parsed task descriptor.
    /// - `Option<Arc<AtomicBool>>` - Optional cooperative job cancellation flag.
    ///
    /// # Returns
    /// `AgentResponse` - Resulting execution envelope.
    fn execute_sequential_task_on_hub(
        &self,
        task: &dispatch::ParsedParallelTask,
        cancel_flag: Option<Arc<AtomicBool>>,
    ) -> AgentResponse {
        if let Some(recipe_name) = task.recipe() {
            let mut plan_args: Map<String, Value> = Map::new();
            plan_args.insert(
                dispatch::KP_GOAL.to_string(),
                Value::String(recipe_name.to_string()),
            );
            plan_args.insert(
                dispatch::KP_INTENSITY.to_string(),
                Value::from(task.get_recipe_intensity()),
            );
            plan_args.insert(dispatch::KP_VALIDATE.to_string(), Value::Bool(true));
            let (_, plan_resp): (Vec<String>, AgentResponse) = self.call_internal(
                AgentRequest::new(
                    TOOL_AGENT_PLAN_RECIPE.to_string(),
                    task.session_id().map(str::to_string),
                    Value::Object(plan_args),
                ),
                None,
                cancel_flag.clone(),
            );
            if !plan_resp.get_ok() {
                return plan_resp;
            }
            let steps_val: Value = plan_resp
                .get_result()
                .get(KEY_STEPS)
                .cloned()
                .unwrap_or_else(|| Value::Array(Vec::new()));
            let mut pipe_args: Map<String, Value> = Map::new();
            pipe_args.insert(KEY_STEPS.to_string(), steps_val);
            let (_, pipe_resp): (Vec<String>, AgentResponse) = self.call_internal(
                AgentRequest::new(
                    TOOL_PIPELINE_RUN.to_string(),
                    task.session_id().map(str::to_string),
                    Value::Object(pipe_args),
                ),
                None,
                cancel_flag,
            );
            return pipe_resp;
        }
        let (_, resp): (Vec<String>, AgentResponse) = self.call_internal(
            AgentRequest::new(
                task.get_tool().clone(),
                task.session_id().map(str::to_string),
                task.get_args().clone(),
            ),
            None,
            cancel_flag,
        );
        resp
    }

    /// Restores a single session slot on [`ConcurrentAgentHub`] from a pre-mutation snapshot during sequential rollback.
    ///
    /// # Arguments
    /// - `&str` - Session identifier to roll back.
    /// - `Option<SessionEntry>` - Pre-mutation snapshot (`None` removes a newly created session).
    fn restore_session_snapshot(&self, sid: &str, snapshot: Option<SessionEntry>) {
        match snapshot {
            Some(orig) => {
                if let Some(arc) = self.get_session_arc(sid) {
                    *write_lock_unpoisoned(&arc) = Some(orig);
                } else {
                    write_lock_unpoisoned(self.get_inner().get_sessions())
                        .insert(sid.to_string(), Arc::new(RwLock::new(Some(orig))));
                }
            }
            None => {
                if let Some(arc) =
                    write_lock_unpoisoned(self.get_inner().get_sessions()).remove(sid)
                {
                    let _: Option<SessionEntry> = write_lock_unpoisoned(&arc).take();
                }
            }
        }
        mutex_lock_unpoisoned(self.get_inner().get_cache()).evict_session(sid);
    }

    /// Executes one isolated per-session parallel lane on [`ConcurrentAgentHub`].
    ///
    /// # Arguments
    /// - `(String, Vec<dispatch::ParsedParallelTask>)` - Single-session lane ID and ordered tasks.
    /// - `&HubParallelCtx` - Shared lane configuration and atomic concurrency counters.
    ///
    /// # Returns
    /// `Vec<dispatch::ParallelTaskRow>` - Ordered execution rows for this lane.
    fn execute_hub_parallel_lane(
        &self,
        lane: (String, Vec<dispatch::ParsedParallelTask>),
        ctx: &HubParallelCtx,
    ) -> Vec<dispatch::ParallelTaskRow> {
        let (lane_sid, group): (String, Vec<dispatch::ParsedParallelTask>) = lane;
        let cur: usize = ctx.get_active_ctr().fetch_add(1, Ordering::SeqCst) + 1;
        let _: usize = ctx.get_max_par_ctr().fetch_max(cur, Ordering::SeqCst);
        let fail_fast: bool = ctx.get_fail_fast();
        let atomic_per_session: bool = ctx.get_atomic_per_session();
        let cancel_flag: Option<Arc<AtomicBool>> = ctx.cancel_flag();
        let mut rows: Vec<dispatch::ParallelTaskRow> = Vec::with_capacity(group.len());
        let Some(arc) = self.get_session_arc(&lane_sid) else {
            for task in &group {
                rows.push(dispatch::ParallelTaskRow {
                    index: task.get_index(),
                    id: task.get_id().clone(),
                    tool: task.get_tool().clone(),
                    session_id: Some(lane_sid.clone()),
                    ok: false,
                    revision: 0,
                    result: Value::Null,
                    error: Some(ERR_NO_SESSION.to_string()),
                    rolled_back: false,
                    elapsed_ms: 0.0,
                });
            }
            let _: usize = ctx.get_active_ctr().fetch_sub(1, Ordering::SeqCst);
            return rows;
        };
        let all_ro: bool = group.iter().all(|t: &dispatch::ParsedParallelTask| {
            t.recipe().is_none() && ToolCatalog::annotations_for(t.get_tool()).get_read_only_hint()
        });
        if all_ro {
            let Some(cloned_entry) = read_lock_unpoisoned(&arc).as_ref().cloned() else {
                for task in &group {
                    rows.push(dispatch::ParallelTaskRow {
                        index: task.get_index(),
                        id: task.get_id().clone(),
                        tool: task.get_tool().clone(),
                        session_id: Some(lane_sid.clone()),
                        ok: false,
                        revision: 0,
                        result: Value::Null,
                        error: Some(ERR_NO_SESSION.to_string()),
                        rolled_back: false,
                        elapsed_ms: 0.0,
                    });
                }
                let _: usize = ctx.get_active_ctr().fetch_sub(1, Ordering::SeqCst);
                return rows;
            };
            let mut worker: AgentEngine = self.build_ephemeral_engine(None, cancel_flag.clone());
            worker
                .get_mut_sessions()
                .insert(lane_sid.clone(), cloned_entry);
            worker.set_active_session(Some(lane_sid.clone()));
            for task in &group {
                let cancelled: bool = cancel_flag
                    .as_ref()
                    .is_some_and(|f: &Arc<AtomicBool>| f.load(Ordering::SeqCst));
                if cancelled || (fail_fast && ctx.get_fail_flag().load(Ordering::SeqCst)) {
                    rows.push(dispatch::ParallelTaskRow {
                        index: task.get_index(),
                        id: task.get_id().clone(),
                        tool: task.get_tool().clone(),
                        session_id: Some(lane_sid.clone()),
                        ok: false,
                        revision: 0,
                        result: Value::Null,
                        error: Some(ERR_JOB_CANCELLED.to_string()),
                        rolled_back: false,
                        elapsed_ms: 0.0,
                    });
                    continue;
                }
                let t0: BenchTimer = bench_start();
                let resp: AgentResponse =
                    dispatch::execute_single_task_on_engine(&mut worker, task);
                let elapsed: f64 = bench_elapsed_ms(t0);
                if !resp.get_ok() && fail_fast {
                    ctx.get_fail_flag().store(true, Ordering::SeqCst);
                }
                rows.push(dispatch::ParallelTaskRow {
                    index: task.get_index(),
                    id: task.get_id().clone(),
                    tool: task.get_tool().clone(),
                    session_id: Some(lane_sid.clone()),
                    ok: resp.get_ok(),
                    revision: resp.get_revision(),
                    result: resp.get_result().clone(),
                    error: resp.error().map(str::to_string),
                    rolled_back: false,
                    elapsed_ms: elapsed,
                });
            }
            let _: usize = ctx.get_active_ctr().fetch_sub(1, Ordering::SeqCst);
            return rows;
        }
        let aux_sessions: BTreeMap<String, SessionEntry> = {
            let mut write_guard: RwLockWriteGuard<'_, Option<SessionEntry>> =
                write_lock_unpoisoned(&arc);
            let Some(owned_entry) = write_guard.take() else {
                for task in &group {
                    rows.push(dispatch::ParallelTaskRow {
                        index: task.get_index(),
                        id: task.get_id().clone(),
                        tool: task.get_tool().clone(),
                        session_id: Some(lane_sid.clone()),
                        ok: false,
                        revision: 0,
                        result: Value::Null,
                        error: Some(ERR_NO_SESSION.to_string()),
                        rolled_back: false,
                        elapsed_ms: 0.0,
                    });
                }
                let _: usize = ctx.get_active_ctr().fetch_sub(1, Ordering::SeqCst);
                return rows;
            };
            let backup: Option<SessionEntry> = if atomic_per_session {
                Some(owned_entry.clone())
            } else {
                None
            };
            let mut worker: AgentEngine = self.build_ephemeral_engine(None, cancel_flag.clone());
            worker
                .get_mut_sessions()
                .insert(lane_sid.clone(), owned_entry);
            worker.set_active_session(Some(lane_sid.clone()));
            let mut restore_guard: SessionRestoreGuard<'_> = SessionRestoreGuard {
                guard: write_guard,
                engine: worker,
                sid: lane_sid.clone(),
                restored: false,
            };
            let mut lane_failed: bool = false;
            for (pos, task) in group.iter().enumerate() {
                let cancelled: bool = cancel_flag
                    .as_ref()
                    .is_some_and(|f: &Arc<AtomicBool>| f.load(Ordering::SeqCst));
                if cancelled || (fail_fast && ctx.get_fail_flag().load(Ordering::SeqCst)) {
                    lane_failed = true;
                    rows.push(dispatch::ParallelTaskRow {
                        index: task.get_index(),
                        id: task.get_id().clone(),
                        tool: task.get_tool().clone(),
                        session_id: Some(lane_sid.clone()),
                        ok: false,
                        revision: 0,
                        result: Value::Null,
                        error: Some(ERR_JOB_CANCELLED.to_string()),
                        rolled_back: false,
                        elapsed_ms: 0.0,
                    });
                    if atomic_per_session {
                        for rem_task in &group[pos + 1..] {
                            rows.push(dispatch::ParallelTaskRow {
                                index: rem_task.get_index(),
                                id: rem_task.get_id().clone(),
                                tool: rem_task.get_tool().clone(),
                                session_id: Some(lane_sid.clone()),
                                ok: false,
                                revision: 0,
                                result: Value::Null,
                                error: Some(ERR_LANE_ROLLED_BACK.to_string()),
                                rolled_back: true,
                                elapsed_ms: 0.0,
                            });
                        }
                        break;
                    }
                    continue;
                }
                let t0: BenchTimer = bench_start();
                let resp: AgentResponse =
                    dispatch::execute_single_task_on_engine(&mut restore_guard.engine, task);
                let elapsed: f64 = bench_elapsed_ms(t0);
                if !resp.get_ok() {
                    lane_failed = true;
                    if fail_fast {
                        ctx.get_fail_flag().store(true, Ordering::SeqCst);
                    }
                }
                rows.push(dispatch::ParallelTaskRow {
                    index: task.get_index(),
                    id: task.get_id().clone(),
                    tool: task.get_tool().clone(),
                    session_id: resp
                        .session_id()
                        .map(str::to_string)
                        .or_else(|| Some(lane_sid.clone())),
                    ok: resp.get_ok(),
                    revision: resp.get_revision(),
                    result: resp.get_result().clone(),
                    error: resp.error().map(str::to_string),
                    rolled_back: false,
                    elapsed_ms: elapsed,
                });
                if lane_failed && atomic_per_session {
                    for rem_task in &group[pos + 1..] {
                        rows.push(dispatch::ParallelTaskRow {
                            index: rem_task.get_index(),
                            id: rem_task.get_id().clone(),
                            tool: rem_task.get_tool().clone(),
                            session_id: Some(lane_sid.clone()),
                            ok: false,
                            revision: 0,
                            result: Value::Null,
                            error: Some(ERR_LANE_ROLLED_BACK.to_string()),
                            rolled_back: true,
                            elapsed_ms: 0.0,
                        });
                    }
                    break;
                }
            }
            if lane_failed && atomic_per_session {
                for row in &mut rows {
                    row.set_rolled_back(true);
                }
                if let Some(orig) = backup {
                    *restore_guard.guard = Some(orig);
                    restore_guard.restored = true;
                }
                BTreeMap::new()
            } else {
                if let Some(updated) = restore_guard.engine.get_mut_sessions().remove(&lane_sid) {
                    *restore_guard.guard = Some(updated);
                    restore_guard.restored = true;
                }
                restore_guard.engine.get_sessions().clone()
            }
        };
        mutex_lock_unpoisoned(self.get_inner().get_cache()).evict_session(&lane_sid);
        if !aux_sessions.is_empty() {
            let entries: Vec<(String, SessionEntry)> = aux_sessions.into_iter().collect();
            let _: Result<(), String> = self.insert_sessions_checked(entries);
        }
        let _: usize = ctx.get_active_ctr().fetch_sub(1, Ordering::SeqCst);
        rows
    }

    /// Executes `workspace.open_many` decoding all files in parallel lock-free, then inserting atomically under budget check.
    ///
    /// # Arguments
    /// - `&Value` - Arguments (`files`, optional `concurrency`, `continue_on_error`).
    ///
    /// # Returns
    /// `Result<(Option<String>, u64, Value), String>` - Opened session IDs and timing report.
    fn hub_workspace_open_many(
        &self,
        args: &Value,
    ) -> Result<(Option<String>, u64, Value), String> {
        let files: &Vec<Value> = args
            .get(dispatch::KP_FILES)
            .and_then(Value::as_array)
            .ok_or_else(|| dispatch::ERR_WORKSPACE_NO_FILES.to_string())?;
        let default_conc: u32 = (files.len().clamp(1, 8)) as u32;
        let concurrency: usize =
            dispatch::opt_u32(args, dispatch::K_CONCURRENCY, default_conc).clamp(1, 32) as usize;
        let continue_on_error: bool =
            dispatch::opt_bool(args, dispatch::K_CONTINUE_ON_ERROR, false);
        let sandbox_cfg: AgentSandboxConfig = self.sandbox_config();
        let wall_start: BenchTimer = bench_start();
        let decoded_list: Vec<Result<dispatch::DecodedWorkspaceFile, String>> =
            dispatch::decode_workspace_files_parallel(&sandbox_cfg, files, concurrency)?;
        let mut ready: Vec<(String, dispatch::DecodedWorkspaceFile)> = Vec::new();
        let mut errors: BTreeMap<usize, (String, String)> = BTreeMap::new();
        for (idx, res) in decoded_list.into_iter().enumerate() {
            match res {
                Ok(dec) => {
                    let prefix: &str = if dec.get_kind() == dispatch::KP_VIDEO {
                        PREFIX_VIDEO_SESSION
                    } else {
                        PREFIX_PHOTO_SESSION
                    };
                    let sid: String = dec
                        .requested_sid()
                        .map(str::to_string)
                        .unwrap_or_else(|| self.allocate_session_id(prefix));
                    ready.push((sid, dec));
                }
                Err(err) => {
                    if !continue_on_error {
                        return Err(err);
                    }
                    let p: String = files[idx]
                        .get(dispatch::K_PATH)
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    errors.insert(idx, (p, err));
                }
            }
        }
        let mut item_rows: BTreeMap<usize, Value> = BTreeMap::new();
        let mut opened_sids: Vec<Value> = Vec::with_capacity(ready.len());
        let mut last_sid: Option<String> = None;
        let mut to_insert: Vec<(String, SessionEntry)> = Vec::with_capacity(ready.len());
        for (sid, dec) in ready {
            let idx: usize = dec.get_index();
            let path: String = dec.get_path().clone();
            let kind: String = dec.get_kind().clone();
            let raw_mode: Option<String> = dec.raw_mode().map(str::to_string);
            let est_bytes: usize = dec.get_estimated_bytes();
            let entry: SessionEntry = SessionEntry {
                id: sid.clone(),
                payload: dec.payload,
                revision: 0,
                saved_revision: 0,
                source_path: Some(path.clone()),
                checkpoints: BTreeMap::new(),
            };
            to_insert.push((sid.clone(), entry));
            last_sid = Some(sid.clone());
            opened_sids.push(Value::String(sid.clone()));
            let mut row: Map<String, Value> = Map::new();
            row.insert(KEY_INDEX_FIELD.to_string(), Value::from(idx));
            row.insert(KEY_SESSION_ID.to_string(), Value::String(sid));
            row.insert(dispatch::K_PATH.to_string(), Value::String(path));
            row.insert(dispatch::K_KIND.to_string(), Value::String(kind));
            row.insert(
                dispatch::KP_ESTIMATED_BYTES.to_string(),
                Value::from(est_bytes),
            );
            row.insert(KEY_STEP_OK.to_string(), Value::Bool(true));
            if let Some(rm) = raw_mode {
                row.insert(dispatch::KP_RAW_MODE.to_string(), Value::String(rm));
            }
            item_rows.insert(idx, Value::Object(row));
        }
        self.insert_sessions_checked(to_insert)?;
        if last_sid.is_some() {
            self.set_active_session(last_sid.clone());
        }
        let failed: usize = errors.len();
        for (idx, (path, err)) in errors {
            let mut row: Map<String, Value> = Map::new();
            row.insert(KEY_INDEX_FIELD.to_string(), Value::from(idx));
            row.insert(dispatch::K_PATH.to_string(), Value::String(path));
            row.insert(KEY_STEP_OK.to_string(), Value::Bool(false));
            row.insert(dispatch::K_ERROR.to_string(), Value::String(err));
            item_rows.insert(idx, Value::Object(row));
        }
        let wall_ms: f64 = bench_elapsed_ms(wall_start);
        let succeeded: usize = opened_sids.len();
        let items_vec: Vec<Value> = item_rows.into_values().collect();
        let mut out: Map<String, Value> = Map::new();
        out.insert(dispatch::K_TOTAL.to_string(), Value::from(files.len()));
        out.insert(dispatch::K_SUCCEEDED.to_string(), Value::from(succeeded));
        out.insert(dispatch::K_FAILED.to_string(), Value::from(failed));
        out.insert(
            dispatch::K_CONCURRENCY.to_string(),
            Value::from(concurrency),
        );
        out.insert(dispatch::KP_WALL_MS.to_string(), Value::from(wall_ms));
        out.insert(
            dispatch::KP_SESSION_IDS.to_string(),
            Value::Array(opened_sids),
        );
        out.insert(dispatch::KP_ITEMS.to_string(), Value::Array(items_vec));
        Ok((last_sid, 0, Value::Object(out)))
    }

    /// Executes `workspace.list_projects` using per-session shared read locks in canonical order.
    ///
    /// # Arguments
    /// - `&Value` - Optional `{kind}` filter.
    ///
    /// # Returns
    /// `(Option<String>, u64, Value)` - Workspace project inventory JSON.
    fn hub_workspace_list_projects(&self, args: &Value) -> (Option<String>, u64, Value) {
        let filter_kind: &str =
            dispatch::opt_str(args, dispatch::K_KIND).unwrap_or(dispatch::KP_ALL);
        let handles: Vec<(String, SessionArc)> = self.snapshot_session_handles();
        let mut projects: Vec<Value> = Vec::new();
        let mut photo_count: usize = 0;
        let mut video_count: usize = 0;
        let mut total_bytes: usize = 0;
        for (_, arc) in handles {
            let guard: RwLockReadGuard<'_, Option<SessionEntry>> = read_lock_unpoisoned(&arc);
            let Some(entry) = guard.as_ref() else {
                continue;
            };
            let is_photo: bool = matches!(entry.get_payload(), SessionPayload::Photo(_));
            let keep: bool = match filter_kind {
                dispatch::KP_PHOTO => is_photo,
                dispatch::KP_VIDEO => !is_photo,
                _ => true,
            };
            if !keep {
                continue;
            }
            if is_photo {
                photo_count += 1;
            } else {
                video_count += 1;
            }
            let active_jobs: usize = self.active_job_count_for_session(entry.get_id());
            let row: Value = dispatch::format_project_row(entry, active_jobs);
            total_bytes = total_bytes
                .saturating_add(row[dispatch::KP_ESTIMATED_BYTES].as_u64().unwrap_or(0) as usize);
            projects.push(row);
        }
        let active: Option<String> = self.active_session();
        let mut out: Map<String, Value> = Map::new();
        out.insert(dispatch::KP_COUNT.to_string(), Value::from(projects.len()));
        out.insert(
            dispatch::KP_PHOTO_COUNT.to_string(),
            Value::from(photo_count),
        );
        out.insert(
            dispatch::KP_VIDEO_COUNT.to_string(),
            Value::from(video_count),
        );
        out.insert(
            dispatch::KP_ACTIVE_SESSION.to_string(),
            active.clone().map_or(Value::Null, Value::String),
        );
        out.insert(
            dispatch::KP_TOTAL_EST_BYTES.to_string(),
            Value::from(total_bytes),
        );
        out.insert(dispatch::KP_PROJECTS.to_string(), Value::Array(projects));
        (active, 0, Value::Object(out))
    }

    /// Executes `workspace.memory_stats` aggregating per-project footprints and hub caches.
    ///
    /// # Returns
    /// `(Option<String>, u64, Value)` - Memory telemetry payload.
    fn hub_workspace_memory_stats(&self) -> (Option<String>, u64, Value) {
        let handles: Vec<(String, SessionArc)> = self.snapshot_session_handles();
        let mut per_project: Vec<(String, String, usize, usize, u64)> =
            Vec::with_capacity(handles.len());
        for (_, arc) in handles {
            let guard: RwLockReadGuard<'_, Option<SessionEntry>> = read_lock_unpoisoned(&arc);
            let Some(entry) = guard.as_ref() else {
                continue;
            };
            let kind: String = match entry.get_payload() {
                SessionPayload::Photo(_) => dispatch::KP_PHOTO.to_string(),
                SessionPayload::Video(_) => dispatch::KP_VIDEO.to_string(),
            };
            let p_bytes: usize = sandbox::estimate_payload_bytes(entry.get_payload());
            let c_bytes: usize = entry.get_checkpoints().values().fold(
                0_usize,
                |acc: usize, cp: &SessionCheckpoint| {
                    acc.saturating_add(sandbox::estimate_payload_bytes(cp.get_payload()))
                },
            );
            per_project.push((
                entry.get_id().clone(),
                kind,
                p_bytes,
                c_bytes,
                entry.get_revision(),
            ));
        }
        let (prev_bytes, prev_len, sc_len, png_len): (usize, usize, usize, usize) = {
            let c: MutexGuard<'_, HubCacheState> =
                mutex_lock_unpoisoned(self.get_inner().get_cache());
            (
                c.get_preview_cache_bytes(),
                c.get_preview_cache().len(),
                c.get_scopes_cache().len(),
                c.get_scopes_png_cache().len(),
            )
        };
        let sandbox_cfg: AgentSandboxConfig = self.sandbox_config();
        let out: Value = dispatch::build_memory_stats_value(
            &per_project,
            prev_bytes,
            prev_len,
            sc_len,
            png_len,
            &sandbox_cfg,
            self.active_job_count(),
        );
        (self.active_session(), 0, out)
    }

    /// Executes `workspace.transfer_layer` with deadlock-free canonical lexicographical lock ordering.
    ///
    /// # Arguments
    /// - `Option<&str>` - Optional fallback target session ID.
    /// - `&Value` - Transfer arguments.
    ///
    /// # Returns
    /// `Result<(Option<String>, u64, Value), String>` - Target revision and transfer summary.
    fn hub_workspace_transfer_layer(
        &self,
        sid: Option<&str>,
        args: &Value,
    ) -> Result<(Option<String>, u64, Value), String> {
        let src_sid: String = dispatch::req_str(args, dispatch::K_SOURCE_SESSION_ID)?.to_string();
        let dst_sid: String = dispatch::opt_str(args, dispatch::K_TARGET_SESSION_ID)
            .or(sid)
            .map(str::to_string)
            .or_else(|| self.active_session())
            .ok_or_else(|| ERR_NO_SESSION.to_string())?;
        let dst_extra_bytes: usize = {
            let dst_arc_check: SessionArc = self
                .get_session_arc(&dst_sid)
                .ok_or_else(|| ERR_NO_SESSION.to_string())?;
            let g: RwLockReadGuard<'_, Option<SessionEntry>> = read_lock_unpoisoned(&dst_arc_check);
            let dst_entry: &SessionEntry = g.as_ref().ok_or_else(|| ERR_NO_SESSION.to_string())?;
            match dst_entry.get_payload() {
                SessionPayload::Photo(doc) => {
                    let (w, h): (u32, u32) = doc.active_image().dimensions();
                    sandbox::estimate_image_bytes(w, h)
                }
                SessionPayload::Video(_) => return Err(ERR_NOT_PHOTO.to_string()),
            }
        };
        self.check_hub_extra_memory_budget(dst_extra_bytes)?;
        if src_sid == dst_sid {
            let arc: SessionArc = self
                .get_session_arc(&dst_sid)
                .ok_or_else(|| ERR_NO_SESSION.to_string())?;
            let mut guard: RwLockWriteGuard<'_, Option<SessionEntry>> = write_lock_unpoisoned(&arc);
            let entry_mut: &mut SessionEntry =
                guard.as_mut().ok_or_else(|| ERR_NO_SESSION.to_string())?;
            let src_clone: Document = match entry_mut.get_payload() {
                SessionPayload::Photo(doc) => doc.clone(),
                SessionPayload::Video(_) => return Err(ERR_NOT_PHOTO.to_string()),
            };
            let SessionPayload::Photo(dst_doc) = entry_mut.get_mut_payload() else {
                return Err(ERR_NOT_PHOTO.to_string());
            };
            let (src_idx, resampled, w, h, layers_v): (usize, bool, u32, u32, Value) =
                dispatch::transfer_layer_between_docs(&src_clone, dst_doc, args)?;
            let layer_count: usize = dst_doc.layers().len();
            let rev: u64 = entry_mut.bump_revision();
            drop(guard);
            mutex_lock_unpoisoned(self.get_inner().get_cache()).evict_session(&dst_sid);
            let mut out: Map<String, Value> = Map::new();
            out.insert(
                dispatch::K_SOURCE_SESSION_ID.to_string(),
                Value::String(src_sid),
            );
            out.insert(
                dispatch::K_TARGET_SESSION_ID.to_string(),
                Value::String(dst_sid.clone()),
            );
            out.insert(
                dispatch::KP_SOURCE_LAYER_INDEX.to_string(),
                Value::from(src_idx),
            );
            out.insert(dispatch::KP_RESAMPLED.to_string(), Value::Bool(resampled));
            out.insert(dispatch::K_WIDTH.to_string(), Value::from(w));
            out.insert(dispatch::K_HEIGHT.to_string(), Value::from(h));
            out.insert(
                dispatch::K_LAYER_COUNT.to_string(),
                Value::from(layer_count),
            );
            out.insert(dispatch::K_LAYERS.to_string(), layers_v);
            return Ok((Some(dst_sid), rev, Value::Object(out)));
        }
        let (src_arc, dst_arc): (SessionArc, SessionArc) = {
            let reg: RwLockReadGuard<'_, SessionRegistryMap> =
                read_lock_unpoisoned(self.get_inner().get_sessions());
            let s: SessionArc = reg
                .get(&src_sid)
                .map(Arc::clone)
                .ok_or_else(|| ERR_NO_SESSION.to_string())?;
            let d: SessionArc = reg
                .get(&dst_sid)
                .map(Arc::clone)
                .ok_or_else(|| ERR_NO_SESSION.to_string())?;
            (s, d)
        };
        let mut lock_specs: Vec<(String, SessionArc, bool)> = vec![
            (src_sid.clone(), src_arc, false),
            (dst_sid.clone(), dst_arc, true),
        ];
        lock_specs.sort_by(
            |a: &(String, SessionArc, bool), b: &(String, SessionArc, bool)| a.0.cmp(&b.0),
        );
        let (rev, out_val): (u64, Value) = {
            let mut guards: Vec<(String, OrderedSessionGuard<'_>)> =
                acquire_ordered_session_locks(&lock_specs);
            let (first_id, first_g): (String, OrderedSessionGuard<'_>) = guards.remove(0);
            let (_, second_g): (String, OrderedSessionGuard<'_>) = guards.remove(0);
            let (src_guard, mut dst_guard): (
                RwLockReadGuard<'_, Option<SessionEntry>>,
                RwLockWriteGuard<'_, Option<SessionEntry>>,
            ) = if first_id == src_sid {
                match (first_g, second_g) {
                    (OrderedSessionGuard::Read(s), OrderedSessionGuard::Write(d)) => (s, d),
                    _ => return Err(ERR_HUB_LOCK_POISONED.to_string()),
                }
            } else {
                match (second_g, first_g) {
                    (OrderedSessionGuard::Read(s), OrderedSessionGuard::Write(d)) => (s, d),
                    _ => return Err(ERR_HUB_LOCK_POISONED.to_string()),
                }
            };
            let src_entry: &SessionEntry = src_guard
                .as_ref()
                .ok_or_else(|| ERR_NO_SESSION.to_string())?;
            let dst_entry: &mut SessionEntry = dst_guard
                .as_mut()
                .ok_or_else(|| ERR_NO_SESSION.to_string())?;
            let SessionPayload::Photo(src_doc) = src_entry.get_payload() else {
                return Err(ERR_NOT_PHOTO.to_string());
            };
            let SessionPayload::Photo(dst_doc) = dst_entry.get_mut_payload() else {
                return Err(ERR_NOT_PHOTO.to_string());
            };
            let (src_idx, resampled, w, h, layers_v): (usize, bool, u32, u32, Value) =
                dispatch::transfer_layer_between_docs(src_doc, dst_doc, args)?;
            let layer_count: usize = dst_doc.layers().len();
            let rev: u64 = dst_entry.bump_revision();
            let mut out: Map<String, Value> = Map::new();
            out.insert(
                dispatch::K_SOURCE_SESSION_ID.to_string(),
                Value::String(src_sid),
            );
            out.insert(
                dispatch::K_TARGET_SESSION_ID.to_string(),
                Value::String(dst_sid.clone()),
            );
            out.insert(
                dispatch::KP_SOURCE_LAYER_INDEX.to_string(),
                Value::from(src_idx),
            );
            out.insert(dispatch::KP_RESAMPLED.to_string(), Value::Bool(resampled));
            out.insert(dispatch::K_WIDTH.to_string(), Value::from(w));
            out.insert(dispatch::K_HEIGHT.to_string(), Value::from(h));
            out.insert(
                dispatch::K_LAYER_COUNT.to_string(),
                Value::from(layer_count),
            );
            out.insert(dispatch::K_LAYERS.to_string(), layers_v);
            (rev, Value::Object(out))
        };
        mutex_lock_unpoisoned(self.get_inner().get_cache()).evict_session(&dst_sid);
        Ok((Some(dst_sid), rev, out_val))
    }

    /// Executes `workspace.transfer_grade` with deadlock-free canonical lexicographical lock ordering.
    ///
    /// # Arguments
    /// - `Option<&str>` - Optional fallback target session ID.
    /// - `&Value` - Grade transfer arguments.
    ///
    /// # Returns
    /// `Result<(Option<String>, u64, Value), String>` - Target revision and grade transfer summary.
    fn hub_workspace_transfer_grade(
        &self,
        sid: Option<&str>,
        args: &Value,
    ) -> Result<(Option<String>, u64, Value), String> {
        let src_sid: String = dispatch::req_str(args, dispatch::K_SOURCE_SESSION_ID)?.to_string();
        let dst_sid: String = dispatch::opt_str(args, dispatch::K_TARGET_SESSION_ID)
            .or(sid)
            .map(str::to_string)
            .or_else(|| self.active_session())
            .ok_or_else(|| ERR_NO_SESSION.to_string())?;
        if src_sid == dst_sid {
            let arc: SessionArc = self
                .get_session_arc(&dst_sid)
                .ok_or_else(|| ERR_NO_SESSION.to_string())?;
            let mut guard: RwLockWriteGuard<'_, Option<SessionEntry>> = write_lock_unpoisoned(&arc);
            let entry_mut: &mut SessionEntry =
                guard.as_mut().ok_or_else(|| ERR_NO_SESSION.to_string())?;
            let src_clone: SessionEntry = entry_mut.clone();
            let val: Value = dispatch::transfer_grade_between_entries(&src_clone, entry_mut, args)?;
            let rev: u64 = entry_mut.bump_revision();
            drop(guard);
            mutex_lock_unpoisoned(self.get_inner().get_cache()).evict_session(&dst_sid);
            return Ok((Some(dst_sid), rev, val));
        }
        let (src_arc, dst_arc): (SessionArc, SessionArc) = {
            let reg: RwLockReadGuard<'_, SessionRegistryMap> =
                read_lock_unpoisoned(self.get_inner().get_sessions());
            let s: SessionArc = reg
                .get(&src_sid)
                .map(Arc::clone)
                .ok_or_else(|| ERR_NO_SESSION.to_string())?;
            let d: SessionArc = reg
                .get(&dst_sid)
                .map(Arc::clone)
                .ok_or_else(|| ERR_NO_SESSION.to_string())?;
            (s, d)
        };
        let mut lock_specs: Vec<(String, SessionArc, bool)> = vec![
            (src_sid.clone(), src_arc, false),
            (dst_sid.clone(), dst_arc, true),
        ];
        lock_specs.sort_by(
            |a: &(String, SessionArc, bool), b: &(String, SessionArc, bool)| a.0.cmp(&b.0),
        );
        let (rev, val): (u64, Value) = {
            let mut guards: Vec<(String, OrderedSessionGuard<'_>)> =
                acquire_ordered_session_locks(&lock_specs);
            let (first_id, first_g): (String, OrderedSessionGuard<'_>) = guards.remove(0);
            let (_, second_g): (String, OrderedSessionGuard<'_>) = guards.remove(0);
            let (src_guard, mut dst_guard): (
                RwLockReadGuard<'_, Option<SessionEntry>>,
                RwLockWriteGuard<'_, Option<SessionEntry>>,
            ) = if first_id == src_sid {
                match (first_g, second_g) {
                    (OrderedSessionGuard::Read(s), OrderedSessionGuard::Write(d)) => (s, d),
                    _ => return Err(ERR_HUB_LOCK_POISONED.to_string()),
                }
            } else {
                match (second_g, first_g) {
                    (OrderedSessionGuard::Read(s), OrderedSessionGuard::Write(d)) => (s, d),
                    _ => return Err(ERR_HUB_LOCK_POISONED.to_string()),
                }
            };
            let src_entry: &SessionEntry = src_guard
                .as_ref()
                .ok_or_else(|| ERR_NO_SESSION.to_string())?;
            let dst_entry: &mut SessionEntry = dst_guard
                .as_mut()
                .ok_or_else(|| ERR_NO_SESSION.to_string())?;
            let res: Value = dispatch::transfer_grade_between_entries(src_entry, dst_entry, args)?;
            let rev: u64 = dst_entry.bump_revision();
            (rev, res)
        };
        mutex_lock_unpoisoned(self.get_inner().get_cache()).evict_session(&dst_sid);
        Ok((Some(dst_sid), rev, val))
    }

    /// Submits an asynchronous background job directly against this live [`ConcurrentAgentHub`] without blocking other projects.
    ///
    /// # Arguments
    /// - `Option<&str>` - Optional fallback session ID.
    /// - `&Value` - Arguments (`tool`, optional `session_id`, `args`, `label`).
    ///
    /// # Returns
    /// `Result<(Option<String>, u64, Value), String>` - Immediately returned job descriptor.
    fn hub_jobs_submit(
        &self,
        sid: Option<&str>,
        args: &Value,
    ) -> Result<(Option<String>, u64, Value), String> {
        let inner_tool: String = dispatch::req_str(args, KEY_TOOL)?.to_string();
        if inner_tool == TOOL_JOBS_SUBMIT || inner_tool == TOOL_JOBS_AWAIT {
            return Err(ERR_RECURSIVE_JOB.to_string());
        }
        let inner_args: Value = args
            .get(KEY_ARGS)
            .cloned()
            .unwrap_or_else(|| Value::Object(Map::new()));
        ToolCatalog::validate_args(&inner_tool, &inner_args)?;
        let sandbox_cfg: AgentSandboxConfig = self.sandbox_config();
        engine::validate_step_sandbox_paths(&sandbox_cfg, &inner_tool, &inner_args, 1)?;
        let target_sid: Option<String> = dispatch::opt_str(args, KEY_SESSION_ID)
            .or(sid)
            .or_else(|| inner_args.get(KEY_SESSION_ID).and_then(Value::as_str))
            .map(str::to_string);
        let label: String = dispatch::opt_str(args, HK_LABEL)
            .unwrap_or(&inner_tool)
            .to_string();
        let active_snap: Option<String> = self.active_session();
        let referenced: Vec<String> = collect_referenced_session_ids(
            &inner_tool,
            target_sid.as_deref(),
            &inner_args,
            active_snap.as_deref(),
        )
        .into_iter()
        .collect();
        let hub_clone: ConcurrentAgentHub = self.clone();
        let mgr: &Arc<JobManager> = self.get_inner().get_job_manager();
        let (job_id, _flag, async_mode): (String, Arc<AtomicBool>, bool) = JobManager::submit_job(
            mgr,
            inner_tool.clone(),
            label,
            referenced,
            move |cancel_flag: Arc<AtomicBool>| {
                let (_, resp): (Vec<String>, AgentResponse) = hub_clone.call_internal(
                    AgentRequest::new(inner_tool, target_sid, inner_args),
                    None,
                    Some(cancel_flag),
                );
                (resp, None, BTreeSet::new(), 0)
            },
        )?;
        let val: Value = mgr.format_submit_response(&job_id, async_mode)?;
        Ok((None, 0, val))
    }

    /// Reads status for one tracked hub background job.
    ///
    /// # Arguments
    /// - `&Value` - Arguments (`job_id`, optional `include_result`).
    ///
    /// # Returns
    /// `Result<(Option<String>, u64, Value), String>` - Job status summary.
    fn hub_jobs_status(&self, args: &Value) -> Result<(Option<String>, u64, Value), String> {
        let job_id: &str = dispatch::req_str(args, HK_JOB_ID)?;
        let include_result: bool = dispatch::opt_bool(args, HK_INCLUDE_RESULT, true);
        let val: Value = self
            .get_inner()
            .get_job_manager()
            .status_json(job_id, include_result)?;
        Ok((None, 0, val))
    }

    /// Awaits completion of a tracked hub background job with bounded condition-variable wait.
    ///
    /// # Arguments
    /// - `&Value` - Arguments (`job_id`, optional `timeout_ms`).
    ///
    /// # Returns
    /// `Result<(Option<String>, u64, Value), String>` - Final or timed-out status summary.
    fn hub_jobs_await(&self, args: &Value) -> Result<(Option<String>, u64, Value), String> {
        let job_id: &str = dispatch::req_str(args, HK_JOB_ID)?;
        let timeout_ms: u64 = args
            .get(HK_TIMEOUT_MS)
            .and_then(Value::as_u64)
            .unwrap_or(30_000)
            .min(600_000);
        let val: Value = self
            .get_inner()
            .get_job_manager()
            .await_job(job_id, timeout_ms)?;
        Ok((None, 0, val))
    }

    /// Cancels a tracked hub background job cooperatively via its atomic token.
    ///
    /// # Arguments
    /// - `&Value` - Arguments (`job_id`).
    ///
    /// # Returns
    /// `Result<(Option<String>, u64, Value), String>` - Cancellation status JSON.
    fn hub_jobs_cancel(&self, args: &Value) -> Result<(Option<String>, u64, Value), String> {
        let job_id: &str = dispatch::req_str(args, HK_JOB_ID)?;
        let val: Value = self.get_inner().get_job_manager().cancel_job(job_id)?;
        Ok((None, 0, val))
    }

    /// Lists tracked hub background jobs filtered by status.
    ///
    /// # Arguments
    /// - `&Value` - Optional `{status, limit}`.
    ///
    /// # Returns
    /// `(Option<String>, u64, Value)` - Filtered job list JSON.
    fn hub_jobs_list(&self, args: &Value) -> (Option<String>, u64, Value) {
        let filter: &str = dispatch::opt_str(args, HK_STATUS).unwrap_or(STATUS_ALL);
        let limit: usize = dispatch::opt_u32(args, HK_LIMIT, 50).clamp(1, 200) as usize;
        let val: Value = self.get_inner().get_job_manager().list_jobs(filter, limit);
        (None, 0, val)
    }

    /// Records a cancelled MCP JSON-RPC request ID on the hub.
    ///
    /// # Arguments
    /// - `String` - Canonical request ID key.
    pub(crate) fn cancel_mcp_request(&self, key: String) {
        mutex_lock_unpoisoned(self.get_inner().get_cancelled_requests()).insert(key);
    }

    /// Consumes and returns whether an MCP request ID was cancelled.
    ///
    /// # Arguments
    /// - `&str` - Canonical request ID key.
    ///
    /// # Returns
    /// `bool` - `true` if previously cancelled.
    pub(crate) fn take_cancelled_mcp_request(&self, key: &str) -> bool {
        mutex_lock_unpoisoned(self.get_inner().get_cancelled_requests()).remove(key)
    }

    /// Renders a Base64 PNG scopes chart for one session under its shared per-session read lock.
    ///
    /// # Arguments
    /// - `&str` - Target session identifier.
    ///
    /// # Returns
    /// `Result<String, String>` - Base64-encoded PNG scopes image.
    pub(crate) fn render_scopes_png_base64(&self, sid: &str) -> Result<String, String> {
        let arc: SessionArc = self
            .get_session_arc(sid)
            .ok_or_else(|| ERR_NO_SESSION.to_string())?;
        let cloned: SessionEntry = read_lock_unpoisoned(&arc)
            .as_ref()
            .ok_or_else(|| ERR_NO_SESSION.to_string())?
            .clone();
        let mut eng: AgentEngine = self.build_ephemeral_engine(None, None);
        mutex_lock_unpoisoned(self.get_inner().get_cache()).hydrate_engine(&mut eng);
        eng.get_mut_sessions().insert(sid.to_string(), cloned);
        eng.set_active_session(Some(sid.to_string()));
        let res: Result<String, String> = dispatch::render_session_scopes_png_base64(&mut eng, sid);
        if res.is_ok() {
            mutex_lock_unpoisoned(self.get_inner().get_cache()).absorb_from_engine(&eng);
        }
        res
    }

    /// Builds a lightweight metadata-only [`AgentEngine`] view for MCP `completion/complete` queries.
    ///
    /// # Returns
    /// `AgentEngine` - Engine populated with zero-pixel placeholder session keys, checkpoints, presets, macros, and shared job manager.
    pub(crate) fn build_completion_metadata_engine(&self) -> AgentEngine {
        let mut eng: AgentEngine = self.build_ephemeral_engine(None, None);
        let handles: Vec<(String, SessionArc)> = self.snapshot_session_handles();
        for (sid, arc) in handles {
            let guard: RwLockReadGuard<'_, Option<SessionEntry>> = read_lock_unpoisoned(&arc);
            let Some(entry) = guard.as_ref() else {
                continue;
            };
            let mut placeholder: SessionEntry = make_placeholder_entry(&sid);
            for cp_name in entry.get_checkpoints().keys() {
                placeholder.get_mut_checkpoints().insert(
                    cp_name.clone(),
                    SessionCheckpoint {
                        name: cp_name.clone(),
                        description: String::new(),
                        revision: 0,
                        payload: make_placeholder_entry(HK_PLACEHOLDER_SID).payload,
                    },
                );
            }
            eng.get_mut_sessions().insert(sid, placeholder);
        }
        eng
    }
}

/// Inherent optional-field accessor on [`HubParallelCtx`].
impl HubParallelCtx {
    /// Clones the optional cooperative job cancellation token.
    ///
    /// # Returns
    /// `Option<Arc<AtomicBool>>` - Cancellation token when running inside a background job.
    pub(crate) fn cancel_flag(&self) -> Option<Arc<AtomicBool>> {
        let Self { cancel_flag, .. } = self;
        cancel_flag.as_ref().map(Arc::clone)
    }
}

/// Inherent implementation of [`SharedMcpServer`].
impl SharedMcpServer {
    /// Processes a single JSON-RPC 2.0 MCP message or batch array line concurrently against [`ConcurrentAgentHub`].
    ///
    /// # Arguments
    /// - `&Arc<ConcurrentAgentHub>` - Shared thread-safe multi-project hub.
    /// - `&str` - Incoming JSON-RPC line (single object or batch array).
    ///
    /// # Returns
    /// `Option<String>` - Serialized JSON-RPC response line, or `None` for notifications.
    pub fn handle_line(hub: &Arc<ConcurrentAgentHub>, line: &str) -> Option<String> {
        let (_, reply): (Vec<String>, Option<String>) =
            Self::handle_line_with_notifications(hub, line);
        reply
    }

    /// Processes a single JSON-RPC 2.0 MCP message or batch array line, returning emitted notifications and reply.
    ///
    /// # Arguments
    /// - `&Arc<ConcurrentAgentHub>` - Shared thread-safe multi-project hub.
    /// - `&str` - Incoming JSON-RPC line (single object or batch array).
    ///
    /// # Returns
    /// `(Vec<String>, Option<String>)` - Outbound server notifications and optional serialized reply.
    pub fn handle_line_with_notifications(
        hub: &Arc<ConcurrentAgentHub>,
        line: &str,
    ) -> (Vec<String>, Option<String>) {
        let parsed: Value = match from_str(line) {
            Ok(v) => v,
            Err(_) => {
                return (
                    Vec::new(),
                    Some(protocol::rpc_error(
                        Value::Null,
                        protocol::ERR_RPC_PARSE_CODE,
                        protocol::ERR_JSON_PARSE,
                    )),
                );
            }
        };
        if let Value::Array(items) = parsed {
            return Self::handle_batch(hub, &items);
        }
        Self::handle_single_value(hub, &parsed)
    }

    /// Runs a blocking newline-delimited JSON-RPC 2.0 MCP server on stdin/stdout backed by [`ConcurrentAgentHub`].
    ///
    /// # Arguments
    /// - `&Arc<ConcurrentAgentHub>` - Shared concurrent hub serving requests.
    ///
    /// # Returns
    /// `Result<(), String>` - Clean EOF exit or I/O error.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn serve_stdio(hub: &Arc<ConcurrentAgentHub>) -> Result<(), String> {
        let input: Stdin = stdin();
        let mut output: Stdout = stdout();
        for line_res in input.lock().lines() {
            let line: String = line_res.map_err(|e: Error| e.to_string())?;
            if line.trim().is_empty() {
                continue;
            }
            let (notifs, reply_opt): (Vec<String>, Option<String>) =
                Self::handle_line_with_notifications(hub, &line);
            for notif in notifs {
                writeln!(output, "{notif}").map_err(|e: Error| e.to_string())?;
            }
            if let Some(reply) = reply_opt {
                writeln!(output, "{reply}").map_err(|e: Error| e.to_string())?;
            }
            output.flush().map_err(|e: Error| e.to_string())?;
        }
        Ok(())
    }

    /// Dispatches a JSON-RPC 2.0 batch array in parallel across disjoint sessions and read-only calls on [`ConcurrentAgentHub`].
    ///
    /// # Arguments
    /// - `&Arc<ConcurrentAgentHub>` - Shared concurrent hub.
    /// - `&[Value]` - Ordered batch request elements.
    ///
    /// # Returns
    /// `(Vec<String>, Option<String>)` - Combined notifications and optional ordered JSON array reply.
    fn handle_batch(
        hub: &Arc<ConcurrentAgentHub>,
        items: &[Value],
    ) -> (Vec<String>, Option<String>) {
        if items.is_empty() {
            return (
                Vec::new(),
                Some(protocol::rpc_error(
                    Value::Null,
                    protocol::ERR_RPC_INVALID_REQ_CODE,
                    ERR_EMPTY_BATCH_RPC,
                )),
            );
        }
        let mut mutated_sids: BTreeSet<String> = BTreeSet::new();
        let mut has_global_order_dep: bool = false;
        let mut has_global_metadata_read: bool = false;
        for item in items {
            if !item.is_object() {
                continue;
            }
            let method: &str = item.get(HK_METHOD).and_then(Value::as_str).unwrap_or("");
            if method == protocol::METHOD_CANCELLED || method == protocol::METHOD_LOGGING_SET_LEVEL
            {
                has_global_order_dep = true;
                break;
            }
            if method == protocol::METHOD_RESOURCES_LIST
                || method == protocol::METHOD_COMPLETION_COMPLETE
            {
                has_global_metadata_read = true;
                continue;
            }
            if method == protocol::METHOD_TOOLS_CALL {
                let params: &Value = item.get(HK_PARAMS).unwrap_or(&Value::Null);
                let tool: &str = params.get(HK_NAME).and_then(Value::as_str).unwrap_or("");
                let args: Value = params
                    .get(HK_ARGUMENTS)
                    .cloned()
                    .unwrap_or_else(|| Value::Object(Map::new()));
                if tool_requires_hub_or_multi(tool, &args) {
                    has_global_order_dep = true;
                    break;
                }
                let Some(sid) = args.get(KEY_SESSION_ID).and_then(Value::as_str) else {
                    has_global_order_dep = true;
                    break;
                };
                if !ToolCatalog::annotations_for(tool).get_read_only_hint() {
                    mutated_sids.insert(sid.to_string());
                }
            }
        }
        if has_global_metadata_read && !mutated_sids.is_empty() {
            has_global_order_dep = true;
        }
        if has_global_order_dep || items.len() <= 1 {
            let mut ordered: Vec<(Vec<String>, Option<String>)> = Vec::with_capacity(items.len());
            for item in items {
                ordered.push(Self::handle_single_value(hub, item));
            }
            return protocol::collect_batch_replies(ordered);
        }
        let mut session_lanes: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        let mut independent_lanes: Vec<Vec<usize>> = Vec::new();
        for (idx, item) in items.iter().enumerate() {
            if !item.is_object() {
                independent_lanes.push(vec![idx]);
                continue;
            }
            let method: &str = item.get(HK_METHOD).and_then(Value::as_str).unwrap_or("");
            if method == protocol::METHOD_TOOLS_CALL {
                let params: &Value = item.get(HK_PARAMS).unwrap_or(&Value::Null);
                let tool: &str = params.get(HK_NAME).and_then(Value::as_str).unwrap_or("");
                let args: Value = params
                    .get(HK_ARGUMENTS)
                    .cloned()
                    .unwrap_or_else(|| Value::Object(Map::new()));
                let ro: bool = ToolCatalog::annotations_for(tool).get_read_only_hint();
                if let Some(sid) = args.get(KEY_SESSION_ID).and_then(Value::as_str) {
                    if !ro || mutated_sids.contains(sid) {
                        session_lanes.entry(sid.to_string()).or_default().push(idx);
                    } else {
                        independent_lanes.push(vec![idx]);
                    }
                } else {
                    independent_lanes.push(vec![idx]);
                }
            } else if method == protocol::METHOD_RESOURCES_READ {
                let uri: &str = item
                    .get(HK_PARAMS)
                    .and_then(|p: &Value| p.get(HK_URI))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if let Some(sid) = extract_resource_session_id(uri)
                    && mutated_sids.contains(sid)
                {
                    session_lanes.entry(sid.to_string()).or_default().push(idx);
                } else {
                    independent_lanes.push(vec![idx]);
                }
            } else {
                independent_lanes.push(vec![idx]);
            }
        }
        let mut all_lanes: Vec<Vec<usize>> =
            Vec::with_capacity(session_lanes.len() + independent_lanes.len());
        for indices in session_lanes.into_values() {
            all_lanes.push(indices);
        }
        all_lanes.extend(independent_lanes);
        let lane_outs: Vec<Vec<BatchItemReply>> = {
            #[cfg(not(target_arch = "wasm32"))]
            {
                all_lanes
                    .into_par_iter()
                    .map(|indices: Vec<usize>| Self::run_batch_lane(hub, items, indices))
                    .collect()
            }
            #[cfg(target_arch = "wasm32")]
            {
                all_lanes
                    .into_iter()
                    .map(|indices: Vec<usize>| Self::run_batch_lane(hub, items, indices))
                    .collect()
            }
        };
        let mut ordered: Vec<(Vec<String>, Option<String>)> = vec![(Vec::new(), None); items.len()];
        for lane in lane_outs {
            for (idx, ns, rep) in lane {
                ordered[idx] = (ns, rep);
            }
        }
        protocol::collect_batch_replies(ordered)
    }

    /// Executes one ordered subset of batch request indices against [`ConcurrentAgentHub`].
    ///
    /// # Arguments
    /// - `&Arc<ConcurrentAgentHub>` - Shared concurrent hub.
    /// - `&[Value]` - Full JSON-RPC batch slice.
    /// - `Vec<usize>` - Ordered batch indices assigned to this lane.
    ///
    /// # Returns
    /// `Vec<BatchItemReply>` - Indexed per-item notification lists and optional JSON-RPC replies.
    fn run_batch_lane(
        hub: &Arc<ConcurrentAgentHub>,
        items: &[Value],
        indices: Vec<usize>,
    ) -> Vec<BatchItemReply> {
        let mut res: Vec<BatchItemReply> = Vec::with_capacity(indices.len());
        for idx in indices {
            let (ns, rep): (Vec<String>, Option<String>) =
                Self::handle_single_value(hub, &items[idx]);
            res.push((idx, ns, rep));
        }
        res
    }

    /// Dispatches one parsed JSON-RPC 2.0 request object against [`ConcurrentAgentHub`].
    ///
    /// # Arguments
    /// - `&Arc<ConcurrentAgentHub>` - Shared concurrent hub.
    /// - `&Value` - Parsed JSON-RPC request value.
    ///
    /// # Returns
    /// `(Vec<String>, Option<String>)` - Outbound notifications and optional serialized reply.
    fn handle_single_value(
        hub: &Arc<ConcurrentAgentHub>,
        parsed: &Value,
    ) -> (Vec<String>, Option<String>) {
        if !parsed.is_object() {
            return (
                Vec::new(),
                Some(protocol::rpc_error(
                    Value::Null,
                    protocol::ERR_RPC_INVALID_REQ_CODE,
                    ERR_INVALID_BATCH_ELEM,
                )),
            );
        }
        let id: Option<Value> = parsed.get("id").cloned();
        let method: &str = parsed.get(HK_METHOD).and_then(Value::as_str).unwrap_or("");
        let params: Value = parsed.get(HK_PARAMS).cloned().unwrap_or(Value::Null);
        if method == protocol::METHOD_CANCELLED {
            if let Some(cancel_id) = params.get(HK_REQUEST_ID) {
                hub.cancel_mcp_request(protocol::canonical_id_key(cancel_id));
            }
            return (Vec::new(), None);
        }
        if id.is_none() || method == protocol::METHOD_INITIALIZED {
            return (Vec::new(), None);
        }
        let req_id: Value = id.unwrap_or(Value::Null);
        let req_id_key: String = protocol::canonical_id_key(&req_id);
        if hub.take_cancelled_mcp_request(&req_id_key) {
            return (
                Vec::new(),
                Some(protocol::rpc_error(
                    req_id,
                    protocol::ERR_RPC_CANCELLED_CODE,
                    protocol::ERR_REQUEST_CANCELLED,
                )),
            );
        }
        match method {
            protocol::METHOD_INITIALIZE => (
                Vec::new(),
                Some(protocol::rpc_ok(
                    req_id,
                    protocol::build_initialize_result(),
                )),
            ),
            protocol::METHOD_PING => (
                Vec::new(),
                Some(protocol::rpc_ok(req_id, Value::Object(Map::new()))),
            ),
            protocol::METHOD_TOOLS_LIST => (Vec::new(), Some(protocol::handle_tools_list(req_id))),
            protocol::METHOD_TOOLS_CALL => Self::handle_tools_call(hub, req_id, &params),
            protocol::METHOD_RESOURCES_LIST => {
                (Vec::new(), Some(Self::handle_resources_list(hub, req_id)))
            }
            protocol::METHOD_RESOURCES_TEMPLATES_LIST => (
                Vec::new(),
                Some(protocol::handle_resource_templates_list(req_id)),
            ),
            protocol::METHOD_RESOURCES_READ => (
                Vec::new(),
                Some(Self::handle_resources_read(hub, req_id, &params)),
            ),
            protocol::METHOD_PROMPTS_LIST => {
                (Vec::new(), Some(protocol::handle_prompts_list(req_id)))
            }
            protocol::METHOD_PROMPTS_GET => (
                Vec::new(),
                Some(protocol::handle_prompts_get(req_id, &params)),
            ),
            protocol::METHOD_LOGGING_SET_LEVEL => (
                Vec::new(),
                Some(Self::handle_logging_set_level(hub, req_id, &params)),
            ),
            protocol::METHOD_COMPLETION_COMPLETE => {
                let meta_eng: AgentEngine = hub.build_completion_metadata_engine();
                (
                    Vec::new(),
                    Some(protocol::handle_completion_complete(
                        &meta_eng, req_id, &params,
                    )),
                )
            }
            _ => (
                Vec::new(),
                Some(protocol::rpc_error(
                    req_id,
                    protocol::ERR_RPC_METHOD_CODE,
                    protocol::ERR_METHOD_UNKNOWN,
                )),
            ),
        }
    }

    /// Handles MCP `tools/call` against [`ConcurrentAgentHub`] with multimodal image blocks and progress notifications.
    ///
    /// # Arguments
    /// - `&Arc<ConcurrentAgentHub>` - Shared concurrent hub.
    /// - `Value` - Request ID.
    /// - `&Value` - MCP call params (`name`, `arguments`, optional `_meta.progressToken`).
    ///
    /// # Returns
    /// `(Vec<String>, Option<String>)` - Emitted progress notifications and JSON-RPC response.
    fn handle_tools_call(
        hub: &Arc<ConcurrentAgentHub>,
        req_id: Value,
        params: &Value,
    ) -> (Vec<String>, Option<String>) {
        let name: String = match params.get(HK_NAME).and_then(Value::as_str) {
            Some(n) => n.to_string(),
            None => {
                return (
                    Vec::new(),
                    Some(protocol::rpc_error(
                        req_id,
                        protocol::ERR_RPC_PARAMS_CODE,
                        protocol::ERR_MISSING_TOOL_NAME,
                    )),
                );
            }
        };
        let args: Value = params
            .get(HK_ARGUMENTS)
            .cloned()
            .unwrap_or_else(|| Value::Object(Map::new()));
        let session_id: Option<String> = args
            .get(KEY_SESSION_ID)
            .and_then(Value::as_str)
            .map(str::to_string);
        let progress_token: Option<Value> = params
            .get(HK_META)
            .and_then(|meta: &Value| meta.get(HK_PROGRESS_TOKEN))
            .cloned();
        let (notifs, resp): (Vec<String>, AgentResponse) =
            hub.call_with_notifications(AgentRequest::new(name, session_id, args), progress_token);
        (
            notifs,
            Some(protocol::format_tools_call_reply(req_id, &resp)),
        )
    }

    /// Handles MCP `resources/list` across all sessions currently open in [`ConcurrentAgentHub`].
    ///
    /// # Arguments
    /// - `&Arc<ConcurrentAgentHub>` - Shared concurrent hub.
    /// - `Value` - Request ID.
    ///
    /// # Returns
    /// `String` - Serialized JSON-RPC response.
    fn handle_resources_list(hub: &Arc<ConcurrentAgentHub>, req_id: Value) -> String {
        let mut resources: Vec<Value> = Vec::new();
        for sid in hub.session_ids() {
            let mut summary_obj: Map<String, Value> = Map::new();
            summary_obj.insert(
                HK_URI.to_string(),
                Value::String(format!("{HK_SESSION_PREFIX}{sid}")),
            );
            summary_obj.insert(HK_NAME.to_string(), Value::String(sid.clone()));
            summary_obj.insert(
                HK_MIME_TYPE.to_string(),
                Value::String(HK_APP_JSON.to_string()),
            );
            resources.push(Value::Object(summary_obj));
            let mut preview_obj: Map<String, Value> = Map::new();
            preview_obj.insert(
                HK_URI.to_string(),
                Value::String(format!("{HK_SESSION_PREFIX}{sid}{HK_PREVIEW_PNG}")),
            );
            preview_obj.insert(
                HK_NAME.to_string(),
                Value::String(format!("{sid}{HK_PREVIEW_PNG}")),
            );
            preview_obj.insert(
                HK_MIME_TYPE.to_string(),
                Value::String(HK_IMAGE_PNG.to_string()),
            );
            resources.push(Value::Object(preview_obj));
            let mut scopes_obj: Map<String, Value> = Map::new();
            scopes_obj.insert(
                HK_URI.to_string(),
                Value::String(format!("{HK_SESSION_PREFIX}{sid}{HK_SCOPES_PNG}")),
            );
            scopes_obj.insert(
                HK_NAME.to_string(),
                Value::String(format!("{sid}{HK_SCOPES_PNG}")),
            );
            scopes_obj.insert(
                HK_MIME_TYPE.to_string(),
                Value::String(HK_IMAGE_PNG.to_string()),
            );
            resources.push(Value::Object(scopes_obj));
        }
        let mut res: Map<String, Value> = Map::new();
        res.insert(HK_RESOURCES.to_string(), Value::Array(resources));
        protocol::rpc_ok(req_id, Value::Object(res))
    }

    /// Handles MCP `resources/read` concurrently under per-session shared read locks.
    ///
    /// # Arguments
    /// - `&Arc<ConcurrentAgentHub>` - Shared concurrent hub.
    /// - `Value` - Request ID.
    /// - `&Value` - Params containing `uri`.
    ///
    /// # Returns
    /// `String` - Serialized JSON-RPC response.
    fn handle_resources_read(
        hub: &Arc<ConcurrentAgentHub>,
        req_id: Value,
        params: &Value,
    ) -> String {
        let uri: &str = params.get(HK_URI).and_then(Value::as_str).unwrap_or("");
        let Some(rest) = uri.strip_prefix(HK_SESSION_PREFIX) else {
            return protocol::rpc_error(
                req_id,
                protocol::ERR_RPC_PARAMS_CODE,
                protocol::ERR_UNKNOWN_RESOURCE,
            );
        };
        if let Some(sid) = rest.strip_suffix(HK_PREVIEW_PNG) {
            let mut args: Map<String, Value> = Map::new();
            args.insert(HK_MAX_DIM.to_string(), Value::from(512));
            args.insert(HK_FORMAT.to_string(), Value::String(HK_PNG_EXT.to_string()));
            let resp: AgentResponse = hub.call(AgentRequest::new(
                TOOL_INSPECT_PREVIEW_IMAGE.to_string(),
                Some(sid.to_string()),
                Value::Object(args),
            ));
            if !resp.get_ok() {
                return protocol::rpc_error(
                    req_id,
                    protocol::ERR_RPC_PARAMS_CODE,
                    resp.error().unwrap_or(protocol::ERR_UNKNOWN_RESOURCE),
                );
            }
            let blob: String = resp
                .get_result()
                .get(protocol::KEY_DATA_BASE64)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            return protocol::rpc_blob_resource(req_id, uri, HK_IMAGE_PNG, blob);
        }
        if let Some(sid) = rest.strip_suffix(HK_SCOPES_PNG) {
            let blob: String = match hub.render_scopes_png_base64(sid) {
                Ok(b) => b,
                Err(err) => {
                    return protocol::rpc_error(req_id, protocol::ERR_RPC_PARAMS_CODE, &err);
                }
            };
            return protocol::rpc_blob_resource(req_id, uri, HK_IMAGE_PNG, blob);
        }
        if rest.contains('/') {
            return protocol::rpc_error(
                req_id,
                protocol::ERR_RPC_PARAMS_CODE,
                protocol::ERR_UNKNOWN_RESOURCE,
            );
        }
        let resp: AgentResponse = hub.call(AgentRequest::new(
            TOOL_INSPECT_SUMMARY.to_string(),
            Some(rest.to_string()),
            Value::Object(Map::new()),
        ));
        if !resp.get_ok() {
            return protocol::rpc_error(
                req_id,
                protocol::ERR_RPC_PARAMS_CODE,
                resp.error().unwrap_or(protocol::ERR_UNKNOWN_RESOURCE),
            );
        }
        let text: String = to_string(resp.get_result()).unwrap_or_default();
        let mut item: Map<String, Value> = Map::new();
        item.insert(HK_URI.to_string(), Value::String(uri.to_string()));
        item.insert(
            HK_MIME_TYPE.to_string(),
            Value::String(HK_APP_JSON.to_string()),
        );
        item.insert(HK_TEXT.to_string(), Value::String(text));
        let mut res: Map<String, Value> = Map::new();
        res.insert(
            HK_CONTENTS.to_string(),
            Value::Array(vec![Value::Object(item)]),
        );
        protocol::rpc_ok(req_id, Value::Object(res))
    }

    /// Handles MCP `logging/setLevel` validating RFC 5424 severity level names on [`ConcurrentAgentHub`].
    ///
    /// # Arguments
    /// - `&Arc<ConcurrentAgentHub>` - Shared concurrent hub.
    /// - `Value` - Request ID.
    /// - `&Value` - Params containing `level`.
    ///
    /// # Returns
    /// `String` - Serialized JSON-RPC response.
    fn handle_logging_set_level(
        hub: &Arc<ConcurrentAgentHub>,
        req_id: Value,
        params: &Value,
    ) -> String {
        let Some(level) = params.get(HK_LEVEL).and_then(Value::as_str) else {
            return protocol::rpc_error(
                req_id,
                protocol::ERR_RPC_PARAMS_CODE,
                protocol::ERR_INVALID_LOG_LEVEL,
            );
        };
        let normalized: String = level.to_ascii_lowercase();
        if !protocol::VALID_LOG_LEVELS.contains(&normalized.as_str()) {
            return protocol::rpc_error(
                req_id,
                protocol::ERR_RPC_PARAMS_CODE,
                &format!("{}: {level}", protocol::ERR_INVALID_LOG_LEVEL),
            );
        }
        hub.set_mcp_log_level(normalized);
        protocol::rpc_ok(req_id, Value::Object(Map::new()))
    }
}
