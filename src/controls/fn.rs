use super::*;

/// Export the document in the selected raster, layered PSD/PSB or floating-point format.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
pub(crate) fn output(d: Desk) {
    let idx: usize = d
        .output
        .get_untracked()
        .min(FORMATS.len().saturating_sub(1));
    save_as(d, FORMATS[idx].0);
}

/// Keep tool and export choices wide enough for their full captions.
///
/// # Arguments
///
/// - `I` - Labels in selection order.
/// - `usize` - Current selection.
/// - `F` - Action for a chosen index.
///
/// # Returns
///
/// - `Vec<NodeId>`: Responsive rows of up to four actions.
fn choice_rows<I, F>(names: I, selected: usize, choose: F) -> Vec<NodeId>
where
    I: Iterator<Item = &'static str>,
    F: Fn(usize) + Copy + 'static,
{
    let keys: Vec<NodeId> = names
        .enumerate()
        .map(|(i, name): (usize, &str)| button(name, i == selected, move || choose(i)))
        .collect();
    keys.chunks(4)
        .map(|r: &[NodeId]| equal_row(r.to_vec()))
        .collect()
}

/// Create the tab strip and scrollable editing panels.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
///
/// # Returns
///
/// - `NodeId`: Inspector container.
pub(crate) fn inspector(d: Desk) -> NodeId {
    let tabs_bar: NodeId = dynamic(move || {
        let loc: StudioLocale = d.extras.locale.get();
        vec![tabs(
            &[
                i18n::tr(loc, i18n::L_TAB_DEVELOP),
                i18n::tr(loc, i18n::L_TAB_TOOLS),
                i18n::tr(loc, i18n::L_TAB_LAYERS),
                i18n::tr(loc, i18n::L_TAB_ASTRO),
                i18n::tr(loc, i18n::L_TAB_DETAIL),
                i18n::tr(loc, i18n::L_TAB_FILE),
            ],
            d.tab,
        )]
    });
    let last: Cell<Option<(usize, WaveProfile, [f32; TRACKS.len()])>> = Cell::new(None);
    canvas::watch(tabs_bar, move || {
        let tab: usize = d.tab.get();
        let profile: WaveProfile = d.wave_settings();
        let params: [f32; TRACKS.len()] = d.params.map(|s: Signal<f32>| s.get());
        if let Some((old_tab, old_profile, old_params)) = last.replace(Some((tab, profile, params)))
        {
            let grade_changed: bool =
                (old_tab == 0 || tab == 0) && (old_tab != tab || old_params != params);
            let wave_changed: bool = (old_tab == WAVE_TAB || tab == WAVE_TAB)
                && (old_tab != tab || old_profile != profile);
            if grade_changed || wave_changed {
                if d.draft.get_untracked().is_some() {
                    d.message(DONE);
                }
                d.discard_preview();
            }
        }
    });
    let page: Signal<ToolPanel> = d.tool_panel;
    let stellar: Signal<bool> = Signal::new(false);
    let channels: Signal<bool> = Signal::new(false);
    let body: NodeId = dynamic(move || {
        let ws: WorkspaceMode = d.extras.workspace.get();
        if ws != WorkspaceMode::VideoStudio && d.extras.video_playing.get_untracked() {
            let _: bool = d.extras.video_playing.set_if_changed(false);
        }
        if ws != WorkspaceMode::Photo {
            d.discard_preview();
            d.close_gray();
            d.trail.set(Vec::new());
            let _: bool = d.stamp_origin.set_if_changed(None);
        }
        match ws {
            WorkspaceMode::VideoStudio => return video_studio::video_inspector_panel(d),
            WorkspaceMode::Scopes => return scopes_ui::scopes_workspace_panel(d),
            WorkspaceMode::Agent => return agent_ui::agent_workspace_panel(d),
            WorkspaceMode::Photo => {}
        }
        let tab: usize = d.tab.get();
        if tab != FILE_TAB {
            d.library.set_if_changed(0);
        }
        if tab != COLOR_TAB && d.rgb_panel.get_untracked() {
            d.discard_preview();
            d.rgb_offsets.set_if_changed([0.0; 4]);
            d.rgb_panel.set(false);
        }
        if tab != COLOR_TAB {
            d.clear_source();
            d.stack_page.set_if_changed(None);
            d.stack_picks.set_if_changed(None);
            d.extras.pro_astro.set_if_changed(false);
        }
        if tab != 2 {
            channels.set_if_changed(false);
        }
        if tab != COLOR_TAB && stellar.get_untracked() {
            stellar.set(false);
        }
        if tab != 1 && page.get_untracked() != ToolPanel::Shelf {
            d.trail.set(Vec::new());
            d.stamp_origin.set_if_changed(None);
            page.set(ToolPanel::Shelf);
        }
        if tab != 1 {
            d.extras.pro_tools.set_if_changed(false);
        }
        if tab != 0 && d.curve_panel.get_untracked() {
            d.curve_panel.set(false);
            d.clear_draft();
            d.message(DONE);
        }
        if tab != 0 {
            d.extras.pro_grade.set_if_changed(false);
        }
        match tab {
            0 if d.curve_panel.get() => curves::curve_panel(d),
            0 if d.extras.pro_grade.get() => pro_panels::pro_grade_panel(d),
            0 => grade(d),
            1 if d.extras.pro_tools.get() => pro_panels::pro_tools_panel(d),
            1 => match page.get() {
                ToolPanel::Shelf => tools(d, page),
                ToolPanel::Luminosity => luminosity_panel(d, page),
                ToolPanel::ColorRange => color_panel(d),
                ToolPanel::Refine => refine_panel(d, page),
                ToolPanel::Gradient => gradient_panel(d),
                ToolPanel::Stamp => stamp_panel(d),
            },
            2 if channels.get() => layer_channels(d, channels),
            2 => layers(d, channels),
            COLOR_TAB if d.rgb_panel.get() => rgb_panel(d),
            COLOR_TAB if stellar.get() => stellar_panel(d, stellar),
            COLOR_TAB if d.extras.pro_astro.get() => pro_panels::pro_astro_panel(d),
            COLOR_TAB => {
                if let Some(page) = d.stack_page.get()
                    && let Some(shot) = d.shot.try_get()
                    && let Some(report) = &shot.stack
                {
                    return stack_results(d, report, page);
                }
                astro(d, stellar)
            }
            WAVE_TAB => detail(d),
            _ => vec![
                tabs(
                    &[
                        FILE_MENU,
                        DATA_PANEL,
                        #[cfg(any(
                            target_os = "macos",
                            target_os = "windows",
                            target_os = "linux"
                        ))]
                        #[cfg(not(target_env = "ohos"))]
                        cut::LABEL,
                    ],
                    d.library,
                ),
                dynamic(move || match d.library.get() {
                    DATA_PAGE => information::panel(d),
                    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
                    #[cfg(not(target_env = "ohos"))]
                    cut::PAGE => cut::panel(d),
                    _ => file_settings(d),
                }),
            ],
        }
    });
    let style: Style = style! {
        Flex::Direction(FlexDirection::Column)
        Width::Size(Length::Percent(100.0))
        Flex::AlignItems(AlignItems::Stretch)
        Flex::Grow(FlexFactor::One)
        Flex::Basis(Length::Number(0.0))
        Height::Min(Length::Number(0.0))
        Space::Padding(Edges::symmetric(6.0,8.0))
    };
    let scroll: NodeId = view! { scroll{ style:style {body} } };
    let scene: WeakSceneHandle = Context::current().get_scene().downgrade();
    canvas::watch(scroll, move || {
        let _: (usize, usize, Option<usize>) = (d.tab.get(), d.library.get(), d.stack_page.get());
        let _: WorkspaceMode = d.extras.workspace.get();
        let _: (bool, bool, bool) = (
            d.extras.pro_grade.get(),
            d.extras.pro_tools.get(),
            d.extras.pro_astro.get(),
        );
        let _: ToolPanel = page.get();
        let _: bool = channels.get();
        if d.tab.get_untracked() != FILE_TAB
            || d.library.get_untracked() != DATA_PAGE
            || d.metric_tab.get() != 0
        {
            d.close_gray();
        }
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        #[cfg(not(target_env = "ohos"))]
        if d.library.get_untracked() != cut::PAGE && d.cut.preview.get_untracked().is_some() {
            cut::invalidate(d.cut);
        }
        scene.with_write(
            |tree: &mut SceneTree| tree.set_scroll_offset(scroll, Point::default()),
            (),
        );
    });
    let layout: Style = style! {
        Flex::Direction(FlexDirection::Column)
        Flex::AlignItems(AlignItems::Stretch)
        Flex::Grow(FlexFactor::One)
        Flex::Basis(Length::Number(0.0))
        Width::Size(Length::Percent(100.0))
        Height::Size(Length::Percent(100.0))
        Width::Min(Length::Number(0.0))
        Height::Min(Length::Number(0.0))
        Space::Gap(Length::Number(6.0))
        Paint::Background(panel_bg(d.extras.studio_theme.get_untracked(), theme()))
        Paint::Radius(Length::Number(6.0))
        Layout::Overflow(Overflow::Hidden)
    };
    let panel: NodeId = view! { column{style:layout {tabs_bar} {scroll} } };
    Context::current().bind_style(panel, move || {
        let preset: StudioTheme = d.extras.studio_theme.get();
        let tok: ThemeTokens = live_theme();
        style! {
            layout
            Paint::Background(panel_bg(preset, tok))
        }
    });
    Context::current().get_scene().with_write(
        |tree: &mut SceneTree| UiThemeState::mark_owned(tree, &[panel]),
        (),
    );
    panel
}

