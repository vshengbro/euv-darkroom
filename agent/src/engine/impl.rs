use super::*;

/// Default implementation of [`AgentEngine`] with unrestricted sandbox and `info` log level.
impl Default for AgentEngine {
    /// Builds an empty [`AgentEngine`] with default sandbox and logging configuration.
    ///
    /// # Returns
    /// `Self` - Fresh empty engine.
    fn default() -> Self {
        Self {
            sessions: BTreeMap::new(),
            active_session: None,
            next_session_num: 0,
            sandbox: AgentSandboxConfig::default(),
            presets: BTreeMap::new(),
            mcp_log_level: DEFAULT_LOG_LEVEL.to_string(),
            cancelled_requests: BTreeSet::new(),
            active_progress_token: None,
            pending_notifications: Vec::new(),
        }
    }
}

/// Inherent implementation of [`SessionEntry`].
impl SessionEntry {
    /// Borrows the optional source file path.
    ///
    /// # Returns
    /// `Option<&str>` - Associated file path if opened from or saved to disk.
    pub fn source_path(&self) -> Option<&str> {
        let Self { source_path, .. } = self;
        source_path.as_deref()
    }

    /// Reports whether the session has uncommitted modifications since last save.
    ///
    /// # Returns
    /// `bool` - True when modified since save.
    pub fn is_dirty(&self) -> bool {
        self.get_revision() != self.get_saved_revision()
    }

    /// Increments the session revision counter.
    ///
    /// # Returns
    /// `u64` - New revision number.
    pub fn bump_revision(&mut self) -> u64 {
        let next: u64 = self.get_revision() + 1;
        self.set_revision(next);
        next
    }

    /// Marks the current revision as saved.
    pub fn mark_saved(&mut self) {
        let rev: u64 = self.get_revision();
        self.set_saved_revision(rev);
    }
}

/// Inherent implementation of [`AgentEngine`].
impl AgentEngine {
    /// Creates an empty multi-session agent engine with default sandbox limits.
    ///
    /// # Returns
    /// `Self` - Empty engine ready for tool calls or session binding.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an empty multi-session agent engine configured with an explicit security sandbox.
    ///
    /// # Arguments
    /// - `AgentSandboxConfig` - Filesystem allowlist and session/memory budgets.
    ///
    /// # Returns
    /// `Self` - Sandboxed engine instance.
    pub fn with_sandbox(sandbox: AgentSandboxConfig) -> Self {
        let mut engine: Self = Self::default();
        engine.set_sandbox(sandbox);
        engine
    }

    /// Replaces the engine's active security sandbox and resource budget policy.
    ///
    /// # Arguments
    /// - `AgentSandboxConfig` - New sandbox configuration.
    pub fn set_sandbox_config(&mut self, sandbox: AgentSandboxConfig) {
        self.set_sandbox(sandbox);
    }

    /// Returns the currently configured MCP RFC 5424 log level.
    ///
    /// # Returns
    /// `&str` - Log level name such as `"info"` or `"debug"`.
    pub fn mcp_log_level(&self) -> &str {
        self.get_mcp_log_level().as_str()
    }

    /// Estimates total pixel-buffer memory usage across all open sessions and checkpoints.
    ///
    /// # Returns
    /// `usize` - Estimated memory footprint in bytes.
    pub fn estimated_memory_bytes(&self) -> usize {
        let mut total: usize = 0;
        for entry in self.get_sessions().values() {
            total = total.saturating_add(sandbox::estimate_payload_bytes(entry.get_payload()));
            for cp in entry.get_checkpoints().values() {
                total = total.saturating_add(sandbox::estimate_payload_bytes(cp.get_payload()));
            }
        }
        total
    }

    /// Returns sorted IDs of all open sessions.
    ///
    /// # Returns
    /// `Vec<String>` - Open session identifiers.
    pub fn session_ids(&self) -> Vec<String> {
        self.get_sessions().keys().cloned().collect()
    }

