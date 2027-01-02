use super::*;

/// Fits a smooth 2D sky background model and removes light pollution or vignetting via DBE.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear straight-alpha input image.
/// - `&DbeOptions` - Mode, sample grid, tolerance, smoothing and optional user samples.
///
/// # Returns
///
/// - `Result<(Rgba32FImage, Rgba32FImage), String>` - `(corrected, sky_model)` pair or validation error.
pub(crate) fn extract_background_dbe(
    image: &Rgba32FImage,
    options: &DbeOptions,
) -> Result<(Rgba32FImage, Rgba32FImage), String> {
    let (width, height): (u32, u32) = image.dimensions();
    if width == 0 || height == 0 {
        return Err(String::from(DBE_EMPTY_ERROR));
    }
    let grid_cols: u32 = options.get_grid_cols();
    let grid_rows: u32 = options.get_grid_rows();
    if !(2..=32).contains(&grid_cols) || !(2..=32).contains(&grid_rows) {
        return Err(String::from(DBE_GRID_ERROR));
    }
    let sample_radius: u32 = options.get_sample_radius();
    if !(2..=64).contains(&sample_radius) {
        return Err(String::from(DBE_RADIUS_ERROR));
    }
    let tolerance: f32 = options.get_tolerance();
    if !tolerance.is_finite() || !(0.5..=10.0).contains(&tolerance) {
        return Err(String::from(DBE_TOLERANCE_ERROR));
    }
    let smoothing: f32 = options.get_smoothing();
    if !smoothing.is_finite() || !(0.0..=10.0).contains(&smoothing) {
        return Err(String::from(DBE_SMOOTHING_ERROR));
    }
    let user_samples: &[DbeSamplePoint] = options.get_samples();
    for pt in user_samples {
        let coords_ok: bool = pt.get_x().is_finite() && pt.get_y().is_finite();
        let w_ok: bool = pt.get_weight().is_finite() && (0.01..=10.0).contains(&pt.get_weight());
        if !coords_ok || !w_ok {
            return Err(String::from(DBE_SAMPLE_ERROR));
        }
    }
    let w: usize = width as usize;
    let h: usize = height as usize;
    let count: usize = w * h;
    let src_px: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..count];
    let samples: Vec<([f64; 2], [f64; 3], f64, f64)> = if user_samples.is_empty() {
        collect_auto_samples(src_px, (w, h), options)
    } else {
        collect_user_samples(src_px, (w, h), user_samples, sample_radius as usize)
    };
    if samples.is_empty() {
        return Ok(passthrough_empty_model(src_px, width, height));
    }
    let mut max_abs: f64 = 0.0;
    for &(_, rgb, _, _) in &samples {
        for &c in &rgb {
            max_abs = max_abs.max(c.abs());
        }
    }
    let scale: f64 = max_abs.max(1.0);
    let inv_scale: f64 = 1.0 / scale;
    let scaled: Vec<([f64; 2], [f64; 3], f64)> = samples
        .iter()
        .map(|&(uv, rgb, wt, _)| {
            (
                uv,
                [rgb[0] * inv_scale, rgb[1] * inv_scale, rgb[2] * inv_scale],
                wt,
            )
        })
        .collect();
    let poly: [[f64; 6]; 3] = fit_quadratic_trend(&scaled);
    let rbf_pts: Vec<([f64; 2], [f64; 3], f64)> = subsample_rbf_points(&scaled);
    let rbf: Option<TpsModel> = fit_tps_residual(&rbf_pts, &poly, f64::from(smoothing));
    let step: usize = if w.max(h) <= 64 { 1 } else { DBE_COARSE_STEP };
    let (cw, ch_grid, coarse_rbf): (usize, usize, Vec<[f64; 3]>) =
        evaluate_coarse_rbf((w, h), step, rbf.as_ref());
    let ref_bg_scaled: [f64; 3] = compute_reference_bg(&scaled);
    let ref_bg: [f64; 3] = [
        ref_bg_scaled[0] * scale,
        ref_bg_scaled[1] * scale,
        ref_bg_scaled[2] * scale,
    ];
    let mut corrected: Rgba32FImage = Rgba32FImage::new(width, height);
    let mut sky_model: Rgba32FImage = Rgba32FImage::new(width, height);
    let cor_px: &mut [[f32; 4]] = &mut corrected.as_mut().as_chunks_mut::<4>().0[..count];
    let mod_px: &mut [[f32; 4]] = &mut sky_model.as_mut().as_chunks_mut::<4>().0[..count];
    let inv_w: f64 = if w > 1 { 2.0 / (w - 1) as f64 } else { 0.0 };
    let inv_h: f64 = if h > 1 { 2.0 / (h - 1) as f64 } else { 0.0 };
    let mode: DbeMode = options.get_mode();
    let normalize: bool = options.get_normalize();
    let max_f32: f64 = f64::from(f32::MAX);
    let strip: usize = (h / 16).clamp(8, 64);
    let chunk: usize = w * strip;
    cor_px
        .par_chunks_mut(chunk)
        .zip(mod_px.par_chunks_mut(chunk))
        .enumerate()
        .for_each(|(si, (cor_blk, mod_blk)): RgbaStripPair<'_>| {
            let y_base: usize = si * strip;
            let rows_in_blk: usize = cor_blk.len() / w;
            for ry in 0..rows_in_blk {
                let y: usize = y_base + ry;
                let v: f64 = if h > 1 { y as f64 * inv_h - 1.0 } else { 0.0 };
                let gy: f64 = y as f64 / step as f64;
                let row_off: usize = y * w;
                let blk_off: usize = ry * w;
                for x in 0..w {
                    let s: [f32; 4] = sanitize_pixel(src_px[row_off + x]);
                    let u: f64 = if w > 1 { x as f64 * inv_w - 1.0 } else { 0.0 };
                    let gx: f64 = x as f64 / step as f64;
                    let rbf_res: [f64; 3] = sample_coarse_bicubic(&coarse_rbf, cw, ch_grid, gx, gy);
                    let mut bg: [f64; 3] = [0.0; 3];
                    for ch in 0..3 {
                        let p_val: f64 = eval_quadratic(&poly[ch], u, v);
                        bg[ch] = ((p_val + rbf_res[ch]) * scale).clamp(0.0, max_f32);
                    }
                    mod_blk[blk_off + x] = [bg[0] as f32, bg[1] as f32, bg[2] as f32, s[3]];
                    if s[3] <= 0.0 {
                        cor_blk[blk_off + x] = s;
                        continue;
                    }
                    let mut out_rgb: [f32; 3] = [0.0; 3];
                    for ch in 0..3 {
                        let sv: f64 = f64::from(s[ch]);
                        let val: f64 = match mode {
                            DbeMode::Subtraction => {
                                if normalize {
                                    sv - (bg[ch] - ref_bg[ch])
                                } else {
                                    sv - bg[ch]
                                }
                            }
                            DbeMode::Division => {
                                let floor: f64 = (ref_bg[ch] * 1.0e-3).max(1.0e-6);
                                let denom: f64 = bg[ch].max(floor);
                                if normalize {
                                    sv * (ref_bg[ch] / denom)
                                } else {
                                    sv / denom
                                }
                            }
                        };
                        out_rgb[ch] = val.clamp(0.0, max_f32) as f32;
                    }
                    cor_blk[blk_off + x] = [out_rgb[0], out_rgb[1], out_rgb[2], s[3]];
                }
            }
        });
    Ok((corrected, sky_model))
}

