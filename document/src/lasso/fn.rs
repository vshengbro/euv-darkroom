use super::*;

/// Rasterize a freehand or polygonal lasso path with 4x4 supersampled anti-aliasing.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `&[(f32, f32)]` - Ordered polygon vertices (auto-closed).
/// - `SelectionOp` - Combination operation against existing selection.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_lasso(
    state: &mut State,
    vertices: &[(f32, f32)],
    op: SelectionOp,
) -> Result<(), String> {
    if vertices.len() < 3
        || vertices.len() > MAX_STROKE_POINTS
        || vertices
            .iter()
            .any(|p: &(f32, f32)| !p.0.is_finite() || !p.1.is_finite())
    {
        return Err(ERROR_LASSO_POINTS.to_owned());
    }
    let (w, h): (u32, u32) = state.dimensions();
    let w_usize: usize = w as usize;
    let h_usize: usize = h as usize;
    let mut min_y: f32 = f32::MAX;
    let mut max_y: f32 = f32::MIN;
    for &(_, y) in vertices {
        min_y = min_y.min(y);
        max_y = max_y.max(y);
    }
    let y0: usize = min_y.floor().max(0.0) as usize;
    let y1: usize = (max_y.ceil().min(h as f32).max(0.0)) as usize;
    let mut coverage: Vec<f32> = vec![0.0; w_usize * h_usize];
    if y0 < y1 {
        let sub_offsets: [f32; 4] = [0.125, 0.375, 0.625, 0.875];
        coverage[y0 * w_usize..y1 * w_usize]
            .par_chunks_exact_mut(w_usize)
            .enumerate()
            .for_each(|(row_rel, row_out): (usize, &mut [f32])| {
                let py: usize = y0 + row_rel;
                let mut intersections: Vec<f32> = Vec::with_capacity(16);
                for &sy_off in &sub_offsets {
                    let sy: f32 = py as f32 + sy_off;
                    intersections.clear();
                    let n: usize = vertices.len();
                    for i in 0..n {
                        let a: (f32, f32) = vertices[i];
                        let b: (f32, f32) = vertices[(i + 1) % n];
                        if (a.1 <= sy && b.1 > sy) || (b.1 <= sy && a.1 > sy) {
                            let t: f32 = (sy - a.1) / (b.1 - a.1);
                            intersections.push(a.0 + t * (b.0 - a.0));
                        }
                    }
                    intersections.sort_by(|a: &f32, b: &f32| a.total_cmp(b));
                    for pair in intersections.as_chunks::<2>().0 {
                        let x_start: f32 = pair[0].max(0.0);
                        let x_end: f32 = pair[1].min(w as f32);
                        if x_start >= x_end {
                            continue;
                        }
                        let ix0: usize = x_start.floor() as usize;
                        let ix1: usize = x_end.ceil().min(w as f32) as usize;
                        for (rel_x, slot) in row_out[ix0..ix1].iter_mut().enumerate() {
                            let px: usize = ix0 + rel_x;
                            let mut hits: u32 = 0;
                            for &sx_off in &sub_offsets {
                                let sx: f32 = px as f32 + sx_off;
                                if sx >= x_start && sx < x_end {
                                    hits += 1;
                                }
                            }
                            *slot += hits as f32 / 16.0;
                        }
                    }
                }
            });
    }
    let merged: Vec<f32> = merge_selection_op(state.get_selection_ref(), coverage, op)?;
    state.set_selection(Some(Arc::from(merged)));
    Ok(())
}

