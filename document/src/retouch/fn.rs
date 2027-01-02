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

/// Solve the discrete 2D Laplace equation `Delta u = 0` inside `interior` with Dirichlet boundary values.
///
/// Uses a recursive coarse-to-fine 2x pyramid for O(N) low-frequency convergence followed by
/// Red-Black Successive Over-Relaxation (SOR) with optimal relaxation factor.
///
/// # Arguments
///
/// - `&[bool]` - Row-major interior domain mask (`true` = unknown solved pixel, `false` = fixed boundary).
/// - `&[[f32; 3]]` - Row-major boundary offset values `f* - g` (used where `interior` is `false`).
/// - `usize` - Grid width.
/// - `usize` - Grid height.
///
/// # Returns
///
/// - `Vec<[f32; 3]>` - Solved harmonic offset field `u` over the `w x h` domain.
pub(crate) fn solve_harmonic_poisson(
    interior: &[bool],
    boundary: &[[f32; 3]],
    w: usize,
    h: usize,
) -> Vec<[f32; 3]> {
    let n: usize = w * h;
    if n == 0 || !interior.iter().any(|&v: &bool| v) {
        return boundary.to_vec();
    }
    if interior.iter().all(|&v: &bool| v) {
        return vec![[0.0; 3]; n];
    }
    let mut u: Vec<[f32; 3]> = boundary.to_vec();
    if w.max(h) > 24 && w >= 4 && h >= 4 {
        let cw: usize = w.div_ceil(2);
        let ch: usize = h.div_ceil(2);
        let mut c_int: Vec<bool> = vec![true; cw * ch];
        let mut c_bnd: Vec<[f32; 3]> = vec![[0.0; 3]; cw * ch];
        for cy in 0..ch {
            let fy0: usize = cy * 2;
            let fy1: usize = (fy0 + 1).min(h - 1);
            for cx in 0..cw {
                let fx0: usize = cx * 2;
                let fx1: usize = (fx0 + 1).min(w - 1);
                let mut all_in: bool = true;
                let mut bsum: [f32; 3] = [0.0; 3];
                let mut bcnt: f32 = 0.0;
                for fy in [fy0, fy1] {
                    for fx in [fx0, fx1] {
                        let idx: usize = fy * w + fx;
                        if !interior[idx] {
                            all_in = false;
                            for c in 0..3 {
                                bsum[c] += boundary[idx][c];
                            }
                            bcnt += 1.0;
                        }
                    }
                }
                let cidx: usize = cy * cw + cx;
                c_int[cidx] = all_in;
                if bcnt > 0.0 {
                    c_bnd[cidx] = [bsum[0] / bcnt, bsum[1] / bcnt, bsum[2] / bcnt];
                }
            }
        }
        let coarse_u: Vec<[f32; 3]> = solve_harmonic_poisson(&c_int, &c_bnd, cw, ch);
        for y in 0..h {
            let fy: f32 = (y as f32 * 0.5).min((ch - 1) as f32);
            let cy0: usize = (fy.floor() as usize).min(ch - 1);
            let cy1: usize = (cy0 + 1).min(ch - 1);
            let ty: f32 = fy - cy0 as f32;
            for x in 0..w {
                let idx: usize = y * w + x;
                if !interior[idx] {
                    continue;
                }
                let fx: f32 = (x as f32 * 0.5).min((cw - 1) as f32);
                let cx0: usize = (fx.floor() as usize).min(cw - 1);
                let cx1: usize = (cx0 + 1).min(cw - 1);
                let tx: f32 = fx - cx0 as f32;
                let p00: [f32; 3] = coarse_u[cy0 * cw + cx0];
                let p10: [f32; 3] = coarse_u[cy0 * cw + cx1];
                let p01: [f32; 3] = coarse_u[cy1 * cw + cx0];
                let p11: [f32; 3] = coarse_u[cy1 * cw + cx1];
                let w00: f32 = (1.0 - tx) * (1.0 - ty);
                let w10: f32 = tx * (1.0 - ty);
                let w01: f32 = (1.0 - tx) * ty;
                let w11: f32 = tx * ty;
                for c in 0..3 {
                    u[idx][c] = p00[c] * w00 + p10[c] * w10 + p01[c] * w01 + p11[c] * w11;
                }
            }
        }
    } else {
        let mut sum: [f64; 3] = [0.0; 3];
        let mut cnt: f64 = 0.0;
        for y in 0..h {
            for x in 0..w {
                let idx: usize = y * w + x;
                if interior[idx] {
                    continue;
                }
                let touches: bool = (x > 0 && interior[idx - 1])
                    || (x + 1 < w && interior[idx + 1])
                    || (y > 0 && interior[idx - w])
                    || (y + 1 < h && interior[idx + w]);
                if touches {
                    for c in 0..3 {
                        sum[c] += f64::from(boundary[idx][c]);
                    }
                    cnt += 1.0;
                }
            }
        }
        let mean: [f32; 3] = if cnt > 0.0 {
            [
                (sum[0] / cnt) as f32,
                (sum[1] / cnt) as f32,
                (sum[2] / cnt) as f32,
            ]
        } else {
            [0.0; 3]
        };
        for i in 0..n {
            if interior[i] {
                u[i] = mean;
            }
        }
    }
    let dim: f32 = w.max(h).max(2) as f32;
    let omega: f32 = (2.0 / (1.0 + (PI / dim).sin())).clamp(1.45, 1.90);
    let mut interior_coords: Vec<(usize, usize)> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            if interior[y * w + x] {
                interior_coords.push((x, y));
            }
        }
    }
    for _ in 0..POISSON_MAX_ITERS {
        let mut max_diff: f32 = 0.0;
        for parity in 0..2 {
            for &(x, y) in &interior_coords {
                if (x + y) % 2 != parity {
                    continue;
                }
                let idx: usize = y * w + x;
                let mut acc: [f32; 3] = [0.0; 3];
                let mut deg: f32 = 0.0;
                if x > 0 {
                    let nb: [f32; 3] = u[idx - 1];
                    acc[0] += nb[0];
                    acc[1] += nb[1];
                    acc[2] += nb[2];
                    deg += 1.0;
                }
                if x + 1 < w {
                    let nb: [f32; 3] = u[idx + 1];
                    acc[0] += nb[0];
                    acc[1] += nb[1];
                    acc[2] += nb[2];
                    deg += 1.0;
                }
                if y > 0 {
                    let nb: [f32; 3] = u[idx - w];
                    acc[0] += nb[0];
                    acc[1] += nb[1];
                    acc[2] += nb[2];
                    deg += 1.0;
                }
                if y + 1 < h {
                    let nb: [f32; 3] = u[idx + w];
                    acc[0] += nb[0];
                    acc[1] += nb[1];
                    acc[2] += nb[2];
                    deg += 1.0;
                }
                if deg <= 0.0 {
                    continue;
                }
                let inv_deg: f32 = 1.0 / deg;
                let cur: [f32; 3] = u[idx];
                let mut next: [f32; 3] = cur;
                for c in 0..3 {
                    let target: f32 = acc[c] * inv_deg;
                    let delta: f32 = (target - cur[c]) * omega;
                    next[c] = cur[c] + delta;
                    let ad: f32 = delta.abs();
                    if ad > max_diff {
                        max_diff = ad;
                    }
                }
                u[idx] = next;
            }
        }
        if max_diff < POISSON_TOLERANCE {
            break;
        }
    }
    u
}

/// Apply a true gradient-domain Poisson seamless healing stroke from `source` to `path` on the active layer.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `u64` - Owning document identifier for sharded cache lookups.
/// - `(u32, u32)` - Sample origin `(sx, sy)` in active-layer pixel coordinates.
/// - `&[(u32, u32)]` - Destination stroke vertices.
/// - `(f32, f32, f32)` - Brush `(radius, hardness, strength)` parameters.
/// - `bool` - Sample visible composite (`true`) or active layer (`false`).
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_heal_brush(
    state: &mut State,
    doc_id: u64,
    source_origin: (u32, u32),
    path: &[(u32, u32)],
    params: (f32, f32, f32),
    sample_all: bool,
) -> Result<(), String> {
    let (radius, hardness, strength): (f32, f32, f32) = params;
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
        state.render_all_for_doc(doc_id)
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
    let mut interior: Vec<bool> = vec![false; bw * bh];
    let mut boundary: Vec<[f32; 3]> = vec![[0.0; 3]; bw * bh];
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
            let raw_w: f32 = brush_falloff(min_d / radius, hardness);
            let sel: f32 = selection.as_ref().map_or(1.0, |s: &Arc<[f32]>| {
                s[y as usize * w as usize + x as usize]
            });
            let idx: usize = by * bw + bx;
            weight_map[idx] = raw_w;
            let sx: i32 = (x + dx_off).clamp(0, w as i32 - 1);
            let sy: i32 = (y + dy_off).clamp(0, h as i32 - 1);
            let s_px: [f32; 4] = sample_img.get_pixel(sx as u32, sy as u32).0;
            let d_px: [f32; 4] = orig_dst.get_pixel(x as u32, y as u32).0;
            let in_src: bool =
                (0..w as i32).contains(&(x + dx_off)) && (0..h as i32).contains(&(y + dy_off));
            if raw_w > 0.0 && sel > 0.0 && in_src && s_px[3] > 0.0 {
                interior[idx] = true;
            } else if s_px[3] > 0.0 && d_px[3] > 0.0 {
                boundary[idx] = [d_px[0] - s_px[0], d_px[1] - s_px[1], d_px[2] - s_px[2]];
            }
        }
    }
    let offset_field: Vec<[f32; 3]> = solve_harmonic_poisson(&interior, &boundary, bw, bh);
    let lock_alpha: bool = state.get_layers()[active].get_lock_alpha();
    let target_img: &mut Rgba32FImage =
        Arc::make_mut(state.get_mut_layers()[active].get_mut_image());
    for by in 0..bh {
        let y: u32 = (min_y + by as i32) as u32;
        for bx in 0..bw {
            let idx: usize = by * bw + bx;
            if !interior[idx] {
                continue;
            }
            let x: u32 = (min_x + bx as i32) as u32;
            let raw_w: f32 = weight_map[idx];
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
            let u: [f32; 3] = offset_field[idx];
            let dst: &mut [f32; 4] = &mut target_img.get_pixel_mut(x, y).0;
            let blend_w: f32 = eff * s_px[3];
            for c in 0..3 {
                let healed: f32 = s_px[c] + u[c];
                dst[c] = dst[c] + (healed - dst[c]) * blend_w;
            }
            if !lock_alpha && dst[3] < s_px[3] {
                dst[3] = dst[3] + (s_px[3] - dst[3]) * eff;
            }
        }
    }
    Ok(())
}

