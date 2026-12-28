use super::*;

/// Inherent implementation of [`Desk`].
impl Desk {
    /// Initialize editing signals for a loaded document.
    ///
    /// # Arguments
    ///
    /// - `Arc<Snapshot>` - First snapshot.
    pub(crate) fn create(initial: Arc<Snapshot>) -> Self {
        let (w, h): (u32, u32) = initial.doc.active_image().dimensions();
        Self {
            before: Signal::new(initial.mapped.as_ref().unwrap_or(&initial.buffer).clone()),
            stretch: Signal::new(initial.mapped.clone()),
            automatic: Signal::new(true),
            shot: Signal::new(initial),
            compare: Signal::new(false),
            draft: Signal::new(None),
            curve_panel: Signal::new(false),
            rgb_panel: Signal::new(false),
            rgb_offsets: Signal::new([0.0; 4]),
            preview_epoch: Signal::new(0),
            busy: Signal::new(false),
            pending_job: Signal::new(PendingJob {
                poll: None,
                timer: None,
                context: None,
            }),
            status: Signal::new(READY.into()),
            tab: Signal::new(0),
            tool: Signal::new(0),
            tool_panel: Signal::new(ToolPanel::Shelf),
            stamp_origin: Signal::new(None),
            stamp_hardness: Signal::new(0.65),
            gradient_shape: Signal::new(GradientShape::Linear),
            gradient_op: Signal::new(SelectionOp::Replace),
            zoom: Signal::new(1.0),
            pan: Signal::new((0.0, 0.0)),
            color: Signal::new(Color::hex(0xffc078)),
            radius: Signal::new(25.0),
            amount: Signal::new(1.0),
            params: from_fn(|_: usize| Signal::new(0.0)),
            gains: from_fn(|_: usize| Signal::new(0.0)),
            threshold: Signal::new(0.002),
            wave_mode: Signal::new(0),
            wave_noise: from_fn(|_: usize| Signal::new(0.0)),
            wave_guard: Signal::new(0.8),
            keep: Signal::new(0.5),
            ser_start: Signal::new(1u32.to_string()),
            ser_end: Signal::new(8u32.to_string()),
            ser_order: Signal::new(0),
            reg: Signal::new(0),
            combine: Signal::new(1),
            local: Signal::new(true),
            label: Signal::new(String::new()),
            width: Signal::new(w.to_string()),
            height: Signal::new(h.to_string()),
            output: Signal::new(0),
            trail: Signal::new(Vec::new()),
            masters: from_fn(|_: usize| Signal::new(None)),
            dirty: Signal::new(false),
            replace_guard: Signal::new(None),
        }
    }
    /// Set the status line without changing document history.
    ///
    /// # Arguments
    ///
    /// - `Self` - Editor signals.
    /// - `&str` - Status text.
    pub(crate) fn message(self, msg: &str) {
        self.get_status().set(msg.to_string());
    }
    /// Resume polling after the host clears timeout callbacks for a close request.
    ///
    /// # Arguments
    ///
    /// - `Self` - Editor signals.
    pub(crate) fn resume_job(self) {
        if !self.get_busy().get_untracked() {
            return;
        }
        let context: Option<Context> = self
            .pending_job
            .with_ref(|job: &PendingJob| job.context.clone());
        if let Some(context) = context {
            schedule_job(context, self);
        }
    }
    /// Reset panning and magnification to the fitted view.
    ///
    /// # Arguments
    ///
    /// - `Self` - Editor signals.
    pub(crate) fn fit(self) {
        self.get_zoom().set(1.0);
        self.get_pan().set((0.0, 0.0));
    }
    /// Discard temporary development and comparison states.
    ///
    /// # Arguments
    ///
    /// - `Self` - Editor signals.
    pub(crate) fn clear_draft(self) {
        self.discard_preview();
        for signal in self.get_params() {
            signal.set_if_changed(0.0);
        }
    }
    /// Publish the next snapshot and update the save guard.
    ///
    /// # Arguments
    ///
    /// - `Self` - Editor signals.
    /// - `Arc<Snapshot>` - Completed snapshot.
    /// - `bool` - Whether this replaces the entire document.
    pub(crate) fn accept(self, next: Arc<Snapshot>, replace: bool) {
        let (w, h): (u32, u32) = next.doc.active_image().dimensions();
        if replace
            || self
                .get_shot()
                .try_get_untracked()
                .is_none_or(|s: Arc<Snapshot>| s.doc.active_image().dimensions() != (w, h))
        {
            self.get_stamp_origin().set_if_changed(None);
            self.fit();
            self.get_width().set(w.to_string());
            self.get_height().set(h.to_string());
        }
        if replace {
            self.get_before()
                .set(next.mapped.as_ref().unwrap_or(&next.buffer).clone());
            self.get_automatic().set(true);
            if next.mapped.is_some() {
                self.message(DISPLAY_ONLY);
            }
            for master in self.get_masters() {
                master.set(None);
            }
        }
        self.clear_draft();
        self.get_rgb_offsets().set_if_changed([0.0; 4]);
        self.get_stretch().set(next.mapped.clone());
        let _: bool = self.get_replace_guard().set_if_changed(None);
        self.get_trail().set(Vec::new());
        self.get_dirty().set(!replace);
        self.get_shot().set(next);
    }
    /// Resolve the current session display preference before starting worker jobs.
    ///
    /// # Returns
    ///
    /// - `ScreenMapping` - Automatic detection or an explicit user choice.
    pub(crate) fn screen_mapping(self) -> ScreenMapping {
        if self.get_automatic().get_untracked() {
            ScreenMapping::Detect
        } else if self.get_stretch().get_untracked().is_some() {
            ScreenMapping::Stretch
        } else {
            ScreenMapping::Linear
        }
    }

