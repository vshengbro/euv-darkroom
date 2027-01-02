use super::*;

/// Build the adaptive multi-pane commercial studio shell around the initial image.
///
/// # Arguments
///
/// - `Desk` - Editor signals owned by this window.
///
/// # Returns
///
/// - `NodeId`: Root node.
pub(crate) fn mount(d: Desk) -> NodeId {
    let size: Signal<Size> = Context::current().get_viewport_size();
    let bar: NodeId = top_context_bar(d, size);
    let doc_tabs: NodeId = multi_doc_tab_bar(d, size);
    let progress_strip: NodeId = job_progress_bar(d);
    let tool_dock: NodeId = left_tool_dock(d, size);
    let viewport_host_style: Style = style! {
        Flex::Direction(FlexDirection::Column)
        Flex::Grow(FlexFactor::One)
        Flex::Basis(Length::Number(0.0))
        Width::Min(Length::Number(0.0))
        Height::Min(Length::Number(0.0))
        Flex::AlignItems(AlignItems::Stretch)
        Layout::Overflow(Overflow::Hidden)
    };
    let canvas_node: NodeId = panel_boundary(
        BOUNDARY_VIEWPORT,
        d.extras.boundary_reset,
        viewport_host_style,
        move || viewport(d),
    );
    let stage_row_style: Style = style! {
        Flex::Direction(FlexDirection::Row)
        Flex::AlignItems(AlignItems::Stretch)
        Flex::Grow(FlexFactor::One)
        Flex::Basis(Length::Number(0.0))
        Width::Min(Length::Number(0.0))
        Height::Min(Length::Number(0.0))
        Space::Gap(Length::Number(6.0))
    };
    let stage_row: NodeId = view! { row{style:stage_row_style {tool_dock} {canvas_node}} };
    let scopes_drawer: NodeId = dynamic(move || {
        if !d.extras.scopes_dock.get() {
            return Vec::new();
        }
        let drawer_style: Style = style! {
            Width::Size(Length::Percent(100.0))
            Flex::Shrink(FlexFactor::Number(0.0))
        };
        vec![panel_boundary(
            BOUNDARY_SCOPES,
            d.extras.boundary_reset,
            drawer_style,
            move || scopes_ui::dockable_scopes_drawer(d),
        )]
    });
    Context::current().bind_style(scopes_drawer, move || {
        let open: bool = d.extras.scopes_dock.get();
        style! {
            Flex::Direction(FlexDirection::Column)
            Flex::AlignItems(AlignItems::Stretch)
            Width::Size(Length::Percent(100.0))
            Flex::Shrink(FlexFactor::Number(0.0))
            Layout::Display(if open { Display::Flex } else { Display::None })
        }
    });
    let actions: NodeId = dynamic(move || {
        if let Some(action) = d.replace_guard.get() {
            return vec![confirm_bar(d, action)];
        }
        if d.extras.workspace.get() == WorkspaceMode::VideoStudio {
            return vec![video_studio::video_timeline_bar(d)];
        }
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        #[cfg(not(target_env = "ohos"))]
        if d.library.get() == cut::PAGE {
            return vec![cut::transport(d)];
        }
        vec![image_tools(d)]
    });
    let image_style: Style = style! {
        Flex::Direction(FlexDirection::Column)
        Flex::AlignItems(AlignItems::Stretch)
        Flex::Grow(FlexFactor::One)
        Flex::Basis(Length::Number(0.0))
        Height::Min(Length::Number(0.0))
        Width::Min(Length::Number(0.0))
        Space::Gap(Length::Number(6.0))
    };
    let primary_pane: NodeId =
        view! { column{style:image_style {stage_row} {scopes_drawer} {actions}} };
    Context::current().bind_style(primary_pane, move || {
        let compact_h: bool = size.get().get_height() < 420.0;
        style! {
            image_style
            Space::Gap(Length::Number(if compact_h { 4.0 } else { 6.0 }))
        }
    });
    let inspector_host_style: Style = style! {
        Flex::Direction(FlexDirection::Column)
        Flex::AlignItems(AlignItems::Stretch)
        Flex::Grow(FlexFactor::One)
        Flex::Basis(Length::Number(0.0))
        Width::Size(Length::Percent(100.0))
        Height::Size(Length::Percent(100.0))
        Width::Min(Length::Number(0.0))
        Height::Min(Length::Number(0.0))
    };
    let secondary_pane: NodeId = panel_boundary(
        BOUNDARY_INSPECTOR,
        d.extras.boundary_reset,
        inspector_host_style,
        move || inspector(d),
    );
    let content: NodeId = resizable_studio_splitter(d, size, primary_pane, secondary_pane);
    let info: NodeId = status_bar_text(d, size);
    let frame: Style = style! {
        Flex::Direction(FlexDirection::Column)
        Width::Size(Length::Percent(100.0))
        Height::Size(Length::Percent(100.0))
        Paint::Background(shell_bg(d.extras.studio_theme.get_untracked(), theme()))
        Flex::AlignItems(AlignItems::Stretch)
        Space::Padding(Edges::all(8.0))
        Space::Gap(Length::Number(6.0))
        Layout::Overflow(Overflow::Hidden)
    };
    let overlay_layer_style: Style = style! {
        Layout::Position(Position::Absolute)
        Space::Inset(Inset::new(Some(0.0), None, None, Some(0.0)))
        Width::Size(Length::Number(0.0))
        Height::Size(Length::Number(0.0))
        Layout::Overflow(Overflow::Visible)
    };
    let overlay_layer: NodeId = view! { column{style:overlay_layer_style} };
    let mut overlays: Vec<NodeId> = studio_modals::mount_studio_overlays(d);
    overlays.push(progress_strip);
    Context::current().append_many(overlay_layer, &overlays);
    let root: NodeId = view! { column{style:frame focusable:true {bar} {doc_tabs} {content} {info} {overlay_layer}} };
    Context::current().bind_style(root, move || {
        let preset: StudioTheme = d.extras.studio_theme.get();
        let tok: ThemeTokens = live_theme();
        let compact_h: bool = size.get().get_height() < 420.0;
        style! {
            frame
            Space::Padding(Edges::all(if compact_h { 4.0 } else { 8.0 }))
            Space::Gap(Length::Number(if compact_h { 4.0 } else { 6.0 }))
            Paint::Background(shell_bg(preset, tok))
        }
    });
    let scene_remap: WeakSceneHandle = Context::current().get_scene().downgrade();
    let scene_focus: WeakSceneHandle = Context::current().get_scene().downgrade();
    let prev_tokens: Cell<ThemeTokens> = Cell::new(theme());
    let prev_back: Cell<u64> = Cell::new(Context::current().system_back());
    let _: bool = d.extras.shell_root.set(Some(root));
    let (remap_scope, _): (Scope, Effect) = Scope::run(|_: Scope| {
        let _: Effect = Effect::new(move || {
            let back_count: u64 = Context::current().system_back();
            if prev_back.replace(back_count) != back_count && studio_modals::any_modal_open(d) {
                studio_modals::close_all_modals(d);
            }
        });
        let _: Effect = Effect::new(move || {
            let _: StudioTheme = d.extras.studio_theme.get();
            let _: StudioLocale = d.extras.locale.get();
            let _: WorkspaceMode = d.extras.workspace.get();
            let _: usize = d.tab.get();
            let _: usize = d.tool.get();
            let _: f32 = d.zoom.get();
            let _: f32 = d.radius.get();
            let _: String = d.status.get();
            let _: CompareMode = d.extras.compare_mode.get();
            let _: Option<[f32; 4]> = d.extras.crop_box.get();
            let _: bool = d.extras.show_rulers.get();
            let _: CanvasGuideMode = d.extras.guide_mode.get();
            let _: bool = d.extras.show_navigator.get();
            let _: bool = d.extras.quick_mask.get();
            let _: VideoSession = d.extras.video.get();
            let _: u64 = d.extras.video_clip.get();
            let _: f32 = d.extras.timeline_zoom.get();
            let _: f64 = d.extras.video_shuttle.get();
            let _: bool = d.extras.mobile_drawer.get();
            let _: bool = d.extras.cmd_open.get();
            let _: bool = d.extras.shortcuts_open.get();
            let _: bool = d.extras.new_doc_open.get();
            let _: bool = d.extras.resize_open.get();
            let _: bool = d.extras.canvas_size_open.get();
            let _: bool = d.extras.export_open.get();
            let _: bool = d.extras.video_export_open.get();
            let _: usize = d.extras.video_panel_tab.get();
            let _: bool = d.extras.prefs_open.get();
            scene_focus.with_write(
                |tree: &mut SceneTree| {
                    let keep_input: bool = tree
                        .get_focus()
                        .focused_node()
                        .and_then(|id: NodeId| tree.get_node(id))
                        .is_some_and(|n: &SceneNode| {
                            n.get_alive() && matches!(n.get_kind(), NodeKind::Input(_))
                        });
                    if !keep_input {
                        let _: Vec<(EventHandler, Event)> = tree.update_focus(Some(root));
                    }
                },
                (),
            );
        });
        Effect::new(move || {
            let next_tok: ThemeTokens = live_theme();
            let old_tok: ThemeTokens = prev_tokens.replace(next_tok);
            if old_tok.key() != next_tok.key() {
                scene_remap.with_write(
                    |tree: &mut SceneTree| {
                        UiThemeState::remap_subtree_in_place(tree, root, old_tok, next_tok);
                    },
                    (),
                );
            }
        })
    });
    Context::current().get_scene().with_write(
        |tree: &mut SceneTree| {
            UiThemeState::mark_owned(tree, &[root]);
            tree.attach_scope(root, remap_scope);
            let _: Vec<(EventHandler, Event)> = tree.update_focus(Some(root));
        },
        (),
    );
    attach_root_hotkeys(root, d);
    root
}