/// Automatically spot-heal a blemish using multi-ring annular boundary matching and Poisson seamless cloning.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `u64` - Owning document identifier for sharded cache lookups.
/// - `(u32, u32)` - Center of the spot to remove.
/// - `f32` - Positive spot radius.
/// - `f32` - Brush hardness in `[0, 1]`.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_spot_heal(
    state: &mut State,
    doc_id: u64,
    center: (u32, u32),
    radius: f32,
    hardness: f32,
) -> Result<(), String> {
    let (w, h): (u32, u32) = state.dimensions();
    if center.0 >= w || center.1 >= h {
        return Err(ERROR_HEAL_BOUNDS.to_owned());
    }
    let img: &Rgba32FImage = state.get_layers()[state.get_active()].source_image();
    let ring_r: f32 = (radius * 1.15).max(1.5);
    let mut ring_offsets: [(i32, i32); 12] = [(0, 0); 12];
    for (k, slot) in ring_offsets.iter_mut().enumerate() {
        let ang: f32 = (k as f32) * (TAU / 12.0);
        *slot = (
            (ang.cos() * ring_r).round() as i32,
            (ang.sin() * ring_r).round() as i32,
        );
    }
    let mut dst_ring: [Option<[f32; 3]>; 12] = [None; 12];
    for (k, &(ox, oy)) in ring_offsets.iter().enumerate() {
        let rx: i32 = center.0 as i32 + ox;
        let ry: i32 = center.1 as i32 + oy;
        if (0..w as i32).contains(&rx) && (0..h as i32).contains(&ry) {
            let p: [f32; 4] = img.get_pixel(rx as u32, ry as u32).0;
            if p[3] > 0.0 {
                dst_ring[k] = Some([p[0], p[1], p[2]]);
            }
        }
    }
    let dists: [f32; 2] = [
        (radius * 2.15).ceil().max(3.0),
        (radius * 3.15).ceil().max(5.0),
    ];
    let mut best: (u32, u32) = center;
    let mut best_score: f64 = f64::MAX;
    for &dist in &dists {
        for a_idx in 0..12 {
            let ang: f32 = (a_idx as f32) * (TAU / 12.0);
            let cx: i32 = center.0 as i32 + (ang.cos() * dist).round() as i32;
            let cy: i32 = center.1 as i32 + (ang.sin() * dist).round() as i32;
            if !(0..w as i32).contains(&cx) || !(0..h as i32).contains(&cy) {
                continue;
            }
            let cpx: [f32; 4] = img.get_pixel(cx as u32, cy as u32).0;
            if cpx[3] <= 0.0 {
                continue;
            }
            let mut ssd: f64 = 0.0;
            let mut samples: f64 = 0.0;
            let mut inner_var: f64 = 0.0;
            for (k, &(ox, oy)) in ring_offsets.iter().enumerate() {
                let Some(d_rgb) = dst_ring[k] else {
                    continue;
                };
                let sx: i32 = cx + ox;
                let sy: i32 = cy + oy;
                if !(0..w as i32).contains(&sx) || !(0..h as i32).contains(&sy) {
                    continue;
                }
                let s_px: [f32; 4] = img.get_pixel(sx as u32, sy as u32).0;
                if s_px[3] <= 0.0 {
                    continue;
                }
                for c in 0..3 {
                    let diff: f64 = f64::from(s_px[c] - d_rgb[c]);
                    ssd += diff * diff;
                    let cdiff: f64 = f64::from(s_px[c] - cpx[c]);
                    inner_var += cdiff * cdiff;
                }
                samples += 1.0;
            }
            if samples > 0.0 {
                let score: f64 = (ssd / samples) + 0.15 * (inner_var / samples);
                if score < best_score {
                    best_score = score;
                    best = (cx as u32, cy as u32);
                }
            }
        }
    }
    apply_heal_brush(
        state,
        doc_id,
        best,
        &[center],
        (radius, hardness, 1.0),
        false,
    )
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
/// - `u64` - Owning document identifier for sharded cache lookups.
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
    doc_id: u64,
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
    let sample_img: Rgba32FImage = state.render_all_for_doc(doc_id);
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

/// Runs two O(1) separable sliding-window box blur passes on one scalar plane with only two transposes.
///
/// # Arguments
///
/// - `&[f32]` - Input row-major scalar plane.
/// - `usize` - Plane width.
/// - `usize` - Plane height.
/// - `usize` - Half-window blur radius.
///
/// # Returns
///
/// - `Vec<f32>` - Double-pass low-frequency scalar plane.
fn blur_scalar_plane_two_pass_o1(plane: &[f32], w: usize, h: usize, radius: usize) -> Vec<f32> {
    let n: usize = w * h;
    let mut h1: Vec<f32> = vec![0.0; n];
    let mut h2: Vec<f32> = vec![0.0; n];
    box_blur_rows_o1(plane, &mut h1, w, h, radius);
    box_blur_rows_o1(&h1, &mut h2, w, h, radius);
    let trans_in: Vec<f32> = transpose_plane(&h2, w, h);
    let mut v1: Vec<f32> = vec![0.0; n];
    let mut v2: Vec<f32> = vec![0.0; n];
    box_blur_rows_o1(&trans_in, &mut v1, h, w, radius);
    box_blur_rows_o1(&v1, &mut v2, h, w, radius);
    transpose_plane(&v2, h, w)
}

/// Applies two O(1)-per-pixel separable box blur passes to RGB channels while preserving exact alpha.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source image.
/// - `usize` - Blur radius in pixels.
///
/// # Returns
///
/// - `Rgba32FImage` - Smooth low-frequency filtered image.
fn separable_two_pass_blur_rgb(src: &Rgba32FImage, radius: usize) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = src.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    let n: usize = w * h;
    let src_px: &[[f32; 4]] = src.as_raw().as_chunks::<4>().0;
    let mut pr: Vec<f32> = vec![0.0; n];
    let mut pg: Vec<f32> = vec![0.0; n];
    let mut pb: Vec<f32> = vec![0.0; n];
    for i in 0..n {
        let p: [f32; 4] = src_px[i];
        pr[i] = if p[0].is_finite() { p[0] } else { 0.0 };
        pg[i] = if p[1].is_finite() { p[1] } else { 0.0 };
        pb[i] = if p[2].is_finite() { p[2] } else { 0.0 };
    }
    let br: Vec<f32> = blur_scalar_plane_two_pass_o1(&pr, w, h, radius);
    let bg: Vec<f32> = blur_scalar_plane_two_pass_o1(&pg, w, h, radius);
    let bb: Vec<f32> = blur_scalar_plane_two_pass_o1(&pb, w, h, radius);
    let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    out.as_mut()
        .as_chunks_mut::<4>()
        .0
        .par_iter_mut()
        .enumerate()
        .for_each(|(i, slot): (usize, &mut [f32; 4])| {
            let a: f32 = if src_px[i][3].is_finite() {
                src_px[i][3].clamp(0.0, 1.0)
            } else {
                0.0
            };
            *slot = [br[i], bg[i], bb[i], a];
        });
    out
}

/// Splits the active layer into grouped lossless `"Low Frequency"` (color/tone) and `"High Frequency"` (`LinearLight`) layers.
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
    let src_layer: &Layer = &state.get_layers()[active];
    let orig: Rgba32FImage = src_layer.baked_image();
    let orig_visible: bool = src_layer.get_visible();
    let orig_opacity: f32 = src_layer.get_opacity();
    let orig_blend: Blend = src_layer.get_blend();
    let orig_clipped: bool = src_layer.get_clipped();
    let parent_group: Option<u32> = src_layer.group_id;
    let r: usize = radius as usize;
    let mut low_img: Rgba32FImage = separable_two_pass_blur_rgb(&orig, r);
    let (w, h): (u32, u32) = orig.dimensions();
    let orig_px: &[[f32; 4]] = orig.as_raw().as_chunks::<4>().0;
    let has_alpha_variation: bool = orig_px
        .iter()
        .any(|p: &[f32; 4]| !p[3].is_finite() || (p[3] - 1.0).abs() > 1.0e-6);
    let group_mask: Option<Arc<[f32]>> = if has_alpha_variation {
        let mask_plane: Vec<f32> = orig_px
            .iter()
            .map(|p: &[f32; 4]| {
                if p[3].is_finite() {
                    p[3].clamp(0.0, 1.0)
                } else {
                    0.0
                }
            })
            .collect();
        for p in low_img.as_mut().as_chunks_mut::<4>().0.iter_mut() {
            p[3] = 1.0;
        }
        Some(Arc::from(mask_plane))
    } else {
        None
    };
    let mut high_img: Rgba32FImage = Rgba32FImage::new(w, h);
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
            let or: f64 = if o[0].is_finite() {
                f64::from(o[0])
            } else {
                0.0
            };
            let og: f64 = if o[1].is_finite() {
                f64::from(o[1])
            } else {
                0.0
            };
            let ob: f64 = if o[2].is_finite() {
                f64::from(o[2])
            } else {
                0.0
            };
            dst[0] = saturate_f64_to_f32((or - f64::from(l[0])) * 0.5 + 0.5);
            dst[1] = saturate_f64_to_f32((og - f64::from(l[1])) * 0.5 + 0.5);
            dst[2] = saturate_f64_to_f32((ob - f64::from(l[2])) * 0.5 + 0.5);
            dst[3] = 1.0;
        });
    let gid: u32 = state
        .get_groups()
        .iter()
        .map(LayerGroup::get_id)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    let group_blend: Blend = if orig_blend == Blend::PassThrough {
        Blend::Normal
    } else {
        orig_blend
    };
    let group: LayerGroup = LayerGroup {
        id: gid,
        name: LAYER_FREQ_GROUP.to_owned(),
        parent_group_id: parent_group,
        visible: orig_visible,
        expanded: true,
        opacity: orig_opacity,
        blend: group_blend,
        clipped: orig_clipped,
        mask: group_mask,
        mask_enabled: true,
    };
    let mut low_layer: Layer =
        Layer::new(LAYER_FREQ_LOW.to_owned(), true, 1.0, Blend::Normal, low_img)?;
    low_layer.set_group_id(Some(gid));
    let mut high_layer: Layer = Layer::new(
        LAYER_FREQ_HIGH.to_owned(),
        true,
        1.0,
        Blend::LinearLight,
        high_img,
    )?;
    high_layer.set_group_id(Some(gid));
    state.get_mut_layers()[active].set_visible(false);
    let insert_at: usize = active + 1;
    state.get_mut_layers().insert(insert_at, low_layer);
    state.get_mut_layers().insert(insert_at + 1, high_layer);
    state.get_mut_groups().push(group);
    state.set_active(insert_at + 1);
    Ok(())
}