/// Returns a sanitized copy and zero sky model when no valid sky samples exist.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Source pixel slice.
/// - `u32` - Image width.
/// - `u32` - Image height.
///
/// # Returns
///
/// - `(Rgba32FImage, Rgba32FImage)` - Sanitized source and empty sky model.
fn passthrough_empty_model(
    src_px: &[[f32; 4]],
    width: u32,
    height: u32,
) -> (Rgba32FImage, Rgba32FImage) {
    let count: usize = width as usize * height as usize;
    let mut cor: Rgba32FImage = Rgba32FImage::new(width, height);
    let mut sky: Rgba32FImage = Rgba32FImage::new(width, height);
    let cor_px: &mut [[f32; 4]] = &mut cor.as_mut().as_chunks_mut::<4>().0[..count];
    let sky_px: &mut [[f32; 4]] = &mut sky.as_mut().as_chunks_mut::<4>().0[..count];
    for i in 0..count {
        let s: [f32; 4] = sanitize_pixel(src_px[i]);
        cor_px[i] = s;
        sky_px[i] = [0.0, 0.0, 0.0, s[3]];
    }
    (cor, sky)
}

/// Replaces non-finite channels with zero while preserving finite pixels bit-identically.
///
/// # Arguments
///
/// - `[f32; 4]` - Source RGBA pixel.
///
/// # Returns
///
/// - `[f32; 4]` - Sanitized finite pixel.
fn sanitize_pixel(p: [f32; 4]) -> [f32; 4] {
    let ok: bool = p[0].is_finite() && p[1].is_finite() && p[2].is_finite() && p[3].is_finite();
    if ok {
        p
    } else {
        [
            if p[0].is_finite() { p[0] } else { 0.0 },
            if p[1].is_finite() { p[1] } else { 0.0 },
            if p[2].is_finite() { p[2] } else { 0.0 },
            if p[3].is_finite() {
                p[3].clamp(0.0, 1.0)
            } else {
                0.0
            },
        ]
    }
}