/// Bind development controls to draft and apply actions.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
///
/// # Returns
///
/// - `Vec<NodeId>`: Adjustment controls.
fn grade(d: Desk) -> Vec<NodeId> {
    let loc: StudioLocale = d.extras.locale.get();
    let mut nodes: Vec<NodeId> = vec![
        group(vec![
            button(i18n::tr(loc, i18n::L_GRADE_PREVIEW), false, move || {
                d.preview_grade()
            }),
            button(i18n::tr(loc, i18n::L_GRADE_RESTORE), false, move || {
                d.clear_draft();
                d.message(DONE);
            }),
            button(i18n::tr(loc, i18n::L_GRADE_APPLY), true, move || {
                let params: Adjustments = d.settings();
                d.filter(move |image: &Rgba32FImage| Develop::develop(image, &params));
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, i18n::L_GRADE_CURVES), false, move || {
                d.clear_draft();
                d.curve_panel.set(true);
            }),
            button(i18n::tr(loc, i18n::L_GRADE_HOT), false, move || {
                for ((_, key, _, _, _), param) in TRACKS.into_iter().zip(d.params) {
                    if key == HOT_KEY {
                        param.set(1.0);
                    }
                }
                d.preview_grade();
            }),
            button(i18n::tr(loc, i18n::L_GRADE_HIGH_ISO), false, move || {
                for ((_, _, _, _, preset), param) in TRACKS.into_iter().zip(d.params) {
                    if let Some(value) = preset {
                        param.set(value);
                    }
                }
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, i18n::L_AUTO_WB), false, move || {
                let Some(snap) = d.shot.try_get_untracked() else {
                    return;
                };
                let [temp, tint]: [f32; 2] = Develop::auto_white_balance(snap.doc.active_image());
                let _: bool = d.params[6].set(temp);
                let _: bool = d.params[7].set(tint);
                let mut adj: Adjustments = Adjustments::default();
                adj.set_temperature(temp).set_tint(tint);
                d.filter(move |image: &Rgba32FImage| Develop::develop(image, &adj));
            }),
            button(i18n::tr(loc, i18n::L_AUTO_TONE), false, move || {
                let Some(snap) = d.shot.try_get_untracked() else {
                    return;
                };
                let auto: Adjustments = Develop::auto_tone(snap.doc.active_image());
                let _: bool = d.params[0].set(auto.get_exposure());
                let _: bool = d.params[1].set(auto.get_contrast());
                let _: bool = d.params[2].set(auto.get_highlights());
                let _: bool = d.params[3].set(auto.get_shadows());
                let _: bool = d.params[4].set(auto.get_whites());
                let _: bool = d.params[5].set(auto.get_blacks());
                let _: bool = d.params[9].set(auto.get_vibrance());
                d.filter(move |image: &Rgba32FImage| Develop::develop(image, &auto));
            }),
            button(i18n::tr(loc, i18n::L_PRO_GRADE), false, move || {
                d.clear_draft();
                d.extras.pro_grade.set(true);
            }),
        ]),
        graph(d),
        title(i18n::tr(loc, i18n::L_LIGHT_HDR)),
    ];
    for (i, (name, _, (a, b), _, _)) in TRACKS.into_iter().enumerate() {
        if i == 6 {
            nodes.push(title(i18n::tr(loc, i18n::L_CHROMA_HDR)));
        }
        if i == 10 {
            nodes.push(title(i18n::tr(loc, i18n::L_PRESENCE_HDR)));
        }
        let lbl: &str = match loc {
            StudioLocale::Zh => name,
            StudioLocale::En => i18n::L_TRACK_EN[i],
        };
        nodes.push(control(lbl, d.params[i], a, b));
    }
    nodes.push(group(vec![
        button(AUTO, false, move || d.filter(Develop::auto_levels)),
        button(BG, false, move || d.filter(Develop::remove_gradient)),
    ]));
    nodes.push(label(PARAMS));
    nodes.push(label(BRACKET_HINT));
    nodes.push(button(EXPOSURE_FUSION, false, move || {
        d.change(|doc: &mut Document| {
            let visible: Vec<&Rgba32FImage> = doc.images();
            if visible.len() < 2 {
                return Err(NEED_TWO.into());
            }
            let result: Rgba32FImage = Develop::exposure_fusion(&visible)?;
            doc.edit(Edit::Add(EXPOSURE_FUSION.into(), result))?;
            Ok(DONE.into())
        });
    }));
    nodes
}

/// Fill the selection from the foreground color toward transparency.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
/// - `bool` - Use distance from the center instead of horizontal position.
fn gradient(d: Desk, radial: bool) {
    let from: [f32; 4] = ink(d);
    let to: [f32; 4] = [from[0], from[1], from[2], 0.0];
    d.edit(if radial {
        Edit::RadialGradient(from, to)
    } else {
        Edit::LinearGradient(from, to)
    });
}

/// Apply a relative linear-light range without reading back screen pixels.
///
/// # Arguments
///
/// - `Desk` - Current editor signals.
/// - `[Signal<f32>; 3]` - Lower bound, upper bound and outer falloff.
/// - `bool` - Multiply by the current selection instead of replacing it.
fn select_luminance(d: Desk, range: [Signal<f32>; 3], intersect: bool) {
    let [low, high, edge]: [f32; 3] = range.map(|s: Signal<f32>| s.get_untracked());
    if low > high {
        d.message(LUMA_ORDER);
        return;
    }
    d.change(move |doc: &mut Document| {
        if intersect && doc.selection().is_none() {
            return Err(LUMA_MISSING.into());
        }
        doc.edit(Edit::Luminosity(low, high, edge, intersect))?;
        let empty: bool = doc
            .selection()
            .is_some_and(|mask: &[f32]| !mask.iter().any(|v: &f32| *v > 0.0));
        let message: &str = if empty {
            LUMA_EMPTY
        } else if intersect {
            LUMA_LIMITED
        } else {
            LUMA_CREATED
        };
        Ok(message.into())
    });
}

/// Choose a light range in a dedicated panel with enough room for narrow windows.
///
/// # Arguments
///
/// - `Desk` - Current editor signals.
/// - `Signal<ToolPanel>` - Active tools page.
///
/// # Returns
///
/// - `Vec<NodeId>` - Range settings and selection actions.
fn luminosity_panel(d: Desk, page: Signal<ToolPanel>) -> Vec<NodeId> {
    let low: Signal<f32> = Signal::new(LUMA_RANGES[2].0);
    let high: Signal<f32> = Signal::new(LUMA_RANGES[2].1);
    let edge: Signal<f32> = Signal::new(0.15);
    let range: [Signal<f32>; 3] = [low, high, edge];
    let presets: Vec<NodeId> = LUMA_PRESETS
        .into_iter()
        .zip(LUMA_RANGES)
        .map(|(name, (start, end)): (&str, (f32, f32))| {
            button(name, false, move || {
                low.set(start);
                high.set(end);
            })
        })
        .collect();
    vec![
        button(LUMA_BACK, false, move || {
            page.set(ToolPanel::Shelf);
        }),
        title(LUMA_TITLE),
        label(LUMA_SOURCE),
        group(presets),
        group(vec![
            button(LUMA_CREATE, true, move || select_luminance(d, range, false)),
            button(LUMA_INTERSECT, false, move || {
                select_luminance(d, range, true)
            }),
        ]),
        control(LUMA_MIN, low, 0.0, 1.0),
        control(LUMA_MAX, high, 0.0, 1.0),
        control(LUMA_EDGE, edge, 0.0, 1.0),
        group(vec![
            button(INVERSE, false, move || d.edit(Edit::InvertSelection)),
            button(DESELECT, false, move || d.edit(Edit::Deselect)),
        ]),
        label(LUMA_HELP),
        label(LUMA_TIP),
    ]
}

/// Store or load a white-reveals layer mask as a single undoable edit.
///
/// # Arguments
///
/// - `Desk` - Current editor signals.
/// - `bool` - Load the mask instead of consuming the selection.
fn exchange_mask(d: Desk, load: bool) {
    d.change(move |doc: &mut Document| {
        if load {
            doc.edit(Edit::LoadMask)?;
            Ok(MASK_LOADED.into())
        } else {
            doc.edit(Edit::RevealSelection)?;
            Ok(MASK_SHOWN.into())
        }
    });
}