    /// Apply a fallible edit to a copy before publishing the render.
    ///
    /// # Arguments
    ///
    /// - `Self` - Editor signals.
    /// - `F` - Document transaction.
    pub(crate) fn change<F>(self, f: F)
    where
        F: FnOnce(&mut Document) -> Result<String, String> + Send + 'static,
    {
        let Some(snap) = self.get_shot().try_get_untracked() else {
            return;
        };
        let mode: ScreenMapping = self.screen_mapping();
        process(
            self,
            move || {
                let mut doc: Document = snap.doc.clone();
                let msg: String = f(&mut doc)?;
                Ok((compose_for(doc, mode), msg))
            },
            move |(next, msg): (Arc<Snapshot>, String)| {
                self.accept(next, false);
                self.message(&msg);
            },
        );
    }
    /// Submit one undoable document operation.
    ///
    /// # Arguments
    ///
    /// - `Self` - Editor signals.
    /// - `Edit` - Requested edit.
    pub(crate) fn edit(self, edit: Edit) {
        self.change(move |doc: &mut Document| {
            doc.edit(edit)?;
            Ok(DONE.into())
        });
    }
    /// Move through history or discard the pending preview.
    ///
    /// # Arguments
    ///
    /// - `Self` - Editor signals.
    /// - `bool` - Redo rather than undo.
    pub(crate) fn history(self, forward: bool) {
        if self.get_draft().get_untracked().is_some() {
            self.clear_draft();
            self.message(DONE);
            return;
        }
        self.change(move |doc: &mut Document| {
            if if forward { doc.redo() } else { doc.undo() } {
                Ok(DONE.to_owned())
            } else {
                Err(NO_CHANGE.into())
            }
        });
    }
    /// Read the development sliders in their canonical order.
    ///
    /// # Arguments
    ///
    /// - `Self` - Editor signals.
    ///
    /// # Returns
    ///
    /// - `Adjustments`: Current settings.
    pub(crate) fn settings(self) -> Adjustments {
        let v: [f32; 17] = self.get_params().map(|s: Signal<f32>| s.get_untracked());
        Adjustments::from(v)
    }
    /// Toggle a display-only levels mapping without altering exported pixels.
    ///
    /// # Arguments
    ///
    /// - `Self` - Editor signals.
    pub(crate) fn display_stretch(self) {
        if self.get_busy().get_untracked() {
            self.message(WAIT_MSG);
            return;
        }
        self.get_compare().set(false);
        if self.get_draft().get_untracked().is_some() {
            self.message(PREVIEW_ONLY);
            return;
        }
        if self.get_stretch().get_untracked().is_some() {
            self.get_automatic().set(false);
            self.get_stretch().set(None);
            self.message(DONE);
            return;
        }
        let Some(snapshot) = self.get_shot().try_get_untracked() else {
            return;
        };
        if let Some(buffer) = snapshot.mapped.as_ref() {
            self.get_automatic().set(false);
            self.get_stretch().set(Some(buffer.clone()));
            self.message(DISPLAY_ONLY);
            return;
        }
        process(
            self,
            move || {
                let mut rendered: Rgba32FImage = snapshot.doc.render();
                let _: bool = map_screen(&mut rendered, ScreenMapping::Stretch);
                Ok(canvas_picture(&snapshot.doc, &rendered))
            },
            move |buffer: ImageBuffer| {
                self.get_automatic().set(false);
                self.get_stretch().set(Some(buffer));
                self.message(DISPLAY_ONLY);
            },
        );
    }
    /// Render a layer curve draft through the actual mask and blend path.
    ///
    /// # Arguments
    ///
    /// - `Self` - Editor signals.
    /// - `[[f32; 5]; 4]` - Master and RGB curves.
    pub(crate) fn preview_curves(self, curves: [[f32; 5]; 4]) {
        let Some(snap) = self.get_shot().try_get_untracked() else {
            return;
        };
        let mode: ScreenMapping = self.screen_mapping();
        let epoch: u64 = self.get_preview_epoch().get_untracked();
        process(
            self,
            move || {
                let mut doc: Document = snap.doc.clone();
                doc.edit(Edit::Curves(curves))?;
                let mut rendered: Rgba32FImage = doc.render();
                let _: bool = map_screen(&mut rendered, mode);
                Ok(canvas_picture(&doc, &rendered))
            },
            move |buffer: ImageBuffer| {
                if self.get_curve_panel().get_untracked()
                    && self.get_tab().get_untracked() == 0
                    && self.get_preview_epoch().get_untracked() == epoch
                {
                    self.get_compare().set(false);
                    self.get_draft().set(Some(buffer));
                    self.message(curves::CURVE_STATUS);
                }
            },
        );
    }

