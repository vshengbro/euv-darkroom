use super::*;

/// Inherent implementation of [`Darkroom`].
impl Darkroom {
    /// Construct and mount a windowed or offscreen photography editor.
    ///
    /// # Arguments
    ///
    /// - `u32` - Window width.
    /// - `u32` - Window height.
    /// - `bool` - Use an offscreen surface.
    ///
    /// # Returns
    ///
    /// - `Result<App, String>`: Mounted application or platform error.
    pub fn studio_app(width: u32, height: u32, headless: bool) -> Result<App, String> {
        Self::session(width, height, headless).map(|studio: Studio| studio.app)
    }

    /// Construct an editor retaining the document signals for host close requests.
    ///
    /// # Arguments
    ///
    /// - `u32` - Window width.
    /// - `u32` - Window height.
    /// - `bool` - Whether to run offscreen.
    ///
    /// # Returns
    ///
    /// - `Result<Studio, String>` - Application runtime and its own close guard.
    pub fn session(width: u32, height: u32, headless: bool) -> Result<Studio, String> {
        Self::mount_document(width, height, headless, sample()?, READY)
    }

    /// Mount a decoded document directly, without decoding the demonstration image.
    ///
    /// # Arguments
    ///
    /// - `u32` - Window width.
    /// - `u32` - Window height.
    /// - `bool` - Whether to use an offscreen surface.
    /// - `Document` - Owned document with its linear pixels and layers intact.
    ///
    /// # Returns
    ///
    /// - `Result<Studio, String>` - Mounted editor or platform error.
    pub fn session_with_document(
        width: u32,
        height: u32,
        headless: bool,
        document: Document,
    ) -> Result<Studio, String> {
        Self::mount_document(width, height, headless, document, DONE)
    }

    /// Start a native editor with a file and its source capture information.
    ///
    /// # Arguments
    ///
    /// - `u32` - Window width.
    /// - `u32` - Window height.
    /// - `bool` - Mount an offscreen window.
    /// - `&Path` - Local photo or project, never modified.
    ///
    /// # Returns
    ///
    /// - `Result<Studio, String>` - Initialized session or read, decode or platform error.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn session_with_file(
        width: u32,
        height: u32,
        headless: bool,
        path: &Path,
    ) -> Result<Studio, String> {
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        #[cfg(not(target_env = "ohos"))]
        {
            let ext: String = suffix(path);
            if ext == video_studio::VS_EXT_DVID {
                let text: String =
                    fs::read_to_string(path).map_err(|e: io::Error| e.to_string())?;
                let proj: TimelineProject = TimelineProject::from_json(&text)?;
                let first_clip: u64 = proj
                    .get_video_tracks()
                    .iter()
                    .flat_map(|t: &VideoTrack| t.get_clips().iter())
                    .next()
                    .map_or(0, |c: &VideoClip| c.get_id());
                let mut vs: VideoSession = VideoSession::new(proj);
                vs.mark_saved();
                let placeholder: Document = Document::new(Rgba32FImage::from_pixel(
                    64,
                    36,
                    Rgba([0.05, 0.06, 0.08, 1.0]),
                ))?;
                let studio: Studio =
                    Self::session_with_document(width, height, headless, placeholder)?;
                let d: Desk = studio.get_desk();
                d.attach_shared_video_pools(&mut vs);
                let _: bool = d.extras.video_clip.set(first_clip);
                let _: bool = d.extras.video.set(vs);
                let _: bool = d.extras.workspace.set(WorkspaceMode::VideoStudio);
                video_studio::refresh_video_frame_sync(d);
                d.message(video_studio::VS_STATUS_READY);
                return Ok(studio);
            }
            if ext == clip::EXTENSION || movie::INPUT_EXTENSIONS.contains(&ext.as_str()) {
                return cut::open_clip(width, height, headless, path);
            }
        }
        let (doc, camera): (Document, CameraInfo) =
            import_photos([read_source(path.to_owned())].into_iter(), None)?;
        let studio: Studio = Self::session_with_document(width, height, headless, doc)?;
        studio.get_desk().camera.set_if_changed(camera);
        Ok(studio)
    }

    /// Mount the first snapshot and select the matching startup message.
    ///
    /// # Arguments
    ///
    /// - `u32` - Window width.
    /// - `u32` - Window height.
    /// - `bool` - Whether to use an offscreen surface.
    /// - `Document` - Initial document.
    /// - `&str` - Startup status when no tone mapping is applied.
    ///
    /// # Returns
    ///
    /// - `Result<Studio, String>` - Mounted editor or platform error.
    fn mount_document(
        width: u32,
        height: u32,
        headless: bool,
        document: Document,
        message: &str,
    ) -> Result<Studio, String> {
        let mut win: WindowConfig = WindowConfig::default();
        win.set_title(WINDOW.to_string()).set_size(width, height);
        let mut cfg: AppConfig = AppConfig::default();
        cfg.set_window(win).set_mode(if headless {
            AppMode::Headless
        } else {
            AppMode::Windowed
        });
        let mut app: App = App::new(cfg).map_err(|e: PlatformError| format!("{e:?}"))?;
        app.get_mut_renderer()
            .get_mut_software()
            .set_font_provider(NativeSystemFont::system());
        let initial: Arc<Snapshot> = compose(document);
        let mut editor: Option<Desk> = None;
        let _: NodeId = app.mount(|| {
            let theme_state: UiThemeState =
                UiThemeState::new(DesignScheme::Shadcn, ThemeMode::Dark);
            UiThemeState::provide(theme_state);
            let ready: &str = if initial.mapped.is_some() {
                DISPLAY_ONLY
            } else {
                message
            };
            let desk: Desk = Desk::create(initial);
            desk.message(ready);
            editor = Some(desk);
            mount(desk)
        });
        let desk: Desk = editor.ok_or(ABORT)?;
        Ok(Studio { app, desk })
    }
}

