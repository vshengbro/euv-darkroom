use super::*;

/// Close every open studio modal overlay cleanly.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
pub(crate) fn close_all_modals(d: Desk) {
    dismiss_toast(d);
    let _: bool = d.extras.cmd_open.set_if_changed(false);
    let _: bool = d.extras.shortcuts_open.set_if_changed(false);
    let _: bool = d.extras.new_doc_open.set_if_changed(false);
    let _: bool = d.extras.resize_open.set_if_changed(false);
    let _: bool = d.extras.canvas_size_open.set_if_changed(false);
    let _: bool = d.extras.export_open.set_if_changed(false);
    let _: bool = d.extras.video_export_open.set_if_changed(false);
    let _: bool = d.extras.prefs_open.set_if_changed(false);
    focus_shell_root(d);
}

/// Return true if any studio modal dialog is currently visible.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
///
/// # Returns
///
/// - `bool`: True when a modal is open.
pub(crate) fn any_modal_open(d: Desk) -> bool {
    d.extras.cmd_open.get_untracked()
        || d.extras.shortcuts_open.get_untracked()
        || d.extras.new_doc_open.get_untracked()
        || d.extras.resize_open.get_untracked()
        || d.extras.canvas_size_open.get_untracked()
        || d.extras.export_open.get_untracked()
        || d.extras.video_export_open.get_untracked()
        || d.extras.prefs_open.get_untracked()
}

/// Open a specific studio modal while closing any sibling modal first.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `Signal<bool>` - Target modal visibility signal.
pub(crate) fn open_modal(d: Desk, target: Signal<bool>) {
    close_all_modals(d);
    let _: bool = target.set(true);
}

/// Execute one command selected from the `Cmd/Ctrl+K` Command Palette.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `usize` - Index into `CMD_ITEMS`.
fn run_palette_command(d: Desk, idx: usize) {
    let _: bool = d.extras.cmd_open.set_if_changed(false);
    match idx {
        0 => open_modal(d, d.extras.new_doc_open),
        1 => open_modal(d, d.extras.resize_open),
        2 => open_modal(d, d.extras.canvas_size_open),
        3 => open_modal(d, d.extras.export_open),
        4 => open_modal(d, d.extras.prefs_open),
        5 => open_modal(d, d.extras.shortcuts_open),
        6 => {
            apply_studio_theme(d, StudioTheme::Dark);
            show_toast(
                d,
                i18n::t_untracked(d, i18n::L_THEME_CHANGED),
                EuvTone::Neutral,
            );
        }
        7 => {
            apply_studio_theme(d, StudioTheme::Light);
            show_toast(
                d,
                i18n::t_untracked(d, i18n::L_THEME_CHANGED),
                EuvTone::Neutral,
            );
        }
        8 => {
            apply_studio_theme(d, StudioTheme::Obsidian);
            show_toast(
                d,
                i18n::t_untracked(d, i18n::L_THEME_CHANGED),
                EuvTone::Neutral,
            );
        }
        9 => {
            apply_studio_theme(d, StudioTheme::HighContrast);
            show_toast(
                d,
                i18n::t_untracked(d, i18n::L_THEME_CHANGED),
                EuvTone::Neutral,
            );
        }
        10 => toggle_studio_locale(d),
        11 => toggle_scopes_dock(d),
        12 => {
            d.extras.workspace.set(WorkspaceMode::VideoStudio);
            video_studio::refresh_video_frame(d);
        }
        13 => {
            d.extras.workspace.set(WorkspaceMode::Scopes);
            scopes_ui::refresh_scopes(d);
        }
        14 => {
            d.extras.workspace.set(WorkspaceMode::Agent);
        }
        15 => d.add_doc_tab(),
        16 => d.fit(),
        17 => {
            let show: bool = !d.compare.get_untracked();
            d.clear_source();
            d.compare.set(show);
            d.message(if show { BEFORE_MSG } else { DONE });
        }
        _ => {}
    }
}

/// Toggle between Simplified Chinese and English studio interfaces.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
pub(crate) fn toggle_studio_locale(d: Desk) {
    let next: StudioLocale = match d.extras.locale.get_untracked() {
        StudioLocale::Zh => StudioLocale::En,
        StudioLocale::En => StudioLocale::Zh,
    };
    let _: bool = d.extras.locale.set(next);
    let msg: &str = i18n::tr(next, i18n::L_LANG_CHANGED);
    d.message(msg);
    show_toast(d, msg, EuvTone::Neutral);
}

