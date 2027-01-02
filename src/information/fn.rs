use super::*;

/// Pair a metric with a right-aligned value.
///
/// # Arguments
///
/// - `&str` - Metric or source name.
/// - `&str` - User-facing value.
///
/// # Returns
///
/// - `NodeId` - Measurement row.
fn metric(key: &str, value: &str) -> NodeId {
    row(vec![label(key), spacer(), title(value)])
}

/// Analyze the committed snapshot on request, never in a redraw or file-open path.
///
/// # Arguments
///
/// - `Desk` - Current editor holding the committed document.
/// - `bool` - Measure stored coverage rather than visible light.
fn measure(d: Desk, coverage: bool) {
    let Some(shot) = d.shot.try_get_untracked() else {
        return;
    };
    let source: Arc<Snapshot> = Arc::clone(&shot);
    process(
        d,
        move || {
            let doc: &Document = &source.doc;
            let selected: bool = doc.selection().is_some();
            Ok(if coverage {
                Reading::Coverage(doc.coverage_stats(), usize::from(!selected))
            } else {
                Reading::Light(doc.meter(), selected)
            })
        },
        move |result: Reading| {
            if d.shot
                .try_get_untracked()
                .is_some_and(|now: Arc<Snapshot>| Arc::ptr_eq(&now, &shot))
            {
                d.reading.set(Some(result));
                d.message(if coverage {
                    ANALYSIS_READY
                } else {
                    METER_READY
                });
            }
        },
    );
}

/// Keep faint positive coverage distinguishable from zero at display precision.
///
/// # Arguments
///
/// - `f64` - Nonnegative area or canvas fraction in percent.
///
/// # Returns
///
/// - `String` - Compact value with at least two significant digits for small weights.
fn area_label(value: f64) -> String {
    if value > 0.0 && value < 0.01 {
        format!("{value:.2e}")
    } else {
        format!("{value:.2}")
    }
}

/// Switch the reading and its proof together. Never display one plane under another's label.
///
/// # Arguments
///
/// - `Desk` - Mounted document inspector.
/// - `usize` - Requested channel index.
/// - `bool` - Whether to display its weights on the canvas.
fn inspect_plane(d: Desk, index: usize, show: bool) {
    let Some(Some(Reading::Coverage(planes, prior))) = d.reading.try_get_untracked() else {
        return;
    };
    let next: Reading = Reading::Coverage(planes, index);
    let showing: bool = d.gray.get_untracked().is_some();
    if !show || planes[index].is_none() {
        ReactiveRuntime::batch(|| {
            d.close_gray();
            if showing {
                d.message(DONE);
            }
            d.reading.set_if_changed(Some(next));
        });
        return;
    }
    if d.draft.get_untracked().is_some() {
        d.message(PREVIEW_ONLY);
        return;
    }
    if d.compare.get_untracked() {
        d.message(BEFORE_MSG);
        return;
    }
    if d.gray_request.get_untracked() != GrayRequest::Idle {
        d.gray_request.set_if_changed(GrayRequest::Show(index));
        d.message(WORK);
        return;
    }
    if showing && index == prior {
        d.message(GRAY_STATUS[index]);
        return;
    }
    let Some(shot) = d.shot.try_get_untracked() else {
        return;
    };
    let channel: CoverageChannel = [
        CoverageChannel::Selection,
        CoverageChannel::Alpha,
        CoverageChannel::Mask,
    ][index];
    let source: Arc<Snapshot> = Arc::clone(&shot);
    if submit_media(
        d,
        move || {
            let pixels: RgbaImage =
                shot.doc
                    .coverage_preview(channel, PROOF_EDGE)?
                    .ok_or(if index == 0 {
                        NO_SELECTION
                    } else {
                        NO_STORED_MASK
                    })?;
            Ok(ImageBuffer::new(
                pixels.width(),
                pixels.height(),
                pixels.into_raw(),
            ))
        },
        move |result: Result<ImageBuffer, String>| {
            ReactiveRuntime::batch(|| {
                let request: GrayRequest = d.gray_request.get_untracked();
                d.gray_request.set(GrayRequest::Idle);
                d.busy.set(false);
                let GrayRequest::Show(latest) = request else {
                    return;
                };
                if d.tab.get_untracked() != FILE_TAB
                    || d.library.get_untracked() != DATA_PAGE
                    || d.metric_tab.get_untracked() != 0
                    || !matches!(d.reading.get_untracked(), Some(Reading::Coverage(current, _)) if current == planes)
                    || !d
                        .shot
                        .try_get_untracked()
                        .is_some_and(|now: Arc<Snapshot>| Arc::ptr_eq(&now, &source))
                {
                    d.message(DONE);
                    return;
                }
                if latest != index {
                    inspect_plane(d, latest, true);
                    return;
                }
                match result {
                    Ok(proof) => {
                        d.reading.set_if_changed(Some(next));
                        d.gray.set(Some(proof));
                        d.message(GRAY_STATUS[index]);
                    }
                    Err(error) => d.message(&error),
                }
            })
        },
    ) {
        d.gray_request.set(GrayRequest::Show(index));
        d.reserve_editor();
    }
}