    /// Borrows the currently active default session ID.
    ///
    /// # Returns
    /// `Option<&str>` - Active session ID if any session is open.
    pub fn active_session(&self) -> Option<&str> {
        let Self { active_session, .. } = self;
        active_session.as_deref()
    }

    /// Allocates a unique session ID with the given prefix.
    ///
    /// # Arguments
    /// - `&str` - Prefix such as `"photo-"` or `"video-"`.
    ///
    /// # Returns
    /// `String` - Unique session identifier.
    pub fn allocate_session_id(&mut self, prefix: &str) -> String {
        let next: u64 = self.get_next_session_num() + 1;
        self.set_next_session_num(next);
        format!("{prefix}{next}")
    }

    /// Inserts or replaces a live [`Document`] under a known session ID (for GUI/Web bridge).
    ///
    /// # Arguments
    /// - `String` - Session ID.
    /// - `Document` - Photo document to attach.
    pub fn attach_photo(&mut self, id: String, document: Document) {
        let entry: SessionEntry = SessionEntry {
            id: id.clone(),
            payload: SessionPayload::Photo(document),
            revision: 0,
            saved_revision: 0,
            source_path: None,
            checkpoints: BTreeMap::new(),
        };
        self.get_mut_sessions().insert(id.clone(), entry);
        self.set_active_session(Some(id));
    }

    /// Inserts or replaces a live [`VideoSession`] under a known session ID (for GUI/Web bridge).
    ///
    /// # Arguments
    /// - `String` - Session ID.
    /// - `VideoSession` - Video editing session to attach.
    pub fn attach_video(&mut self, id: String, session: VideoSession) {
        let entry: SessionEntry = SessionEntry {
            id: id.clone(),
            payload: SessionPayload::Video(Box::new(session)),
            revision: 0,
            saved_revision: 0,
            source_path: None,
            checkpoints: BTreeMap::new(),
        };
        self.get_mut_sessions().insert(id.clone(), entry);
        self.set_active_session(Some(id));
    }

    /// Borrows an open photo [`Document`] by session ID.
    ///
    /// # Arguments
    /// - `&str` - Session ID.
    ///
    /// # Returns
    /// `Option<&Document>` - Document reference when the session exists and is a photo session.
    pub fn photo_document(&self, id: &str) -> Option<&Document> {
        match self.get_sessions().get(id)?.get_payload() {
            SessionPayload::Photo(doc) => Some(doc),
            SessionPayload::Video(_) => None,
        }
    }

    /// Removes and returns an open photo [`Document`] by session ID (for GUI sync).
    ///
    /// # Arguments
    /// - `&str` - Session ID.
    ///
    /// # Returns
    /// `Option<Document>` - Extracted photo document if present.
    pub fn take_photo(&mut self, id: &str) -> Option<Document> {
        let entry: SessionEntry = self.get_mut_sessions().remove(id)?;
        match entry.payload {
            SessionPayload::Photo(doc) => Some(doc),
            SessionPayload::Video(v) => {
                self.get_mut_sessions().insert(
                    id.to_string(),
                    SessionEntry {
                        id: id.to_string(),
                        payload: SessionPayload::Video(v),
                        revision: entry.revision,
                        saved_revision: entry.saved_revision,
                        source_path: entry.source_path,
                        checkpoints: entry.checkpoints,
                    },
                );
                None
            }
        }
    }

    /// Borrows an open [`VideoSession`] by session ID.
    ///
    /// # Arguments
    /// - `&str` - Session ID.
    ///
    /// # Returns
    /// `Option<&VideoSession>` - Video session reference when present.
    pub fn video_session(&self, id: &str) -> Option<&VideoSession> {
        match self.get_sessions().get(id)?.get_payload() {
            SessionPayload::Video(vs) => Some(vs),
            SessionPayload::Photo(_) => None,
        }
    }