/// Protect windowed applications and browser sessions from accidental dismissal.
impl Studio {
    /// Returns the complete self-describing JSON Schema catalog for AI Agents.
    ///
    /// # Returns
    /// - `String` - JSON array of tool schemas.
    pub fn agent_schema() -> String {
        ToolCatalog::schema_json()
    }

    /// Returns the live single-process workspace RAM footprint in bytes across all open projects and shared video frame caches.
    ///
    /// # Returns
    /// - `u64` - Total workspace memory footprint in bytes.
    pub fn workspace_ram_bytes(&self) -> u64 {
        self.get_desk().total_workspace_ram_bytes()
    }

    /// Returns a live atomic telemetry snapshot of Studio's shared multi-project [`VideoWorkspaceCache`].
    ///
    /// # Returns
    /// - `WorkspaceCacheStats` - Resident bytes, entry count, hits, misses, evictions, and budgets.
    pub fn workspace_video_cache_stats(&self) -> WorkspaceCacheStats {
        self.get_desk()
            .get_extras()
            .get_video_cache()
            .get_untracked()
            .stats()
    }

    /// Executes an `AgentRequest` JSON payload live against this mounted GUI Studio session.
    ///
    /// # Arguments
    /// - `&str` - JSON-encoded `AgentRequest` (including atomic `pipeline.run` transactions).
    ///
    /// # Returns
    /// - `String` - Serialized JSON `AgentResponse`.
    pub fn dispatch_agent_json(&mut self, request_json: &str) -> String {
        agent_ui::dispatch_live_json(self.get_desk(), request_json)
    }

    /// Executes a single MCP JSON-RPC 2.0 request line live against this mounted GUI Studio session.
    ///
    /// # Arguments
    /// - `&str` - Incoming JSON-RPC 2.0 line.
    ///
    /// # Returns
    /// - `Option<String>` - Serialized JSON-RPC response line, or `None` for notifications.
    pub fn dispatch_mcp_line(&mut self, line: &str) -> Option<String> {
        agent_ui::dispatch_live_mcp(self.get_desk(), line)
    }