/// Mount the context-aware bilingual top command bar.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `Signal<Size>` - Live viewport size signal.
///
/// # Returns
///
/// - `NodeId`: Top command bar node.
fn top_context_bar(d: Desk, size: Signal<Size>) -> NodeId {
    dynamic(move || {
        let ws: WorkspaceMode = d.extras.workspace.get();
        let loc: StudioLocale = d.extras.locale.get();
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        #[cfg(not(target_env = "ohos"))]
        if ws == WorkspaceMode::Photo && d.library.get() == cut::PAGE {
            return vec![cut::toolbar(d)];
        }
        let w: f32 = size.get().get_width();
        let wide: bool = w >= 780.0;
        let tablet_wide: bool = w >= 760.0;
        let desktop_wide: bool = w >= 1040.0;
        let mut items: Vec<NodeId> = Vec::new();
        if wide {
            items.push(title(BRAND));
            items.push(spacer());
        }
        if tablet_wide {
            if ws != WorkspaceMode::Photo {
                items.push(button(i18n::tr(loc, i18n::L_PHOTO), false, move || {
                    dismiss_toast(d);
                    d.extras.video_playing.set(false);
                    d.extras.workspace.set(WorkspaceMode::Photo);
                }));
            }
            items.push(button(
                if desktop_wide {
                    i18n::tr(loc, i18n::L_VIDEO)
                } else {
                    i18n::tr(loc, i18n::L_VIDEO_SHORT)
                },
                ws == WorkspaceMode::VideoStudio,
                move || {
                    dismiss_toast(d);
                    d.extras.workspace.set(WorkspaceMode::VideoStudio);
                    video_studio::refresh_video_frame(d);
                },
            ));
            items.push(button(
                if desktop_wide {
                    i18n::tr(loc, i18n::L_SCOPES)
                } else {
                    i18n::tr(loc, i18n::L_SCOPES_SHORT)
                },
                ws == WorkspaceMode::Scopes,
                move || {
                    dismiss_toast(d);
                    d.enter_scopes_workspace();
                    scopes_ui::refresh_scopes(d);
                },
            ));
            items.push(button(
                if desktop_wide {
                    i18n::tr(loc, i18n::L_AGENT)
                } else {
                    i18n::tr(loc, i18n::L_AGENT_SHORT)
                },
                ws == WorkspaceMode::Agent,
                move || {
                    dismiss_toast(d);
                    d.extras.workspace.set(WorkspaceMode::Agent);
                },
            ));
            if desktop_wide {
                let dock_on: bool = d.extras.scopes_dock.get();
                items.push(button(
                    i18n::tr(loc, i18n::L_SCOPES_DOCK),
                    dock_on,
                    move || studio_modals::toggle_scopes_dock(d),
                ));
                items.push(button(i18n::tr(loc, i18n::L_CMD_BTN), false, move || {
                    studio_modals::open_modal(d, d.extras.cmd_open);
                }));
            }
            let light: bool = d.extras.light_theme.get();
            items.push(button(
                if light {
                    i18n::tr(loc, i18n::L_THEME_DARK)
                } else {
                    i18n::tr(loc, i18n::L_THEME_LIGHT)
                },
                false,
                move || {
                    apply_studio_theme(
                        d,
                        if light {
                            StudioTheme::Dark
                        } else {
                            StudioTheme::Light
                        },
                    );
                },
            ));
            if desktop_wide {
                items.push(button(i18n::tr(loc, i18n::L_LANG_BTN), false, move || {
                    studio_modals::toggle_studio_locale(d);
                }));
            }
            items.push(spacer());
        } else {
            items.push(button(
                if ws == WorkspaceMode::VideoStudio {
                    i18n::tr(loc, i18n::L_PHOTO)
                } else {
                    i18n::tr(loc, i18n::L_VIDEO_SHORT)
                },
                ws == WorkspaceMode::VideoStudio,
                move || {
                    if d.extras.workspace.get_untracked() == WorkspaceMode::VideoStudio {
                        d.extras.video_playing.set(false);
                        d.extras.workspace.set(WorkspaceMode::Photo);
                    } else {
                        d.extras.workspace.set(WorkspaceMode::VideoStudio);
                        video_studio::refresh_video_frame(d);
                    }
                },
            ));
        }
        if !wide {
            let drawer_open: bool = d.extras.mobile_drawer.get();
            items.push(button(
                i18n::tr(
                    loc,
                    if drawer_open {
                        i18n::L_DRAWER_HIDE
                    } else {
                        i18n::L_DRAWER_SHOW
                    },
                ),
                false,
                move || {
                    let _: bool = d.extras.mobile_drawer.set(!drawer_open);
                },
            ));
        }
        items.push(button(i18n::tr(loc, i18n::L_OPEN), false, move || {
            open_dialog(d, 0);
        }));
        if wide {
            items.push(button(i18n::tr(loc, i18n::L_ADD_LAYER), false, move || {
                open_dialog(d, 1);
            }));
            items.push(button(i18n::tr(loc, i18n::L_SAVE), false, move || {
                save_as(d, PROJECT);
            }));
            items.push(spacer());
        }
        items.push(button(i18n::tr(loc, i18n::L_UNDO), false, move || {
            d.history(false);
        }));
        items.push(button(i18n::tr(loc, i18n::L_REDO), false, move || {
            d.history(true);
        }));
        if !wide {
            items.push(spacer());
        }
        items.push(button(i18n::tr(loc, i18n::L_EXPORT), true, move || {
            output(d);
        }));
        vec![row(items)]
    })
}