    /// Removes and returns an open [`VideoSession`] by session ID (for GUI sync).
    ///
    /// # Arguments
    /// - `&str` - Session ID.
    ///
    /// # Returns
    /// `Option<VideoSession>` - Extracted video session if present.
    pub fn take_video(&mut self, id: &str) -> Option<VideoSession> {
        let entry: SessionEntry = self.get_mut_sessions().remove(id)?;
        match entry.payload {
            SessionPayload::Video(vs) => Some(*vs),
            SessionPayload::Photo(doc) => {
                self.get_mut_sessions().insert(
                    id.to_string(),
                    SessionEntry {
                        id: id.to_string(),
                        payload: SessionPayload::Photo(doc),
                        revision: entry.revision,
                        saved_revision: entry.saved_revision,
                        source_path: entry.source_path,
                        checkpoints: entry.checkpoints,
                    },
                );
                None
            }
        }
    }

    /// Validates that opening or replacing a session fits within `max_sessions` and `max_memory_bytes`.
    ///
    /// # Arguments
    /// - `&str` - Candidate session ID.
    /// - `usize` - Estimated memory footprint of the new session payload in bytes.
    ///
    /// # Returns
    /// `Result<(), String>` - `Ok(())` when within configured budgets.
    pub(crate) fn check_session_budget(
        &self,
        target_sid: &str,
        new_bytes: usize,
    ) -> Result<(), String> {
        let existing_bytes: usize = match self.get_sessions().get(target_sid) {
            Some(entry) => sandbox::estimate_payload_bytes(entry.get_payload()),
            None => {
                let max_sessions: usize = self.get_sandbox().get_max_sessions();
                if self.get_sessions().len() >= max_sessions {
                    return Err(format!(
                        "{ERR_BUDGET_SESSIONS} (max_sessions={max_sessions})"
                    ));
                }
                0
            }
        };
        let projected: usize = self
            .estimated_memory_bytes()
            .saturating_sub(existing_bytes)
            .saturating_add(new_bytes);
        let max_mem: usize = self.get_sandbox().get_max_memory_bytes();
        if projected > max_mem {
            return Err(format!(
                "{ERR_BUDGET_MEMORY} (projected={projected}, max_memory_bytes={max_mem})"
            ));
        }
        Ok(())
    }

    /// Validates that adding `extra_bytes` of pixel buffers stays within `max_memory_bytes`.
    ///
    /// # Arguments
    /// - `usize` - Additional estimated bytes to allocate.
    ///
    /// # Returns
    /// `Result<(), String>` - `Ok(())` when within memory budget.
    pub(crate) fn check_memory_budget(&self, extra_bytes: usize) -> Result<(), String> {
        let projected: usize = self.estimated_memory_bytes().saturating_add(extra_bytes);
        let max_mem: usize = self.get_sandbox().get_max_memory_bytes();
        if projected > max_mem {
            return Err(format!(
                "{ERR_BUDGET_MEMORY} (projected={projected}, max_memory_bytes={max_mem})"
            ));
        }
        Ok(())
    }

    /// Records a cancelled MCP request ID.
    ///
    /// # Arguments
    /// - `String` - Canonical string representation of the cancelled request ID.
    pub(crate) fn cancel_request(&mut self, request_id: String) {
        self.get_mut_cancelled_requests().insert(request_id);
    }

    /// Checks and consumes whether a request ID was marked cancelled.
    ///
    /// # Arguments
    /// - `&str` - Canonical request ID key.
    ///
    /// # Returns
    /// `bool` - True when the request was cancelled.
    pub(crate) fn take_cancelled(&mut self, request_id: &str) -> bool {
        self.get_mut_cancelled_requests().remove(request_id)
    }

    /// Borrows the active MCP progress token if one was attached to the current request.
    ///
    /// # Returns
    /// `Option<&Value>` - Progress token value when active.
    pub(crate) fn progress_token(&self) -> Option<&Value> {
        let Self {
            active_progress_token,
            ..
        } = self;
        active_progress_token.as_ref()
    }