/// Inspect stored planes without applying visibility, opacity or the display transform.
///
/// # Arguments
///
/// - `Desk` - Mounted editor.
/// - `&Document` - Committed source for dimensions and mask state.
/// - `CoveragePlanes` - Cached full-resolution readings.
/// - `usize` - Displayed plane index.
///
/// # Returns
///
/// - `Vec<NodeId>` - Scope controls and geometry, including explicit absent/empty states.
fn coverage_panel(d: Desk, doc: &Document, planes: CoveragePlanes, index: usize) -> Vec<NodeId> {
    let showing: bool = d.gray.get().is_some();
    // Read intent on each click. Subscribing the panel to a pending request would
    // replace its hit targets before the next pointer event in the same frame.
    let active = move || -> bool {
        d.gray.get_untracked().is_some()
            || matches!(d.gray_request.get_untracked(), GrayRequest::Show(_))
    };
    let mut buttons: Vec<NodeId> = PLANE_TABS
        .into_iter()
        .enumerate()
        .map(|(i, name): (usize, &str)| {
            button(name, i == index, move || inspect_plane(d, i, active()))
        })
        .collect();
    let mut actions: Vec<NodeId> = vec![button(controls::SAVE_REPORT, false, move || {
        save_coverage(d)
    })];
    if planes[index].is_some() {
        actions.push(button(
            if showing { GRAY_OFF } else { GRAY_ON },
            showing,
            move || inspect_plane(d, index, !active()),
        ));
    }
    actions.push(button(CLOSE_ANALYSIS, false, move || {
        ReactiveRuntime::batch(|| {
            d.close_gray();
            d.reading.set(None);
            d.message(DONE);
        });
    }));
    let viewport: Size = Context::current().get_viewport_size().get();
    let mut nodes: Vec<NodeId> = if (480.0..780.0).contains(&viewport.get_width()) {
        buttons.extend(actions);
        vec![equal_row(buttons)]
    } else {
        vec![equal_row(buttons), equal_row(actions)]
    };
    let Some(stats) = planes[index] else {
        nodes.push(label(if index == 0 {
            NO_SELECTION
        } else {
            NO_STORED_MASK
        }));
        return nodes;
    };
    let layer: &Layer = &doc.layers()[doc.active()];
    if showing {
        nodes.push(label(if d.compare.get() {
            GRAY_PAUSED
        } else {
            GRAY_HINT
        }));
    }
    let heading: &str = match index {
        0 => PLANE_SELECTION,
        1 if layer.get_visible() => PLANE_VISIBLE,
        1 => PLANE_HIDDEN,
        _ if layer.get_mask_enabled() => PLANE_ENABLED,
        _ => PLANE_DISABLED,
    };
    let (w, h): (u32, u32) = doc.active_image().dimensions();
    let total: u64 = u64::from(w) * u64::from(h);
    let positive: u64 = stats.get_positive();
    let full: u64 = stats.get_full();
    let area: f64 = stats.get_area();
    nodes.extend([
        title(heading),
        metric(WEIGHT_AREA, &format!("{} px", area_label(area))),
        metric(
            AREA_PART,
            &format!("{}%", area_label(100.0 * area / total as f64)),
        ),
        metric(NONZERO, &positive.to_string()),
        metric(
            WEIGHT_BINS,
            &format!("{} / {} / {full}", total - positive, positive - full),
        ),
    ]);
    if let (Some([x, y, width, height]), Some([cx, cy])) = (stats.get_bounds(), stats.get_center())
    {
        nodes.extend([
            metric(OUTLINE, &format!("{x}, {y}  ·  {width} × {height}")),
            metric(CENTER, &format!("{cx:.2}, {cy:.2}")),
            label(PLANE_HINT),
            label(AREA_HINT),
        ]);
    } else {
        nodes.push(label(PLANE_EMPTY));
    }
    nodes
}

/// Display small nonzero and large HDR measurements without rounding to zero or clipping.
///
/// # Arguments
///
/// - `f64` - One linear measurement.
///
/// # Returns
///
/// - `String` - A bounded value for a narrow inspector row.
fn reading(value: f64) -> String {
    if value != 0.0 && !(0.0001..1000.0).contains(&value.abs()) {
        format!("{value:.3e}")
    } else {
        format!("{value:.4}")
    }
}

/// Show the signed difference from a positive linear reference, not camera EXIF EV.
///
/// # Arguments
///
/// - `f64` - Measured linear luminance.
/// - `f64` - Comparing luminance.
///
/// # Returns
///
/// - `String` - Stops above or below the reference, or a dash when undefined.
fn stops(y: f64, reference: f64) -> String {
    if y <= 0.0 || reference <= 0.0 {
        return "—".into();
    }
    ev_label((y / reference).log2())
}

/// Round only the displayed stops, suppressing a negative zero.
///
/// # Arguments
///
/// - `f64` - Signed exposure in stops.
///
/// # Returns
///
/// - `String` - Signed value at hundredth-stop precision.
fn ev_label(ev: f64) -> String {
    format!("{:+.2} EV", (ev * 100.0).round() / 100.0 + 0.0)
}

/// Send named values through the regular, non-destructive grade preview.
///
/// # Arguments
///
/// - `Desk` - Editor that owns the sliders.
/// - `&[(&str, f32)]` - Only the measured controls to replace.
fn preview_reading(d: Desk, changes: &[(&str, f32)]) {
    ReactiveRuntime::batch(|| {
        for ((_, key, _, _, _), signal) in TRACKS.into_iter().zip(d.params) {
            for &(name, value) in changes {
                if key == name {
                    signal.set_if_changed(value);
                }
            }
        }
        d.tab.set(0);
    });
    d.preview_grade();
}

/// Offer corrections from the committed composite without rescanning the image.
/// A rounded f32 gain can cross unity even for an exact f64 estimate. Back off
/// only if multiplying the stored peak by the actual grade gain would clip it.
///
/// # Arguments
///
/// - `Desk` - Editor owning the cached light meter.
/// - `&Layer` - Active target of a trial.
/// - `LightStats` - Weighted readings of the displayed scope.
/// - `bool` - Whether the selection is the reference.
/// - `&mut Vec<NodeId>` - Rows receiving the exposure actions and headroom.
fn exposure_choices(
    d: Desk,
    active: &Layer,
    values: LightStats,
    selected: bool,
    nodes: &mut Vec<NodeId>,
) {
    let y: f64 = values.get_mean()[3];
    let [r, g, b, _]: [f64; 4] = values.get_maximum();
    let peak: f64 = r.max(g).max(b);
    if y <= 0.0 || peak <= 0.0 {
        nodes.push(label(NO_MIDDLE_GRAY));
        return;
    }
    let ceiling: f64 = -peak.log2();
    if !active.get_visible() || active.get_opacity() <= 0.0 {
        nodes.push(label(EXPOSURE_HIDDEN));
        nodes.push(metric(HEADROOM, &ev_label(ceiling)));
        return;
    }
    let gray: f64 = (GRAY_REFERENCE / y).log2();
    let mut actions: Vec<NodeId> = Vec::with_capacity(2);
    let (low, high): (f32, f32) = EXPOSURE_LIMITS;
    let protect: Option<(&str, f64)> = (ceiling < gray).then_some((PROTECT_LIGHTS, ceiling));
    for (name, ev) in [(MIDDLE_GRAY, gray)].into_iter().chain(protect) {
        let mut stops: f32 = ev as f32;
        if !(low..=high).contains(&stops) {
            continue;
        }
        if ev <= ceiling && peak as f32 * stops.exp2() > 1.0 {
            stops = (stops - PEAK_ROUNDING_EV).max(low);
        }
        let caption: String = format!("{name} {}", ev_label(ev));
        actions.push(button(&caption, false, move || {
            if d.busy.get_untracked() {
                d.message(WAIT_MSG);
                return;
            }
            if let Some(Reading::Light(_, region)) = d.reading.get_untracked()
                && region == selected
            {
                preview_reading(d, &[(EXPOSURE_KEY, stops)]);
            }
        }));
    }
    if actions.is_empty() {
        nodes.push(label(EXPOSURE_OUTSIDE));
    } else {
        nodes.push(equal_row(actions));
        nodes.push(label(EXPOSURE_HINT));
    }
    nodes.push(metric(HEADROOM, &ev_label(ceiling)));
}

