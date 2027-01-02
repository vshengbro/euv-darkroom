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
        let before_img: ImageBuffer = initial.mapped.as_ref().unwrap_or(&initial.buffer).clone();
        let (ui_bridge, agent_engine): (Arc<Mutex<InMemoryUiBridge>>, Arc<Mutex<AgentEngine>>) =
            agent_ui::create_live_engine_pair();
        let initial_tab: DocumentTab = DocumentTab {
            title: format!("{} 1", i18n::L_TAB_PREFIX.0),
            snapshot: initial.clone(),
            before: before_img.clone(),
            stretch: initial.mapped.clone(),
            camera: Vec::new(),
            dirty: false,
            zoom: 1.0,
            pan: (0.0, 0.0),
        };
        Self {
            extras: StudioExtras {
                workspace: Signal::new(WorkspaceMode::Photo),
                light_theme: Signal::new(false),
                studio_theme: Signal::new(StudioTheme::Dark),
                locale: Signal::new(StudioLocale::Zh),
                video: Signal::new(video_studio::initial_session()),
                video_frame: Signal::new(None),
                video_playing: Signal::new(false),
                video_clip: Signal::new(0),
                video_zoom: Signal::new(1.0),
                video_pan: Signal::new((0.0, 0.0)),
                agent_input: Signal::new(agent_ui::AGENT_DEFAULT_REQ.to_owned()),
                agent_output: Signal::new(String::new()),
                agent_category: Signal::new(0),
                pro_grade: Signal::new(false),
                pro_tools: Signal::new(false),
                pro_astro: Signal::new(false),
                more_blends: Signal::new(false),
                scopes: Signal::new(None),
                scope_textures: Signal::new(None),
                stars_report: Signal::new(None),
                sky_norm: Signal::new(0),
                resample: Signal::new(0),
                liquify_mode: Signal::new(0),
                scopes_dock: Signal::new(false),
                tool_dock: Signal::new(true),
                auto_scopes: Signal::new(true),
                split_ratio: Signal::new(72.5),
                tabs: Signal::new(vec![initial_tab]),
                active_tab: Signal::new(0),
                next_tab_id: Signal::new(2),
                cmd_open: Signal::new(false),
                shortcuts_open: Signal::new(false),
                new_doc_open: Signal::new(false),
                resize_open: Signal::new(false),
                canvas_size_open: Signal::new(false),
                export_open: Signal::new(false),
                prefs_open: Signal::new(false),
                toast_open: Signal::new(false),
                toast_msg: Signal::new(String::new()),
                toast_tone: Signal::new(EuvTone::Neutral),
                toast_epoch: Signal::new(0),
                job_progress: Signal::new(None),
                job_cancel: Signal::new(None),
                scopes_epoch: Signal::new(0),
                video_frame_epoch: Signal::new(0),
                boundary_reset: Signal::new(0),
                ctx_menu_open: Signal::new(false),
                ctx_menu_sel: Signal::new(None),
                shell_root: Signal::new(None),
                compare_mode: Signal::new(CompareMode::Off),
                split_wipe_x: Signal::new(0.5),
                diag_overlay: Signal::new(DiagnosticOverlay::None),
                diag_texture: Signal::new(None),
                diag_epoch: Signal::new(0),
                guide_mode: Signal::new(CanvasGuideMode::Off),
                show_rulers: Signal::new(false),
                quick_mask: Signal::new(false),
                show_navigator: Signal::new(false),
                hover_pos: Signal::new(None),
                space_pan: Signal::new(false),
                crop_box: Signal::new(None),
                color_pins: Signal::new(Vec::new()),
                pin_mode: Signal::new(false),
                ab_snapshot: Signal::new(None),
                ab_compare: Signal::new(false),
                last_render_ms: Signal::new(initial.render_ms),
                mobile_drawer: Signal::new(true),
                timeline_zoom: Signal::new(1.0),
                timeline_scroll: Signal::new(0.0),
                video_shuttle: Signal::new(0.0),
                tilt_report: Signal::new(None),
                agent_search: Signal::new(String::new()),
                agent_recipe: Signal::new(0),
                agent_dry_run: Signal::new(true),
                agent_checkpoint: Signal::new(None),
                agent_qa_badge: Signal::new(None),
                video_panel_tab: Signal::new(0),
                video_export_open: Signal::new(false),
                video_lufs: Signal::new(None),
                sub_text: Signal::new(video_studio::VS_DEFAULT_TITLE.to_owned()),
                sub_preview: Signal::new(String::new()),
                sub_format: Signal::new(0),
                ui_bridge: Signal::new(ui_bridge),
                agent_engine: Signal::new(agent_engine),
                ui_bridge_badge: Signal::new(None),
                macro_recording: Signal::new(false),
                macro_name: Signal::new(agent_ui::AGENT_MACRO_DEFAULT_NAME.to_owned()),
                film_stock: Signal::new(None),
                cube_lut_preview: Signal::new(String::new()),
                video_interchange_preview: Signal::new(String::new()),
                hydrated_photo_snap: Signal::new(None),
            },
            #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
            #[cfg(not(target_env = "ohos"))]
            cut: cut::state(),
            before: Signal::new(before_img),
            stretch: Signal::new(initial.mapped.clone()),
            automatic: Signal::new(true),
            shot: Signal::new(initial),
            stack_page: Signal::new(None),
            stack_picks: Signal::new(None),
            stack_view: Signal::new(None),
            compare: Signal::new(false),
            warning: Signal::new(RangeWarning::Off),
            gray: Signal::new(None),
            gray_request: Signal::new(GrayRequest::Idle),
            reading: Signal::new(None),
            draft: Signal::new(None),
            curve_panel: Signal::new(false),
            rgb_panel: Signal::new(false),
            rgb_offsets: Signal::new([0.0; 4]),
            preview_epoch: Signal::new(0),
            busy: Signal::new(false),
            pending_job: Signal::new(PendingJob {
                poll: None,
                next_proof: None,
                timer: None,
                context: None,
            }),
            status: Signal::new(READY.into()),
            tab: Signal::new(0),
            library: Signal::new(0),
            metric_tab: Signal::new(0),
            camera: Signal::new(Vec::new()),
            probe: Signal::new(None),
            tool: Signal::new(0),
            tool_panel: Signal::new(ToolPanel::Shelf),
            stamp_origin: Signal::new(None),
            stamp_hardness: Signal::new(0.65),
            gradient_shape: Signal::new(GradientShape::Linear),
            selection_op: Signal::new(SelectionOp::Replace),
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
    /// Protect the editor after a media job has acquired the exclusive response slot.
    ///
    /// # Arguments
    ///
    /// - `Self` - Mounted editor.
    pub(crate) fn reserve_editor(self) {
        let _: bool = self.get_replace_guard().set_if_changed(None);
        self.get_busy().set(true);
        self.message(WORK);
    }
    /// Resume polling after the host clears timeout callbacks for a close request.
    ///
    /// # Arguments
    ///
    /// - `Self` - Editor signals.
    pub(crate) fn resume_job(self) {
        let context: Option<Context> = self
            .pending_job
            .with_ref(|job: &PendingJob| job.context.clone());
        if let Some(context) = context {
            schedule_job(context, self);
        }
    }
    /// Drop the displayed proof and ignore late pixels without releasing another job's slot.
    ///
    /// # Arguments
    ///
    /// - `Self` - Mounted editor.
    pub(crate) fn close_gray(self) {
        if matches!(
            self.get_gray_request().try_get_untracked(),
            Some(GrayRequest::Show(_))
        ) {
            self.get_gray_request().set(GrayRequest::Canceled);
            self.message(DONE);
        }
        if self.get_gray().try_get_untracked().flatten().is_some() {
            self.get_gray().set(None);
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
            self.get_probe().set_if_changed(None);
            self.get_stamp_origin().set_if_changed(None);
            self.fit();
            self.get_width().set(w.to_string());
            self.get_height().set(h.to_string());
        }
        if replace {
            self.get_camera().set_if_changed(Vec::new());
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
        let render_ms: f32 = next.render_ms;
        self.get_trail().set(Vec::new());
        self.get_dirty().set(!replace);
        self.publish(next);
        let _: bool = self.get_extras().get_last_render_ms().set(render_ms);
        self.sync_active_tab();
        if self.get_extras().get_diag_overlay().get_untracked() != DiagnosticOverlay::None {
            scopes_ui::refresh_diagnostic_overlay(self);
        }
        if self.get_extras().get_auto_scopes().get_untracked()
            && (self.get_extras().get_scopes_dock().get_untracked()
                || self.get_extras().get_workspace().get_untracked() == WorkspaceMode::Scopes)
        {
            scopes_ui::refresh_scopes(self);
        }
    }
    /// Persist the active document signals into its multi-document tab slot.
    pub(crate) fn sync_active_tab(self) {
        let Some(snap) = self.get_shot().try_get_untracked() else {
            return;
        };
        let active: usize = self.get_extras().get_active_tab().get_untracked();
        let before: ImageBuffer = self.get_before().get_untracked();
        let stretch: Option<ImageBuffer> = self.get_stretch().get_untracked();
        let camera: CameraInfo = self.get_camera().get_untracked();
        let dirty: bool = self.get_dirty().get_untracked();
        let zoom: f32 = self.get_zoom().get_untracked();
        let pan: (f32, f32) = self.get_pan().get_untracked();
        let _: bool = self
            .get_extras()
            .get_tabs()
            .update(|tabs: &mut Vec<DocumentTab>| {
                if let Some(tab) = tabs.get_mut(active) {
                    tab.snapshot = snap;
                    tab.before = before;
                    tab.stretch = stretch;
                    tab.camera = camera;
                    tab.dirty = dirty;
                    tab.zoom = zoom;
                    tab.pan = pan;
                    return true;
                }
                false
            });
    }
    /// Open a fresh blank document tab and switch focus to it without losing existing tabs.
    pub(crate) fn add_doc_tab(self) {
        if self.get_busy().get_untracked() {
            self.message(WAIT_MSG);
            return;
        }
        self.sync_active_tab();
        let next_id: u64 = self.get_extras().get_next_tab_id().get_untracked();
        let _: bool = self.get_extras().get_next_tab_id().set(next_id + 1);
        let prefix: &str = i18n::t_untracked(self, i18n::L_TAB_PREFIX);
        let title: String = format!("{prefix} {next_id}");
        let Ok(doc) = Document::new(Rgba32FImage::from_pixel(
            512,
            384,
            Rgba([0.08, 0.10, 0.14, 1.0]),
        )) else {
            return;
        };
        let snap: Arc<Snapshot> = compose(doc);
        let before_img: ImageBuffer = snap.mapped.as_ref().unwrap_or(&snap.buffer).clone();
        let tab: DocumentTab = DocumentTab {
            title,
            snapshot: snap.clone(),
            before: before_img.clone(),
            stretch: snap.mapped.clone(),
            camera: Vec::new(),
            dirty: false,
            zoom: 1.0,
            pan: (0.0, 0.0),
        };
        let mut next_idx: usize = 0;
        let _: bool = self
            .get_extras()
            .get_tabs()
            .update(|tabs: &mut Vec<DocumentTab>| {
                tabs.push(tab);
                next_idx = tabs.len().saturating_sub(1);
                true
            });
        let _: bool = self.get_extras().get_active_tab().set(next_idx);
        self.load_tab_state(snap, before_img, Vec::new(), false, 1.0, (0.0, 0.0));
        show_toast(
            self,
            i18n::t_untracked(self, i18n::L_TAB_CREATED),
            EuvTone::Success,
        );
    }
    /// Switch to an existing multi-document tab by index, preserving unsaved state per tab.
    ///
    /// # Arguments
    ///
    /// - `usize` - Target tab index.
    pub(crate) fn switch_doc_tab(self, index: usize) {
        if self.get_busy().get_untracked() {
            self.message(WAIT_MSG);
            return;
        }
        let current: usize = self.get_extras().get_active_tab().get_untracked();
        if current == index {
            return;
        }
        self.sync_active_tab();
        let target: Option<DocumentTab> = self
            .get_extras()
            .get_tabs()
            .with_ref(|tabs: &Vec<DocumentTab>| tabs.get(index).cloned());
        if let Some(tab) = target {
            let _: bool = self.get_extras().get_active_tab().set(index);
            self.load_tab_state(
                tab.snapshot,
                tab.before,
                tab.camera,
                tab.dirty,
                tab.zoom,
                tab.pan,
            );
            let _: bool = self.get_stretch().set(tab.stretch);
        }
    }
    /// Close a non-last document tab cleanly after verifying dirty guard status.
    ///
    /// # Arguments
    ///
    /// - `usize` - Tab index to close.
    /// - `bool` - Whether unsaved edits in that tab have already been confirmed for discard.
    pub(crate) fn close_doc_tab(self, index: usize, force: bool) {
        if self.get_busy().get_untracked() {
            self.message(WAIT_MSG);
            return;
        }
        self.sync_active_tab();
        let (len, is_dirty): (usize, bool) =
            self.get_extras()
                .get_tabs()
                .with_ref(|tabs: &Vec<DocumentTab>| {
                    (
                        tabs.len(),
                        tabs.get(index).is_some_and(|t: &DocumentTab| t.dirty),
                    )
                });
        if len <= 1 || index >= len {
            return;
        }
        if is_dirty && !force {
            let _: bool = self.get_replace_guard().set(Some(Pending::CloseTab(index)));
            self.message(PROTECT);
            return;
        }
        let mut next_active: usize = self.get_extras().get_active_tab().get_untracked();
        let _: bool = self
            .get_extras()
            .get_tabs()
            .update(|tabs: &mut Vec<DocumentTab>| {
                if index < tabs.len() && tabs.len() > 1 {
                    let _: DocumentTab = tabs.remove(index);
                    if next_active >= tabs.len() {
                        next_active = tabs.len().saturating_sub(1);
                    }
                    return true;
                }
                false
            });
        let _: bool = self.get_extras().get_active_tab().set(next_active);
        let restored: Option<DocumentTab> = self
            .get_extras()
            .get_tabs()
            .with_ref(|tabs: &Vec<DocumentTab>| tabs.get(next_active).cloned());
        if let Some(tab) = restored {
            self.load_tab_state(
                tab.snapshot,
                tab.before,
                tab.camera,
                tab.dirty,
                tab.zoom,
                tab.pan,
            );
            let _: bool = self.get_stretch().set(tab.stretch);
        }
    }
    /// Hydrate active editor signals from a selected document tab without corrupting sibling state.
    ///
    /// # Arguments
    ///
    /// - `Arc<Snapshot>` - Snapshot to activate.
    /// - `ImageBuffer` - Before-comparison buffer.
    /// - `CameraInfo` - Capture metadata.
    /// - `bool` - Dirty flag.
    /// - `f32` - Saved zoom factor.
    /// - `(f32, f32)` - Saved pan offset.
    fn load_tab_state(
        self,
        snapshot: Arc<Snapshot>,
        before: ImageBuffer,
        camera: CameraInfo,
        dirty: bool,
        zoom: f32,
        pan: (f32, f32),
    ) {
        let (w, h): (u32, u32) = snapshot.doc.active_image().dimensions();
        self.clear_draft();
        let _: bool = self.get_width().set(w.to_string());
        let _: bool = self.get_height().set(h.to_string());
        let _: bool = self.get_camera().set(camera);
        let _: bool = self.get_before().set(before);
        let _: bool = self.get_dirty().set(dirty);
        let _: bool = self.get_zoom().set(zoom);
        let _: bool = self.get_pan().set(pan);
        let _: bool = self.get_trail().set(Vec::new());
        let _: bool = self.get_stamp_origin().set_if_changed(None);
        let _: bool = self.get_probe().set_if_changed(None);
        let _: bool = self.get_replace_guard().set_if_changed(None);
        self.publish(snapshot);
        if self.get_extras().get_auto_scopes().get_untracked()
            && (self.get_extras().get_scopes_dock().get_untracked()
                || self.get_extras().get_workspace().get_untracked() == WorkspaceMode::Scopes)
        {
            scopes_ui::refresh_scopes(self);
        }
    }
    /// Install a snapshot and its report without changing the save guard.
    ///
    /// # Arguments
    ///
    /// - `Arc<Snapshot>` - Preview and measurements of the current document.
    fn publish(self, next: Arc<Snapshot>) {
        let open: bool = next.stack.is_some() && self.get_tab().get_untracked() == COLOR_TAB;
        ReactiveRuntime::batch(|| {
            self.get_stack_picks().set_if_changed(None);
            self.clear_source();
            self.get_stack_page().set_if_changed(open.then_some(0));
            if !matches!(self.get_warning().get_untracked(), RangeWarning::Off) {
                self.get_warning().set(RangeWarning::Off);
            }
            self.close_gray();
            self.get_reading().set_if_changed(None);
            self.get_shot().set(next);
        });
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
        self.transaction(move |doc: &mut Document| Ok((f(doc)?, None)));
    }

    /// Publish edits and any frame diagnostics together, only after success.
    ///
    /// # Arguments
    ///
    /// - `Self` - Current edit session.
    /// - `F` - Worker producing a status message and optional stack report.
    fn transaction<F>(self, f: F)
    where
        F: FnOnce(&mut Document) -> Result<(String, Option<StackReport>), String> + Send + 'static,
    {
        let Some(snap) = self.get_shot().try_get_untracked() else {
            return;
        };
        let mode: ScreenMapping = self.screen_mapping();
        process(
            self,
            move || {
                let mut doc: Document = snap.doc.clone();
                let (msg, report): (String, Option<StackReport>) = f(&mut doc)?;
                Ok((compose_result(doc, mode, report), msg))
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
        let v: [f32; TRACKS.len()] = self.get_params().map(|s: Signal<f32>| s.get_untracked());
        grade_settings(v)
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
        self.clear_source();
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

    /// Preview source-pixel repairs before downsampling; use a proxy for ordinary grades.
    ///
    /// # Arguments
    ///
    /// - `Self` - Editor signals.
    pub(crate) fn preview_grade(self) {
        let params: Adjustments = self.settings();
        self.preview_filter(
            0,
            params.get_hot_pixel() > 0.0,
            move |image: &Rgba32FImage| Ok(Develop::develop(image, &params)),
        );
    }

    /// Invalidate pending previews without resetting the saved slider positions.
    ///
    /// # Arguments
    ///
    /// - `Self` - Editor session.
    pub(crate) fn discard_preview(self) {
        self.invalidate_preview();
        self.get_draft().set(None);
        self.get_compare().set(false);
    }

    /// Prevent a late preview from replacing a newer view after navigation.
    fn invalidate_preview(self) {
        self.get_preview_epoch()
            .set(self.get_preview_epoch().get_untracked().wrapping_add(1));
    }

    /// Read active detail controls, tracking them only inside a reactive effect.
    ///
    /// # Returns
    ///
    /// - `WaveProfile` - Scale settings copied before dispatching work.
    pub(crate) fn wave_settings(self) -> WaveProfile {
        let gains: [f32; 6] = self.get_gains().map(|s: Signal<f32>| s.get());
        let mode: usize = self.get_wave_mode().get();
        if mode == 0 {
            let noise: [f32; 6] = self.get_wave_noise().map(|s: Signal<f32>| s.get());
            WaveProfile::Luminance(gains, noise, self.get_wave_guard().get())
        } else if mode == 2 {
            let noise: [f32; 6] = self.get_wave_noise().map(|s: Signal<f32>| s.get());
            WaveProfile::OkLab(gains, noise, self.get_wave_guard().get())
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
            self.preview_filter(WAVE_TAB, false, move |image: &Rgba32FImage| {
                profile.render(image)
            });
        }
    }

    /// Compose a preview, rejecting stale worker results after panel changes.
    ///
    /// # Arguments
    ///
    /// - `Self` - Editor session.
    /// - `usize` - Owning inspector tab.
    /// - `bool` - Run on the original pixel grid for single-pixel defects.
    /// - `F` - Fallible linear-light adjustment.
    fn preview_filter<F>(self, tab: usize, original: bool, filter: F)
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
                let proxy: Document = if original {
                    let mut full: Document = snap.doc.clone();
                    full.edit(Edit::Filter(filter(snap.doc.active_image())?))?;
                    full
                } else {
                    snap.doc.preview_filtered(1280, filter)?
                };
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
                        _ if original => HOT_STATUS,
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
    /// Discard a view-only source proof when navigating or returning to the stack.
    pub(crate) fn clear_source(self) {
        if self.get_busy().get_untracked() && self.get_stack_picks().with_ref(Option::is_some) {
            self.invalidate_preview();
        }
        if self.get_stack_view().get_untracked().is_some() {
            self.get_stack_view().set(None);
            self.message(DONE);
        }
    }

    /// Inspect one raw input at the current zoom; never modify the active layer.
    ///
    /// # Arguments
    ///
    /// - `usize` - One-based original layer number on the report.
    pub(crate) fn inspect_source(self, layer: usize) {
        let Some(shot) = self.get_shot().try_get_untracked() else {
            return;
        };
        let epoch: u64 = self.get_preview_epoch().get_untracked();
        let stretch: bool = self.get_stretch().get_untracked().is_some();
        process(
            self,
            move || {
                let source: &Rgba32FImage = shot
                    .doc
                    .layers()
                    .get(layer.checked_sub(1).ok_or(REPORT_MISSING)?)
                    .ok_or(REPORT_MISSING)?
                    .source_image();
                if stretch {
                    let mut mapped: Rgba32FImage = source.clone();
                    map_screen(&mut mapped, ScreenMapping::Stretch);
                    return Ok(canvas_picture(&shot.doc, &mapped));
                }
                Ok(canvas_picture(&shot.doc, source))
            },
            move |buffer: ImageBuffer| {
                if self.get_preview_epoch().get_untracked() == epoch
                    && self.get_stack_picks().with_ref(Option::is_some)
                {
                    self.get_compare().set(false);
                    self.get_stack_view().set(Some((layer, buffer)));
                    self.message(&format!("原帧 #{layer} · 仅预览，保存与导出仍为合成图"));
                } else {
                    self.message(DONE);
                }
            },
        );
    }

    /// Recombine the report's immutable sources, preserving its coordinate system.
    pub(crate) fn restack(self) {
        let Some(picks) = self.get_stack_picks().get_untracked() else {
            return;
        };
        if !picks.contains(&true) {
            self.message(PICKS_EMPTY);
            return;
        }
        let Some(mut shot) = self.get_shot().try_get_untracked() else {
            return;
        };
        let mode: ScreenMapping = self.screen_mapping();
        process(
            self,
            move || {
                let report: &StackReport = shot.stack.as_ref().ok_or(REPORT_MISSING)?;
                if picks.iter().copied().eq(report.committed_picks()) {
                    return Err(PICKS_UNCHANGED.into());
                }
                let mut doc: Document = shot.doc.clone();
                let inputs: Vec<&Rgba32FImage> = report
                    .frames
                    .iter()
                    .map(|f: &StackFrame| doc.layers()[f.layer - 1].source_image())
                    .collect();
                let weights: Option<&[f32]> = match report.scope {
                    StackScope::FullFrame => None,
                    StackScope::OriginalSelection => {
                        Some(doc.selection().ok_or(STACK_SELECTION_MISSING)?)
                    }
                };
                let result: StackResult =
                    Astro::stack_picked(&inputs, &report.options, weights, &picks)?;
                let mut next: StackReport = report.clone();
                next.manual = true;
                next.used = result.get_used();
                for (frame, &decision) in next.frames.iter_mut().zip(result.get_decisions()) {
                    frame.decision = decision;
                }
                // Edit::Align replaces only the visible result, without applying the scoring mask.
                doc.edit(Edit::Align(vec![result.into_image()]))?;
                if doc.active_image().as_raw().as_ptr() == shot.doc.active_image().as_raw().as_ptr()
                {
                    Arc::make_mut(&mut shot).stack = Some(next);
                    return Ok((shot, None));
                }
                let message: String =
                    format!("已按勾选合成 {} / {} 帧", next.used, next.frames.len());
                Ok((compose_result(doc, mode, Some(next)), Some(message)))
            },
            move |(next, message): (Arc<Snapshot>, Option<String>)| {
                if let Some(text) = message {
                    self.accept(next, false);
                    self.message(&text);
                } else {
                    self.publish(next);
                    self.message(PICKS_IDENTICAL);
                }
            },
        );
    }

    /// Align the visible frames or place their stack on a new layer.
    ///
    /// # Arguments
    ///
    /// - `Self` - Current edit session.
    /// - `Integration` - Alignment, full-frame quality, or selection quality operation.
    pub(crate) fn integrate(self, operation: Integration) {
        let reg_idx: usize = self
            .get_reg()
            .get_untracked()
            .min(ALIGNMENTS.len().saturating_sub(1));
        let mode: Registration = ALIGNMENTS[reg_idx].2;
        let idx: usize = self.get_combine().get_untracked();
        let combine: Combine = if idx < INTEGRATORS.len() {
            INTEGRATORS[idx].2
        } else {
            let extra_idx: usize = (idx - INTEGRATORS.len())
                .min(pro_panels::PRO_EXTRA_COMBINERS.len().saturating_sub(1));
            pro_panels::PRO_EXTRA_COMBINERS[extra_idx].1
        };
        let sky_norm: SkyNormalization = [
            SkyNormalization::None,
            SkyNormalization::Additive,
            SkyNormalization::Multiplicative,
        ][self.get_extras().get_sky_norm().get_untracked().min(2)];
        let resample: ResampleFilter = [
            ResampleFilter::Bilinear,
            ResampleFilter::Bicubic,
            ResampleFilter::Lanczos3,
        ][self.get_extras().get_resample().get_untracked().min(2)];
        let mut options: StackOptions = StackOptions::default();
        options
            .set_registration(mode)
            .set_combine(combine)
            .set_keep(self.get_keep().get_untracked())
            .set_local(self.get_local().get_untracked())
            .set_sky_norm(sky_norm)
            .set_resample(resample);
        self.transaction(move |doc: &mut Document| {
            let frames: Vec<&Rgba32FImage> = doc.images();
            let count: usize = frames.len();
            if count < 2 {
                return Err(NEED_TWO.into());
            }
            let (result, scope): (StackResult, StackScope) = match operation {
                Integration::AlignOnly => {
                    let aligned: Vec<Rgba32FImage> = Astro::align(&frames, mode)?;
                    doc.edit(Edit::Align(aligned))?;
                    return Ok((format!("已配准 {count} 帧"), None));
                }
                Integration::Quality => (Astro::stack(&frames, &options)?, StackScope::FullFrame),
                Integration::Selection => {
                    let weights: &[f32] = doc.selection().ok_or(STACK_SELECTION_MISSING)?;
                    let result: StackResult = Astro::stack_in_selection(&frames, &options, weights)
                        .map_err(|error: String| {
                            if error == STACK_SELECTION_NO_DETAIL {
                                STACK_SELECTION_NO_DETAIL_MESSAGE.into()
                            } else {
                                error
                            }
                        })?;
                    (result, StackScope::OriginalSelection)
                }
            };
            let used: usize = result.get_used();
            let report: StackReport = StackReport::capture(doc, &result, options, scope)?;
            doc.edit(Edit::Stack(STACK_NAME.into(), result.into_image()))?;
            Ok((
                format!("已堆栈 {used} / {count} 帧 · 原始图层已隐藏"),
                Some(report),
            ))
        });
    }
}

/// Inherent implementation of [`StackReport`].
impl StackReport {
    /// Capture the input order before the stack hides its source layers.
    ///
    /// # Arguments
    ///
    /// - `&Document` - Source layers in document order.
    /// - `&StackResult<T>` - Decisions and offsets shared by analysis and rendering.
    /// - `StackOptions` - Frozen settings for repeatable manual recombination.
    /// - `StackScope` - Quality measurement scope at job submission.
    ///
    /// # Returns
    ///
    /// - `Result<Self, String>` - Frozen measurements or an inconsistent input registry.
    pub(crate) fn capture<T>(
        doc: &Document,
        result: &StackResult<T>,
        options: StackOptions,
        scope: StackScope,
    ) -> Result<Self, String> {
        Self::from_sources(
            doc.layers()
                .iter()
                .enumerate()
                .filter(|(_, layer): &(usize, &Layer)| layer.get_visible())
                .map(|(index, layer): (usize, &Layer)| (index, layer.get_name_ref().clone())),
            result,
            options,
            scope,
        )
    }

    /// Join measured diagnostics with source identities without requiring editable layers.
    ///
    /// # Arguments
    ///
    /// - `I` - Zero-based layer or window index and label in input order.
    /// - `&StackResult<T>` - Diagnostics for exactly those sources.
    /// - `StackOptions` - Original settings.
    /// - `StackScope` - Area used for scoring.
    ///
    /// # Returns
    ///
    /// - `Result<Self, String>` - Frozen report or a source and measurement mismatch.
    pub(crate) fn from_sources<T, I>(
        sources: I,
        result: &StackResult<T>,
        options: StackOptions,
        scope: StackScope,
    ) -> Result<Self, String>
    where
        I: Iterator<Item = (usize, String)>,
    {
        let registration: StackLabel = ALIGNMENTS
            .into_iter()
            .find_map(|(title, key, mode): (&str, &str, Registration)| {
                (mode == options.get_registration()).then_some((title, key))
            })
            .ok_or(REPORT_MISSING)?;
        let method: StackLabel = INTEGRATORS
            .into_iter()
            .find_map(|(title, key, combine): (&str, &str, Combine)| {
                (combine == options.get_combine()).then_some((title, key))
            })
            .or_else(|| {
                pro_panels::PRO_EXTRA_COMBINERS.into_iter().find_map(
                    |(title, combine): (&str, Combine)| {
                        (combine == options.get_combine()).then_some((title, title))
                    },
                )
            })
            .ok_or(REPORT_MISSING)?;
        let count: usize = result.get_decisions().len();
        if count != result.get_quality().len() || count != result.get_offsets().len() {
            return Err(REPORT_MISSING.into());
        }
        let mut frames: Vec<StackFrame> = Vec::with_capacity(count);
        let mut blank: usize = 0;
        for (index, name) in sources {
            let i: usize = frames.len();
            let decision: FrameDecision = *result.get_decisions().get(i).ok_or(REPORT_MISSING)?;
            blank += usize::from(decision == FrameDecision::Blank);
            frames.push(StackFrame {
                layer: index + 1,
                name,
                decision,
                quality: result.get_quality()[i],
                offset: result.get_offsets()[i],
            });
        }
        if frames.len() != count {
            return Err(REPORT_MISSING.into());
        }
        Ok(Self {
            frames,
            method,
            registration,
            scope,
            options,
            manual: false,
            used: result.get_used(),
            blank,
        })
    }

    /// Read the last completed selection in original source order.
    ///
    /// # Returns
    ///
    /// - `impl Iterator<Item = bool>` - One membership flag per source, including blank frames.
    pub(crate) fn committed_picks(&self) -> impl Iterator<Item = bool> + '_ {
        self.get_frames()
            .iter()
            .map(|frame: &StackFrame| frame.decision == FrameDecision::Used)
    }

    /// Export all committed inputs, including blanks, independently of UI pagination and pending picks.
    ///
    /// # Returns
    ///
    /// - `Vec<u8>` - UTF-8 CSV with a BOM, quoted names and CRLF record separators.
    pub(crate) fn csv(&self) -> Vec<u8> {
        let mut csv: String = String::from(REPORT_HEADER);
        let registered: bool = self.get_options().get_registration() != Registration::None;
        let scope: &str = match self.get_scope() {
            StackScope::FullFrame => "full",
            StackScope::OriginalSelection => "selection",
        };
        let selection: &str = if self.get_manual() { "manual" } else { "auto" };
        for (i, frame) in self.get_frames().iter().enumerate() {
            let reference: bool = registered && i == 0;
            let decision: &str = match frame.decision {
                FrameDecision::Used => "used",
                FrameDecision::BelowCut => "below_cut",
                FrameDecision::Blank => "blank",
                FrameDecision::Excluded => "excluded",
            };
            let _: fmt::Result = write!(csv, "{},\"", frame.layer);
            // Quoting separates cells but does not prevent evaluation by spreadsheets.
            let name: &str = &frame.name;
            let text: &str = name.trim_start_matches(|c: char| {
                c.is_whitespace() || c.is_control() || matches!(c, '\u{feff}' | '\u{200b}')
            });
            if name.starts_with(['\t', '\n', '\r'])
                || text.starts_with(['=', '+', '-', '@', '＝', '＋', '－', '＠'])
            {
                csv.push('\'');
            }
            for c in name.chars() {
                if c == '"' {
                    csv.push('"');
                }
                csv.push(c);
            }
            let _: fmt::Result = write!(csv, "\",{decision},");
            if frame.decision != FrameDecision::Blank {
                let _: fmt::Result = write!(csv, "{:.6}", f64::from(frame.quality) * 100.0);
            }
            let _: fmt::Result = write!(csv, ",{},", u8::from(reference));
            if registered && !reference && frame.decision != FrameDecision::Blank {
                let offset: Offset = frame.offset;
                let _: fmt::Result = write!(
                    csv,
                    "{:.6},{:.6},{:.6}",
                    offset.get_dx(),
                    offset.get_dy(),
                    offset.get_rotation().to_degrees()
                );
            } else {
                csv.push_str(",,");
            }
            let _: fmt::Result = write!(
                csv,
                ",{},{},{scope},{selection},",
                self.get_registration().1,
                self.get_method().1
            );
            if !self.get_manual() {
                let _: fmt::Result = write!(csv, "{}", self.get_options().get_keep());
            }
            csv.push_str("\r\n");
        }
        csv.into_bytes()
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
            Self::Luminance(gains, noise, _) | Self::OkLab(gains, noise, _) => {
                gains == [0.0; 6] && noise == [0.0; 6]
            }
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
            Self::OkLab(gains, noise, guard) => {
                Astro::luma_wavelets_oklab(image, gains, noise, guard)
            }
            Self::Channels(gains, threshold) => Ok(Astro::wavelets(image, gains, threshold)),
        }
    }
}