/// Toggle the bottom dockable broadcast scopes drawer and trigger a fresh background update.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
pub(crate) fn toggle_scopes_dock(d: Desk) {
    let next: bool = !d.extras.scopes_dock.get_untracked();
    let _: bool = d.extras.scopes_dock.set(next);
    if next {
        scopes_ui::refresh_scopes(d);
        show_toast(
            d,
            i18n::t_untracked(d, i18n::L_SCOPES_DOCK_ON),
            EuvTone::Success,
        );
    } else {
        show_toast(
            d,
            i18n::t_untracked(d, i18n::L_SCOPES_DOCK_OFF),
            EuvTone::Neutral,
        );
    }
}

/// Mount a bilingual `EuvModal` whose header and body react live to `d.extras.locale`.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `Signal<bool>` - Controlled modal visibility signal.
/// - `(&'static str, &'static str)` - Localized `(zh, en)` modal header pair.
/// - `F` - Modal body builder invoked for the active locale.
///
/// # Returns
///
/// - `NodeId`: Reactive modal portal host.
fn localized_modal<F>(
    d: Desk,
    open: Signal<bool>,
    heading: (&'static str, &'static str),
    build_body: F,
) -> NodeId
where
    F: Fn(StudioLocale) -> Vec<NodeId> + 'static,
{
    dynamic(move || {
        let loc: StudioLocale = d.extras.locale.get();
        let body_nodes: Vec<NodeId> = build_body(loc);
        let body_style: Style = style! {
            Flex::Direction(FlexDirection::Column)
            Flex::AlignItems(AlignItems::Stretch)
            Width::Size(Length::Percent(100.0))
            Space::Gap(Length::Number(8.0))
        };
        let body: NodeId = view! { column{style:body_style} };
        Context::current().append_many(body, &body_nodes);
        vec![EuvModal::new(open, i18n::tr(loc, heading).to_owned(), body, theme()).mount()]
    })
}

/// Mount the `Cmd/Ctrl+K` searchable Command Palette inside an `EuvModal`.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
///
/// # Returns
///
/// - `NodeId`: Mounted modal portal.
fn command_palette_modal(d: Desk) -> NodeId {
    let query: Signal<String> = Signal::new(String::new());
    let selected: Signal<Option<usize>> = Signal::new(None);
    let host: NodeId = localized_modal(
        d,
        d.extras.cmd_open,
        MODAL_CMD_TITLE,
        move |loc: StudioLocale| {
            let items: Vec<String> = CMD_ITEMS
                .into_iter()
                .map(|pair: (&str, &str)| i18n::tr(loc, pair).to_owned())
                .collect();
            let cmd: NodeId = EuvCommand::new(items, selected, theme())
                .query(query)
                .placeholder(i18n::tr(loc, MODAL_CMD_PLACEHOLDER))
                .frameless(true)
                .mount();
            let close_btn: NodeId = button(i18n::tr(loc, MODAL_CLOSE), false, move || {
                let _: bool = d.extras.cmd_open.set_if_changed(false);
            });
            vec![cmd, row(vec![spacer(), close_btn])]
        },
    );
    canvas::watch(host, move || {
        if let Some(idx) = selected.get() {
            let _: bool = selected.set_if_changed(None);
            let _: bool = query.set_if_changed(String::new());
            run_palette_command(d, idx);
        }
    });
    host
}

/// Mount the `EuvKbd`-powered Keyboard Shortcuts modal.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
///
/// # Returns
///
/// - `NodeId`: Mounted modal portal.
fn shortcuts_modal(d: Desk) -> NodeId {
    localized_modal(
        d,
        d.extras.shortcuts_open,
        MODAL_SHORTCUTS_TITLE,
        move |loc: StudioLocale| {
            let mut rows: Vec<NodeId> = Vec::with_capacity(SHORTCUT_ROWS.len() + 1);
            for (key, zh, en) in SHORTCUT_ROWS {
                let kbd: NodeId = EuvKbd::new(key.to_owned(), theme()).mount();
                rows.push(row(vec![label(i18n::tr(loc, (zh, en))), spacer(), kbd]));
            }
            rows.push(row(vec![
                spacer(),
                button(i18n::tr(loc, MODAL_CLOSE), true, move || {
                    let _: bool = d.extras.shortcuts_open.set_if_changed(false);
                }),
            ]));
            rows
        },
    )
}

