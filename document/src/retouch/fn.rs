use super::*;

/// Compute soft brush radial falloff for a normalized distance `d` in `[0, 1]` and `hardness` in `[0, 1]`.
///
/// # Arguments
///
/// - `f32` - Normalized distance from stroke center.
/// - `f32` - Brush hardness (`0` soft, `1` hard).
///
/// # Returns
///
/// - `f32` - Coverage weight in `[0, 1]`.
pub(crate) fn brush_falloff(dist_norm: f32, hardness: f32) -> f32 {
    if dist_norm >= 1.0 {
        return 0.0;
    }
    let hard: f32 = hardness.clamp(0.0, 0.999);
    if dist_norm <= hard {
        return 1.0;
    }
    let t: f32 = ((dist_norm - hard) / (1.0 - hard)).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// Apply a gradient-domain seamless healing stroke from `source` to `path` on the active layer.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `(u32, u32)` - Sample origin `(sx, sy)` in active-layer pixel coordinates.
/// - `&[(u32, u32)]` - Destination stroke vertices.
/// - `f32` - Positive brush radius.
/// - `f32` - Brush hardness in `[0, 1]`.
/// - `f32` - Blend strength in `(0, 1]`.
/// - `bool` - Sample visible composite (`true`) or active layer (`false`).
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_heal_brush(
    state: &mut State,
    source_origin: (u32, u32),
    path: &[(u32, u32)],
    radius: f32,
    hardness: f32,
    strength: f32,
    sample_all: bool,
) -> Result<(), String> {
    let active: usize = state.get_active();
    if state.get_layers()[active].get_lock_pixels() {
        return Err(ERROR_PIXELS_LOCKED.to_owned());
    }
    if !radius.is_finite() || radius <= 0.0 || radius > MAX_RETOUCH_RADIUS {
        return Err(ERROR_RETOUCH_RADIUS.to_owned());
    }
    if !hardness.is_finite()
        || !(0.0..=1.0).contains(&hardness)
        || !strength.is_finite()
        || !(0.0..=1.0).contains(&strength)
        || strength <= 0.0
    {
        return Err(ERROR_RETOUCH_UNIT.to_owned());
    }
    if path.is_empty() || path.len() > MAX_STROKE_POINTS {
        return Err(ERROR_RETOUCH_PATH.to_owned());
    }
    let (w, h): (u32, u32) = state.dimensions();
    if source_origin.0 >= w || source_origin.1 >= h {
        return Err(ERROR_HEAL_BOUNDS.to_owned());
    }
    let first: (u32, u32) = path[0];
    if first.0 >= w || first.1 >= h {
        return Err(ERROR_HEAL_BOUNDS.to_owned());
    }
    let dx_off: i32 = source_origin.0 as i32 - first.0 as i32;
    let dy_off: i32 = source_origin.1 as i32 - first.1 as i32;
    let sample_img: Rgba32FImage = if sample_all {
        state.render_all()
    } else {
        state.get_layers()[active].source_image().clone()
    };
    let orig_dst: Rgba32FImage = state.get_layers()[active].source_image().clone();
    let selection: Option<Arc<[f32]>> = state.get_selection_arc();
    let mut min_x: i32 = w as i32;
    let mut max_x: i32 = 0;
    let mut min_y: i32 = h as i32;
    let mut max_y: i32 = 0;
    let pad: i32 = radius.ceil() as i32 + 2;
    for &(px, py) in path {
        if px >= w || py >= h {
            return Err(ERROR_HEAL_BOUNDS.to_owned());
        }
        min_x = min_x.min((px as i32 - pad).max(0));
        max_x = max_x.max((px as i32 + pad + 1).min(w as i32));
        min_y = min_y.min((py as i32 - pad).max(0));
        max_y = max_y.max((py as i32 + pad + 1).min(h as i32));
    }
    if min_x >= max_x || min_y >= max_y {
        return Ok(());
    }
    let bw: usize = (max_x - min_x) as usize;
    let bh: usize = (max_y - min_y) as usize;
    let mut weight_map: Vec<f32> = vec![0.0; bw * bh];
    let mut diff_sum: [f64; 3] = [0.0; 3];
    let mut ring_weight: f64 = 0.0;
    for by in 0..bh {
        let y: i32 = min_y + by as i32;
        for bx in 0..bw {
            let x: i32 = min_x + bx as i32;
            let mut min_d: f32 = f32::MAX;
            for idx in 0..path.len() {
                let a: (u32, u32) = if idx == 0 { path[0] } else { path[idx - 1] };
                let b: (u32, u32) = path[idx];
                let d: f32 = point_seg_dist(
                    x as f32,
                    y as f32,
                    (a.0 as f32, a.1 as f32),
                    (b.0 as f32, b.1 as f32),
                );
                if d < min_d {
                    min_d = d;
                }
            }
            let norm: f32 = min_d / radius;
            let w_val: f32 = brush_falloff(norm, hardness);
            weight_map[by * bw + bx] = w_val;
            if (0.7..=1.25).contains(&norm) {
                let sx: i32 = x + dx_off;
                let sy: i32 = y + dy_off;
                if (0..w as i32).contains(&sx) && (0..h as i32).contains(&sy) {
                    let s_px: [f32; 4] = sample_img.get_pixel(sx as u32, sy as u32).0;
                    let d_px: [f32; 4] = orig_dst.get_pixel(x as u32, y as u32).0;
                    let rw: f64 = f64::from(s_px[3] * d_px[3]);
                    if rw > 0.0 {
                        for c in 0..3 {
                            diff_sum[c] += (f64::from(d_px[c]) - f64::from(s_px[c])) * rw;
                        }
                        ring_weight += rw;
                    }
                }
            }
        }
    }
    let color_shift: [f32; 3] = if ring_weight > 1.0e-6 {
        [
            (diff_sum[0] / ring_weight) as f32,
            (diff_sum[1] / ring_weight) as f32,
            (diff_sum[2] / ring_weight) as f32,
        ]
    } else {
        [0.0; 3]
    };
    let lock_alpha: bool = state.get_layers()[active].get_lock_alpha();
    let target_img: &mut Rgba32FImage =
        Arc::make_mut(state.get_mut_layers()[active].get_mut_image());
    for by in 0..bh {
        let y: u32 = (min_y + by as i32) as u32;
        for bx in 0..bw {
            let x: u32 = (min_x + bx as i32) as u32;
            let raw_w: f32 = weight_map[by * bw + bx];
            if raw_w <= 0.0 {
                continue;
            }
            let sel: f32 = selection.as_ref().map_or(1.0, |s: &Arc<[f32]>| {
                s[y as usize * w as usize + x as usize]
            });
            let eff: f32 = raw_w * strength * sel;
            if eff <= 0.0 {
                continue;
            }
            let sx: i32 = x as i32 + dx_off;
            let sy: i32 = y as i32 + dy_off;
            if !(0..w as i32).contains(&sx) || !(0..h as i32).contains(&sy) {
                continue;
            }
            let s_px: [f32; 4] = sample_img.get_pixel(sx as u32, sy as u32).0;
            if s_px[3] <= 0.0 {
                continue;
            }
            let dst: &mut [f32; 4] = &mut target_img.get_pixel_mut(x, y).0;
            let blend_w: f32 = eff * s_px[3];
            for c in 0..3 {
                let healed: f32 = s_px[c] + color_shift[c];
                dst[c] = dst[c] + (healed - dst[c]) * blend_w;
            }
            if !lock_alpha && dst[3] < s_px[3] {
                dst[3] = dst[3] + (s_px[3] - dst[3]) * eff;
            }
        }
    }
    Ok(())
}

/// Automatically spot-heal a blemish by sampling the cleanest ring patch outside the spot.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `(u32, u32)` - Center of the spot to remove.
/// - `f32` - Positive spot radius.
/// - `f32` - Brush hardness in `[0, 1]`.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_spot_heal(
    state: &mut State,
    center: (u32, u32),
    radius: f32,
    hardness: f32,
) -> Result<(), String> {
    let (w, h): (u32, u32) = state.dimensions();
    if center.0 >= w || center.1 >= h {
        return Err(ERROR_HEAL_BOUNDS.to_owned());
    }
    let step: i32 = (radius * 2.1).ceil().max(2.0) as i32;
    let candidates: [(i32, i32); 8] = [
        (step, 0),
        (-step, 0),
        (0, step),
        (0, -step),
        (step, step),
        (-step, step),
        (step, -step),
        (-step, -step),
    ];
    let img: &Rgba32FImage = state.get_layers()[state.get_active()].source_image();
    let mut best: (u32, u32) = center;
    let mut best_var: f64 = f64::MAX;
    for (dx, dy) in candidates {
        let cx: i32 = center.0 as i32 + dx;
        let cy: i32 = center.1 as i32 + dy;
        if !(0..w as i32).contains(&cx) || !(0..h as i32).contains(&cy) {
            continue;
        }
        let px: [f32; 4] = img.get_pixel(cx as u32, cy as u32).0;
        let lum: f64 = f64::from(ColorMath::luminance([px[0], px[1], px[2]]));
        let nx: u32 = (cx + 1).min(w as i32 - 1) as u32;
        let ny: u32 = (cy + 1).min(h as i32 - 1) as u32;
        let px_x: [f32; 4] = img.get_pixel(nx, cy as u32).0;
        let px_y: [f32; 4] = img.get_pixel(cx as u32, ny).0;
        let lx: f64 = f64::from(ColorMath::luminance([px_x[0], px_x[1], px_x[2]]));
        let ly: f64 = f64::from(ColorMath::luminance([px_y[0], px_y[1], px_y[2]]));
        let score: f64 = (lx - lum).abs() + (ly - lum).abs();
        if score < best_var {
            best_var = score;
            best = (cx as u32, cy as u32);
        }
    }
    apply_heal_brush(state, best, &[center], radius, hardness, 1.0, false)
}

