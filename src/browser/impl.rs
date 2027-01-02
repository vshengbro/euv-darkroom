use super::*;

#[wasm_bindgen]
/// Inherent implementation of [`WebStudio`].
impl WebStudio {
    #[wasm_bindgen(constructor)]
    /// Mount an offscreen editor with browser font support.
    ///
    /// # Arguments
    ///
    /// - `u32` - Initial width.
    /// - `u32` - Initial height.
    ///
    /// # Returns
    ///
    /// - `Result<Self, String>`: Browser-backed editor.
    pub fn new(width: u32, height: u32) -> Result<Self, String> {
        let mut studio: Studio = Darkroom::session(width, height, true)?;
        studio
            .get_mut_app()
            .get_mut_renderer()
            .get_mut_software()
            .set_font_provider(NativeSystemFont::system());
        Ok(Self { studio })
    }

    /// Encode transferred layers in a worker without constructing a UI instance.
    ///
    /// # Arguments
    ///
    /// - `u32` - Canvas width.
    /// - `u32` - Canvas height.
    /// - `usize` - Visible frame count.
    /// - `u32` - Frame duration in milliseconds.
    /// - `Function` - Pull callback providing one frame per promise.
    ///
    /// # Returns
    ///
    /// - `Result<Vec<u8>, String>` - Completed GIF or an encoding or transfer error.
    pub async fn encode_gif(
        w: u32,
        h: u32,
        count: usize,
        delay: u32,
        next: Function,
    ) -> Result<Vec<u8>, String> {
        filmstrip::validate(w, h, count, delay)?;
        let mut bytes: Vec<u8> = Vec::new();
        let mut encoder: GifEncoder<&mut Vec<u8>> = filmstrip::start(&mut bytes)?;
        for _ in 0..count {
            let request: Promise = next
                .call0(&JsValue::UNDEFINED)
                .and_then(JsCast::dyn_into)
                .map_err(|_: JsValue| WEB_ERROR)?;
            let data: Array = JsFuture::from(request)
                .await
                .and_then(JsCast::dyn_into)
                .map_err(|_: JsValue| WEB_ERROR)?;
            let layer: Layer = filmstrip::received_frame(data, w, h)?;
            filmstrip::append(&mut encoder, &layer, delay)?;
        }
        drop(encoder);
        Ok(bytes)
    }
    /// Returns the full self-describing JSON Schema catalog for Web AI Agents.
    ///
    /// # Returns
    ///
    /// - `String` - JSON array of all internal Darkroom agent tools.
    pub fn agent_schema(&self) -> String {
        Studio::agent_schema()
    }

    /// Dispatches an `AgentRequest` JSON payload live against this WebStudio session and bidirectional UI bridge.
    ///
    /// # Arguments
    ///
    /// - `&str` - JSON-encoded `AgentRequest` (including `ui.*`, `macro.*`, and atomic `pipeline.run`).
    ///
    /// # Returns
    ///
    /// - `String` - Serialized `AgentResponse` JSON.
    pub fn dispatch_agent_json(&mut self, request_json: &str) -> String {
        self.get_mut_studio().dispatch_agent_json(request_json)
    }

    /// Dispatches an `AgentRequest` JSON payload live against this WebStudio session.
    ///
    /// # Arguments
    ///
    /// - `&str` - JSON-encoded `AgentRequest` (including atomic `pipeline.run`).
    ///
    /// # Returns
    ///
    /// - `String` - Serialized `AgentResponse` JSON.
    pub fn agent_call(&mut self, request_json: &str) -> String {
        self.dispatch_agent_json(request_json)
    }

    /// Handles a single MCP JSON-RPC 2.0 request line live against this WebStudio session.
    ///
    /// # Arguments
    ///
    /// - `&str` - Incoming JSON-RPC 2.0 message line.
    ///
    /// # Returns
    ///
    /// - `Option<String>` - JSON-RPC response line or `None` for notifications.
    pub fn mcp_handle(&mut self, line: &str) -> Option<String> {
        self.get_mut_studio().dispatch_mcp_line(line)
    }

    /// Read the current unload state instead of caching the last rendered frame.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether the browser should ask before leaving.
    pub fn has_unsaved_changes(&self) -> bool {
        self.get_studio().has_unsaved_changes()
    }

