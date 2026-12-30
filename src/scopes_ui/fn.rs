use super::*;

/// Computes multi-dimensional scopes for the current photo composite or active video frame.
///
/// # Arguments
/// - `Desk` - Active editor signals.
pub(crate) fn refresh_scopes(d: Desk) {
    let Some(snap) = d.shot.try_get_untracked() else {
        return;
    };
    process(
        d,
        move || {
            let rendered: Rgba32FImage = snap.doc.render();
            Ok(Arc::new(Develop::compute_scopes(
                &rendered, SCOPE_W, SCOPE_H, SCOPE_VEC,
            )))
        },
        move |scopes: Arc<ImageScopes>| {
            d.extras.scopes.set(Some(scopes));
            d.message(SCOPES_READY);
        },
    );
}

/// Runs photometric star FWHM/HFR/eccentricity diagnostics on the active layer.
///
/// # Arguments
/// - `Desk` - Active editor signals.
pub(crate) fn run_star_diagnostics(d: Desk) {
    let Some(snap) = d.shot.try_get_untracked() else {
        return;
    };
    process(
        d,
        move || {
            let report: StarFieldReport = Astro::measure_stars(snap.doc.active_image(), 4.5)?;
            Ok(Arc::new(report))
        },
        move |report: Arc<StarFieldReport>| {
            d.extras.stars_report.set(Some(report));
            d.message(STARS_DIAG_READY);
        },
    );
}

/// Formats full multi-space color telemetry rows for a [`ColorSample`].
///
/// # Arguments
/// - `ColorSample` - Sampled color telemetry across all color spaces.
///
/// # Returns
/// `Vec<NodeId>` - Display rows covering sRGB8/16, HSL, HSV, Lab, OKLab, CMYK and EV.
pub(crate) fn color_sample_rows(sample: ColorSample) -> Vec<NodeId> {
    let [r8, g8, b8, _]: [u8; 4] = sample.get_srgb8();
    let [r16, g16, b16, _]: [u16; 4] = sample.get_srgb16();
    let [hh, hs, hl]: [f32; 3] = sample.get_hsl();
    let [vh, vs, vv]: [f32; 3] = sample.get_hsv();
    let [ll, la, lb]: [f32; 3] = sample.get_lab();
    let [ol, oa, ob]: [f32; 3] = sample.get_oklab();
    let [cc, cm, cy, ck]: [f32; 4] = sample.get_cmyk();
    vec![
        scope_metric(LABEL_SRGB8, &format!("{r8} · {g8} · {b8}")),
        scope_metric(LABEL_SRGB16, &format!("{r16} · {g16} · {b16}")),
        scope_metric(
            LABEL_HSL,
            &format!("{hh:.1}° · {:.1}% · {:.1}%", hs * 100.0, hl * 100.0),
        ),
        scope_metric(
            LABEL_HSV,
            &format!("{vh:.1}° · {:.1}% · {:.1}%", vs * 100.0, vv * 100.0),
        ),
        scope_metric(LABEL_LAB, &format!("L {ll:.1} · a {la:+.1} · b {lb:+.1}")),
        scope_metric(LABEL_OKLAB, &format!("L {ol:.3} · a {oa:+.3} · b {ob:+.3}")),
        scope_metric(
            LABEL_CMYK,
            &format!(
                "{:.0}% · {:.0}% · {:.0}% · {:.0}%",
                cc * 100.0,
                cm * 100.0,
                cy * 100.0,
                ck * 100.0
            ),
        ),
        scope_metric(
            LABEL_LUMA_EV,
            &format!(
                "Y {:.4} · {:+.2} EV",
                sample.get_luminance(),
                sample.get_ev_vs_gray().unwrap_or(0.0)
            ),
        ),
    ]
}

