use super::*;

/// Repairs hot/cold pixels, master defect maps, and defective sensor columns or rows.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear straight-alpha input image.
/// - `&CosmeticOptions` - Sigma auto-detection, defect map and bad-line coordinates.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Cosmetically repaired image or validation error.
pub(crate) fn cosmetic_correct(
    image: &Rgba32FImage,
    options: &CosmeticOptions,
) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = image.dimensions();
    if width == 0 || height == 0 {
        return Err(String::from(EMPTY_IMAGE_ERROR));
    }
    let hot_sigma: f32 = options.get_hot_sigma();
    let cold_sigma: f32 = options.get_cold_sigma();
    if !hot_sigma.is_finite()
        || !cold_sigma.is_finite()
        || !(0.0..=20.0).contains(&hot_sigma)
        || !(0.0..=20.0).contains(&cold_sigma)
    {
        return Err(String::from(SIGMA_ERROR));
    }
    let w: usize = width as usize;
    let h: usize = height as usize;
    let count: usize = w * h;
    let defect_map: Option<&[bool]> = match options.try_get_defect_map() {
        Some(map) => {
            if map.len() != count {
                return Err(String::from(DEFECT_LEN_ERROR));
            }
            Some(map.as_slice())
        }
        None => None,
    };
    let mut bad_col: Vec<bool> = vec![false; w];
    for &c in options.get_bad_columns() {
        if (c as usize) < w {
            bad_col[c as usize] = true;
        }
    }
    let mut bad_row: Vec<bool> = vec![false; h];
    for &r in options.get_bad_rows() {
        if (r as usize) < h {
            bad_row[r as usize] = true;
        }
    }
    let mut output: Rgba32FImage = image.clone();
    let dst_px: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count];
    for px in dst_px.iter_mut() {
        let all_fin: bool =
            px[0].is_finite() && px[1].is_finite() && px[2].is_finite() && px[3].is_finite();
        if !all_fin {
            *px = [
                if px[0].is_finite() { px[0] } else { 0.0 },
                if px[1].is_finite() { px[1] } else { 0.0 },
                if px[2].is_finite() { px[2] } else { 0.0 },
                if px[3].is_finite() { px[3] } else { 0.0 },
            ];
        }
    }
    let has_lines: bool = bad_col.iter().any(|b: &bool| *b) || bad_row.iter().any(|b: &bool| *b);
    if has_lines {
        let snap: Vec<[f32; 4]> = dst_px.to_vec();
        repair_bad_lines(&snap, dst_px, w, h, &bad_col, &bad_row);
    }
    if let Some(map) = defect_map {
        let snap: Vec<[f32; 4]> = dst_px.to_vec();
        repair_defect_map(&snap, dst_px, w, h, map, &bad_col, &bad_row);
    }
    if hot_sigma > 0.0 || cold_sigma > 0.0 {
        let snap: Vec<[f32; 4]> = dst_px.to_vec();
        repair_hot_cold_sigma(&snap, dst_px, w, h, hot_sigma, cold_sigma);
    }
    Ok(output)
}