/// Run coordinate-based Magic Wand selection at `(x, y)` on active layer or visible composite.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `(u32, u32)` - Seed pixel coordinate.
/// - `f32` - Per-channel linear tolerance in `[0, 1]`.
/// - `bool` - Restrict to 4-connected contiguous region when `true`.
/// - `bool` - Sample visible composite (`true`) or active layer (`false`).
/// - `SelectionOp` - Combination operation against existing selection.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_magic_wand(
    state: &mut State,
    seed: (u32, u32),
    tolerance: f32,
    contiguous: bool,
    sample_all: bool,
    op: SelectionOp,
) -> Result<(), String> {
    let (w, h): (u32, u32) = state.dimensions();
    if seed.0 >= w || seed.1 >= h || !tolerance.is_finite() || !(0.0..=1.0).contains(&tolerance) {
        return Err(ERROR_WAND_PARAMS.to_owned());
    }
    let source: Rgba32FImage = if sample_all {
        state.render_all()
    } else {
        state.get_layers()[state.get_active()]
            .source_image()
            .clone()
    };
    let target: [f32; 4] = source.get_pixel(seed.0, seed.1).0;
    let w_usize: usize = w as usize;
    let h_usize: usize = h as usize;
    let raw: &[f32] = source.as_raw();
    let matches: Vec<bool> = raw
        .as_chunks::<4>()
        .0
        .par_iter()
        .map(|px: &[f32; 4]| {
            (px[0] - target[0]).abs() <= tolerance
                && (px[1] - target[1]).abs() <= tolerance
                && (px[2] - target[2]).abs() <= tolerance
                && (px[3] - target[3]).abs() <= tolerance
        })
        .collect();
    let mut coverage: Vec<f32> = vec![0.0; w_usize * h_usize];
    if contiguous {
        let start: usize = seed.1 as usize * w_usize + seed.0 as usize;
        if matches[start] {
            let mut visited: Vec<bool> = vec![false; w_usize * h_usize];
            visited[start] = true;
            let mut stack: Vec<usize> = vec![start];
            while let Some(idx) = stack.pop() {
                coverage[idx] = 1.0;
                let x: usize = idx % w_usize;
                let y: usize = idx / w_usize;
                if x > 0 {
                    let n: usize = idx - 1;
                    if !visited[n] && matches[n] {
                        visited[n] = true;
                        stack.push(n);
                    }
                }
                if x + 1 < w_usize {
                    let n: usize = idx + 1;
                    if !visited[n] && matches[n] {
                        visited[n] = true;
                        stack.push(n);
                    }
                }
                if y > 0 {
                    let n: usize = idx - w_usize;
                    if !visited[n] && matches[n] {
                        visited[n] = true;
                        stack.push(n);
                    }
                }
                if y + 1 < h_usize {
                    let n: usize = idx + w_usize;
                    if !visited[n] && matches[n] {
                        visited[n] = true;
                        stack.push(n);
                    }
                }
            }
        }
    } else {
        for (dst, &matched) in coverage.iter_mut().zip(matches.iter()) {
            if matched {
                *dst = 1.0;
            }
        }
    }
    let merged: Vec<f32> = merge_selection_op(state.get_selection_ref(), coverage, op)?;
    state.set_selection(Some(Arc::from(merged)));
    Ok(())
}