/// Renders the standalone Broadcast Scopes & Multi-Dimensional Telemetry workspace panel.
///
/// # Arguments
/// - `Desk` - Active editor signals.
///
/// # Returns
/// `Vec<NodeId>` - Visual scopes, percentiles, 11-zone exposure bar, probe and star diagnostics.
pub(crate) fn scopes_workspace_panel(d: Desk) -> Vec<NodeId> {
    if d.extras.scopes.get_untracked().is_none() && !d.busy.get_untracked() {
        refresh_scopes(d);
    }
    let body: NodeId = dynamic(move || {
        let mut nodes: Vec<NodeId> = Vec::new();
        if let Some(scopes) = d.extras.scopes.get() {
            let p: [f32; 7] = scopes.get_percentiles_luma();
            let lr: LinearRange = scopes.get_linear_range();
            nodes.push(title(TELEMETRY_TITLE));
            if let Some(snap) = d.shot.try_get() {
                let (dw, dh): (u32, u32) = snap.doc.active_image().dimensions();
                nodes.push(scope_metric(
                    LABEL_DOC_DIM,
                    &format!(
                        "{dw}×{dh} ({:.1}MP) · {} 层",
                        f64::from(dw) * f64::from(dh) / 1e6,
                        snap.doc.layers().len()
                    ),
                ));
            }
            nodes.extend([
                scope_metric(
                    LABEL_DR_EV,
                    &format!("{:.2} EV", scopes.get_dynamic_range_ev()),
                ),
                scope_metric(
                    LABEL_PERCENTILES,
                    &format!("{:.3} / {:.3} / {:.3}", p[0], p[3], p[6]),
                ),
                scope_metric(
                    LABEL_CHROMA_HUE,
                    &format!(
                        "{:.1}% · {:.0}°",
                        scopes.get_mean_chroma() * 100.0,
                        scopes.get_dominant_hue_deg()
                    ),
                ),
                scope_metric(
                    LABEL_HDR_CLIP,
                    &format!("{} / {} px", lr.get_shadows(), lr.get_highlights()),
                ),
                title(WAVEFORM_TITLE),
                waveform_canvas(d),
                title(PARADE_TITLE),
                parade_canvas(d),
                title(VECTORSCOPE_TITLE),
                vectorscope_canvas(d),
                title(ZONES_TITLE),
                zones_canvas(d),
            ]);
        } else {
            nodes.push(label(SCOPES_EMPTY));
        }
        if let Some((x, y)) = d.probe.get()
            && let Some(snap) = d.shot.try_get()
        {
            let img: Rgba32FImage = snap.doc.render();
            if let Some(sample) = Develop::probe_color(&img, x, y, 0) {
                nodes.push(title(PROBE_MULTI_TITLE));
                nodes.extend(color_sample_rows(sample));
            }
        }
        if let Some(stars) = d.extras.stars_report.get() {
            nodes.extend([
                title(STAR_DIAG_TITLE),
                scope_metric(LABEL_STAR_COUNT, &stars.get_count().to_string()),
                scope_metric(
                    LABEL_STAR_FWHM,
                    &format!(
                        "{:.2} px / {:.2} px",
                        stars.get_median_fwhm(),
                        stars.get_median_hfr()
                    ),
                ),
                scope_metric(
                    LABEL_STAR_ECC,
                    &format!(
                        "{:.3} / {:.5}",
                        stars.get_median_eccentricity(),
                        stars.get_sky_noise()
                    ),
                ),
            ]);
        }
        nodes
    });
    vec![
        title(SCOPES_TITLE),
        equal_row(vec![
            button(SCOPES_BACK, false, move || {
                d.extras.workspace.set(WorkspaceMode::Photo);
            }),
            button(SCOPES_REFRESH, true, move || refresh_scopes(d)),
            button(SCOPES_MEASURE_STARS, false, move || run_star_diagnostics(d)),
        ]),
        graph(d),
        body,
    ]
}