    /// Open one or more desktop-dropped local files (photos, RAW, PSD, `.darkroom`, or `.dvid`).
    ///
    /// # Arguments
    ///
    /// - `&[PathBuf]` - Local paths dropped onto the desktop application window.
    ///
    /// # Returns
    ///
    /// - `Result<usize, String>`: Count of successfully loaded files or an error message.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open_dropped_paths(&mut self, paths: &[PathBuf]) -> Result<usize, String> {
        if paths.is_empty() {
            return Ok(0);
        }
        let d: Desk = self.get_desk();
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        #[cfg(not(target_env = "ohos"))]
        if paths.len() == 1 && suffix(&paths[0]) == video_studio::VS_EXT_DVID {
            let text: String =
                fs::read_to_string(&paths[0]).map_err(|e: io::Error| e.to_string())?;
            let proj: TimelineProject = TimelineProject::from_json(&text)?;
            let first_clip: u64 = proj
                .get_video_tracks()
                .iter()
                .flat_map(|t: &VideoTrack| t.get_clips().iter())
                .next()
                .map_or(0, |c: &VideoClip| c.get_id());
            let mut vs: VideoSession = VideoSession::new(proj);
            d.attach_shared_video_pools(&mut vs);
            vs.mark_saved();
            let _: bool = d.extras.video_clip.set(first_clip);
            let _: bool = d.extras.video.set(vs);
            let _: bool = d.extras.workspace.set(WorkspaceMode::VideoStudio);
            video_studio::refresh_video_frame_sync(d);
            d.message(i18n::t_untracked(d, i18n::L_VS_DROP_LOADED));
            return Ok(1);
        }
        let batch: Result<(Document, CameraInfo), String> =
            import_photos(paths.iter().map(|p: &PathBuf| read_source(p.clone())), None);
        let mode: ScreenMapping = d.screen_mapping();
        match batch {
            Ok((doc, camera)) => {
                d.add_doc_tab();
                let snap: Arc<Snapshot> = compose_for(doc, mode);
                d.accept(snap, true);
                d.dirty.set(true);
                if !camera.is_empty() {
                    d.camera.set_if_changed(camera);
                }
            }
            Err(_) => {
                for path in paths {
                    let (doc, camera): (Document, CameraInfo) =
                        import_photos([read_source(path.clone())].into_iter(), None)?;
                    d.add_doc_tab();
                    let snap: Arc<Snapshot> = compose_for(doc, mode);
                    d.accept(snap, true);
                    d.dirty.set(true);
                    if !camera.is_empty() {
                        d.camera.set_if_changed(camera);
                    }
                }
            }
        }
        d.message(i18n::t_untracked(d, i18n::L_VS_DROP_LOADED));
        Ok(paths.len())
    }

    /// Check for edits or unfinished work before a browser or native exit.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether leaving immediately could discard work.
    pub fn has_unsaved_changes(&self) -> bool {
        let desk: Desk = self.get_desk();
        let any_tab_dirty: bool = desk
            .extras
            .tabs
            .with_ref(|tabs: &Vec<DocumentTab>| tabs.iter().any(|t: &DocumentTab| t.dirty));
        let any_tab_job: bool = desk
            .extras
            .project_jobs
            .with_ref(|jobs: &BTreeMap<u64, ProjectJobState>| !jobs.is_empty());
        desk.dirty.get_untracked()
            || any_tab_dirty
            || any_tab_job
            || desk.busy.get_untracked()
            || desk.draft.get_untracked().is_some()
            || desk.extras.video.get_untracked().is_dirty()
    }

    /// After a close event stops the loop, resume with the same document if needed.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether the host must continue running this application.
    pub fn protect_close(&mut self) -> bool {
        if self.get_app().get_running() || !self.has_unsaved_changes() {
            return self.get_app().get_running();
        }
        let d: Desk = self.get_desk();
        self.get_mut_app()
            .dispatch_system_event(SystemEvent::Foreground);
        let _: bool = d.replace_guard.set_if_changed(None);
        if d.busy.get_untracked() {
            d.message(WAIT_MSG);
            d.resume_job();
        } else {
            d.replace_guard.set(Some(Pending::Close));
            d.message(PROTECT);
        }
        true
    }
}