/// Apply an advanced retouching brush stroke with hardness, flow, and full tool dynamics.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `&[(f32, f32)]` - Stroke polyline vertices.
/// - `f32` - Brush radius in pixels.
/// - `f32` - Hardness in `[0, 1]`.
/// - `f32` - Flow/strength in `[0, 1]`.
/// - `[f32; 4]` - Straight-alpha linear brush color.
/// - `RetouchBrush` - Retouching tool variant.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_retouch_stroke(
    state: &mut State,
    points: &[(f32, f32)],
    radius: f32,
    hardness: f32,
    flow: f32,
    color: [f32; 4],
    tool: RetouchBrush,
) -> Result<(), String> {
    validate_color(color)?;
    if !radius.is_finite() || radius <= 0.0 || radius > MAX_RETOUCH_RADIUS {
        return Err(ERROR_RETOUCH_RADIUS.to_owned());
    }
    if !hardness.is_finite()
        || !(0.0..=1.0).contains(&hardness)
        || !flow.is_finite()
        || !(0.0..=1.0).contains(&flow)
    {
        return Err(ERROR_RETOUCH_UNIT.to_owned());
    }
    if points.is_empty()
        || points.len() > MAX_STROKE_POINTS
        || points
            .iter()
            .any(|p: &(f32, f32)| !p.0.is_finite() || !p.1.is_finite())
    {
        return Err(ERROR_RETOUCH_PATH.to_owned());
    }
    let active: usize = state.get_active();
    if !matches!(tool, RetouchBrush::Mask | RetouchBrush::Reveal)
        && state.get_layers()[active].get_lock_pixels()
    {
        return Err(ERROR_PIXELS_LOCKED.to_owned());
    }
    let dims: (u32, u32) = state.dimensions();
    let w: usize = dims.0 as usize;
    let h: usize = dims.1 as usize;
    let selection: Option<Arc<[f32]>> = state.get_selection_arc();
    if tool == RetouchBrush::Smudge {
        return apply_smudge(state, points, radius, hardness, flow);
    }
    let mut cov: Vec<f32> = vec![0.0; w * h];
    let bound: f32 = radius.ceil() + 1.0;
    for (idx, &(x, y)) in points.iter().enumerate() {
        let prev: (f32, f32) = if idx == 0 { (x, y) } else { points[idx - 1] };
        let min_x: i32 = (x.min(prev.0) - bound).floor().max(0.0) as i32;
        let max_x: i32 = (x.max(prev.0) + bound).ceil().min(dims.0 as f32) as i32;
        let min_y: i32 = (y.min(prev.1) - bound).floor().max(0.0) as i32;
        let max_y: i32 = (y.max(prev.1) + bound).ceil().min(dims.1 as f32) as i32;
        for py in min_y..max_y {
            for px in min_x..max_x {
                let d: f32 = point_seg_dist(px as f32 + 0.5, py as f32 + 0.5, prev, (x, y));
                let val: f32 = brush_falloff(d / radius, hardness);
                let slot: &mut f32 = &mut cov[py as usize * w + px as usize];
                *slot = slot.max(val);
            }
        }
    }
    if matches!(tool, RetouchBrush::Mask | RetouchBrush::Reveal) {
        let reveal: bool = tool == RetouchBrush::Reveal;
        let layer: &mut Layer = &mut state.get_mut_layers()[active];
        if reveal && layer.mask.is_none() {
            return Ok(());
        }
        let mask_arc: &mut Arc<[f32]> = layer.mask.get_or_insert_with(|| vec![1.0; w * h].into());
        let mask_slice: &mut [f32] = Arc::make_mut(mask_arc);
        for (i, slot) in mask_slice.iter_mut().enumerate() {
            let sel: f32 = selection.as_ref().map_or(1.0, |s: &Arc<[f32]>| s[i]);
            let eff: f32 = cov[i] * flow * color[3] * sel;
            if eff > 0.0 {
                *slot = if reveal {
                    *slot + (1.0 - *slot) * eff
                } else {
                    *slot * (1.0 - eff)
                };
            }
        }
        layer.set_mask_enabled(true);
        return Ok(());
    }
    let snapshot: Option<Rgba32FImage> = matches!(tool, RetouchBrush::Blur | RetouchBrush::Sharpen)
        .then(|| state.get_layers()[active].source_image().clone());
    let lock_alpha: bool = state.get_layers()[active].get_lock_alpha();
    let image: &mut Rgba32FImage = Arc::make_mut(state.get_mut_layers()[active].get_mut_image());
    for y in 0..h {
        for x in 0..w {
            let idx: usize = y * w + x;
            let sel: f32 = selection.as_ref().map_or(1.0, |s: &Arc<[f32]>| s[idx]);
            let eff: f32 = cov[idx] * flow * sel;
            if eff <= 0.0 {
                continue;
            }
            let px: &mut [f32; 4] = &mut image.get_pixel_mut(x as u32, y as u32).0;
            let orig_a: f32 = px[3];
            match tool {
                RetouchBrush::Brush => {
                    let src: [f32; 4] = [color[0], color[1], color[2], color[3] * eff];
                    *px = BlendMode::Normal.composite_pixel(*px, src, x as u32, y as u32);
                    if lock_alpha {
                        px[3] = orig_a;
                    }
                }
                RetouchBrush::Eraser => {
                    if !lock_alpha {
                        px[3] = (px[3] * (1.0 - eff * color[3])).clamp(0.0, 1.0);
                    }
                }
                RetouchBrush::Dodge => {
                    let gain: f32 = 1.0 / (1.0 - 0.35 * eff * color[3]).max(0.1);
                    for channel in px.iter_mut().take(3) {
                        *channel *= gain;
                    }
                }
                RetouchBrush::Burn => {
                    let gain: f32 = (1.0 - 0.35 * eff * color[3]).max(0.0);
                    for channel in px.iter_mut().take(3) {
                        *channel *= gain;
                    }
                }
                RetouchBrush::SpongeSaturate | RetouchBrush::SpongeDesaturate => {
                    let lum: f32 = ColorMath::luminance([px[0], px[1], px[2]]);
                    let delta: f32 = if tool == RetouchBrush::SpongeSaturate {
                        1.0 + 0.6 * eff * color[3]
                    } else {
                        (1.0 - 0.6 * eff * color[3]).max(0.0)
                    };
                    for channel in px.iter_mut().take(3) {
                        *channel = lum + (*channel - lum) * delta;
                    }
                }
                RetouchBrush::Blur | RetouchBrush::Sharpen => {
                    if let Some(src_img) = snapshot.as_ref() {
                        let avg: [f32; 3] = local_mean_3x3(src_img, x as u32, y as u32);
                        let amt: f32 = eff * color[3];
                        for c in 0..3 {
                            px[c] = if tool == RetouchBrush::Blur {
                                px[c] + (avg[c] - px[c]) * amt
                            } else {
                                px[c] + (px[c] - avg[c]) * amt * 1.5
                            };
                        }
                    }
                }
                RetouchBrush::Smudge | RetouchBrush::Mask | RetouchBrush::Reveal => {}
            }
        }
    }
    Ok(())
}