/// Renders a real clipped Luma Waveform scope canvas from `d.extras.scopes`.
///
/// # Arguments
/// - `Desk` - Active editor signals.
///
/// # Returns
/// `NodeId` - Retained canvas node.
pub(crate) fn waveform_canvas(d: Desk) -> NodeId {
    let painter = move |b: Rect, list: &mut DisplayList| {
        if b.get_width() < 4.0 || b.get_height() < 4.0 {
            return;
        }
        list.push(DrawCommand::PushClip(b));
        let grid_color: Color = Color::rgba(140, 165, 190, 48);
        for step in 1..4 {
            let gy: f32 = b.get_y() + b.get_height() * (step as f32 / 4.0);
            stroke(
                list,
                Point::new(b.get_x(), gy),
                Point::new(b.get_x() + b.get_width(), gy),
                grid_color,
                1.0,
            );
        }
        if let Some(scopes) = d.extras.scopes.get_untracked() {
            let sw: usize = scopes.get_scope_width();
            let sh: usize = scopes.get_scope_height();
            let grid: &[f32] = scopes.get_waveform();
            let cw: f32 = (b.get_width() / sw.max(1) as f32).max(1.0);
            let ch: f32 = (b.get_height() / sh.max(1) as f32).max(1.0);
            for row_i in 0..sh {
                for col_i in 0..sw {
                    let v: f32 = grid[row_i * sw + col_i];
                    if v > 0.02 {
                        let alpha: u8 = (v.powf(0.55) * 235.0).clamp(20.0, 255.0) as u8;
                        list.push(DrawCommand::FillRoundedRect {
                            rect: Rect::new(
                                b.get_x() + col_i as f32 * cw,
                                b.get_y() + row_i as f32 * ch,
                                cw + 0.5,
                                ch + 0.5,
                            ),
                            color: Color::rgba(108, 240, 206, alpha),
                            radius: CornerRadius::all(0.0),
                            border: Border::default(),
                        });
                    }
                }
            }
        }
        list.push(DrawCommand::PopClip);
    };
    let style: Style = scope_canvas_style(92.0);
    let node: NodeId = Context::current().canvas(style, painter);
    canvas::watch(node, move || {
        let _: Option<Arc<ImageScopes>> = d.extras.scopes.get();
    });
    node
}

/// Renders a real 3-column RGB Parade scope canvas from `d.extras.scopes`.
///
/// # Arguments
/// - `Desk` - Active editor signals.
///
/// # Returns
/// `NodeId` - Retained canvas node.
pub(crate) fn parade_canvas(d: Desk) -> NodeId {
    let painter = move |b: Rect, list: &mut DisplayList| {
        if b.get_width() < 4.0 || b.get_height() < 4.0 {
            return;
        }
        list.push(DrawCommand::PushClip(b));
        let third: f32 = b.get_width() / 3.0;
        let sep_color: Color = Color::rgba(140, 165, 190, 64);
        for k in 1..3 {
            let sx: f32 = b.get_x() + third * k as f32;
            stroke(
                list,
                Point::new(sx, b.get_y()),
                Point::new(sx, b.get_y() + b.get_height()),
                sep_color,
                1.0,
            );
        }
        if let Some(scopes) = d.extras.scopes.get_untracked() {
            let sw: usize = scopes.get_scope_width();
            let sh: usize = scopes.get_scope_height();
            let cw: f32 = (third / sw.max(1) as f32).max(1.0);
            let ch: f32 = (b.get_height() / sh.max(1) as f32).max(1.0);
            let tints: [(u8, u8, u8); 3] = [(255, 108, 102), (96, 236, 154), (104, 168, 255)];
            for (ch_i, (r, g, bl)) in tints.into_iter().enumerate() {
                let ox: f32 = b.get_x() + third * ch_i as f32;
                let grid: &[f32] = &scopes.get_parade()[ch_i];
                for row_i in 0..sh {
                    for col_i in 0..sw {
                        let v: f32 = grid[row_i * sw + col_i];
                        if v > 0.02 {
                            let alpha: u8 = (v.powf(0.55) * 235.0).clamp(20.0, 255.0) as u8;
                            list.push(DrawCommand::FillRoundedRect {
                                rect: Rect::new(
                                    ox + col_i as f32 * cw,
                                    b.get_y() + row_i as f32 * ch,
                                    cw + 0.5,
                                    ch + 0.5,
                                ),
                                color: Color::rgba(r, g, bl, alpha),
                                radius: CornerRadius::all(0.0),
                                border: Border::default(),
                            });
                        }
                    }
                }
            }
        }
        list.push(DrawCommand::PopClip);
    };
    let style: Style = scope_canvas_style(92.0);
    let node: NodeId = Context::current().canvas(style, painter);
    canvas::watch(node, move || {
        let _: Option<Arc<ImageScopes>> = d.extras.scopes.get();
    });
    node
}

