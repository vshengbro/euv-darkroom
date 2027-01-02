use super::*;

/// Inherent accessors for optional fields on [`MacroParameter`].
impl MacroParameter {
    /// Borrows the optional default JSON value of this parameter.
    ///
    /// # Returns
    /// `Option<&Value>` - Default value when declared.
    pub fn default_value(&self) -> Option<&Value> {
        let Self { default, .. } = self;
        default.as_ref()
    }
}

/// Inherent accessors for optional fields on [`MacroQualityGuard`].
impl MacroQualityGuard {
    /// Returns the optional PSNR threshold in dB.
    ///
    /// # Returns
    /// `Option<f64>` - PSNR lower bound when configured.
    pub fn if_psnr_lt(&self) -> Option<f64> {
        let Self { if_psnr_lt, .. } = self;
        *if_psnr_lt
    }

    /// Returns the optional highlight/shadow clipping fraction threshold.
    ///
    /// # Returns
    /// `Option<f64>` - Clipping upper bound when configured.
    pub fn if_clipped_gt(&self) -> Option<f64> {
        let Self { if_clipped_gt, .. } = self;
        *if_clipped_gt
    }

    /// Borrows the optional reference session ID.
    ///
    /// # Returns
    /// `Option<&str>` - Reference session ID when set.
    pub fn reference_session_id(&self) -> Option<&str> {
        let Self {
            reference_session_id,
            ..
        } = self;
        reference_session_id.as_deref()
    }

    /// Borrows the optional reference checkpoint name.
    ///
    /// # Returns
    /// `Option<&str>` - Reference checkpoint name when set.
    pub fn reference_checkpoint(&self) -> Option<&str> {
        let Self {
            reference_checkpoint,
            ..
        } = self;
        reference_checkpoint.as_deref()
    }

    /// Borrows the optional trigger action mode.
    ///
    /// # Returns
    /// `Option<&str>` - Trigger mode (`"run_step"`, `"stop"`, `"abort_rollback"`).
    pub fn on_trigger(&self) -> Option<&str> {
        let Self { on_trigger, .. } = self;
        on_trigger.as_deref()
    }

    /// Borrows the optional predicate combination mode.
    ///
    /// # Returns
    /// `Option<&str>` - Mode (`"any"` or `"all"`).
    pub fn mode(&self) -> Option<&str> {
        let Self { mode, .. } = self;
        mode.as_deref()
    }
}

/// Inherent accessors for optional fields on [`MacroStep`].
impl MacroStep {
    /// Borrows the optional conditional quality guard attached to this step.
    ///
    /// # Returns
    /// `Option<&MacroQualityGuard>` - Quality guard when configured.
    pub fn guard(&self) -> Option<&MacroQualityGuard> {
        let Self { guard, .. } = self;
        guard.as_ref()
    }
}

/// Inherent accessors for optional fields on [`AgentMacro`].
impl AgentMacro {
    /// Borrows the optional post-macro quality guard.
    ///
    /// # Returns
    /// `Option<&MacroQualityGuard>` - Post-macro quality guard when configured.
    pub fn guard(&self) -> Option<&MacroQualityGuard> {
        let Self { guard, .. } = self;
        guard.as_ref()
    }
}