/// Localize a stored multi-project tab title for display in the active interface language.
///
/// # Arguments
///
/// - `&str` - Raw tab title stored on `DocumentTab`.
/// - `StudioLocale` - Active UI locale.
///
/// # Returns
///
/// - `String`: Localized display title.
pub(crate) fn localize_tab_title(title_text: &str, loc: StudioLocale) -> String {
    if loc == StudioLocale::En {
        if let Some(rest) = title_text.strip_prefix(i18n::L_TAB_PREFIX.0) {
            return format!("{}{rest}", i18n::L_TAB_PREFIX.1);
        }
        if let Some(rest) = title_text.strip_prefix(i18n::L_VIDEO_TAB_PREFIX.0) {
            return format!("{}{rest}", i18n::L_VIDEO_TAB_PREFIX.1);
        }
        if let Some(rest) = title_text.strip_prefix(i18n::L_FORK_PREFIX.0) {
            return format!("{}{rest}", i18n::L_FORK_PREFIX.1);
        }
    }
    title_text.to_owned()
}

/// Format the compact single-process multi-project RAM and project count readout.
///
/// # Arguments
///
/// - `usize` - Number of open project tabs.
/// - `u64` - Summed estimated workspace memory in bytes.
/// - `StudioLocale` - Active UI locale.
///
/// # Returns
///
/// - `String`: Formatted telemetry badge text.
fn format_workspace_ram(count: usize, ram_bytes: u64, loc: StudioLocale) -> String {
    let mb: f64 = ram_bytes as f64 / (1024.0 * 1024.0);
    match loc {
        StudioLocale::Zh => format!("{count} 项目 · {mb:.1} MB"),
        StudioLocale::En => {
            let unit: &str = if count == 1 { "Project" } else { "Projects" };
            format!("{count} {unit} · {mb:.1} MB")
        }
    }
}

/// Build a wrapping flex strip that keeps many open tabs and controls unclipped on narrow viewports.
///
/// # Arguments
///
/// - `Vec<NodeId>` - Child buttons and labels.
///
/// # Returns
///
/// - `NodeId`: Wrapping row container.
fn tab_wrap_row(children: Vec<NodeId>) -> NodeId {
    let strip_style: Style = style! {
        Flex::Direction(FlexDirection::Row)
        Flex::Wrap(FlexWrap::Wrap)
        Flex::AlignItems(AlignItems::Center)
        Width::Size(Length::Percent(100.0))
        Space::Gap(Length::Number(6.0))
    };
    let strip: NodeId = view! { row{style:strip_style} };
    Context::current().append_many(strip, &children);
    strip
}