/// Parse the shared interactive and batch radius in source pixels.
///
/// # Arguments
///
/// - `&str` - User-supplied integer.
///
/// # Returns
///
/// - `Option<u32>`: Valid radius, or no value outside the supported range.
pub(crate) fn edge_radius(text: &str) -> Option<u32> {
    text.trim()
        .parse::<u32>()
        .ok()
        .filter(|r: &u32| (1..=32).contains(r))
}

/// Apply one edge edit through the document history and rendering worker.
///
/// # Arguments
///
/// - `Desk` - Current editor signals.
/// - `Signal<String>` - Requested radius.
/// - `&'static str` - Localized success message.
/// - `fn(u32) -> Edit` - Edge operation constructor.
fn refine(d: Desk, radius: Signal<String>, status: &'static str, action: fn(u32) -> Edit) {
    let Some(size) = edge_radius(&radius.get_untracked()) else {
        d.message(EDGE_INVALID);
        return;
    };
    d.change(move |doc: &mut Document| {
        if doc.selection().is_none() {
            return Err(EDGE_MISSING.into());
        }
        doc.edit(action(size))
            .map_err(|_: String| EDGE_EMPTY.to_owned())?;
        Ok(format!("{status} · {size} px"))
    });
}

/// Put the radius and the edge commands together on narrow screens.
///
/// # Arguments
///
/// - `Desk` - Current editor signals.
/// - `Signal<ToolPanel>` - Page to restore on return.
///
/// # Returns
///
/// - `Vec<NodeId>`: Radius controls and edge operations.
fn refine_panel(d: Desk, page: Signal<ToolPanel>) -> Vec<NodeId> {
    let radius: Signal<String> = Signal::new(2_u32.to_string());
    let presets: Vec<NodeId> = EDGE_PRESETS
        .into_iter()
        .map(|(name, size): (&str, u32)| {
            button(name, false, move || {
                radius.set(size.to_string());
            })
        })
        .collect();
    vec![
        button(LUMA_BACK, false, move || {
            page.set(ToolPanel::Shelf);
        }),
        label(EDGE_HINT),
        field(radius, EDGE_FIELD),
        group(vec![
            button(EDGE_EXPAND, true, move || {
                refine(d, radius, EDGE_EXPANDED, Edit::ExpandSelection)
            }),
            button(EDGE_CONTRACT, false, move || {
                refine(d, radius, EDGE_CONTRACTED, Edit::ContractSelection)
            }),
            button(EDGE_RIM, false, move || {
                refine(d, radius, EDGE_OUTLINED, Edit::SelectionRim)
            }),
        ]),
        group(vec![
            button(INVERSE, false, move || d.edit(Edit::InvertSelection)),
            button(DESELECT, false, move || d.edit(Edit::Deselect)),
        ]),
        group(presets),
        label(EDGE_HELP),
        label(EDGE_TIP),
    ]
}

/// Commit the current gradient in original image coordinates, not preview pixels.
///
/// # Arguments
///
/// - `Desk` - Current editor signals.
/// - `(u32, u32)` - Fully selected source pixel.
/// - `(u32, u32)` - First zero-weight source pixel.
pub(crate) fn apply_ramp(d: Desk, start: (u32, u32), end: (u32, u32)) {
    if start == end {
        d.message(RAMP_INVALID);
        return;
    }
    let (Some(op), Some(shape)) = (
        d.selection_op.try_get_untracked(),
        d.gradient_shape.try_get_untracked(),
    ) else {
        return;
    };
    d.change(move |doc: &mut Document| {
        if op != SelectionOp::Replace && doc.selection().is_none() {
            return Err(EDGE_MISSING.into());
        }
        doc.edit(Edit::GradientSelection(start, end, shape, op))
            .map_err(|_: String| EDGE_EMPTY.to_owned())?;
        let action: &str = selection_verb(op);
        let name: &str = match shape {
            GradientShape::Linear => RAMP_LINEAR_DONE,
            GradientShape::Radial => RAMP_RADIAL_DONE,
        };
        Ok(format!(
            "{action}{name} · {},{} → {},{}",
            start.0, start.1, end.0, end.1
        ))
    });
}

/// Select a horizontal band or a central disk using the current combination mode.
///
/// # Arguments
///
/// - `Desk` - Current editor signals.
/// - `GradientShape` - A vertical ramp or centered disk.
/// - `bool` - Flip a vertical ramp to select the lower half.
fn ramp_preset(d: Desk, shape: GradientShape, bottom: bool) {
    let Some(snap) = d.shot.try_get_untracked() else {
        return;
    };
    let (width, height): (u32, u32) = snap.doc.active_image().dimensions();
    let mid: (u32, u32) = (width / 2, height / 2);
    let top: (u32, u32) = (mid.0, (height - 1) / 3);
    let low: (u32, u32) = (mid.0, height - 1 - top.1);
    let (a, b): ((u32, u32), (u32, u32)) = match shape {
        GradientShape::Linear if bottom => (low, top),
        GradientShape::Linear => (top, low),
        GradientShape::Radial if height == 1 => (mid, (0, mid.1)),
        GradientShape::Radial => (mid, (mid.0, mid.1 - (width.min(height) / 2).max(1))),
    };
    d.trail.set(Vec::new());
    d.gradient_shape.set(shape);
    apply_ramp(d, a, b);
}

/// Describe the last successful selection operation.
///
/// # Arguments
///
/// - `SelectionOp` - Operation applied to the previous selection.
///
/// # Returns
///
/// - `&'static str` - Localized action verb.
fn selection_verb(op: SelectionOp) -> &'static str {
    match op {
        SelectionOp::Replace => RAMP_NEW,
        SelectionOp::Add => RAMP_ADDED,
        SelectionOp::Intersect => RAMP_INTERSECTED,
        SelectionOp::Subtract => RAMP_SUBTRACTED,
    }
}

/// Show the same combination modes for all sampled and gradient masks.
///
/// # Arguments
///
/// - `Desk` - Current editor signals.
/// - `SelectionOp` - Selected combination.
///
/// # Returns
///
/// - `NodeId` - Operation buttons.
fn selection_actions(d: Desk, op: SelectionOp) -> NodeId {
    let actions: Vec<NodeId> = SELECTION_OPS
        .into_iter()
        .map(|(label, next): (&str, SelectionOp)| {
            button(label, op == next, move || {
                d.trail.set(Vec::new());
                d.selection_op.set(next);
            })
        })
        .collect();
    equal_row(actions)
}

/// Keep the selected operation in sync without resetting other controls.
///
/// # Arguments
///
/// - `Desk` - Current editor signals.
///
/// # Returns
///
/// - `NodeId` - Reactive operation buttons.
fn combination_row(d: Desk) -> NodeId {
    dynamic(move || {
        let Some(op) = d.selection_op.try_get() else {
            return Vec::new();
        };
        vec![selection_actions(d, op)]
    })
}

/// Commit a color selection only after an explicit scope choice.
///
/// # Arguments
///
/// - `Desk` - Current editor signals.
/// - `[Signal<f32>; 2]` - Inclusive tolerance and outer falloff.
/// - `ColorScope` - Global or four-connected search.
fn pick_range(d: Desk, widths: [Signal<f32>; 2], scope: ColorScope) {
    let Some(point) = d.probe.get_untracked() else {
        d.message(RANGE_PICK);
        return;
    };
    let [tolerance, edge]: [f32; 2] = widths.map(|v: Signal<f32>| v.get_untracked());
    let Some(op) = d.selection_op.try_get_untracked() else {
        return;
    };
    d.change(move |doc: &mut Document| {
        if op != SelectionOp::Replace && doc.selection().is_none() {
            return Err(EDGE_MISSING.into());
        }
        if !doc
            .sample_composite(point.0, point.1)
            .is_some_and(|p: [f32; 4]| p[3] > 0.0 && p.iter().all(|v: &f32| v.is_finite()))
        {
            return Err(RANGE_VISIBLE.into());
        }
        doc.edit(Edit::ColorRange(point, tolerance, edge, scope, op))
            .map_err(|_: String| EDGE_EMPTY.to_owned())?;
        let verb: &str = selection_verb(op);
        let name: &str = match scope {
            ColorScope::All => RANGE_ALL_DONE,
            ColorScope::Connected => RANGE_LOCAL_DONE,
        };
        Ok(format!("{verb}{name} · {},{}", point.0, point.1))
    });
}

