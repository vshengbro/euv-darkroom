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
    let opts: GradientFillOptions =
        GradientFillOptions::new(start, end, shape, stops.to_vec(), opacity, blend);
    apply_gradient_fill_pro(state, &opts)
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
    let mut horiz: Vec<f32> = vec![0.0; w * h];
    box_blur_rows_o1(src, &mut horiz, w, h, radius);
    let trans_in: Vec<f32> = transpose_plane(&horiz, w, h);
    let mut trans_out: Vec<f32> = vec![0.0; w * h];
    box_blur_rows_o1(&trans_in, &mut trans_out, h, w, radius);
    transpose_plane(&trans_out, h, w)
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

/// Removes background color fringe along semi-transparent or masked edges of the active layer.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `f32` - Decontamination strength in `0..=1`.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_edge_decontaminate(state: &mut State, amount: f32) -> Result<(), String> {
    if !amount.is_finite() || !(0.0..=1.0).contains(&amount) {
        return Err(ERROR_DECONTAMINATE_AMOUNT.to_owned());
    }
    let active: usize = state.get_active();
    if state.get_layers()[active].get_lock_pixels() {
        return Err(ERROR_PIXELS_LOCKED.to_owned());
    }
    if amount == 0.0 {
        return Ok(());
    }
    let (w_u32, h_u32): (u32, u32) = state.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    let n: usize = w * h;
    let src_raw: Vec<f32> = state.get_layers()[active].source_image().as_raw().to_vec();
    let src_px: &[[f32; 4]] = src_raw.as_chunks::<4>().0;
    let mask_opt: Option<Vec<f32>> =
        state.get_layers()[active].effective_mask_plane((w_u32, h_u32));
    let sel_opt: Option<Arc<[f32]>> = state.get_selection_arc();
    let mut eff: Vec<f32> = vec![0.0; n];
    for i in 0..n {
        let raw_a: f32 = if src_px[i][3].is_finite() {
            src_px[i][3]
        } else {
            0.0
        };
        let mut a: f32 = raw_a.clamp(0.0, 1.0);
        if let Some(mask) = mask_opt.as_ref() {
            let m: f32 = if mask[i].is_finite() { mask[i] } else { 0.0 };
            a *= m.clamp(0.0, 1.0);
        } else if let Some(sel) = sel_opt.as_ref() {
            let s: f32 = if sel[i].is_finite() { sel[i] } else { 0.0 };
            a *= s.clamp(0.0, 1.0);
        }
        eff[i] = a;
    }
    let mut fg_r: Vec<f32> = vec![0.0; n];
    let mut fg_g: Vec<f32> = vec![0.0; n];
    let mut fg_b: Vec<f32> = vec![0.0; n];
    let mut fg_w: Vec<f32> = vec![0.0; n];
    for i in 0..n {
        if eff[i] >= 0.85 {
            let wt: f32 = eff[i];
            let r: f32 = if src_px[i][0].is_finite() {
                src_px[i][0]
            } else {
                0.0
            };
            let g: f32 = if src_px[i][1].is_finite() {
                src_px[i][1]
            } else {
                0.0
            };
            let b: f32 = if src_px[i][2].is_finite() {
                src_px[i][2]
            } else {
                0.0
            };
            fg_r[i] = r * wt;
            fg_g[i] = g * wt;
            fg_b[i] = b * wt;
            fg_w[i] = wt;
        }
    }
    let r_local: usize = 8.min(w.max(h));
    let blur_r: Vec<f32> = box_mean_plane(&fg_r, w, h, r_local);
    let blur_g: Vec<f32> = box_mean_plane(&fg_g, w, h, r_local);
    let blur_b: Vec<f32> = box_mean_plane(&fg_b, w, h, r_local);
    let blur_w: Vec<f32> = box_mean_plane(&fg_w, w, h, r_local);
    let img: &mut Rgba32FImage = Arc::make_mut(state.get_mut_layers()[active].get_mut_image());
    img.as_mut()
        .as_chunks_mut::<4>()
        .0
        .par_iter_mut()
        .enumerate()
        .for_each(|(i, px): (usize, &mut [f32; 4])| {
            let e: f32 = eff[i];
            if e <= 0.01 || e >= 0.98 {
                return;
            }
            let wt: f32 = blur_w[i];
            if wt <= 1.0e-5 {
                return;
            }
            let inv_w: f32 = 1.0 / wt;
            let pure: [f32; 3] = [blur_r[i] * inv_w, blur_g[i] * inv_w, blur_b[i] * inv_w];
            let mix_w: f32 = (((0.98 - e) / 0.97).clamp(0.0, 1.0) * amount).clamp(0.0, 1.0);
            for c in 0..3 {
                let cur: f32 = if px[c].is_finite() { px[c] } else { pure[c] };
                px[c] = cur + (pure[c] - cur) * mix_w;
            }
        });
    Ok(())
}