    /// Estimate a correction from full-size pixels or visualize the chosen offsets.
    ///
    /// # Arguments
    ///
    /// - `Self` - Session that owns the preview generation.
    /// - `bool` - Measure from the active layer before building the preview.
    pub(crate) fn preview_rgb(self, automatic: bool) {
        if self.get_busy().get_untracked() {
            self.message(WAIT_MSG);
            return;
        }
        let Some(snap) = self.get_shot().try_get_untracked() else {
            return;
        };
        self.discard_preview();
        let epoch: u64 = self.get_preview_epoch().get_untracked();
        let previous: [f32; 4] = self.get_rgb_offsets().get_untracked();
        let mode: ScreenMapping = self.screen_mapping();
        process(
            self,
            move || {
                let image: &Rgba32FImage = snap.doc.active_image();
                let offsets: [f32; 4] = if automatic {
                    let Ok(values) = Astro::measure_rgb(image) else {
                        return Ok(None);
                    };
                    values
                } else {
                    previous
                };
                if offsets == [0.0; 4] {
                    return Ok(Some((offsets, None)));
                }
                let mut full: Document = snap.doc.clone();
                let shifted: Rgba32FImage = Astro::shift_rgb(image, offsets)?;
                full.edit(Edit::Filter(shifted))?;
                let mut pixels: Rgba32FImage = full.render();
                let _: bool = map_screen(&mut pixels, mode);
                let buffer: ImageBuffer = canvas_picture(&full, &pixels);
                let current: &ImageBuffer = snap.mapped.as_ref().unwrap_or(&snap.buffer);
                let draft: Option<ImageBuffer> = (buffer != *current).then_some(buffer);
                Ok(Some((offsets, draft)))
            },
            move |result: RgbTrial| {
                if self.get_preview_epoch().get_untracked() != epoch
                    || self.get_tab().get_untracked() != COLOR_TAB
                    || !self.get_rgb_panel().get_untracked()
                {
                    return;
                }
                let Some((offsets, draft)) = result else {
                    self.message(RGB_UNCERTAIN);
                    return;
                };
                self.get_rgb_offsets().set_if_changed(offsets);
                if let Some(buffer) = draft {
                    self.get_draft().set(Some(buffer));
                    self.message(RGB_TRIAL);
                } else if offsets == [0.0; 4] {
                    self.message(if automatic { RGB_ALIGNED } else { RGB_IDLE });
                } else {
                    self.message(RGB_UNCHANGED);
                }
            },
        );
    }