/// Show the current sample and let users compare separate islands with the wand.
///
/// # Arguments
///
/// - `Desk` - Current editor signals.
///
/// # Returns
///
/// - `Vec<NodeId>` - Scope, operation and color distance controls.
fn color_panel(d: Desk) -> Vec<NodeId> {
    let widths: [Signal<f32>; 2] = RANGE_WIDTHS.map(Signal::new);
    let point: NodeId = dynamic(move || {
        let Some(Some((x, y))) = d.probe.try_get() else {
            return vec![label(RANGE_PICK)];
        };
        let Some(snap) = d.shot.try_get() else {
            return Vec::new();
        };
        let text: String = match snap.doc.sample_composite(x, y) {
            Some([r, g, b, a]) if a > 0.0 => {
                format!("{RANGE_POINT} {x},{y}  ·  {r:.3}  {g:.3}  {b:.3}")
            }
            _ => format!("{RANGE_POINT} {x},{y}  ·  {RANGE_VISIBLE}"),
        };
        vec![label(&text)]
    });
    vec![
        equal_row(vec![
            button(LUMA_BACK, false, move || {
                d.tool_panel.set(ToolPanel::Shelf);
            }),
            button(RANGE_GLOBAL, true, move || {
                pick_range(d, widths, ColorScope::All)
            }),
            button(RANGE_WAND, true, move || {
                pick_range(d, widths, ColorScope::Connected)
            }),
        ]),
        combination_row(d),
        point,
        control(RANGE_TOLERANCE, widths[0], 0.0, 1.0),
        control(RANGE_EDGE, widths[1], 0.0, 1.0),
        equal_row(vec![
            button(RANGE_EXACT, false, move || {
                widths[0].set(0.0);
                widths[1].set(0.0);
            }),
            button(RANGE_DEFAULT, false, move || {
                widths[0].set(RANGE_WIDTHS[0]);
                widths[1].set(RANGE_WIDTHS[1]);
            }),
        ]),
        label(RANGE_HELP),
        label(RANGE_HINT),
    ]
}

/// Keep shape, coverage composition and instant presets above the narrow-screen fold.
///
/// # Arguments
///
/// - `Desk` - Current editor signals.
///
/// # Returns
///
/// - `Vec<NodeId>` - Interactive soft-selection controls.
fn gradient_panel(d: Desk) -> Vec<NodeId> {
    let choices: NodeId = dynamic(move || {
        let (Some(shape), Some(op)) = (d.gradient_shape.try_get(), d.selection_op.try_get()) else {
            return Vec::new();
        };
        let shapes: Vec<NodeId> = RAMP_SHAPES
            .into_iter()
            .map(|(label, kind): (&str, GradientShape)| {
                button(label, shape == kind, move || {
                    d.trail.set(Vec::new());
                    d.gradient_shape.set(kind);
                })
            })
            .collect();
        vec![group(shapes), selection_actions(d, op)]
    });
    vec![
        button(LUMA_BACK, false, move || {
            d.trail.set(Vec::new());
            d.tool_panel.set(ToolPanel::Shelf);
        }),
        choices,
        equal_row(vec![
            button(RAMP_TOP, false, move || {
                ramp_preset(d, GradientShape::Linear, false)
            }),
            button(RAMP_BOTTOM, false, move || {
                ramp_preset(d, GradientShape::Linear, true)
            }),
            button(RAMP_CENTER, false, move || {
                ramp_preset(d, GradientShape::Radial, false)
            }),
        ]),
        label(RAMP_HELP),
        label(RAMP_PRESETS),
        group(vec![
            button(INVERSE, false, move || d.edit(Edit::InvertSelection)),
            button(DESELECT, false, move || d.edit(Edit::Deselect)),
        ]),
        label(LUMA_HELP),
        label(LUMA_TIP),
    ]
}

/// Keep a stamp parameter and its slider on one line, even on a phone.
///
/// # Arguments
///
/// - `&str` - Parameter caption.
/// - `Signal<f32>` - Live value.
/// - `f32` - Minimum accepted value.
/// - `f32` - Maximum accepted value.
///
/// # Returns
///
/// - `NodeId` - Caption and slider with the standard numerical readout.
fn stamp_setting(name: &str, value: Signal<f32>, low: f32, high: f32) -> NodeId {
    let text: NodeId = label(name);
    let slider: NodeId = EuvSlider::new(value, low, high, theme()).mount();
    let caption: Style = style! {
        Width::Size(Length::Number(72.0))
        Flex::Shrink(FlexFactor::Number(0.0))
    };
    let track: Style = style! {
        Flex::Grow(FlexFactor::One)
        Flex::Basis(Length::Number(0.0))
        Width::Min(Length::Number(0.0))
        Flex::AlignItems(AlignItems::Stretch)
    };
    let left: NodeId = view! { column { style:caption {text} } };
    let right: NodeId = view! { column { style:track {slider} } };
    row(vec![left, right])
}

/// Mount the clone stamp without changing the current image or its history.
///
/// # Arguments
///
/// - `Desk` - Live editor controls.
///
/// # Returns
///
/// - `Vec<NodeId>` - Controls for source, footprint and blending.
fn stamp_panel(d: Desk) -> Vec<NodeId> {
    let anchor: NodeId =
        Context::current().reactive_text(label_style(13.0, Color::hex(0x76ddcd)), move || match d
            .stamp_origin
            .get()
        {
            None => STAMP_PICK.to_owned(),
            Some((x, y)) => format!("{STAMP_POINT}   X {x}    Y {y}"),
        });
    vec![
        equal_row(vec![
            button(LUMA_BACK, false, move || {
                d.trail.set(Vec::new());
                d.stamp_origin.set_if_changed(None);
                d.tool_panel.set(ToolPanel::Shelf);
                d.message(DONE);
            }),
            button(STAMP_RESET, true, move || {
                d.trail.set(Vec::new());
                d.stamp_origin.set_if_changed(None);
                d.message(STAMP_PICK);
            }),
        ]),
        anchor,
        stamp_setting(RADIUS, d.radius, 1.0, 250.0),
        stamp_setting(STAMP_HARDNESS, d.stamp_hardness, 0.0, 1.0),
        stamp_setting(OPACITY, d.amount, 0.01, 1.0),
        label(STAMP_HELP),
    ]
}

/// Expose brush, text, selection and geometry settings.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
/// - `Signal<ToolPanel>` - Open the selection subpanels.
///
/// # Returns
///
/// - `Vec<NodeId>`: Tool controls.
fn tools(d: Desk, page: Signal<ToolPanel>) -> Vec<NodeId> {
    let chooser: NodeId = dynamic(move || {
        choice_rows(BRUSHES.split_whitespace(), d.tool.get(), move |i: usize| {
            d.tool.set(i);
            d.trail.set(Vec::new());
        })
    });
    let feather: Signal<f32> = Signal::new(8.0);
    let color: NodeId = view! { EuvColorPicker{value:d.color tokens:theme()} };
    vec![
        equal_row(vec![
            button(LUMA_PANEL, false, move || {
                page.set(ToolPanel::Luminosity);
            }),
            button(RAMP_PANEL, false, move || {
                d.trail.set(Vec::new());
                d.gradient_shape.set(GradientShape::Linear);
                d.selection_op.set(SelectionOp::Replace);
                d.tool.set(0);
                page.set(ToolPanel::Gradient);
            }),
            button(EDGE_PANEL, false, move || {
                page.set(ToolPanel::Refine);
            }),
            button(STAMP_PANEL, false, move || {
                d.trail.set(Vec::new());
                d.stamp_origin.set_if_changed(None);
                d.tool.set(0);
                page.set(ToolPanel::Stamp);
                d.message(STAMP_PICK);
            }),
        ]),
        chooser,
        button(RANGE_PANEL, false, move || {
            d.trail.set(Vec::new());
            d.selection_op.set(SelectionOp::Replace);
            d.tool.set(0);
            page.set(ToolPanel::ColorRange);
        }),
        label(TOOLS_HELP),
        control(RADIUS, d.radius, 1.0, 250.0),
        control(OPACITY, d.amount, 0.01, 1.0),
        color,
        field(d.label, TEXT_HINT),
        title(SELECT_LABEL),
        control(FEATHER_PX, feather, 0.5, 64.0),
        button(FEATHER, false, move || {
            d.edit(Edit::Feather(feather.get_untracked()))
        }),
        label(GRADIENT_HINT),
        group(vec![
            button(GRADIENT_LINEAR, false, move || gradient(d, false)),
            button(GRADIENT_RADIAL, false, move || gradient(d, true)),
        ]),
        group(vec![
            button(FILL, false, move || d.edit(Edit::Fill(ink(d)))),
            button(INVERSE, false, move || d.edit(Edit::InvertSelection)),
            button(DESELECT, false, move || d.edit(Edit::Deselect)),
        ]),
        group(vec![
            button(ROTATE, false, move || d.edit(Edit::Rotate)),
            button(FLIPX, false, move || d.edit(Edit::FlipX)),
            button(FLIPY, false, move || d.edit(Edit::FlipY)),
        ]),
        button(TRIM, false, move || trim_layer(d)),
        label(TRIM_NOTE),
        button(pro_panels::PRO_TOOLS_BTN, false, move || {
            d.extras.pro_tools.set(true);
        }),
    ]
}