/// Runs stroke-seeded OKLab edge-aware region growing (Photoshop Quick Select).
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `&[(f32, f32)]` - Brush stroke polyline vertices.
/// - `f32` - Brush seed radius in pixels (`0.5..=256`).
/// - `SelectionOp` - Combination mode against existing selection.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_quick_select(
    state: &mut State,
    points: &[(f32, f32)],
    radius: f32,
    op: SelectionOp,
) -> Result<(), String> {
    if points.is_empty()
        || points.len() > MAX_STROKE_POINTS
        || !radius.is_finite()
        || !(0.5..=MAX_RETOUCH_RADIUS).contains(&radius)
        || points
            .iter()
            .any(|p: &(f32, f32)| !p.0.is_finite() || !p.1.is_finite())
    {
        return Err(ERROR_QUICK_SELECT_PARAMS.to_owned());
    }
    let (w_u32, h_u32): (u32, u32) = state.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    let n: usize = w * h;
    let rendered: Rgba32FImage = state.render_all();
    let px_slice: &[[f32; 4]] = rendered.as_raw().as_chunks::<4>().0;
    let lab: Vec<[f32; 3]> = px_slice
        .par_iter()
        .map(|p: &[f32; 4]| {
            let r: f32 = if p[0].is_finite() {
                p[0].clamp(0.0, 1.0e6)
            } else {
                0.0
            };
            let g: f32 = if p[1].is_finite() {
                p[1].clamp(0.0, 1.0e6)
            } else {
                0.0
            };
            let b: f32 = if p[2].is_finite() {
                p[2].clamp(0.0, 1.0e6)
            } else {
                0.0
            };
            ColorMath::linear_to_oklab([r, g, b])
        })
        .collect();
    let mut visited: Vec<u8> = vec![0; n];
    let mut queue: VecDeque<(usize, usize)> = VecDeque::new();
    let r_sq: f32 = radius * radius;
    let mut sum_lab: [f64; 3] = [0.0; 3];
    let mut sum_sq: [f64; 3] = [0.0; 3];
    let mut seed_cnt: f64 = 0.0;
    for y in 0..h {
        let py: f32 = y as f32 + 0.5;
        for x in 0..w {
            let px: f32 = x as f32 + 0.5;
            let mut hit: bool = false;
            if points.len() == 1 {
                let dx: f32 = px - points[0].0;
                let dy: f32 = py - points[0].1;
                hit = dx * dx + dy * dy <= r_sq;
            } else {
                for seg in points.windows(2) {
                    if point_segment_dist_sq(px, py, seg[0], seg[1]) <= r_sq {
                        hit = true;
                        break;
                    }
                }
            }
            if hit {
                let idx: usize = y * w + x;
                visited[idx] = 1;
                queue.push_back((x, y));
                let l: [f32; 3] = lab[idx];
                for c in 0..3 {
                    let v: f64 = f64::from(l[c]);
                    sum_lab[c] += v;
                    sum_sq[c] += v * v;
                }
                seed_cnt += 1.0;
            }
        }
    }
    if seed_cnt == 0.0 {
        return Err(ERROR_QUICK_SELECT_PARAMS.to_owned());
    }
    let mut mean: [f32; 3] = [0.0; 3];
    let mut std_inv: [f32; 3] = [0.0; 3];
    for c in 0..3 {
        let m: f64 = sum_lab[c] / seed_cnt;
        let var: f64 = (sum_sq[c] / seed_cnt - m * m).max(0.0);
        let sd: f32 = (var.sqrt() as f32).max(0.045);
        mean[c] = m as f32;
        std_inv[c] = 1.0 / sd;
    }
    let edge_thresh_sq: f32 = 0.13 * 0.13;
    let model_thresh_sq: f32 = 2.6 * 2.6;
    while let Some((x, y)) = queue.pop_front() {
        let cur_lab: [f32; 3] = lab[y * w + x];
        let neighbors: [(usize, usize); 4] = [
            (x.saturating_sub(1), y),
            ((x + 1).min(w - 1), y),
            (x, y.saturating_sub(1)),
            (x, (y + 1).min(h - 1)),
        ];
        for (nx, ny) in neighbors {
            let ni: usize = ny * w + nx;
            if visited[ni] != 0 {
                continue;
            }
            let nb_lab: [f32; 3] = lab[ni];
            let edge_sq: f32 = (nb_lab[0] - cur_lab[0]).powi(2)
                + (nb_lab[1] - cur_lab[1]).powi(2)
                + (nb_lab[2] - cur_lab[2]).powi(2);
            if edge_sq > edge_thresh_sq {
                continue;
            }
            let model_sq: f32 = ((nb_lab[0] - mean[0]) * std_inv[0]).powi(2)
                + ((nb_lab[1] - mean[1]) * std_inv[1]).powi(2)
                + ((nb_lab[2] - mean[2]) * std_inv[2]).powi(2);
            if model_sq <= model_thresh_sq {
                visited[ni] = 1;
                queue.push_back((nx, ny));
            }
        }
    }
    let raw_sel: Vec<f32> = visited
        .par_iter()
        .map(|&v: &u8| if v != 0 { 1.0 } else { 0.0 })
        .collect();
    let guide: Vec<f32> = px_slice
        .par_iter()
        .map(|p: &[f32; 4]| {
            let r: f32 = if p[0].is_finite() {
                p[0].clamp(0.0, 1.0e6)
            } else {
                0.0
            };
            let g: f32 = if p[1].is_finite() {
                p[1].clamp(0.0, 1.0e6)
            } else {
                0.0
            };
            let b: f32 = if p[2].is_finite() {
                p[2].clamp(0.0, 1.0e6)
            } else {
                0.0
            };
            ColorMath::luminance([r, g, b]).clamp(0.0, 4.0)
        })
        .collect();
    let refined: Vec<f32> = guided_filter_pass(&guide, &raw_sel, w, h, 2, 0.01);
    let merged: Vec<f32> = merge_selection_op(state.get_selection_ref(), refined, op)?;
    state.set_selection(Some(Arc::from(merged)));
    Ok(())
}