    /// Emits a structured MCP `notifications/progress` message if a progress token is active.
    ///
    /// # Arguments
    /// - `usize` - Completed step count.
    /// - `usize` - Total step count.
    /// - `&str` - Human-readable step message.
    pub(crate) fn emit_progress(&mut self, progress: usize, total: usize, message: &str) {
        let Some(token) = self.progress_token().cloned() else {
            return;
        };
        let line: String = protocol::format_progress_notification(token, progress, total, message);
        self.get_mut_pending_notifications().push(line);
    }

    /// Drains all queued outbound MCP JSON-RPC notifications emitted by the latest call.
    ///
    /// # Returns
    /// `Vec<String>` - Ordered serialized notification lines.
    pub(crate) fn drain_notifications(&mut self) -> Vec<String> {
        let drained: Vec<String> = self.get_pending_notifications().clone();
        self.get_mut_pending_notifications().clear();
        drained
    }

    /// Resolves an explicit or active session ID.
    ///
    /// # Arguments
    /// - `Option<&str>` - Explicit session ID from request or arguments.
    ///
    /// # Returns
    /// `Result<String, String>` - Resolved existing session ID or error.
    pub(crate) fn resolve_session_id(&self, requested: Option<&str>) -> Result<String, String> {
        let candidate: String = requested
            .map(str::to_string)
            .or_else(|| self.active_session().map(str::to_string))
            .ok_or_else(|| ERR_NO_SESSION.to_string())?;
        if self.get_sessions().contains_key(&candidate) {
            Ok(candidate)
        } else {
            Err(ERR_NO_SESSION.to_string())
        }
    }