/// Calibrates a light frame with automatic dark-current scale optimization, flat division and pedestal handling.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Raw linear light frame.
/// - `Option<&Rgba32FImage>` - Optional Master Dark frame.
/// - `Option<&Rgba32FImage>` - Optional Master Flat frame.
/// - `Option<&Rgba32FImage>` - Optional Master Bias frame.
/// - `&CalibrationOptions` - Dark optimization and read/output pedestal settings.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Calibrated linear frame or validation error.
pub(crate) fn calibrate_optimized(
    light: &Rgba32FImage,
    dark: Option<&Rgba32FImage>,
    flat: Option<&Rgba32FImage>,
    bias: Option<&Rgba32FImage>,
    options: &CalibrationOptions,
) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = light.dimensions();
    if width == 0 || height == 0 {
        return Err(String::from(EMPTY_IMAGE_ERROR));
    }
    let scale_manual: f32 = options.get_dark_scale();
    let scale_min: f32 = options.get_dark_scale_min();
    let scale_max: f32 = options.get_dark_scale_max();
    if !scale_manual.is_finite()
        || !scale_min.is_finite()
        || !scale_max.is_finite()
        || !(0.0..=10.0).contains(&scale_manual)
        || !(0.0..=10.0).contains(&scale_min)
        || !(0.0..=10.0).contains(&scale_max)
        || scale_min > scale_max
    {
        return Err(String::from(DARK_SCALE_ERROR));
    }
    let read_pedestal: f32 = options.get_read_pedestal();
    let output_pedestal: f32 = options.get_output_pedestal();
    if !read_pedestal.is_finite()
        || !output_pedestal.is_finite()
        || !(0.0..=1.0).contains(&read_pedestal)
        || !(0.0..=1.0).contains(&output_pedestal)
    {
        return Err(String::from(PEDESTAL_ERROR));
    }
    for master in [dark, flat, bias].into_iter().flatten() {
        if master.dimensions() != (width, height) {
            return Err(String::from(DIM_MISMATCH_ERROR));
        }
    }
    let w: usize = width as usize;
    let h: usize = height as usize;
    let count: usize = w * h;
    let light_px: &[[f32; 4]] = &light.as_raw().as_chunks::<4>().0[..count];
    let dark_px: Option<&[[f32; 4]]> =
        dark.map(|img: &Rgba32FImage| &img.as_raw().as_chunks::<4>().0[..count]);
    let bias_px: Option<&[[f32; 4]]> =
        bias.map(|img: &Rgba32FImage| &img.as_raw().as_chunks::<4>().0[..count]);
    let flat_px: Option<&[[f32; 4]]> =
        flat.map(|img: &Rgba32FImage| &img.as_raw().as_chunks::<4>().0[..count]);
    let flat_norm: [f32; 3] = match flat_px {
        Some(f_px) => {
            let meds: [f64; 3] = flat_channel_medians(f_px);
            if meds.iter().any(|m: &f64| *m <= MIN_FLAT_MEDIAN) {
                return Err(String::from(FLAT_ZERO_ERROR));
            }
            [
                (1.0 / meds[0]) as f32,
                (1.0 / meds[1]) as f32,
                (1.0 / meds[2]) as f32,
            ]
        }
        None => [1.0; 3],
    };
    let dark_k: [f32; 3] = match dark_px {
        Some(d_px) if options.get_optimize_dark() => {
            solve_optimal_dark_scale(light_px, d_px, bias_px, (w, h), options)
        }
        Some(_) => [scale_manual; 3],
        None => [0.0; 3],
    };
    let mut output: Rgba32FImage = light.clone();
    let dst_px: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count];
    dst_px
        .par_iter_mut()
        .enumerate()
        .for_each(|(idx, dst): (usize, &mut [f32; 4])| {
            let lp: [f32; 4] = light_px[idx];
            let l_fin: bool =
                lp[0].is_finite() && lp[1].is_finite() && lp[2].is_finite() && lp[3].is_finite();
            if !l_fin {
                *dst = [0.0; 4];
                return;
            }
            if lp[3] <= 0.0 {
                return;
            }
            let bp: [f32; 4] = match bias_px {
                Some(b) => b[idx],
                None => [0.0; 4],
            };
            let dp: [f32; 4] = match dark_px {
                Some(d) => d[idx],
                None => [0.0; 4],
            };
            let fp: [f32; 4] = match flat_px {
                Some(f) => f[idx],
                None => [1.0; 4],
            };
            for ch in 0..3 {
                let bc: f32 = if bp[ch].is_finite() { bp[ch] } else { 0.0 };
                let dc: f32 = if dp[ch].is_finite() { dp[ch] } else { 0.0 };
                let fc: f32 = if fp[ch].is_finite() { fp[ch] } else { 1.0 };
                let thermal: f32 = dc - bc;
                let mut val: f32 = lp[ch] - bc - read_pedestal - dark_k[ch] * thermal;
                if flat_px.is_some() {
                    let f_val: f32 = (fc * flat_norm[ch]).max(MIN_FLAT_FLOOR);
                    val /= f_val;
                }
                dst[ch] = (val + output_pedestal).max(0.0);
            }
        });
    Ok(output)
}