/// Apply an arbitrary multi-stop Photoshop Gradient Fill onto the active layer.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `(f32, f32)` - Start point `(x0, y0)` in pixels.
/// - `(f32, f32)` - End point `(x1, y1)` in pixels.
/// - `GradientFillShape` - Gradient geometry.
/// - `&[(f32, [f32; 4])]` - Sorted color stops `(position in 0..=1, linear RGBA)`.
/// - `f32` - Overall gradient opacity in `[0, 1]`.
/// - `Blend` - Compositing blend mode.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_gradient_fill(
    state: &mut State,
    start: (f32, f32),
    end: (f32, f32),
    shape: GradientFillShape,
    stops: &[(f32, [f32; 4])],
    opacity: f32,
    blend: Blend,
) -> Result<(), String> {
    let active: usize = state.get_active();
    if state.get_layers()[active].get_lock_pixels() {
        return Err(ERROR_PIXELS_LOCKED.to_owned());
    }
    let dx: f32 = end.0 - start.0;
    let dy: f32 = end.1 - start.1;
    let len_sq: f32 = dx * dx + dy * dy;
    if !len_sq.is_finite()
        || len_sq <= 1.0e-6
        || !opacity.is_finite()
        || !(0.0..=1.0).contains(&opacity)
        || stops.len() < 2
    {
        return Err(ERROR_GRADIENT_FILL.to_owned());
    }
    for &(pos, color) in stops {
        if !pos.is_finite() || !(0.0..=1.0).contains(&pos) {
            return Err(ERROR_GRADIENT_FILL.to_owned());
        }
        validate_color(color)?;
    }
    let mut sorted: Vec<(f32, [f32; 4])> = stops.to_vec();
    sorted.sort_by(|a: &(f32, [f32; 4]), b: &(f32, [f32; 4])| a.0.total_cmp(&b.0));
    let len: f32 = len_sq.sqrt();
    let base_angle: f32 = dy.atan2(dx);
    let (w, _): (u32, u32) = state.dimensions();
    let w_usize: usize = w as usize;
    let selection: Option<Arc<[f32]>> = state.get_selection_arc();
    let lock_alpha: bool = state.get_layers()[active].get_lock_alpha();
    let mode: BlendMode = blend.to_core_mode();
    let image: &mut Rgba32FImage = Arc::make_mut(state.get_mut_layers()[active].get_mut_image());
    image
        .as_mut()
        .par_chunks_exact_mut(w_usize * 4)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [f32])| {
            let py: f32 = y as f32 + 0.5;
            for x in 0..w_usize {
                let px: f32 = x as f32 + 0.5;
                let rx: f32 = px - start.0;
                let ry: f32 = py - start.1;
                let t: f32 = match shape {
                    GradientFillShape::Linear => ((rx * dx + ry * dy) / len_sq).clamp(0.0, 1.0),
                    GradientFillShape::Radial => ((rx * rx + ry * ry).sqrt() / len).clamp(0.0, 1.0),
                    GradientFillShape::Angle => {
                        let a: f32 = (ry.atan2(rx) - base_angle).rem_euclid(TAU);
                        a / TAU
                    }
                    GradientFillShape::Reflected => {
                        ((rx * dx + ry * dy) / len_sq).abs().clamp(0.0, 1.0)
                    }
                    GradientFillShape::Diamond => {
                        let ux: f32 = (rx * dx + ry * dy).abs() / len_sq;
                        let uy: f32 = (-rx * dy + ry * dx).abs() / len_sq;
                        (ux + uy).clamp(0.0, 1.0)
                    }
                };
                let mut src: [f32; 4] = sample_stops(&sorted, t);
                let sel: f32 = selection
                    .as_ref()
                    .map_or(1.0, |s: &Arc<[f32]>| s[y * w_usize + x]);
                src[3] *= opacity * sel;
                if src[3] <= 0.0 {
                    continue;
                }
                let base: usize = x * 4;
                let dst: [f32; 4] = [row[base], row[base + 1], row[base + 2], row[base + 3]];
                let mut out: [f32; 4] = mode.composite_pixel(dst, src, x as u32, y as u32);
                if lock_alpha {
                    out[3] = dst[3];
                }
                row[base..base + 4].copy_from_slice(&out);
            }
        });
    Ok(())
}

/// Evaluate linear interpolation along a sorted gradient color ramp.
///
/// # Arguments
///
/// - `&[(f32, [f32; 4])]` - Sorted gradient color stops.
/// - `f32` - Sample position in `[0, 1]`.
///
/// # Returns
///
/// - `[f32; 4]` - Interpolated straight-alpha RGBA color.
fn sample_stops(stops: &[(f32, [f32; 4])], t: f32) -> [f32; 4] {
    if t <= stops[0].0 {
        return stops[0].1;
    }
    let last: usize = stops.len() - 1;
    if t >= stops[last].0 {
        return stops[last].1;
    }
    for pair in stops.windows(2) {
        let (p0, c0): (f32, [f32; 4]) = pair[0];
        let (p1, c1): (f32, [f32; 4]) = pair[1];
        if t >= p0 && t <= p1 {
            let span: f32 = (p1 - p0).max(1.0e-6);
            let u: f32 = ((t - p0) / span).clamp(0.0, 1.0);
            return [
                c0[0] + (c1[0] - c0[0]) * u,
                c0[1] + (c1[1] - c0[1]) * u,
                c0[2] + (c1[2] - c0[2]) * u,
                c0[3] + (c1[3] - c0[3]) * u,
            ];
        }
    }
    stops[last].1
}