    /// Parses and executes a JSON-encoded [`AgentRequest`] and returns a JSON [`AgentResponse`].
    ///
    /// # Arguments
    /// - `&str` - JSON string encoding `AgentRequest`.
    ///
    /// # Returns
    /// `String` - Serialized JSON `AgentResponse`.
    pub fn dispatch_json(&mut self, request_json: &str) -> String {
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

    /// Executes one structured [`AgentRequest`] with pinpoint schema validation and returns an [`AgentResponse`].
    ///
    /// # Arguments
    /// - `AgentRequest` - Tool invocation request.
    ///
    /// # Returns
    /// `AgentResponse` - Structured success or error envelope.
    pub fn call(&mut self, req: AgentRequest) -> AgentResponse {
        let tool: String = req.get_tool().clone();
        let req_sid: Option<String> = req.session_id().map(str::to_string).or_else(|| {
            req.get_args()
                .get(KEY_SESSION_ID)
                .and_then(Value::as_str)
                .map(str::to_string)
        });
        let args: Value = req.get_args().clone();
        if let Err(err) = validation::validate_tool_args(&tool, &args) {
            return AgentResponse::failure(tool, req_sid, err);
        }
        if tool == TOOL_PIPELINE_RUN {
            return self.run_pipeline(req_sid, &args);
        }
        match dispatch::route_tool(self, &tool, req_sid.as_deref(), &args) {
            Ok((sid, rev, result)) => AgentResponse::success(tool, sid, rev, result),
            Err(err) => AgentResponse::failure(tool, req_sid, err),
        }
    }

    /// Validates a pipeline step array without mutating engine state (`dry_run: true`).
    ///
    /// # Arguments
    /// - `Option<String>` - Optional initial target session ID.
    /// - `&[Value]` - Candidate pipeline steps.
    ///
    /// # Returns
    /// `AgentResponse` - Dry-run validation summary or pinpoint step failure.
    pub(crate) fn dry_run_pipeline(
        &self,
        req_sid: Option<String>,
        steps: &[Value],
    ) -> AgentResponse {
        let mut session_is_photo: BTreeMap<String, bool> = self
            .get_sessions()
            .iter()
            .map(|(k, v): (&String, &SessionEntry)| {
                let is_photo: bool = matches!(v.get_payload(), SessionPayload::Photo(_));
                (k.clone(), is_photo)
            })
            .collect();
        let mut current_sid: Option<String> = req_sid
            .clone()
            .or_else(|| self.active_session().map(str::to_string));
        let mut validated: Vec<Value> = Vec::with_capacity(steps.len());
        for (idx, step) in steps.iter().enumerate() {
            let Some(step_tool) = step.get(KEY_TOOL).and_then(Value::as_str) else {
                return dry_run_failure(idx, current_sid, ERR_STEP_TOOL_NAME.to_string());
            };
            let step_args: Value = step
                .get(KEY_ARGS)
                .cloned()
                .unwrap_or_else(|| Value::Object(Map::new()));
            if let Err(err) = ToolCatalog::validate_args(step_tool, &step_args) {
                return dry_run_failure(idx, current_sid, err);
            }
            if let Err(err) = validate_step_sandbox_paths(self.get_sandbox(), step_tool, &step_args)
            {
                return dry_run_failure(idx, current_sid, err);
            }
            let step_sid: Option<String> = step_args
                .get(KEY_SESSION_ID)
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| current_sid.clone());
            if step_tool == TOOL_SESSION_CREATE_PHOTO
                || step_tool == TOOL_SESSION_OPEN_FILE
                || step_tool == TOOL_DEVELOP_RAW_OPEN
            {
                let virtual_sid: String = step_sid
                    .clone()
                    .unwrap_or_else(|| format!("{PREFIX_PHOTO_SESSION}dry-{idx}"));
                session_is_photo.insert(virtual_sid.clone(), true);
                current_sid = Some(virtual_sid);
            } else if step_tool == TOOL_VIDEO_CREATE || step_tool == TOOL_VIDEO_OPEN_PROJECT {
                let virtual_sid: String = step_sid
                    .clone()
                    .unwrap_or_else(|| format!("{PREFIX_VIDEO_SESSION}dry-{idx}"));
                session_is_photo.insert(virtual_sid.clone(), false);
                current_sid = Some(virtual_sid);
            } else if let Some(ref sid_str) = step_sid
                && let Some(&is_photo) = session_is_photo.get(sid_str)
            {
                let expects_video: bool =
                    step_tool.starts_with(PREFIX_VIDEO_TOOL) && step_tool != TOOL_VIDEO_PROBE;
                let expects_photo: bool = step_tool.starts_with(PREFIX_LAYER_TOOL)
                    || step_tool.starts_with(PREFIX_PAINT_TOOL)
                    || step_tool.starts_with(PREFIX_SELECTION_TOOL)
                    || step_tool.starts_with(PREFIX_TRANSFORM_TOOL)
                    || step_tool.starts_with(PREFIX_DEVELOP_TOOL)
                    || step_tool.starts_with(PREFIX_ASTRO_TOOL);
                if (expects_video && is_photo) || (expects_photo && !is_photo) {
                    return dry_run_failure(
                        idx,
                        Some(sid_str.clone()),
                        format!("{ERR_DOMAIN_MISMATCH}: {step_tool}"),
                    );
                }
            }
            let mut item: Map<String, Value> = Map::new();
            item.insert(KEY_INDEX_FIELD.to_string(), Value::from(idx));
            item.insert(KEY_TOOL.to_string(), Value::String(step_tool.to_string()));
            item.insert(
                KEY_SESSION_ID.to_string(),
                current_sid.clone().map_or(Value::Null, Value::String),
            );
            item.insert(KEY_STEP_OK.to_string(), Value::Bool(true));
            validated.push(Value::Object(item));
        }
        let mut out: Map<String, Value> = Map::new();
        out.insert(KEY_DRY_RUN.to_string(), Value::Bool(true));
        out.insert(KEY_VALID.to_string(), Value::Bool(true));
        out.insert(KEY_STEP_COUNT.to_string(), Value::from(validated.len()));
        out.insert(KEY_VALIDATED_STEPS.to_string(), Value::Array(validated));
        AgentResponse::success(
            TOOL_PIPELINE_RUN.to_string(),
            current_sid,
            0,
            Value::Object(out),
        )
    }