/// Fits a 3-component diagonal-covariance OKLab GMM over weighted samples via deterministic k-means.
///
/// # Arguments
///
/// - `&[[f32; 3]]` - OKLab pixel array.
/// - `&[f32]` - Per-pixel membership weights in `0..=1`.
/// - `bool` - `true` for foreground (`w`), `false` for background (`1 - w`).
///
/// # Returns
///
/// - `[([f32; 3], [f32; 3], f32); 3]` - Three `(mean, inv_var, log_weight)` Gaussian components.
fn fit_oklab_gmm3(
    lab: &[[f32; 3]],
    weights: &[f32],
    foreground: bool,
) -> [([f32; 3], [f32; 3], f32); 3] {
    let mut indices: Vec<usize> = Vec::new();
    for (i, &w) in weights.iter().enumerate() {
        let p: f32 = if foreground { w } else { 1.0 - w };
        if p > 0.35 {
            indices.push(i);
        }
    }
    if indices.is_empty() {
        return [([0.5, 0.0, 0.0], [10.0; 3], 0.0); 3];
    }
    let mut centers: [[f32; 3]; 3] = [
        lab[indices[0]],
        lab[indices[indices.len() / 2]],
        lab[indices[indices.len() - 1]],
    ];
    let mut assign: Vec<usize> = vec![0; indices.len()];
    for _ in 0..6 {
        let mut sums: [[f64; 3]; 3] = [[0.0; 3]; 3];
        let mut cnts: [f64; 3] = [0.0; 3];
        for (pos, &idx) in indices.iter().enumerate() {
            let v: [f32; 3] = lab[idx];
            let mut best_k: usize = 0;
            let mut best_d: f32 = f32::MAX;
            for (k, ctr) in centers.iter().enumerate() {
                let d: f32 =
                    (v[0] - ctr[0]).powi(2) + (v[1] - ctr[1]).powi(2) + (v[2] - ctr[2]).powi(2);
                if d < best_d {
                    best_d = d;
                    best_k = k;
                }
            }
            assign[pos] = best_k;
            let wt: f64 = f64::from(if foreground {
                weights[idx]
            } else {
                1.0 - weights[idx]
            });
            for c in 0..3 {
                sums[best_k][c] += f64::from(v[c]) * wt;
            }
            cnts[best_k] += wt;
        }
        for k in 0..3 {
            if cnts[k] > 1.0e-5 {
                for c in 0..3 {
                    centers[k][c] = (sums[k][c] / cnts[k]) as f32;
                }
            }
        }
    }
    let mut vars: [[f64; 3]; 3] = [[0.0; 3]; 3];
    let mut cnts: [f64; 3] = [0.0; 3];
    let mut total_w: f64 = 0.0;
    for (pos, &idx) in indices.iter().enumerate() {
        let k: usize = assign[pos];
        let v: [f32; 3] = lab[idx];
        let wt: f64 = f64::from(if foreground {
            weights[idx]
        } else {
            1.0 - weights[idx]
        });
        for c in 0..3 {
            let diff: f64 = f64::from(v[c] - centers[k][c]);
            vars[k][c] += diff * diff * wt;
        }
        cnts[k] += wt;
        total_w += wt;
    }
    let mut out: [([f32; 3], [f32; 3], f32); 3] = [([0.0; 3], [1.0; 3], -10.0); 3];
    for k in 0..3 {
        if cnts[k] > 1.0e-5 {
            let mut inv_v: [f32; 3] = [0.0; 3];
            let mut log_det: f32 = 0.0;
            for c in 0..3 {
                let var: f32 = ((vars[k][c] / cnts[k]) as f32).max(0.0025);
                inv_v[c] = 1.0 / var;
                log_det += var.ln();
            }
            let log_pi: f32 = ((cnts[k] / total_w.max(1.0e-5)) as f32).max(1.0e-4).ln();
            out[k] = (centers[k], inv_v, log_pi - 0.5 * log_det);
        }
    }
    out
}

/// Evaluates the maximum-component log-likelihood of an OKLab pixel under a 3-component GMM.
///
/// # Arguments
///
/// - `[f32; 3]` - Pixel OKLab color.
/// - `&[([f32; 3], [f32; 3], f32); 3]` - Fitted GMM components.
///
/// # Returns
///
/// - `f32` - Component log-likelihood score.
fn eval_oklab_gmm3(v: [f32; 3], gmm: &[([f32; 3], [f32; 3], f32); 3]) -> f32 {
    let mut best: f32 = -1.0e9;
    for &(mean, inv_v, log_norm) in gmm {
        let quad: f32 = (v[0] - mean[0]).powi(2) * inv_v[0]
            + (v[1] - mean[1]).powi(2) * inv_v[1]
            + (v[2] - mean[2]).powi(2) * inv_v[2];
        let ll: f32 = log_norm - 0.5 * quad;
        if ll > best {
            best = ll;
        }
    }
    best
}