/// Inspect cached results from one pass without sampling the screen or changing history.
///
/// # Arguments
///
/// - `Desk` - Editor owning the scope controls.
/// - `&Document` - Current committed document.
///
/// # Returns
///
/// - `Vec<NodeId>` - Document overview or the active measurement.
fn readings(d: Desk, doc: &Document) -> Vec<NodeId> {
    let (meter, selected): (LightMeter, bool) = match d.reading.get() {
        Some(Reading::Light(meter, selected)) => (meter, selected),
        Some(Reading::Coverage(planes, index)) => return coverage_panel(d, doc, planes, index),
        None => {
            let mut nodes: Vec<NodeId> = vec![equal_row(vec![
                button(ANALYZE, false, move || measure(d, true)),
                button(METER, false, move || measure(d, false)),
            ])];
            nodes.extend(overview(d, doc));
            return nodes;
        }
    };
    let mut controls: Vec<NodeId> = Vec::new();
    if doc.selection().is_some() {
        for (name, region) in [(WHOLE_READING, false), (REGION_READING, true)] {
            controls.push(button(name, selected == region, move || {
                d.reading
                    .set_if_changed(Some(Reading::Light(meter, region)));
            }));
        }
    }
    controls.push(button(CLOSE_METER, false, move || {
        d.reading.set(None);
    }));
    let mut nodes: Vec<NodeId> = vec![equal_row(controls)];
    let stats: Option<LightStats> = if selected {
        nodes.push(title("选区 · 线性合成"));
        meter.get_selection()
    } else {
        nodes.push(title("全图 · 线性合成"));
        meter.get_canvas()
    };
    let Some(values) = stats else {
        nodes.push(label(RANGE_EMPTY));
        return nodes;
    };
    let active: &Layer = &doc.layers()[doc.active()];
    exposure_choices(d, active, values, selected, &mut nodes);
    let mean: [f64; 4] = values.get_mean();
    let y: f64 = mean[3];
    let area: f64 = values.get_weight();
    let weight: String = if area < 0.01 {
        reading(area)
    } else {
        format!("{area:.2}")
    };
    nodes.push(metric("平均亮度 Y", &reading(y)));
    nodes.push(metric("相对 18% 灰", &stops(y, GRAY_REFERENCE)));
    if let (Some(local), Some(all)) = (meter.get_selection(), meter.get_canvas()) {
        nodes.push(metric(
            "选区比全图",
            &stops(local.get_mean()[3], all.get_mean()[3]),
        ));
    }
    nodes.push(metric(
        "像素数 · 有效面积",
        &format!("{} · {weight} px", values.get_count()),
    ));
    let spread: [f64; 4] = values.get_stddev();
    nodes.push(title("均值  /  标准差"));
    for (i, name) in METER_CHANNELS {
        nodes.push(label(&format!(
            "{name}   {}  /  {}",
            reading(mean[i]),
            reading(spread[i])
        )));
    }
    nodes.push(title("最小值  →  最大值"));
    for (i, name) in METER_CHANNELS {
        nodes.push(label(&format!(
            "{name}   {}  →  {}",
            reading(values.get_minimum()[i]),
            reading(values.get_maximum()[i])
        )));
    }
    nodes.push(label(if selected {
        "按透明度与选区权重统计"
    } else {
        "按透明度统计"
    }));
    nodes
}

/// Estimate exact linear-float buffer RAM usage for the active document in megabytes.
///
/// # Arguments
///
/// - `&Document` - Committed document snapshot.
///
/// # Returns
///
/// - `f64`: Working-set memory in megabytes.
fn doc_memory_mb(doc: &Document) -> f64 {
    let (lw, lh): (u32, u32) = doc.active_image().dimensions();
    let pixels: u64 = u64::from(lw) * u64::from(lh);
    let mut bytes: u64 = 0;
    for layer in doc.layers() {
        bytes = bytes.saturating_add(pixels * 16);
        if layer.mask().is_some() {
            bytes = bytes.saturating_add(pixels * 4);
        }
    }
    if let Some(sel) = doc.selection() {
        bytes = bytes.saturating_add(sel.len() as u64 * 4);
    }
    bytes as f64 / (1024.0 * 1024.0)
}