/// Samples user-specified DBE coordinates with star-rejecting sigma-clipped box medians.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Source pixel slice.
/// - `(usize, usize)` - Image `(width, height)`.
/// - `&[DbeSamplePoint]` - User sample coordinates and weights.
/// - `usize` - Sampling box half-width in pixels.
///
/// # Returns
///
/// - `Vec<([f64; 2], [f64; 3], f64, f64)>` - Tuples of `(uv, rgb_median, weight, box_mad)`.
fn collect_user_samples(
    src_px: &[[f32; 4]],
    dims: (usize, usize),
    points: &[DbeSamplePoint],
    radius: usize,
) -> Vec<([f64; 2], [f64; 3], f64, f64)> {
    let (w, h): (usize, usize) = dims;
    let mut out: Vec<([f64; 2], [f64; 3], f64, f64)> = Vec::with_capacity(points.len());
    for pt in points {
        let cx: usize = (pt.get_x().round() as i64).clamp(0, w as i64 - 1) as usize;
        let cy: usize = (pt.get_y().round() as i64).clamp(0, h as i64 - 1) as usize;
        if let Some((rgb, mad)) = sample_box_robust(src_px, dims, cx, cy, radius) {
            let u: f64 = if w > 1 {
                2.0 * cx as f64 / (w - 1) as f64 - 1.0
            } else {
                0.0
            };
            let v: f64 = if h > 1 {
                2.0 * cy as f64 / (h - 1) as f64 - 1.0
            } else {
                0.0
            };
            out.push(([u, v], rgb, f64::from(pt.get_weight()), mad));
        }
    }
    out
}

/// Samples an automatic grid and rejects boxes contaminated by bright stars or nebulae.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Source pixel slice.
/// - `(usize, usize)` - Image `(width, height)`.
/// - `&DbeOptions` - Grid dimensions, sample radius and rejection tolerance.
///
/// # Returns
///
/// - `Vec<([f64; 2], [f64; 3], f64, f64)>` - Filtered sky sample tuples `(uv, rgb, weight, mad)`.
fn collect_auto_samples(
    src_px: &[[f32; 4]],
    dims: (usize, usize),
    options: &DbeOptions,
) -> Vec<([f64; 2], [f64; 3], f64, f64)> {
    let (w, h): (usize, usize) = dims;
    let cols: usize = options.get_grid_cols() as usize;
    let rows: usize = options.get_grid_rows() as usize;
    let radius: usize = options.get_sample_radius() as usize;
    let inset_x: usize = radius.min(w / 4);
    let inset_y: usize = radius.min(h / 4);
    let span_x: usize = w.saturating_sub(1 + 2 * inset_x);
    let span_y: usize = h.saturating_sub(1 + 2 * inset_y);
    let mut cands: Vec<([f64; 2], [f64; 3], f64, f64)> = Vec::with_capacity(cols * rows);
    for gy in 0..rows {
        let cy: usize = if rows > 1 {
            inset_y + gy * span_y / (rows - 1)
        } else {
            h / 2
        };
        let v: f64 = if h > 1 {
            2.0 * cy as f64 / (h - 1) as f64 - 1.0
        } else {
            0.0
        };
        for gx in 0..cols {
            let cx: usize = if cols > 1 {
                inset_x + gx * span_x / (cols - 1)
            } else {
                w / 2
            };
            let u: f64 = if w > 1 {
                2.0 * cx as f64 / (w - 1) as f64 - 1.0
            } else {
                0.0
            };
            if let Some((rgb, mad)) = sample_box_robust(src_px, dims, cx, cy, radius) {
                cands.push(([u, v], rgb, 1.0, mad));
            }
        }
    }
    if cands.len() <= 6 {
        return cands;
    }
    reject_nebula_outliers(cands, f64::from(options.get_tolerance()))
}