/// Load the active layer's stored coverage, leaving display settings alone.
///
/// # Arguments
///
/// - `Desk` - Current editor signals.
/// - `SelectionSource` - Original alpha or the white-reveals mask.
fn load_channel(d: Desk, source: SelectionSource) {
    let Some(op) = d.selection_op.try_get_untracked() else {
        return;
    };
    d.change(move |doc: &mut Document| {
        if source == SelectionSource::Mask && doc.layers()[doc.active()].mask().is_none() {
            return Err(CHANNEL_MISSING.into());
        }
        if op != SelectionOp::Replace && doc.selection().is_none() {
            return Err(EDGE_MISSING.into());
        }
        doc.edit(Edit::LayerSelection(source, op))
            .map_err(|_: String| EDGE_EMPTY.to_owned())?;
        let name: &str = match source {
            SelectionSource::Alpha => CHANNEL_ALPHA_DONE,
            SelectionSource::Mask => CHANNEL_MASK_DONE,
        };
        Ok(format!("{}{name}", selection_verb(op)))
    });
}

/// Keep both channel choices and all operations above the fold.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
/// - `Signal<bool>` - Return to the current layer list.
///
/// # Returns
///
/// - `Vec<NodeId>` - Channel controls with an active-layer label.
fn layer_channels(d: Desk, channels: Signal<bool>) -> Vec<NodeId> {
    let current: NodeId = dynamic(move || {
        let Some(shot) = d.shot.try_get() else {
            return Vec::new();
        };
        let active: usize = shot.doc.active();
        let name: String = shot.doc.layers()[active]
            .get_name_ref()
            .chars()
            .take(18)
            .collect();
        vec![title(&format!("{:02}  ·  {name}", active + 1))]
    });
    vec![
        equal_row(vec![
            button(CHANNEL_BACK, false, move || {
                channels.set(false);
            }),
            button(CHANNEL_ALPHA, true, move || {
                load_channel(d, SelectionSource::Alpha)
            }),
            button(CHANNEL_MASK, true, move || {
                load_channel(d, SelectionSource::Mask)
            }),
        ]),
        combination_row(d),
        current,
        label(CHANNEL_ALPHA_HINT),
        label(CHANNEL_MASK_HINT),
    ]
}

/// Build a reactive layer list with blending and mask controls.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
/// - `Signal<bool>` - Open the layer selection controls.
///
/// # Returns
///
/// - `Vec<NodeId>`: Layer controls.
fn layers(d: Desk, channels: Signal<bool>) -> Vec<NodeId> {
    let list: NodeId = dynamic(move || {
        let Some(shot) = d.shot.try_get() else {
            return Vec::new();
        };
        let loc: StudioLocale = d.extras.locale.get();
        let active: usize = shot.doc.active();
        let layer: &Layer = &shot.doc.layers()[active];
        let opacity: Signal<f32> = Signal::new(layer.get_opacity());
        let selected: bool = shot.doc.selection().is_some();
        let mask_section: NodeId = if layer.mask().is_some() {
            let enabled: bool = layer.get_mask_enabled();
            let actions: Vec<NodeId> = vec![
                button(
                    i18n::tr(
                        loc,
                        if enabled {
                            i18n::L_LYR_MASK_OFF
                        } else {
                            i18n::L_LYR_MASK_ON
                        },
                    ),
                    false,
                    move || d.edit(Edit::ToggleMask),
                ),
                button(i18n::tr(loc, i18n::L_LYR_MASK_INV), false, move || {
                    d.edit(Edit::ReverseMask)
                }),
                button(i18n::tr(loc, i18n::L_LYR_MASK_DEL), false, move || {
                    d.edit(Edit::RemoveMask)
                }),
            ];
            let mut block: Vec<NodeId> = vec![group(actions)];
            let mut extra: Vec<NodeId> = Vec::new();
            if selected {
                extra.push(button(
                    i18n::tr(loc, i18n::L_LYR_MASK_REP),
                    false,
                    move || d.edit(Edit::LayerMask),
                ));
            }
            if enabled {
                extra.push(button(
                    i18n::tr(loc, i18n::L_LYR_MASK_APPLY),
                    false,
                    move || d.edit(Edit::ApplyMask),
                ));
            }
            if !extra.is_empty() {
                block.push(group(extra));
            }
            let mut transfer: Vec<NodeId> = vec![button(
                i18n::tr(loc, i18n::L_LYR_MASK_TO_SEL),
                false,
                move || exchange_mask(d, true),
            )];
            if selected {
                transfer.push(button(
                    i18n::tr(loc, i18n::L_LYR_MASK_SHOW_REP),
                    false,
                    move || exchange_mask(d, false),
                ));
            }
            block.push(group(transfer));
            block.push(label(i18n::tr(
                loc,
                if enabled {
                    i18n::L_LYR_MASK_GUIDE
                } else {
                    i18n::L_LYR_MASK_HIDDEN
                },
            )));
            stack_panel(block)
        } else if selected {
            stack_panel(vec![
                group(vec![
                    button(i18n::tr(loc, i18n::L_LYR_MASK_SHOW), true, move || {
                        exchange_mask(d, false)
                    }),
                    button(i18n::tr(loc, i18n::L_LYR_MASK_BTN), false, move || {
                        d.edit(Edit::LayerMask)
                    }),
                ]),
                label(i18n::tr(loc, i18n::L_LYR_MASK_SEL_HINT)),
            ])
        } else {
            stack_panel(vec![
                button(i18n::tr(loc, i18n::L_LYR_MASK_WHITE), false, move || {
                    d.edit(Edit::LayerMask)
                }),
                label(i18n::tr(loc, i18n::L_LYR_MASK_GUIDE)),
            ])
        };
        let choices: [Blend; 12] = [
            Blend::Normal,
            Blend::Multiply,
            Blend::Screen,
            Blend::Overlay,
            Blend::Lighten,
            Blend::Darken,
            Blend::Difference,
            Blend::ColorDodge,
            Blend::ColorBurn,
            Blend::SoftLight,
            Blend::HardLight,
            Blend::Exclusion,
        ];
        let blend_buttons: Vec<NodeId> = SURFACES
            .split_whitespace()
            .enumerate()
            .zip(choices)
            .map(|((idx, zh_lbl), mode): ((usize, &str), Blend)| {
                let caption: &str = match loc {
                    StudioLocale::Zh => zh_lbl,
                    StudioLocale::En => i18n::L_SURFACES_EN[idx],
                };
                button(caption, mode == layer.get_blend(), move || {
                    d.edit(Edit::Blend(mode))
                })
            })
            .collect();
        let modes: NodeId = stack_panel(
            blend_buttons
                .chunks(3)
                .map(|r: &[NodeId]| group(r.to_vec()))
                .collect(),
        );
        let mut nodes: Vec<NodeId> = vec![
            equal_row(vec![
                button(i18n::tr(loc, i18n::L_LYR_CHANNEL), false, move || {
                    d.selection_op.set(SelectionOp::Replace);
                    channels.set(true);
                }),
                button(i18n::tr(loc, i18n::L_LYR_ADD), true, move || {
                    d.change(|doc: &mut Document| {
                        let (w, h): (u32, u32) = doc.active_image().dimensions();
                        doc.edit(Edit::Add(LAYER_NAME.into(), Rgba32FImage::new(w, h)))?;
                        Ok(DONE.into())
                    })
                }),
                button(i18n::tr(loc, i18n::L_LYR_CLONE), false, move || {
                    d.edit(Edit::Duplicate)
                }),
                button(i18n::tr(loc, i18n::L_LYR_DEL), false, move || {
                    d.edit(Edit::Delete)
                }),
            ]),
            group(vec![
                button(i18n::tr(loc, i18n::L_LYR_UP), false, move || {
                    d.edit(Edit::Up)
                }),
                button(i18n::tr(loc, i18n::L_LYR_DOWN), false, move || {
                    d.edit(Edit::Down)
                }),
                button(i18n::tr(loc, i18n::L_LYR_VIS), false, move || {
                    d.edit(Edit::Toggle)
                }),
                button(
                    i18n::tr(loc, i18n::L_LYR_CLIP),
                    layer.get_clipped(),
                    move || d.edit(Edit::ToggleClipping),
                ),
            ]),
            title(i18n::tr(loc, i18n::L_LYR_MASK_TITLE)),
            mask_section,
            control(i18n::tr(loc, i18n::L_LYR_OPACITY), opacity, 0.0, 1.0),
            button(i18n::tr(loc, i18n::L_GRADE_APPLY), false, move || {
                d.edit(Edit::Opacity(opacity.get_untracked()))
            }),
            title(i18n::tr(loc, i18n::L_LYR_BLENDING)),
            modes,
            stack_panel(pro_panels::pro_layer_extras(d, &shot.doc, layer)),
            button(i18n::tr(loc, i18n::L_LYR_MERGE), false, move || {
                d.edit(Edit::MergeDown)
            }),
            group(vec![
                button(i18n::tr(loc, i18n::L_ADD_LAYER), false, move || {
                    open_dialog(d, 1)
                }),
                button(i18n::tr(loc, i18n::L_LYR_FLATTEN), false, move || {
                    d.edit(Edit::Flatten)
                }),
            ]),
            field(d.label, i18n::tr(loc, i18n::L_LYR_TEXT_HINT)),
            button(i18n::tr(loc, i18n::L_LYR_RENAME), false, move || {
                d.edit(Edit::Rename(d.label.get_untracked()))
            }),
            title(i18n::tr(loc, i18n::L_LYR_HINT)),
        ];
        if shot.doc.layers().len() > 1 {
            nodes.insert(
                2,
                group(vec![
                    button(i18n::tr(loc, i18n::L_LYR_SOLO), false, move || {
                        isolate_layer(d, true)
                    }),
                    button(i18n::tr(loc, i18n::L_LYR_OTHERS), false, move || {
                        isolate_layer(d, false)
                    }),
                ]),
            );
        }
        for (i, entry) in shot.doc.layers().iter().enumerate().rev() {
            let short: String = entry.get_name_ref().chars().take(18).collect();
            let text: String = format!(
                "{}   {:02}    {}    {:.0}%",
                if entry.get_visible() { '●' } else { '○' },
                i + 1,
                short,
                entry.get_opacity() * 100.0
            );
            nodes.push(button(&text, i == active, move || d.edit(Edit::Select(i))));
        }
        nodes
    });
    vec![list]
}

