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
        let (ui_bridge, agent_hub): (Arc<Mutex<InMemoryUiBridge>>, Arc<ConcurrentAgentHub>) =
            agent_ui::create_live_hub_pair();
        let video_cache: Arc<VideoWorkspaceCache> = Arc::new(VideoWorkspaceCache::new(
            WORKSPACE_VIDEO_CACHE_MAX_BYTES,
            WORKSPACE_VIDEO_CACHE_PROJ_BYTES,
        ));
        let video_pool: Arc<StreamingDecoderPool> =
            Arc::new(StreamingDecoderPool::new(WORKSPACE_STREAM_DECODER_POOL_MAX));
        let mut initial_video: VideoSession = video_studio::initial_session();
        initial_video.attach_shared_cache(Arc::clone(&video_cache));
        initial_video.attach_stream_pool(Arc::clone(&video_pool));
        let initial_ram: u64 = estimate_tab_ram_bytes(ProjectKind::Photo, &initial, None, None);
        let initial_tab: DocumentTab = DocumentTab {
            id: 1,
            kind: ProjectKind::Photo,
            title: format!("{} 1", i18n::L_TAB_PREFIX.0),
            snapshot: initial.clone(),
            video: None,
            video_frame: None,
            before: before_img.clone(),
            stretch: initial.mapped.clone(),
            camera: Vec::new(),
            dirty: false,
            zoom: 1.0,
            pan: (0.0, 0.0),
            show_rulers: false,
            guide_mode: CanvasGuideMode::Off,
            active_tool: 0,
            ram_bytes: initial_ram,
            render_ms: initial.render_ms,
        };
        Self {
            extras: StudioExtras {
                workspace: Signal::new(WorkspaceMode::Photo),
                light_theme: Signal::new(false),
                studio_theme: Signal::new(StudioTheme::Dark),
                locale: Signal::new(StudioLocale::Zh),
                video_cache: Signal::new(video_cache),
                video_pool: Signal::new(video_pool),
                video: Signal::new(initial_video),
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
                agent_hub: Signal::new(agent_hub),
                hub_synced_revs: Signal::new(BTreeMap::new()),
                ui_bridge_badge: Signal::new(None),
                macro_recording: Signal::new(false),
                macro_name: Signal::new(agent_ui::AGENT_MACRO_DEFAULT_NAME.to_owned()),
                film_stock: Signal::new(None),
                cube_lut_preview: Signal::new(String::new()),
                video_interchange_preview: Signal::new(String::new()),
                hydrated_photo_snap: Signal::new(None),
                hydrated_video_fp: Signal::new(None),
                dual_project: Signal::new(false),
                dual_secondary_tab: Signal::new(None),
                project_jobs: Signal::new(BTreeMap::new()),
                hydrated_tab_snaps: Signal::new(BTreeMap::new()),
                hydrated_tab_video_fps: Signal::new(BTreeMap::new()),
                multi_ai_preset: Signal::new(0),
                multi_ai_report: Signal::new(None),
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
    /// Return the stable project identifier (`DocumentTab::id`) of the currently active tab.
    ///
    /// # Returns
    ///
    /// - `u64`: Active project tab ID (defaults to `1` if tabs are empty).
    pub(crate) fn active_tab_id(self) -> u64 {
        let active: usize = self.get_extras().get_active_tab().get_untracked();
        self.get_extras()
            .get_tabs()
            .with_ref(|tabs: &Vec<DocumentTab>| tabs.get(active).map_or(1, |t: &DocumentTab| t.id))
    }
    /// Attach Studio's shared [`VideoWorkspaceCache`] and [`StreamingDecoderPool`] to a [`VideoSession`].
    ///
    /// # Arguments
    ///
    /// - `&mut VideoSession` - Target video session receiving shared pool handles.
    pub(crate) fn attach_shared_video_pools(self, vs: &mut VideoSession) {
        vs.attach_shared_cache(self.get_extras().get_video_cache().get_untracked());
        vs.attach_stream_pool(self.get_extras().get_video_pool().get_untracked());
    }
    /// Switch to the broadcast `Scopes` workspace while clearing any stale Dual-Project status footer.
    pub(crate) fn enter_scopes_workspace(self) {
        let _: bool = self
            .get_extras()
            .get_workspace()
            .set_if_changed(WorkspaceMode::Scopes);
        let cur_status: String = self.get_status().get_untracked();
        if cur_status == i18n::L_DUAL_ON.0 || cur_status == i18n::L_DUAL_ON.1 {
            self.message(READY);
        }
    }
    /// Return the total live single-process RAM usage across all open project tabs and shared video frame caches.
    ///
    /// # Returns
    ///
    /// - `u64`: Deduplicated live memory footprint in bytes.
    pub(crate) fn total_workspace_ram_bytes(self) -> u64 {
        let tabs_bytes: u64 = self
            .get_extras()
            .get_tabs()
            .with_ref(|tabs: &Vec<DocumentTab>| {
                let mut seen_px: BTreeSet<usize> = BTreeSet::new();
                let mut seen_disp: BTreeSet<u64> = BTreeSet::new();
                let mut total: u64 = 0;
                for tab in tabs {
                    let mut tab_bytes: u64 = tab.ram_bytes;
                    if tab.kind == ProjectKind::Photo {
                        let mut tab_seen_px: BTreeSet<usize> = BTreeSet::new();
                        for layer in tab.snapshot.doc.layers() {
                            let px_ptr: usize = layer.source_image().as_raw().as_ptr() as usize;
                            if tab_seen_px.insert(px_ptr) && !seen_px.insert(px_ptr) {
                                let px_bytes: u64 =
                                    (layer.source_image().as_raw().len() * 4) as u64;
                                tab_bytes = tab_bytes.saturating_sub(px_bytes);
                            }
                            if let Some(mask) = layer.mask() {
                                let mask_ptr: usize = mask.as_ptr() as usize;
                                if tab_seen_px.insert(mask_ptr) && !seen_px.insert(mask_ptr) {
                                    let mask_bytes: u64 = (mask.len() * 4) as u64;
                                    tab_bytes = tab_bytes.saturating_sub(mask_bytes);
                                }
                            }
                        }
                        if let Some(sel) = tab.snapshot.doc.selection() {
                            let sel_ptr: usize = sel.as_ptr() as usize;
                            if tab_seen_px.insert(sel_ptr) && !seen_px.insert(sel_ptr) {
                                let sel_bytes: u64 = (sel.len() * 4) as u64;
                                tab_bytes = tab_bytes.saturating_sub(sel_bytes);
                            }
                        }
                        let buf_id: u64 = tab.snapshot.buffer.get_id();
                        if !seen_disp.insert(buf_id) {
                            let buf_bytes: u64 = u64::from(tab.snapshot.buffer.get_width())
                                * u64::from(tab.snapshot.buffer.get_height())
                                * 4;
                            tab_bytes = tab_bytes.saturating_sub(buf_bytes);
                        }
                        if let Some(mapped) = tab.snapshot.mapped.as_ref() {
                            let map_id: u64 = mapped.get_id();
                            if !seen_disp.insert(map_id) {
                                let map_bytes: u64 = u64::from(mapped.get_width())
                                    * u64::from(mapped.get_height())
                                    * 4;
                                tab_bytes = tab_bytes.saturating_sub(map_bytes);
                            }
                        }
                    }
                    total = total.saturating_add(tab_bytes);
                }
                total
            });
        let video_cache_bytes: u64 = self
            .get_extras()
            .get_video_cache()
            .get_untracked()
            .used_bytes() as u64;
        tabs_bytes.saturating_add(video_cache_bytes)
    }
    /// Resolve the secondary tab index displayed in Pane B when Dual-Project Split View is active.
    ///
    /// # Returns
    ///
    /// - `Option<usize>`: Distinct open tab index for Pane B, or `None` if fewer than 2 tabs exist.
    pub(crate) fn secondary_tab_index(self) -> Option<usize> {
        let active: usize = self.get_extras().get_active_tab().get_untracked();
        let count: usize = self.get_extras().get_tabs().with_ref(Vec::len);
        if count < 2 {
            return None;
        }
        if let Some(sec) = self.get_extras().get_dual_secondary_tab().get_untracked()
            && sec < count
            && sec != active
        {
            return Some(sec);
        }
        Some(if active == 0 { 1 } else { 0 })
    }
    /// Persist the active project signals into its multi-project tab slot.
    pub(crate) fn sync_active_tab(self) {
        let active: usize = self.get_extras().get_active_tab().get_untracked();
        let snap_opt: Option<Arc<Snapshot>> = self.get_shot().try_get_untracked();
        let before: ImageBuffer = self.get_before().get_untracked();
        let stretch: Option<ImageBuffer> = self.get_stretch().get_untracked();
        let camera: CameraInfo = self.get_camera().get_untracked();
        let dirty: bool = self.get_dirty().get_untracked();
        let zoom: f32 = self.get_zoom().get_untracked();
        let pan: (f32, f32) = self.get_pan().get_untracked();
        let v_session: VideoSession = self.get_extras().get_video().get_untracked();
        let v_frame: Option<ImageBuffer> = self.get_extras().get_video_frame().get_untracked();
        let v_zoom: f32 = self.get_extras().get_video_zoom().get_untracked();
        let v_pan: (f32, f32) = self.get_extras().get_video_pan().get_untracked();
        let show_rulers: bool = self.get_extras().get_show_rulers().get_untracked();
        let guide_mode: CanvasGuideMode = self.get_extras().get_guide_mode().get_untracked();
        let active_tool: usize = self.get_tool().get_untracked();
        let _: bool = self
            .get_extras()
            .get_tabs()
            .update(|tabs: &mut Vec<DocumentTab>| {
                if let Some(tab) = tabs.get_mut(active) {
                    let mut changed: bool = false;
                    match tab.kind {
                        ProjectKind::Photo => {
                            if let Some(snap) = snap_opt
                                && !Arc::ptr_eq(&tab.snapshot, &snap)
                            {
                                tab.render_ms = snap.render_ms;
                                tab.snapshot = snap;
                                changed = true;
                            }
                            if tab.dirty != dirty
                                || (tab.zoom - zoom).abs() > 1.0e-5
                                || (tab.pan.0 - pan.0).abs() > 1.0e-4
                                || (tab.pan.1 - pan.1).abs() > 1.0e-4
                                || tab.show_rulers != show_rulers
                                || tab.guide_mode != guide_mode
                                || tab.active_tool != active_tool
                                || tab.stretch.is_some() != stretch.is_some()
                            {
                                changed = true;
                            }
                            if changed {
                                tab.before = before;
                                tab.stretch = stretch;
                                tab.camera = camera;
                                tab.dirty = dirty;
                                tab.zoom = zoom;
                                tab.pan = pan;
                                tab.show_rulers = show_rulers;
                                tab.guide_mode = guide_mode;
                                tab.active_tool = active_tool;
                            }
                        }
                        ProjectKind::Video => {
                            let next_dirty: bool = v_session.is_dirty();
                            let vid_diff: bool =
                                tab.video.as_deref().is_none_or(|prev: &VideoSession| {
                                    prev.get_revision() != v_session.get_revision()
                                        || prev.get_cache_epoch() != v_session.get_cache_epoch()
                                        || prev.get_project() != v_session.get_project()
                                });
                            if vid_diff {
                                let mut synced_vs: VideoSession = v_session;
                                self.attach_shared_video_pools(&mut synced_vs);
                                tab.video = Some(Arc::new(synced_vs));
                                changed = true;
                            }
                            if vid_diff
                                || tab.dirty != next_dirty
                                || (tab.zoom - v_zoom).abs() > 1.0e-5
                                || (tab.pan.0 - v_pan.0).abs() > 1.0e-4
                                || (tab.pan.1 - v_pan.1).abs() > 1.0e-4
                                || tab.video_frame.is_some() != v_frame.is_some()
                            {
                                tab.dirty = next_dirty;
                                tab.video_frame = v_frame;
                                tab.zoom = v_zoom;
                                tab.pan = v_pan;
                                changed = true;
                            }
                        }
                    }
                    let next_ram: u64 = estimate_tab_ram_bytes(
                        tab.kind,
                        &tab.snapshot,
                        tab.video.as_deref(),
                        tab.video_frame.as_ref(),
                    );
                    if tab.ram_bytes != next_ram {
                        tab.ram_bytes = next_ram;
                        changed = true;
                    }
                    return changed;
                }
                false
            });
    }
    /// Open a fresh blank Photo project tab and switch focus to it without losing existing tabs.
    pub(crate) fn add_doc_tab(self) {
        if self.get_busy().get_untracked() {
            self.message(WAIT_MSG);
            return;
        }
        self.sync_active_tab();
        let next_id: u64 = self.get_extras().get_next_tab_id().get_untracked();
        let _: bool = self.get_extras().get_next_tab_id().set(next_id + 1);
        let title: String = format!("{} {next_id}", i18n::L_TAB_PREFIX.0);
        let Ok(doc) = Document::new(Rgba32FImage::from_pixel(
            512,
            384,
            Rgba([0.08, 0.10, 0.14, 1.0]),
        )) else {
            return;
        };
        let snap: Arc<Snapshot> = compose(doc);
        let before_img: ImageBuffer = snap.mapped.as_ref().unwrap_or(&snap.buffer).clone();
        let ram_bytes: u64 = estimate_tab_ram_bytes(ProjectKind::Photo, &snap, None, None);
        let tab: DocumentTab = DocumentTab {
            id: next_id,
            kind: ProjectKind::Photo,
            title,
            snapshot: snap.clone(),
            video: None,
            video_frame: None,
            before: before_img.clone(),
            stretch: snap.mapped.clone(),
            camera: Vec::new(),
            dirty: false,
            zoom: 1.0,
            pan: (0.0, 0.0),
            show_rulers: false,
            guide_mode: CanvasGuideMode::Off,
            active_tool: 0,
            ram_bytes,
            render_ms: snap.render_ms,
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
        let ws: WorkspaceMode = self.get_extras().get_workspace().get_untracked();
        if ws == WorkspaceMode::VideoStudio {
            let _: bool = self.get_extras().get_workspace().set(WorkspaceMode::Photo);
        }
        self.load_tab_state(snap, before_img, Vec::new(), false, 1.0, (0.0, 0.0));
        let _: bool = self.get_extras().get_show_rulers().set_if_changed(false);
        let _: bool = self
            .get_extras()
            .get_guide_mode()
            .set_if_changed(CanvasGuideMode::Off);
        let _: bool = self.get_tool().set_if_changed(0);
        show_toast(
            self,
            i18n::t_untracked(self, i18n::L_TAB_CREATED),
            EuvTone::Success,
        );
    }
    /// Open a fresh independent Multi-Track Video project tab in the same single-process studio.
    pub(crate) fn add_video_tab(self) {
        if self.get_busy().get_untracked() {
            self.message(WAIT_MSG);
            return;
        }
        self.sync_active_tab();
        let next_id: u64 = self.get_extras().get_next_tab_id().get_untracked();
        let _: bool = self.get_extras().get_next_tab_id().set(next_id + 1);
        let title: String = format!("{} {next_id}", i18n::L_VIDEO_TAB_PREFIX.0);
        let mut vs: VideoSession = video_studio::initial_session();
        self.attach_shared_video_pools(&mut vs);
        let t: f64 = vs.get_project().get_playhead_sec();
        let vframe: Option<ImageBuffer> = vs
            .render_frame_cached_at(t)
            .ok()
            .map(|f: Arc<Rgba32FImage>| video_studio::rgba32f_to_buffer(&f));
        let Some(fallback_snap) = self.get_shot().try_get_untracked() else {
            return;
        };
        let before_img: ImageBuffer = vframe
            .clone()
            .unwrap_or_else(|| fallback_snap.buffer.clone());
        let ram_bytes: u64 = estimate_tab_ram_bytes(
            ProjectKind::Video,
            &fallback_snap,
            Some(&vs),
            vframe.as_ref(),
        );
        let vs_arc: Arc<VideoSession> = Arc::new(vs);
        let mirror_vs: VideoSession = (*vs_arc).clone();
        let tab: DocumentTab = DocumentTab {
            id: next_id,
            kind: ProjectKind::Video,
            title,
            snapshot: fallback_snap,
            video: Some(vs_arc),
            video_frame: vframe.clone(),
            before: before_img,
            stretch: None,
            camera: Vec::new(),
            dirty: false,
            zoom: 1.0,
            pan: (0.0, 0.0),
            show_rulers: false,
            guide_mode: CanvasGuideMode::Off,
            active_tool: 0,
            ram_bytes,
            render_ms: 0.0,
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
        let _: bool = self.get_extras().get_video().set(mirror_vs);
        let _: bool = self.get_extras().get_video_frame().set(vframe);
        let _: bool = self.get_extras().get_video_zoom().set_if_changed(1.0);
        let _: bool = self.get_extras().get_video_pan().set_if_changed((0.0, 0.0));
        let ws: WorkspaceMode = self.get_extras().get_workspace().get_untracked();
        if ws == WorkspaceMode::Photo {
            let _: bool = self
                .get_extras()
                .get_workspace()
                .set(WorkspaceMode::VideoStudio);
        }
        show_toast(
            self,
            i18n::t_untracked(self, i18n::L_TAB_VIDEO_CREATED),
            EuvTone::Success,
        );
    }
    /// Fork the active Photo or Video project into a brand-new independent tab with O(1) snapshot sharing.
    pub(crate) fn fork_active_tab(self) {
        if self.get_busy().get_untracked() {
            self.message(WAIT_MSG);
            return;
        }
        self.sync_active_tab();
        let active: usize = self.get_extras().get_active_tab().get_untracked();
        let src_opt: Option<DocumentTab> = self
            .get_extras()
            .get_tabs()
            .with_ref(|tabs: &Vec<DocumentTab>| tabs.get(active).cloned());
        let Some(mut cloned) = src_opt else {
            return;
        };
        let next_id: u64 = self.get_extras().get_next_tab_id().get_untracked();
        let _: bool = self.get_extras().get_next_tab_id().set(next_id + 1);
        cloned.id = next_id;
        cloned.title = format!("{} {next_id}", i18n::L_FORK_PREFIX.0);
        match cloned.kind {
            ProjectKind::Photo => {
                let forked_doc: Document = cloned.snapshot.doc.fork_cow();
                let forked_snap: Arc<Snapshot> = Arc::new(Snapshot {
                    doc: forked_doc,
                    buffer: cloned.snapshot.buffer.clone(),
                    mapped: cloned.snapshot.mapped.clone(),
                    hist: cloned.snapshot.hist,
                    hist_texture: cloned.snapshot.hist_texture.clone(),
                    ants_texture: cloned.snapshot.ants_texture.clone(),
                    rubylith_texture: cloned.snapshot.rubylith_texture.clone(),
                    render_ms: 0.0,
                    range: cloned.snapshot.range,
                    description: cloned.snapshot.description.clone(),
                    stack: cloned.snapshot.stack.clone(),
                });
                cloned.ram_bytes =
                    estimate_tab_ram_bytes(ProjectKind::Photo, &forked_snap, None, None);
                cloned.snapshot = forked_snap;
            }
            ProjectKind::Video => {
                if let Some(src_vs) = cloned.video.as_ref() {
                    let mut forked_vs: VideoSession = (**src_vs).clone();
                    self.attach_shared_video_pools(&mut forked_vs);
                    let t: f64 = forked_vs.get_project().get_playhead_sec();
                    let vframe: Option<ImageBuffer> = forked_vs
                        .render_frame_cached_at(t)
                        .ok()
                        .map(|f: Arc<Rgba32FImage>| video_studio::rgba32f_to_buffer(&f));
                    cloned.video_frame = vframe.or(cloned.video_frame);
                    cloned.ram_bytes = estimate_tab_ram_bytes(
                        ProjectKind::Video,
                        &cloned.snapshot,
                        Some(&forked_vs),
                        cloned.video_frame.as_ref(),
                    );
                    cloned.video = Some(Arc::new(forked_vs));
                }
            }
        }
        let mut next_idx: usize = 0;
        let _: bool = self
            .get_extras()
            .get_tabs()
            .update(|tabs: &mut Vec<DocumentTab>| {
                tabs.push(cloned.clone());
                next_idx = tabs.len().saturating_sub(1);
                true
            });
        let _: bool = self.get_extras().get_active_tab().set(next_idx);
        self.activate_tab_record(cloned);
        show_toast(
            self,
            i18n::t_untracked(self, i18n::L_TAB_FORKED),
            EuvTone::Success,
        );
    }
    /// Switch to an existing multi-project tab by index in `< 2ms` without blocking on sibling tab jobs.
    ///
    /// # Arguments
    ///
    /// - `usize` - Target tab index.
    pub(crate) fn switch_doc_tab(self, index: usize) {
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
            if self.get_extras().get_dual_secondary_tab().get_untracked() == Some(index) {
                let _: bool = self
                    .get_extras()
                    .get_dual_secondary_tab()
                    .set(Some(current));
            }
            let _: bool = self.get_extras().get_active_tab().set(index);
            self.activate_tab_record(tab);
        }
    }
    /// Toggle Dual-Project Simultaneous Split View (`A | B`) when at least 2 project tabs are open.
    pub(crate) fn toggle_dual_project(self) {
        let count: usize = self.get_extras().get_tabs().with_ref(Vec::len);
        if count < 2 {
            let msg: &str = i18n::t_untracked(self, i18n::L_DUAL_NEED_TWO);
            self.message(msg);
            show_toast(self, msg, EuvTone::Warning);
            return;
        }
        self.sync_active_tab();
        let next: bool = !self.get_extras().get_dual_project().get_untracked();
        let _: bool = self.get_extras().get_dual_project().set(next);
        if next && self.secondary_tab_index().is_some() {
            let sec: Option<usize> = self.secondary_tab_index();
            let _: bool = self.get_extras().get_dual_secondary_tab().set(sec);
            let msg: &str = i18n::t_untracked(self, i18n::L_DUAL_ON);
            self.message(msg);
            show_toast(self, msg, EuvTone::Success);
        } else {
            let msg: &str = i18n::t_untracked(self, i18n::L_DUAL_OFF);
            self.message(msg);
        }
    }
    /// Cycle which non-active open project tab is rendered in Pane B of Dual-Project Split View.
    pub(crate) fn cycle_dual_secondary(self) {
        let active: usize = self.get_extras().get_active_tab().get_untracked();
        let count: usize = self.get_extras().get_tabs().with_ref(Vec::len);
        if count < 2 {
            return;
        }
        let cur_sec: usize = self.secondary_tab_index().unwrap_or(0);
        let mut next: usize = (cur_sec + 1) % count;
        if next == active {
            next = (next + 1) % count;
        }
        let _: bool = self.get_extras().get_dual_secondary_tab().set(Some(next));
    }
    /// Focus Secondary Project B in Dual-Project Split View, cleanly swapping active focus A <-> B.
    pub(crate) fn focus_dual_secondary(self) {
        let Some(sec_idx) = self.secondary_tab_index() else {
            return;
        };
        self.switch_doc_tab(sec_idx);
    }
    /// Transfer active Project A's perceptual OKLab color grade/look directly onto Secondary Project B.
    pub(crate) fn sync_grade_to_secondary(self) {
        self.sync_active_tab();
        let active: usize = self.get_extras().get_active_tab().get_untracked();
        let Some(sec_idx) = self.secondary_tab_index() else {
            self.message(i18n::t_untracked(self, i18n::L_DUAL_NEED_TWO));
            return;
        };
        let pair: Option<(DocumentTab, DocumentTab)> =
            self.get_extras()
                .get_tabs()
                .with_ref(|tabs: &Vec<DocumentTab>| {
                    Some((tabs.get(active)?.clone(), tabs.get(sec_idx)?.clone()))
                });
        let Some((tab_a, mut tab_b)) = pair else {
            return;
        };
        let ref_img: Option<Rgba32FImage> = match tab_a.kind {
            ProjectKind::Photo => Some(tab_a.snapshot.doc.render()),
            ProjectKind::Video => tab_a.video.as_ref().and_then(|vs: &Arc<VideoSession>| {
                let t: f64 = vs.get_project().get_playhead_sec();
                vs.render_frames_parallel(&[t])
                    .ok()
                    .and_then(|mut frames: Vec<Rgba32FImage>| frames.pop())
            }),
        };
        let Some(reference) = ref_img else {
            return;
        };
        let loc: StudioLocale = self.get_extras().get_locale().get_untracked();
        let src_title: String = shell::localize_tab_title(&tab_a.title, loc);
        let mode: ScreenMapping = self.screen_mapping();
        match tab_b.kind {
            ProjectKind::Photo => {
                let mut doc_b: Document = tab_b.snapshot.doc.clone();
                let matched: Rgba32FImage =
                    VideoIo::match_clip_color(doc_b.active_image(), &reference, 0.75);
                if doc_b.edit(Edit::Replace(matched)).is_ok() {
                    let next_snap: Arc<Snapshot> = compose_result(doc_b, mode, None);
                    tab_b.render_ms = next_snap.render_ms;
                    tab_b.snapshot = next_snap;
                    tab_b.dirty = true;
                    tab_b.ram_bytes =
                        estimate_tab_ram_bytes(ProjectKind::Photo, &tab_b.snapshot, None, None);
                }
            }
            ProjectKind::Video => {
                if let Some(src_vs_b) = tab_b.video.as_ref() {
                    let mut vs_b: VideoSession = (**src_vs_b).clone();
                    self.attach_shared_video_pools(&mut vs_b);
                    let t: f64 = vs_b.get_project().get_playhead_sec();
                    if let Ok(target) = vs_b.render_frame_cached_at(t) {
                        let matched: Rgba32FImage =
                            VideoIo::match_clip_color(&target, &reference, 0.75);
                        let buf: ImageBuffer = video_studio::rgba32f_to_buffer(&matched);
                        let src_id: String = format!("sync-grade-from-{}", tab_a.id);
                        vs_b.register_memory_source(src_id.clone(), vec![matched]);
                        let tr_id: u64 = vs_b
                            .get_project()
                            .get_video_tracks()
                            .first()
                            .map_or(0, |tr: &VideoTrack| tr.get_id());
                        if tr_id != 0 {
                            let clip: VideoClip = VideoClip::with_kind(
                                0,
                                format!("Grade {src_title}"),
                                ClipKind::MemoryFrames {
                                    source_id: src_id,
                                    fps: 30.0,
                                },
                                t,
                                0.0,
                                3.0,
                            );
                            let _: Result<u64, String> = vs_b.add_video_clip(tr_id, clip);
                        }
                        let _: Result<Arc<Rgba32FImage>, String> = vs_b.render_frame_cached_at(t);
                        tab_b.video_frame = Some(buf);
                        tab_b.dirty = true;
                        tab_b.ram_bytes = estimate_tab_ram_bytes(
                            ProjectKind::Video,
                            &tab_b.snapshot,
                            Some(&vs_b),
                            tab_b.video_frame.as_ref(),
                        );
                        tab_b.video = Some(Arc::new(vs_b));
                    }
                }
            }
        }
        let _: bool = self
            .get_extras()
            .get_tabs()
            .update(|tabs: &mut Vec<DocumentTab>| {
                if let Some(slot) = tabs.get_mut(sec_idx) {
                    *slot = tab_b;
                    return true;
                }
                false
            });
        let msg: &str = i18n::t_untracked(self, i18n::L_GRADE_SYNCED);
        self.message(msg);
        show_toast(self, msg, EuvTone::Success);
    }
    /// Copy active Project A's active layer (or video playhead frame) into Secondary Project B in memory.
    pub(crate) fn copy_layer_to_secondary(self) {
        self.sync_active_tab();
        let active: usize = self.get_extras().get_active_tab().get_untracked();
        let Some(sec_idx) = self.secondary_tab_index() else {
            self.message(i18n::t_untracked(self, i18n::L_DUAL_NEED_TWO));
            return;
        };
        let pair: Option<(DocumentTab, DocumentTab)> =
            self.get_extras()
                .get_tabs()
                .with_ref(|tabs: &Vec<DocumentTab>| {
                    Some((tabs.get(active)?.clone(), tabs.get(sec_idx)?.clone()))
                });
        let Some((tab_a, mut tab_b)) = pair else {
            return;
        };
        let src_img: Option<Rgba32FImage> = match tab_a.kind {
            ProjectKind::Photo => Some(tab_a.snapshot.doc.active_image().clone()),
            ProjectKind::Video => tab_a.video.as_ref().and_then(|vs: &Arc<VideoSession>| {
                let t: f64 = vs.get_project().get_playhead_sec();
                vs.render_frames_parallel(&[t])
                    .ok()
                    .and_then(|mut frames: Vec<Rgba32FImage>| frames.pop())
            }),
        };
        let Some(layer_pixels) = src_img else {
            return;
        };
        let loc: StudioLocale = self.get_extras().get_locale().get_untracked();
        let src_title: String = shell::localize_tab_title(&tab_a.title, loc);
        let mode: ScreenMapping = self.screen_mapping();
        match tab_b.kind {
            ProjectKind::Photo => {
                let mut doc_b: Document = tab_b.snapshot.doc.clone();
                let (bw, bh): (u32, u32) = doc_b.active_image().dimensions();
                let fitted: Rgba32FImage = resize_rgba32f_bilinear(&layer_pixels, bw, bh);
                let layer_name: String = format!("From {src_title}");
                if doc_b.edit(Edit::Add(layer_name, fitted)).is_ok() {
                    let next_snap: Arc<Snapshot> = compose_result(doc_b, mode, None);
                    tab_b.render_ms = next_snap.render_ms;
                    tab_b.snapshot = next_snap;
                    tab_b.dirty = true;
                    tab_b.ram_bytes =
                        estimate_tab_ram_bytes(ProjectKind::Photo, &tab_b.snapshot, None, None);
                }
            }
            ProjectKind::Video => {
                if let Some(src_vs_b) = tab_b.video.as_ref() {
                    let mut vs_b: VideoSession = (**src_vs_b).clone();
                    self.attach_shared_video_pools(&mut vs_b);
                    let src_id: String = format!("layer-from-tab-{}", tab_a.id);
                    let t: f64 = vs_b.get_project().get_playhead_sec();
                    vs_b.register_memory_source(src_id.clone(), vec![layer_pixels]);
                    let tr_id: u64 = vs_b
                        .get_project()
                        .get_video_tracks()
                        .first()
                        .map_or(0, |tr: &VideoTrack| tr.get_id());
                    if tr_id != 0 {
                        let clip: VideoClip = VideoClip::with_kind(
                            0,
                            format!("Layer {src_title}"),
                            ClipKind::MemoryFrames {
                                source_id: src_id,
                                fps: 30.0,
                            },
                            t,
                            0.0,
                            3.0,
                        );
                        let _: Result<u64, String> = vs_b.add_video_clip(tr_id, clip);
                    }
                    let vframe: Option<ImageBuffer> = vs_b
                        .render_frame_cached_at(t)
                        .ok()
                        .map(|f: Arc<Rgba32FImage>| video_studio::rgba32f_to_buffer(&f));
                    tab_b.video_frame = vframe;
                    tab_b.dirty = true;
                    tab_b.ram_bytes = estimate_tab_ram_bytes(
                        ProjectKind::Video,
                        &tab_b.snapshot,
                        Some(&vs_b),
                        tab_b.video_frame.as_ref(),
                    );
                    tab_b.video = Some(Arc::new(vs_b));
                }
            }
        }
        let _: bool = self
            .get_extras()
            .get_tabs()
            .update(|tabs: &mut Vec<DocumentTab>| {
                if let Some(slot) = tabs.get_mut(sec_idx) {
                    *slot = tab_b;
                    return true;
                }
                false
            });
        let msg: &str = i18n::t_untracked(self, i18n::L_LAYER_COPIED_B);
        self.message(msg);
        show_toast(self, msg, EuvTone::Success);
    }
    /// Apply a completed background photo [`Snapshot`] to `tab_id` without clobbering a switched active tab.
    ///
    /// # Arguments
    ///
    /// - `u64` - Stable `DocumentTab::id` that originated the background work.
    /// - `Arc<Snapshot>` - Completed snapshot to install.
    pub(crate) fn apply_tab_snapshot(self, tab_id: u64, next_snap: Arc<Snapshot>) {
        if self.active_tab_id() == tab_id {
            self.accept(next_snap, false);
            self.message(DONE);
            return;
        }
        let _: bool = self
            .get_extras()
            .get_tabs()
            .update(|tabs: &mut Vec<DocumentTab>| {
                if let Some(tab) = tabs.iter_mut().find(|t: &&mut DocumentTab| t.id == tab_id) {
                    tab.render_ms = next_snap.render_ms;
                    tab.snapshot = next_snap;
                    tab.dirty = true;
                    tab.ram_bytes =
                        estimate_tab_ram_bytes(ProjectKind::Photo, &tab.snapshot, None, None);
                    return true;
                }
                false
            });
        let msg: &str = i18n::t_untracked(self, i18n::L_TAB_JOB_DONE);
        show_toast(self, msg, EuvTone::Success);
    }
    /// Apply a completed background [`VideoSession`] and rendered frame to `tab_id` cleanly.
    ///
    /// # Arguments
    ///
    /// - `u64` - Stable `DocumentTab::id` that originated the background work.
    /// - `VideoSession` - Updated video session.
    /// - `Option<ImageBuffer>` - Updated display playhead texture.
    pub(crate) fn apply_tab_video(
        self,
        tab_id: u64,
        mut vs: VideoSession,
        frame_buf: Option<ImageBuffer>,
    ) {
        self.attach_shared_video_pools(&mut vs);
        if self.active_tab_id() == tab_id {
            if let Some(buf) = frame_buf.clone() {
                let _: bool = self.get_extras().get_video_frame().set(Some(buf));
            }
            let _: bool = self.get_extras().get_video().set(vs);
            self.sync_active_tab();
            return;
        }
        let _: bool = self
            .get_extras()
            .get_tabs()
            .update(|tabs: &mut Vec<DocumentTab>| {
                if let Some(tab) = tabs.iter_mut().find(|t: &&mut DocumentTab| t.id == tab_id) {
                    tab.dirty = true;
                    tab.video_frame = frame_buf;
                    tab.ram_bytes = estimate_tab_ram_bytes(
                        ProjectKind::Video,
                        &tab.snapshot,
                        Some(&vs),
                        tab.video_frame.as_ref(),
                    );
                    tab.video = Some(Arc::new(vs));
                    return true;
                }
                false
            });
    }
    /// Close a non-last project tab cleanly after canceling its isolated job and checking dirty status.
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
        let (len, is_dirty, target_id): (usize, bool, Option<u64>) = self
            .get_extras()
            .get_tabs()
            .with_ref(|tabs: &Vec<DocumentTab>| {
                (
                    tabs.len(),
                    tabs.get(index).is_some_and(|t: &DocumentTab| t.dirty),
                    tabs.get(index).map(|t: &DocumentTab| t.id),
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
        if let Some(tid) = target_id {
            cancel_tab_job(self, tid);
            agent_ui::remove_tab_session(self, tid);
            let _: bool = self
                .get_extras()
                .get_hydrated_tab_snaps()
                .update(|snaps: &mut BTreeMap<u64, Weak<Snapshot>>| snaps.remove(&tid).is_some());
            let _: bool = self
                .get_extras()
                .get_hydrated_tab_video_fps()
                .update(|fps: &mut BTreeMap<u64, VideoFingerprint>| fps.remove(&tid).is_some());
        }
        let mut next_active: usize = self.get_extras().get_active_tab().get_untracked();
        let mut remaining: usize = 0;
        let mut removed_tab: Option<DocumentTab> = None;
        let _: bool = self
            .get_extras()
            .get_tabs()
            .update(|tabs: &mut Vec<DocumentTab>| {
                if index < tabs.len() && tabs.len() > 1 {
                    removed_tab = Some(tabs.remove(index));
                    remaining = tabs.len();
                    if next_active > index {
                        next_active = next_active.saturating_sub(1);
                    } else if next_active >= tabs.len() {
                        next_active = tabs.len().saturating_sub(1);
                    }
                    return true;
                }
                false
            });
        let closed_was_video: bool = if let Some(removed) = removed_tab {
            match removed.kind {
                ProjectKind::Photo => {
                    removed.snapshot.doc.evict_render_cache();
                    false
                }
                ProjectKind::Video => {
                    let next_ep: u64 = self
                        .get_extras()
                        .get_video_frame_epoch()
                        .get_untracked()
                        .wrapping_add(1);
                    let _: bool = self.get_extras().get_video_frame_epoch().set(next_ep);
                    if let Some(vs) = removed.video.as_ref() {
                        let _: usize = vs.evict_shared_cache();
                    }
                    drop(removed);
                    true
                }
            }
        } else {
            false
        };
        if remaining < 2 {
            let _: bool = self.get_extras().get_dual_project().set_if_changed(false);
            let _: bool = self
                .get_extras()
                .get_dual_secondary_tab()
                .set_if_changed(None);
        } else if let Some(sec) = self.get_extras().get_dual_secondary_tab().get_untracked() {
            let adjusted: Option<usize> = if sec == index {
                None
            } else if sec > index {
                Some(sec - 1)
            } else {
                Some(sec)
            };
            let next_sec: Option<usize> = adjusted.filter(|s: &usize| *s != next_active);
            let _: bool = self
                .get_extras()
                .get_dual_secondary_tab()
                .set_if_changed(next_sec);
        }
        let _: bool = self.get_extras().get_active_tab().set(next_active);
        let restored: Option<DocumentTab> = self
            .get_extras()
            .get_tabs()
            .with_ref(|tabs: &Vec<DocumentTab>| tabs.get(next_active).cloned());
        if let Some(tab) = restored {
            let next_is_video: bool = tab.kind == ProjectKind::Video;
            self.activate_tab_record(tab);
            if closed_was_video && !next_is_video {
                let mut idle_vs: VideoSession = video_studio::initial_session();
                self.attach_shared_video_pools(&mut idle_vs);
                let _: bool = self.get_extras().get_video().set(idle_vs);
                let _: bool = self.get_extras().get_video_frame().set(None);
                agent_ui::reset_live_video_session(self);
            }
        }
    }
    /// Activate a stored [`DocumentTab`] record onto live Studio signals in O(1) time.
    ///
    /// # Arguments
    ///
    /// - `DocumentTab` - Saved project tab record to activate.
    fn activate_tab_record(self, tab: DocumentTab) {
        let ws: WorkspaceMode = self.get_extras().get_workspace().get_untracked();
        match tab.kind {
            ProjectKind::Photo => {
                if ws == WorkspaceMode::VideoStudio {
                    let _: bool = self.get_extras().get_workspace().set(WorkspaceMode::Photo);
                }
                self.load_tab_state(
                    tab.snapshot,
                    tab.before,
                    tab.camera,
                    tab.dirty,
                    tab.zoom,
                    tab.pan,
                );
                let _: bool = self.get_stretch().set(tab.stretch);
                let _: bool = self
                    .get_extras()
                    .get_show_rulers()
                    .set_if_changed(tab.show_rulers);
                let _: bool = self
                    .get_extras()
                    .get_guide_mode()
                    .set_if_changed(tab.guide_mode);
                let _: bool = self.get_tool().set_if_changed(tab.active_tool);
            }
            ProjectKind::Video => {
                if ws == WorkspaceMode::Photo {
                    let _: bool = self
                        .get_extras()
                        .get_workspace()
                        .set(WorkspaceMode::VideoStudio);
                }
                if let Some(vs) = tab.video {
                    let _: bool = self.get_extras().get_video().set((*vs).clone());
                }
                let _: bool = self.get_extras().get_video_frame().set(tab.video_frame);
                let _: bool = self.get_extras().get_video_zoom().set_if_changed(tab.zoom);
                let _: bool = self.get_extras().get_video_pan().set_if_changed(tab.pan);
            }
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