/// Render the mixed Photo + Video multi-project tab strip with Dual-Project controls and RAM badge.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `Signal<Size>` - Viewport size signal.
///
/// # Returns
///
/// - `NodeId`: Multi-project tab strip host.
fn multi_doc_tab_bar(d: Desk, size: Signal<Size>) -> NodeId {
    let host: NodeId = dynamic(move || {
        let w: f32 = size.get().get_width();
        let ws: WorkspaceMode = d.extras.workspace.get();
        let loc: StudioLocale = d.extras.locale.get();
        let dual_on: bool = d.extras.dual_project.get();
        let _: Option<usize> = d.extras.dual_secondary_tab.get();
        let active_jobs: BTreeMap<u64, ProjectJobState> = d.extras.project_jobs.get();
        let tab_list: Vec<TabStripItem> = d.extras.tabs.with_ref(|tabs: &Vec<DocumentTab>| {
            tabs.iter()
                .enumerate()
                .map(|(i, tab): (usize, &DocumentTab)| {
                    (
                        i,
                        tab.id,
                        tab.kind,
                        tab.title.clone(),
                        tab.dirty,
                        tab.ram_bytes,
                    )
                })
                .collect()
        });
        let show_ws: bool = matches!(
            ws,
            WorkspaceMode::Photo | WorkspaceMode::VideoStudio | WorkspaceMode::Agent
        );
        if !show_ws || (w < 1040.0 && tab_list.len() <= 1) {
            return Vec::new();
        }
        let active: usize = d.extras.active_tab.get();
        let count: usize = tab_list.len();
        let multiple: bool = count > 1;
        let total_ram: u64 = d.total_workspace_ram_bytes();
        let mut items: Vec<NodeId> = Vec::with_capacity(count * 2 + 6);
        for (idx, tid, kind, title_text, is_dirty, _) in &tab_list {
            let localized: String = localize_tab_title(title_text, loc);
            let is_busy: bool = active_jobs.contains_key(tid);
            let mut caption: String = match kind {
                ProjectKind::Photo => localized,
                ProjectKind::Video => format!("[V] {localized}"),
            };
            if *is_dirty {
                caption.push_str(" ●");
            }
            if is_busy {
                caption.push_str(" …");
            }
            let target_idx: usize = *idx;
            items.push(button(&caption, target_idx == active, move || {
                d.switch_doc_tab(target_idx);
            }));
            if multiple {
                items.push(button(TAB_CLOSE_BTN, false, move || {
                    d.close_doc_tab(target_idx, false);
                }));
            }
        }
        items.push(button(i18n::tr(loc, i18n::L_NEW_TAB), false, move || {
            d.add_doc_tab();
        }));
        items.push(button(
            i18n::tr(loc, i18n::L_NEW_VIDEO_TAB),
            false,
            move || {
                d.add_video_tab();
            },
        ));
        items.push(button(i18n::tr(loc, i18n::L_FORK_TAB), false, move || {
            d.fork_active_tab();
        }));
        items.push(button(
            i18n::tr(loc, i18n::L_DUAL_PROJECT),
            dual_on && multiple,
            move || {
                d.toggle_dual_project();
            },
        ));
        let ram_text: String = format_workspace_ram(count, total_ram, loc);
        let ram_style: Style = label_style(11.5, readout_fg(live_theme()));
        let ram_pill: NodeId = Context::current().text(ram_text, ram_style);
        Context::current().get_scene().with_write(
            |tree: &mut SceneTree| UiThemeState::mark_owned(tree, &[ram_pill]),
            (),
        );
        items.push(ram_pill);
        let mut rows: Vec<NodeId> = vec![tab_wrap_row(items)];
        if dual_on
            && multiple
            && let Some(sec_idx) = d.secondary_tab_index()
        {
            let name_a: String = tab_list
                .get(active)
                .map_or_else(String::new, |entry: &TabStripItem| {
                    localize_tab_title(&entry.3, loc)
                });
            let name_b: String = tab_list
                .get(sec_idx)
                .map_or_else(String::new, |entry: &TabStripItem| {
                    localize_tab_title(&entry.3, loc)
                });
            let dual_lbl_text: String = match loc {
                StudioLocale::Zh => format!("双项目 A: {name_a}  |  B: {name_b}"),
                StudioLocale::En => format!("Dual A: {name_a}  |  B: {name_b}"),
            };
            let dual_lbl: NodeId = title(&dual_lbl_text);
            rows.push(tab_wrap_row(vec![
                dual_lbl,
                button(i18n::tr(loc, i18n::L_DUAL_NEXT_B), false, move || {
                    d.cycle_dual_secondary();
                }),
                button(i18n::tr(loc, i18n::L_DUAL_FOCUS_B), false, move || {
                    d.focus_dual_secondary();
                }),
                button(i18n::tr(loc, i18n::L_SYNC_GRADE), true, move || {
                    d.sync_grade_to_secondary();
                }),
                button(i18n::tr(loc, i18n::L_COPY_LAYER_B), false, move || {
                    d.copy_layer_to_secondary();
                }),
            ]));
        }
        rows
    });
    Context::current().bind_style(host, move || {
        let w: f32 = size.get().get_width();
        let ws: WorkspaceMode = d.extras.workspace.get();
        let count: usize = d.extras.tabs.with_ref(Vec::len);
        let show_ws: bool = matches!(
            ws,
            WorkspaceMode::Photo | WorkspaceMode::VideoStudio | WorkspaceMode::Agent
        );
        let visible: bool = show_ws && (w >= 1040.0 || count > 1);
        style! {
            Flex::Direction(FlexDirection::Column)
            Flex::AlignItems(AlignItems::Stretch)
            Width::Size(Length::Percent(100.0))
            Space::Gap(Length::Number(4.0))
            Flex::Shrink(FlexFactor::Number(0.0))
            Layout::Display(if visible { Display::Flex } else { Display::None })
        }
    });
    host
}

/// Mount the live `EuvProgress` + Cancel strip shown only during active background work.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
///
/// # Returns
///
/// - `NodeId`: Conditional progress indicator host.
fn job_progress_bar(d: Desk) -> NodeId {
    let host_style: Style = style! {
        Layout::Position(Position::Fixed)
        Space::Inset(Inset::new(None, None, Some(34.0), Some(60.0)))
        Layout::ZIndex(ZIndex::Layer(40))
        Layout::Display(Display::None)
    };
    let host: NodeId = view! { column{style:host_style} };
    Context::current().bind_style(host, move || {
        let active_global: bool = d.extras.job_progress.get().is_some();
        let active_tab_jobs: bool = !d.extras.project_jobs.get().is_empty();
        let active: bool = active_global || active_tab_jobs;
        let in_video: bool = d.extras.workspace.get() == WorkspaceMode::VideoStudio;
        style! {
            host_style
            Space::Inset(if in_video {
                Inset::new(None, None, Some(152.0), Some(16.0))
                } else {
                    Inset::new(None, None, Some(34.0), Some(60.0))
            })
            Layout::Display(if active { Display::Flex } else { Display::None })
        }
    });
    Context::current().bind_children(host, move || {
        let global_job: Option<(String, f32)> = d.extras.job_progress.get();
        let tab_jobs: BTreeMap<u64, ProjectJobState> = d.extras.project_jobs.get();
        if global_job.is_none() && tab_jobs.is_empty() {
            return Vec::new();
        }
        let loc: StudioLocale = d.extras.locale.get();
        let tok: ThemeTokens = live_theme();
        let preset: StudioTheme = d.extras.studio_theme.get();
        let bar_style: Style = style! {
            Width::Size(Length::Number(140.0))
            Height::Size(Length::Number(8.0))
        };
        let pill_style: Style = style! {
            Flex::Direction(FlexDirection::Row)
            Flex::AlignItems(AlignItems::Center)
            Space::Gap(Length::Number(8.0))
            Space::Padding(Edges::symmetric(6.0, 10.0))
            Paint::Background(panel_bg(preset, tok))
            Paint::Border(Border::new(1.0, tok.get_palette().get_border()))
            Paint::Radius(Length::Number(8.0))
            Interact::PointerEvents(PointerEvents::Auto)
        };
        let mut pills: Vec<NodeId> = Vec::new();
        if let Some((caption, frac)) = global_job {
            let prog: NodeId = EuvProgress::new(frac, tok).style(bar_style).mount();
            let lbl: NodeId = label(&caption);
            let cancel_btn: NodeId = button(i18n::tr(loc, i18n::L_CANCEL_JOB), false, move || {
                cancel_active_job(d);
            });
            let pill: NodeId = view! { row{style:pill_style {lbl} {prog} {cancel_btn}} };
            Context::current().get_scene().with_write(
                |tree: &mut SceneTree| UiThemeState::mark_owned(tree, &[pill]),
                (),
            );
            pills.push(pill);
        }
        for job in tab_jobs.values() {
            let tid: u64 = job.tab_id;
            let prog: NodeId = EuvProgress::new(job.progress, tok).style(bar_style).mount();
            let caption: String = format!("#{tid} · {}", job.label);
            let lbl: NodeId = label(&caption);
            let cancel_btn: NodeId = button(i18n::tr(loc, i18n::L_CANCEL_JOB), false, move || {
                cancel_tab_job(d, tid);
            });
            let pill: NodeId = view! { row{style:pill_style {lbl} {prog} {cancel_btn}} };
            Context::current().get_scene().with_write(
                |tree: &mut SceneTree| UiThemeState::mark_owned(tree, &[pill]),
                (),
            );
            pills.push(pill);
        }
        pills
    });
    host
}