/// Computes an upper-sigma-clipped median RGB and luminance MAD inside one square box.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Source pixel slice.
/// - `(usize, usize)` - Image `(width, height)`.
/// - `usize` - Box center column.
/// - `usize` - Box center row.
/// - `usize` - Box half-width in pixels.
///
/// # Returns
///
/// - `Option<([f64; 3], f64)>` - Clipped sky RGB and luminance MAD, or `None` if no valid pixels.
fn sample_box_robust(
    src_px: &[[f32; 4]],
    dims: (usize, usize),
    cx: usize,
    cy: usize,
    radius: usize,
) -> Option<([f64; 3], f64)> {
    let (w, h): (usize, usize) = dims;
    let x0: usize = cx.saturating_sub(radius);
    let x1: usize = (cx + radius).min(w - 1);
    let y0: usize = cy.saturating_sub(radius);
    let y1: usize = (cy + radius).min(h - 1);
    let bw: usize = x1 - x0 + 1;
    let bh: usize = y1 - y0 + 1;
    let area: usize = bw * bh;
    let stride: usize = ((area as f64 / DBE_MAX_BOX_SAMPLES as f64).sqrt().ceil() as usize).max(1);
    let cap: usize = (bw / stride + 1) * (bh / stride + 1);
    let mut chans: [Vec<f64>; 3] = [
        Vec::with_capacity(cap),
        Vec::with_capacity(cap),
        Vec::with_capacity(cap),
    ];
    let mut lumas: Vec<f64> = Vec::with_capacity(cap);
    let mut y: usize = y0;
    while y <= y1 {
        let row: usize = y * w;
        let mut x: usize = x0;
        while x <= x1 {
            let p: [f32; 4] = src_px[row + x];
            let finite_rgb: bool = p[0].is_finite() && p[1].is_finite() && p[2].is_finite();
            if p[3].is_finite() && p[3] > 0.0 && finite_rgb {
                let r: f64 = f64::from(p[0]).max(0.0);
                let g: f64 = f64::from(p[1]).max(0.0);
                let b: f64 = f64::from(p[2]).max(0.0);
                chans[0].push(r);
                chans[1].push(g);
                chans[2].push(b);
                lumas.push(0.2126 * r + 0.7152 * g + 0.0722 * b);
            }
            x += stride;
        }
        y += stride;
    }
    if lumas.is_empty() {
        return None;
    }
    let mut l_work: Vec<f64> = lumas.clone();
    let l_med: f64 = combine::median(&mut l_work);
    for v in &mut l_work {
        *v = (*v - l_med).abs();
    }
    let l_mad: f64 = combine::median(&mut l_work) * DBE_MAD_TO_SIGMA;
    let upper: f64 = l_med + 2.0 * l_mad;
    let mut rgb_out: [f64; 3] = [0.0; 3];
    let mut keep_buf: Vec<f64> = Vec::with_capacity(lumas.len());
    for ch in 0..3 {
        keep_buf.clear();
        for i in 0..lumas.len() {
            if lumas[i] <= upper {
                keep_buf.push(chans[ch][i]);
            }
        }
        if keep_buf.is_empty() {
            keep_buf.extend_from_slice(&chans[ch]);
        }
        rgb_out[ch] = combine::median(&mut keep_buf);
    }
    Some((rgb_out, l_mad))
}