/// Compute signed luminance delta, PSNR, and windowed luminance SSIM between A and B snapshots.
///
/// # Arguments
///
/// - `&Snapshot` - Stored reference snapshot A.
/// - `&Snapshot` - Active composite snapshot B.
///
/// # Returns
///
/// - `String`: Compact delta luminance, PSNR, and SSIM readout.
fn ab_delta_summary(a: &Snapshot, b: &Snapshot) -> String {
    let pa: &[u8] = a.buffer.get_pixels();
    let pb: &[u8] = b.buffer.get_pixels();
    let w: usize = a.buffer.get_width().min(b.buffer.get_width()) as usize;
    let h: usize = a.buffer.get_height().min(b.buffer.get_height()) as usize;
    let count: usize = (pa.len().min(pb.len())) / 4;
    if count == 0 || w == 0 || h == 0 {
        return "—".to_owned();
    }
    let step: usize = (count / 4096).max(1);
    let mut mse: f64 = 0.0;
    let mut dy_sum: f64 = 0.0;
    let mut samples: usize = 0;
    let mut idx: usize = 0;
    while idx < count {
        let off: usize = idx * 4;
        let ar: f64 = f64::from(pa[off]) / 255.0;
        let ag: f64 = f64::from(pa[off + 1]) / 255.0;
        let ab: f64 = f64::from(pa[off + 2]) / 255.0;
        let br: f64 = f64::from(pb[off]) / 255.0;
        let bg: f64 = f64::from(pb[off + 1]) / 255.0;
        let bb: f64 = f64::from(pb[off + 2]) / 255.0;
        let ya: f64 = 0.2126 * ar + 0.7152 * ag + 0.0722 * ab;
        let yb: f64 = 0.2126 * br + 0.7152 * bg + 0.0722 * bb;
        dy_sum += yb - ya;
        mse += ((br - ar).powi(2) + (bg - ag).powi(2) + (bb - ab).powi(2)) / 3.0;
        samples += 1;
        idx += step;
    }
    let ssim: f64 = compute_buffer_ssim(
        pa,
        a.buffer.get_width() as usize,
        pb,
        b.buffer.get_width() as usize,
        w,
        h,
    );
    let mean_dy: f64 = dy_sum / samples.max(1) as f64;
    let mean_mse: f64 = mse / samples.max(1) as f64;
    if mean_mse <= 1e-10 {
        format!("ΔY {mean_dy:+.3} · ∞ dB · SSIM {ssim:.3}")
    } else {
        let psnr: f64 = -10.0 * mean_mse.log10();
        format!("ΔY {mean_dy:+.3} · {psnr:.1} dB · SSIM {ssim:.3}")
    }
}

/// Compute mean 8x8 windowed luminance SSIM over two RGBA8 preview buffers.
///
/// # Arguments
///
/// - `&[u8]` - First RGBA8 pixel slice.
/// - `usize` - First buffer width in pixels.
/// - `&[u8]` - Second RGBA8 pixel slice.
/// - `usize` - Second buffer width in pixels.
/// - `usize` - Shared comparison width in pixels.
/// - `usize` - Shared comparison height in pixels.
///
/// # Returns
///
/// - `f64`: Mean structural similarity index in `[-1.0, 1.0]`.
fn compute_buffer_ssim(pa: &[u8], wa: usize, pb: &[u8], wb: usize, w: usize, h: usize) -> f64 {
    let win: usize = 8.min(w).min(h).max(1);
    let stride_x: usize = (w / 16).max(win);
    let stride_y: usize = (h / 16).max(win);
    let n: f64 = (win * win) as f64;
    let c1: f64 = 0.01 * 0.01;
    let c2: f64 = 0.03 * 0.03;
    let mut sum_ssim: f64 = 0.0;
    let mut windows: usize = 0;
    let mut wy: usize = 0;
    while wy + win <= h {
        let mut wx: usize = 0;
        while wx + win <= w {
            let mut sa: f64 = 0.0;
            let mut sb: f64 = 0.0;
            let mut sa2: f64 = 0.0;
            let mut sb2: f64 = 0.0;
            let mut sab: f64 = 0.0;
            for dy in 0..win {
                for dx in 0..win {
                    let oa: usize = ((wy + dy) * wa + (wx + dx)) * 4;
                    let ob: usize = ((wy + dy) * wb + (wx + dx)) * 4;
                    let ya: f64 = (0.2126 * f64::from(pa[oa])
                        + 0.7152 * f64::from(pa[oa + 1])
                        + 0.0722 * f64::from(pa[oa + 2]))
                        / 255.0;
                    let yb: f64 = (0.2126 * f64::from(pb[ob])
                        + 0.7152 * f64::from(pb[ob + 1])
                        + 0.0722 * f64::from(pb[ob + 2]))
                        / 255.0;
                    sa += ya;
                    sb += yb;
                    sa2 += ya * ya;
                    sb2 += yb * yb;
                    sab += ya * yb;
                }
            }
            let ma: f64 = sa / n;
            let mb: f64 = sb / n;
            let va: f64 = (sa2 / n - ma * ma).max(0.0);
            let vb: f64 = (sb2 / n - mb * mb).max(0.0);
            let max_cov: f64 = (va * vb).sqrt();
            let cov: f64 = (sab / n - ma * mb).clamp(-max_cov, max_cov);
            let num: f64 = (2.0 * ma * mb + c1) * (2.0 * cov + c2);
            let den: f64 = (ma * ma + mb * mb + c1) * (va + vb + c2);
            sum_ssim += if den > 1e-12 { num / den } else { 1.0 };
            windows += 1;
            wx += stride_x;
        }
        wy += stride_y;
    }
    if windows == 0 {
        1.0
    } else {
        (sum_ssim / windows as f64).clamp(-1.0, 1.0)
    }
}

/// Inspect the working document without decoding or rendering it again.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `&Document` - Committed snapshot.
///
/// # Returns
///
/// - `Vec<NodeId>` - Canvas, layer and RAM/render-timing telemetry measurements.
fn overview(d: Desk, doc: &Document) -> Vec<NodeId> {
    let (width, height): (u32, u32) = doc.active_image().dimensions();
    let layers: &[Layer] = doc.layers();
    let active: &Layer = &layers[doc.active()];
    let visible: usize = layers.iter().filter(|l: &&Layer| l.get_visible()).count();
    let mask: &str = match (active.mask(), active.get_mask_enabled()) {
        (None, _) => ABSENT,
        (_, true) => ENABLED,
        (_, false) => DISABLED,
    };
    let ram_mb: f64 = doc_memory_mb(doc);
    let render_ms: f32 = d.extras.last_render_ms.get();
    vec![
        metric(
            RESOLUTION,
            &format!(
                "{width} × {height}  ·  {:.2} MP",
                f64::from(width) * f64::from(height) / 1e6
            ),
        ),
        metric(PRECISION, LINEAR),
        metric(TELEMETRY_RAM_LBL, &format!("{ram_mb:.2} MB")),
        metric(TELEMETRY_TIME_LBL, &format!("{render_ms:.1} ms")),
        metric(VISIBLE_LAYERS, &format!("{visible} / {}", layers.len())),
        metric(ACTIVE_LAYER, active.get_name_ref()),
        metric(
            LAYER_DETAILS,
            &format!(
                "{:?}  ·  {:.1}%",
                active.get_blend(),
                active.get_opacity() * 100.0
            ),
        ),
        metric(MASK_STATE, mask),
        metric(
            SELECTION,
            if doc.selection().is_some() {
                ENABLED
            } else {
                ABSENT
            },
        ),
    ]
}