/// Send the requested point-source operation to the normal edit pipeline.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
/// - `[Signal<f32>; 3]` - Threshold, radius and feather width.
/// - `StarScope` - Selection operation to apply.
fn use_stars(d: Desk, controls: [Signal<f32>; 3], mode: StarScope) {
    let settings: [f32; 3] = controls.map(|v: Signal<f32>| v.get_untracked());
    d.change(move |doc: &mut Document| {
        let count: usize = stellar_selection(doc, settings, mode)?;
        let action: &str = match mode {
            StarScope::Select => STELLAR_SELECTED,
            StarScope::Protect => STELLAR_PROTECTED,
            StarScope::Intersect => STELLAR_INTERSECTED,
            StarScope::Exclude => STELLAR_EXCLUDED,
        };
        Ok(format!("{action} · {count} {STELLAR_TOTAL}"))
    });
}

/// Offer independent star and background selections above the fold.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
/// - `Signal<bool>` - Show this mode rather than the registration controls.
///
/// # Returns
///
/// - `Vec<NodeId>` - Star selection controls.
fn stellar_panel(d: Desk, open: Signal<bool>) -> Vec<NodeId> {
    let values: [Signal<f32>; 3] = [Signal::new(5.0), Signal::new(3.0), Signal::new(2.0)];
    vec![
        button(STELLAR_BACK, false, move || {
            open.set(false);
        }),
        title(STELLAR_TITLE),
        label(STELLAR_BASE),
        group(vec![
            button(STELLAR_PICK, true, move || {
                use_stars(d, values, StarScope::Select)
            }),
            button(STELLAR_SKY, false, move || {
                use_stars(d, values, StarScope::Protect)
            }),
        ]),
        group(vec![
            button(STELLAR_KEEP, false, move || {
                use_stars(d, values, StarScope::Intersect)
            }),
            button(STELLAR_MINUS, false, move || {
                use_stars(d, values, StarScope::Exclude)
            }),
        ]),
        control(STELLAR_NOISE, values[0], 2.0, 12.0),
        control(STELLAR_RADIUS, values[1], 1.0, 12.0),
        control(STELLAR_EDGE, values[2], 0.0, 12.0),
        button(DESELECT, false, move || d.edit(Edit::Deselect)),
        label(STELLAR_HELP),
        label(STELLAR_GUIDE),
        label(LUMA_TIP),
    ]
}

/// Nudge one channel without allowing a previously submitted preview to overwrite the change.
///
/// # Arguments
///
/// - `Desk` - Active session.
/// - `usize` - Red or blue base index in the offset vector.
/// - `Signal<usize>` - Selected step length.
/// - `[&str; 4]` - Left, right, up and down labels.
///
/// # Returns
///
/// - `NodeId` - Four equal-width movement buttons.
fn rgb_nudge(d: Desk, base: usize, step: Signal<usize>, names: [&str; 4]) -> NodeId {
    let buttons: Vec<NodeId> = names
        .into_iter()
        .enumerate()
        .map(|(index, name): (usize, &str)| {
            button(name, false, move || {
                let delta: f32 = RGB_DELTA[step.get_untracked()];
                let mut values: [f32; 4] = d.rgb_offsets.get_untracked();
                let slot: usize = base + index / 2;
                let moved: f32 = values[slot] + if index % 2 == 0 { -delta } else { delta };
                values[slot] = moved.clamp(-16.0, 16.0);
                if values[slot].abs() < 0.000001 {
                    values[slot] = 0.0;
                }
                d.discard_preview();
                d.rgb_offsets.set_if_changed(values);
                d.message(RGB_GUIDE);
            })
        })
        .collect();
    equal_row(buttons)
}

/// Connect the green-reference measurement, manual offsets and single-step commit.
///
/// # Arguments
///
/// - `Desk` - Live editor session.
///
/// # Returns
///
/// - `Vec<NodeId>` - Astronomy subpanel with source-pixel readouts.
fn rgb_panel(d: Desk) -> Vec<NodeId> {
    let step: Signal<usize> = Signal::new(1);
    let mut readings: Vec<NodeId> = Vec::with_capacity(8);
    for (index, name) in RGB_LABELS.into_iter().enumerate() {
        readings.push(label(name));
        readings.push(
            Context::current().reactive_text(label_style(12.0, Color::hex(0x76ddcd)), move || {
                format!("{:+.2}", d.rgb_offsets.get()[index])
            }),
        );
    }
    vec![
        equal_row(vec![
            button(STELLAR_BACK, false, move || {
                d.discard_preview();
                d.rgb_offsets.set_if_changed([0.0; 4]);
                d.rgb_panel.set(false);
                d.message(DONE);
            }),
            button(RGB_MEASURE, true, move || d.preview_rgb(true)),
            button(RGB_CLEAR, false, move || {
                d.discard_preview();
                d.rgb_offsets.set_if_changed([0.0; 4]);
                d.message(DONE);
            }),
        ]),
        row(readings),
        equal_row(vec![
            button(RGB_TRY, false, move || d.preview_rgb(false)),
            button(RGB_CANCEL, false, move || {
                d.discard_preview();
                d.message(DONE);
            }),
            button(RGB_APPLY, true, move || {
                let values: [f32; 4] = d.rgb_offsets.get_untracked();
                if values == [0.0; 4] {
                    d.message(RGB_IDLE);
                } else {
                    d.change(move |doc: &mut Document| {
                        let (_, changed): ([f32; 4], bool) = align_channels(doc, Some(values))?;
                        if changed {
                            Ok(RGB_COMMITTED.into())
                        } else {
                            Err(RGB_UNCHANGED.into())
                        }
                    });
                }
            }),
        ]),
        tabs(&RGB_STEPS, step),
        rgb_nudge(d, 0, step, RGB_RED),
        rgb_nudge(d, 2, step, RGB_BLUE),
        label(RGB_GUIDE),
        label(RGB_HINT),
    ]
}