/// Rejects automatic sample boxes elevated above a robust quadratic sky luminance trend.
///
/// # Arguments
///
/// - `Vec<([f64; 2], [f64; 3], f64, f64)>` - Candidate grid samples.
/// - `f64` - Positive residual sigma tolerance.
///
/// # Returns
///
/// - `Vec<([f64; 2], [f64; 3], f64, f64)>` - Retained clean sky samples.
fn reject_nebula_outliers(
    cands: Vec<([f64; 2], [f64; 3], f64, f64)>,
    tolerance: f64,
) -> Vec<([f64; 2], [f64; 3], f64, f64)> {
    let n: usize = cands.len();
    let mut max_l: f64 = 0.0;
    let lumas: Vec<f64> = cands
        .iter()
        .map(|&(_, rgb, _, _)| {
            let l: f64 = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
            max_l = max_l.max(l.abs());
            l
        })
        .collect();
    let inv_s: f64 = 1.0 / max_l.max(1.0);
    let mut weights: Vec<f64> = vec![1.0; n];
    let mut residuals: Vec<f64> = vec![0.0; n];
    for _ in 0..3 {
        let pts: Vec<([f64; 2], [f64; 3], f64)> = cands
            .iter()
            .enumerate()
            .map(|(i, &(uv, _, _, _))| {
                let lv: f64 = lumas[i] * inv_s;
                (uv, [lv, lv, lv], weights[i])
            })
            .collect();
        let poly: [[f64; 6]; 3] = fit_quadratic_trend(&pts);
        for i in 0..n {
            let pred: f64 = eval_quadratic(&poly[0], cands[i].0[0], cands[i].0[1]);
            residuals[i] = lumas[i] * inv_s - pred;
        }
        let mut sorted_res: Vec<f64> = residuals.clone();
        let med_res: f64 = combine::median(&mut sorted_res);
        for v in &mut sorted_res {
            *v = (*v - med_res).abs();
        }
        let sigma_res: f64 = (combine::median(&mut sorted_res) * DBE_MAD_TO_SIGMA).max(1.0e-5);
        for i in 0..n {
            let diff: f64 = residuals[i] - med_res;
            if diff > tolerance * sigma_res {
                weights[i] = 0.01;
            } else if diff > 0.5 * tolerance * sigma_res {
                weights[i] = 0.25;
            } else {
                weights[i] = 1.0;
            }
        }
    }
    let mut sorted_res: Vec<f64> = residuals.clone();
    let med_res: f64 = combine::median(&mut sorted_res);
    for v in &mut sorted_res {
        *v = (*v - med_res).abs();
    }
    let sigma_res: f64 = (combine::median(&mut sorted_res) * DBE_MAD_TO_SIGMA).max(1.0e-5);
    let cutoff: f64 = med_res + tolerance * sigma_res;
    let mut kept: Vec<([f64; 2], [f64; 3], f64, f64)> = Vec::with_capacity(n);
    for (i, item) in cands.iter().copied().enumerate() {
        if residuals[i] <= cutoff {
            kept.push(item);
        }
    }
    let min_keep: usize = (n / 4).max(6).min(n);
    if kept.len() >= min_keep {
        return kept;
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a: &usize, &b: &usize| residuals[a].total_cmp(&residuals[b]));
    order.truncate(min_keep);
    order.into_iter().map(|i: usize| cands[i]).collect()
}

/// Evaluates a 2D degree-2 polynomial `c0 + c1*u + c2*v + c3*u^2 + c4*u*v + c5*v^2`.
///
/// # Arguments
///
/// - `&[f64; 6]` - Polynomial coefficients.
/// - `f64` - Normalized horizontal coordinate `u`.
/// - `f64` - Normalized vertical coordinate `v`.
///
/// # Returns
///
/// - `f64` - Evaluated polynomial value.
fn eval_quadratic(c: &[f64; 6], u: f64, v: f64) -> f64 {
    c[0] + c[1] * u + c[2] * v + c[3] * u * u + c[4] * u * v + c[5] * v * v
}