/// Interpolates defective sensor columns, rows and their intersections from valid neighbors.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Source RGBA pixels.
/// - `&mut [[f32; 4]]` - Destination RGBA pixels updated in place.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `&[bool]` - Bad column flags of length `width`.
/// - `&[bool]` - Bad row flags of length `height`.
fn repair_bad_lines(
    src: &[[f32; 4]],
    dst: &mut [[f32; 4]],
    width: usize,
    height: usize,
    bad_col: &[bool],
    bad_row: &[bool],
) {
    let mut left_good: Vec<Option<usize>> = vec![None; width];
    let mut last_x: Option<usize> = None;
    for x in 0..width {
        left_good[x] = last_x;
        if !bad_col[x] {
            last_x = Some(x);
        }
    }
    let mut right_good: Vec<Option<usize>> = vec![None; width];
    last_x = None;
    for x in (0..width).rev() {
        right_good[x] = last_x;
        if !bad_col[x] {
            last_x = Some(x);
        }
    }
    let mut top_good: Vec<Option<usize>> = vec![None; height];
    let mut last_y: Option<usize> = None;
    for y in 0..height {
        top_good[y] = last_y;
        if !bad_row[y] {
            last_y = Some(y);
        }
    }
    let mut bot_good: Vec<Option<usize>> = vec![None; height];
    last_y = None;
    for y in (0..height).rev() {
        bot_good[y] = last_y;
        if !bad_row[y] {
            last_y = Some(y);
        }
    }
    dst.par_chunks_mut(width)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [[f32; 4]])| {
            let row_bad: bool = bad_row[y];
            for (x, slot) in out_row.iter_mut().enumerate() {
                let col_bad: bool = bad_col[x];
                if !col_bad && !row_bad {
                    continue;
                }
                let alpha: f32 = src[y * width + x][3];
                if alpha <= 0.0 {
                    continue;
                }
                if col_bad && !row_bad {
                    *slot = interp_1d_pair(
                        left_good[x].map(|lx: usize| (lx, src[y * width + lx])),
                        right_good[x].map(|rx: usize| (rx, src[y * width + rx])),
                        x,
                        alpha,
                    );
                } else if row_bad && !col_bad {
                    *slot = interp_1d_pair(
                        top_good[y].map(|ty: usize| (ty, src[ty * width + x])),
                        bot_good[y].map(|by: usize| (by, src[by * width + x])),
                        y,
                        alpha,
                    );
                } else {
                    let mut sum: [f32; 3] = [0.0; 3];
                    let mut n: f32 = 0.0;
                    for gy in [top_good[y], bot_good[y]].into_iter().flatten() {
                        for gx in [left_good[x], right_good[x]].into_iter().flatten() {
                            let p: [f32; 4] = src[gy * width + gx];
                            sum[0] += p[0];
                            sum[1] += p[1];
                            sum[2] += p[2];
                            n += 1.0;
                        }
                    }
                    if n > 0.0 {
                        *slot = [sum[0] / n, sum[1] / n, sum[2] / n, alpha];
                    }
                }
            }
        });
}

/// Linearly interpolates RGB between optional left/right or top/bottom neighbor samples.
///
/// # Arguments
///
/// - `Option<(usize, [f32; 4])>` - Lower coordinate sample.
/// - `Option<(usize, [f32; 4])>` - Upper coordinate sample.
/// - `usize` - Target coordinate between lower and upper.
/// - `f32` - Preserved destination alpha.
///
/// # Returns
///
/// - `[f32; 4]` - Interpolated pixel.
fn interp_1d_pair(
    lo: Option<(usize, [f32; 4])>,
    hi: Option<(usize, [f32; 4])>,
    pos: usize,
    alpha: f32,
) -> [f32; 4] {
    match (lo, hi) {
        (Some((i0, p0)), Some((i1, p1))) if i1 > i0 => {
            let t: f32 = (pos - i0) as f32 / (i1 - i0) as f32;
            let inv: f32 = 1.0 - t;
            [
                p0[0] * inv + p1[0] * t,
                p0[1] * inv + p1[1] * t,
                p0[2] * inv + p1[2] * t,
                alpha,
            ]
        }
        (Some((_, p0)), _) => [p0[0], p0[1], p0[2], alpha],
        (_, Some((_, p1))) => [p1[0], p1[1], p1[2], alpha],
        (None, None) => [0.0, 0.0, 0.0, alpha],
    }
}