/// Segments the foreground subject automatically via border-prior saliency and iterative GrabCut/GMM.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_select_subject(state: &mut State) -> Result<(), String> {
    let (w_u32, h_u32): (u32, u32) = state.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    let rendered: Rgba32FImage = state.render_all();
    let px_full: &[[f32; 4]] = rendered.as_raw().as_chunks::<4>().0;
    let max_dim: usize = w.max(h);
    let (sw, sh): (usize, usize) = if max_dim > SUBJECT_WORK_MAX_EDGE {
        let scale: f32 = SUBJECT_WORK_MAX_EDGE as f32 / max_dim as f32;
        (
            ((w as f32 * scale).round() as usize).max(8),
            ((h as f32 * scale).round() as usize).max(8),
        )
    } else {
        (w, h)
    };
    let sn: usize = sw * sh;
    let mut lab: Vec<[f32; 3]> = vec![[0.0; 3]; sn];
    for sy in 0..sh {
        let fy: usize = (sy * h / sh).min(h - 1);
        for sx in 0..sw {
            let fx: usize = (sx * w / sw).min(w - 1);
            let p: [f32; 4] = px_full[fy * w + fx];
            let r: f32 = if p[0].is_finite() {
                p[0].clamp(0.0, 1.0e6)
            } else {
                0.0
            };
            let g: f32 = if p[1].is_finite() {
                p[1].clamp(0.0, 1.0e6)
            } else {
                0.0
            };
            let b: f32 = if p[2].is_finite() {
                p[2].clamp(0.0, 1.0e6)
            } else {
                0.0
            };
            lab[sy * sw + sx] = ColorMath::linear_to_oklab([r, g, b]);
        }
    }
    let border_m: usize = (sw.min(sh) / 14).max(1);
    let mut border_labs: Vec<[f32; 3]> = Vec::new();
    for sy in 0..sh {
        for sx in 0..sw {
            let on_border_x: bool = sx < border_m || sx + border_m >= sw;
            let on_border_y: bool = sy < border_m || sy + border_m >= sh;
            if on_border_x || on_border_y {
                border_labs.push(lab[sy * sw + sx]);
            }
        }
    }
    let mut bg_proto: [[f32; 3]; 4] = [[0.0; 3]; 4];
    if !border_labs.is_empty() {
        let len: usize = border_labs.len();
        for (k, slot) in bg_proto.iter_mut().enumerate() {
            *slot = border_labs[(k * len) / 4];
        }
        for _ in 0..8 {
            let mut sums: [[f64; 3]; 4] = [[0.0; 3]; 4];
            let mut cnts: [f64; 4] = [0.0; 4];
            for &v in &border_labs {
                let mut best_k: usize = 0;
                let mut best_d: f32 = f32::MAX;
                for (k, ctr) in bg_proto.iter().enumerate() {
                    let d: f32 =
                        (v[0] - ctr[0]).powi(2) + (v[1] - ctr[1]).powi(2) + (v[2] - ctr[2]).powi(2);
                    if d < best_d {
                        best_d = d;
                        best_k = k;
                    }
                }
                for c in 0..3 {
                    sums[best_k][c] += f64::from(v[c]);
                }
                cnts[best_k] += 1.0;
            }
            for k in 0..4 {
                if cnts[k] > 0.0 {
                    for c in 0..3 {
                        bg_proto[k][c] = (sums[k][c] / cnts[k]) as f32;
                    }
                }
            }
        }
    }
    let mut sal: Vec<f32> = vec![0.0; sn];
    let mut max_sal: f32 = 1.0e-5;
    for sy in 0..sh {
        let ny: f32 = (sy as f32 + 0.5) / sh as f32 * 2.0 - 1.0;
        for sx in 0..sw {
            let nx: f32 = (sx as f32 + 0.5) / sw as f32 * 2.0 - 1.0;
            let v: [f32; 3] = lab[sy * sw + sx];
            let mut min_d: f32 = f32::MAX;
            for ctr in &bg_proto {
                let d: f32 =
                    ((v[0] - ctr[0]).powi(2) + (v[1] - ctr[1]).powi(2) + (v[2] - ctr[2]).powi(2))
                        .sqrt();
                min_d = min_d.min(d);
            }
            let center_prior: f32 = 0.55 + 0.45 * (-(nx * nx + ny * ny) / 0.9).exp();
            let s: f32 = min_d * center_prior;
            sal[sy * sw + sx] = s;
            max_sal = max_sal.max(s);
        }
    }
    let mut sal_mean: f64 = 0.0;
    for s in &mut sal {
        *s /= max_sal;
        sal_mean += f64::from(*s);
    }
    let thresh: f32 = ((sal_mean / sn as f64) as f32 * 1.15).clamp(0.18, 0.55);
    let mut prob: Vec<f32> = vec![0.0; sn];
    for sy in 0..sh {
        for sx in 0..sw {
            let idx: usize = sy * sw + sx;
            let is_outer: bool = sx == 0 || sy == 0 || sx + 1 == sw || sy + 1 == sh;
            prob[idx] = if is_outer {
                0.0
            } else if sal[idx] >= thresh {
                1.0
            } else {
                0.0
            };
        }
    }
    let mut edge_sum: f64 = 0.0;
    let mut edge_cnt: f64 = 0.0;
    for sy in 0..sh {
        for sx in 0..sw {
            let v: [f32; 3] = lab[sy * sw + sx];
            if sx + 1 < sw {
                let r: [f32; 3] = lab[sy * sw + sx + 1];
                edge_sum += f64::from(
                    (v[0] - r[0]).powi(2) + (v[1] - r[1]).powi(2) + (v[2] - r[2]).powi(2),
                );
                edge_cnt += 1.0;
            }
            if sy + 1 < sh {
                let d: [f32; 3] = lab[(sy + 1) * sw + sx];
                edge_sum += f64::from(
                    (v[0] - d[0]).powi(2) + (v[1] - d[1]).powi(2) + (v[2] - d[2]).powi(2),
                );
                edge_cnt += 1.0;
            }
        }
    }
    let inv_two_beta: f32 = 1.0 / (2.0 * ((edge_sum / edge_cnt.max(1.0)) as f32).max(1.0e-4));
    let mut next_prob: Vec<f32> = vec![0.0; sn];
    for _ in 0..5 {
        let fg_gmm: [([f32; 3], [f32; 3], f32); 3] = fit_oklab_gmm3(&lab, &prob, true);
        let bg_gmm: [([f32; 3], [f32; 3], f32); 3] = fit_oklab_gmm3(&lab, &prob, false);
        let mut unary: Vec<f32> = vec![0.0; sn];
        for sy in 0..sh {
            for sx in 0..sw {
                let idx: usize = sy * sw + sx;
                if sx == 0 || sy == 0 || sx + 1 == sw || sy + 1 == sh {
                    unary[idx] = 0.0;
                    continue;
                }
                let v: [f32; 3] = lab[idx];
                let llr: f32 = (eval_oklab_gmm3(v, &fg_gmm) - eval_oklab_gmm3(v, &bg_gmm)) * 0.45
                    + (sal[idx] - thresh) * 2.5;
                unary[idx] = 1.0 / (1.0 + (-llr.clamp(-12.0, 12.0)).exp());
            }
        }
        prob.copy_from_slice(&unary);
        for _ in 0..6 {
            for sy in 0..sh {
                for sx in 0..sw {
                    let idx: usize = sy * sw + sx;
                    if sx == 0 || sy == 0 || sx + 1 == sw || sy + 1 == sh {
                        next_prob[idx] = 0.0;
                        continue;
                    }
                    let v: [f32; 3] = lab[idx];
                    let mut p_acc: f32 = 0.0;
                    let mut w_acc: f32 = 0.0;
                    for ni in [idx - 1, idx + 1, idx - sw, idx + sw] {
                        let nb: [f32; 3] = lab[ni];
                        let d2: f32 = (v[0] - nb[0]).powi(2)
                            + (v[1] - nb[1]).powi(2)
                            + (v[2] - nb[2]).powi(2);
                        let wt: f32 = (-d2 * inv_two_beta).exp();
                        p_acc += prob[ni] * wt;
                        w_acc += wt;
                    }
                    let smooth_p: f32 = if w_acc > 1.0e-5 {
                        p_acc / w_acc
                    } else {
                        unary[idx]
                    };
                    next_prob[idx] = (0.45 * unary[idx] + 0.55 * smooth_p).clamp(0.0, 1.0);
                }
            }
            swap(&mut prob, &mut next_prob);
        }
    }
    let mut full_sel: Vec<f32> = vec![0.0; w * h];
    full_sel
        .par_chunks_exact_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [f32])| {
            let fy: f32 = (y as f32 + 0.5) * (sh as f32 / h as f32) - 0.5;
            let sy0: usize = fy.floor().clamp(0.0, (sh - 1) as f32) as usize;
            let sy1: usize = (sy0 + 1).min(sh - 1);
            let ty: f32 = (fy - sy0 as f32).clamp(0.0, 1.0);
            for (x, slot) in row.iter_mut().enumerate() {
                let fx: f32 = (x as f32 + 0.5) * (sw as f32 / w as f32) - 0.5;
                let sx0: usize = fx.floor().clamp(0.0, (sw - 1) as f32) as usize;
                let sx1: usize = (sx0 + 1).min(sw - 1);
                let tx: f32 = (fx - sx0 as f32).clamp(0.0, 1.0);
                let p00: f32 = prob[sy0 * sw + sx0];
                let p10: f32 = prob[sy0 * sw + sx1];
                let p01: f32 = prob[sy1 * sw + sx0];
                let p11: f32 = prob[sy1 * sw + sx1];
                let top: f32 = p00 + (p10 - p00) * tx;
                let bot: f32 = p01 + (p11 - p01) * tx;
                *slot = (top + (bot - top) * ty).clamp(0.0, 1.0);
            }
        });
    let guide: Vec<f32> = px_full
        .par_iter()
        .map(|p: &[f32; 4]| {
            let r: f32 = if p[0].is_finite() {
                p[0].clamp(0.0, 1.0e6)
            } else {
                0.0
            };
            let g: f32 = if p[1].is_finite() {
                p[1].clamp(0.0, 1.0e6)
            } else {
                0.0
            };
            let b: f32 = if p[2].is_finite() {
                p[2].clamp(0.0, 1.0e6)
            } else {
                0.0
            };
            ColorMath::luminance([r, g, b]).clamp(0.0, 4.0)
        })
        .collect();
    let refined: Vec<f32> = guided_filter_pass(&guide, &full_sel, w, h, 3, 0.01);
    let final_sel: Vec<f32> = refined
        .par_iter()
        .map(|&v: &f32| {
            let t: f32 = ((v - 0.25) / 0.5).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        })
        .collect();
    state.set_selection(Some(Arc::from(final_sel)));
    Ok(())
}