/// Intersect an excursion mask with the current selection without re-rendering the layers.
///
/// # Arguments
///
/// - `Desk` - Editor owning the current composite.
/// - `RangeSide` - Which linear excursion to retain.
fn select_range(d: Desk, side: RangeSide) {
    if d.draft.get_untracked().is_some() {
        d.message(DRAFT_INFO);
        return;
    }
    let Some(shot) = d.shot.try_get_untracked() else {
        return;
    };
    let mode: ScreenMapping = d.screen_mapping();
    process(
        d,
        move || {
            let mut doc: Document = shot.doc.clone();
            let rendered: Rgba32FImage = doc.render();
            let coverage: Vec<f32> = Develop::range_mask(&rendered, side);
            let prior: Option<&[f32]> = doc.selection();
            if prior.is_some_and(|weights: &[f32]| {
                weights
                    .iter()
                    .zip(&coverage)
                    .all(|(a, b): (&f32, &f32)| *a == 0.0 || *b == 1.0)
            }) {
                return Err(UNCHANGED.into());
            }
            doc.edit(Edit::Coverage(coverage, prior.is_some()))?;
            Ok(compose_pixels(doc, mode, None, rendered))
        },
        move |next: Arc<Snapshot>| {
            d.accept(next, false);
            d.message(match side {
                RangeSide::Below => LOW_DONE,
                RangeSide::Above => HIGH_DONE,
            });
        },
    );
}

/// Pool both signs over each preview cell so isolated highlights survive reduction.
///
/// # Arguments
///
/// - `&Snapshot` - Immutable committed layers, selection and actual preview dimensions.
///
/// # Returns
///
/// - `ImageBuffer` - Straight-alpha warning stripes aligned with the canvas texture.
fn warning_image(shot: &Snapshot) -> ImageBuffer {
    let (w, h): (u32, u32) = shot.doc.active_image().dimensions();
    let (pw, ph): (u32, u32) = (shot.buffer.get_width(), shot.buffer.get_height());
    let selection: Option<&[f32]> = shot.doc.selection();
    let edge: fn(u32, u32, u32) -> u32 = |n: u32, source: u32, preview: u32| {
        ((u64::from(n) * u64::from(source) + u64::from(preview / 2)) / u64::from(preview)) as u32
    };
    let columns: Vec<u32> = (0..=pw).map(|i: u32| edge(i, w, pw)).collect();
    let mut pixels: Vec<u8> = vec![0; pw as usize * ph as usize * 4];
    pixels
        .par_chunks_exact_mut(pw as usize * 4)
        .enumerate()
        .for_each(|(row, bytes): (usize, &mut [u8])| {
            let top: u32 = edge(row as u32, h, ph);
            let bottom: u32 = edge(row as u32 + 1, h, ph);
            for (col, rgba) in bytes.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let mut low: bool = false;
                let mut high: bool = false;
                for y in top..bottom {
                    for x in columns[col]..columns[col + 1] {
                        let i: usize = y as usize * w as usize + x as usize;
                        if selection.is_some_and(|mask: &[f32]| mask[i] == 0.0) {
                            continue;
                        }
                        if let Some(pixel) = shot.doc.sample_composite(x, y) {
                            let [below, above]: [bool; 2] = LinearRange::excursions(pixel);
                            low |= below;
                            high |= above;
                        }
                    }
                }
                let color: [u8; 3] = match (low, high) {
                    (true, false) => WARNING_LOW,
                    (false, true) => WARNING_HIGH,
                    (true, true) => WARNING_BOTH,
                    (false, false) => continue,
                };
                rgba[..3].copy_from_slice(&color);
                let rising: bool = (row + col) % 12 < 6;
                let falling: bool = (col + 12 - row % 12) % 12 < 6;
                rgba[3] = if (low && falling) || (high && rising) {
                    196
                } else {
                    240
                };
            }
        });
    ImageBuffer::new(pw, ph, pixels)
}

/// Generate only on request and never attach the overlay to a replacement document.
///
/// # Arguments
///
/// - `Desk` - Editor with the current levels panel.
fn toggle_warning(d: Desk) {
    let state: RangeWarning = d.warning.get_untracked();
    match state {
        RangeWarning::Visible(_) => {
            d.warning.set(RangeWarning::Off);
            return;
        }
        RangeWarning::Pending => {
            d.warning.set(RangeWarning::Canceled);
            return;
        }
        RangeWarning::Off | RangeWarning::Canceled => {}
    }
    if d.draft.get_untracked().is_some() {
        d.message(PREVIEW_ONLY);
        return;
    }
    if d.compare.get_untracked() {
        d.message(BEFORE_MSG);
        return;
    }
    if matches!(state, RangeWarning::Canceled) {
        d.warning.set(RangeWarning::Pending);
        return;
    }
    let Some(shot) = d.shot.try_get_untracked() else {
        return;
    };
    let source: Arc<Snapshot> = Arc::clone(&shot);
    if submit_media(
        d,
        move || Ok(warning_image(&shot)),
        move |result: Result<ImageBuffer, String>| {
            ReactiveRuntime::batch(|| {
                d.busy.set(false);
                d.message(DONE);
                if matches!(d.warning.get_untracked(), RangeWarning::Pending)
                    && d.shot
                        .try_get_untracked()
                        .is_some_and(|current: Arc<Snapshot>| Arc::ptr_eq(&source, &current))
                {
                    match result {
                        Ok(overlay) => {
                            d.warning.set(RangeWarning::Visible(overlay));
                            return;
                        }
                        Err(error) => d.message(&error),
                    }
                }
                d.warning.set(RangeWarning::Off);
            });
        },
    ) {
        d.warning.set(RangeWarning::Pending);
        d.reserve_editor();
    }
}