/// Mount the New Document `EuvModal` with resolution presets and background fill options.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
///
/// # Returns
///
/// - `NodeId`: Mounted modal portal.
fn new_document_modal(d: Desk) -> NodeId {
    let w_sig: Signal<String> = Signal::new(DIM_1920.to_owned());
    let h_sig: Signal<String> = Signal::new(DIM_1080.to_owned());
    let bg_idx: Signal<usize> = Signal::new(1);
    localized_modal(
        d,
        d.extras.new_doc_open,
        MODAL_NEW_DOC_TITLE,
        move |loc: StudioLocale| {
            vec![
                title(i18n::tr(loc, MODAL_PRESETS_TITLE)),
                equal_row(vec![
                    button(PRESET_FHD, false, move || {
                        let _: bool = w_sig.set(DIM_1920.to_owned());
                        let _: bool = h_sig.set(DIM_1080.to_owned());
                    }),
                    button(PRESET_UHD, false, move || {
                        let _: bool = w_sig.set(DIM_3840.to_owned());
                        let _: bool = h_sig.set(DIM_2160.to_owned());
                    }),
                ]),
                equal_row(vec![
                    button(PRESET_SQ, false, move || {
                        let _: bool = w_sig.set(DIM_2048.to_owned());
                        let _: bool = h_sig.set(DIM_2048.to_owned());
                    }),
                    button(PRESET_PORTRAIT, false, move || {
                        let _: bool = w_sig.set(DIM_1080.to_owned());
                        let _: bool = h_sig.set(DIM_1350.to_owned());
                    }),
                ]),
                field(w_sig, MODAL_W_HINT),
                field(h_sig, MODAL_H_HINT),
                title(i18n::tr(loc, MODAL_FILL_TITLE)),
                tabs(&BG_OPTIONS, bg_idx),
                row(vec![
                    spacer(),
                    button(i18n::tr(loc, MODAL_CLOSE), false, move || {
                        let _: bool = d.extras.new_doc_open.set_if_changed(false);
                    }),
                    button(i18n::tr(loc, MODAL_CREATE), true, move || match dimensions(
                        &w_sig.get_untracked(),
                        &h_sig.get_untracked(),
                    ) {
                        Ok((w, h)) => {
                            let fill: [f32; 4] = match bg_idx.get_untracked() {
                                0 => [0.0, 0.0, 0.0, 0.0],
                                1 => [0.0, 0.0, 0.0, 1.0],
                                2 => [0.18, 0.18, 0.18, 1.0],
                                _ => [1.0, 1.0, 1.0, 1.0],
                            };
                            let _: bool = d.extras.new_doc_open.set_if_changed(false);
                            run_cancellable_job(
                                d,
                                i18n::t_untracked(d, MODAL_NEW_DOC_TITLE),
                                move |_cancel: Arc<AtomicBool>| {
                                    let img: Rgba32FImage =
                                        Rgba32FImage::from_pixel(w, h, Rgba(fill));
                                    Document::new(img).map(compose)
                                },
                                move |snap: Arc<Snapshot>| {
                                    d.accept(snap, true);
                                    show_toast(
                                        d,
                                        i18n::t_untracked(d, MODAL_APPLIED),
                                        EuvTone::Success,
                                    );
                                },
                            );
                        }
                        Err(msg) => d.message(&msg),
                    }),
                ]),
            ]
        },
    )
}

/// Mount the Resize Image `EuvModal` with kernel selection.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
///
/// # Returns
///
/// - `NodeId`: Mounted modal portal.
fn resize_image_modal(d: Desk) -> NodeId {
    let kernel: Signal<usize> = Signal::new(2);
    localized_modal(
        d,
        d.extras.resize_open,
        MODAL_RESIZE_TITLE,
        move |loc: StudioLocale| {
            vec![
                field(d.width, MODAL_W_HINT),
                field(d.height, MODAL_H_HINT),
                title(i18n::tr(loc, MODAL_RESAMPLE_TITLE)),
                tabs(&RESAMPLE_OPTIONS, kernel),
                row(vec![
                    spacer(),
                    button(i18n::tr(loc, MODAL_CLOSE), false, move || {
                        let _: bool = d.extras.resize_open.set_if_changed(false);
                    }),
                    button(i18n::tr(loc, MODAL_APPLY), true, move || {
                        match dimensions(&d.width.get_untracked(), &d.height.get_untracked()) {
                            Ok((w, h)) => {
                                let filter: ResampleFilter = [
                                    ResampleFilter::Bilinear,
                                    ResampleFilter::Bicubic,
                                    ResampleFilter::Lanczos3,
                                ][kernel.get_untracked().min(2)];
                                let _: bool = d.extras.resize_open.set_if_changed(false);
                                d.edit(Edit::ResizeFiltered(w, h, filter));
                                show_toast(
                                    d,
                                    i18n::t_untracked(d, MODAL_APPLIED),
                                    EuvTone::Success,
                                );
                            }
                            Err(msg) => d.message(&msg),
                        }
                    }),
                ]),
            ]
        },
    )
}