/// Mount the compact vertical Left Tool Dock on desktop Photo workspaces.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `Signal<Size>` - Live viewport size signal.
///
/// # Returns
///
/// - `NodeId`: Left tool dock container.
fn left_tool_dock(d: Desk, size: Signal<Size>) -> NodeId {
    let col_style: Style = style! {
        Flex::Direction(FlexDirection::Column)
        Flex::AlignItems(AlignItems::Stretch)
        Width::Size(Length::Number(42.0))
        Flex::Shrink(FlexFactor::Number(0.0))
        Space::Gap(Length::Number(4.0))
        Space::Padding(Edges::all(3.0))
        Paint::Background(panel_bg(d.extras.studio_theme.get_untracked(), theme()))
        Paint::Radius(Length::Number(6.0))
    };
    let inner_style: Style = style! {
        Flex::Direction(FlexDirection::Column)
        Flex::AlignItems(AlignItems::Stretch)
        Width::Size(Length::Percent(100.0))
        Space::Gap(Length::Number(4.0))
    };
    let rail: NodeId = panel_boundary(
        BOUNDARY_DOCK,
        d.extras.boundary_reset,
        col_style,
        move || {
            let btn_host: NodeId = view! { column{style:inner_style} };
            Context::current().bind_children(btn_host, move || {
                let w: f32 = size.get().get_width();
                let ws: WorkspaceMode = d.extras.workspace.get();
                if w < 1040.0 || ws != WorkspaceMode::Photo || !d.extras.tool_dock.get() {
                    return Vec::new();
                }
                let loc: StudioLocale = d.extras.locale.get();
                let active_tool: usize = d.tool.get();
                let active_panel: ToolPanel = d.tool_panel.get();
                let entries: [DockToolEntry; 9] = [
                    (
                        i18n::L_DOCK_SELECT,
                        i18n::L_DOCK_A11Y_SELECT,
                        active_panel == ToolPanel::Shelf && active_tool == 6,
                        6,
                        ToolPanel::Shelf,
                    ),
                    (
                        i18n::L_DOCK_BRUSH,
                        i18n::L_DOCK_A11Y_BRUSH,
                        active_panel == ToolPanel::Shelf && active_tool == 1,
                        1,
                        ToolPanel::Shelf,
                    ),
                    (
                        i18n::L_DOCK_HEAL,
                        i18n::L_DOCK_A11Y_HEAL,
                        active_panel == ToolPanel::Shelf && active_tool == 17,
                        17,
                        ToolPanel::Shelf,
                    ),
                    (
                        i18n::L_DOCK_CLONE,
                        i18n::L_DOCK_A11Y_CLONE,
                        active_panel == ToolPanel::Stamp,
                        0,
                        ToolPanel::Stamp,
                    ),
                    (
                        i18n::L_DOCK_GRAD,
                        i18n::L_DOCK_A11Y_GRAD,
                        active_panel == ToolPanel::Gradient,
                        0,
                        ToolPanel::Gradient,
                    ),
                    (
                        i18n::L_DOCK_CROP,
                        i18n::L_DOCK_A11Y_CROP,
                        active_panel == ToolPanel::Shelf && active_tool == 8,
                        8,
                        ToolPanel::Shelf,
                    ),
                    (
                        i18n::L_DOCK_MOVE,
                        i18n::L_DOCK_A11Y_MOVE,
                        active_panel == ToolPanel::Shelf && active_tool == 9,
                        9,
                        ToolPanel::Shelf,
                    ),
                    (
                        i18n::L_DOCK_DROPPER,
                        i18n::L_DOCK_A11Y_DROPPER,
                        active_panel == ToolPanel::Shelf && active_tool == 11,
                        11,
                        ToolPanel::Shelf,
                    ),
                    (
                        i18n::L_DOCK_HAND,
                        i18n::L_DOCK_A11Y_HAND,
                        active_panel == ToolPanel::Shelf && active_tool == 0,
                        0,
                        ToolPanel::Shelf,
                    ),
                ];
                let mut buttons: Vec<NodeId> = Vec::with_capacity(entries.len());
                for (lbl_pair, a11y_pair, is_active, tool_idx, target_panel) in entries {
                    buttons.push(dock_button(
                        i18n::tr(loc, lbl_pair),
                        is_active,
                        i18n::tr(loc, a11y_pair),
                        move || {
                            d.trail.set(Vec::new());
                            if target_panel != ToolPanel::Stamp {
                                let _: bool = d.stamp_origin.set_if_changed(None);
                            }
                            let _: bool = d.tool_panel.set(target_panel);
                            if target_panel == ToolPanel::Shelf {
                                let _: bool = d.tool.set(tool_idx);
                                if tool_idx == 8 {
                                    start_crop_box(d);
                                } else {
                                    let _: bool = d.extras.crop_box.set_if_changed(None);
                                }
                            } else {
                                let _: bool = d.extras.crop_box.set_if_changed(None);
                            }
                        },
                    ));
                }
                buttons
            });
            btn_host
        },
    );
    Context::current().bind_style(rail, move || {
        let w: f32 = size.get().get_width();
        let ws: WorkspaceMode = d.extras.workspace.get();
        let visible: bool = w >= 1040.0 && ws == WorkspaceMode::Photo && d.extras.tool_dock.get();
        let preset: StudioTheme = d.extras.studio_theme.get();
        let tok: ThemeTokens = live_theme();
        style! {
            col_style
            Layout::Display(if visible { Display::Flex } else { Display::None })
            Paint::Background(panel_bg(preset, tok))
        }
    });
    Context::current().get_scene().with_write(
        |tree: &mut SceneTree| UiThemeState::mark_owned(tree, &[rail]),
        (),
    );
    rail
}