/// Keep one hit target while the warning is toggled repeatedly before layout.
///
/// # Arguments
///
/// - `Desk` - Mounted levels inspector.
///
/// # Returns
///
/// - `NodeId` - Retained button with a matching visible and accessible caption.
fn warning_button(d: Desk) -> NodeId {
    let mut ctx: Context = Context::current();
    let tokens: ThemeTokens = theme();
    let base: Style = EuvButton::new(String::new(), tokens)
        .small()
        .resolved_style();
    let node: NodeId = ctx.view(base);
    ctx.set_focusable(node, true);
    ctx.on_click(node, move |_: &Event| toggle_warning(d));
    let hovered: Signal<bool> = Signal::new(false);
    let pressed: Signal<bool> = Signal::new(false);
    let release = move || {
        hovered.set_if_changed(false);
        pressed.set_if_changed(false);
    };
    ctx.on_hover(node, move |event: &Event| match event.get_kind() {
        EventKind::PointerEnter => {
            hovered.set_if_changed(true);
        }
        EventKind::PointerLeave => release(),
        _ => {}
    });
    ctx.on_pointer_down(node, move |_: &Event| {
        pressed.set_if_changed(true);
    });
    ctx.on_pointer_up(node, move |_: &Event| {
        pressed.set_if_changed(false);
    });
    ctx.on_pointer_cancel(node, move |_: &Event| release());
    let variant = move || match d.warning.get() {
        RangeWarning::Visible(_) => EuvButtonVariant::Primary,
        _ => EuvButtonVariant::Secondary,
    };
    ctx.bind_style(node, move || {
        let live: ThemeTokens = live_theme();
        let mut style: Style = base;
        let _: Color = EuvButton::apply_state_paint(
            style.get_mut_paint(),
            variant(),
            live,
            hovered.get(),
            pressed.get(),
        );
        style
    });
    let scene: WeakSceneHandle = ctx.get_scene().downgrade();
    let caption: NodeId = ctx.reactive_text(Style::default(), move || {
        let name: &str = match d.warning.get() {
            RangeWarning::Off | RangeWarning::Canceled => SHOW_WARNING,
            RangeWarning::Pending => CANCEL_WARNING,
            RangeWarning::Visible(_) => HIDE_WARNING,
        };
        scene.with_write(
            |tree: &mut SceneTree| {
                if let Some(target) = tree.get_node_mut(node) {
                    target.set_a11y(Some(A11yProps::new(A11yRole::Button, name.to_owned())));
                }
            },
            (),
        );
        name.to_owned()
    });
    ctx.bind_style(caption, move || {
        let live: ThemeTokens = live_theme();
        let (_, color, _): (Option<Color>, Color, Option<Color>) =
            EuvButton::state_colors(variant(), live.get_palette(), false, false);
        let label: Style = label_style(base.get_text().get_font_size(), color);
        style! {
            label
            Text::Weight(FontWeight::Medium)
            Text::Align(TextAlign::Center)
            Interact::PointerEvents(PointerEvents::None)
        }
    });
    ctx.append(node, caption);
    node
}

/// Show distinct pixel counts and channel crossings before sRGB quantization.
///
/// # Arguments
///
/// - `Desk` - Current session.
/// - `&Snapshot` - Committed linear measurements.
/// - `&mut Vec<NodeId>` - Inspector rows.
fn linear_range(d: Desk, shot: &Snapshot, nodes: &mut Vec<NodeId>) {
    let selected: bool = shot.doc.selection().is_some();
    nodes.push(title(if selected { RANGE_LOCAL } else { RANGE_ALL }));
    let Some(range) = shot.range else {
        nodes.push(label(RANGE_ERROR));
        return;
    };
    let total: u64 = range.get_visible();
    if total == 0 {
        nodes.push(label(RANGE_EMPTY));
        return;
    }
    nodes.push(metric(RANGE_COUNT, &total.to_string()));
    let mut actions: Vec<NodeId> = Vec::with_capacity(2);
    for (side, name, count, action) in [
        (RangeSide::Below, BELOW, range.get_shadows(), LOW_SELECT),
        (RangeSide::Above, ABOVE, range.get_highlights(), HIGH_SELECT),
    ] {
        let share: f64 = count as f64 * 100.0 / total as f64;
        let value: String = if count > 0 && share < 0.01 {
            format!("{count} · <0.01%")
        } else if count < total && share > 99.99 {
            format!("{count} · >99.99%")
        } else {
            format!("{count} · {share:.2}%")
        };
        nodes.push(metric(name, &value));
        if count > 0 {
            actions.push(button(action, false, move || select_range(d, side)));
        }
    }
    if !actions.is_empty() {
        nodes.push(group(actions));
        nodes.push(warning_button(d));
        nodes.push(dynamic(move || {
            if !matches!(d.warning.get(), RangeWarning::Visible(_)) {
                return Vec::new();
            }
            vec![label(if d.compare.get() {
                WARNING_PAUSED
            } else {
                WARNING_KEY
            })]
        }));
        if selected {
            nodes.push(label(RANGE_INTERSECT));
        }
    }
    nodes.push(label(RANGE_SOURCE));
    nodes.push(title(RANGE_COUNTS));
    for ((name, low), high) in ['R', 'G', 'B']
        .into_iter()
        .zip(range.get_below())
        .zip(range.get_above())
    {
        nodes.push(label(&format!("{name}   {low} / {high}")));
    }
}

