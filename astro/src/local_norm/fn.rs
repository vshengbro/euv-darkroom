use super::*;

/// Normalizes a target frame's 2D local scale and sky gradient to match a reference frame.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Reference linear frame defining target sky and scale.
/// - `&Rgba32FImage` - Target linear frame of identical dimensions.
/// - `&LocalNormOptions` - Tile scale, rejection threshold and multiplicative clamp settings.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Locally normalized target frame or validation error.
pub(crate) fn local_normalize(
    reference: &Rgba32FImage,
    target: &Rgba32FImage,
    options: &LocalNormOptions,
) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = reference.dimensions();
    if width == 0 || height == 0 {
        return Err(String::from(EMPTY_IMAGE_ERROR));
    }
    if target.dimensions() != (width, height) {
        return Err(String::from(DIM_MISMATCH_ERROR));
    }
    let scale_px: u32 = options.get_scale_px();
    if !(16..=512).contains(&scale_px) {
        return Err(String::from(SCALE_PX_ERROR));
    }
    let reject_sigma: f32 = options.get_reject_sigma();
    if !reject_sigma.is_finite() || !(1.5..=6.0).contains(&reject_sigma) {
        return Err(String::from(REJECT_SIGMA_ERROR));
    }
    let min_scale: f32 = options.get_min_scale();
    let max_scale: f32 = options.get_max_scale();
    if !min_scale.is_finite()
        || !max_scale.is_finite()
        || !(0.1..=1.0).contains(&min_scale)
        || !(1.0..=10.0).contains(&max_scale)
    {
        return Err(String::from(SCALE_BOUNDS_ERROR));
    }
    let w: usize = width as usize;
    let h: usize = height as usize;
    let count: usize = w * h;
    let ref_px: &[[f32; 4]] = &reference.as_raw().as_chunks::<4>().0[..count];
    let tgt_px: &[[f32; 4]] = &target.as_raw().as_chunks::<4>().0[..count];
    let tile_step: usize = scale_px as usize;
    let gx_count: usize = (w.div_ceil(tile_step) + 1).max(2);
    let gy_count: usize = (h.div_ceil(tile_step) + 1).max(2);
    let half_w: usize = ((tile_step * 3) / 4).max(12);
    let node_count: usize = gx_count * gy_count;
    let grid: Vec<([f32; 3], [f32; 3])> = (0..node_count)
        .into_par_iter()
        .map(|node_idx: usize| {
            let gy: usize = node_idx / gx_count;
            let gx: usize = node_idx % gx_count;
            let cx: usize = if gx_count > 1 {
                gx * (w - 1) / (gx_count - 1)
            } else {
                0
            };
            let cy: usize = if gy_count > 1 {
                gy * (h - 1) / (gy_count - 1)
            } else {
                0
            };
            fit_tile_node(ref_px, tgt_px, (w, h), (cx, cy), half_w, options)
        })
        .collect();
    let mut output: Rgba32FImage = target.clone();
    let dst_px: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count];
    let x_scale: f32 = if w > 1 {
        (gx_count - 1) as f32 / (w - 1) as f32
    } else {
        0.0
    };
    let y_scale: f32 = if h > 1 {
        (gy_count - 1) as f32 / (h - 1) as f32
    } else {
        0.0
    };
    dst_px
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [[f32; 4]])| {
            let fy: f32 = (y as f32 * y_scale).clamp(0.0, (gy_count - 1) as f32);
            let y0: usize = (fy.floor() as usize).min(gy_count - 1);
            let y1: usize = (y0 + 1).min(gy_count - 1);
            let ty: f32 = fy - y0 as f32;
            let inv_ty: f32 = 1.0 - ty;
            let row0: usize = y0 * gx_count;
            let row1: usize = y1 * gx_count;
            let src_base: usize = y * w;
            for (x, slot) in out_row.iter_mut().enumerate() {
                let p: [f32; 4] = tgt_px[src_base + x];
                let p_fin: bool =
                    p[0].is_finite() && p[1].is_finite() && p[2].is_finite() && p[3].is_finite();
                if !p_fin {
                    *slot = [0.0; 4];
                    continue;
                }
                if p[3] <= 0.0 {
                    continue;
                }
                let fx: f32 = (x as f32 * x_scale).clamp(0.0, (gx_count - 1) as f32);
                let x0: usize = (fx.floor() as usize).min(gx_count - 1);
                let x1: usize = (x0 + 1).min(gx_count - 1);
                let tx: f32 = fx - x0 as f32;
                let inv_tx: f32 = 1.0 - tx;
                let w00: f32 = inv_tx * inv_ty;
                let w10: f32 = tx * inv_ty;
                let w01: f32 = inv_tx * ty;
                let w11: f32 = tx * ty;
                let g00: ([f32; 3], [f32; 3]) = grid[row0 + x0];
                let g10: ([f32; 3], [f32; 3]) = grid[row0 + x1];
                let g01: ([f32; 3], [f32; 3]) = grid[row1 + x0];
                let g11: ([f32; 3], [f32; 3]) = grid[row1 + x1];
                for ch in 0..3 {
                    let a: f32 =
                        g00.0[ch] * w00 + g10.0[ch] * w10 + g01.0[ch] * w01 + g11.0[ch] * w11;
                    let b: f32 =
                        g00.1[ch] * w00 + g10.1[ch] * w10 + g01.1[ch] * w01 + g11.1[ch] * w11;
                    slot[ch] = (p[ch] * a + b).max(0.0);
                }
            }
        });
    Ok(output)
}