/// Present a bounded page of input measurements without keeping source pixels alive.
///
/// # Arguments
///
/// - `Desk` - Active session with a transient cross-page frame selection.
/// - `&StackReport` - Immutable diagnostics from the committed result.
/// - `usize` - Zero-based page.
///
/// # Returns
///
/// - `Vec<NodeId>` - Navigation and visible frame records.
fn stack_results(d: Desk, report: &StackReport, page: usize) -> Vec<NodeId> {
    let current: Signal<Option<usize>> = d.stack_page;
    let picks: Option<Vec<bool>> = d.stack_picks.get();
    let inspecting: Option<usize> = d
        .stack_view
        .get()
        .map(|(layer, _): (usize, ImageBuffer)| layer);
    let registered: bool = report.options.get_registration() != Registration::None;
    let count: usize = report.frames.len();
    let pages: usize = count.div_ceil(ROWS_PER_PAGE);
    let first: usize = page * ROWS_PER_PAGE;
    let mut actions: Vec<NodeId> = vec![button(STELLAR_BACK, false, move || {
        d.clear_source();
        d.stack_picks.set_if_changed(None);
        current.set(None);
    })];
    if pages > 1 {
        actions.extend([
            button(PREVIOUS_STACK, false, move || {
                d.clear_source();
                current.set_if_changed(Some(page.saturating_sub(1)));
            }),
            button(NEXT_STACK, false, move || {
                d.clear_source();
                current.set_if_changed(Some((page + 1).min(pages - 1)));
            }),
        ]);
    }
    let mut nodes: Vec<NodeId> = vec![group(actions)];
    let number: NodeId = label(&format!("{} / {pages}", page + 1));
    let export: NodeId = button(SAVE_REPORT, false, move || save_as(d, STACK_CSV_EXT));
    if let Some(selected) = &picks {
        let chosen: usize = selected.iter().filter(|&&on: &&bool| on).count();
        nodes.extend([
            row(vec![
                title(&format!("待合成 {chosen} / {count} 帧")),
                spacer(),
                number,
                export,
            ]),
            equal_row(vec![
                button(APPLY_PICKS, true, move || d.restack()),
                button(CANCEL_PICKS, false, move || {
                    d.clear_source();
                    d.stack_picks.set(None);
                }),
            ]),
            if selected.iter().copied().eq(report.committed_picks()) {
                label(PICK_HINT)
            } else {
                label(&format!(
                    "CSV 记录上次合成 · 入选 {} / {count} 帧",
                    report.get_used()
                ))
            },
        ]);
    } else {
        let omitted: &str = if report.manual { EXCLUDED } else { DROPPED };
        nodes.extend([
            row(vec![
                title(STACK_REPORT),
                number,
                spacer(),
                button(MANUAL_PICKS, false, move || {
                    if let Some(shot) = d.shot.try_get_untracked()
                        && let Some(stack) = &shot.stack
                    {
                        d.stack_picks.set(Some(stack.committed_picks().collect()));
                    }
                }),
                export,
            ]),
            title(&format!(
                "入选 {} / {count}    {omitted} {}    空白 {}",
                report.used,
                count - report.used - report.blank,
                report.blank
            )),
            label(&format!(
                "{}  ·  配准：{}",
                report.method.0, report.registration.0
            )),
            label(match report.scope {
                StackScope::FullFrame => STACK_FULL_SCOPE,
                StackScope::OriginalSelection => STACK_SELECTION_SCOPE,
            }),
            label(QUALITY_NOTE),
        ]);
        if registered {
            nodes.push(label(OFFSET_NOTE));
        }
    }
    for (i, frame) in report
        .frames
        .iter()
        .enumerate()
        .skip(first)
        .take(ROWS_PER_PAGE)
    {
        let reference: bool = registered && i == 0;
        if let Some(selected) = &picks {
            let layer: usize = frame.layer;
            let tag: &str = if reference { "参考帧 · " } else { "" };
            nodes.push(title(&format!("#{layer}  {tag}{}", frame.name)));
            let proof: NodeId = if inspecting == Some(layer) {
                button(SHOW_COMPOSITE, true, move || d.clear_source())
            } else {
                button(&format!("查看 #{layer}"), false, move || {
                    d.inspect_source(layer)
                })
            };
            if frame.decision == FrameDecision::Blank {
                nodes.push(row(vec![proof, spacer(), label(NO_DETAIL)]));
            } else {
                let on: bool = selected[i];
                let (action, status): (&str, &str) = if on {
                    ("移除", "已选")
                } else {
                    ("加入", "未选")
                };
                let switch: NodeId = button(&format!("{action} #{layer}"), on, move || {
                    if !d.busy.get_untracked() {
                        d.stack_picks.update(|choices: &mut Option<Vec<bool>>| {
                            let Some(item) =
                                choices.as_mut().and_then(|v: &mut Vec<bool>| v.get_mut(i))
                            else {
                                return false;
                            };
                            *item = !*item;
                            true
                        });
                    }
                });
                nodes.push(row(vec![
                    switch,
                    proof,
                    spacer(),
                    label(&format!("{status} · {:.1}%", frame.quality * 100.0)),
                ]));
            }
            continue;
        }
        nodes.push(title(&format!("#{}  {}", frame.layer, frame.name)));
        let state: &str = match frame.decision {
            FrameDecision::Excluded => EXCLUDED,
            FrameDecision::Used => KEPT,
            FrameDecision::BelowCut => DROPPED,
            FrameDecision::Blank => NO_DETAIL,
        };
        if frame.decision == FrameDecision::Blank {
            nodes.push(label(state));
            continue;
        }
        let quality: String = format!("{:.1}%", frame.quality * 100.0);
        if reference {
            nodes.push(row(vec![
                label(&format!("{REFERENCE} · {state}")),
                spacer(),
                label(&quality),
            ]));
        } else {
            nodes.push(label(&format!("{state} · {quality}")));
            if registered {
                let offset: Offset = frame.offset;
                nodes.push(label(&format!(
                    "X {:+.2}   Y {:+.2} px",
                    offset.get_dx(),
                    offset.get_dy()
                )));
                if offset.get_rotation() != 0.0 {
                    nodes.push(label(&format!(
                        "旋转 {:+.3}°",
                        offset.get_rotation().to_degrees()
                    )));
                }
            }
        }
    }
    nodes
}

/// Connect registration, quality selection, integration and calibration controls.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
/// - `Signal<bool>` - Toggle point-source selection.
///
/// # Returns
///
/// - `Vec<NodeId>`: Astronomy controls.
fn astro(d: Desk, stellar: Signal<bool>) -> Vec<NodeId> {
    let expanded: Signal<bool> = Signal::new(false);
    let range: NodeId = dynamic(move || {
        if !expanded.get() {
            return Vec::new();
        }
        vec![
            label(SER_HELP),
            label(SER_START),
            field(d.ser_start, SER_START),
            label(SER_END),
            field(d.ser_end, SER_END),
            label(SER_ORDER),
            tabs(&[SER_LEGACY, SER_STANDARD], d.ser_order),
            button(SER_OPEN, true, move || open_ser(d)),
        ]
    });
    let strength: Signal<f32> = Signal::new(0.45);
    let cutoff: Signal<f32> = Signal::new(0.12);
    let masters: NodeId = dynamic(move || {
        let picks: Vec<NodeId> = FLATS
            .split_whitespace()
            .enumerate()
            .map(|(i, name): (usize, &str)| {
                button(name, d.masters[i].get().is_some(), move || {
                    open_dialog(d, 2 + i)
                })
            })
            .collect();
        vec![group(picks)]
    });
    vec![
        dynamic(move || {
            if d.shot
                .try_get()
                .is_some_and(|snap: Arc<Snapshot>| snap.stack.is_some())
            {
                vec![button(STACK_REPORT, true, move || {
                    d.stack_page.set(Some(0));
                })]
            } else {
                vec![title(MODE)]
            }
        }),
        label(STAR_LABEL),
        group(vec![
            button(OPEN_FILE, false, move || open_dialog(d, 0)),
            button(NEW_INPUT, false, move || open_dialog(d, 1)),
        ]),
        equal_row(vec![
            button(SER_PANEL, false, move || {
                expanded.set(!expanded.get_untracked());
            }),
            button(STELLAR_PANEL, false, move || {
                stellar.set(true);
            }),
            button(RGB_PANEL, false, move || {
                d.discard_preview();
                d.rgb_panel.set(true);
            }),
        ]),
        range,
        tabs(
            &ALIGNMENTS.map(|entry: (&str, &str, Registration)| entry.0),
            d.reg,
        ),
        group(vec![
            button(REGISTER, false, move || d.integrate(Integration::AlignOnly)),
            button(TRIM, false, move || trim_layer(d)),
        ]),
        label(TRIM_NOTE),
        title(SELECTION_SETTINGS),
        control(KEEP, d.keep, 0.01, 1.0),
        dynamic(move || {
            let active: usize = d.combine.get();
            let btns: Vec<NodeId> = INTEGRATORS
                .into_iter()
                .enumerate()
                .map(|(i, (lbl, _, _)): (usize, (&str, &str, Combine))| {
                    button(lbl, active == i, move || {
                        let _: bool = d.combine.set_if_changed(i);
                    })
                })
                .collect();
            vec![
                equal_row(btns[0..3].to_vec()),
                equal_row(btns[3..5].to_vec()),
            ]
        }),
        label(TRAIL_HINT),
        EuvCheckbox::new(d.local, LOCAL.to_string(), theme()).mount(),
        dynamic(move || {
            let mut actions: Vec<NodeId> = vec![button(STACK, true, move || {
                d.integrate(Integration::Quality)
            })];
            if d.shot
                .try_get()
                .is_some_and(|shot: Arc<Snapshot>| shot.doc.selection().is_some())
            {
                actions.extend([
                    button(STACK_SELECTION, true, move || {
                        d.integrate(Integration::Selection)
                    }),
                    label(STACK_SELECTION_HINT),
                ]);
            }
            actions
        }),
        title(MASTERS),
        label(CAL_NOTE),
        masters,
        group(vec![
            button(CALIBRATE, false, move || {
                let [dark, flat, bias]: [Option<Arc<Rgba32FImage>>; 3] = d
                    .masters
                    .map(|m: Signal<Option<Arc<Rgba32FImage>>>| m.get_untracked());
                d.change(move |doc: &mut Document| {
                    let image: Rgba32FImage = Develop::calibrate(
                        doc.active_image(),
                        dark.as_deref(),
                        flat.as_deref(),
                        bias.as_deref(),
                    )?;
                    doc.edit(Edit::Filter(image))?;
                    Ok(DONE.into())
                });
            }),
            button(CLEAR, false, move || {
                for m in d.masters {
                    m.set(None);
                }
            }),
        ]),
        button(BG, false, move || d.filter(Develop::remove_gradient)),
        control(REDUCTION, strength, 0.0, 1.0),
        control(STAR_THRESHOLD, cutoff, 0.0, 1.0),
        button(REDUCE_STARS, false, move || {
            let amount: f32 = strength.get_untracked();
            let threshold: f32 = cutoff.get_untracked();
            d.filter(move |image: &Rgba32FImage| Develop::reduce_stars(image, amount, threshold));
        }),
        title(PRO_COMBINERS_TITLE),
        dynamic(move || {
            let active: usize = d.combine.get();
            let btns: Vec<NodeId> = pro_panels::PRO_EXTRA_COMBINERS
                .into_iter()
                .enumerate()
                .map(|(i, (lbl, _)): (usize, (&str, Combine))| {
                    let target: usize = INTEGRATORS.len() + i;
                    button(lbl, active == target, move || {
                        d.combine.set_if_changed(target);
                    })
                })
                .collect();
            vec![
                equal_row(btns[0..2].to_vec()),
                equal_row(btns[2..4].to_vec()),
            ]
        }),
        tabs(&pro_panels::PRO_SKY_NORMS, d.extras.sky_norm),
        tabs(&pro_panels::PRO_RESAMPLERS, d.extras.resample),
        button(
            i18n::tr(d.extras.locale.get(), i18n::L_PRO_ASTRO_BTN),
            false,
            move || {
                d.extras.pro_astro.set(true);
            },
        ),
    ]
}