/// Replaces explicitly flagged defect-map pixels with the median of valid 8-neighbors.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Source RGBA pixels.
/// - `&mut [[f32; 4]]` - Destination RGBA pixels.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `&[bool]` - Row-major defect mask.
/// - `&[bool]` - Bad column mask.
/// - `&[bool]` - Bad row mask.
fn repair_defect_map(
    src: &[[f32; 4]],
    dst: &mut [[f32; 4]],
    width: usize,
    height: usize,
    defect_map: &[bool],
    bad_col: &[bool],
    bad_row: &[bool],
) {
    let w_i32: i32 = width as i32;
    let h_i32: i32 = height as i32;
    dst.par_chunks_mut(width)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [[f32; 4]])| {
            let base: usize = y * width;
            for (x, slot) in out_row.iter_mut().enumerate() {
                if !defect_map[base + x] || src[base + x][3] <= 0.0 {
                    continue;
                }
                let mut ch_buf: [[f32; 8]; 3] = [[0.0; 8]; 3];
                let mut count: usize = 0;
                for dy in -1_i32..=1 {
                    let ny: i32 = y as i32 + dy;
                    if ny < 0 || ny >= h_i32 {
                        continue;
                    }
                    let ny_u: usize = ny as usize;
                    for dx in -1_i32..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let nx: i32 = x as i32 + dx;
                        if nx < 0 || nx >= w_i32 {
                            continue;
                        }
                        let nx_u: usize = nx as usize;
                        let n_idx: usize = ny_u * width + nx_u;
                        let bad_line: bool = bad_col[nx_u] || bad_row[ny_u];
                        if defect_map[n_idx] || bad_line {
                            continue;
                        }
                        let p: [f32; 4] = src[n_idx];
                        if p[3] > 0.0 && p[0].is_finite() && p[1].is_finite() && p[2].is_finite() {
                            ch_buf[0][count] = p[0];
                            ch_buf[1][count] = p[1];
                            ch_buf[2][count] = p[2];
                            count += 1;
                        }
                    }
                }
                if count > 0 {
                    for (ch, buf) in ch_buf.iter_mut().enumerate() {
                        let slice: &mut [f32] = &mut buf[..count];
                        slice.sort_by(f32::total_cmp);
                        slot[ch] = slice[count / 2];
                    }
                }
            }
        });
}