/// Mount the Canvas Size `EuvModal` with anchor alignment.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
///
/// # Returns
///
/// - `NodeId`: Mounted modal portal.
fn canvas_size_modal(d: Desk) -> NodeId {
    let anchor_idx: Signal<usize> = Signal::new(0);
    localized_modal(
        d,
        d.extras.canvas_size_open,
        MODAL_CANVAS_TITLE,
        move |loc: StudioLocale| {
            vec![
                field(d.width, MODAL_W_HINT),
                field(d.height, MODAL_H_HINT),
                title(i18n::tr(loc, MODAL_ANCHOR_TITLE)),
                tabs(&ANCHOR_OPTIONS, anchor_idx),
                row(vec![
                    spacer(),
                    button(i18n::tr(loc, MODAL_CLOSE), false, move || {
                        let _: bool = d.extras.canvas_size_open.set_if_changed(false);
                    }),
                    button(i18n::tr(loc, MODAL_APPLY), true, move || {
                        match dimensions(&d.width.get_untracked(), &d.height.get_untracked()) {
                            Ok((w, h)) => {
                                let anchor: CanvasAnchor = match anchor_idx.get_untracked() {
                                    1 => CanvasAnchor::TopLeft,
                                    2 => CanvasAnchor::BottomRight,
                                    _ => CanvasAnchor::Center,
                                };
                                let _: bool = d.extras.canvas_size_open.set_if_changed(false);
                                d.edit(Edit::CanvasSize(w, h, anchor, [0.0, 0.0, 0.0, 0.0]));
                                show_toast(
                                    d,
                                    i18n::t_untracked(d, MODAL_APPLIED),
                                    EuvTone::Success,
                                );
                            }
                            Err(msg) => d.message(&msg),
                        }
                    }),
                ]),
            ]
        },
    )
}

/// Mount the Advanced Export `EuvModal` supporting all raster, HDR, and layered formats.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
///
/// # Returns
///
/// - `NodeId`: Mounted modal portal.
fn export_modal(d: Desk) -> NodeId {
    localized_modal(
        d,
        d.extras.export_open,
        MODAL_EXPORT_TITLE,
        move |loc: StudioLocale| {
            vec![dynamic(move || {
                let active: usize = d.output.get().min(FORMATS.len().saturating_sub(1));
                let (ext, desc): (&str, &str) = FORMATS[active];
                let mut nodes: Vec<NodeId> = vec![label(desc)];
                let buttons: Vec<NodeId> = FORMATS
                    .into_iter()
                    .enumerate()
                    .map(|(i, (name, _)): (usize, (&str, &str))| {
                        button(name, i == active, move || {
                            let _: bool = d.output.set_if_changed(i);
                        })
                    })
                    .collect();
                for chunk in buttons.chunks(4) {
                    nodes.push(equal_row(chunk.to_vec()));
                }
                nodes.push(row(vec![
                    label(&ext.to_ascii_uppercase()),
                    spacer(),
                    button(i18n::tr(loc, MODAL_CLOSE), false, move || {
                        let _: bool = d.extras.export_open.set_if_changed(false);
                    }),
                    button(i18n::tr(loc, MODAL_EXPORT_NOW), true, move || {
                        let _: bool = d.extras.export_open.set_if_changed(false);
                        output(d);
                    }),
                ]));
                nodes
            })]
        },
    )
}