/// Deterministic SplitMix64 step used for reproducible PatchMatch random search.
///
/// # Arguments
///
/// - `&mut u64` - Mutable PRNG state.
///
/// # Returns
///
/// - `u64` - Next pseudorandom 64-bit integer.
fn patchmatch_next_u64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z: u64 = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Compute weighted squared patch distance between target `(x, y)` and source `(sx, sy)` with early exit.
///
/// # Arguments
///
/// - `&PatchGrid` - Working pyramid level grid.
/// - `(usize, usize)` - Target patch center `(x, y)`.
/// - `(usize, usize)` - Source patch center `(sx, sy)`.
/// - `f32` - Current best distance threshold for early termination.
///
/// # Returns
///
/// - `f32` - Weighted squared RGB distance (or `>= best` when aborted early).
fn patch_ssd(grid: &PatchGrid, dst: (usize, usize), src: (usize, usize), best: f32) -> f32 {
    let pr: isize = grid.pr as isize;
    let w_i: isize = grid.w as isize;
    let h_i: isize = grid.h as isize;
    let mut acc: f32 = 0.0;
    for dy in -pr..=pr {
        let ty: usize = (dst.1 as isize + dy).clamp(0, h_i - 1) as usize;
        let sy: usize = (src.1 as isize + dy).clamp(0, h_i - 1) as usize;
        let trow: usize = ty * grid.w;
        let srow: usize = sy * grid.w;
        for dx in -pr..=pr {
            let tx: usize = (dst.0 as isize + dx).clamp(0, w_i - 1) as usize;
            let sx: usize = (src.0 as isize + dx).clamp(0, w_i - 1) as usize;
            let ti: usize = trow + tx;
            let si: usize = srow + sx;
            let w: f32 = if grid.hole[ti] { 1.0 } else { 2.0 };
            let a: [f32; 3] = grid.rgb[ti];
            let b: [f32; 3] = grid.rgb[si];
            let dr: f32 = a[0] - b[0];
            let dg: f32 = a[1] - b[1];
            let db: f32 = a[2] - b[2];
            acc += (dr * dr + dg * dg + db * db) * w;
            if acc >= best {
                return acc;
            }
        }
    }
    acc
}

/// Build a [`PatchGrid`] by identifying all source patch centers whose patch footprint avoids the hole.
///
/// # Arguments
///
/// - `usize` - Grid width.
/// - `usize` - Grid height.
/// - `Vec<[f32; 3]>` - Initial RGB pixels.
/// - `Vec<bool>` - Hole mask.
///
/// # Returns
///
/// - `PatchGrid` - Ready-to-run PatchMatch level grid.
fn build_patch_grid(w: usize, h: usize, rgb: Vec<[f32; 3]>, hole: Vec<bool>) -> PatchGrid {
    let pr: usize = if w.min(h) >= 24 { 3 } else { 2 };
    let n: usize = w * h;
    let mut valid_src: Vec<bool> = vec![false; n];
    let mut src_list: Vec<(usize, usize)> = Vec::new();
    for y in pr..h.saturating_sub(pr) {
        for x in pr..w.saturating_sub(pr) {
            let mut clean: bool = true;
            'check: for dy in (y - pr)..=(y + pr) {
                for dx in (x - pr)..=(x + pr) {
                    if hole[dy * w + dx] {
                        clean = false;
                        break 'check;
                    }
                }
            }
            if clean {
                valid_src[y * w + x] = true;
                src_list.push((x, y));
            }
        }
    }
    if src_list.is_empty() {
        for y in 0..h {
            for x in 0..w {
                if !hole[y * w + x] {
                    valid_src[y * w + x] = true;
                    src_list.push((x, y));
                }
            }
        }
    }
    PatchGrid {
        w,
        h,
        pr,
        rgb,
        hole,
        valid_src,
        src_list,
    }
}

/// Run PatchMatch propagation + random search + EM patch voting at one pyramid level.
///
/// # Arguments
///
/// - `&mut PatchGrid` - Target pyramid level grid whose hole RGB values are updated in place.
/// - `Option<(&PatchNnf, usize, usize)>` - Optional coarser NNF `(nnf, coarse_w, coarse_h)` to upsample.
/// - `usize` - Number of EM search-and-vote iterations at this level.
///
/// # Returns
///
/// - `PatchNnf` - Converged nearest-neighbor field for this level.
fn run_patchmatch_level(
    grid: &mut PatchGrid,
    coarse_nnf: Option<(&PatchNnf, usize, usize)>,
    em_iters: usize,
) -> PatchNnf {
    let w: usize = grid.w;
    let h: usize = grid.h;
    let pr: usize = grid.pr;
    let n: usize = w * h;
    let mut nnf: PatchNnf = PatchNnf {
        sx: vec![0; n],
        sy: vec![0; n],
        dist: vec![f32::MAX; n],
    };
    if grid.src_list.is_empty() {
        return nnf;
    }
    let mut rng: u64 = PATCHMATCH_SEED ^ ((w as u64) << 16) ^ (h as u64);
    let mut active_zone: Vec<bool> = vec![false; n];
    for y in 0..h {
        for x in 0..w {
            if !grid.hole[y * w + x] {
                continue;
            }
            let y0: usize = y.saturating_sub(pr);
            let y1: usize = (y + pr).min(h - 1);
            let x0: usize = x.saturating_sub(pr);
            let x1: usize = (x + pr).min(w - 1);
            for ay in y0..=y1 {
                for ax in x0..=x1 {
                    active_zone[ay * w + ax] = true;
                }
            }
        }
    }
    let src_len: usize = grid.src_list.len();
    for y in 0..h {
        for x in 0..w {
            let idx: usize = y * w + x;
            if !active_zone[idx] {
                continue;
            }
            let mut chosen: (usize, usize) =
                grid.src_list[(patchmatch_next_u64(&mut rng) as usize) % src_len];
            if let Some((cnnf, cw, ch)) = coarse_nnf {
                let cx: usize = (x / 2).min(cw - 1);
                let cy: usize = (y / 2).min(ch - 1);
                let cidx: usize = cy * cw + cx;
                let ux: usize = (cnnf.sx[cidx] * 2 + (x & 1)).min(w - 1);
                let uy: usize = (cnnf.sy[cidx] * 2 + (y & 1)).min(h - 1);
                if grid.valid_src[uy * w + ux] {
                    chosen = (ux, uy);
                }
            }
            nnf.sx[idx] = chosen.0;
            nnf.sy[idx] = chosen.1;
            nnf.dist[idx] = patch_ssd(grid, (x, y), chosen, f32::MAX);
        }
    }
    let max_rad: usize = w.max(h) / 2;
    for _ in 0..em_iters {
        for y in 0..h {
            for x in 0..w {
                let idx: usize = y * w + x;
                if active_zone[idx] {
                    nnf.dist[idx] = patch_ssd(grid, (x, y), (nnf.sx[idx], nnf.sy[idx]), f32::MAX);
                }
            }
        }
        for pass in 0..4 {
            let reverse: bool = pass % 2 == 1;
            for yi in 0..h {
                let y: usize = if reverse { h - 1 - yi } else { yi };
                for xi in 0..w {
                    let x: usize = if reverse { w - 1 - xi } else { xi };
                    let idx: usize = y * w + x;
                    if !active_zone[idx] {
                        continue;
                    }
                    let mut bx: usize = nnf.sx[idx];
                    let mut by: usize = nnf.sy[idx];
                    let mut bd: f32 = nnf.dist[idx];
                    if !reverse {
                        if x > 0 && active_zone[idx - 1] {
                            let cx: usize = nnf.sx[idx - 1] + 1;
                            let cy: usize = nnf.sy[idx - 1];
                            if cx < w && grid.valid_src[cy * w + cx] {
                                let d: f32 = patch_ssd(grid, (x, y), (cx, cy), bd);
                                if d < bd {
                                    bx = cx;
                                    by = cy;
                                    bd = d;
                                }
                            }
                        }
                        if y > 0 && active_zone[idx - w] {
                            let cx: usize = nnf.sx[idx - w];
                            let cy: usize = nnf.sy[idx - w] + 1;
                            if cy < h && grid.valid_src[cy * w + cx] {
                                let d: f32 = patch_ssd(grid, (x, y), (cx, cy), bd);
                                if d < bd {
                                    bx = cx;
                                    by = cy;
                                    bd = d;
                                }
                            }
                        }
                    } else {
                        if x + 1 < w && active_zone[idx + 1] && nnf.sx[idx + 1] > 0 {
                            let cx: usize = nnf.sx[idx + 1] - 1;
                            let cy: usize = nnf.sy[idx + 1];
                            if grid.valid_src[cy * w + cx] {
                                let d: f32 = patch_ssd(grid, (x, y), (cx, cy), bd);
                                if d < bd {
                                    bx = cx;
                                    by = cy;
                                    bd = d;
                                }
                            }
                        }
                        if y + 1 < h && active_zone[idx + w] && nnf.sy[idx + w] > 0 {
                            let cx: usize = nnf.sx[idx + w];
                            let cy: usize = nnf.sy[idx + w] - 1;
                            if grid.valid_src[cy * w + cx] {
                                let d: f32 = patch_ssd(grid, (x, y), (cx, cy), bd);
                                if d < bd {
                                    bx = cx;
                                    by = cy;
                                    bd = d;
                                }
                            }
                        }
                    }
                    let mut rad: usize = max_rad.max(1);
                    while rad >= 1 {
                        let lo_x: usize = bx.saturating_sub(rad);
                        let hi_x: usize = (bx + rad).min(w - 1);
                        let lo_y: usize = by.saturating_sub(rad);
                        let hi_y: usize = (by + rad).min(h - 1);
                        let span_x: usize = (hi_x - lo_x + 1).max(1);
                        let span_y: usize = (hi_y - lo_y + 1).max(1);
                        let cx: usize = lo_x + (patchmatch_next_u64(&mut rng) as usize % span_x);
                        let cy: usize = lo_y + (patchmatch_next_u64(&mut rng) as usize % span_y);
                        if grid.valid_src[cy * w + cx] {
                            let d: f32 = patch_ssd(grid, (x, y), (cx, cy), bd);
                            if d < bd {
                                bx = cx;
                                by = cy;
                                bd = d;
                            }
                        }
                        rad /= 2;
                    }
                    nnf.sx[idx] = bx;
                    nnf.sy[idx] = by;
                    nnf.dist[idx] = bd;
                }
            }
        }
        let mut vote_rgb: Vec<[f64; 3]> = vec![[0.0; 3]; n];
        let mut vote_w: Vec<f64> = vec![0.0; n];
        let pr_i: isize = pr as isize;
        let w_i: isize = w as isize;
        let h_i: isize = h as isize;
        for qy in 0..h {
            for qx in 0..w {
                let qidx: usize = qy * w + qx;
                if !active_zone[qidx] {
                    continue;
                }
                let weight: f64 = 1.0 / (f64::from(nnf.dist[qidx]) + 1.0e-4);
                let sx: isize = nnf.sx[qidx] as isize;
                let sy: isize = nnf.sy[qidx] as isize;
                for dy in -pr_i..=pr_i {
                    let ty: isize = qy as isize + dy;
                    let py: isize = sy + dy;
                    if !(0..h_i).contains(&ty) || !(0..h_i).contains(&py) {
                        continue;
                    }
                    for dx in -pr_i..=pr_i {
                        let tx: isize = qx as isize + dx;
                        let px: isize = sx + dx;
                        if !(0..w_i).contains(&tx) || !(0..w_i).contains(&px) {
                            continue;
                        }
                        let ti: usize = ty as usize * w + tx as usize;
                        if !grid.hole[ti] {
                            continue;
                        }
                        let sample: [f32; 3] = grid.rgb[py as usize * w + px as usize];
                        vote_rgb[ti][0] += f64::from(sample[0]) * weight;
                        vote_rgb[ti][1] += f64::from(sample[1]) * weight;
                        vote_rgb[ti][2] += f64::from(sample[2]) * weight;
                        vote_w[ti] += weight;
                    }
                }
            }
        }
        for i in 0..n {
            if grid.hole[i] && vote_w[i] > 0.0 {
                grid.rgb[i] = [
                    (vote_rgb[i][0] / vote_w[i]) as f32,
                    (vote_rgb[i][1] / vote_w[i]) as f32,
                    (vote_rgb[i][2] / vote_w[i]) as f32,
                ];
            }
        }
    }
    nnf
}