    /// Render a reduced development preview without committing pixels.
    ///
    /// # Arguments
    ///
    /// - `Self` - Editor signals.
    pub(crate) fn preview_grade(self) {
        let params: Adjustments = self.settings();
        self.preview_filter(0, move |image: &Rgba32FImage| {
            Ok(Develop::develop(image, &params))
        });
    }

    /// Invalidate pending previews without resetting the saved slider positions.
    ///
    /// # Arguments
    ///
    /// - `Self` - Editor session.
    pub(crate) fn discard_preview(self) {
        self.get_preview_epoch()
            .set(self.get_preview_epoch().get_untracked().wrapping_add(1));
        self.get_draft().set(None);
        self.get_compare().set(false);
    }

    /// Read active detail controls, tracking them only inside a reactive effect.
    ///
    /// # Returns
    ///
    /// - `WaveProfile` - Scale settings copied before dispatching work.
    pub(crate) fn wave_settings(self) -> WaveProfile {
        let gains: [f32; 6] = self.get_gains().map(|s: Signal<f32>| s.get());
        if self.get_wave_mode().get() == 0 {
            let noise: [f32; 6] = self.get_wave_noise().map(|s: Signal<f32>| s.get());
            WaveProfile::Luminance(gains, noise, self.get_wave_guard().get())
        } else {
            WaveProfile::Channels(gains, self.get_threshold().get())
        }
    }

    /// Apply the same active-layer filter to a preview or a full-size edit.
    ///
    /// # Arguments
    ///
    /// - `Self` - Editor session.
    /// - `bool` - Commit the result instead of displaying a trial.
    pub(crate) fn wavelet(self, commit: bool) {
        let profile: WaveProfile = self.wave_settings();
        if profile.neutral() {
            self.message(WAVE_IDLE);
        } else if commit {
            self.change(move |doc: &mut Document| {
                let filtered: Rgba32FImage = profile.render(doc.active_image())?;
                doc.edit(Edit::Filter(filtered))?;
                Ok(WAVE_DONE.into())
            });
        } else {
            self.preview_filter(WAVE_TAB, move |image: &Rgba32FImage| profile.render(image));
        }
    }