/// Renders a real circular Cb/Cr Vectorscope canvas with skin-tone line from `d.extras.scopes`.
///
/// # Arguments
/// - `Desk` - Active editor signals.
///
/// # Returns
/// `NodeId` - Retained canvas node.
pub(crate) fn vectorscope_canvas(d: Desk) -> NodeId {
    let painter = move |b: Rect, list: &mut DisplayList| {
        if b.get_width() < 4.0 || b.get_height() < 4.0 {
            return;
        }
        list.push(DrawCommand::PushClip(b));
        let side: f32 = b.get_width().min(b.get_height()) - 8.0;
        let cx: f32 = b.get_x() + b.get_width() * 0.5;
        let cy: f32 = b.get_y() + b.get_height() * 0.5;
        let rad: f32 = side * 0.5;
        let axis_col: Color = Color::rgba(140, 165, 190, 56);
        stroke(
            list,
            Point::new(cx - rad, cy),
            Point::new(cx + rad, cy),
            axis_col,
            1.0,
        );
        stroke(
            list,
            Point::new(cx, cy - rad),
            Point::new(cx, cy + rad),
            axis_col,
            1.0,
        );
        let skin_col: Color = Color::rgba(240, 178, 128, 120);
        stroke(
            list,
            Point::new(cx, cy),
            Point::new(cx - rad * 0.52, cy - rad * 0.85),
            skin_col,
            1.2,
        );
        let ring_r: f32 = rad * 0.75;
        let ring_col: Color = Color::rgba(140, 165, 190, 44);
        let mut prev_pt: Point = Point::new(cx + ring_r, cy);
        for seg in 1..=36 {
            let (s, c): (f32, f32) = (TAU * seg as f32 / 36.0).sin_cos();
            let next_pt: Point = Point::new(cx + ring_r * c, cy + ring_r * s);
            stroke(list, prev_pt, next_pt, ring_col, 1.0);
            prev_pt = next_pt;
        }
        let targets: [(f32, f32, Color); 6] = [
            (-0.115, 0.500, Color::rgba(255, 96, 96, 170)),
            (0.385, 0.454, Color::rgba(240, 112, 240, 170)),
            (0.500, -0.046, Color::rgba(104, 168, 255, 170)),
            (0.115, -0.500, Color::rgba(96, 232, 232, 170)),
            (-0.385, -0.454, Color::rgba(96, 236, 154, 170)),
            (-0.500, 0.046, Color::rgba(246, 224, 96, 170)),
        ];
        for (cb_t, cr_t, col) in targets {
            let tx: f32 = cx + cb_t * side * 0.75;
            let ty: f32 = cy - cr_t * side * 0.75;
            list.push(DrawCommand::FillRoundedRect {
                rect: Rect::new(tx - 3.0, ty - 3.0, 6.0, 6.0),
                color: Color::rgba(0, 0, 0, 0),
                radius: CornerRadius::all(1.0),
                border: Border::new(1.0, col),
            });
        }
        if let Some(scopes) = d.extras.scopes.get_untracked() {
            let sz: usize = scopes.get_vectorscope_size();
            let grid: &[f32] = scopes.get_vectorscope();
            let cell: f32 = (side / sz.max(1) as f32).max(1.0);
            let ox: f32 = cx - rad;
            let oy: f32 = cy - rad;
            for row_i in 0..sz {
                for col_i in 0..sz {
                    let v: f32 = grid[row_i * sz + col_i];
                    if v > 0.02 {
                        let cb: f32 = col_i as f32 / sz.max(1) as f32 - 0.5;
                        let cr: f32 = 0.5 - row_i as f32 / sz.max(1) as f32;
                        let r_ch: u8 = ((0.65 + cr * 1.4).clamp(0.15, 1.0) * 255.0) as u8;
                        let b_ch: u8 = ((0.65 + cb * 1.7).clamp(0.15, 1.0) * 255.0) as u8;
                        let g_ch: u8 =
                            ((0.65 - 0.34 * cb - 0.71 * cr).clamp(0.15, 1.0) * 255.0) as u8;
                        let alpha: u8 = (v.powf(0.5) * 240.0).clamp(32.0, 255.0) as u8;
                        list.push(DrawCommand::FillRoundedRect {
                            rect: Rect::new(
                                ox + col_i as f32 * cell,
                                oy + row_i as f32 * cell,
                                cell + 0.5,
                                cell + 0.5,
                            ),
                            color: Color::rgba(r_ch, g_ch, b_ch, alpha),
                            radius: CornerRadius::all(0.0),
                            border: Border::default(),
                        });
                    }
                }
            }
        }
        list.push(DrawCommand::PopClip);
    };
    let style: Style = scope_canvas_style(124.0);
    let node: NodeId = Context::current().canvas(style, painter);
    canvas::watch(node, move || {
        let _: Option<Arc<ImageScopes>> = d.extras.scopes.get();
    });
    node
}