/// Apply a directional smudge stroke carrying local color along the stroke path.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `&[(f32, f32)]` - Stroke path vertices.
/// - `f32` - Brush radius.
/// - `f32` - Brush hardness in `[0, 1]`.
/// - `f32` - Smudge strength in `[0, 1]`.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status.
fn apply_smudge(
    state: &mut State,
    points: &[(f32, f32)],
    radius: f32,
    hardness: f32,
    strength: f32,
) -> Result<(), String> {
    if points.len() < 2 || strength <= 0.0 {
        return Ok(());
    }
    let active: usize = state.get_active();
    let (w, h): (u32, u32) = state.dimensions();
    let selection: Option<Arc<[f32]>> = state.get_selection_arc();
    let lock_alpha: bool = state.get_layers()[active].get_lock_alpha();
    let image: &mut Rgba32FImage = Arc::make_mut(state.get_mut_layers()[active].get_mut_image());
    let step_px: f32 = (radius * 0.25).max(1.0);
    let mut prev: (f32, f32) = points[0];
    for &next in &points[1..] {
        let dx: f32 = next.0 - prev.0;
        let dy: f32 = next.1 - prev.1;
        let dist: f32 = (dx * dx + dy * dy).sqrt();
        let steps: usize = (dist / step_px).ceil().max(1.0) as usize;
        let mut last: (f32, f32) = prev;
        for s in 1..=steps {
            let t: f32 = s as f32 / steps as f32;
            let cur: (f32, f32) = (prev.0 + dx * t, prev.1 + dy * t);
            let sdx: f32 = cur.0 - last.0;
            let sdy: f32 = cur.1 - last.1;
            let min_x: i32 = (cur.0 - radius).floor().max(0.0) as i32;
            let max_x: i32 = (cur.0 + radius).ceil().min(w as f32) as i32;
            let min_y: i32 = (cur.1 - radius).floor().max(0.0) as i32;
            let max_y: i32 = (cur.1 + radius).ceil().min(h as f32) as i32;
            let mut updates: Vec<(u32, u32, [f32; 4])> = Vec::new();
            for py in min_y..max_y {
                for px in min_x..max_x {
                    let d: f32 = ((px as f32 + 0.5 - cur.0).powi(2)
                        + (py as f32 + 0.5 - cur.1).powi(2))
                    .sqrt();
                    let falloff: f32 = brush_falloff(d / radius, hardness);
                    if falloff <= 0.0 {
                        continue;
                    }
                    let sel: f32 = selection.as_ref().map_or(1.0, |s: &Arc<[f32]>| {
                        s[py as usize * w as usize + px as usize]
                    });
                    let eff: f32 = falloff * strength * sel;
                    if eff <= 0.0 {
                        continue;
                    }
                    let sample: [f32; 4] = Resampler::sample(
                        image,
                        px as f32 - sdx,
                        py as f32 - sdy,
                        ResampleFilter::Bilinear,
                        true,
                    );
                    let cur_px: [f32; 4] = image.get_pixel(px as u32, py as u32).0;
                    let mut mixed: [f32; 4] = cur_px;
                    for c in 0..3 {
                        mixed[c] = cur_px[c] + (sample[c] - cur_px[c]) * eff;
                    }
                    if !lock_alpha {
                        mixed[3] = (cur_px[3] + (sample[3] - cur_px[3]) * eff).clamp(0.0, 1.0);
                    }
                    updates.push((px as u32, py as u32, mixed));
                }
            }
            for (px, py, val) in updates {
                image.put_pixel(px, py, Rgba(val));
            }
            last = cur;
        }
        prev = next;
    }
    Ok(())
}