/// Mount a responsive `EuvSplitter` separating the main workspace and inspector with interactive drag resize.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `Signal<Size>` - Live viewport size signal.
/// - `NodeId` - Primary workspace pane.
/// - `NodeId` - Secondary inspector pane.
///
/// # Returns
///
/// - `NodeId`: Mounted splitter root node.
fn resizable_studio_splitter(
    d: Desk,
    size: Signal<Size>,
    primary: NodeId,
    secondary: NodeId,
) -> NodeId {
    let parts: EuvPartStyles = EuvPartStyles::new()
        .with(
            EuvUiPart::Leading,
            style! {
                Space::Padding(Edges::all(0.0))
                Height::Size(Length::Percent(100.0))
                Height::Min(Length::Number(0.0))
                Width::Min(Length::Number(0.0))
            },
        )
        .with(
            EuvUiPart::Trailing,
            style! {
                Space::Padding(Edges::all(0.0))
                Height::Size(Length::Percent(100.0))
                Height::Min(Length::Number(0.0))
                Width::Min(Length::Number(0.0))
            },
        )
        .with(
            EuvUiPart::Handle,
            style! {
                Width::Size(Length::Number(6.0))
                Interact::Cursor(CursorIcon::ColResize)
            },
        );
    let root_style: Style = style! {
        Flex::Grow(FlexFactor::One)
        Flex::Basis(Length::Number(0.0))
        Height::Min(Length::Number(0.0))
        Width::Min(Length::Number(0.0))
        Flex::AlignItems(AlignItems::Stretch)
        Space::Gap(Length::Number(6.0))
    };
    let splitter: NodeId = EuvSplitter::new(
        d.extras.split_ratio.get_untracked(),
        primary,
        secondary,
        theme(),
    )
    .style(root_style)
    .parts(parts)
    .mount();
    let children: Vec<NodeId> = Context::current()
        .get_scene()
        .with_read(|tree: &SceneTree| tree.children_vec(splitter), Vec::new());
    if children.len() == 3 {
        let leading_node: NodeId = children[0];
        let handle_node: NodeId = children[1];
        let trailing_node: NodeId = children[2];
        let dragging: Rc<Cell<bool>> = Rc::new(Cell::new(false));
        let drag_down: Rc<Cell<bool>> = dragging.clone();
        Context::current().on_pointer_down(handle_node, move |_: &Event| {
            drag_down.set(true);
        });
        let drag_up: Rc<Cell<bool>> = dragging.clone();
        Context::current().on_pointer_up(handle_node, move |_: &Event| {
            drag_up.set(false);
        });
        let drag_cancel: Rc<Cell<bool>> = dragging.clone();
        Context::current().on_pointer_cancel(handle_node, move |_: &Event| {
            drag_cancel.set(false);
        });
        let scene_drag: WeakSceneHandle = Context::current().get_scene().downgrade();
        Context::current().on_pointer_move(handle_node, move |event: &Event| {
            if dragging.get()
                && let EventKind::PointerMove(p) = event.get_kind()
            {
                let bounds: Rect = scene_drag.with_read(
                    |tree: &SceneTree| {
                        tree.get_node(splitter)
                            .map(|n: &SceneNode| n.get_layout_box().get_bounds())
                            .unwrap_or_default()
                    },
                    Rect::default(),
                );
                if bounds.get_width() > 200.0 {
                    let pct: f32 = ((p.get_x() - bounds.get_x()) / bounds.get_width() * 100.0)
                        .clamp(55.0, 82.0);
                    let _: bool = d.extras.split_ratio.set_if_changed(pct);
                }
            }
        });
        let scene_layout: WeakSceneHandle = Context::current().get_scene().downgrade();
        let (scope, _): (Scope, Effect) = Scope::run(|_: Scope| {
            Effect::new(move || {
                let vp: Size = size.get();
                let ratio: f32 = d.extras.split_ratio.get().clamp(55.0, 82.0);
                let narrow: bool = vp.get_width() < 780.0;
                let drawer_open: bool = d.extras.mobile_drawer.get();
                let data_page: bool = d.library.get() == DATA_PAGE;
                let tok: ThemeTokens = live_theme();
                scene_layout.with_write(
                    |tree: &mut SceneTree| {
                        if let Some(root_n) = tree.get_node_mut(splitter) {
                            let _: &mut LayoutStyle = root_n
                                .get_mut_style()
                                .get_mut_layout()
                                .set_flex_direction(if narrow {
                                    FlexDirection::Column
                                } else {
                                    FlexDirection::Row
                                });
                            tree.mark_dirty(splitter, DIRTY_LAYOUT | DIRTY_SUBTREE_LAYOUT);
                        }
                        if let Some(lead_n) = tree.get_node_mut(leading_node) {
                            let layout: &mut LayoutStyle = lead_n.get_mut_style().get_mut_layout();
                            if narrow {
                                let _: &mut LayoutStyle = layout
                                    .set_width(Length::Percent(100.0))
                                    .set_height(Length::Auto)
                                    .set_flex_grow(1.0)
                                    .set_flex_basis(Length::Number(0.0));
                            } else {
                                let _: &mut LayoutStyle = layout
                                    .set_width(Length::Percent(ratio))
                                    .set_height(Length::Percent(100.0))
                                    .set_flex_grow(0.0)
                                    .set_flex_basis(Length::Auto);
                            }
                            tree.mark_dirty(leading_node, DIRTY_LAYOUT | DIRTY_SUBTREE_LAYOUT);
                        }
                        if let Some(handle_n) = tree.get_node_mut(handle_node) {
                            let _: &mut LayoutStyle = handle_n
                                .get_mut_style()
                                .get_mut_layout()
                                .set_display(if narrow { Display::None } else { Display::Flex });
                            let _: &mut PaintStyle = handle_n
                                .get_mut_style()
                                .get_mut_paint()
                                .set_background(Some(tok.get_palette().get_border()));
                            tree.mark_dirty(handle_node, DIRTY_LAYOUT | DIRTY_PAINT);
                        }
                        if let Some(trail_n) = tree.get_node_mut(trailing_node) {
                            let layout: &mut LayoutStyle = trail_n.get_mut_style().get_mut_layout();
                            if narrow {
                                let minimum: f32 = if data_page { 188.0 } else { 130.0 };
                                let _: &mut LayoutStyle = layout
                                    .set_display(if drawer_open {
                                        Display::Flex
                                    } else {
                                        Display::None
                                    })
                                    .set_width(Length::Percent(100.0))
                                    .set_height(Length::Number(
                                        (vp.get_height() * 0.44).max(minimum),
                                    ))
                                    .set_flex_grow(0.0)
                                    .set_flex_shrink(0.0);
                            } else {
                                let _: &mut LayoutStyle = layout
                                    .set_display(Display::Flex)
                                    .set_width(Length::Auto)
                                    .set_height(Length::Percent(100.0))
                                    .set_flex_grow(1.0)
                                    .set_flex_shrink(1.0);
                            }
                            tree.mark_dirty(trailing_node, DIRTY_LAYOUT | DIRTY_SUBTREE_LAYOUT);
                        }
                    },
                    (),
                );
            })
        });
        Context::current().get_scene().with_write(
            |tree: &mut SceneTree| tree.attach_scope(splitter, scope),
            (),
        );
    }
    splitter
}

/// Translate common Chinese status messages to English when the UI locale is English.
///
/// # Arguments
///
/// - `StudioLocale` - Active studio UI language.
/// - `&str` - Raw status bar message.
///
/// # Returns
///
/// - `&str`: Localized status bar text.
fn localize_status_text(loc: StudioLocale, raw: &str) -> &str {
    if loc == StudioLocale::Zh {
        return raw;
    }
    for (zh, en) in i18n::L_STATUS_EN_MAP {
        if raw == zh {
            return en;
        }
    }
    raw
}