/// Renders the 11-Zone Exposure Distribution Bar (Zone 0..=X).
///
/// # Arguments
/// - `Desk` - Active editor signals.
///
/// # Returns
/// `NodeId` - Retained canvas node.
pub(crate) fn zones_canvas(d: Desk) -> NodeId {
    let painter = move |b: Rect, list: &mut DisplayList| {
        if b.get_width() < 4.0 || b.get_height() < 4.0 {
            return;
        }
        list.push(DrawCommand::PushClip(b));
        if let Some(scopes) = d.extras.scopes.get_untracked() {
            let zones: [f32; 11] = scopes.get_zones();
            let peak: f32 = zones.iter().copied().fold(0.01_f32, f32::max);
            let slot_w: f32 = b.get_width() / 11.0;
            for (i, &frac) in zones.iter().enumerate() {
                let h: f32 = (frac / peak * (b.get_height() - 6.0)).max(2.0);
                let tone: u8 = ((i as f32 / 10.0) * 225.0 + 25.0) as u8;
                list.push(DrawCommand::FillRoundedRect {
                    rect: Rect::new(
                        b.get_x() + i as f32 * slot_w + 1.5,
                        b.get_y() + b.get_height() - h,
                        (slot_w - 3.0).max(1.0),
                        h,
                    ),
                    color: Color::rgb(tone, tone, tone),
                    radius: CornerRadius::all(1.5),
                    border: Border::default(),
                });
            }
        }
        list.push(DrawCommand::PopClip);
    };
    let style: Style = scope_canvas_style(56.0);
    let node: NodeId = Context::current().canvas(style, painter);
    canvas::watch(node, move || {
        let _: Option<Arc<ImageScopes>> = d.extras.scopes.get();
    });
    node
}

/// Builds consistent flat-bordered dark canvas styling for scope widgets.
///
/// # Arguments
/// - `f32` - Canvas height in logical pixels.
///
/// # Returns
/// `Style` - Clipped flat scope container style.
fn scope_canvas_style(height: f32) -> Style {
    style! {
        Width::Size(Length::Percent(100.0))
        Height::Size(Length::Number(height))
        Paint::Background(Color::hex(0x0f1217))
        Layout::Overflow(Overflow::Hidden)
    }
}

/// Formats one key-value telemetry row for scopes panels.
///
/// # Arguments
/// - `&str` - Metric label.
/// - `&str` - Formatted value.
///
/// # Returns
/// `NodeId` - Aligned row node.
fn scope_metric(key: &str, value: &str) -> NodeId {
    row(vec![label(key), spacer(), title(value)])
}