/// Auto-detects and repairs isolated hot and cold sensor impulses while preserving optical stars.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Source RGBA pixels.
/// - `&mut [[f32; 4]]` - Destination RGBA pixels.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `f32` - Hot pixel threshold in local MAD sigmas (`0.0` disables).
/// - `f32` - Cold pixel threshold in local MAD sigmas (`0.0` disables).
fn repair_hot_cold_sigma(
    src: &[[f32; 4]],
    dst: &mut [[f32; 4]],
    width: usize,
    height: usize,
    hot_sigma: f32,
    cold_sigma: f32,
) {
    let last_x: usize = width - 1;
    let last_y: usize = height - 1;
    dst.par_chunks_mut(width)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [[f32; 4]])| {
            let ym: usize = y.saturating_sub(1) * width;
            let y0: usize = y * width;
            let yp: usize = (y + 1).min(last_y) * width;
            for (x, slot) in out_row.iter_mut().enumerate() {
                let p: [f32; 4] = src[y0 + x];
                if p[3] <= 0.0 || !p[0].is_finite() || !p[1].is_finite() || !p[2].is_finite() {
                    continue;
                }
                let xm: usize = x.saturating_sub(1);
                let xp: usize = (x + 1).min(last_x);
                let ring_px: [[f32; 4]; 8] = [
                    src[ym + xm],
                    src[ym + x],
                    src[ym + xp],
                    src[y0 + xm],
                    src[y0 + xp],
                    src[yp + xm],
                    src[yp + x],
                    src[yp + xp],
                ];
                for ch in 0..3 {
                    let val: f32 = p[ch];
                    let mut n: [f32; 8] = [
                        ring_px[0][ch],
                        ring_px[1][ch],
                        ring_px[2][ch],
                        ring_px[3][ch],
                        ring_px[4][ch],
                        ring_px[5][ch],
                        ring_px[6][ch],
                        ring_px[7][ch],
                    ];
                    n.sort_by(f32::total_cmp);
                    let min_n: f32 = n[0];
                    let max_n: f32 = n[7];
                    let med: f32 = 0.5 * (n[3] + n[4]);
                    let mut devs: [f32; 8] = [
                        (n[0] - med).abs(),
                        (n[1] - med).abs(),
                        (n[2] - med).abs(),
                        (n[3] - med).abs(),
                        (n[4] - med).abs(),
                        (n[5] - med).abs(),
                        (n[6] - med).abs(),
                        (n[7] - med).abs(),
                    ];
                    devs.sort_by(f32::total_cmp);
                    let sig: f32 = (0.5 * (devs[3] + devs[4]) * MAD_TO_SIGMA)
                        .max(1.0e-5)
                        .max(med.abs() * 1.0e-4);
                    let is_hot: bool =
                        hot_sigma > 0.0 && val > max_n && (val - med) > hot_sigma * sig;
                    let is_cold: bool =
                        cold_sigma > 0.0 && val < min_n && (med - val) > cold_sigma * sig;
                    if is_hot || is_cold {
                        slot[ch] = med;
                    }
                }
            }
        });
}