    /// Update the backing surface after a browser viewport change.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Current browser app.
    /// - `u32` - Logical width.
    /// - `u32` - Logical height.
    /// - `f32` - Pixel ratio.
    pub fn resize(&mut self, width: u32, height: u32, scale: f32) {
        let id: WindowId = self
            .get_mut_studio()
            .get_mut_app()
            .get_window_state()
            .get_id();
        self.get_mut_studio()
            .get_mut_app()
            .dispatch_window_event(WindowEvent::Resized(id, width, height, scale));
    }
    /// Translate a browser pointer or wheel gesture into an editor event.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Current browser app.
    /// - `u8` - Event discriminator.
    /// - `f32` - Horizontal coordinate or delta.
    /// - `f32` - Vertical coordinate or delta.
    /// - `u32` - Contact identifier.
    /// - `bool` - Whether the source is touch.
    pub fn pointer(&mut self, kind: u8, x: f32, y: f32, contact: u32, touch: bool) {
        self.pointer_ex(kind, x, y, contact, touch, 0, 0);
    }
    /// Translate a browser pointer or wheel gesture with mouse button and modifier bitmask.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Current browser app.
    /// - `u8` - Event discriminator (`0=down, 1=move, 2=up, 3=scroll, 4=cancel`).
    /// - `f32` - Horizontal coordinate or delta.
    /// - `f32` - Vertical coordinate or delta.
    /// - `u32` - Contact identifier.
    /// - `bool` - Whether the source is touch.
    /// - `i16` - DOM `PointerEvent.button` (`0=Primary, 1=Auxiliary, 2=Secondary`).
    /// - `u8` - Modifier bitmask (`1=shift, 2=ctrl, 4=alt, 8=meta`).
    pub fn pointer_ex(
        &mut self,
        kind: u8,
        x: f32,
        y: f32,
        contact: u32,
        touch: bool,
        button: i16,
        mods: u8,
    ) {
        let id: WindowId = self
            .get_mut_studio()
            .get_mut_app()
            .get_window_state()
            .get_id();
        let pos: Point = Point::new(x, y);
        let device: PointerDevice = if touch {
            PointerDevice::Touch
        } else {
            PointerDevice::Mouse
        };
        let btn: PointerButton = match button {
            1 => PointerButton::Auxiliary,
            2 => PointerButton::Secondary,
            _ => PointerButton::Primary,
        };
        let m: Modifiers = Modifiers::new(
            (mods & 1) != 0,
            (mods & 2) != 0,
            (mods & 4) != 0,
            (mods & 8) != 0,
        );
        let e: PointerEvent = PointerEvent::new(contact.into(), device, pos, btn, 1.0, m);
        let event: WindowEvent = match kind {
            0 => WindowEvent::PointerDown(id, e),
            1 => WindowEvent::PointerMove(id, e),
            2 => WindowEvent::PointerUp(id, e),
            3 => WindowEvent::Scroll(id, pos),
            _ => WindowEvent::PointerCancel(id, contact.into()),
        };
        self.get_mut_studio()
            .get_mut_app()
            .dispatch_window_event(event);
    }
    /// Dispatch a browser key-down or key-up event with full modifier flags.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Current browser app.
    /// - `&str` - Key value.
    /// - `bool` - True for key down, false for key up.
    /// - `bool` - Shift state.
    /// - `bool` - Control state.
    /// - `bool` - Alt state.
    /// - `bool` - Meta/Command state.
    pub fn key_event(
        &mut self,
        key: &str,
        down: bool,
        shift: bool,
        ctrl: bool,
        alt: bool,
        meta: bool,
    ) {
        let id: WindowId = self
            .get_mut_studio()
            .get_mut_app()
            .get_window_state()
            .get_id();
        let code: KeyCode = if key.chars().count() == 1 {
            KeyCode::Character(key.chars().next().unwrap_or_default())
        } else {
            KeyCode::from_web_code(key)
        };
        let event: KeyEvent = KeyEvent::new(code, Modifiers::new(shift, ctrl, alt, meta), false);
        if down {
            self.get_mut_studio()
                .get_mut_app()
                .dispatch_window_event(WindowEvent::KeyDown(id, event));
            if key.chars().count() == 1 && !ctrl && !meta {
                self.get_mut_studio()
                    .get_mut_app()
                    .dispatch_window_event(WindowEvent::TextInput(id, key.to_owned()));
            }
        } else {
            self.get_mut_studio()
                .get_mut_app()
                .dispatch_window_event(WindowEvent::KeyUp(id, event));
        }
    }
    /// Inject clipboard text pasted from the browser into the focused studio input.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Current browser app.
    /// - `&str` - Plain text from `ClipboardEvent.clipboardData`.
    pub fn paste_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let id: WindowId = self
            .get_mut_studio()
            .get_mut_app()
            .get_window_state()
            .get_id();
        self.get_mut_studio()
            .get_mut_app()
            .dispatch_window_event(WindowEvent::TextInput(id, text.to_owned()));
    }
    /// Encode the active photo document or `.dvid` video project to bytes for browser download.
    ///
    /// # Arguments
    ///
    /// - `&str` - Target file extension (`png`, `jpg`, `webp`, `psd`, `darkroom`, `dvid`, ...).
    ///
    /// # Returns
    ///
    /// - `Result<Vec<u8>, String>`: Encoded file bytes ready for `darkroomDownload`.
    pub fn export_active_bytes(&self, ext: &str) -> Result<Vec<u8>, String> {
        let desk: Desk = self.get_studio().get_desk();
        let lower: String = ext.to_ascii_lowercase();
        if lower == video_studio::VS_EXT_DVID {
            return desk
                .extras
                .video
                .get_untracked()
                .get_project()
                .to_json()
                .map(|txt: String| txt.into_bytes());
        }
        let snap: Arc<Snapshot> = desk.shot.try_get_untracked().ok_or(ABORT)?;
        serialize(&snap.doc, &lower)
    }
    /// Dispatch keyboard events and printable text separately.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Current browser app.
    /// - `&str` - Key value.
    /// - `bool` - Shift state.
    /// - `bool` - Control state.
    /// - `bool` - Command key state.
    pub fn key(&mut self, key: &str, shift: bool, ctrl: bool, meta: bool) {
        self.key_event(key, true, shift, ctrl, false, meta);
        self.key_event(key, false, shift, ctrl, false, meta);
    }
    /// Return the exact millisecond delay until the next scheduled animation frame or timer (`0` = immediate, `>0` = setTimeout delay, `-1` = idle).
    ///
    /// # Returns
    ///
    /// - `i32`: Milliseconds until the next required repaint or timer wake, or `-1` when idle.
    pub fn next_wake_ms(&self) -> i32 {
        if self.get_studio().get_app().has_pending_work() {
            return 0;
        }
        match self
            .get_studio()
            .get_app()
            .get_context()
            .next_timeout_delay_ms()
        {
            Some(delay) => delay.min(i32::MAX as u64) as i32,
            None => -1,
        }
    }

    /// Open a dropped browser file (Photo, RAW, PSD, `.darkroom`, or `.dvid`) directly in the active session.
    ///
    /// # Arguments
    ///
    /// - `&str` - Dropped filename with extension.
    /// - `&[u8]` - Raw file bytes from the browser `File` API.
    ///
    /// # Returns
    ///
    /// - `Result<String, String>`: Loaded confirmation text or decode error.
    pub fn open_dropped_file(&mut self, name: &str, bytes: &[u8]) -> Result<String, String> {
        let desk: Desk = self.get_studio().get_desk();
        let path: PathBuf = PathBuf::from(name);
        let ext: String = suffix(&path);
        if ext == video_studio::VS_EXT_DVID {
            let text: String = String::from_utf8(bytes.to_vec())
                .map_err(|_: FromUtf8Error| WEB_ERROR.to_owned())?;
            let proj: TimelineProject = TimelineProject::from_json(&text)?;
            let first_clip: u64 = proj
                .get_video_tracks()
                .iter()
                .flat_map(|t: &VideoTrack| t.get_clips().iter())
                .next()
                .map_or(0, |c: &VideoClip| c.get_id());
            let mut vs: VideoSession = VideoSession::new(proj);
            desk.attach_shared_video_pools(&mut vs);
            vs.mark_saved();
            let _: bool = desk.extras.video_clip.set(first_clip);
            let _: bool = desk.extras.video.set(vs);
            let _: bool = desk.extras.workspace.set(WorkspaceMode::VideoStudio);
            video_studio::refresh_video_frame_sync(desk);
            desk.message(video_studio::VS_STATUS_READY);
            show_toast(desk, name, EuvTone::Success);
            return Ok(video_studio::VS_STATUS_READY.to_owned());
        }
        let (doc, camera): (Document, CameraInfo) =
            import_photos([Ok((path, bytes.to_vec()))].into_iter(), None)?;
        let snap: Arc<Snapshot> = compose(doc);
        desk.accept(snap, true);
        let _: bool = desk.camera.set_if_changed(camera);
        let _: bool = desk.extras.workspace.set(WorkspaceMode::Photo);
        desk.message(DONE);
        show_toast(desk, name, EuvTone::Success);
        Ok(DONE.to_owned())
    }

    /// Skip idle frames unless a forced repaint was requested.
    ///
    /// # Arguments
    ///
    /// - `bool` - Whether to repaint without pending work.
    ///
    /// # Returns
    ///
    /// - `Result<Vec<u8>, String>`: RGBA bytes or an empty buffer for an idle frame.
    pub fn pixels(&mut self, force: bool) -> Result<Vec<u8>, String> {
        if !force
            && !self.get_mut_studio().get_mut_app().has_pending_work()
            && self
                .get_mut_studio()
                .get_mut_app()
                .get_context()
                .next_timeout_delay_ms()
                != Some(0)
        {
            return Ok(Vec::new());
        }
        self.get_mut_studio()
            .get_mut_app()
            .step_frame()
            .map_err(|e: PlatformError| format!("{e:?}"))?;
        let frame: &Framebuffer = self
            .get_mut_studio()
            .get_mut_app()
            .get_renderer()
            .framebuffer()
            .ok_or(ABORT)?;
        Ok(frame.get_pixels().clone())
    }
}