/// Derive nearest-rank percentiles from the existing composite histogram.
///
/// # Arguments
///
/// - `Desk` - Window owning the retained graph.
/// - `&Snapshot` - Unstretched committed composite.
///
/// # Returns
///
/// - `Vec<NodeId>` - Per-channel tonal range and endpoint shares.
fn distribution(d: Desk, shot: &Snapshot) -> Vec<NodeId> {
    let count: u64 = shot.hist[0].iter().copied().map(u64::from).sum();
    let total: usize = shot.doc.active_image().as_raw().len() / 4;
    let mut nodes: Vec<NodeId> = vec![metric(COVERAGE, &format!("{count} / {total}"))];
    if shot.doc.selection().is_some() {
        nodes.push(button(DESELECT, false, move || {
            if d.draft.get_untracked().is_some() {
                d.message(DRAFT_INFO);
            } else {
                d.edit(Edit::Deselect);
            }
        }));
    }
    if count == 0 {
        nodes.push(label(EMPTY));
        return nodes;
    }
    linear_range(d, shot, &mut nodes);
    nodes.extend([graph(d), title(RANKS)]);
    for (name, bins) in ['R', 'G', 'B'].into_iter().zip(&shot.hist) {
        let [low, mid, high]: [usize; 3] = [5, 50, 95].map(|percent: u64| {
            let mut sum: u64 = 0;
            bins.iter()
                .position(|n: &u32| {
                    sum += u64::from(*n);
                    sum * 100 >= count * percent
                })
                .unwrap_or(255)
        });
        let ratio: f64 = 100.0 / count as f64;
        nodes.push(label(&format!("{name}  {low} · {mid} · {high}")));
        nodes.push(title(&format!(
            "0   {:.2}%     /     255   {:.2}%",
            f64::from(bins[0]) * ratio,
            f64::from(bins[255]) * ratio
        )));
    }
    nodes.push(label(BIN_NOTE));
    nodes.push(button(OPEN_SCOPES_BTN, false, move || {
        d.extras.workspace.set(WorkspaceMode::Scopes);
        scopes_ui::refresh_scopes(d);
    }));
    nodes
}

/// Switch measurements without changing the document history.
///
/// # Arguments
///
/// - `Desk` - Mounted session.
///
/// # Returns
///
/// - `Vec<NodeId>` - Section chooser and reactive readings.
pub(crate) fn panel(d: Desk) -> Vec<NodeId> {
    let section: Signal<usize> = d.metric_tab;
    vec![
        tabs(&DATA_TABS, section),
        dynamic(move || {
            let Some(shot) = d.shot.try_get() else {
                return Vec::new();
            };
            match section.get() {
                LEVELS_TAB => distribution(d, &shot),
                2 => sample_pixel(d, &shot.doc, d.probe.get()),
                3 => {
                    let (w, h): (u32, u32) = shot.doc.active_image().dimensions();
                    let ram_mb: f64 = doc_memory_mb(&shot.doc);
                    let render_ms: f32 = d.extras.last_render_ms.get();
                    let (_, hist_count): (usize, usize) = shot.doc.history_position();
                    let mut rows: Vec<NodeId> = vec![
                        title(META_DOC_TITLE),
                        metric(
                            RESOLUTION,
                            &format!("{w} × {h} · {:.2} MP", f64::from(w) * f64::from(h) / 1e6),
                        ),
                        metric(META_COLOR_LBL, META_COLOR_VAL),
                        metric(
                            TELEMETRY_RAM_LBL,
                            &format!("{ram_mb:.2} MB · {} 层", shot.doc.layers().len()),
                        ),
                        metric(
                            TELEMETRY_TIME_LBL,
                            &format!("{render_ms:.1} ms · {hist_count} 步"),
                        ),
                    ];
                    let info: CameraInfo = d.camera.get();
                    if info.is_empty() {
                        rows.push(label(NO_EXIF));
                    } else {
                        rows.push(title(SOURCE_EXIF));
                        for (key, value) in info {
                            rows.extend([label(&key), title(&value)]);
                        }
                    }
                    rows
                }
                4 => history_panel(d, &shot.doc),
                _ => readings(d, &shot.doc),
            }
        }),
    ]
}

/// Display one straight-alpha sample without clipping its linear channels.
///
/// # Arguments
///
/// - `&str` - Name of the sampled plane.
/// - `&str` - Label distinguishing raw and composited alpha.
/// - `[f32; 4]` - Original linear RGBA.
///
/// # Returns
///
/// - `[NodeId; 4]` - Source heading, linear channels, display code and alpha.
fn sample_rows(name: &str, alpha: &str, rgba: [f32; 4]) -> [NodeId; 4] {
    let [r, g, b, a]: [f32; 4] = rgba;
    let [red, green, blue]: [u8; 3] = Develop::display_rgb([r, g, b]);
    [
        title(name),
        metric(SAMPLE_RGB, &format!("{r:.4}  /  {g:.4}  /  {b:.4}")),
        metric(HEX, &format!("#{red:02X}{green:02X}{blue:02X}")),
        metric(alpha, &format!("{a:.4}")),
    ]
}

/// Seed only the two white balance controls and preview the selected layer.
///
/// # Arguments
///
/// - `Desk` - Editor with a retained source-coordinate sample.
fn balance(d: Desk) {
    if d.busy.get_untracked() {
        d.message(WAIT_MSG);
        return;
    }
    let Some(shot) = d.shot.try_get_untracked() else {
        return;
    };
    let Some([temperature, tint]) = d
        .probe
        .get_untracked()
        .and_then(|(x, y): (u32, u32)| Develop::gray_card(shot.doc.active_image(), x, y))
    else {
        d.message(CARD_RETRY);
        return;
    };
    preview_reading(d, &[(TEMPERATURE_KEY, temperature), (TINT_KEY, tint)]);
}