/// Compute a 3x3 local mean RGB for blur and sharpen retouch brushes.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Snapshot image.
/// - `u32` - Center pixel X.
/// - `u32` - Center pixel Y.
///
/// # Returns
///
/// - `[f32; 3]` - Local 3x3 mean linear RGB.
fn local_mean_3x3(image: &Rgba32FImage, cx: u32, cy: u32) -> [f32; 3] {
    let w: i32 = image.width() as i32;
    let h: i32 = image.height() as i32;
    let mut sum: [f32; 3] = [0.0; 3];
    let mut count: f32 = 0.0;
    for dy in -1..=1 {
        let ny: i32 = (cy as i32 + dy).clamp(0, h - 1);
        for dx in -1..=1 {
            let nx: i32 = (cx as i32 + dx).clamp(0, w - 1);
            let px: [f32; 4] = image.get_pixel(nx as u32, ny as u32).0;
            for c in 0..3 {
                sum[c] += px[c];
            }
            count += 1.0;
        }
    }
    [sum[0] / count, sum[1] / count, sum[2] / count]
}

/// Shortest Euclidean distance from a point to a line segment.
///
/// # Arguments
///
/// - `f32` - Point X coordinate.
/// - `f32` - Point Y coordinate.
/// - `(f32, f32)` - Segment start.
/// - `(f32, f32)` - Segment end.
///
/// # Returns
///
/// - `f32` - Shortest distance in pixels.
fn point_seg_dist(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let dx: f32 = b.0 - a.0;
    let dy: f32 = b.1 - a.1;
    let len_sq: f32 = dx * dx + dy * dy;
    let t: f32 = if len_sq <= f32::EPSILON {
        0.0
    } else {
        (((px - a.0) * dx + (py - a.1) * dy) / len_sq).clamp(0.0, 1.0)
    };
    ((px - (a.0 + t * dx)).powi(2) + (py - (a.1 + t * dy)).powi(2)).sqrt()
}

