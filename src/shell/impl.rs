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
        let initial: Arc<Snapshot> = compose(document);
        let mut editor: Option<Desk> = None;
        let _: NodeId = app.mount(|| {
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
    /// Check for edits or unfinished work before a browser or native exit.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether leaving immediately could discard work.
    pub fn has_unsaved_changes(&self) -> bool {
        let desk: Desk = self.get_desk();
        desk.dirty.get_untracked()
            || desk.busy.get_untracked()
            || desk.draft.get_untracked().is_some()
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