/// Sanitizes an RGBA pixel's RGB channels to finite non-negative HDR values in `0..=1e6`.
///
/// # Arguments
///
/// - `[f32; 4]` - Raw linear RGBA pixel.
///
/// # Returns
///
/// - `[f32; 3]` - Finite non-negative linear RGB channels.
fn sanitize_mask_rgb(p: [f32; 4]) -> [f32; 3] {
    [
        if p[0].is_finite() {
            p[0].clamp(0.0, 1.0e6)
        } else {
            0.0
        },
        if p[1].is_finite() {
            p[1].clamp(0.0, 1.0e6)
        } else {
            0.0
        },
        if p[2].is_finite() {
            p[2].clamp(0.0, 1.0e6)
        } else {
            0.0
        },
    ]
}

/// Selects pixels by perceptual OKLab Euclidean distance from `target_rgb` with smooth `fuzziness` falloff.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `[f32; 3]` - Target linear RGB color (finite, `>= 0`).
/// - `f32` - OKLab perceptual fuzziness radius in `0.001..=1.5`.
/// - `SelectionOp` - Combination mode against any existing selection.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_select_color_range(
    state: &mut State,
    target_rgb: [f32; 3],
    fuzziness: f32,
    op: SelectionOp,
) -> Result<(), String> {
    let rgb_ok: bool = target_rgb
        .iter()
        .all(|c: &f32| c.is_finite() && *c >= 0.0 && *c <= 1.0e6);
    let fuzz_ok: bool = fuzziness.is_finite() && (0.001..=1.5).contains(&fuzziness);
    if !rgb_ok || !fuzz_ok {
        return Err(ERROR_SELECT_COLOR_RANGE_PARAMS.to_owned());
    }
    let rendered: Rgba32FImage = state.render_all();
    let px: &[[f32; 4]] = rendered.as_raw().as_chunks::<4>().0;
    let target_lab: [f32; 3] = ColorMath::linear_to_oklab(target_rgb);
    let inner: f32 = fuzziness * 0.35;
    let span: f32 = (fuzziness - inner).max(1.0e-5);
    let cov: Vec<f32> = px
        .par_iter()
        .map(|&p: &[f32; 4]| {
            let a: f32 = if p[3].is_finite() {
                p[3].clamp(0.0, 1.0)
            } else {
                0.0
            };
            if a <= 0.0 {
                return 0.0;
            }
            let lab: [f32; 3] = ColorMath::linear_to_oklab(sanitize_mask_rgb(p));
            let d: f32 = ((lab[0] - target_lab[0]).powi(2)
                + (lab[1] - target_lab[1]).powi(2)
                + (lab[2] - target_lab[2]).powi(2))
            .sqrt();
            if d >= fuzziness {
                return 0.0;
            }
            if d <= inner {
                return a;
            }
            let u: f32 = ((fuzziness - d) / span).clamp(0.0, 1.0);
            u * u * (3.0 - 2.0 * u) * a
        })
        .collect();
    let merged: Vec<f32> = merge_selection_op(state.get_selection_ref(), cov, op)?;
    state.set_selection(Some(Arc::from(merged)));
    Ok(())
}