/// Compare the active source pixel, multi-pin samplers, A/B snapshot and telemetry.
///
/// # Arguments
///
/// - `Desk` - Editor owning the development controls.
/// - `&Document` - Current document.
/// - `Option<(u32, u32)>` - Column and row in original image coordinates.
///
/// # Returns
///
/// - `Vec<NodeId>` - Multi-pin controls, telemetry card, A/B compare and raw/composite readouts.
fn sample_pixel(d: Desk, doc: &Document, at: Option<(u32, u32)>) -> Vec<NodeId> {
    let image: &Rgba32FImage = doc.active_image();
    let pin_active: bool = d.extras.pin_mode.get();
    let pins: Vec<(u32, u32)> = d.extras.color_pins.get();
    let ab_snap: Option<Arc<Snapshot>> = d.extras.ab_snapshot.get();
    let ab_on: bool = d.extras.ab_compare.get();
    let ram_mb: f64 = doc_memory_mb(doc);
    let render_ms: f32 = d.extras.last_render_ms.get();
    let (_, hist_count): (usize, usize) = doc.history_position();
    let mut nodes: Vec<NodeId> = vec![
        label(PROBE_HINT),
        equal_row(vec![
            button(PIN_ADD_BTN, pin_active, move || {
                let next: bool = !d.extras.pin_mode.get_untracked();
                let _: bool = d.extras.pin_mode.set(next);
                d.message(if next { PIN_ACTIVE_MSG } else { DONE });
            }),
            button(PIN_CLEAR_BTN, false, move || {
                let _: bool = d.extras.color_pins.set(Vec::new());
                let _: bool = d.extras.pin_mode.set(false);
                d.message(PIN_CLEARED_MSG);
            }),
        ]),
    ];
    let mut ab_btns: Vec<NodeId> = vec![button(AB_SAVE_BTN, ab_snap.is_some(), move || {
        if let Some(cur) = d.shot.try_get_untracked() {
            let _: bool = d.extras.ab_snapshot.set(Some(cur));
            d.message(AB_SAVED_MSG);
        }
    })];
    if ab_snap.is_some() {
        ab_btns.push(button(AB_TOGGLE_BTN, ab_on, move || {
            let next: bool = !d.extras.ab_compare.get_untracked();
            let _: bool = d.extras.ab_compare.set(next);
            if next {
                let _: bool = d.compare.set(false);
                let _: bool = d.extras.compare_mode.set(CompareMode::SplitWipe);
                d.message(AB_ON_MSG);
            } else {
                let _: bool = d.extras.compare_mode.set(CompareMode::Off);
                d.message(AB_OFF_MSG);
            }
        }));
    }
    nodes.push(equal_row(ab_btns));
    if let (Some(ref_a), Some(live_b)) = (ab_snap.as_ref(), d.shot.try_get_untracked()) {
        nodes.push(metric(AB_DELTA_LBL, &ab_delta_summary(ref_a, &live_b)));
    }
    nodes.extend([
        title(TELEMETRY_CARD_TITLE),
        metric(
            TELEMETRY_RAM_LBL,
            &format!("{ram_mb:.2} MB · {} 层", doc.layers().len()),
        ),
        metric(
            TELEMETRY_TIME_LBL,
            &format!("{render_ms:.1} ms · {hist_count} 步"),
        ),
    ]);
    if !pins.is_empty() {
        nodes.push(title(PIN_TABLE_TITLE));
        for (idx, (px, py)) in pins.into_iter().enumerate() {
            let Some(raw) = image.get_pixel_checked(px, py) else {
                continue;
            };
            let rgba: [f32; 4] = doc.sample_composite(px, py).unwrap_or(raw.0);
            let sample: ColorSample = ColorSample::from_linear(rgba);
            let [r8, g8, b8, _]: [u8; 4] = sample.get_srgb8();
            let [ol, oa, ob]: [f32; 3] = sample.get_oklab();
            let [cc, cm, cy, ck]: [f32; 4] = sample.get_cmyk();
            let ev: f32 = sample.get_ev_vs_gray().unwrap_or(0.0);
            nodes.extend([
                metric(
                    &format!("#{} ({px}, {py})", idx + 1),
                    &format!("{} · {:+.2} EV", sample.get_hex(), ev),
                ),
                label(&format!(
                    "Lin {:.3}/{:.3}/{:.3} · sRGB {r8}/{g8}/{b8}",
                    rgba[0], rgba[1], rgba[2]
                )),
                label(&format!(
                    "OKL {ol:.2}/{oa:+.2}/{ob:+.2} · CMYK {:.0}/{:.0}/{:.0}/{:.0}%",
                    cc * 100.0,
                    cm * 100.0,
                    cy * 100.0,
                    ck * 100.0
                )),
            ]);
        }
    }
    let Some((x, y)) = at else {
        return nodes;
    };
    let Some(pixel) = image.get_pixel_checked(x, y) else {
        return nodes;
    };
    let index: usize = y as usize * image.width() as usize + x as usize;
    let weight: &dyn Fn(Option<&[f32]>) -> String = &|plane: Option<&[f32]>| {
        plane.map_or_else(
            || ABSENT.to_owned(),
            |values: &[f32]| format!("{:.4}", values[index]),
        )
    };
    nodes.extend([
        metric(COORDS, &format!("X {x}   Y {y}")),
        button(GRAY_CARD, true, move || balance(d)),
        label(CARD_SOURCE),
    ]);
    nodes.extend(sample_rows(SOURCE_SAMPLE, SAMPLE_ALPHA, pixel.0));
    nodes.extend([
        metric(SAMPLE_MASK, &weight(doc.layers()[doc.active()].mask())),
        metric(SELECTION, &weight(doc.selection())),
    ]);
    if let Some(composite) = doc.sample_composite(x, y) {
        nodes.extend(sample_rows(MERGED_SAMPLE, MERGED_ALPHA, composite));
        let full_sample: ColorSample = ColorSample::from_linear(composite);
        nodes.extend(scopes_ui::color_sample_rows(full_sample));
    }
    nodes
}

/// Navigate the retained undo window with a single render per jump.
///
/// # Arguments
///
/// - `Desk` - Window owning the edit queue.
/// - `&Document` - Currently committed document, not a draft.
///
/// # Returns
///
/// - `Vec<NodeId>` - Newest-first grid with the current snapshot highlighted.
fn history_panel(d: Desk, doc: &Document) -> Vec<NodeId> {
    let (cursor, count): (usize, usize) = doc.history_position();
    let mut nodes: Vec<NodeId> = vec![
        title(&format!("当前 {} / {count}", cursor + 1)),
        label(BRANCH_HINT),
    ];
    let mut cells: Vec<NodeId> = Vec::with_capacity(3);
    for index in (0..count).rev() {
        cells.push(button(
            &format!("快照 {:02}", index + 1),
            index == cursor,
            move || {
                if index != cursor {
                    d.change(move |current: &mut Document| {
                        if current.seek_history(index) {
                            Ok(DONE.into())
                        } else {
                            Err(NO_CHANGE.into())
                        }
                    });
                }
            },
        ));
        if cells.len() == 3 || index == 0 {
            nodes.push(group(take(&mut cells)));
        }
    }
    let entries: &[String] = doc.history_entries();
    if !entries.is_empty() {
        nodes.push(title(HISTORY_NAMED_TITLE));
        for (i, entry) in entries.iter().enumerate().rev().take(6) {
            let mark: char = if i == cursor { '▶' } else { '·' };
            nodes.push(label(&format!("{mark} {:02}  {entry}", i + 1)));
        }
    }
    nodes
}