    /// Compose a bounded preview, rejecting stale worker results after panel changes.
    ///
    /// # Arguments
    ///
    /// - `Self` - Editor session.
    /// - `usize` - Owning inspector tab.
    /// - `F` - Fallible linear-light adjustment.
    fn preview_filter<F>(self, tab: usize, filter: F)
    where
        F: FnOnce(&Rgba32FImage) -> Result<Rgba32FImage, String> + Send + 'static,
    {
        let mode: ScreenMapping = self.screen_mapping();
        let Some(snap) = self.get_shot().try_get_untracked() else {
            return;
        };
        let epoch: u64 = self.get_preview_epoch().get_untracked();
        process(
            self,
            move || {
                let proxy: Document = snap.doc.preview_filtered(1280, filter)?;
                let reduced: bool =
                    proxy.active_image().dimensions() != snap.doc.active_image().dimensions();
                let mut rendered: Rgba32FImage = proxy.render();
                let _: bool = map_screen(&mut rendered, mode);
                Ok((canvas_picture(&proxy, &rendered), reduced))
            },
            move |(p, reduced): (ImageBuffer, bool)| {
                if self.get_preview_epoch().get_untracked() == epoch
                    && self.get_tab().get_untracked() == tab
                    && !self.get_curve_panel().get_untracked()
                {
                    self.get_compare().set(false);
                    self.get_draft().set(Some(p));
                    self.message(match (tab, reduced) {
                        (WAVE_TAB, true) => WAVE_PROXY,
                        (WAVE_TAB, false) => WAVE_STATUS,
                        _ => DRAFT_INFO,
                    });
                }
            },
        );
    }
    /// Replace selected pixels in the active layer with a filter result.
    ///
    /// # Arguments
    ///
    /// - `Self` - Editor signals.
    /// - `F` - Linear image operation.
    pub(crate) fn filter<F>(self, apply: F)
    where
        F: FnOnce(&Rgba32FImage) -> Rgba32FImage + Send + 'static,
    {
        self.change(move |doc: &mut Document| {
            let img: Rgba32FImage = apply(doc.active_image());
            doc.edit(Edit::Filter(img))?;
            Ok(DONE.into())
        });
    }
    /// Capture the registration model and integration parameters.
    ///
    /// # Arguments
    ///
    /// - `Self` - Editor signals.
    ///
    /// # Returns
    ///
    /// - `(Registration, StackOptions)`: Registration and stack options.
    pub(crate) fn stack_settings(self) -> (Registration, StackOptions) {
        let mode: Registration = [
            Registration::Planet,
            Registration::Stars,
            Registration::Surface,
            Registration::None,
        ][self.get_reg().get_untracked()];
        let method: Combine = [
            Combine::Mean,
            Combine::Sigma,
            Combine::Median,
            Combine::Maximum,
        ][self.get_combine().get_untracked()];
        let mut options: StackOptions = StackOptions::default();
        options.set_registration(mode);
        options.set_combine(method);
        options.set_keep(self.get_keep().get_untracked());
        options.set_local(self.get_local().get_untracked());
        (mode, options)
    }
    /// Align the visible frames or place their stack on a new layer.
    ///
    /// # Arguments
    ///
    /// - `Self` - Editor signals.
    /// - `bool` - Stop after registration.
    pub(crate) fn integrate(self, align_only: bool) {
        let (mode, options): (Registration, StackOptions) = self.stack_settings();
        self.change(move |doc: &mut Document| {
            let frames: Vec<&Rgba32FImage> = doc.images();
            let count: usize = frames.len();
            if count < 2 {
                return Err(NEED_TWO.into());
            }
            if align_only {
                let aligned: Vec<Rgba32FImage> = Astro::align(&frames, mode)?;
                doc.edit(Edit::Align(aligned))?;
                Ok(format!("已配准 {count} 帧"))
            } else {
                let result: StackResult = Astro::stack(&frames, &options)?;
                let used: usize = result.get_used();
                doc.edit(Edit::Stack(STACK_NAME.into(), result.into_image()))?;
                Ok(format!("已堆栈 {} / {count} 帧 · 原始图层已隐藏", used))
            }
        });
    }
}
/// One frozen set of detail settings per preview or application.
impl WaveProfile {
    /// Check whether all detail and noise corrections are disabled.
    ///
    /// # Returns
    ///
    /// - `bool` - True when recording a history entry would be redundant.
    fn neutral(self) -> bool {
        match self {
            Self::Luminance(gains, noise, _) => gains == [0.0; 6] && noise == [0.0; 6],
            Self::Channels(gains, threshold) => gains == [0.0; 6] && threshold == 0.0,
        }
    }

    /// Filter unassociated linear pixels without changing the source buffer.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Active layer at working resolution.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Corrected image or parameter error.
    fn render(self, image: &Rgba32FImage) -> Result<Rgba32FImage, String> {
        match self {
            Self::Luminance(gains, noise, guard) => {
                Astro::luma_wavelets(image, gains, noise, guard)
            }
            Self::Channels(gains, threshold) => Ok(Astro::wavelets(image, gains, threshold)),
        }
    }
}