/// Generates a smooth trapezoidal shadow/midtone/highlight luminosity ramp selection mask.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `f32` - Rising ramp start luminance in `0..=1`.
/// - `f32` - Rising ramp plateau luminance in `0..=1`.
/// - `f32` - Falling ramp plateau end luminance in `0..=1`.
/// - `f32` - Falling ramp zero cutoff luminance in `0..=1`.
/// - `SelectionOp` - Combination mode against any existing selection.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_select_luminosity_range(
    state: &mut State,
    low_in: f32,
    low_out: f32,
    high_in: f32,
    high_out: f32,
    op: SelectionOp,
) -> Result<(), String> {
    let stops: [f32; 4] = [low_in, low_out, high_in, high_out];
    let finite_ok: bool = stops
        .iter()
        .all(|s: &f32| s.is_finite() && (0.0..=1.0).contains(s));
    let ordered_ok: bool = low_in <= low_out && low_out <= high_in && high_in <= high_out;
    if !finite_ok || !ordered_ok {
        return Err(ERROR_SELECT_LUMINOSITY_RANGE_PARAMS.to_owned());
    }
    let rendered: Rgba32FImage = state.render_all();
    let px: &[[f32; 4]] = rendered.as_raw().as_chunks::<4>().0;
    let cov: Vec<f32> = px
        .par_iter()
        .map(|&p: &[f32; 4]| {
            let a: f32 = if p[3].is_finite() {
                p[3].clamp(0.0, 1.0)
            } else {
                0.0
            };
            if a <= 0.0 {
                return 0.0;
            }
            let lum: f32 = ColorMath::luminance(sanitize_mask_rgb(p)).clamp(0.0, 1.0);
            let rise: f32 = if low_out <= low_in {
                if lum >= low_in { 1.0 } else { 0.0 }
            } else {
                let t: f32 = ((lum - low_in) / (low_out - low_in)).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            };
            let fall: f32 = if high_out <= high_in {
                if lum <= high_in { 1.0 } else { 0.0 }
            } else {
                let t: f32 = ((high_out - lum) / (high_out - high_in)).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            };
            (rise * fall * a).clamp(0.0, 1.0)
        })
        .collect();
    let merged: Vec<f32> = merge_selection_op(state.get_selection_ref(), cov, op)?;
    state.set_selection(Some(Arc::from(merged)));
    Ok(())
}

/// Selects sharp in-focus image regions using multi-scale Laplacian + gradient energy and guided edge refinement.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `f32` - Normalized sharpness cutoff in `0..=1`.
/// - `f32` - Soft transition width in `0..=1`.
/// - `SelectionOp` - Combination mode against any existing selection.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_select_focus_area(
    state: &mut State,
    threshold: f32,
    softness: f32,
    op: SelectionOp,
) -> Result<(), String> {
    let thresh_ok: bool = threshold.is_finite() && (0.0..=1.0).contains(&threshold);
    let soft_ok: bool = softness.is_finite() && (0.0..=1.0).contains(&softness);
    if !thresh_ok || !soft_ok {
        return Err(ERROR_SELECT_FOCUS_AREA_PARAMS.to_owned());
    }
    let (w_u32, h_u32): (u32, u32) = state.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    let rendered: Rgba32FImage = state.render_all();
    let px: &[[f32; 4]] = rendered.as_raw().as_chunks::<4>().0;
    let luma: Vec<f32> = px
        .par_iter()
        .map(|&p: &[f32; 4]| {
            let l: f32 = ColorMath::luminance(sanitize_mask_rgb(p));
            l / (1.0 + l.max(0.0))
        })
        .collect();
    let mut energy: Vec<f32> = vec![0.0; w * h];
    energy
        .par_chunks_exact_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [f32])| {
            let ym: usize = y.saturating_sub(1);
            let yp: usize = (y + 1).min(h - 1);
            let row_c: &[f32] = &luma[y * w..(y + 1) * w];
            let row_u: &[f32] = &luma[ym * w..(ym + 1) * w];
            let row_d: &[f32] = &luma[yp * w..(yp + 1) * w];
            for (x, slot) in row.iter_mut().enumerate() {
                let xm: usize = x.saturating_sub(1);
                let xp: usize = (x + 1).min(w - 1);
                let c: f32 = row_c[x];
                let lap: f32 = (4.0 * c - row_c[xm] - row_c[xp] - row_u[x] - row_d[x]).abs();
                let gx: f32 = row_c[xp] - row_c[xm];
                let gy: f32 = row_d[x] - row_u[x];
                *slot = lap + 0.5 * (gx * gx + gy * gy).sqrt();
            }
        });
    let r_fine: usize = 3.min(w.max(h));
    let r_broad: usize = 8.min(w.max(h));
    let e_fine: Vec<f32> = box_mean_plane(&energy, w, h, r_fine);
    let e_broad: Vec<f32> = box_mean_plane(&energy, w, h, r_broad);
    let combined: Vec<f32> = e_fine
        .par_iter()
        .zip(e_broad.par_iter())
        .map(|(&a, &b): (&f32, &f32)| 0.5 * a + 0.5 * b)
        .collect();
    let max_e: f32 = combined.par_iter().copied().reduce(|| 0.0_f32, f32::max);
    let raw_sel: Vec<f32> = if max_e <= 1.0e-6 {
        vec![0.0; w * h]
    } else {
        let inv_max: f32 = 1.0 / max_e;
        let lo: f32 = (threshold - softness * 0.5).clamp(0.0, 1.0);
        let hi: f32 = (threshold + softness * 0.5).clamp(0.0, 1.0);
        let span: f32 = hi - lo;
        combined
            .par_iter()
            .map(|&val: &f32| {
                let norm: f32 = (val * inv_max).clamp(0.0, 1.0);
                if span <= 1.0e-6 {
                    if norm >= threshold { 1.0 } else { 0.0 }
                } else {
                    let t: f32 = ((norm - lo) / span).clamp(0.0, 1.0);
                    t * t * (3.0 - 2.0 * t)
                }
            })
            .collect()
    };
    let refined: Vec<f32> = guided_filter_pass(&luma, &raw_sel, w, h, 3, 0.01);
    let final_sel: Vec<f32> = refined
        .par_iter()
        .map(|&v: &f32| {
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.0
            }
        })
        .collect();
    let merged: Vec<f32> = merge_selection_op(state.get_selection_ref(), final_sel, op)?;
    state.set_selection(Some(Arc::from(merged)));
    Ok(())
}