/// Inherent accessors for optional fields on [`MacroRecording`].
impl MacroRecording {
    /// Borrows the optional session ID filter for this active recording.
    ///
    /// # Returns
    /// `Option<&str>` - Target session filter when set.
    pub fn session_id(&self) -> Option<&str> {
        let Self { session_id, .. } = self;
        session_id.as_deref()
    }
}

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
            next_session_num: Arc::new(AtomicU64::new(0)),
            sandbox: AgentSandboxConfig::default(),
            presets: BTreeMap::new(),
            macros: BTreeMap::new(),
            active_recording: None,
            ui_bridge: Arc::new(Mutex::new(Box::new(InMemoryUiBridge::new()))),
            mcp_log_level: DEFAULT_LOG_LEVEL.to_string(),
            cancelled_requests: BTreeSet::new(),
            active_progress_token: None,
            pending_notifications: Vec::new(),
            scopes_cache: BTreeMap::new(),
            preview_cache: BTreeMap::new(),
            preview_cache_bytes: 0,
            scopes_png_cache: BTreeMap::new(),
            cache_lru_tick: 0,
            call_depth: 0,
            job_manager: Arc::new(JobManager::new()),
            cancel_flag: None,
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

    /// Reports whether cooperative background job cancellation has been requested for this engine.
    ///
    /// # Returns
    /// `bool` - `true` when an attached cancellation token has been triggered.
    pub(crate) fn is_cancelled(&self) -> bool {
        let Self { cancel_flag, .. } = self;
        cancel_flag
            .as_ref()
            .is_some_and(|flag: &Arc<AtomicBool>| flag.load(Ordering::SeqCst))
    }

    /// Clones the optional cooperative cancellation token attached to this engine.
    ///
    /// # Returns
    /// `Option<Arc<AtomicBool>>` - Attached cancellation token when running inside a background job.
    pub(crate) fn cancel_flag_arc(&self) -> Option<Arc<AtomicBool>> {
        let Self { cancel_flag, .. } = self;
        cancel_flag.as_ref().map(Arc::clone)
    }

    /// Attaches or clears the cooperative cancellation token checked during multi-step runs.
    ///
    /// # Arguments
    /// - `Option<Arc<AtomicBool>>` - Optional atomic cancellation flag.
    pub(crate) fn set_cancel_flag_arc(&mut self, flag: Option<Arc<AtomicBool>>) {
        let Self { cancel_flag, .. } = self;
        *cancel_flag = flag;
    }

    /// Replaces the shared [`JobManager`] handle bound to this engine.
    ///
    /// # Arguments
    /// - `Arc<JobManager>` - Shared job manager handle.
    pub(crate) fn set_job_manager_arc(&mut self, mgr: Arc<JobManager>) {
        *self.get_mut_job_manager() = mgr;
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

    /// Reads the current monotonic session ID counter value.
    ///
    /// # Returns
    /// `u64` - Latest allocated session sequence number.
    pub(crate) fn get_next_session_num(&self) -> u64 {
        let Self {
            next_session_num, ..
        } = self;
        next_session_num.load(Ordering::SeqCst)
    }

    /// Updates the monotonic session ID counter, rewinding only when owned exclusively by one standalone engine.
    ///
    /// # Arguments
    /// - `u64` - Target session counter value.
    pub(crate) fn set_next_session_num(&mut self, val: u64) {
        let Self {
            next_session_num, ..
        } = self;
        if Arc::strong_count(next_session_num) == 1 {
            next_session_num.store(val, Ordering::SeqCst);
        } else {
            let _: u64 = next_session_num.fetch_max(val, Ordering::SeqCst);
        }
    }

    /// Clones the shared atomic monotonic session ID counter handle.
    ///
    /// # Returns
    /// `Arc<AtomicU64>` - Shared atomic counter used by [`Self::allocate_session_id`].
    pub(crate) fn next_session_num_arc(&self) -> Arc<AtomicU64> {
        let Self {
            next_session_num, ..
        } = self;
        Arc::clone(next_session_num)
    }

    /// Binds this engine to a shared atomic session ID counter for collision-free concurrent allocations.
    ///
    /// # Arguments
    /// - `Arc<AtomicU64>` - Shared monotonic counter handle.
    pub(crate) fn set_next_session_num_arc(&mut self, counter: Arc<AtomicU64>) {
        let Self {
            next_session_num, ..
        } = self;
        *next_session_num = counter;
    }

    /// Allocates a unique session ID with the given prefix.
    ///
    /// # Arguments
    /// - `&str` - Prefix such as `"photo-"` or `"video-"`.
    ///
    /// # Returns
    /// `String` - Unique session identifier.
    pub fn allocate_session_id(&mut self, prefix: &str) -> String {
        let next: u64 = self.next_session_num_arc().fetch_add(1, Ordering::SeqCst) + 1;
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
        self.evict_scopes_for_session(&id);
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
        self.evict_scopes_for_session(&id);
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
            SessionPayload::Photo(doc) => {
                self.evict_scopes_for_session(id);
                Some(doc)
            }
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
            SessionPayload::Video(vs) => {
                self.evict_scopes_for_session(id);
                Some(*vs)
            }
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

    /// Looks up cached broadcast scopes by exact `(session_id, revision, dims, time_bits)` key.
    ///
    /// # Arguments
    /// - `&ScopesCacheKey` - Cache lookup key.
    ///
    /// # Returns
    /// `Option<&ImageScopes>` - Cached scopes if present.
    pub(crate) fn get_cached_scopes(&self, key: &ScopesCacheKey) -> Option<&ImageScopes> {
        self.get_scopes_cache().get(key)
    }

    /// Inserts computed broadcast scopes into the bounded cache, clearing when full.
    ///
    /// # Arguments
    /// - `ScopesCacheKey` - Cache key `(session_id, revision, sw, sh, vsize, time_bits)`.
    /// - `ImageScopes` - Computed broadcast scopes.
    pub(crate) fn insert_cached_scopes(&mut self, key: ScopesCacheKey, scopes: ImageScopes) {
        if self.get_scopes_cache().len() >= MAX_SCOPES_CACHE_ENTRIES {
            self.get_mut_scopes_cache().clear();
        }
        self.get_mut_scopes_cache().insert(key, scopes);
    }

    /// Replaces the engine's bidirectional Studio UI bridge implementation.
    ///
    /// # Arguments
    /// - `Box<dyn AgentUiBridge>` - Custom UI bridge bound by Studio or Web frontend.
    pub fn set_ui_bridge(&mut self, bridge: Box<dyn AgentUiBridge>) {
        *self.get_mut_ui_bridge() = Arc::new(Mutex::new(bridge));
    }

    /// Returns a snapshot of the current Studio UI view state from the bound bridge.
    ///
    /// # Returns
    /// `UiViewState` - Current UI state snapshot.
    pub fn ui_bridge_state(&self) -> UiViewState {
        match self.get_ui_bridge().lock() {
            Ok(guard) => guard.get_state(),
            Err(poisoned) => poisoned.into_inner().get_state(),
        }
    }

    /// Pushes an authoritative external Studio UI state snapshot into the bound bridge.
    ///
    /// # Arguments
    /// - `UiViewState` - External UI state snapshot.
    pub fn sync_external_ui_state(&mut self, state: UiViewState) {
        match self.get_ui_bridge().lock() {
            Ok(mut guard) => guard.sync_external_state(state),
            Err(poisoned) => poisoned.into_inner().sync_external_state(state),
        }
    }

    /// Returns queued UI bridge events without removing them.
    ///
    /// # Returns
    /// `Vec<UiBridgeEvent>` - Queued UI events in FIFO order.
    pub fn peek_ui_events(&self) -> Vec<UiBridgeEvent> {
        match self.get_ui_bridge().lock() {
            Ok(guard) => guard.peek_events(),
            Err(poisoned) => poisoned.into_inner().peek_events(),
        }
    }

    /// Drains and returns all queued UI bridge events in FIFO order.
    ///
    /// # Returns
    /// `Vec<UiBridgeEvent>` - Drained UI events in FIFO order.
    pub fn drain_ui_events(&mut self) -> Vec<UiBridgeEvent> {
        match self.get_ui_bridge().lock() {
            Ok(mut guard) => guard.drain_events(),
            Err(poisoned) => poisoned.into_inner().drain_events(),
        }
    }

    /// Borrows the currently active macro recording session if one is running.
    ///
    /// # Returns
    /// `Option<&MacroRecording>` - Active recording buffer when recording.
    pub fn active_recording(&self) -> Option<&MacroRecording> {
        let Self {
            active_recording, ..
        } = self;
        active_recording.as_ref()
    }

    /// Takes ownership of the active macro recording buffer, stopping recording.
    ///
    /// # Returns
    /// `Option<MacroRecording>` - Completed recording buffer when recording was active.
    pub(crate) fn take_active_recording(&mut self) -> Option<MacroRecording> {
        let Self {
            active_recording, ..
        } = self;
        active_recording.take()
    }

    /// Replaces the active macro recording buffer state.
    ///
    /// # Arguments
    /// - `Option<MacroRecording>` - New active recording buffer or `None`.
    pub(crate) fn set_active_recording_state(&mut self, rec: Option<MacroRecording>) {
        let Self {
            active_recording, ..
        } = self;
        *active_recording = rec;
    }

    /// Returns a zero-copy `Arc<String>` Base64 preview for the target session, populating the LRU cache on miss.
    ///
    /// # Arguments
    /// - `Option<&str>` - Optional session ID (defaults to active session).
    /// - `u32` - Maximum preview dimension (`16..=2048`).
    /// - `&str` - Format (`"png"` or `"jpeg"`).
    /// - `u8` - JPEG quality (`1..=100`).
    /// - `bool` - Whether to append a scopes footer overlay.
    /// - `Option<f64>` - Optional video timestamp in seconds.
    ///
    /// # Returns
    /// `Result<(u32, u32, String, Arc<String>, bool), String>` - `(width, height, mime_type, base64_arc, cache_hit)`.
    pub fn preview_base64_arc(
        &mut self,
        sid: Option<&str>,
        max_dim: u32,
        format: &str,
        jpeg_quality: u8,
        include_scopes_overlay: bool,
        time_sec: Option<f64>,
    ) -> Result<(u32, u32, String, Arc<String>, bool), String> {
        dispatch::get_or_render_preview_arc(
            self,
            sid,
            max_dim,
            format,
            jpeg_quality,
            include_scopes_overlay,
            time_sec,
        )
    }

    /// Streams cached Base64 preview bytes in fixed-size chunks with zero re-encoding.
    ///
    /// # Arguments
    /// - `Option<&str>` - Optional session ID.
    /// - `u32` - Maximum preview dimension (`16..=2048`).
    /// - `&str` - Output format (`"png"` or `"jpeg"`).
    /// - `usize` - Chunk size in bytes (clamped to `>= 1024`).
    /// - `F` - Callback invoked for each sequential Base64 slice chunk.
    ///
    /// # Returns
    /// `Result<(usize, bool), String>` - `(total_base64_bytes, cache_hit)`.
    pub fn stream_preview_base64_chunks<F>(
        &mut self,
        sid: Option<&str>,
        max_dim: u32,
        format: &str,
        chunk_size: usize,
        mut on_chunk: F,
    ) -> Result<(usize, bool), String>
    where
        F: FnMut(&str),
    {
        let (_, _, _, b64_arc, hit): (u32, u32, String, Arc<String>, bool) =
            self.preview_base64_arc(sid, max_dim, format, 85, false, None)?;
        let step: usize = chunk_size.max(1024);
        let bytes: &[u8] = b64_arc.as_bytes();
        let mut off: usize = 0;
        while off < bytes.len() {
            let end: usize = (off + step).min(bytes.len());
            if let Ok(chunk) = from_utf8(&bytes[off..end]) {
                on_chunk(chunk);
            }
            off = end;
        }
        Ok((bytes.len(), hit))
    }

    /// Advances the internal LRU logical clock and returns the new tick.
    ///
    /// # Returns
    /// `u64` - Monotonic access tick.
    fn next_lru_tick(&mut self) -> u64 {
        let tick: u64 = self.get_cache_lru_tick().saturating_add(1);
        self.set_cache_lru_tick(tick);
        tick
    }

    /// Looks up a cached encoded preview entry and updates its LRU timestamp.
    ///
    /// # Arguments
    /// - `&PreviewCacheKey` - Exact preview cache key.
    ///
    /// # Returns
    /// `Option<CachedPreviewEntry>` - Cheaply cloned entry sharing `Arc<String>` bytes on hit.
    pub(crate) fn get_cached_preview(
        &mut self,
        key: &PreviewCacheKey,
    ) -> Option<CachedPreviewEntry> {
        if !self.get_preview_cache().contains_key(key) {
            return None;
        }
        let tick: u64 = self.next_lru_tick();
        let entry: &mut CachedPreviewEntry = self.get_mut_preview_cache().get_mut(key)?;
        entry.set_last_used_tick(tick);
        Some(entry.clone())
    }

    /// Inserts an encoded preview into the bounded LRU cache, evicting oldest entries on count or byte limit.
    ///
    /// # Arguments
    /// - `PreviewCacheKey` - Exact preview cache key.
    /// - `CachedPreviewEntry` - Newly encoded preview entry.
    pub(crate) fn insert_cached_preview(
        &mut self,
        key: PreviewCacheKey,
        mut entry: CachedPreviewEntry,
    ) {
        let tick: u64 = self.next_lru_tick();
        entry.set_last_used_tick(tick);
        let new_bytes: usize = entry.get_data_base64().len();
        if let Some(old) = self.get_mut_preview_cache().remove(&key) {
            let sub: usize = self
                .get_preview_cache_bytes()
                .saturating_sub(old.get_data_base64().len());
            self.set_preview_cache_bytes(sub);
        }
        while !self.get_preview_cache().is_empty()
            && (self.get_preview_cache().len() >= MAX_PREVIEW_CACHE_ENTRIES
                || self.get_preview_cache_bytes().saturating_add(new_bytes)
                    > MAX_PREVIEW_CACHE_BYTES)
        {
            let oldest_key: Option<PreviewCacheKey> = self
                .get_preview_cache()
                .iter()
                .min_by_key(|(_, v): &(&PreviewCacheKey, &CachedPreviewEntry)| {
                    v.get_last_used_tick()
                })
                .map(|(k, _): (&PreviewCacheKey, &CachedPreviewEntry)| k.clone());
            let Some(evict_k) = oldest_key else {
                break;
            };
            if let Some(removed) = self.get_mut_preview_cache().remove(&evict_k) {
                let sub: usize = self
                    .get_preview_cache_bytes()
                    .saturating_sub(removed.get_data_base64().len());
                self.set_preview_cache_bytes(sub);
            }
        }
        let next_bytes: usize = self.get_preview_cache_bytes().saturating_add(new_bytes);
        self.set_preview_cache_bytes(next_bytes);
        self.get_mut_preview_cache().insert(key, entry);
    }

    /// Looks up a cached rendered scopes PNG chart and refreshes its LRU timestamp.
    ///
    /// # Arguments
    /// - `&ScopesPngCacheKey` - Scopes PNG cache key `(session_id, revision, time_bits)`.
    ///
    /// # Returns
    /// `Option<Arc<String>>` - Shared Base64 scopes PNG string on hit.
    pub(crate) fn get_cached_scopes_png(&mut self, key: &ScopesPngCacheKey) -> Option<Arc<String>> {
        if !self.get_scopes_png_cache().contains_key(key) {
            return None;
        }
        let tick: u64 = self.next_lru_tick();
        let entry: &mut CachedScopesPng = self.get_mut_scopes_png_cache().get_mut(key)?;
        entry.set_last_used_tick(tick);
        Some(Arc::clone(entry.get_data_base64()))
    }

    /// Inserts a rendered scopes PNG chart into the bounded LRU cache.
    ///
    /// # Arguments
    /// - `ScopesPngCacheKey` - Scopes PNG cache key.
    /// - `Arc<String>` - Shared Base64 scopes PNG string.
    pub(crate) fn insert_cached_scopes_png(
        &mut self,
        key: ScopesPngCacheKey,
        data_base64: Arc<String>,
    ) {
        let tick: u64 = self.next_lru_tick();
        if self.get_scopes_png_cache().len() >= MAX_SCOPES_PNG_CACHE_ENTRIES
            && !self.get_scopes_png_cache().contains_key(&key)
        {
            let oldest: Option<ScopesPngCacheKey> = self
                .get_scopes_png_cache()
                .iter()
                .min_by_key(|(_, v): &(&ScopesPngCacheKey, &CachedScopesPng)| {
                    v.get_last_used_tick()
                })
                .map(|(k, _): (&ScopesPngCacheKey, &CachedScopesPng)| k.clone());
            if let Some(evict_k) = oldest {
                self.get_mut_scopes_png_cache().remove(&evict_k);
            }
        }
        self.get_mut_scopes_png_cache().insert(
            key,
            CachedScopesPng {
                data_base64,
                last_used_tick: tick,
            },
        );
    }

    /// Evicts all cached broadcast scopes, encoded previews and scopes PNGs associated with one session ID.
    ///
    /// # Arguments
    /// - `&str` - Session identifier whose cached artifacts should be invalidated.
    pub(crate) fn evict_scopes_for_session(&mut self, sid: &str) {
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

    /// Clears all cached broadcast scopes, encoded previews and scopes PNGs across every session.
    pub(crate) fn clear_scopes_cache(&mut self) {
        self.get_mut_scopes_cache().clear();
        self.get_mut_preview_cache().clear();
        self.set_preview_cache_bytes(0);
        self.get_mut_scopes_png_cache().clear();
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

    /// Validates sandbox session-count and memory budgets atomically for attaching multiple sessions at once.
    ///
    /// # Arguments
    /// - `&[(&str, usize)]` - Pairs of `(session_id, estimated_bytes)` to be created or replaced.
    ///
    /// # Returns
    /// `Result<(), String>` - `Ok(())` when the combined batch fits within sandbox limits.
    pub(crate) fn check_multi_session_budget(&self, items: &[(&str, usize)]) -> Result<(), String> {
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        let mut new_count: usize = 0;
        let mut replaced_bytes: usize = 0;
        let mut added_bytes: usize = 0;
        for &(sid, new_bytes) in items {
            added_bytes = added_bytes.saturating_add(new_bytes);
            if seen.insert(sid) {
                match self.get_sessions().get(sid) {
                    Some(entry) => {
                        replaced_bytes = replaced_bytes
                            .saturating_add(sandbox::estimate_payload_bytes(entry.get_payload()));
                    }
                    None => {
                        new_count += 1;
                    }
                }
            }
        }
        let max_sessions: usize = self.get_sandbox().get_max_sessions();
        if self.get_sessions().len().saturating_add(new_count) > max_sessions {
            return Err(format!(
                "{ERR_BUDGET_SESSIONS} (max_sessions={max_sessions})"
            ));
        }
        let projected: usize = self
            .estimated_memory_bytes()
            .saturating_sub(replaced_bytes)
            .saturating_add(added_bytes);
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
        let depth: usize = self.get_call_depth();
        if depth >= MAX_CALL_DEPTH {
            return AgentResponse::failure(
                tool,
                req_sid,
                format!("{ERR_MAX_CALL_DEPTH} (max={MAX_CALL_DEPTH})"),
            );
        }
        self.set_call_depth(depth + 1);
        let resp: AgentResponse = if tool == TOOL_PIPELINE_RUN {
            self.run_pipeline(req_sid.clone(), &args)
        } else if tool == TOOL_PIPELINE_BENCHMARK {
            self.benchmark_pipeline(req_sid.clone(), &args)
        } else if tool == TOOL_MACRO_PLAY {
            dispatch::play_macro_response(self, req_sid.clone(), &args)
        } else {
            match dispatch::route_tool(self, &tool, req_sid.as_deref(), &args) {
                Ok((sid, rev, result)) => AgentResponse::success(tool.clone(), sid, rev, result),
                Err(err) => AgentResponse::failure(tool.clone(), req_sid.clone(), err),
            }
        };
        self.set_call_depth(depth);
        if depth == 0 && resp.get_ok() && !tool.starts_with(PREFIX_MACRO_TOOL) {
            let should_record: bool = match self.active_recording() {
                Some(rec) => match rec.session_id() {
                    Some(rec_sid) => {
                        resp.session_id() == Some(rec_sid) || req_sid.as_deref() == Some(rec_sid)
                    }
                    None => true,
                },
                None => false,
            };
            if should_record && let Some(rec) = self.get_mut_active_recording().as_mut() {
                rec.get_mut_steps().push(MacroStep {
                    tool,
                    args,
                    guard: None,
                });
            }
        }
        resp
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
        let initial_sid: Option<String> =
            req_sid.or_else(|| self.active_session().map(str::to_string));
        self.dry_run_pipeline_depth(initial_sid, steps, 0, None)
    }

    /// Validates batch pipeline steps against a fresh virtual photo session independent of the active session.
    ///
    /// # Arguments
    /// - `&[Value]` - Candidate batch pipeline steps.
    ///
    /// # Returns
    /// `AgentResponse` - Dry-run validation summary or pinpoint step failure.
    pub(crate) fn dry_run_batch_steps(&self, steps: &[Value]) -> AgentResponse {
        let virtual_sid: String = format!("{PREFIX_PHOTO_SESSION}batch-dry");
        self.dry_run_pipeline_depth(Some(virtual_sid), steps, 0, Some(true))
    }

    /// Validates reusable preset steps without binding to whatever session currently happens to be active.
    ///
    /// # Arguments
    /// - `&[Value]` - Candidate preset pipeline steps.
    ///
    /// # Returns
    /// `AgentResponse` - Dry-run validation summary or pinpoint step failure.
    pub(crate) fn dry_run_standalone_steps(&self, steps: &[Value]) -> AgentResponse {
        self.dry_run_pipeline_depth(None, steps, 0, None)
    }

    /// Validates a pipeline step array at a tracked nesting depth to guard against recursive cycles.
    ///
    /// # Arguments
    /// - `Option<String>` - Resolved initial target session ID (or `None` for session-agnostic validation).
    /// - `&[Value]` - Candidate pipeline steps.
    /// - `usize` - Current nesting depth.
    /// - `Option<bool>` - Optional virtual session kind (`Some(true)` = photo, `Some(false)` = video) for `initial_sid`.
    ///
    /// # Returns
    /// `AgentResponse` - Dry-run validation summary or pinpoint step failure.
    fn dry_run_pipeline_depth(
        &self,
        initial_sid: Option<String>,
        steps: &[Value],
        depth: usize,
        virtual_is_photo: Option<bool>,
    ) -> AgentResponse {
        if depth >= MAX_CALL_DEPTH {
            return dry_run_failure(
                0,
                initial_sid,
                format!("{ERR_MAX_CALL_DEPTH} (max={MAX_CALL_DEPTH})"),
            );
        }
        let mut session_is_photo: BTreeMap<String, bool> = self
            .get_sessions()
            .iter()
            .map(|(k, v): (&String, &SessionEntry)| {
                let is_photo: bool = matches!(v.get_payload(), SessionPayload::Photo(_));
                (k.clone(), is_photo)
            })
            .collect();
        if let Some(ref vsid) = initial_sid
            && let Some(is_photo) = virtual_is_photo
        {
            session_is_photo.insert(vsid.clone(), is_photo);
        }
        let mut current_sid: Option<String> = initial_sid;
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
            if let Err(err) =
                validate_step_sandbox_paths(self.get_sandbox(), step_tool, &step_args, depth)
            {
                return dry_run_failure(idx, current_sid, err);
            }
            if (step_tool == TOOL_PIPELINE_RUN || step_tool == TOOL_PIPELINE_BENCHMARK)
                && let Some(nested_steps) = step_args.get(KEY_STEPS).and_then(Value::as_array)
            {
                let nested_check: AgentResponse = self.dry_run_pipeline_depth(
                    current_sid.clone(),
                    nested_steps,
                    depth + 1,
                    virtual_is_photo,
                );
                if !nested_check.get_ok() {
                    return dry_run_failure(
                        idx,
                        current_sid,
                        nested_check.error().unwrap_or(ERR_UNKNOWN_TOOL).to_string(),
                    );
                }
            }
            if step_tool == TOOL_PARALLEL_EXECUTE
                && let Some(tasks) = step_args.get(KEY_ARG_TASKS).and_then(Value::as_array)
            {
                for task in tasks {
                    let Some(task_tool) = task.get(KEY_TOOL).and_then(Value::as_str) else {
                        return dry_run_failure(idx, current_sid, ERR_STEP_TOOL_NAME.to_string());
                    };
                    let task_args: Value = task
                        .get(KEY_ARGS)
                        .cloned()
                        .unwrap_or_else(|| Value::Object(Map::new()));
                    if let Err(err) = ToolCatalog::validate_args(task_tool, &task_args) {
                        return dry_run_failure(idx, current_sid, err);
                    }
                    let task_sid: Option<&str> = task
                        .get(KEY_SESSION_ID)
                        .and_then(Value::as_str)
                        .or_else(|| task_args.get(KEY_SESSION_ID).and_then(Value::as_str));
                    if let Err((err_sid, err_msg)) = validate_dry_run_transfer_step(
                        task_tool,
                        &task_args,
                        task_sid.or(current_sid.as_deref()),
                        &session_is_photo,
                    ) {
                        return dry_run_failure(idx, err_sid.or(current_sid), err_msg);
                    }
                    if let Some(sid_str) = task_sid
                        && let Some(&is_photo) = session_is_photo.get(sid_str)
                    {
                        let exp_v: bool = tool_expects_video(task_tool, &task_args);
                        let exp_p: bool = tool_expects_photo(task_tool, &task_args);
                        if (exp_v && is_photo) || (exp_p && !is_photo) {
                            return dry_run_failure(
                                idx,
                                Some(sid_str.to_string()),
                                format!("{ERR_DOMAIN_MISMATCH}: {task_tool}"),
                            );
                        }
                    }
                }
            }
            if step_tool == TOOL_PARALLEL_MAP_SESSIONS
                && let Some(inner_tool) = step_args.get(KEY_TOOL).and_then(Value::as_str)
            {
                let inner_args: Value = step_args
                    .get(KEY_ARGS)
                    .cloned()
                    .unwrap_or_else(|| Value::Object(Map::new()));
                if let Err(err) = ToolCatalog::validate_args(inner_tool, &inner_args) {
                    return dry_run_failure(idx, current_sid, err);
                }
            }
            if step_tool == TOOL_JOBS_SUBMIT
                && let Some(inner_tool) = step_args.get(KEY_TOOL).and_then(Value::as_str)
            {
                if inner_tool == TOOL_JOBS_SUBMIT || inner_tool == TOOL_JOBS_AWAIT {
                    return dry_run_failure(idx, current_sid, ERR_RECURSIVE_JOB.to_string());
                }
                let inner_args: Value = step_args
                    .get(KEY_ARGS)
                    .cloned()
                    .unwrap_or_else(|| Value::Object(Map::new()));
                if let Err(err) = ToolCatalog::validate_args(inner_tool, &inner_args) {
                    return dry_run_failure(idx, current_sid, err);
                }
            }
            let step_sid: Option<String> = step_args
                .get(KEY_SESSION_ID)
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| current_sid.clone());
            if let Err((err_sid, err_msg)) = validate_dry_run_transfer_step(
                step_tool,
                &step_args,
                step_sid.as_deref(),
                &session_is_photo,
            ) {
                return dry_run_failure(idx, err_sid.or(current_sid), err_msg);
            }
            if let Some(ref sid_str) = step_sid
                && let Some(&is_photo) = session_is_photo.get(sid_str)
            {
                let expects_video: bool = tool_expects_video(step_tool, &step_args);
                let expects_photo: bool = tool_expects_photo(step_tool, &step_args);
                if (expects_video && is_photo) || (expects_photo && !is_photo) {
                    return dry_run_failure(
                        idx,
                        Some(sid_str.clone()),
                        format!("{ERR_DOMAIN_MISMATCH}: {step_tool}"),
                    );
                }
            }
            if let Err(err) = register_dry_run_virtual_sessions(
                idx,
                step_tool,
                &step_args,
                step_sid.as_deref(),
                &mut current_sid,
                &mut session_is_photo,
            ) {
                return dry_run_failure(idx, current_sid, err);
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
        let backup_macros: BTreeMap<String, AgentMacro> = self.get_macros().clone();
        let backup_ui_state: UiViewState = self.ui_bridge_state();
        let total: usize = steps.len();
        let mut results: Vec<Value> = Vec::with_capacity(total);
        let mut current_sid: Option<String> = req_sid.clone();
        let mut final_rev: u64 = 0;
        for (idx, step) in steps.iter().enumerate() {
            if self.is_cancelled() {
                self.set_sessions(backup_sessions);
                self.set_active_session(backup_active);
                self.set_next_session_num(backup_next);
                self.set_presets(backup_presets);
                self.set_macros(backup_macros);
                self.sync_external_ui_state(backup_ui_state);
                self.clear_scopes_cache();
                let mut err_obj: Map<String, Value> = Map::new();
                err_obj.insert(KEY_STEP_INDEX.to_string(), Value::from(idx));
                err_obj.insert(KEY_ROLLED_BACK.to_string(), Value::Bool(true));
                let mut fail: AgentResponse = AgentResponse::failure(
                    TOOL_PIPELINE_RUN.to_string(),
                    current_sid,
                    ERR_JOB_CANCELLED.to_string(),
                );
                fail.set_result(Value::Object(err_obj));
                return fail;
            }
            let Some(step_tool) = step.get(KEY_TOOL).and_then(Value::as_str) else {
                self.set_sessions(backup_sessions);
                self.set_active_session(backup_active);
                self.set_next_session_num(backup_next);
                self.set_presets(backup_presets);
                self.set_macros(backup_macros);
                self.sync_external_ui_state(backup_ui_state);
                self.clear_scopes_cache();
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
                self.set_macros(backup_macros);
                self.sync_external_ui_state(backup_ui_state);
                self.clear_scopes_cache();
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

    /// Benchmarks a multi-step tool pipeline over `iterations`, reporting per-step wall-clock milliseconds.
    ///
    /// # Arguments
    /// - `Option<String>` - Optional target session ID.
    /// - `&Value` - Benchmark arguments (`steps`, optional `iterations`, `restore_after`).
    ///
    /// # Returns
    /// `AgentResponse` - Timing report or rolled-back failure envelope.
    pub(crate) fn benchmark_pipeline(
        &mut self,
        req_sid: Option<String>,
        args: &Value,
    ) -> AgentResponse {
        let Some(steps) = args.get(KEY_STEPS).and_then(Value::as_array) else {
            return AgentResponse::failure(
                TOOL_PIPELINE_BENCHMARK.to_string(),
                req_sid,
                ERR_BENCH_STEPS.to_string(),
            );
        };
        if steps.is_empty() {
            return AgentResponse::failure(
                TOOL_PIPELINE_BENCHMARK.to_string(),
                req_sid,
                ERR_BENCH_STEPS.to_string(),
            );
        }
        let iterations: usize = args
            .get(KEY_ITERATIONS)
            .and_then(Value::as_u64)
            .map_or(1, |v: u64| v.clamp(1, 100) as usize);
        let restore_after: bool = args
            .get(KEY_RESTORE_AFTER)
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let backup_sessions: BTreeMap<String, SessionEntry> = self.get_sessions().clone();
        let backup_active: Option<String> = self.active_session().map(str::to_string);
        let backup_next: u64 = self.get_next_session_num();
        let backup_presets: BTreeMap<String, AgentPreset> = self.get_presets().clone();
        let backup_macros: BTreeMap<String, AgentMacro> = self.get_macros().clone();
        let backup_ui_state: UiViewState = self.ui_bridge_state();
        let step_count: usize = steps.len();
        let mut step_sums: Vec<f64> = vec![0.0; step_count];
        let mut step_mins: Vec<f64> = vec![f64::INFINITY; step_count];
        let mut step_maxs: Vec<f64> = vec![0.0; step_count];
        let mut step_names: Vec<String> = vec![String::new(); step_count];
        let mut cumulative_ms: f64 = 0.0;
        let mut final_sid: Option<String> = req_sid.clone();
        let mut final_rev: u64 = 0;
        for iter_idx in 0..iterations {
            if iter_idx > 0 {
                self.set_sessions(backup_sessions.clone());
                self.set_active_session(backup_active.clone());
                self.set_next_session_num(backup_next);
                self.set_presets(backup_presets.clone());
                self.set_macros(backup_macros.clone());
                self.sync_external_ui_state(backup_ui_state.clone());
                self.clear_scopes_cache();
            }
            let mut current_sid: Option<String> = req_sid.clone();
            let iter_start: BenchTimer = bench_start();
            for (idx, step) in steps.iter().enumerate() {
                let Some(step_tool) = step.get(KEY_TOOL).and_then(Value::as_str) else {
                    self.set_sessions(backup_sessions);
                    self.set_active_session(backup_active);
                    self.set_next_session_num(backup_next);
                    self.set_presets(backup_presets);
                    self.set_macros(backup_macros);
                    self.sync_external_ui_state(backup_ui_state);
                    self.clear_scopes_cache();
                    return AgentResponse::failure(
                        TOOL_PIPELINE_BENCHMARK.to_string(),
                        current_sid,
                        ERR_STEP_TOOL_NAME.to_string(),
                    );
                };
                step_names[idx] = step_tool.to_string();
                let step_args: Value = step
                    .get(KEY_ARGS)
                    .cloned()
                    .unwrap_or_else(|| Value::Object(Map::new()));
                let step_sid: Option<String> = step_args
                    .get(KEY_SESSION_ID)
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .or_else(|| current_sid.clone());
                let step_start: BenchTimer = bench_start();
                let resp: AgentResponse = self.call(AgentRequest::new(
                    step_tool.to_string(),
                    step_sid,
                    step_args,
                ));
                let step_ms: f64 = bench_elapsed_ms(step_start);
                if !resp.get_ok() {
                    self.set_sessions(backup_sessions);
                    self.set_active_session(backup_active);
                    self.set_next_session_num(backup_next);
                    self.set_presets(backup_presets);
                    self.set_macros(backup_macros);
                    self.sync_external_ui_state(backup_ui_state);
                    self.clear_scopes_cache();
                    let mut err_obj: Map<String, Value> = Map::new();
                    err_obj.insert(KEY_STEP_INDEX.to_string(), Value::from(idx));
                    err_obj.insert(KEY_ROLLED_BACK.to_string(), Value::Bool(true));
                    let msg: String = resp.error().unwrap_or(ERR_UNKNOWN_TOOL).to_string();
                    let mut fail: AgentResponse = AgentResponse::failure(
                        TOOL_PIPELINE_BENCHMARK.to_string(),
                        current_sid,
                        msg,
                    );
                    fail.set_result(Value::Object(err_obj));
                    return fail;
                }
                step_sums[idx] += step_ms;
                if step_ms < step_mins[idx] {
                    step_mins[idx] = step_ms;
                }
                if step_ms > step_maxs[idx] {
                    step_maxs[idx] = step_ms;
                }
                if let Some(sid) = resp.session_id() {
                    current_sid = Some(sid.to_string());
                }
                final_rev = resp.get_revision();
            }
            cumulative_ms += bench_elapsed_ms(iter_start);
            final_sid = current_sid;
        }
        if restore_after {
            self.set_sessions(backup_sessions);
            self.set_active_session(backup_active);
            self.set_next_session_num(backup_next);
            self.set_presets(backup_presets);
            self.set_macros(backup_macros);
            self.sync_external_ui_state(backup_ui_state);
            self.clear_scopes_cache();
            final_rev = final_sid
                .as_deref()
                .and_then(|id: &str| self.get_sessions().get(id))
                .map_or(0, |e: &SessionEntry| e.get_revision());
        }
        let iters_f: f64 = iterations as f64;
        let step_rows: Vec<Value> = (0..step_count)
            .map(|idx: usize| {
                let mut m: Map<String, Value> = Map::new();
                m.insert(KEY_INDEX_FIELD.to_string(), Value::from(idx));
                m.insert(KEY_TOOL.to_string(), Value::String(step_names[idx].clone()));
                m.insert(
                    KEY_DURATION_MS.to_string(),
                    Value::from(step_sums[idx] / iters_f),
                );
                let min_v: f64 = if step_mins[idx].is_finite() {
                    step_mins[idx]
                } else {
                    0.0
                };
                m.insert(KEY_MIN_MS.to_string(), Value::from(min_v));
                m.insert(KEY_MAX_MS.to_string(), Value::from(step_maxs[idx]));
                m.insert(KEY_STEP_OK.to_string(), Value::Bool(true));
                Value::Object(m)
            })
            .collect();
        let mut out: Map<String, Value> = Map::new();
        out.insert(KEY_ITERATIONS.to_string(), Value::from(iterations));
        out.insert(KEY_RESTORE_AFTER.to_string(), Value::Bool(restore_after));
        out.insert(
            KEY_TOTAL_MS.to_string(),
            Value::from(cumulative_ms / iters_f),
        );
        out.insert(KEY_CUMULATIVE_MS.to_string(), Value::from(cumulative_ms));
        out.insert(KEY_STEPS.to_string(), Value::Array(step_rows));
        AgentResponse::success(
            TOOL_PIPELINE_BENCHMARK.to_string(),
            final_sid,
            final_rev,
            Value::Object(out),
        )
    }
}