/// Mount the Preferences `EuvModal` for live theme presets, bilingual UI, and workspace docks.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
///
/// # Returns
///
/// - `NodeId`: Mounted modal portal.
fn preferences_modal(d: Desk) -> NodeId {
    localized_modal(
        d,
        d.extras.prefs_open,
        MODAL_PREFS_TITLE,
        move |loc: StudioLocale| {
            let theme_picker: NodeId = dynamic(move || {
                let active_theme: StudioTheme = d.extras.studio_theme.get();
                vec![
                    equal_row(vec![
                        button(
                            THEME_DARK_LBL,
                            active_theme == StudioTheme::Dark,
                            move || {
                                apply_studio_theme(d, StudioTheme::Dark);
                                show_toast(
                                    d,
                                    i18n::t_untracked(d, i18n::L_THEME_CHANGED),
                                    EuvTone::Neutral,
                                );
                            },
                        ),
                        button(
                            THEME_LIGHT_LBL,
                            active_theme == StudioTheme::Light,
                            move || {
                                apply_studio_theme(d, StudioTheme::Light);
                                show_toast(
                                    d,
                                    i18n::t_untracked(d, i18n::L_THEME_CHANGED),
                                    EuvTone::Neutral,
                                );
                            },
                        ),
                    ]),
                    equal_row(vec![
                        button(
                            THEME_OBSIDIAN_LBL,
                            active_theme == StudioTheme::Obsidian,
                            move || {
                                apply_studio_theme(d, StudioTheme::Obsidian);
                                show_toast(
                                    d,
                                    i18n::t_untracked(d, i18n::L_THEME_CHANGED),
                                    EuvTone::Neutral,
                                );
                            },
                        ),
                        button(
                            THEME_HC_LBL,
                            active_theme == StudioTheme::HighContrast,
                            move || {
                                apply_studio_theme(d, StudioTheme::HighContrast);
                                show_toast(
                                    d,
                                    i18n::t_untracked(d, i18n::L_THEME_CHANGED),
                                    EuvTone::Neutral,
                                );
                            },
                        ),
                    ]),
                ]
            });
            vec![
                title(i18n::tr(loc, PREFS_THEME_TITLE)),
                theme_picker,
                title(i18n::tr(loc, PREFS_LANG_TITLE)),
                equal_row(vec![
                    button(PREFS_LANG_ZH, loc == StudioLocale::Zh, move || {
                        let _: bool = d.extras.locale.set_if_changed(StudioLocale::Zh);
                        d.message(i18n::L_LANG_CHANGED.0);
                        show_toast(d, i18n::L_LANG_CHANGED.0, EuvTone::Neutral);
                    }),
                    button(PREFS_LANG_EN, loc == StudioLocale::En, move || {
                        let _: bool = d.extras.locale.set_if_changed(StudioLocale::En);
                        d.message(i18n::L_LANG_CHANGED.1);
                        show_toast(d, i18n::L_LANG_CHANGED.1, EuvTone::Neutral);
                    }),
                ]),
                title(i18n::tr(loc, PREFS_SHELL_TITLE)),
                EuvCheckbox::new(
                    d.extras.scopes_dock,
                    i18n::tr(loc, PREFS_SCOPES_DOCK).to_owned(),
                    theme(),
                )
                .mount(),
                EuvCheckbox::new(
                    d.extras.tool_dock,
                    i18n::tr(loc, PREFS_TOOL_DOCK).to_owned(),
                    theme(),
                )
                .mount(),
                EuvCheckbox::new(
                    d.extras.auto_scopes,
                    i18n::tr(loc, PREFS_AUTO_SCOPES).to_owned(),
                    theme(),
                )
                .mount(),
                row(vec![
                    spacer(),
                    button(i18n::tr(loc, MODAL_CLOSE), true, move || {
                        let _: bool = d.extras.prefs_open.set_if_changed(false);
                    }),
                ]),
            ]
        },
    )
}

/// Mount the reactive `EuvToast` notification host portal.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
///
/// # Returns
///
/// - `NodeId`: Floating toast portal host.
fn toast_overlay(d: Desk) -> NodeId {
    dynamic(move || {
        let msg: String = d.extras.toast_msg.get();
        let tone: EuvTone = d.extras.toast_tone.get();
        if msg.is_empty() {
            return Vec::new();
        }
        vec![
            EuvToast::new(d.extras.toast_open, msg, tone, theme())
                .on_click(move |_: &Event| {
                    dismiss_toast(d);
                })
                .mount(),
        ]
    })
}