/// Fits a weighted 2D degree-2 polynomial trend across all three RGB channels simultaneously.
///
/// # Arguments
///
/// - `&[([f64; 2], [f64; 3], f64)]` - Scaled samples `(uv, rgb, weight)`.
///
/// # Returns
///
/// - `[[f64; 6]; 3]` - Fitted degree-2 polynomial coefficients per RGB channel.
fn fit_quadratic_trend(samples: &[([f64; 2], [f64; 3], f64)]) -> [[f64; 6]; 3] {
    let n: usize = samples.len();
    let deg_terms: usize = if n >= 6 {
        6
    } else if n >= 3 {
        3
    } else {
        1
    };
    let mut ata: Vec<f64> = vec![0.0; deg_terms * deg_terms];
    let mut atb: Vec<[f64; 3]> = vec![[0.0; 3]; deg_terms];
    for &(uv, rgb, w_val) in samples {
        let u: f64 = uv[0];
        let v: f64 = uv[1];
        let basis: [f64; 6] = [1.0, u, v, u * u, u * v, v * v];
        for r in 0..deg_terms {
            let wb: f64 = w_val * basis[r];
            for c in 0..deg_terms {
                ata[r * deg_terms + c] += wb * basis[c];
            }
            for ch in 0..3 {
                atb[r][ch] += wb * rgb[ch];
            }
        }
    }
    for i in 0..deg_terms {
        ata[i * deg_terms + i] += 1.0e-10;
    }
    let mut out: [[f64; 6]; 3] = [[0.0; 6]; 3];
    if let Some(sol) = solve_linear_3rhs(&mut ata, &mut atb, deg_terms) {
        for r in 0..deg_terms {
            for ch in 0..3 {
                out[ch][r] = sol[r][ch];
            }
        }
    } else {
        let mean_bg: [f64; 3] = compute_reference_bg(samples);
        for ch in 0..3 {
            out[ch][0] = mean_bg[ch];
        }
    }
    out
}

/// Bounds RBF center count to `DBE_MAX_RBF_CENTERS` via uniform striding.
///
/// # Arguments
///
/// - `&[([f64; 2], [f64; 3], f64)]` - Scaled sky samples.
///
/// # Returns
///
/// - `Vec<([f64; 2], [f64; 3], f64)>` - Bounded center sample list.
fn subsample_rbf_points(samples: &[([f64; 2], [f64; 3], f64)]) -> Vec<([f64; 2], [f64; 3], f64)> {
    if samples.len() <= DBE_MAX_RBF_CENTERS {
        return samples.to_vec();
    }
    let mut out: Vec<([f64; 2], [f64; 3], f64)> = Vec::with_capacity(DBE_MAX_RBF_CENTERS);
    for i in 0..DBE_MAX_RBF_CENTERS {
        let idx: usize = i * samples.len() / DBE_MAX_RBF_CENTERS;
        out.push(samples[idx]);
    }
    out
}

/// Evaluates the 2D Thin-Plate Spline radial basis kernel `r^2 * ln(r)`.
///
/// # Arguments
///
/// - `f64` - Euclidean distance `r >= 0`.
///
/// # Returns
///
/// - `f64` - TPS basis value.
fn tps_kernel(r: f64) -> f64 {
    if r <= 1.0e-12 { 0.0 } else { r * r * r.ln() }
}

/// Fits a regularized Thin-Plate Spline RBF to quadratic-trend residuals across RGB.
///
/// # Arguments
///
/// - `&[([f64; 2], [f64; 3], f64)]` - Bounded scaled sky samples.
/// - `&[[f64; 6]; 3]` - Fitted quadratic polynomial trend per channel.
/// - `f64` - Regularization smoothing parameter.
///
/// # Returns
///
/// - `Option<TpsModel>` - RBF center positions and augmented weights.
fn fit_tps_residual(
    samples: &[([f64; 2], [f64; 3], f64)],
    poly: &[[f64; 6]; 3],
    smoothing: f64,
) -> Option<TpsModel> {
    let m: usize = samples.len();
    if m < 4 {
        return None;
    }
    let dim: usize = m + 3;
    let mut mat: Vec<f64> = vec![0.0; dim * dim];
    let mut rhs: Vec<[f64; 3]> = vec![[0.0; 3]; dim];
    let reg_base: f64 = 0.05 * smoothing + 1.0e-5;
    for i in 0..m {
        let (ui, vi): (f64, f64) = (samples[i].0[0], samples[i].0[1]);
        let wt: f64 = samples[i].2.max(0.01);
        for j in 0..m {
            mat[i * dim + j] = if i == j {
                reg_base / wt
            } else {
                let d: f64 = (ui - samples[j].0[0]).hypot(vi - samples[j].0[1]);
                tps_kernel(d)
            };
        }
        mat[i * dim + m] = 1.0;
        mat[i * dim + m + 1] = ui;
        mat[i * dim + m + 2] = vi;
        mat[m * dim + i] = 1.0;
        mat[(m + 1) * dim + i] = ui;
        mat[(m + 2) * dim + i] = vi;
        for ch in 0..3 {
            rhs[i][ch] = samples[i].1[ch] - eval_quadratic(&poly[ch], ui, vi);
        }
    }
    for k in m..dim {
        mat[k * dim + k] = 1.0e-10;
    }
    let weights: Vec<[f64; 3]> = solve_linear_3rhs(&mut mat, &mut rhs, dim)?;
    let centers: Vec<[f64; 2]> = samples.iter().map(|&(uv, _, _)| uv).collect();
    Some((centers, weights))
}

