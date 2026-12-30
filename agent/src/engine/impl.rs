use super::*;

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
    /// Creates an empty multi-session agent engine.
    ///
    /// # Returns
    /// `Self` - Empty engine ready for tool calls or session binding.
    pub fn new() -> Self {
        Self::default()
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
                    },
                );
                None
            }
        }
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

    /// Executes one structured [`AgentRequest`] and returns an [`AgentResponse`].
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
        if tool == TOOL_PIPELINE_RUN {
            return self.run_pipeline(req_sid, &args);
        }
        match dispatch::route_tool(self, &tool, req_sid.as_deref(), &args) {
            Ok((sid, rev, result)) => AgentResponse::success(tool, sid, rev, result),
            Err(err) => AgentResponse::failure(tool, req_sid, err),
        }
    }

    /// Runs a multi-step tool pipeline atomically with full rollback on any step error.
    ///
    /// # Arguments
    /// - `Option<String>` - Optional target session ID.
    /// - `&Value` - Pipeline arguments containing `steps`.
    ///
    /// # Returns
    /// `AgentResponse` - Aggregated results or rolled-back error envelope.
    fn run_pipeline(&mut self, req_sid: Option<String>, args: &Value) -> AgentResponse {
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
        let backup_sessions: BTreeMap<String, SessionEntry> = self.get_sessions().clone();
        let backup_active: Option<String> = self.active_session().map(str::to_string);
        let backup_next: u64 = self.get_next_session_num();
        let mut results: Vec<Value> = Vec::with_capacity(steps.len());
        let mut current_sid: Option<String> = req_sid.clone();
        let mut final_rev: u64 = 0;
        for (idx, step) in steps.iter().enumerate() {
            let Some(step_tool) = step.get(KEY_TOOL).and_then(Value::as_str) else {
                self.set_sessions(backup_sessions);
                self.set_active_session(backup_active);
                self.set_next_session_num(backup_next);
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