/// Converts linear RGB to perceptual OKLab in double precision without extreme-HDR overflow.
///
/// # Arguments
///
/// - `[f64; 3]` - Linear sRGB triplet.
///
/// # Returns
///
/// - `[f64; 3]` - Perceptual OKLab `(L, a, b)`.
fn linear_to_oklab_f64(rgb: [f64; 3]) -> [f64; 3] {
    let l: f64 =
        (0.412_221_470_8 * rgb[0] + 0.536_332_536_3 * rgb[1] + 0.051_445_992_9 * rgb[2]).cbrt();
    let m: f64 =
        (0.211_903_498_2 * rgb[0] + 0.680_699_545_1 * rgb[1] + 0.107_396_956_6 * rgb[2]).cbrt();
    let s: f64 =
        (0.088_302_461_9 * rgb[0] + 0.281_718_837_6 * rgb[1] + 0.629_978_700_5 * rgb[2]).cbrt();
    [
        0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s,
    ]
}

/// Converts perceptual OKLab `(L, a, b)` back to linear sRGB in double precision.
///
/// # Arguments
///
/// - `[f64; 3]` - Perceptual OKLab triplet.
///
/// # Returns
///
/// - `[f64; 3]` - Linear sRGB triplet.
fn oklab_to_linear_f64(lab: [f64; 3]) -> [f64; 3] {
    let l_: f64 = lab[0] + 0.396_337_777_4 * lab[1] + 0.215_803_757_3 * lab[2];
    let m_: f64 = lab[0] - 0.105_561_345_8 * lab[1] - 0.063_854_172_8 * lab[2];
    let s_: f64 = lab[0] - 0.089_484_177_5 * lab[1] - 1.291_485_548_0 * lab[2];
    let l: f64 = l_ * l_ * l_;
    let m: f64 = m_ * m_ * m_;
    let s: f64 = s_ * s_ * s_;
    [
        4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s,
        -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s,
        -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701_0 * s,
    ]
}

/// Evaluates Jimenez Interleaved Gradient Noise in `[0, 1)` at floating coordinates `(fx, fy)`.
///
/// # Arguments
///
/// - `f64` - Horizontal coordinate.
/// - `f64` - Vertical coordinate.
///
/// # Returns
///
/// - `f64` - High-frequency spatial noise sample in `[0, 1)`.
fn interleaved_gradient_noise(fx: f64, fy: f64) -> f64 {
    (52.982_918_9_f64 * (0.067_110_56_f64 * fx + 0.005_837_15_f64 * fy).fract()).fract()
}

/// Computes high-frequency zero-mean triangular-PDF spatial dither using Interleaved Gradient Noise.
///
/// # Arguments
///
/// - `u32` - Pixel column.
/// - `u32` - Pixel row.
/// - `u32` - RGB channel index (`0..3`).
///
/// # Returns
///
/// - `f64` - Zero-mean dither offset in `(-1/255, +1/255)`.
fn gradient_tpdf_dither(x: u32, y: u32, channel: u32) -> f64 {
    let n1: f64 = interleaved_gradient_noise(
        f64::from(x) + f64::from(channel) * 3.0,
        f64::from(y) + f64::from(channel) * 5.0,
    );
    let n2: f64 = interleaved_gradient_noise(
        f64::from(x) + 17.0 + f64::from(channel) * 7.0,
        f64::from(y) + 31.0 + f64::from(channel) * 13.0,
    );
    (n1 - n2) * (1.0 / 255.0)
}

/// Evaluates a sorted multi-stop gradient ramp using Linear or perceptual OKLab interpolation in `f64`.
///
/// # Arguments
///
/// - `&[(f32, [f32; 4])]` - Sorted gradient color stops.
/// - `f32` - Sample position in `[0, 1]`.
/// - `GradientInterpolation` - Color space for stop interpolation.
///
/// # Returns
///
/// - `[f32; 4]` - Interpolated finite straight-alpha RGBA sample.
fn sample_stops_pro(
    stops: &[(f32, [f32; 4])],
    t: f32,
    interpolation: GradientInterpolation,
) -> [f32; 4] {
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
            let span: f64 = (f64::from(p1) - f64::from(p0)).max(1.0e-6);
            let u: f64 = ((f64::from(t) - f64::from(p0)) / span).clamp(0.0, 1.0);
            if u <= 0.0 {
                return c0;
            }
            if u >= 1.0 {
                return c1;
            }
            let inv_u: f64 = 1.0 - u;
            let a: f32 = (f64::from(c0[3]) * inv_u + f64::from(c1[3]) * u).clamp(0.0, 1.0) as f32;
            return match interpolation {
                GradientInterpolation::Linear => [
                    saturate_f64_to_f32(f64::from(c0[0]) * inv_u + f64::from(c1[0]) * u),
                    saturate_f64_to_f32(f64::from(c0[1]) * inv_u + f64::from(c1[1]) * u),
                    saturate_f64_to_f32(f64::from(c0[2]) * inv_u + f64::from(c1[2]) * u),
                    a,
                ],
                GradientInterpolation::Oklab => {
                    let lab0: [f64; 3] =
                        linear_to_oklab_f64([f64::from(c0[0]), f64::from(c0[1]), f64::from(c0[2])]);
                    let lab1: [f64; 3] =
                        linear_to_oklab_f64([f64::from(c1[0]), f64::from(c1[1]), f64::from(c1[2])]);
                    let lab: [f64; 3] = [
                        lab0[0] * inv_u + lab1[0] * u,
                        lab0[1] * inv_u + lab1[1] * u,
                        lab0[2] * inv_u + lab1[2] * u,
                    ];
                    let lin: [f64; 3] = oklab_to_linear_f64(lab);
                    [
                        saturate_f64_to_f32(lin[0]),
                        saturate_f64_to_f32(lin[1]),
                        saturate_f64_to_f32(lin[2]),
                        a,
                    ]
                }
            };
        }
    }
    stops[last].1
}