/// Mount the multi-codec Video Studio Export `EuvModal` supporting H.264/H.265/ProRes/AV1/DNxHR.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
///
/// # Returns
///
/// - `NodeId`: Mounted video export modal portal.
fn video_export_modal(d: Desk) -> NodeId {
    let codec_idx: Signal<usize> = Signal::new(0);
    let depth_idx: Signal<usize> = Signal::new(0);
    let hw_idx: Signal<usize> = Signal::new(0);
    let preset_idx: Signal<usize> = Signal::new(1);
    localized_modal(
        d,
        d.extras.video_export_open,
        MODAL_VEXPORT_TITLE,
        move |loc: StudioLocale| {
            vec![
                title(i18n::tr(loc, VEXPORT_CODEC_HDR)),
                tabs(&VEXPORT_CODECS, codec_idx),
                title(i18n::tr(loc, VEXPORT_DEPTH_HDR)),
                tabs(&VEXPORT_DEPTHS, depth_idx),
                title(i18n::tr(loc, VEXPORT_HW_HDR)),
                tabs(&VEXPORT_HWS, hw_idx),
                title(i18n::tr(loc, VEXPORT_PRESET_HDR)),
                tabs(&VEXPORT_PRESETS, preset_idx),
                row(vec![
                    spacer(),
                    button(i18n::tr(loc, MODAL_CLOSE), false, move || {
                        let _: bool = d.extras.video_export_open.set_if_changed(false);
                    }),
                    button(i18n::tr(loc, MODAL_EXPORT_NOW), true, move || {
                        let _: bool = d.extras.video_export_open.set_if_changed(false);
                        let (codec, ext): (VideoCodec, &str) = match codec_idx.get_untracked() {
                            1 => (VideoCodec::H265, video_studio::VS_EXT_MP4),
                            2 => (VideoCodec::ProRes, video_studio::VS_EXT_MOV),
                            3 => (VideoCodec::Av1, video_studio::VS_EXT_MP4),
                            4 => (VideoCodec::DnxHr, video_studio::VS_EXT_MOV),
                            _ => (VideoCodec::H264, video_studio::VS_EXT_MP4),
                        };
                        let depth: ExportBitDepth = match depth_idx.get_untracked() {
                            1 => ExportBitDepth::Bit10,
                            2 => ExportBitDepth::Bit10Hdr,
                            _ => ExportBitDepth::Bit8,
                        };
                        let hw: HwAccel = match hw_idx.get_untracked() {
                            1 => HwAccel::Auto,
                            2 => HwAccel::VideoToolbox,
                            _ => HwAccel::Software,
                        };
                        let preset: EncodePreset = match preset_idx.get_untracked() {
                            0 => EncodePreset::Ultrafast,
                            2 => EncodePreset::Medium,
                            3 => EncodePreset::Slow,
                            _ => EncodePreset::Fast,
                        };
                        video_studio::trigger_video_export_pro(d, codec, depth, hw, preset, ext);
                    }),
                ]),
            ]
        },
    )
}

/// Mount all studio modal dialogs and floating toast overlay once at the shell root.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
///
/// # Returns
///
/// - `Vec<NodeId>`: Portal overlay nodes.
pub(crate) fn mount_studio_overlays(d: Desk) -> Vec<NodeId> {
    vec![
        command_palette_modal(d),
        shortcuts_modal(d),
        new_document_modal(d),
        resize_image_modal(d),
        canvas_size_modal(d),
        export_modal(d),
        video_export_modal(d),
        preferences_modal(d),
        toast_overlay(d),
    ]
}

/// Mount an interactive `EuvContextMenu` for quick canvas and document operations.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
///
/// # Returns
///
/// - `NodeId`: Context menu trigger and popover.
pub(crate) fn context_menu_widget(d: Desk) -> NodeId {
    let loc: StudioLocale = d.extras.locale.get_untracked();
    let items: Vec<String> = CTX_ITEMS
        .into_iter()
        .map(|pair: (&str, &str)| i18n::tr(loc, pair).to_owned())
        .collect();
    let menu: NodeId = EuvContextMenu::new(i18n::tr(loc, CTX_TRIGGER).to_owned(), items, theme())
        .open(d.extras.ctx_menu_open)
        .selected(d.extras.ctx_menu_sel)
        .mount();
    canvas::watch(menu, move || {
        if let Some(idx) = d.extras.ctx_menu_sel.get() {
            let _: bool = d.extras.ctx_menu_sel.set_if_changed(None);
            match idx {
                0 => d.fit(),
                1 => {
                    let show: bool = !d.compare.get_untracked();
                    d.clear_source();
                    d.compare.set(show);
                    d.message(if show { BEFORE_MSG } else { DONE });
                }
                2 => d.filter(Develop::auto_levels),
                3 => open_modal(d, d.extras.resize_open),
                4 => open_modal(d, d.extras.canvas_size_open),
                5 => toggle_scopes_dock(d),
                6 => open_modal(d, d.extras.cmd_open),
                _ => {}
            }
        }
    });
    menu
}