/// Recursively synthesize hole pixels coarse-to-fine via PatchMatch and return synthesized RGB.
///
/// # Arguments
///
/// - `usize` - ROI width.
/// - `usize` - ROI height.
/// - `Vec<[f32; 3]>` - Initial ROI RGB pixels.
/// - `Vec<bool>` - ROI hole mask.
/// - `usize` - Remaining maximum pyramid depth.
///
/// # Returns
///
/// - `(Vec<[f32; 3]>, PatchNnf)` - Synthesized RGB pixels and converged NNF at this level.
fn synthesize_patchmatch_pyramid(
    w: usize,
    h: usize,
    mut rgb: Vec<[f32; 3]>,
    hole: Vec<bool>,
    depth: usize,
) -> (Vec<[f32; 3]>, PatchNnf) {
    let mut hole_count: usize = 0;
    for &in_hole in &hole {
        if in_hole {
            hole_count += 1;
        }
    }
    let coarse_opt: Option<(PatchNnf, usize, usize)> =
        if depth > 0 && w >= 24 && h >= 24 && hole_count > 64 {
            let cw: usize = w.div_ceil(2);
            let ch: usize = h.div_ceil(2);
            let mut c_rgb: Vec<[f32; 3]> = vec![[0.0; 3]; cw * ch];
            let mut c_hole: Vec<bool> = vec![false; cw * ch];
            for cy in 0..ch {
                let fy0: usize = cy * 2;
                let fy1: usize = (fy0 + 1).min(h - 1);
                for cx in 0..cw {
                    let fx0: usize = cx * 2;
                    let fx1: usize = (fx0 + 1).min(w - 1);
                    let mut sum_known: [f32; 3] = [0.0; 3];
                    let mut cnt_known: f32 = 0.0;
                    let mut sum_all: [f32; 3] = [0.0; 3];
                    let mut all_hole: bool = true;
                    for fy in [fy0, fy1] {
                        for fx in [fx0, fx1] {
                            let idx: usize = fy * w + fx;
                            for c in 0..3 {
                                sum_all[c] += rgb[idx][c];
                            }
                            if !hole[idx] {
                                all_hole = false;
                                for c in 0..3 {
                                    sum_known[c] += rgb[idx][c];
                                }
                                cnt_known += 1.0;
                            }
                        }
                    }
                    let ci: usize = cy * cw + cx;
                    c_hole[ci] = all_hole;
                    c_rgb[ci] = if cnt_known > 0.0 {
                        [
                            sum_known[0] / cnt_known,
                            sum_known[1] / cnt_known,
                            sum_known[2] / cnt_known,
                        ]
                    } else {
                        [sum_all[0] * 0.25, sum_all[1] * 0.25, sum_all[2] * 0.25]
                    };
                }
            }
            let (c_synth, c_nnf): (Vec<[f32; 3]>, PatchNnf) =
                synthesize_patchmatch_pyramid(cw, ch, c_rgb, c_hole, depth - 1);
            for y in 0..h {
                let cy: usize = (y / 2).min(ch - 1);
                for x in 0..w {
                    let idx: usize = y * w + x;
                    if hole[idx] {
                        let cx: usize = (x / 2).min(cw - 1);
                        rgb[idx] = c_synth[cy * cw + cx];
                    }
                }
            }
            Some((c_nnf, cw, ch))
        } else {
            let diffused: Vec<[f32; 3]> = solve_harmonic_poisson(&hole, &rgb, w, h);
            for i in 0..(w * h) {
                if hole[i] {
                    rgb[i] = diffused[i];
                }
            }
            None
        };
    let mut grid: PatchGrid = build_patch_grid(w, h, rgb, hole);
    let em_iters: usize = if coarse_opt.is_some() { 2 } else { 3 };
    let nnf: PatchNnf = run_patchmatch_level(
        &mut grid,
        coarse_opt
            .as_ref()
            .map(|(n, cw, ch): &(PatchNnf, usize, usize)| (n, *cw, *ch)),
        em_iters,
    );
    (grid.rgb, nnf)
}