/// Evaluates the fitted TPS residual on a coarse image grid for fast bicubic upsampling.
///
/// # Arguments
///
/// - `(usize, usize)` - Full image `(width, height)`.
/// - `usize` - Coarse grid stride in pixels.
/// - `Option<&TpsModel>` - Fitted TPS centers and weights.
///
/// # Returns
///
/// - `(usize, usize, Vec<[f64; 3]>)` - Coarse grid `(cw, ch, values)`.
fn evaluate_coarse_rbf(
    dims: (usize, usize),
    step: usize,
    rbf: Option<&TpsModel>,
) -> (usize, usize, Vec<[f64; 3]>) {
    let (w, h): (usize, usize) = dims;
    let cw: usize = (w - 1) / step + 2;
    let ch: usize = (h - 1) / step + 2;
    let mut grid: Vec<[f64; 3]> = vec![[0.0; 3]; cw * ch];
    let Some((centers, weights)) = rbf else {
        return (cw, ch, grid);
    };
    let m: usize = centers.len();
    let inv_w: f64 = if w > 1 { 2.0 / (w - 1) as f64 } else { 0.0 };
    let inv_h: f64 = if h > 1 { 2.0 / (h - 1) as f64 } else { 0.0 };
    grid.par_chunks_mut(cw)
        .enumerate()
        .for_each(|(gy, row): (usize, &mut [[f64; 3]])| {
            let py: f64 = (gy * step).min(h - 1) as f64;
            let v: f64 = if h > 1 { py * inv_h - 1.0 } else { 0.0 };
            for (gx, slot) in row.iter_mut().enumerate() {
                let px: f64 = (gx * step).min(w - 1) as f64;
                let u: f64 = if w > 1 { px * inv_w - 1.0 } else { 0.0 };
                let mut acc: [f64; 3] = [
                    weights[m][0] + weights[m + 1][0] * u + weights[m + 2][0] * v,
                    weights[m][1] + weights[m + 1][1] * u + weights[m + 2][1] * v,
                    weights[m][2] + weights[m + 1][2] * u + weights[m + 2][2] * v,
                ];
                for i in 0..m {
                    let phi: f64 = tps_kernel((u - centers[i][0]).hypot(v - centers[i][1]));
                    acc[0] += weights[i][0] * phi;
                    acc[1] += weights[i][1] * phi;
                    acc[2] += weights[i][2] * phi;
                }
                *slot = acc;
            }
        });
    (cw, ch, grid)
}

/// Evaluates Catmull-Rom cubic interpolation weights for fractional coordinate `t`.
///
/// # Arguments
///
/// - `f64` - Fractional offset in `[0, 1]`.
///
/// # Returns
///
/// - `[f64; 4]` - Four cubic basis weights for offsets `-1, 0, +1, +2`.
fn catmull_rom_weights(t: f64) -> [f64; 4] {
    let t2: f64 = t * t;
    let t3: f64 = t2 * t;
    [
        -0.5 * t + t2 - 0.5 * t3,
        1.0 - 2.5 * t2 + 1.5 * t3,
        0.5 * t + 2.0 * t2 - 1.5 * t3,
        -0.5 * t2 + 0.5 * t3,
    ]
}