/// Applies a pro multi-stop gradient fill supporting OKLab/Linear interpolation and triangular dithering.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `&GradientFillOptions` - Gradient geometry, stops, color space, dithering, and blending options.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_gradient_fill_pro(
    state: &mut State,
    opts: &GradientFillOptions,
) -> Result<(), String> {
    let active: usize = state.get_active();
    if state.get_layers()[active].get_lock_pixels() {
        return Err(ERROR_PIXELS_LOCKED.to_owned());
    }
    opts.validate()?;
    let start: (f32, f32) = opts.get_start();
    let end: (f32, f32) = opts.get_end();
    let shape: GradientType = opts.get_kind();
    let opacity: f32 = opts.get_opacity();
    let blend: Blend = opts.get_blend();
    let interp: GradientInterpolation = opts.get_interpolation();
    let dither: bool = opts.get_dither();
    let mut sorted: Vec<(f32, [f32; 4])> = opts.get_stops().clone();
    sorted.sort_by(|a: &(f32, [f32; 4]), b: &(f32, [f32; 4])| a.0.total_cmp(&b.0));
    let dx: f64 = f64::from(end.0) - f64::from(start.0);
    let dy: f64 = f64::from(end.1) - f64::from(start.1);
    let len_sq: f64 = dx * dx + dy * dy;
    let len: f64 = len_sq.sqrt();
    let base_angle: f64 = dy.atan2(dx);
    let tau_f64: f64 = f64::from(TAU);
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
            let py: f64 = y as f64 + 0.5;
            let ry: f64 = py - f64::from(start.1);
            for x in 0..w_usize {
                let px: f64 = x as f64 + 0.5;
                let rx: f64 = px - f64::from(start.0);
                let t_f64: f64 = match shape {
                    GradientFillShape::Linear => ((rx * dx + ry * dy) / len_sq).clamp(0.0, 1.0),
                    GradientFillShape::Radial => ((rx * rx + ry * ry).sqrt() / len).clamp(0.0, 1.0),
                    GradientFillShape::Angle => {
                        let a: f64 = (ry.atan2(rx) - base_angle).rem_euclid(tau_f64);
                        (a / tau_f64).clamp(0.0, 1.0)
                    }
                    GradientFillShape::Reflected => {
                        ((rx * dx + ry * dy) / len_sq).abs().clamp(0.0, 1.0)
                    }
                    GradientFillShape::Diamond => {
                        let ux: f64 = (rx * dx + ry * dy).abs() / len_sq;
                        let uy: f64 = (-rx * dy + ry * dx).abs() / len_sq;
                        (ux + uy).clamp(0.0, 1.0)
                    }
                };
                let mut src: [f32; 4] = sample_stops_pro(&sorted, t_f64 as f32, interp);
                if dither {
                    for (c, slot) in src.iter_mut().enumerate().take(3) {
                        let d_off: f64 = gradient_tpdf_dither(x as u32, y as u32, c as u32);
                        let raw_c: f64 = f64::from(*slot) + d_off;
                        let clamped: f64 = if *slot >= 0.0 { raw_c.max(0.0) } else { raw_c };
                        *slot = saturate_f64_to_f32(clamped);
                    }
                }
                let sel: f32 = selection
                    .as_ref()
                    .map_or(1.0, |s: &Arc<[f32]>| s[y * w_usize + x].clamp(0.0, 1.0));
                src[3] = (src[3] * opacity * sel).clamp(0.0, 1.0);
                if src[3] <= 0.0 {
                    continue;
                }
                let base: usize = x * 4;
                let dst: [f32; 4] = [
                    if row[base].is_finite() {
                        row[base]
                    } else {
                        0.0
                    },
                    if row[base + 1].is_finite() {
                        row[base + 1]
                    } else {
                        0.0
                    },
                    if row[base + 2].is_finite() {
                        row[base + 2]
                    } else {
                        0.0
                    },
                    if row[base + 3].is_finite() {
                        row[base + 3].clamp(0.0, 1.0)
                    } else {
                        0.0
                    },
                ];
                let raw_out: [f32; 4] = mode.composite_pixel(dst, src, x as u32, y as u32);
                let out: [f32; 4] = [
                    saturate_f64_to_f32(f64::from(raw_out[0])),
                    saturate_f64_to_f32(f64::from(raw_out[1])),
                    saturate_f64_to_f32(f64::from(raw_out[2])),
                    if lock_alpha {
                        dst[3]
                    } else if raw_out[3].is_finite() {
                        raw_out[3].clamp(0.0, 1.0)
                    } else {
                        0.0
                    },
                ];
                row[base..base + 4].copy_from_slice(&out);
            }
        });
    Ok(())
}