/// Fill the active selection on the active layer using PatchMatch texture synthesis and Poisson seamless blending.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_content_aware_fill(state: &mut State) -> Result<(), String> {
    let active: usize = state.get_active();
    if state.get_layers()[active].get_lock_pixels() {
        return Err(ERROR_PIXELS_LOCKED.to_owned());
    }
    let Some(selection) = state.get_selection_arc() else {
        return Err(ERROR_CAF_SELECTION.to_owned());
    };
    let (w_u32, h_u32): (u32, u32) = state.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    let mut hx0: usize = w;
    let mut hx1: usize = 0;
    let mut hy0: usize = h;
    let mut hy1: usize = 0;
    let mut hole_count: usize = 0;
    for y in 0..h {
        let row_off: usize = y * w;
        for x in 0..w {
            if selection[row_off + x] > CAF_HOLE_THRESHOLD {
                hole_count += 1;
                hx0 = hx0.min(x);
                hx1 = hx1.max(x + 1);
                hy0 = hy0.min(y);
                hy1 = hy1.max(y + 1);
            }
        }
    }
    if hole_count == 0 || hole_count >= w * h {
        return Err(ERROR_CAF_SELECTION.to_owned());
    }
    let hole_span: usize = (hx1 - hx0).max(hy1 - hy0);
    let pad: usize = (hole_span * 3).max(64);
    let rx0: usize = hx0.saturating_sub(pad);
    let ry0: usize = hy0.saturating_sub(pad);
    let rx1: usize = (hx1 + pad).min(w);
    let ry1: usize = (hy1 + pad).min(h);
    let rw: usize = rx1 - rx0;
    let rh: usize = ry1 - ry0;
    let orig: Rgba32FImage = state.get_layers()[active].source_image().clone();
    let mut roi_rgb: Vec<[f32; 3]> = Vec::with_capacity(rw * rh);
    let mut roi_hole: Vec<bool> = Vec::with_capacity(rw * rh);
    for y in ry0..ry1 {
        let row_off: usize = y * w;
        for x in rx0..rx1 {
            let p: [f32; 4] = orig.get_pixel(x as u32, y as u32).0;
            roi_rgb.push([p[0], p[1], p[2]]);
            roi_hole.push(selection[row_off + x] > CAF_HOLE_THRESHOLD);
        }
    }
    let (synth_rgb, _): (Vec<[f32; 3]>, PatchNnf) =
        synthesize_patchmatch_pyramid(rw, rh, roi_rgb, roi_hole.clone(), 2);
    let bx0: usize = (hx0 - rx0).saturating_sub(1);
    let by0: usize = (hy0 - ry0).saturating_sub(1);
    let bx1: usize = (hx1 - rx0 + 1).min(rw);
    let by1: usize = (hy1 - ry0 + 1).min(rh);
    let bw: usize = bx1 - bx0;
    let bh: usize = by1 - by0;
    let mut p_int: Vec<bool> = vec![false; bw * bh];
    for ly in 0..bh {
        let ry: usize = by0 + ly;
        for lx in 0..bw {
            let rx: usize = bx0 + lx;
            p_int[ly * bw + lx] = roi_hole[ry * rw + rx];
        }
    }
    let mut p_bnd: Vec<[f32; 3]> = vec![[0.0; 3]; bw * bh];
    let mut has_bnd: Vec<bool> = vec![false; bw * bh];
    let mut bnd_sum: [f64; 3] = [0.0; 3];
    let mut bnd_cnt: f64 = 0.0;
    for ly in 0..bh {
        let ry: usize = by0 + ly;
        for lx in 0..bw {
            let pidx: usize = ly * bw + lx;
            if p_int[pidx] {
                continue;
            }
            let rx: usize = bx0 + lx;
            let mut g_sum: [f32; 3] = [0.0; 3];
            let mut g_cnt: f32 = 0.0;
            if lx > 0 && p_int[pidx - 1] {
                let nb: [f32; 3] = synth_rgb[ry * rw + rx - 1];
                for c in 0..3 {
                    g_sum[c] += nb[c];
                }
                g_cnt += 1.0;
            }
            if lx + 1 < bw && p_int[pidx + 1] {
                let nb: [f32; 3] = synth_rgb[ry * rw + rx + 1];
                for c in 0..3 {
                    g_sum[c] += nb[c];
                }
                g_cnt += 1.0;
            }
            if ly > 0 && p_int[pidx - bw] {
                let nb: [f32; 3] = synth_rgb[(ry - 1) * rw + rx];
                for c in 0..3 {
                    g_sum[c] += nb[c];
                }
                g_cnt += 1.0;
            }
            if ly + 1 < bh && p_int[pidx + bw] {
                let nb: [f32; 3] = synth_rgb[(ry + 1) * rw + rx];
                for c in 0..3 {
                    g_sum[c] += nb[c];
                }
                g_cnt += 1.0;
            }
            if g_cnt > 0.0 {
                let d: [f32; 4] = orig.get_pixel((rx0 + rx) as u32, (ry0 + ry) as u32).0;
                let diff: [f32; 3] = [
                    d[0] - g_sum[0] / g_cnt,
                    d[1] - g_sum[1] / g_cnt,
                    d[2] - g_sum[2] / g_cnt,
                ];
                p_bnd[pidx] = diff;
                has_bnd[pidx] = true;
                for c in 0..3 {
                    bnd_sum[c] += f64::from(diff[c]);
                }
                bnd_cnt += 1.0;
            }
        }
    }
    let global_bnd: [f32; 3] = if bnd_cnt > 0.0 {
        [
            (bnd_sum[0] / bnd_cnt) as f32,
            (bnd_sum[1] / bnd_cnt) as f32,
            (bnd_sum[2] / bnd_cnt) as f32,
        ]
    } else {
        [0.0; 3]
    };
    for ly in 0..bh {
        for lx in 0..bw {
            let pidx: usize = ly * bw + lx;
            if p_int[pidx] || has_bnd[pidx] {
                continue;
            }
            let mut n_sum: [f32; 3] = [0.0; 3];
            let mut n_cnt: f32 = 0.0;
            let y0: usize = ly.saturating_sub(1);
            let y1: usize = (ly + 1).min(bh - 1);
            let x0: usize = lx.saturating_sub(1);
            let x1: usize = (lx + 1).min(bw - 1);
            for ny in y0..=y1 {
                for nx in x0..=x1 {
                    let ni: usize = ny * bw + nx;
                    if has_bnd[ni] {
                        for c in 0..3 {
                            n_sum[c] += p_bnd[ni][c];
                        }
                        n_cnt += 1.0;
                    }
                }
            }
            p_bnd[pidx] = if n_cnt > 0.0 {
                [n_sum[0] / n_cnt, n_sum[1] / n_cnt, n_sum[2] / n_cnt]
            } else {
                global_bnd
            };
        }
    }
    let offset_field: Vec<[f32; 3]> = solve_harmonic_poisson(&p_int, &p_bnd, bw, bh);
    let lock_alpha: bool = state.get_layers()[active].get_lock_alpha();
    let target_img: &mut Rgba32FImage =
        Arc::make_mut(state.get_mut_layers()[active].get_mut_image());
    for ly in 0..bh {
        let ry: usize = by0 + ly;
        let gy: usize = ry0 + ry;
        for lx in 0..bw {
            let rx: usize = bx0 + lx;
            let gx: usize = rx0 + rx;
            let sel: f32 = selection[gy * w + gx];
            if sel <= 0.0 {
                continue;
            }
            let ridx: usize = ry * rw + rx;
            let pidx: usize = ly * bw + lx;
            let g: [f32; 3] = synth_rgb[ridx];
            let u: [f32; 3] = offset_field[pidx];
            let dst: &mut [f32; 4] = &mut target_img.get_pixel_mut(gx as u32, gy as u32).0;
            for c in 0..3 {
                let blended: f32 = g[c] + u[c];
                dst[c] = dst[c] + (blended - dst[c]) * sel;
            }
            if !lock_alpha && dst[3] < 1.0 {
                dst[3] = (dst[3] + (1.0 - dst[3]) * sel).clamp(0.0, 1.0);
            }
        }
    }
    Ok(())
}

/// Sanitizes one straight-alpha RGBA pixel into finite `f64` channels with clamped alpha.
///
/// # Arguments
///
/// - `[f32; 4]` - Source pixel.
///
/// # Returns
///
/// - `[f64; 4]` - Finite pixel in `f64` with alpha in `0..=1`.
fn sanitize_retouch_px(p: [f32; 4]) -> [f64; 4] {
    [
        if p[0].is_finite() {
            f64::from(p[0])
        } else {
            0.0
        },
        if p[1].is_finite() {
            f64::from(p[1])
        } else {
            0.0
        },
        if p[2].is_finite() {
            f64::from(p[2])
        } else {
            0.0
        },
        if p[3].is_finite() {
            f64::from(p[3]).clamp(0.0, 1.0)
        } else {
            0.0
        },
    ]
}

/// Bilinearly samples a straight-alpha RGBA image in `f64`, returning `None` outside `[0, w) x [0, h)`.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source image.
/// - `f32` - Continuous X sample coordinate.
/// - `f32` - Continuous Y sample coordinate.
///
/// # Returns
///
/// - `Option<[f64; 4]>` - Finite straight-alpha RGBA sample or `None` when out of bounds.
fn sample_retouch_bilinear_f64(img: &Rgba32FImage, x: f32, y: f32) -> Option<[f64; 4]> {
    let (w_u32, h_u32): (u32, u32) = img.dimensions();
    if w_u32 == 0 || h_u32 == 0 || !x.is_finite() || !y.is_finite() {
        return None;
    }
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    if x < -0.5 || y < -0.5 || x > (w as f32 - 0.5) || y > (h as f32 - 0.5) {
        return None;
    }
    let cx: f64 = f64::from(x).clamp(0.0, (w - 1) as f64);
    let cy: f64 = f64::from(y).clamp(0.0, (h - 1) as f64);
    let x0: usize = (cx.floor() as usize).min(w - 1);
    let y0: usize = (cy.floor() as usize).min(h - 1);
    let x1: usize = (x0 + 1).min(w - 1);
    let y1: usize = (y0 + 1).min(h - 1);
    let tx: f64 = cx - x0 as f64;
    let ty: f64 = cy - y0 as f64;
    let w00: f64 = (1.0 - tx) * (1.0 - ty);
    let w10: f64 = tx * (1.0 - ty);
    let w01: f64 = (1.0 - tx) * ty;
    let w11: f64 = tx * ty;
    let raw: &[[f32; 4]] = img.as_raw().as_chunks::<4>().0;
    let p00: [f64; 4] = sanitize_retouch_px(raw[y0 * w + x0]);
    let p10: [f64; 4] = sanitize_retouch_px(raw[y0 * w + x1]);
    let p01: [f64; 4] = sanitize_retouch_px(raw[y1 * w + x0]);
    let p11: [f64; 4] = sanitize_retouch_px(raw[y1 * w + x1]);
    let a00: f64 = p00[3] * w00;
    let a10: f64 = p10[3] * w10;
    let a01: f64 = p01[3] * w01;
    let a11: f64 = p11[3] * w11;
    let a: f64 = (a00 + a10 + a01 + a11).clamp(0.0, 1.0);
    if a <= 1.0e-6 {
        return Some([0.0; 4]);
    }
    let inv_a: f64 = 1.0 / a;
    Some([
        (p00[0] * a00 + p10[0] * a10 + p01[0] * a01 + p11[0] * a11) * inv_a,
        (p00[1] * a00 + p10[1] * a10 + p01[1] * a01 + p11[1] * a11) * inv_a,
        (p00[2] * a00 + p10[2] * a10 + p01[2] * a01 + p11[2] * a11) * inv_a,
        a,
    ])
}

/// Generates bounded arc-length spaced brush dab centers along a polyline, clipping off-canvas segments safely.
///
/// # Arguments
///
/// - `&[(f32, f32)]` - Non-empty polyline vertices.
/// - `f32` - Center-to-center dab spacing in pixels (`>= 1.0`).
/// - `(u32, u32)` - Document `(width, height)`.
/// - `f32` - Brush radius used to pad the visible clip rectangle.
///
/// # Returns
///
/// - `Vec<(f32, f32)>` - Bounded dab centers affecting the canvas.
fn sample_spaced_dabs(
    points: &[(f32, f32)],
    step_px: f32,
    dims: (u32, u32),
    radius: f32,
) -> Vec<(f32, f32)> {
    let mut dabs: Vec<(f32, f32)> = Vec::new();
    if points.is_empty() {
        return dabs;
    }
    let min_x: f64 = -f64::from(radius);
    let min_y: f64 = -f64::from(radius);
    let max_x: f64 = f64::from(dims.0) + f64::from(radius);
    let max_y: f64 = f64::from(dims.1) + f64::from(radius);
    let p0: (f32, f32) = points[0];
    if (min_x..=max_x).contains(&f64::from(p0.0)) && (min_y..=max_y).contains(&f64::from(p0.1)) {
        dabs.push(p0);
    }
    let step: f64 = f64::from(step_px.max(1.0));
    let mut carry: f64 = 0.0;
    let mut prev: (f32, f32) = p0;
    for &next in &points[1..] {
        let dx: f64 = f64::from(next.0) - f64::from(prev.0);
        let dy: f64 = f64::from(next.1) - f64::from(prev.1);
        let seg_len: f64 = (dx * dx + dy * dy).sqrt();
        if !seg_len.is_finite() || seg_len <= 1.0e-5 {
            prev = next;
            continue;
        }
        let inv_len: f64 = 1.0 / seg_len;
        let ux: f64 = dx * inv_len;
        let uy: f64 = dy * inv_len;
        let mut t_lo: f64 = 0.0;
        let mut t_hi: f64 = seg_len;
        let clip_axis: [(f64, f64, f64, f64); 2] = [
            (f64::from(prev.0), ux, min_x, max_x),
            (f64::from(prev.1), uy, min_y, max_y),
        ];
        let mut visible: bool = true;
        for (orig, dir, lo_b, hi_b) in clip_axis {
            if dir.abs() <= 1.0e-12 {
                if orig < lo_b || orig > hi_b {
                    visible = false;
                    break;
                }
            } else {
                let mut a: f64 = (lo_b - orig) / dir;
                let mut b: f64 = (hi_b - orig) / dir;
                if a > b {
                    swap(&mut a, &mut b);
                }
                t_lo = t_lo.max(a);
                t_hi = t_hi.min(b);
                if t_lo > t_hi {
                    visible = false;
                    break;
                }
            }
        }
        if visible {
            let first_offset: f64 = step - carry;
            let start_k: f64 = if t_lo <= first_offset {
                0.0
            } else {
                ((t_lo - first_offset) / step).ceil()
            };
            let mut dist: f64 = first_offset + start_k * step;
            while dist <= t_hi && dabs.len() < 8192 {
                dabs.push((
                    (f64::from(prev.0) + ux * dist) as f32,
                    (f64::from(prev.1) + uy * dist) as f32,
                ));
                dist += step;
            }
        }
        let total_dabs: f64 = ((seg_len + carry) / step).floor();
        carry = (seg_len + carry) - total_dabs * step;
        prev = next;
    }
    dabs
}

