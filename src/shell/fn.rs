use super::*;

/// Build the adaptive application shell around the initial image.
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
    let bar: NodeId = dynamic(move || {
        let ws: WorkspaceMode = d.extras.workspace.get();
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
                items.push(button(WS_PHOTO, false, move || {
                    d.extras.video_playing.set(false);
                    d.extras.workspace.set(WorkspaceMode::Photo);
                }));
            }
            items.push(button(
                if desktop_wide {
                    WS_VIDEO
                } else {
                    WS_VIDEO_SHORT
                },
                ws == WorkspaceMode::VideoStudio,
                move || {
                    d.extras.workspace.set(WorkspaceMode::VideoStudio);
                    video_studio::refresh_video_frame(d);
                },
            ));
            items.push(button(
                if desktop_wide {
                    WS_SCOPES
                } else {
                    WS_SCOPES_SHORT
                },
                ws == WorkspaceMode::Scopes,
                move || {
                    d.extras.workspace.set(WorkspaceMode::Scopes);
                    scopes_ui::refresh_scopes(d);
                },
            ));
            items.push(button(
                if desktop_wide {
                    WS_AGENT
                } else {
                    WS_AGENT_SHORT
                },
                ws == WorkspaceMode::Agent,
                move || {
                    d.extras.workspace.set(WorkspaceMode::Agent);
                },
            ));
            let light: bool = d.extras.light_theme.get();
            items.push(button(
                if light { THEME_DARK } else { THEME_LIGHT },
                false,
                move || {
                    d.extras.light_theme.set(!light);
                },
            ));
            items.push(spacer());
        } else {
            items.push(button(
                if ws == WorkspaceMode::VideoStudio {
                    WS_PHOTO
                } else {
                    WS_VIDEO_SHORT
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
        items.push(button(OPEN_FILE, false, move || open_dialog(d, 0)));
        if wide {
            items.push(button(NEW_INPUT, false, move || open_dialog(d, 1)));
            items.push(button(SAVE_FILE, false, move || save_as(d, PROJECT)));
            items.push(spacer());
        }
        items.push(button(UNDO, false, move || d.history(false)));
        items.push(button(REDO, false, move || d.history(true)));
        if !wide {
            items.push(spacer());
        }
        items.push(button(EXPORT_FILE, true, move || output(d)));
        vec![row(items)]
    });
    let canvas: NodeId = viewport(d);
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
        Space::Gap(Length::Number(7.0))
    };
    let image: NodeId = view! { column{style:image_style {canvas} {actions}} };
    let tools: NodeId = inspector(d);
    let content: NodeId = view! { row{{image} {tools}} };
    Context::current().bind_style(content, move || {
        let direction: FlexDirection = if size.get().get_width() < 780.0 {
            FlexDirection::Column
        } else {
            FlexDirection::Row
        };
        style! {
            Flex::Direction(direction)
            Flex::AlignItems(AlignItems::Stretch)
            Flex::Grow(FlexFactor::One)
            Flex::Basis(Length::Number(0.0))
            Height::Min(Length::Number(0.0))
            Width::Min(Length::Number(0.0))
            Space::Gap(Length::Number(10.0))
        }
    });
    let info: NodeId =
        Context::current().reactive_text(label_style(12.0, Color::hex(0xb2c1d0)), move || {
            let msg: String = d.status.get();
            #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
            #[cfg(not(target_env = "ohos"))]
            if d.library.get() == cut::PAGE {
                return msg;
            }
            if size.get().get_width() < 780.0 {
                return msg;
            }
            let Some(snap) = d.shot.try_get() else {
                return msg;
            };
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
    Context::current().bind_style(info, move || {
        let fg: Color = if d.extras.light_theme.get() {
            Color::hex(0x2d3748)
        } else {
            Color::hex(0xb2c1d0)
        };
        label_style(12.0, fg)
    });
    let frame: Style = style! {
        Flex::Direction(FlexDirection::Column)
        Width::Size(Length::Percent(100.0))
        Height::Size(Length::Percent(100.0))
        Paint::Background(Color::hex(0x14161a))
        Flex::AlignItems(AlignItems::Stretch)
        Space::Padding(Edges::all(9.0))
        Space::Gap(Length::Number(9.0))
        Layout::Overflow(Overflow::Hidden)
    };
    let root: NodeId = view! { column{style:frame {bar} {content} {info}} };
    Context::current().bind_style(root, move || {
        let bg: Color = if d.extras.light_theme.get() {
            theme_for(true).get_palette().get_background()
        } else {
            Color::hex(0x14161a)
        };
        style! {
            frame
            Paint::Background(bg)
        }
    });
    Context::current().on_key(root, move |event: &Event| {
        if let EventKind::KeyDown(code, mods) = event.get_kind() {
            let in_video: bool = d.extras.workspace.get_untracked() == WorkspaceMode::VideoStudio;
            if *code == KeyCode::Space && in_video {
                video_studio::toggle_play(d);
                return;
            }
            if in_video && *code == KeyCode::ArrowLeft {
                video_studio::step_playhead(d, -1.0);
                return;
            }
            if in_video && *code == KeyCode::ArrowRight {
                video_studio::step_playhead(d, 1.0);
                return;
            }
            if let KeyCode::Character(ch) = code {
                let lower: char = ch.to_ascii_lowercase();
                if mods.get_ctrl() || mods.get_meta() {
                    match lower {
                        'z' => {
                            if in_video {
                                video_studio::video_undo_redo(d, !mods.get_shift());
                            } else {
                                d.history(mods.get_shift());
                            }
                        }
                        'y' => {
                            if in_video {
                                video_studio::video_undo_redo(d, false);
                            } else {
                                d.history(true);
                            }
                        }
                        's' => {
                            if in_video {
                                video_studio::save_dvid_project(d);
                            } else {
                                save_as(d, PROJECT);
                            }
                        }
                        'o' => open_dialog(d, 0),
                        'e' => output(d),
                        '0' => {
                            if in_video {
                                d.extras.video_zoom.set(1.0);
                                d.extras.video_pan.set((0.0, 0.0));
                            } else {
                                d.fit();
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
                        }
                        '-' => {
                            if in_video {
                                let next: f32 =
                                    (d.extras.video_zoom.get_untracked() * 0.8).clamp(0.25, 8.0);
                                d.extras.video_zoom.set(next);
                            } else {
                                zoom_by(d, 0.8);
                            }
                        }
                        _ => {}
                    }
                } else if in_video {
                    match lower {
                        'j' => video_studio::step_playhead(d, -1.0),
                        'k' => {
                            let _: bool = d.extras.video_playing.set(false);
                        }
                        'l' => {
                            if !d.extras.video_playing.get_untracked() {
                                video_studio::toggle_play(d);
                            }
                        }
                        's' => video_studio::split_selected_clip(d),
                        _ => {}
                    }
                } else if lower == '\\' {
                    let show: bool = !d.compare.get_untracked();
                    d.clear_source();
                    d.compare.set(show);
                    d.message(if show { BEFORE_MSG } else { DONE });
                }
            }
        }
    });
    root
}

/// Keep the canvas in place when switching between tools and discard controls.
///
/// # Arguments
///
/// - `Desk` - Mounted editor.
///
/// # Returns
///
/// - `NodeId` - Zoom and comparison bar.
fn image_tools(d: Desk) -> NodeId {
    let zoom: NodeId = Context::current()
        .reactive_text(label_style(12.0, Color::hex(0x96ddcf)), move || {
            format!("{:.0}%", d.zoom.get() * 100.0)
        });
    let compare: NodeId = button(COMPARE, false, move || {
        let show: bool = !d.compare.get_untracked();
        d.clear_source();
        d.compare.set(show);
        d.message(if show { BEFORE_MSG } else { DONE });
    });
    let stretch: NodeId = row(Vec::new());
    Context::current().bind_children(stretch, move || {
        let on: bool = d.stretch.get().is_some();
        vec![button(
            if on { DISPLAY_LINEAR } else { DISPLAY_STRETCH },
            on,
            move || d.display_stretch(),
        )]
    });
    row(vec![
        compare,
        stretch,
        spacer(),
        button(ZOOM_OUT, false, move || zoom_by(d, 0.8)),
        zoom,
        button(ZOOM_IN, false, move || zoom_by(d, 1.25)),
        button(FIT, false, move || d.fit()),
    ])
}