/// Computes stratified per-channel medians for flat-field unit normalization.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Master flat RGBA pixels.
///
/// # Returns
///
/// - `[f64; 3]` - Per-channel medians.
fn flat_channel_medians(pixels: &[[f32; 4]]) -> [f64; 3] {
    let total: usize = pixels.len();
    let step: usize = (total / SAMPLE_CAP).max(1);
    let mut vals: [Vec<f64>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut idx: usize = 0;
    while idx < total {
        let p: [f32; 4] = pixels[idx];
        if p[3] > 0.5 && p[0].is_finite() && p[1].is_finite() && p[2].is_finite() {
            vals[0].push(f64::from(p[0]));
            vals[1].push(f64::from(p[1]));
            vals[2].push(f64::from(p[2]));
        }
        idx += step;
    }
    let mut meds: [f64; 3] = [0.0; 3];
    for ch in 0..3 {
        if !vals[ch].is_empty() {
            meds[ch] = combine::median(&mut vals[ch]);
        }
    }
    meds
}

/// Solves optimal per-channel dark-current scale factors minimizing high-pass residual variance.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Light frame RGBA pixels.
/// - `&[[f32; 4]]` - Master Dark RGBA pixels.
/// - `Option<&[[f32; 4]]>` - Optional Master Bias RGBA pixels.
/// - `(usize, usize)` - Frame `(width, height)`.
/// - `&CalibrationOptions` - Pedestal and dark scale bounds.
///
/// # Returns
///
/// - `[f32; 3]` - Optimal per-channel dark scaling factors.
fn solve_optimal_dark_scale(
    light: &[[f32; 4]],
    dark: &[[f32; 4]],
    bias: Option<&[[f32; 4]]>,
    dims: (usize, usize),
    options: &CalibrationOptions,
) -> [f32; 3] {
    let (width, height): (usize, usize) = dims;
    let read_pedestal: f32 = options.get_read_pedestal();
    let k_min: f32 = options.get_dark_scale_min();
    let k_max: f32 = options.get_dark_scale_max();
    let fallback: f32 = options.get_dark_scale();
    if width < 3 || height < 3 {
        return [fallback; 3];
    }
    let interior_w: usize = width - 2;
    let interior_h: usize = height - 2;
    let interior_total: usize = interior_w * interior_h;
    let step: usize = (interior_total / SAMPLE_CAP).max(1);
    let mut pairs: [Vec<(f64, f64)>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut ordinal: usize = 0;
    while ordinal < interior_total {
        let y: usize = 1 + ordinal / interior_w;
        let x: usize = 1 + ordinal % interior_w;
        let c: usize = y * width + x;
        let n: usize = c - width;
        let s: usize = c + width;
        let w_idx: usize = c - 1;
        let e_idx: usize = c + 1;
        if light[c][3] > 0.5 && dark[c][3] > 0.5 {
            for ch in 0..3 {
                let b_c: f64 = bias.map_or(0.0, |b: &[[f32; 4]]| f64::from(b[c][ch]));
                let b_n: f64 = bias.map_or(0.0, |b: &[[f32; 4]]| f64::from(b[n][ch]));
                let b_s: f64 = bias.map_or(0.0, |b: &[[f32; 4]]| f64::from(b[s][ch]));
                let b_w: f64 = bias.map_or(0.0, |b: &[[f32; 4]]| f64::from(b[w_idx][ch]));
                let b_e: f64 = bias.map_or(0.0, |b: &[[f32; 4]]| f64::from(b[e_idx][ch]));
                let l_c: f64 = f64::from(light[c][ch]) - b_c - f64::from(read_pedestal);
                let l_nb: f64 = 0.25
                    * ((f64::from(light[n][ch]) - b_n)
                        + (f64::from(light[s][ch]) - b_s)
                        + (f64::from(light[w_idx][ch]) - b_w)
                        + (f64::from(light[e_idx][ch]) - b_e))
                    - f64::from(read_pedestal);
                let d_c: f64 = f64::from(dark[c][ch]) - b_c;
                let d_nb: f64 = 0.25
                    * ((f64::from(dark[n][ch]) - b_n)
                        + (f64::from(dark[s][ch]) - b_s)
                        + (f64::from(dark[w_idx][ch]) - b_w)
                        + (f64::from(dark[e_idx][ch]) - b_e));
                let hp_l: f64 = l_c - l_nb;
                let hp_d: f64 = d_c - d_nb;
                if hp_l.is_finite() && hp_d.is_finite() && hp_d.abs() > 1.0e-6 {
                    pairs[ch].push((hp_d, hp_l));
                }
            }
        }
        ordinal += step;
    }
    let mut result: [f32; 3] = [fallback; 3];
    let lo: f64 = f64::from(k_min);
    let hi: f64 = f64::from(k_max);
    for ch in 0..3 {
        let data: &[(f64, f64)] = &pairs[ch];
        if data.len() < 8 {
            continue;
        }
        let mut s_dd: f64 = 0.0;
        let mut s_dl: f64 = 0.0;
        for &(d, l) in data {
            s_dd += d * d;
            s_dl += d * l;
        }
        if s_dd <= EPSILON {
            continue;
        }
        let mut k: f64 = (s_dl / s_dd).clamp(lo, hi);
        let mut res_buf: Vec<f64> = Vec::with_capacity(data.len());
        for _ in 0..4 {
            res_buf.clear();
            for &(d, l) in data {
                res_buf.push((l - k * d).abs());
            }
            let mad_sig: f64 = (combine::median(&mut res_buf) * MAD_TO_SIGMA_F64).max(1.0e-6);
            let limit: f64 = 2.5 * mad_sig;
            let mut in_dd: f64 = 0.0;
            let mut in_dl: f64 = 0.0;
            let mut inliers: usize = 0;
            for &(d, l) in data {
                if (l - k * d).abs() <= limit {
                    in_dd += d * d;
                    in_dl += d * l;
                    inliers += 1;
                }
            }
            if inliers >= 8 && in_dd > EPSILON {
                k = (in_dl / in_dd).clamp(lo, hi);
            } else {
                break;
            }
        }
        result[ch] = k as f32;
    }
    result
}