/// Solves the discrete 2D Laplace equation `Delta u = 0` in `f64` for overflow-proof extreme-HDR Poisson blending.
///
/// # Arguments
///
/// - `&[bool]` - Row-major interior domain flags.
/// - `&[[f64; 3]]` - Row-major Dirichlet boundary offsets `f* - g`.
/// - `usize` - Grid width.
/// - `usize` - Grid height.
///
/// # Returns
///
/// - `Vec<[f64; 3]>` - Solved harmonic offset field in `f64`.
fn solve_harmonic_poisson_f64(
    interior: &[bool],
    boundary: &[[f64; 3]],
    w: usize,
    h: usize,
) -> Vec<[f64; 3]> {
    let n: usize = w * h;
    if n == 0 || !interior.iter().any(|&v: &bool| v) {
        return boundary.to_vec();
    }
    if interior.iter().all(|&v: &bool| v) {
        return vec![[0.0; 3]; n];
    }
    let mut u: Vec<[f64; 3]> = boundary.to_vec();
    if w.max(h) > 24 && w >= 4 && h >= 4 {
        let cw: usize = w.div_ceil(2);
        let ch: usize = h.div_ceil(2);
        let mut c_int: Vec<bool> = vec![true; cw * ch];
        let mut c_bnd: Vec<[f64; 3]> = vec![[0.0; 3]; cw * ch];
        for cy in 0..ch {
            let fy0: usize = cy * 2;
            let fy1: usize = (fy0 + 1).min(h - 1);
            for cx in 0..cw {
                let fx0: usize = cx * 2;
                let fx1: usize = (fx0 + 1).min(w - 1);
                let mut all_in: bool = true;
                let mut bsum: [f64; 3] = [0.0; 3];
                let mut bcnt: f64 = 0.0;
                for fy in [fy0, fy1] {
                    for fx in [fx0, fx1] {
                        let idx: usize = fy * w + fx;
                        if !interior[idx] {
                            all_in = false;
                            for c in 0..3 {
                                bsum[c] += boundary[idx][c];
                            }
                            bcnt += 1.0;
                        }
                    }
                }
                let cidx: usize = cy * cw + cx;
                c_int[cidx] = all_in;
                if bcnt > 0.0 {
                    c_bnd[cidx] = [bsum[0] / bcnt, bsum[1] / bcnt, bsum[2] / bcnt];
                }
            }
        }
        let coarse_u: Vec<[f64; 3]> = solve_harmonic_poisson_f64(&c_int, &c_bnd, cw, ch);
        for y in 0..h {
            let fy: f64 = (y as f64 * 0.5).min((ch - 1) as f64);
            let cy0: usize = (fy.floor() as usize).min(ch - 1);
            let cy1: usize = (cy0 + 1).min(ch - 1);
            let ty: f64 = fy - cy0 as f64;
            for x in 0..w {
                let idx: usize = y * w + x;
                if !interior[idx] {
                    continue;
                }
                let fx: f64 = (x as f64 * 0.5).min((cw - 1) as f64);
                let cx0: usize = (fx.floor() as usize).min(cw - 1);
                let cx1: usize = (cx0 + 1).min(cw - 1);
                let tx: f64 = fx - cx0 as f64;
                let p00: [f64; 3] = coarse_u[cy0 * cw + cx0];
                let p10: [f64; 3] = coarse_u[cy0 * cw + cx1];
                let p01: [f64; 3] = coarse_u[cy1 * cw + cx0];
                let p11: [f64; 3] = coarse_u[cy1 * cw + cx1];
                let w00: f64 = (1.0 - tx) * (1.0 - ty);
                let w10: f64 = tx * (1.0 - ty);
                let w01: f64 = (1.0 - tx) * ty;
                let w11: f64 = tx * ty;
                for c in 0..3 {
                    u[idx][c] = p00[c] * w00 + p10[c] * w10 + p01[c] * w01 + p11[c] * w11;
                }
            }
        }
    } else {
        let mut sum: [f64; 3] = [0.0; 3];
        let mut cnt: f64 = 0.0;
        for y in 0..h {
            for x in 0..w {
                let idx: usize = y * w + x;
                if interior[idx] {
                    continue;
                }
                let touches: bool = (x > 0 && interior[idx - 1])
                    || (x + 1 < w && interior[idx + 1])
                    || (y > 0 && interior[idx - w])
                    || (y + 1 < h && interior[idx + w]);
                if touches {
                    for c in 0..3 {
                        sum[c] += boundary[idx][c];
                    }
                    cnt += 1.0;
                }
            }
        }
        let mean: [f64; 3] = if cnt > 0.0 {
            [sum[0] / cnt, sum[1] / cnt, sum[2] / cnt]
        } else {
            [0.0; 3]
        };
        for i in 0..n {
            if interior[i] {
                u[i] = mean;
            }
        }
    }
    let dim: f64 = w.max(h).max(2) as f64;
    let omega: f64 = (2.0 / (1.0 + (f64::from(PI) / dim).sin())).clamp(1.45, 1.90);
    let mut interior_coords: Vec<(usize, usize)> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            if interior[y * w + x] {
                interior_coords.push((x, y));
            }
        }
    }
    for _ in 0..POISSON_MAX_ITERS {
        let mut max_diff: f64 = 0.0;
        for parity in 0..2 {
            for &(x, y) in &interior_coords {
                if (x + y) % 2 != parity {
                    continue;
                }
                let idx: usize = y * w + x;
                let mut acc: [f64; 3] = [0.0; 3];
                let mut deg: f64 = 0.0;
                if x > 0 {
                    let nb: [f64; 3] = u[idx - 1];
                    for c in 0..3 {
                        acc[c] += nb[c];
                    }
                    deg += 1.0;
                }
                if x + 1 < w {
                    let nb: [f64; 3] = u[idx + 1];
                    for c in 0..3 {
                        acc[c] += nb[c];
                    }
                    deg += 1.0;
                }
                if y > 0 {
                    let nb: [f64; 3] = u[idx - w];
                    for c in 0..3 {
                        acc[c] += nb[c];
                    }
                    deg += 1.0;
                }
                if y + 1 < h {
                    let nb: [f64; 3] = u[idx + w];
                    for c in 0..3 {
                        acc[c] += nb[c];
                    }
                    deg += 1.0;
                }
                if deg <= 0.0 {
                    continue;
                }
                let inv_deg: f64 = 1.0 / deg;
                let cur: [f64; 3] = u[idx];
                let mut next: [f64; 3] = cur;
                for c in 0..3 {
                    let target: f64 = acc[c] * inv_deg;
                    let delta: f64 = (target - cur[c]) * omega;
                    next[c] = cur[c] + delta;
                    let ad: f64 = delta.abs();
                    if ad > max_diff {
                        max_diff = ad;
                    }
                }
                u[idx] = next;
            }
        }
        if max_diff < f64::from(POISSON_TOLERANCE) {
            break;
        }
    }
    u
}

/// Validates multi-stroke Clone Stamp / Healing Brush polylines.
///
/// # Arguments
///
/// - `&[Vec<(f32, f32)>]` - Ordered stroke polylines.
///
/// # Returns
///
/// - `Result<(), String>` - `Ok(())` when non-empty and all vertices are finite within limits.
fn validate_stamp_strokes(strokes: &[Vec<(f32, f32)>]) -> Result<(), String> {
    if strokes.is_empty() {
        return Err(ERROR_RETOUCH_PATH.to_owned());
    }
    let mut total_pts: usize = 0;
    for stroke in strokes {
        if stroke.is_empty() {
            return Err(ERROR_RETOUCH_PATH.to_owned());
        }
        total_pts = total_pts.saturating_add(stroke.len());
        if total_pts > MAX_STROKE_POINTS {
            return Err(ERROR_RETOUCH_PATH.to_owned());
        }
        if stroke
            .iter()
            .any(|p: &(f32, f32)| !p.0.is_finite() || !p.1.is_finite())
        {
            return Err(ERROR_RETOUCH_PATH.to_owned());
        }
    }
    Ok(())
}