/// Applies direct pixel-preserving Clone Stamp sampling the full visible composite.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `(u32, u32)` - Sample origin `(sx, sy)` in pixel coordinates.
/// - `&[(u32, u32)]` - Destination stroke vertices.
/// - `f32` - Positive brush radius.
/// - `f32` - Brush hardness in `[0, 1]`.
/// - `f32` - Clone opacity in `(0, 1]`.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_clone_stamp_composite(
    state: &mut State,
    source_origin: (u32, u32),
    path: &[(u32, u32)],
    radius: f32,
    hardness: f32,
    opacity: f32,
) -> Result<(), String> {
    let active: usize = state.get_active();
    if state.get_layers()[active].get_lock_pixels() {
        return Err(ERROR_PIXELS_LOCKED.to_owned());
    }
    if !radius.is_finite() || radius <= 0.0 || radius > MAX_RETOUCH_RADIUS {
        return Err(ERROR_RETOUCH_RADIUS.to_owned());
    }
    if !hardness.is_finite()
        || !(0.0..=1.0).contains(&hardness)
        || !opacity.is_finite()
        || !(0.0..=1.0).contains(&opacity)
        || opacity <= 0.0
    {
        return Err(ERROR_RETOUCH_UNIT.to_owned());
    }
    if path.is_empty() || path.len() > MAX_STROKE_POINTS {
        return Err(ERROR_RETOUCH_PATH.to_owned());
    }
    let (w, h): (u32, u32) = state.dimensions();
    if source_origin.0 >= w || source_origin.1 >= h || path[0].0 >= w || path[0].1 >= h {
        return Err(ERROR_HEAL_BOUNDS.to_owned());
    }
    let dx_off: i32 = source_origin.0 as i32 - path[0].0 as i32;
    let dy_off: i32 = source_origin.1 as i32 - path[0].1 as i32;
    let sample_img: Rgba32FImage = state.render_all();
    let selection: Option<Arc<[f32]>> = state.get_selection_arc();
    let mut min_x: i32 = w as i32;
    let mut max_x: i32 = 0;
    let mut min_y: i32 = h as i32;
    let mut max_y: i32 = 0;
    let pad: i32 = radius.ceil() as i32 + 1;
    for &(px, py) in path {
        if px >= w || py >= h {
            return Err(ERROR_HEAL_BOUNDS.to_owned());
        }
        min_x = min_x.min((px as i32 - pad).max(0));
        max_x = max_x.max((px as i32 + pad + 1).min(w as i32));
        min_y = min_y.min((py as i32 - pad).max(0));
        max_y = max_y.max((py as i32 + pad + 1).min(h as i32));
    }
    if min_x >= max_x || min_y >= max_y {
        return Ok(());
    }
    let lock_alpha: bool = state.get_layers()[active].get_lock_alpha();
    let target_img: &mut Rgba32FImage =
        Arc::make_mut(state.get_mut_layers()[active].get_mut_image());
    for y_i in min_y..max_y {
        for x_i in min_x..max_x {
            let mut min_d: f32 = f32::MAX;
            for idx in 0..path.len() {
                let a: (u32, u32) = if idx == 0 { path[0] } else { path[idx - 1] };
                let b: (u32, u32) = path[idx];
                let d: f32 = point_seg_dist(
                    x_i as f32,
                    y_i as f32,
                    (a.0 as f32, a.1 as f32),
                    (b.0 as f32, b.1 as f32),
                );
                if d < min_d {
                    min_d = d;
                }
            }
            let w_val: f32 = brush_falloff(min_d / radius, hardness);
            if w_val <= 0.0 {
                continue;
            }
            let x: u32 = x_i as u32;
            let y: u32 = y_i as u32;
            let sel: f32 = selection.as_ref().map_or(1.0, |s: &Arc<[f32]>| {
                s[y as usize * w as usize + x as usize]
            });
            let eff: f32 = w_val * opacity * sel;
            if eff <= 0.0 {
                continue;
            }
            let sx: i32 = x_i + dx_off;
            let sy: i32 = y_i + dy_off;
            if !(0..w as i32).contains(&sx) || !(0..h as i32).contains(&sy) {
                continue;
            }
            let s_px: [f32; 4] = sample_img.get_pixel(sx as u32, sy as u32).0;
            if s_px[3] <= 0.0 {
                continue;
            }
            let dst: &mut [f32; 4] = &mut target_img.get_pixel_mut(x, y).0;
            let blend_w: f32 = eff * s_px[3];
            for c in 0..3 {
                dst[c] = dst[c] + (s_px[c] - dst[c]) * blend_w;
            }
            if !lock_alpha && dst[3] < s_px[3] {
                dst[3] = dst[3] + (s_px[3] - dst[3]) * eff;
            }
        }
    }
    Ok(())
}