/// Load a complete six-scale profile, including the classic RGB threshold.
///
/// # Arguments
///
/// - `Desk` - Inspector signals.
/// - `[f32; 6]` - Detail gains from fine to coarse.
/// - `[f32; 6]` - Luminance denoising multipliers in robust sigma units.
/// - `f32` - Local extrema protection.
/// - `f32` - Legacy RGB threshold.
fn wave_preset(d: Desk, gains: [f32; 6], noise: [f32; 6], guard: f32, cut: f32) {
    for (signal, value) in d
        .gains
        .into_iter()
        .zip(gains)
        .chain(d.wave_noise.into_iter().zip(noise))
    {
        signal.set_if_changed(value);
    }
    d.wave_guard.set_if_changed(guard);
    d.threshold.set_if_changed(cut);
    d.discard_preview();
    d.message(DONE);
}

/// Place trial and commit above the sliders so they remain reachable on phones.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
///
/// # Returns
///
/// - `Vec<NodeId>` - Six-scale sharpening controls.
fn detail(d: Desk) -> Vec<NodeId> {
    let bank: Signal<usize> = Signal::new(0);
    let settings: NodeId = dynamic(move || {
        let mode: usize = d.wave_mode.get();
        let luma: bool = mode == 0 || mode == 2;
        let mut nodes: Vec<NodeId> = if luma {
            vec![
                control(WAVE_GUARD, d.wave_guard, 0.0, 1.0),
                label(WAVE_HELP),
                tabs(&[WAVE_GAINS, WAVE_NOISE], bank),
            ]
        } else {
            vec![control(THRESHOLD, d.threshold, 0.0, 0.04)]
        };
        if luma && bank.get() == 1 {
            nodes.push(label(WAVE_SIGMA_HELP));
            for (name, amount) in WAVE_SIGMA.into_iter().zip(d.wave_noise) {
                nodes.push(control(name, amount, 0.0, 5.0));
            }
        } else {
            nodes.push(label(WAVE_FINE_HELP));
            for (name, gain) in WAVES.split_whitespace().zip(d.gains) {
                nodes.push(control(name, gain, -1.0, 5.0));
            }
        }
        nodes
    });
    vec![
        title(SHARP),
        tabs(&[WAVE_LUMA, WAVE_RGB, WAVE_OKLAB], d.wave_mode),
        group(vec![
            button(PRESET, false, move || {
                wave_preset(d, WAVE_PLANET_GAINS, WAVE_PLANET_NOISE, 0.8, 0.003)
            }),
            button(WAVE_MOON, false, move || {
                wave_preset(d, WAVE_LUNAR_GAINS, WAVE_LUNAR_NOISE, 1.0, 0.001)
            }),
            button(RESTORE, false, move || {
                wave_preset(d, [0.0; 6], [0.0; 6], 0.8, 0.0)
            }),
        ]),
        group(vec![
            button(WAVE_TRIAL, false, move || d.wavelet(false)),
            button(WAVE_DISCARD, false, move || {
                d.discard_preview();
                d.message(DONE);
            }),
            button(SHARPEN, true, move || d.wavelet(true)),
        ]),
        label(LOCAL_ADJUST),
        settings,
    ]
}

/// Collect image sizing and file output actions.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
///
/// # Returns
///
/// - `Vec<NodeId>`: File controls.
fn file_settings(d: Desk) -> Vec<NodeId> {
    let rate: Signal<usize> = Signal::new(1);
    vec![
        equal_row(vec![
            button(OPEN_FILE, false, move || open_dialog(d, 0)),
            button(NEW_INPUT, false, move || open_dialog(d, 1)),
            button(SAVE_FILE, false, move || save_as(d, PROJECT)),
        ]),
        dynamic(move || {
            let active: usize = d.output.get().min(FORMATS.len().saturating_sub(1));
            let (ext, detail): (&str, &str) = FORMATS[active];
            let action: String = format!("{EXPORT_FILE} {}", ext.to_ascii_uppercase());
            let mut rows: Vec<NodeId> =
                vec![row(vec![title(EXPORT_LABEL), spacer(), label(detail)])];
            rows.extend(choice_rows(
                FORMATS.into_iter().map(|(ext, _): (&str, &str)| ext),
                active,
                move |i: usize| {
                    d.output.set_if_changed(i);
                },
            ));
            rows.push(row(vec![
                label(DOC_HINT),
                spacer(),
                button(&action, true, move || output(d)),
            ]));
            rows
        }),
        title(SIZE_TITLE),
        label(WIDTH_LABEL),
        field(d.width, WIDTH_LABEL),
        label(HEIGHT_LABEL),
        field(d.height, HEIGHT_LABEL),
        group(vec![
            button(RESIZE, false, move || {
                match dimensions(&d.width.get_untracked(), &d.height.get_untracked()) {
                    Ok((w, h)) => d.edit(Edit::Resize(w, h)),
                    Err(msg) => d.message(&msg),
                }
            }),
            button(NEW_DOC, false, move || new_canvas(d)),
        ]),
        title(filmstrip::ANIMATION),
        label(filmstrip::ORDER),
        tabs(&filmstrip::RATES, rate),
        button(filmstrip::EXPORT_GIF, false, move || {
            save_media(
                d,
                filmstrip::GIF,
                [200, 100, 50][rate.get_untracked().min(2)],
            );
        }),
        title(PRO_WORKSPACE_TITLE),
        equal_row(vec![
            button(OPEN_VIDEO_STUDIO, false, move || {
                d.extras.workspace.set(WorkspaceMode::VideoStudio);
                video_studio::refresh_video_frame(d);
            }),
            button(OPEN_SCOPES_WS, false, move || {
                d.extras.workspace.set(WorkspaceMode::Scopes);
                scopes_ui::refresh_scopes(d);
            }),
        ]),
        equal_row(vec![
            button(OPEN_AGENT_WS, false, move || {
                d.extras.workspace.set(WorkspaceMode::Agent);
            }),
            button(TOGGLE_THEME_BTN, false, move || {
                let cur: bool = d.extras.light_theme.get_untracked();
                apply_studio_theme(
                    d,
                    if cur {
                        StudioTheme::Dark
                    } else {
                        StudioTheme::Light
                    },
                );
            }),
        ]),
        studio_modals::context_menu_widget(d),
    ]
}
/// Crop across the complete document only if the active layer needs it.
///
/// # Arguments
///
/// - `Desk` - Current editor signals.
fn trim_layer(d: Desk) {
    d.change(|doc: &mut Document| {
        let dimensions: (u32, u32) = doc.active_image().dimensions();
        doc.edit(Edit::TrimOpaque).map_err(|_: String| TRIM_EMPTY)?;
        if dimensions == doc.active_image().dimensions() {
            return Err(TRIM_FULL.into());
        }
        Ok(TRIM_DONE.into())
    });
}

/// Switch between the active layer and its complement without reprocessing frames.
///
/// # Arguments
///
/// - `Desk` - Current editor signals.
/// - `bool` - Display only the active layer.
fn isolate_layer(d: Desk, solo: bool) {
    d.change(move |doc: &mut Document| {
        let status: &str = if solo { SOLO_DONE } else { OTHERS_DONE };
        if doc
            .layers()
            .iter()
            .enumerate()
            .all(|(i, layer): (usize, &Layer)| layer.get_visible() == ((i == doc.active()) == solo))
        {
            return Err(status.into());
        }
        doc.edit(if solo { Edit::Solo } else { Edit::Others })?;
        Ok(status.into())
    });
}

/// Map the shared slider and batch registry into linear development settings.
///
/// # Arguments
///
/// - `[f32; TRACKS.len()]` - Validated controls, including independent chroma filtering.
///
/// # Returns
///
/// - `Adjustments` - Settings shared by previews and full-resolution rendering.
pub(crate) fn grade_settings(values: [f32; TRACKS.len()]) -> Adjustments {
    let mut settings: Adjustments = Adjustments::default();
    for ((_, _, _, set, _), value) in TRACKS.into_iter().zip(values) {
        set(&mut settings, value);
    }
    settings
}