/// Applies multi-dab aligned or non-aligned Clone Stamp strokes onto the active layer.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `&[Vec<(f32, f32)>]` - Ordered stroke polylines.
/// - `&StampStrokeConfig` - Brush geometry, spacing, alignment, and source sampling options.
/// - `u64` - Owning document identifier for sharded cache lookups.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_clone_stamp_stroke(
    state: &mut State,
    strokes: &[Vec<(f32, f32)>],
    cfg: &StampStrokeConfig,
    doc_id: u64,
) -> Result<(), String> {
    let active: usize = state.get_active();
    if state.get_layers()[active].get_lock_pixels() {
        return Err(ERROR_PIXELS_LOCKED.to_owned());
    }
    let dims: (u32, u32) = state.dimensions();
    cfg.validate(dims)?;
    validate_stamp_strokes(strokes)?;
    let (w, h): (u32, u32) = dims;
    let w_usize: usize = w as usize;
    let sample_img: Rgba32FImage = if cfg.get_sample_all() {
        state.render_all_for_doc(doc_id)
    } else {
        state.get_layers()[active].source_image().clone()
    };
    let selection: Option<Arc<[f32]>> = state.get_selection_arc();
    let lock_alpha: bool = state.get_layers()[active].get_lock_alpha();
    let radius: f32 = cfg.get_radius();
    let hardness: f32 = cfg.get_hardness();
    let opacity: f32 = cfg.get_opacity();
    let step_px: f32 = (radius * 2.0 * cfg.get_spacing()).max(1.0);
    let src_anchor: (f32, f32) = cfg.get_source();
    let aligned: bool = cfg.get_aligned();
    let global_anchor: (f32, f32) = strokes[0][0];
    let target_img: &mut Rgba32FImage =
        Arc::make_mut(state.get_mut_layers()[active].get_mut_image());
    for stroke in strokes {
        let anchor: (f32, f32) = if aligned { global_anchor } else { stroke[0] };
        let dx_off: f32 = src_anchor.0 - anchor.0;
        let dy_off: f32 = src_anchor.1 - anchor.1;
        let dabs: Vec<(f32, f32)> = sample_spaced_dabs(stroke, step_px, dims, radius);
        let mut min_x: i32 = w as i32;
        let mut max_x: i32 = 0;
        let mut min_y: i32 = h as i32;
        let mut max_y: i32 = 0;
        let pad: i32 = radius.ceil() as i32 + 1;
        for &(cx, cy) in &dabs {
            min_x = min_x.min((cx.floor() as i32 - pad).max(0));
            max_x = max_x.max((cx.ceil() as i32 + pad + 1).min(w as i32));
            min_y = min_y.min((cy.floor() as i32 - pad).max(0));
            max_y = max_y.max((cy.ceil() as i32 + pad + 1).min(h as i32));
        }
        if min_x >= max_x || min_y >= max_y {
            continue;
        }
        let bw: usize = (max_x - min_x) as usize;
        let bh: usize = (max_y - min_y) as usize;
        let mut cov: Vec<f32> = vec![0.0; bw * bh];
        for &(cx, cy) in &dabs {
            let lx0: usize = ((cx - radius).floor() as i32 - min_x).clamp(0, bw as i32) as usize;
            let lx1: usize = ((cx + radius).ceil() as i32 + 1 - min_x).clamp(0, bw as i32) as usize;
            let ly0: usize = ((cy - radius).floor() as i32 - min_y).clamp(0, bh as i32) as usize;
            let ly1: usize = ((cy + radius).ceil() as i32 + 1 - min_y).clamp(0, bh as i32) as usize;
            for ly in ly0..ly1 {
                let py: f32 = (min_y + ly as i32) as f32;
                let dy: f32 = py - cy;
                let dy2: f32 = dy * dy;
                let row: usize = ly * bw;
                for lx in lx0..lx1 {
                    let px: f32 = (min_x + lx as i32) as f32;
                    let dx: f32 = px - cx;
                    let d: f32 = (dx * dx + dy2).sqrt();
                    let w_dab: f32 = brush_falloff(d / radius, hardness);
                    if w_dab > cov[row + lx] {
                        cov[row + lx] = w_dab;
                    }
                }
            }
        }
        for ly in 0..bh {
            let y: u32 = (min_y + ly as i32) as u32;
            let row: usize = ly * bw;
            for lx in 0..bw {
                let c_w: f32 = cov[row + lx];
                if c_w <= 0.0 {
                    continue;
                }
                let x: u32 = (min_x + lx as i32) as u32;
                let sel: f32 = selection.as_ref().map_or(1.0, |s: &Arc<[f32]>| {
                    s[y as usize * w_usize + x as usize].clamp(0.0, 1.0)
                });
                let eff: f64 = f64::from(c_w * opacity * sel);
                if eff <= 0.0 {
                    continue;
                }
                let Some(s_px) =
                    sample_retouch_bilinear_f64(&sample_img, x as f32 + dx_off, y as f32 + dy_off)
                else {
                    continue;
                };
                if s_px[3] <= 0.0 {
                    continue;
                }
                let dst: &mut [f32; 4] = &mut target_img.get_pixel_mut(x, y).0;
                blend_retouch_straight_over(
                    dst,
                    [s_px[0], s_px[1], s_px[2]],
                    s_px[3],
                    eff,
                    lock_alpha,
                );
            }
        }
    }
    Ok(())
}

/// Composites straight-alpha retouch RGB onto a destination pixel using Porter-Duff source-over.
///
/// # Arguments
///
/// - `&mut [f32; 4]` - Destination pixel modified in place.
/// - `[f64; 3]` - Source straight RGB values in `f64`.
/// - `f64` - Source pixel alpha in `0..=1`.
/// - `f64` - Effective brush coverage in `0..=1`.
/// - `bool` - Whether destination alpha is locked against modification.
fn blend_retouch_straight_over(
    dst: &mut [f32; 4],
    src_rgb: [f64; 3],
    src_alpha: f64,
    eff: f64,
    lock_alpha: bool,
) {
    let sa: f64 = (eff * src_alpha).clamp(0.0, 1.0);
    if sa <= 0.0 {
        return;
    }
    let cur: [f64; 4] = sanitize_retouch_px(*dst);
    if lock_alpha {
        if cur[3] <= 1.0e-6 {
            return;
        }
        let inv_sa: f64 = 1.0 - sa;
        for c in 0..3 {
            dst[c] = saturate_f64_to_f32(cur[c] * inv_sa + src_rgb[c] * sa);
        }
        return;
    }
    let da_inv: f64 = cur[3] * (1.0 - sa);
    let out_a: f64 = (sa + da_inv).clamp(0.0, 1.0);
    if out_a <= 1.0e-6 {
        return;
    }
    let inv_out: f64 = 1.0 / out_a;
    for c in 0..3 {
        dst[c] = saturate_f64_to_f32((src_rgb[c] * sa + cur[c] * da_inv) * inv_out);
    }
    dst[3] = out_a as f32;
}

/// Applies multi-dab aligned or non-aligned Poisson seamless Healing Brush strokes onto the active layer.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `&[Vec<(f32, f32)>]` - Ordered stroke polylines.
/// - `&StampStrokeConfig` - Brush geometry, spacing, alignment, and source sampling options.
/// - `u64` - Owning document identifier for sharded cache lookups.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_healing_brush_stroke(
    state: &mut State,
    strokes: &[Vec<(f32, f32)>],
    cfg: &StampStrokeConfig,
    doc_id: u64,
) -> Result<(), String> {
    let active: usize = state.get_active();
    if state.get_layers()[active].get_lock_pixels() {
        return Err(ERROR_PIXELS_LOCKED.to_owned());
    }
    let dims: (u32, u32) = state.dimensions();
    cfg.validate(dims)?;
    validate_stamp_strokes(strokes)?;
    let (w, h): (u32, u32) = dims;
    let w_usize: usize = w as usize;
    let sample_img: Rgba32FImage = if cfg.get_sample_all() {
        state.render_all_for_doc(doc_id)
    } else {
        state.get_layers()[active].source_image().clone()
    };
    let selection: Option<Arc<[f32]>> = state.get_selection_arc();
    let lock_alpha: bool = state.get_layers()[active].get_lock_alpha();
    let radius: f32 = cfg.get_radius();
    let hardness: f32 = cfg.get_hardness();
    let opacity: f32 = cfg.get_opacity();
    let step_px: f32 = (radius * 2.0 * cfg.get_spacing()).max(1.0);
    let src_anchor: (f32, f32) = cfg.get_source();
    let aligned: bool = cfg.get_aligned();
    let global_anchor: (f32, f32) = strokes[0][0];
    let target_img: &mut Rgba32FImage =
        Arc::make_mut(state.get_mut_layers()[active].get_mut_image());
    for stroke in strokes {
        let anchor: (f32, f32) = if aligned { global_anchor } else { stroke[0] };
        let dx_off: f32 = src_anchor.0 - anchor.0;
        let dy_off: f32 = src_anchor.1 - anchor.1;
        let dabs: Vec<(f32, f32)> = sample_spaced_dabs(stroke, step_px, dims, radius);
        let mut min_x: i32 = w as i32;
        let mut max_x: i32 = 0;
        let mut min_y: i32 = h as i32;
        let mut max_y: i32 = 0;
        let pad: i32 = radius.ceil() as i32 + 2;
        for &(cx, cy) in &dabs {
            min_x = min_x.min((cx.floor() as i32 - pad).max(0));
            max_x = max_x.max((cx.ceil() as i32 + pad + 1).min(w as i32));
            min_y = min_y.min((cy.floor() as i32 - pad).max(0));
            max_y = max_y.max((cy.ceil() as i32 + pad + 1).min(h as i32));
        }
        if min_x >= max_x || min_y >= max_y {
            continue;
        }
        let bw: usize = (max_x - min_x) as usize;
        let bh: usize = (max_y - min_y) as usize;
        let mut weight_map: Vec<f32> = vec![0.0; bw * bh];
        for &(cx, cy) in &dabs {
            let lx0: usize = ((cx - radius).floor() as i32 - min_x).clamp(0, bw as i32) as usize;
            let lx1: usize = ((cx + radius).ceil() as i32 + 1 - min_x).clamp(0, bw as i32) as usize;
            let ly0: usize = ((cy - radius).floor() as i32 - min_y).clamp(0, bh as i32) as usize;
            let ly1: usize = ((cy + radius).ceil() as i32 + 1 - min_y).clamp(0, bh as i32) as usize;
            for ly in ly0..ly1 {
                let py: f32 = (min_y + ly as i32) as f32;
                let dy: f32 = py - cy;
                let dy2: f32 = dy * dy;
                let row: usize = ly * bw;
                for lx in lx0..lx1 {
                    let px: f32 = (min_x + lx as i32) as f32;
                    let dx: f32 = px - cx;
                    let d: f32 = (dx * dx + dy2).sqrt();
                    let w_dab: f32 = brush_falloff(d / radius, hardness);
                    if w_dab > weight_map[row + lx] {
                        weight_map[row + lx] = w_dab;
                    }
                }
            }
        }
        let mut interior: Vec<bool> = vec![false; bw * bh];
        let mut boundary: Vec<[f64; 3]> = vec![[0.0; 3]; bw * bh];
        let mut sampled_src: Vec<Option<[f64; 4]>> = vec![None; bw * bh];
        for by in 0..bh {
            let y: i32 = min_y + by as i32;
            let row: usize = by * bw;
            for bx in 0..bw {
                let x: i32 = min_x + bx as i32;
                let idx: usize = row + bx;
                let sx: f32 = x as f32 + dx_off;
                let sy: f32 = y as f32 + dy_off;
                let s_opt: Option<[f64; 4]> = sample_retouch_bilinear_f64(&sample_img, sx, sy);
                sampled_src[idx] = s_opt;
                let sel: f32 = selection.as_ref().map_or(1.0, |s: &Arc<[f32]>| {
                    s[y as usize * w_usize + x as usize].clamp(0.0, 1.0)
                });
                let d_px: [f64; 4] =
                    sanitize_retouch_px(target_img.get_pixel(x as u32, y as u32).0);
                let ref_px: [f64; 4] = if d_px[3] > 0.0 {
                    d_px
                } else if cfg.get_sample_all() {
                    sanitize_retouch_px(sample_img.get_pixel(x as u32, y as u32).0)
                } else {
                    d_px
                };
                if let Some(s_px) = s_opt {
                    if weight_map[idx] > 0.0 && sel > 0.0 && s_px[3] > 0.0 {
                        interior[idx] = true;
                    } else if s_px[3] > 0.0 && ref_px[3] > 0.0 {
                        boundary[idx] = [
                            ref_px[0] - s_px[0],
                            ref_px[1] - s_px[1],
                            ref_px[2] - s_px[2],
                        ];
                    }
                } else {
                    let clamped_sx: f32 = sx.clamp(0.0, (w - 1) as f32);
                    let clamped_sy: f32 = sy.clamp(0.0, (h - 1) as f32);
                    if let Some(cs_px) =
                        sample_retouch_bilinear_f64(&sample_img, clamped_sx, clamped_sy)
                        && cs_px[3] > 0.0
                        && ref_px[3] > 0.0
                    {
                        boundary[idx] = [
                            ref_px[0] - cs_px[0],
                            ref_px[1] - cs_px[1],
                            ref_px[2] - cs_px[2],
                        ];
                    }
                }
            }
        }
        let offset_field: Vec<[f64; 3]> = solve_harmonic_poisson_f64(&interior, &boundary, bw, bh);
        for by in 0..bh {
            let y: u32 = (min_y + by as i32) as u32;
            let row: usize = by * bw;
            for bx in 0..bw {
                let idx: usize = row + bx;
                if !interior[idx] {
                    continue;
                }
                let Some(s_px) = sampled_src[idx] else {
                    continue;
                };
                if s_px[3] <= 0.0 {
                    continue;
                }
                let x: u32 = (min_x + bx as i32) as u32;
                let sel: f32 = selection.as_ref().map_or(1.0, |s: &Arc<[f32]>| {
                    s[y as usize * w_usize + x as usize].clamp(0.0, 1.0)
                });
                let eff: f64 = f64::from(weight_map[idx] * opacity * sel);
                if eff <= 0.0 {
                    continue;
                }
                let u: [f64; 3] = offset_field[idx];
                let healed: [f64; 3] = [s_px[0] + u[0], s_px[1] + u[1], s_px[2] + u[2]];
                let dst: &mut [f32; 4] = &mut target_img.get_pixel_mut(x, y).0;
                blend_retouch_straight_over(dst, healed, s_px[3], eff, lock_alpha);
            }
        }
    }
    Ok(())
}