/// Combine newly computed selection coverage with an existing selection using `SelectionOp`.
///
/// # Arguments
///
/// - `Option<&[f32]>` - Existing document selection.
/// - `Vec<f32>` - Newly computed coverage plane.
/// - `SelectionOp` - Combination operator.
///
/// # Returns
///
/// - `Result<Vec<f32>, String>` - Combined selection coverage or missing-prior error.
pub(crate) fn merge_selection_op(
    prior: Option<&[f32]>,
    mut fresh: Vec<f32>,
    op: SelectionOp,
) -> Result<Vec<f32>, String> {
    if op == SelectionOp::Replace {
        return Ok(fresh);
    }
    let Some(existing) = prior else {
        return Err(ERROR_SELECTION_REQUIRED.to_owned());
    };
    for (slot, &old) in fresh.iter_mut().zip(existing.iter()) {
        *slot = match op {
            SelectionOp::Replace => *slot,
            SelectionOp::Add => old.max(*slot),
            SelectionOp::Intersect => old * *slot,
            SelectionOp::Subtract => old * (1.0 - *slot),
        };
    }
    Ok(fresh)
}

/// Computes an O(1)-per-pixel separable sliding box mean over a scalar plane.
///
/// # Arguments
///
/// - `&[f32]` - Row-major input plane of length `w * h`.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `usize` - Window radius in pixels.
///
/// # Returns
///
/// - `Vec<f32>` - Box-averaged scalar plane.
fn box_mean_plane(src: &[f32], w: usize, h: usize, radius: usize) -> Vec<f32> {
    let win: f64 = (radius * 2 + 1) as f64;
    let r: isize = radius as isize;
    let mut horiz: Vec<f32> = vec![0.0; w * h];
    horiz
        .par_chunks_exact_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [f32])| {
            let srow: &[f32] = &src[y * w..(y + 1) * w];
            let mut acc: f64 = 0.0;
            for dx in -r..=r {
                let sx: usize = dx.clamp(0, w as isize - 1) as usize;
                acc += f64::from(srow[sx]);
            }
            for (x, slot) in row.iter_mut().enumerate() {
                *slot = (acc / win) as f32;
                let leave: usize = (x as isize - r).clamp(0, w as isize - 1) as usize;
                let enter: usize = (x as isize + r + 1).clamp(0, w as isize - 1) as usize;
                acc += f64::from(srow[enter]) - f64::from(srow[leave]);
            }
        });
    let mut out: Vec<f32> = vec![0.0; w * h];
    out.par_chunks_exact_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [f32])| {
            let y0: usize = y.saturating_sub(radius);
            let y1: usize = (y + radius).min(h - 1);
            let pad_top: usize = radius.saturating_sub(y);
            let pad_bot: usize = (y + radius).saturating_sub(h - 1);
            for (x, slot) in row.iter_mut().enumerate() {
                let mut acc: f64 = 0.0;
                if pad_top > 0 {
                    acc += f64::from(horiz[x]) * pad_top as f64;
                }
                for sy in y0..=y1 {
                    acc += f64::from(horiz[sy * w + x]);
                }
                if pad_bot > 0 {
                    acc += f64::from(horiz[(h - 1) * w + x]) * pad_bot as f64;
                }
                *slot = (acc / win) as f32;
            }
        });
    out
}