/// Mount the reactive status bar text with WCAG-safe live theme foreground.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `Signal<Size>` - Live viewport size signal.
///
/// # Returns
///
/// - `NodeId`: Status bar text node.
fn status_bar_text(d: Desk, size: Signal<Size>) -> NodeId {
    let info: NodeId =
        Context::current().reactive_text(label_style(12.0, status_fg(theme())), move || {
            let raw_msg: String = d.status.get();
            let loc: StudioLocale = d.extras.locale.get();
            let msg: &str = if d.extras.workspace.get() == WorkspaceMode::Scopes
                && (raw_msg == i18n::L_DUAL_ON.0 || raw_msg == i18n::L_DUAL_ON.1)
            {
                localize_status_text(loc, READY)
            } else {
                localize_status_text(loc, &raw_msg)
            };
            if d.extras.workspace.get() == WorkspaceMode::VideoStudio {
                let vs: VideoSession = d.extras.video.get();
                let proj: &TimelineProject = vs.get_project();
                return format!(
                    "{} × {}  @{:.0}fps  ·  {}V / {}A    |    {}",
                    proj.get_width(),
                    proj.get_height(),
                    proj.get_fps(),
                    proj.get_video_tracks().len(),
                    proj.get_audio_tracks().len(),
                    msg
                );
            }
            #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
            #[cfg(not(target_env = "ohos"))]
            if d.library.get() == cut::PAGE {
                return msg.to_owned();
            }
            if size.get().get_width() < 780.0 {
                return msg.to_owned();
            }
            let Some(snap) = d.shot.try_get() else {
                return msg.to_owned();
            };
            if loc == StudioLocale::En {
                let (dw, dh): (u32, u32) = snap.doc.active_image().dimensions();
                return format!(
                    "{dw} × {dh}  /  {}L  /  RGB 32f  •  {}    |    {}",
                    snap.doc.layers().len(),
                    snap.doc.layers()[snap.doc.active()].get_name_ref(),
                    msg
                );
            }
            format!(
                "{}    •    {}    /    {}     |     {}",
                snap.description,
                snap.doc.layers()[snap.doc.active()].get_name_ref(),
                if d.tool_panel.get() == ToolPanel::Gradient {
                    RAMP_PANEL
                } else if d.tool_panel.get() == ToolPanel::ColorRange {
                    RANGE_PANEL
                } else if d.tool_panel.get() == ToolPanel::Stamp {
                    STAMP_PANEL
                } else {
                    BRUSHES
                        .split_whitespace()
                        .nth(d.tool.get())
                        .unwrap_or_default()
                },
                msg
            )
        });
    Context::current().bind_style(info, move || label_style(12.0, status_fg(live_theme())));
    Context::current().get_scene().with_write(
        |tree: &mut SceneTree| UiThemeState::mark_owned(tree, &[info]),
        (),
    );
    info
}

/// Restore focus to the studio shell root whenever no text input is actively focused.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
pub(crate) fn focus_shell_root(d: Desk) {
    let Some(root) = d.extras.shell_root.get_untracked() else {
        return;
    };
    Context::current().get_scene().with_write(
        |tree: &mut SceneTree| {
            let keep_input: bool = tree
                .get_focus()
                .focused_node()
                .and_then(|id: NodeId| tree.get_node(id))
                .is_some_and(|n: &SceneNode| {
                    n.get_alive() && matches!(n.get_kind(), NodeKind::Input(_))
                });
            if !keep_input {
                let _: Vec<(EventHandler, Event)> = tree.update_focus(Some(root));
            }
        },
        (),
    );
}

/// Dispatch global studio hotkeys through one canonical handler shared by root and focused canvas.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `&Event` - Incoming keyboard event.
///
/// # Returns
///
/// - `bool`: True when the shortcut was consumed.
pub(crate) fn dispatch_studio_hotkey(d: Desk, event: &Event) -> bool {
    let EventKind::KeyDown(code, mods) = event.get_kind() else {
        return false;
    };
    if *code == KeyCode::Escape {
        if studio_modals::any_modal_open(d) {
            studio_modals::close_all_modals(d);
            return true;
        }
        if d.extras.crop_box.get_untracked().is_some() {
            cancel_crop_box(d);
            return true;
        }
        if d.extras.space_pan.get_untracked() {
            let _: bool = d.extras.space_pan.set(false);
            d.message(SPACE_PAN_OFF_MSG);
            return true;
        }
        if d.extras.pin_mode.get_untracked() {
            let _: bool = d.extras.pin_mode.set(false);
            d.message(DONE);
            return true;
        }
        d.trail.set(Vec::new());
        return true;
    }
    let has_mod: bool = mods.get_ctrl() || mods.get_meta();
    if has_mod && let KeyCode::Character(ch) = code {
        match ch.to_ascii_lowercase() {
            'k' => {
                if d.extras.cmd_open.get_untracked() {
                    let _: bool = d.extras.cmd_open.set(false);
                } else {
                    studio_modals::open_modal(d, d.extras.cmd_open);
                }
                return true;
            }
            'n' => {
                studio_modals::open_modal(d, d.extras.new_doc_open);
                return true;
            }
            _ => {}
        }
    }
    if studio_modals::any_modal_open(d) {
        return true;
    }
    let in_video: bool = d.extras.workspace.get_untracked() == WorkspaceMode::VideoStudio;
    if *code == KeyCode::Enter && !in_video && d.extras.crop_box.get_untracked().is_some() {
        apply_crop_box(d);
        return true;
    }
    if *code == KeyCode::Space {
        if in_video {
            video_studio::toggle_play(d);
        } else {
            let next: bool = !d.extras.space_pan.get_untracked();
            let _: bool = d.extras.space_pan.set(next);
            d.message(if next {
                SPACE_PAN_ON_MSG
            } else {
                SPACE_PAN_OFF_MSG
            });
        }
        return true;
    }
    if in_video && *code == KeyCode::ArrowLeft {
        video_studio::step_playhead(d, -1.0);
        return true;
    }
    if in_video && *code == KeyCode::ArrowRight {
        video_studio::step_playhead(d, 1.0);
        return true;
    }
    if let KeyCode::Character(ch) = code {
        let lower: char = ch.to_ascii_lowercase();
        if has_mod {
            match lower {
                'z' => {
                    if in_video {
                        video_studio::video_undo_redo(d, !mods.get_shift());
                    } else {
                        d.history(mods.get_shift());
                    }
                    return true;
                }
                'y' => {
                    if in_video {
                        video_studio::video_undo_redo(d, false);
                    } else {
                        d.history(true);
                    }
                    return true;
                }
                's' => {
                    if in_video {
                        video_studio::save_dvid_project(d);
                    } else {
                        save_as(d, PROJECT);
                    }
                    return true;
                }
                'o' => {
                    open_dialog(d, 0);
                    return true;
                }
                'e' => {
                    output(d);
                    return true;
                }
                '0' => {
                    if in_video {
                        d.extras.video_zoom.set(1.0);
                        d.extras.video_pan.set((0.0, 0.0));
                    } else {
                        d.fit();
                    }
                    return true;
                }
                '1' => {
                    if !in_video {
                        actual_pixels(d);
                        return true;
                    }
                }
                'r' => {
                    if !in_video {
                        toggle_rulers(d);
                        return true;
                    }
                }
                '=' | '+' => {
                    if in_video {
                        let next: f32 =
                            (d.extras.video_zoom.get_untracked() * 1.25).clamp(0.25, 8.0);
                        d.extras.video_zoom.set(next);
                    } else {
                        zoom_by(d, 1.25);
                    }
                    return true;
                }
                '-' => {
                    if in_video {
                        let next: f32 =
                            (d.extras.video_zoom.get_untracked() * 0.8).clamp(0.25, 8.0);
                        d.extras.video_zoom.set(next);
                    } else {
                        zoom_by(d, 0.8);
                    }
                    return true;
                }
                _ => {}
            }
        } else if *ch == '?' {
            studio_modals::open_modal(d, d.extras.shortcuts_open);
            return true;
        } else if mods.get_shift() && lower == 's' && !in_video {
            studio_modals::toggle_scopes_dock(d);
            return true;
        } else if in_video {
            match lower {
                'j' => {
                    video_studio::set_shuttle(d, -1);
                    return true;
                }
                'k' => {
                    video_studio::set_shuttle(d, 0);
                    return true;
                }
                'l' => {
                    video_studio::set_shuttle(d, 1);
                    return true;
                }
                ',' => {
                    video_studio::step_playhead(d, -1.0);
                    return true;
                }
                '.' => {
                    video_studio::step_playhead(d, 1.0);
                    return true;
                }
                's' => {
                    video_studio::split_selected_clip(d);
                    return true;
                }
                _ => {}
            }
        } else {
            match lower {
                '\\' => {
                    toggle_compare_mode(d, CompareMode::Original);
                    return true;
                }
                'q' => {
                    toggle_quick_mask(d);
                    return true;
                }
                '[' => {
                    adjust_brush_radius(d, 0.85);
                    return true;
                }
                ']' => {
                    adjust_brush_radius(d, 1.18);
                    return true;
                }
                _ => {}
            }
        }
    }
    false
}

