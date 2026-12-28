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
        let e: PointerEvent = PointerEvent::new(
            contact.into(),
            device,
            pos,
            PointerButton::Primary,
            1.0,
            Modifiers::default(),
        );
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
        let event: KeyEvent = KeyEvent::new(code, Modifiers::new(shift, ctrl, false, meta), false);
        self.get_mut_studio()
            .get_mut_app()
            .dispatch_window_event(WindowEvent::KeyDown(id, event));
        if key.chars().count() == 1 && !ctrl && !meta {
            self.get_mut_studio()
                .get_mut_app()
                .dispatch_window_event(WindowEvent::TextInput(id, key.to_owned()));
        }
        self.get_mut_studio()
            .get_mut_app()
            .dispatch_window_event(WindowEvent::KeyUp(id, event));
    }
    /// Skip idle frames unless a forced repaint was requested.
    ///
    /// # Arguments
    ///
    /// - `&Self` - Current browser app.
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