/// Executes one He-Sun-Tang linear-time guided filter pass on scalar plane `p` guided by `guide`.
///
/// # Arguments
///
/// - `&[f32]` - Guidance luminance plane.
/// - `&[f32]` - Input selection coverage plane.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `usize` - Window radius in pixels.
/// - `f32` - Regularization variance `eps`.
///
/// # Returns
///
/// - `Vec<f32>` - Filtered selection coverage plane in `[0, 1]`.
fn guided_filter_pass(
    guide: &[f32],
    p: &[f32],
    w: usize,
    h: usize,
    radius: usize,
    eps: f32,
) -> Vec<f32> {
    let n: usize = w * h;
    let mean_i: Vec<f32> = box_mean_plane(guide, w, h, radius);
    let mean_p: Vec<f32> = box_mean_plane(p, w, h, radius);
    let ii: Vec<f32> = guide.par_iter().map(|&v: &f32| v * v).collect();
    let ip: Vec<f32> = guide
        .par_iter()
        .zip(p.par_iter())
        .map(|(&g, &m): (&f32, &f32)| g * m)
        .collect();
    let corr_i: Vec<f32> = box_mean_plane(&ii, w, h, radius);
    let corr_ip: Vec<f32> = box_mean_plane(&ip, w, h, radius);
    let mut a_plane: Vec<f32> = vec![0.0; n];
    let mut b_plane: Vec<f32> = vec![0.0; n];
    a_plane
        .par_iter_mut()
        .zip(b_plane.par_iter_mut())
        .enumerate()
        .for_each(|(idx, (a_slot, b_slot)): (usize, (&mut f32, &mut f32))| {
            let var_i: f32 = (corr_i[idx] - mean_i[idx] * mean_i[idx]).max(0.0);
            let cov_ip: f32 = corr_ip[idx] - mean_i[idx] * mean_p[idx];
            let a_val: f32 = cov_ip / (var_i + eps);
            *a_slot = a_val;
            *b_slot = mean_p[idx] - a_val * mean_i[idx];
        });
    let mean_a: Vec<f32> = box_mean_plane(&a_plane, w, h, radius);
    let mean_b: Vec<f32> = box_mean_plane(&b_plane, w, h, radius);
    (0..n)
        .into_par_iter()
        .map(|idx: usize| (mean_a[idx] * guide[idx] + mean_b[idx]).clamp(0.0, 1.0))
        .collect()
}

/// Refines the current selection along real image luminance edges via a two-stage guided filter.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `u32` - Guided filter window radius in `1..=32`.
/// - `f32` - Edge regularization variance `eps` in `(0, 1]`.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_edge_refine_selection(
    state: &mut State,
    radius: u32,
    eps: f32,
) -> Result<(), String> {
    if !(1..=32).contains(&radius) {
        return Err(ERROR_EDGE_REFINE_PARAMS.to_owned());
    }
    if !eps.is_finite() || eps <= 0.0 || eps > 1.0 {
        return Err(ERROR_EDGE_REFINE_PARAMS.to_owned());
    }
    let Some(sel) = state.get_selection_ref() else {
        return Err(ERROR_SELECTION_REQUIRED.to_owned());
    };
    let (w_u32, h_u32): (u32, u32) = state.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    let active: usize = state.get_active();
    let img: &Rgba32FImage = state.get_layers()[active].source_image();
    let guide: Vec<f32> = img
        .as_raw()
        .as_chunks::<4>()
        .0
        .par_iter()
        .map(|px: &[f32; 4]| ColorMath::luminance([px[0], px[1], px[2]]).clamp(0.0, 4.0))
        .collect();
    let r_fine: usize = radius as usize;
    let r_coarse: usize = (r_fine * 3).min(64);
    let band: Vec<f32> = box_mean_plane(sel, w, h, r_fine);
    let trimap: Vec<f32> = band
        .par_iter()
        .map(|&b: &f32| {
            if b <= 0.02 {
                0.0
            } else if b >= 0.98 {
                1.0
            } else {
                0.5
            }
        })
        .collect();
    let pass1: Vec<f32> = guided_filter_pass(&guide, &trimap, w, h, r_coarse, eps);
    let sharpened: Vec<f32> = pass1
        .par_iter()
        .map(|&v: &f32| {
            let t: f32 = v.clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        })
        .collect();
    let refined: Vec<f32> = guided_filter_pass(&guide, &sharpened, w, h, r_fine, eps);
    state.set_selection(Some(Arc::from(refined)));
    Ok(())
}