/// Attach the single canonical root keyboard shortcut dispatcher.
///
/// # Arguments
///
/// - `NodeId` - Shell root node.
/// - `Desk` - Active editor signals.
fn attach_root_hotkeys(root: NodeId, d: Desk) {
    Context::current().on_key(root, move |event: &Event| {
        let _: bool = dispatch_studio_hotkey(d, event);
    });
}

/// Keep the canvas in place when switching between tools and discard controls.
///
/// # Arguments
///
/// - `Desk` - Mounted editor.
///
/// # Returns
///
/// - `NodeId` - Zoom, comparison, overlay, crop and actual-pixel bar.
fn image_tools(d: Desk) -> NodeId {
    let size: Signal<Size> = Context::current().get_viewport_size();
    dynamic(move || {
        let w: f32 = size.get().get_width();
        let loc: StudioLocale = d.extras.locale.get();
        let cmp: CompareMode = d.extras.compare_mode.get();
        let orig_on: bool = d.compare.get() || cmp == CompareMode::Original;
        let stretch_on: bool = d.stretch.get().is_some();
        let side_by_side: bool = cmp == CompareMode::SideBySide;
        let rulers_on: bool = !side_by_side && d.extras.show_rulers.get();
        let guide_on: bool = !side_by_side && d.extras.guide_mode.get() != CanvasGuideMode::Off;
        let nav_on: bool = !side_by_side && d.extras.show_navigator.get();
        let cropping: bool = d.extras.crop_box.get().is_some();
        let pct_text: String = format!("{:.0}%", d.zoom.get() * 100.0);
        let zoom_base: Style = label_style(12.0, readout_fg(live_theme()));
        let zoom_style: Style = style! {
            zoom_base
            Flex::Shrink(FlexFactor::Number(0.0))
        };
        let zoom: NodeId = Context::current().text(pct_text, zoom_style);
        Context::current().get_scene().with_write(
            |tree: &mut SceneTree| UiThemeState::mark_owned(tree, &[zoom]),
            (),
        );
        let mut items: Vec<NodeId> = Vec::with_capacity(14);
        if cropping {
            items.push(button(i18n::tr(loc, i18n::L_APPLY_CROP), true, move || {
                apply_crop_box(d);
            }));
            items.push(button(
                i18n::tr(loc, i18n::L_CANCEL_CROP),
                false,
                move || {
                    cancel_crop_box(d);
                },
            ));
        }
        items.push(button(i18n::tr(loc, i18n::L_COMPARE), orig_on, move || {
            toggle_compare_mode(d, CompareMode::Original);
        }));
        if w >= 520.0 && !cropping {
            items.push(button(
                i18n::tr(loc, i18n::L_SPLIT),
                cmp == CompareMode::SplitWipe,
                move || {
                    toggle_compare_mode(d, CompareMode::SplitWipe);
                },
            ));
        }
        if w >= 1120.0 && !cropping {
            items.push(button(
                i18n::tr(loc, i18n::L_SIDE),
                cmp == CompareMode::SideBySide,
                move || {
                    toggle_compare_mode(d, CompareMode::SideBySide);
                },
            ));
        }
        items.push(button(
            i18n::tr(
                loc,
                if stretch_on {
                    i18n::L_LINEAR
                } else {
                    i18n::L_STRETCH
                },
            ),
            stretch_on,
            move || d.display_stretch(),
        ));
        if w >= 920.0 {
            items.push(button(
                i18n::tr(loc, i18n::L_RULERS),
                rulers_on,
                move || {
                    toggle_rulers(d);
                },
            ));
        }
        if w >= 1120.0 {
            items.push(button(i18n::tr(loc, i18n::L_GUIDE), guide_on, move || {
                cycle_guide_mode(d);
            }));
            items.push(button(i18n::tr(loc, i18n::L_NAV), nav_on, move || {
                toggle_navigator(d);
            }));
        }
        items.push(spacer());
        items.push(button(ZOOM_OUT, false, move || zoom_by(d, 0.8)));
        items.push(zoom);
        items.push(button(ZOOM_IN, false, move || zoom_by(d, 1.25)));
        if w >= 520.0 {
            items.push(button(ACTUAL_BTN, false, move || actual_pixels(d)));
        }
        items.push(button(i18n::tr(loc, i18n::L_FIT), false, move || d.fit()));
        vec![row(items)]
    })
}