/// Computes `(mean, std)` in perceptual OKLab `f64` over all visible pixels (`alpha > 1e-6`).
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Row-major RGBA32F pixels.
///
/// # Returns
///
/// - `Option<([f64; 3], [f64; 3])>` - OKLab `(mean, std)` or `None` when no visible pixels exist.
fn oklab_visible_stats(pixels: &[[f32; 4]]) -> Option<([f64; 3], [f64; 3])> {
    let (sum, count): ([f64; 3], u64) = pixels
        .par_chunks(4096)
        .map(|chunk: &[[f32; 4]]| {
            let mut local_sum: [f64; 3] = [0.0; 3];
            let mut local_cnt: u64 = 0;
            for &p in chunk {
                let s: [f64; 4] = sanitize_retouch_px(p);
                if s[3] <= 1.0e-6 {
                    continue;
                }
                let lab: [f64; 3] = linear_to_oklab_f64([s[0], s[1], s[2]]);
                local_sum[0] += lab[0];
                local_sum[1] += lab[1];
                local_sum[2] += lab[2];
                local_cnt += 1;
            }
            (local_sum, local_cnt)
        })
        .reduce(
            || ([0.0; 3], 0),
            |a: ([f64; 3], u64), b: ([f64; 3], u64)| {
                (
                    [a.0[0] + b.0[0], a.0[1] + b.0[1], a.0[2] + b.0[2]],
                    a.1 + b.1,
                )
            },
        );
    if count == 0 {
        return None;
    }
    let inv_n: f64 = 1.0 / count as f64;
    let mean: [f64; 3] = [sum[0] * inv_n, sum[1] * inv_n, sum[2] * inv_n];
    let var_sum: [f64; 3] = pixels
        .par_chunks(4096)
        .map(|chunk: &[[f32; 4]]| {
            let mut local_var: [f64; 3] = [0.0; 3];
            for &p in chunk {
                let s: [f64; 4] = sanitize_retouch_px(p);
                if s[3] <= 1.0e-6 {
                    continue;
                }
                let lab: [f64; 3] = linear_to_oklab_f64([s[0], s[1], s[2]]);
                let d0: f64 = lab[0] - mean[0];
                let d1: f64 = lab[1] - mean[1];
                let d2: f64 = lab[2] - mean[2];
                local_var[0] += d0 * d0;
                local_var[1] += d1 * d1;
                local_var[2] += d2 * d2;
            }
            local_var
        })
        .reduce(
            || [0.0; 3],
            |a: [f64; 3], b: [f64; 3]| [a[0] + b[0], a[1] + b[1], a[2] + b[2]],
        );
    let std: [f64; 3] = [
        (var_sum[0] * inv_n).max(0.0).sqrt(),
        (var_sum[1] * inv_n).max(0.0).sqrt(),
        (var_sum[2] * inv_n).max(0.0).sqrt(),
    ];
    Some((mean, std))
}

/// Transfers perceptual OKLab mean and standard deviation from `reference_layer` onto the active layer.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `usize` - Zero-based index of the reference layer.
/// - `f32` - Luminance multiplier in `0..=2` (`1.0` neutral).
/// - `f32` - Color intensity saturation multiplier in `0..=2` (`1.0` neutral).
/// - `f32` - Fade back toward original active layer in `0..=1` (`0.0` full effect, `1.0` identity).
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation/lock error.
pub(crate) fn apply_match_color(
    state: &mut State,
    reference_layer: usize,
    luminance: f32,
    color_intensity: f32,
    fade: f32,
) -> Result<(), String> {
    let lum_ok: bool = luminance.is_finite() && (0.0..=2.0).contains(&luminance);
    let ci_ok: bool = color_intensity.is_finite() && (0.0..=2.0).contains(&color_intensity);
    let fade_ok: bool = fade.is_finite() && (0.0..=1.0).contains(&fade);
    if !(lum_ok && ci_ok && fade_ok) {
        return Err(ERROR_MATCH_COLOR_PARAM.to_owned());
    }
    let active: usize = state.get_active();
    if state.get_layers()[active].get_lock_pixels() {
        return Err(ERROR_PIXELS_LOCKED.to_owned());
    }
    if reference_layer >= state.get_layers().len() {
        return Err(ERROR_LAYER_INDEX.to_owned());
    }
    if fade >= 1.0 {
        return Ok(());
    }
    let ref_arc: Arc<Rgba32FImage> = Arc::clone(state.get_layers()[reference_layer].get_image());
    let src_arc: Arc<Rgba32FImage> = Arc::clone(state.get_layers()[active].get_image());
    let Some((ref_mean, ref_std)) = oklab_visible_stats(ref_arc.as_raw().as_chunks::<4>().0) else {
        return Ok(());
    };
    let Some((src_mean, src_std)) = oklab_visible_stats(src_arc.as_raw().as_chunks::<4>().0) else {
        return Ok(());
    };
    let ratio: [f64; 3] = [
        if src_std[0] > 1.0e-6 {
            (ref_std[0] / src_std[0]).clamp(0.25, 4.0)
        } else {
            1.0
        },
        if src_std[1] > 1.0e-6 {
            (ref_std[1] / src_std[1]).clamp(0.25, 4.0)
        } else {
            1.0
        },
        if src_std[2] > 1.0e-6 {
            (ref_std[2] / src_std[2]).clamp(0.25, 4.0)
        } else {
            1.0
        },
    ];
    let lum_d: f64 = f64::from(luminance);
    let ci_d: f64 = f64::from(color_intensity);
    let strength: f64 = 1.0 - f64::from(fade);
    let selection: Option<Arc<[f32]>> = state.get_selection_arc();
    let sel_ref: Option<&[f32]> = selection.as_deref();
    let target_img: &mut Rgba32FImage =
        Arc::make_mut(state.get_mut_layers()[active].get_mut_image());
    target_img
        .as_mut()
        .as_chunks_mut::<4>()
        .0
        .par_iter_mut()
        .enumerate()
        .for_each(|(i, dst): (usize, &mut [f32; 4])| {
            let s: [f64; 4] = sanitize_retouch_px(*dst);
            if s[3] <= 1.0e-6 {
                return;
            }
            let sel: f64 = sel_ref.map_or(1.0, |m: &[f32]| f64::from(m[i].clamp(0.0, 1.0)));
            let eff: f64 = (strength * sel).clamp(0.0, 1.0);
            if eff <= 0.0 {
                return;
            }
            let lab: [f64; 3] = linear_to_oklab_f64([s[0], s[1], s[2]]);
            let l_out: f64 = ((ref_mean[0] + (lab[0] - src_mean[0]) * ratio[0]) * lum_d).max(0.0);
            let a_out: f64 = (ref_mean[1] + (lab[1] - src_mean[1]) * ratio[1]) * ci_d;
            let b_out: f64 = (ref_mean[2] + (lab[2] - src_mean[2]) * ratio[2]) * ci_d;
            let rgb: [f64; 3] = oklab_to_linear_f64([l_out, a_out, b_out]);
            let inv_eff: f64 = 1.0 - eff;
            dst[0] = saturate_f64_to_f32(s[0] * inv_eff + rgb[0] * eff);
            dst[1] = saturate_f64_to_f32(s[1] * inv_eff + rgb[1] * eff);
            dst[2] = saturate_f64_to_f32(s[2] * inv_eff + rgb[2] * eff);
        });
    Ok(())
}