/// Applies separable box blur to RGB channels while preserving exact alpha.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source image.
/// - `usize` - Blur radius in pixels.
///
/// # Returns
///
/// - `Rgba32FImage` - Low-pass filtered image.
fn separable_box_blur_rgb(src: &Rgba32FImage, radius: usize) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = src.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    let win: f64 = (radius * 2 + 1) as f64;
    let r: isize = radius as isize;
    let src_px: &[[f32; 4]] = src.as_raw().as_chunks::<4>().0;
    let mut horiz: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    horiz
        .as_mut()
        .as_chunks_mut::<4>()
        .0
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
            let srow: &[[f32; 4]] = &src_px[y * w..(y + 1) * w];
            let mut acc: [f64; 3] = [0.0; 3];
            for dx in -r..=r {
                let sx: usize = dx.clamp(0, w as isize - 1) as usize;
                for c in 0..3 {
                    acc[c] += f64::from(srow[sx][c]);
                }
            }
            for (x, slot) in row.iter_mut().enumerate() {
                for c in 0..3 {
                    slot[c] = (acc[c] / win) as f32;
                }
                slot[3] = srow[x][3];
                let leave: usize = (x as isize - r).clamp(0, w as isize - 1) as usize;
                let enter: usize = (x as isize + r + 1).clamp(0, w as isize - 1) as usize;
                for c in 0..3 {
                    acc[c] += f64::from(srow[enter][c]) - f64::from(srow[leave][c]);
                }
            }
        });
    let h_px: &[[f32; 4]] = horiz.as_raw().as_chunks::<4>().0;
    let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    out.as_mut()
        .as_chunks_mut::<4>()
        .0
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
            let y0: usize = y.saturating_sub(radius);
            let y1: usize = (y + radius).min(h - 1);
            let pad_top: usize = radius.saturating_sub(y);
            let pad_bot: usize = (y + radius).saturating_sub(h - 1);
            for (x, slot) in row.iter_mut().enumerate() {
                let mut acc: [f64; 3] = [0.0; 3];
                if pad_top > 0 {
                    let top_px: [f32; 4] = h_px[x];
                    for c in 0..3 {
                        acc[c] += f64::from(top_px[c]) * pad_top as f64;
                    }
                }
                for sy in y0..=y1 {
                    let p: [f32; 4] = h_px[sy * w + x];
                    for c in 0..3 {
                        acc[c] += f64::from(p[c]);
                    }
                }
                if pad_bot > 0 {
                    let bot_px: [f32; 4] = h_px[(h - 1) * w + x];
                    for c in 0..3 {
                        acc[c] += f64::from(bot_px[c]) * pad_bot as f64;
                    }
                }
                for c in 0..3 {
                    slot[c] = (acc[c] / win) as f32;
                }
                slot[3] = h_px[y * w + x][3];
            }
        });
    out
}