    /// Runs a multi-step tool pipeline atomically with full rollback on error, dry-run and progress reporting.
    ///
    /// # Arguments
    /// - `Option<String>` - Optional target session ID.
    /// - `&Value` - Pipeline arguments containing `steps` and optional `dry_run`.
    ///
    /// # Returns
    /// `AgentResponse` - Aggregated results, dry-run report, or rolled-back error envelope.
    pub(crate) fn run_pipeline(&mut self, req_sid: Option<String>, args: &Value) -> AgentResponse {
        let Some(steps) = args.get(KEY_STEPS).and_then(Value::as_array) else {
            return AgentResponse::failure(
                TOOL_PIPELINE_RUN.to_string(),
                req_sid,
                ERR_PIPELINE_STEPS.to_string(),
            );
        };
        if steps.is_empty() {
            return AgentResponse::failure(
                TOOL_PIPELINE_RUN.to_string(),
                req_sid,
                ERR_PIPELINE_STEPS.to_string(),
            );
        }
        let dry_run: bool = args
            .get(KEY_DRY_RUN)
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if dry_run {
            return self.dry_run_pipeline(req_sid, steps);
        }
        let backup_sessions: BTreeMap<String, SessionEntry> = self.get_sessions().clone();
        let backup_active: Option<String> = self.active_session().map(str::to_string);
        let backup_next: u64 = self.get_next_session_num();
        let backup_presets: BTreeMap<String, AgentPreset> = self.get_presets().clone();
        let total: usize = steps.len();
        let mut results: Vec<Value> = Vec::with_capacity(total);
        let mut current_sid: Option<String> = req_sid.clone();
        let mut final_rev: u64 = 0;
        for (idx, step) in steps.iter().enumerate() {
            let Some(step_tool) = step.get(KEY_TOOL).and_then(Value::as_str) else {
                self.set_sessions(backup_sessions);
                self.set_active_session(backup_active);
                self.set_next_session_num(backup_next);
                self.set_presets(backup_presets);
                return AgentResponse::failure(
                    TOOL_PIPELINE_RUN.to_string(),
                    current_sid,
                    ERR_STEP_TOOL_NAME.to_string(),
                );
            };
            let step_args: Value = step
                .get(KEY_ARGS)
                .cloned()
                .unwrap_or_else(|| Value::Object(Map::new()));
            let step_sid: Option<String> = step_args
                .get(KEY_SESSION_ID)
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| current_sid.clone());
            let resp: AgentResponse = self.call(AgentRequest::new(
                step_tool.to_string(),
                step_sid,
                step_args,
            ));
            if !resp.get_ok() {
                self.set_sessions(backup_sessions);
                self.set_active_session(backup_active);
                self.set_next_session_num(backup_next);
                self.set_presets(backup_presets);
                let mut err_obj: Map<String, Value> = Map::new();
                err_obj.insert(KEY_STEP_INDEX.to_string(), Value::from(idx));
                err_obj.insert(KEY_ROLLED_BACK.to_string(), Value::Bool(true));
                let msg: String = resp.error().unwrap_or(ERR_UNKNOWN_TOOL).to_string();
                let mut fail: AgentResponse =
                    AgentResponse::failure(TOOL_PIPELINE_RUN.to_string(), current_sid, msg);
                fail.set_result(Value::Object(err_obj));
                return fail;
            }
            if let Some(sid) = resp.session_id() {
                current_sid = Some(sid.to_string());
            }
            final_rev = resp.get_revision();
            results.push(resp.get_result().clone());
            self.emit_progress(idx + 1, total, step_tool);
        }
        let mut out: Map<String, Value> = Map::new();
        out.insert(KEY_COMPLETED.to_string(), Value::from(results.len()));
        out.insert(KEY_RESULTS.to_string(), Value::Array(results));
        AgentResponse::success(
            TOOL_PIPELINE_RUN.to_string(),
            current_sid,
            final_rev,
            Value::Object(out),
        )
    }
}