/// Samples a coarse 3-channel grid via clamped Catmull-Rom bicubic interpolation.
///
/// # Arguments
///
/// - `&[[f64; 3]]` - Coarse grid values.
/// - `usize` - Coarse grid width.
/// - `usize` - Coarse grid height.
/// - `f64` - Fractional grid column.
/// - `f64` - Fractional grid row.
///
/// # Returns
///
/// - `[f64; 3]` - Interpolated 3-channel residual.
fn sample_coarse_bicubic(grid: &[[f64; 3]], cw: usize, ch: usize, gx: f64, gy: f64) -> [f64; 3] {
    let ix: i32 = gx.floor() as i32;
    let iy: i32 = gy.floor() as i32;
    let tx: f64 = gx - f64::from(ix);
    let ty: f64 = gy - f64::from(iy);
    let wx: [f64; 4] = catmull_rom_weights(tx);
    let wy: [f64; 4] = catmull_rom_weights(ty);
    let max_x: i32 = cw as i32 - 1;
    let max_y: i32 = ch as i32 - 1;
    let mut out: [f64; 3] = [0.0; 3];
    for (ky, &w_y) in wy.iter().enumerate() {
        let sy: usize = (iy + ky as i32 - 1).clamp(0, max_y) as usize;
        let row: usize = sy * cw;
        let mut r_acc: [f64; 3] = [0.0; 3];
        for (kx, &w_x) in wx.iter().enumerate() {
            let sx: usize = (ix + kx as i32 - 1).clamp(0, max_x) as usize;
            let p: [f64; 3] = grid[row + sx];
            r_acc[0] += p[0] * w_x;
            r_acc[1] += p[1] * w_x;
            r_acc[2] += p[2] * w_x;
        }
        out[0] += r_acc[0] * w_y;
        out[1] += r_acc[1] * w_y;
        out[2] += r_acc[2] * w_y;
    }
    out
}

/// Computes per-channel median background across retained sky samples.
///
/// # Arguments
///
/// - `&[([f64; 2], [f64; 3], f64)]` - Scaled sky samples.
///
/// # Returns
///
/// - `[f64; 3]` - Per-channel median sky intensity.
fn compute_reference_bg(samples: &[([f64; 2], [f64; 3], f64)]) -> [f64; 3] {
    let mut out: [f64; 3] = [0.0; 3];
    let mut buf: Vec<f64> = Vec::with_capacity(samples.len());
    for (ch, slot) in out.iter_mut().enumerate() {
        buf.clear();
        for &(_, rgb, _) in samples {
            buf.push(rgb[ch]);
        }
        if !buf.is_empty() {
            *slot = combine::median(&mut buf);
        }
    }
    out
}

/// Solves `A * X = B` for three RGB right-hand-side columns via partial-pivoting Gaussian elimination.
///
/// # Arguments
///
/// - `&mut [f64]` - Square row-major matrix of size `n * n`, overwritten in place.
/// - `&mut [[f64; 3]]` - Three right-hand-side columns of length `n`, overwritten in place.
/// - `usize` - System dimension `n`.
///
/// # Returns
///
/// - `Option<Vec<[f64; 3]>>` - Solution vectors or `None` if singular or non-finite.
fn solve_linear_3rhs(a: &mut [f64], b: &mut [[f64; 3]], n: usize) -> Option<Vec<[f64; 3]>> {
    for col in 0..n {
        let mut pivot_row: usize = col;
        let mut pivot_abs: f64 = a[col * n + col].abs();
        for row in (col + 1)..n {
            let v: f64 = a[row * n + col].abs();
            if v > pivot_abs {
                pivot_abs = v;
                pivot_row = row;
            }
        }
        if !pivot_abs.is_finite() || pivot_abs <= 1.0e-15 {
            return None;
        }
        if pivot_row != col {
            for k in col..n {
                a.swap(col * n + k, pivot_row * n + k);
            }
            b.swap(col, pivot_row);
        }
        let inv_piv: f64 = 1.0 / a[col * n + col];
        for row in (col + 1)..n {
            let factor: f64 = a[row * n + col] * inv_piv;
            if factor == 0.0 {
                continue;
            }
            for k in (col + 1)..n {
                a[row * n + k] -= factor * a[col * n + k];
            }
            b[row][0] -= factor * b[col][0];
            b[row][1] -= factor * b[col][1];
            b[row][2] -= factor * b[col][2];
        }
    }
    let mut x: Vec<[f64; 3]> = vec![[0.0; 3]; n];
    for row in (0..n).rev() {
        let mut acc: [f64; 3] = b[row];
        for k in (row + 1)..n {
            let av: f64 = a[row * n + k];
            acc[0] -= av * x[k][0];
            acc[1] -= av * x[k][1];
            acc[2] -= av * x[k][2];
        }
        let diag: f64 = a[row * n + row];
        for ch in 0..3 {
            let val: f64 = acc[ch] / diag;
            if !val.is_finite() {
                return None;
            }
            x[row][ch] = val;
        }
    }
    Some(x)
}