/// Estimates unbiased per-channel `(scale, offset)` parameters centered at `(cx, cy)`.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Reference RGBA pixels.
/// - `&[[f32; 4]]` - Target RGBA pixels.
/// - `(usize, usize)` - Image `(width, height)`.
/// - `(usize, usize)` - Tile anchor `(cx, cy)`.
/// - `usize` - Tile half-width in pixels.
/// - `&LocalNormOptions` - Rejection and scale-bound settings.
///
/// # Returns
///
/// - `([f32; 3], [f32; 3])` - Fitted per-channel `(scale, offset)` at `(cx, cy)`.
fn fit_tile_node(
    ref_px: &[[f32; 4]],
    tgt_px: &[[f32; 4]],
    dims: (usize, usize),
    center: (usize, usize),
    half: usize,
    options: &LocalNormOptions,
) -> ([f32; 3], [f32; 3]) {
    let (width, height): (usize, usize) = dims;
    let (cx, cy): (usize, usize) = center;
    let match_scale: bool = options.get_match_scale();
    let reject_sigma: f64 = f64::from(options.get_reject_sigma());
    let min_scale: f64 = f64::from(options.get_min_scale());
    let max_scale: f64 = f64::from(options.get_max_scale());
    let x0: usize = cx.saturating_sub(half);
    let x1: usize = (cx + half).min(width - 1);
    let y0: usize = cy.saturating_sub(half);
    let y1: usize = (cy + half).min(height - 1);
    let tw: usize = x1 - x0 + 1;
    let th: usize = y1 - y0 + 1;
    let area: usize = tw * th;
    let step: usize = (area / TILE_SAMPLE_CAP).max(1);
    let inv_h: f64 = 1.0 / (half as f64).max(1.0);
    let mut pairs: [Vec<(f64, f64, f64, f64)>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut ord: usize = 0;
    while ord < area {
        let ly: usize = y0 + ord / tw;
        let lx: usize = x0 + ord % tw;
        let idx: usize = ly * width + lx;
        let r: [f32; 4] = ref_px[idx];
        let t: [f32; 4] = tgt_px[idx];
        if r[3] > 0.5
            && t[3] > 0.5
            && r[0].is_finite()
            && r[1].is_finite()
            && r[2].is_finite()
            && t[0].is_finite()
            && t[1].is_finite()
            && t[2].is_finite()
        {
            let dx: f64 = (lx as f64 - cx as f64) * inv_h;
            let dy: f64 = (ly as f64 - cy as f64) * inv_h;
            pairs[0].push((dx, dy, f64::from(t[0]), f64::from(r[0])));
            pairs[1].push((dx, dy, f64::from(t[1]), f64::from(r[1])));
            pairs[2].push((dx, dy, f64::from(t[2]), f64::from(r[2])));
        }
        ord += step;
    }
    let mut scale_out: [f32; 3] = [1.0; 3];
    let mut offset_out: [f32; 3] = [0.0; 3];
    for ch in 0..3 {
        let (a, b): (f64, f64) =
            fit_channel_node(&pairs[ch], match_scale, reject_sigma, min_scale, max_scale);
        scale_out[ch] = a as f32;
        offset_out[ch] = b as f32;
    }
    (scale_out, offset_out)
}

/// Fits a robust scale and unbiased anchor-centered offset `ref ≈ a * tgt + b` at `(dx=0, dy=0)`.
///
/// # Arguments
///
/// - `&[(f64, f64, f64, f64)]` - Samples `(dx, dy, target, reference)` relative to the node anchor.
/// - `bool` - Estimate multiplicative scale `a` when true, or lock `a = 1.0`.
/// - `f64` - Sigma outlier rejection threshold.
/// - `f64` - Lower scale clamp.
/// - `f64` - Upper scale clamp.
///
/// # Returns
///
/// - `(f64, f64)` - Fitted `(scale, offset)` evaluated at `(dx = 0, dy = 0)`.
fn fit_channel_node(
    raw: &[(f64, f64, f64, f64)],
    match_scale: bool,
    reject_sigma: f64,
    min_scale: f64,
    max_scale: f64,
) -> (f64, f64) {
    if raw.len() < 6 {
        return (1.0, 0.0);
    }
    let mut ts: Vec<f64> = raw.iter().map(|p: &(f64, f64, f64, f64)| p.2).collect();
    let mut rs: Vec<f64> = raw.iter().map(|p: &(f64, f64, f64, f64)| p.3).collect();
    let med_t: f64 = combine::median(&mut ts);
    let med_r: f64 = combine::median(&mut rs);
    for v in &mut ts {
        *v = (*v - med_t).abs();
    }
    for v in &mut rs {
        *v = (*v - med_r).abs();
    }
    let sig_t: f64 = (combine::median(&mut ts) * MAD_TO_SIGMA).max(1.0e-5);
    let sig_r: f64 = (combine::median(&mut rs) * MAD_TO_SIGMA).max(1.0e-5);
    let mut active: Vec<(f64, f64, f64, f64)> = raw
        .iter()
        .copied()
        .filter(|&(_, _, t, r): &(f64, f64, f64, f64)| {
            (t - med_t).abs() <= reject_sigma * sig_t * 2.0
                && (r - med_r).abs() <= reject_sigma * sig_r * 2.0
        })
        .collect();
    if active.len() < 6 {
        return (1.0, med_r - med_t);
    }
    let mut a: f64 = 1.0;
    if match_scale {
        for _ in 0..3 {
            let n: f64 = active.len() as f64;
            let mut sum_t: f64 = 0.0;
            let mut sum_r: f64 = 0.0;
            for &(_, _, t, r) in &active {
                sum_t += t;
                sum_r += r;
            }
            let mean_t: f64 = sum_t / n;
            let mean_r: f64 = sum_r / n;
            let mut var_t: f64 = 0.0;
            let mut var_r: f64 = 0.0;
            let mut cov: f64 = 0.0;
            for &(_, _, t, r) in &active {
                let dt: f64 = t - mean_t;
                let dr: f64 = r - mean_r;
                var_t += dt * dt;
                var_r += dr * dr;
                cov += dt * dr;
            }
            let b_cur: f64 = if var_t > EPSILON && var_r > EPSILON && cov > 0.0 {
                let r2: f64 = (cov * cov) / (var_t * var_r);
                if r2 >= MIN_CORR_R2 {
                    a = (cov / var_t).clamp(min_scale, max_scale);
                    mean_r - a * mean_t
                } else {
                    a = 1.0;
                    mean_r - mean_t
                }
            } else {
                a = 1.0;
                break;
            };
            let mut res: Vec<f64> = active
                .iter()
                .map(|&(_, _, t, r): &(f64, f64, f64, f64)| (r - (a * t + b_cur)).abs())
                .collect();
            let res_sig: f64 = (combine::median(&mut res) * MAD_TO_SIGMA).max(1.0e-6);
            let limit: f64 = reject_sigma * res_sig;
            let next: Vec<(f64, f64, f64, f64)> = active
                .iter()
                .copied()
                .filter(|&(_, _, t, r): &(f64, f64, f64, f64)| (r - (a * t + b_cur)).abs() <= limit)
                .collect();
            if next.len() < 6 || next.len() == active.len() {
                break;
            }
            active = next;
        }
    }
    let b: f64 = fit_anchor_plane_intercept(&active, a);
    (a, b)
}

/// Fits `r - a * t ≈ b0 + gx * dx + gy * dy` and returns the unbiased intercept `b0` at `(0, 0)`.
///
/// # Arguments
///
/// - `&[(f64, f64, f64, f64)]` - Filtered `(dx, dy, target, reference)` samples.
/// - `f64` - Fixed multiplicative scale factor `a`.
///
/// # Returns
///
/// - `f64` - Unbiased additive offset evaluated at the node anchor `(dx = 0, dy = 0)`.
fn fit_anchor_plane_intercept(samples: &[(f64, f64, f64, f64)], scale: f64) -> f64 {
    let mut diffs: Vec<f64> = samples
        .iter()
        .map(|&(_, _, t, r): &(f64, f64, f64, f64)| r - scale * t)
        .collect();
    let fallback: f64 = combine::median(&mut diffs);
    let mut m: [[f64; 3]; 3] = [[0.0; 3]; 3];
    let mut rhs: [f64; 3] = [0.0; 3];
    for &(dx, dy, t, r) in samples {
        let d: f64 = r - scale * t;
        let row: [f64; 3] = [1.0, dx, dy];
        for row_i in 0..3 {
            rhs[row_i] += row[row_i] * d;
            for col_i in 0..3 {
                m[row_i][col_i] += row[row_i] * row[col_i];
            }
        }
    }
    m[1][1] += 1.0e-6;
    m[2][2] += 1.0e-6;
    solve_3x3_first(m, rhs).unwrap_or(fallback)
}

/// Solves a 3x3 linear system and returns the first component `x[0]`.
///
/// # Arguments
///
/// - `[[f64; 3]; 3]` - Coefficient matrix.
/// - `[f64; 3]` - Right-hand side vector.
///
/// # Returns
///
/// - `Option<f64>` - Intercept solution `x[0]` or `None` if singular.
fn solve_3x3_first(mut a: [[f64; 3]; 3], mut b: [f64; 3]) -> Option<f64> {
    for col in 0..3 {
        let mut pivot: usize = col;
        let mut max_val: f64 = a[col][col].abs();
        for (row, vals) in a.iter().enumerate().skip(col + 1) {
            let v: f64 = vals[col].abs();
            if v > max_val {
                max_val = v;
                pivot = row;
            }
        }
        if max_val < 1.0e-12 {
            return None;
        }
        if pivot != col {
            a.swap(col, pivot);
            b.swap(col, pivot);
        }
        let diag: f64 = a[col][col];
        for row in (col + 1)..3 {
            let factor: f64 = a[row][col] / diag;
            for k in col..3 {
                a[row][k] -= factor * a[col][k];
            }
            b[row] -= factor * b[col];
        }
    }
    let mut x: [f64; 3] = [0.0; 3];
    for i in (0..3).rev() {
        let mut sum: f64 = b[i];
        for j in (i + 1)..3 {
            sum -= a[i][j] * x[j];
        }
        x[i] = sum / a[i][i];
    }
    if x[0].is_finite() { Some(x[0]) } else { None }
}