/// Splits the active layer into lossless Low-Frequency (color/tone) and High-Frequency (`LinearLight`) layers.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `u32` - Separation blur radius in `1..=64`.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_frequency_separation(state: &mut State, radius: u32) -> Result<(), String> {
    if radius == 0 || radius > MAX_FREQ_SEP_RADIUS {
        return Err(ERROR_FREQ_SEP_RADIUS.to_owned());
    }
    if state.get_layers().len() + 2 > MAX_LAYERS {
        return Err(ERROR_FREQ_LAYER_LIMIT.to_owned());
    }
    let active: usize = state.get_active();
    let orig: Rgba32FImage = state.get_layers()[active].baked_image();
    let r: usize = radius as usize;
    let low_pass1: Rgba32FImage = separable_box_blur_rgb(&orig, r);
    let low_img: Rgba32FImage = separable_box_blur_rgb(&low_pass1, r);
    let (w, h): (u32, u32) = orig.dimensions();
    let mut high_img: Rgba32FImage = Rgba32FImage::new(w, h);
    let orig_px: &[[f32; 4]] = orig.as_raw().as_chunks::<4>().0;
    let low_px: &[[f32; 4]] = low_img.as_raw().as_chunks::<4>().0;
    high_img
        .as_mut()
        .as_chunks_mut::<4>()
        .0
        .par_iter_mut()
        .enumerate()
        .for_each(|(i, dst): (usize, &mut [f32; 4])| {
            let o: [f32; 4] = orig_px[i];
            let l: [f32; 4] = low_px[i];
            dst[0] = (o[0] - l[0]) * 0.5 + 0.5;
            dst[1] = (o[1] - l[1]) * 0.5 + 0.5;
            dst[2] = (o[2] - l[2]) * 0.5 + 0.5;
            dst[3] = o[3];
        });
    let low_layer: Layer =
        Layer::new(LAYER_FREQ_LOW.to_owned(), true, 1.0, Blend::Normal, low_img)?;
    let high_layer: Layer = Layer::new(
        LAYER_FREQ_HIGH.to_owned(),
        true,
        1.0,
        Blend::LinearLight,
        high_img,
    )?;
    state.get_mut_layers()[active].set_visible(false);
    let insert_at: usize = active + 1;
    state.get_mut_layers().insert(insert_at, low_layer);
    state.get_mut_layers().insert(insert_at + 1, high_layer);
    state.set_active(insert_at + 1);
    Ok(())
}
