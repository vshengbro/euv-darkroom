use super::*;

/// Extracts a starless background layer and a flux-conserving stars-only layer.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear straight-alpha source image.
/// - `&StarlessOptions` - Star detection, wavelet scale, dilation and inpainting settings.
///
/// # Returns
///
/// - `Result<(Rgba32FImage, Rgba32FImage), String>` - `(starless, stars_only)` pair or validation error.
pub(crate) fn extract_starless(
    image: &Rgba32FImage,
    options: &StarlessOptions,
) -> Result<(Rgba32FImage, Rgba32FImage), String> {
    let (width, height): (u32, u32) = image.dimensions();
    if width == 0 || height == 0 {
        return Err(String::from(EMPTY_IMAGE_ERROR));
    }
    let sigma: f32 = options.get_sigma();
    if !sigma.is_finite() || !(2.0..=12.0).contains(&sigma) {
        return Err(String::from(SIGMA_ERROR));
    }
    let scales: u32 = options.get_scales();
    if !(2..=6).contains(&scales) {
        return Err(String::from(SCALES_ERROR));
    }
    let dilation: u32 = options.get_dilation();
    if !(1..=8).contains(&dilation) {
        return Err(String::from(DILATION_ERROR));
    }
    let inpaint_iters: u32 = options.get_inpaint_iters();
    if !(2..=32).contains(&inpaint_iters) {
        return Err(String::from(INPAINT_ERROR));
    }
    let w: usize = width as usize;
    let h: usize = height as usize;
    let count: usize = w * h;
    let src_pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..count];
    let luma: Vec<f32> = src_pixels
        .par_iter()
        .map(|p: &[f32; 4]| {
            if p[3] > 0.0 && p[0].is_finite() && p[1].is_finite() && p[2].is_finite() {
                (p[0] * 0.2126 + p[1] * 0.7152 + p[2] * 0.0722).max(0.0)
            } else {
                0.0
            }
        })
        .collect();
    let (support, coarse_luma): (Vec<f32>, Vec<f32>) =
        multiscale_star_support(&luma, w, h, scales as usize, sigma);
    let _unused_coarse: usize = coarse_luma.len();
    let mut mask: Vec<f32> =
        build_star_mask(image, &luma, &support, w, h, sigma, dilation as usize)?;
    if !mask.iter().any(|v: &f32| *v > 0.0) {
        let mut starless: Rgba32FImage = Rgba32FImage::new(width, height);
        let mut stars_only: Rgba32FImage = Rgba32FImage::new(width, height);
        let sl_dst: &mut [[f32; 4]] = &mut starless.as_mut().as_chunks_mut::<4>().0[..count];
        let st_dst: &mut [[f32; 4]] = &mut stars_only.as_mut().as_chunks_mut::<4>().0[..count];
        for ((sl, st), s) in sl_dst
            .iter_mut()
            .zip(st_dst.iter_mut())
            .zip(src_pixels.iter())
        {
            let a: f32 = if s[3].is_finite() { s[3] } else { 0.0 };
            let r: f32 = if s[0].is_finite() { s[0] } else { 0.0 };
            let g: f32 = if s[1].is_finite() { s[1] } else { 0.0 };
            let b: f32 = if s[2].is_finite() { s[2] } else { 0.0 };
            *sl = [r, g, b, a];
            *st = [0.0, 0.0, 0.0, a];
        }
        return Ok((starless, stars_only));
    }
    let mut rgb_a: Vec<[f32; 3]> = src_pixels
        .par_iter()
        .map(|p: &[f32; 4]| [p[0], p[1], p[2]])
        .collect();
    let mut rgb_b: Vec<[f32; 3]> = rgb_a.clone();
    seed_masked_background(&mut rgb_a, &mask, w, h, dilation as usize + 3);
    let passes: usize = (inpaint_iters as usize) * 3;
    for _ in 0..passes {
        diffuse_masked_step(&rgb_a, &mut rgb_b, &mask, src_pixels, w, h);
        swap(&mut rgb_a, &mut rgb_b);
    }
    smooth_feather_mask(&mut mask, w, h);
    let mut starless: Rgba32FImage = Rgba32FImage::new(width, height);
    let mut stars_only: Rgba32FImage = Rgba32FImage::new(width, height);
    let sl_pixels: &mut [[f32; 4]] = &mut starless.as_mut().as_chunks_mut::<4>().0[..count];
    let st_pixels: &mut [[f32; 4]] = &mut stars_only.as_mut().as_chunks_mut::<4>().0[..count];
    sl_pixels
        .par_iter_mut()
        .zip(st_pixels.par_iter_mut())
        .enumerate()
        .for_each(|(idx, (sl, st)): (usize, (&mut [f32; 4], &mut [f32; 4]))| {
            let orig: [f32; 4] = src_pixels[idx];
            let finite_rgb: bool =
                orig[0].is_finite() && orig[1].is_finite() && orig[2].is_finite();
            if !orig[3].is_finite() || !finite_rgb {
                let a: f32 = if orig[3].is_finite() { orig[3] } else { 0.0 };
                *sl = [0.0, 0.0, 0.0, a];
                *st = [0.0, 0.0, 0.0, a];
                return;
            }
            if orig[3] <= 0.0 {
                *sl = orig;
                *st = [0.0, 0.0, 0.0, orig[3]];
                return;
            }
            let m: f32 = mask[idx].clamp(0.0, 1.0);
            let fill: [f32; 3] = rgb_a[idx];
            let mut sl_rgb: [f32; 3] = [0.0; 3];
            let mut st_rgb: [f32; 3] = [0.0; 3];
            for ch in 0..3 {
                let candidate: f32 = orig[ch] * (1.0 - m) + fill[ch] * m;
                let star_val: f32 = (orig[ch] - candidate).max(0.0);
                st_rgb[ch] = star_val;
                sl_rgb[ch] = orig[ch] - star_val;
            }
            *sl = [sl_rgb[0], sl_rgb[1], sl_rgb[2], orig[3]];
            *st = [st_rgb[0], st_rgb[1], st_rgb[2], orig[3]];
        });
    Ok((starless, stars_only))
}

/// Recomposes a starless image and a stars-only layer using an HDR-safe blend mode.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Starless background image.
/// - `&Rgba32FImage` - Stars-only layer of identical dimensions.
/// - `StarRecomposeMode` - Blending rule (`Screen`, `LinearAdd`, or `Unscreen`).
/// - `f32` - Star intensity scale factor in `0.0..=5.0`.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Recomposed linear image or validation error.
pub(crate) fn recompose_stars(
    starless: &Rgba32FImage,
    stars: &Rgba32FImage,
    mode: StarRecomposeMode,
    strength: f32,
) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = starless.dimensions();
    if width == 0 || height == 0 {
        return Err(String::from(EMPTY_IMAGE_ERROR));
    }
    if stars.dimensions() != (width, height) {
        return Err(String::from(DIM_MISMATCH_ERROR));
    }
    if !strength.is_finite() || !(0.0..=5.0).contains(&strength) {
        return Err(String::from(STRENGTH_ERROR));
    }
    let count: usize = width as usize * height as usize;
    let base_px: &[[f32; 4]] = &starless.as_raw().as_chunks::<4>().0[..count];
    let star_px: &[[f32; 4]] = &stars.as_raw().as_chunks::<4>().0[..count];
    let mut output: Rgba32FImage = Rgba32FImage::new(width, height);
    let dst_px: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count];
    dst_px
        .par_iter_mut()
        .enumerate()
        .for_each(|(idx, dst): (usize, &mut [f32; 4])| {
            let a_px: [f32; 4] = base_px[idx];
            let b_px: [f32; 4] = star_px[idx];
            let a_ok: bool = a_px[0].is_finite()
                && a_px[1].is_finite()
                && a_px[2].is_finite()
                && a_px[3].is_finite();
            if !a_ok {
                *dst = [0.0; 4];
                return;
            }
            if a_px[3] <= 0.0 || strength == 0.0 {
                *dst = a_px;
                return;
            }
            let mut out: [f32; 4] = [0.0, 0.0, 0.0, a_px[3]];
            for ch in 0..3 {
                let a: f32 = a_px[ch];
                let star_c: f32 = if b_px[ch].is_finite() { b_px[ch] } else { 0.0 };
                let s: f32 = (star_c * strength).max(0.0);
                out[ch] = match mode {
                    StarRecomposeMode::LinearAdd => a + s,
                    StarRecomposeMode::Screen => {
                        let a_sdr: f32 = a.clamp(0.0, 1.0);
                        let s_sdr: f32 = s.clamp(0.0, 1.0);
                        let a_hdr: f32 = (a - 1.0).max(0.0);
                        let s_hdr: f32 = (s - 1.0).max(0.0);
                        (a_sdr + s_sdr - a_sdr * s_sdr) + a_hdr + s_hdr
                    }
                    StarRecomposeMode::Unscreen => a + s / (1.0 + a.max(0.0)),
                };
            }
            *dst = out;
        });
    Ok(output)
}

/// Accumulates positive multi-scale a-trous B3 wavelet significance above per-scale MAD noise.
///
/// # Arguments
///
/// - `&[f32]` - Input luminance plane.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `usize` - Number of wavelet scales.
/// - `f32` - Sigma significance multiplier.
///
/// # Returns
///
/// - `(Vec<f32>, Vec<f32>)` - Positive multi-scale support map and final coarse luminance plane.
fn multiscale_star_support(
    luma: &[f32],
    width: usize,
    height: usize,
    scales: usize,
    sigma: f32,
) -> (Vec<f32>, Vec<f32>) {
    let count: usize = width * height;
    let mut cur: Vec<f32> = luma.to_vec();
    let mut horiz: Vec<f32> = vec![0.0; count];
    let mut smooth: Vec<f32> = vec![0.0; count];
    let mut detail: Vec<f32> = vec![0.0; count];
    let mut support: Vec<f32> = vec![0.0; count];
    let mut dilation: usize = 1;
    for _ in 0..scales {
        atrous_scalar(&cur, &mut horiz, &mut smooth, width, height, dilation);
        detail
            .par_iter_mut()
            .enumerate()
            .for_each(|(i, d): (usize, &mut f32)| {
                *d = cur[i] - smooth[i];
            });
        let noise: f32 = estimate_plane_sigma(&detail);
        let threshold: f32 = (sigma * noise).max(1.0e-5);
        support
            .par_iter_mut()
            .zip(detail.par_iter())
            .for_each(|(acc, &d): (&mut f32, &f32)| {
                if d > threshold {
                    *acc += d - threshold;
                }
            });
        swap(&mut cur, &mut smooth);
        dilation *= 2;
    }
    (support, cur)
}

/// Computes one separable 1D B3 a-trous smoothing pass on a scalar plane.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane.
/// - `&mut [f32]` - Reusable horizontal scratch buffer.
/// - `&mut [f32]` - Smoothed scalar destination.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `usize` - Tap dilation spacing.
fn atrous_scalar(
    src: &[f32],
    horiz: &mut [f32],
    dst: &mut [f32],
    width: usize,
    height: usize,
    dilation: usize,
) {
    let w_i64: i64 = width as i64;
    let h_i64: i64 = height as i64;
    let d_i64: i64 = dilation as i64;
    let d2: usize = dilation * 2;
    let left_end: usize = d2.min(width);
    let right_start: usize = width.saturating_sub(d2).max(left_end);
    horiz
        .par_chunks_mut(width)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [f32])| {
            let row: &[f32] = &src[y * width..(y + 1) * width];
            for (x, slot) in out_row.iter_mut().enumerate().take(left_end) {
                let xi: i64 = x as i64;
                let m2: f32 = row[(xi - 2 * d_i64).clamp(0, w_i64 - 1) as usize];
                let m1: f32 = row[(xi - d_i64).clamp(0, w_i64 - 1) as usize];
                let p1: f32 = row[(xi + d_i64).clamp(0, w_i64 - 1) as usize];
                let p2: f32 = row[(xi + 2 * d_i64).clamp(0, w_i64 - 1) as usize];
                *slot = K0 * (m2 + p2) + K1 * (m1 + p1) + K2 * row[x];
            }
            for x in left_end..right_start {
                out_row[x] = K0 * (row[x - d2] + row[x + d2])
                    + K1 * (row[x - dilation] + row[x + dilation])
                    + K2 * row[x];
            }
            for (x, slot) in out_row.iter_mut().enumerate().skip(right_start) {
                let xi: i64 = x as i64;
                let m2: f32 = row[(xi - 2 * d_i64).clamp(0, w_i64 - 1) as usize];
                let m1: f32 = row[(xi - d_i64).clamp(0, w_i64 - 1) as usize];
                let p1: f32 = row[(xi + d_i64).clamp(0, w_i64 - 1) as usize];
                let p2: f32 = row[(xi + 2 * d_i64).clamp(0, w_i64 - 1) as usize];
                *slot = K0 * (m2 + p2) + K1 * (m1 + p1) + K2 * row[x];
            }
        });
    dst.par_chunks_mut(width)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [f32])| {
            let yi: i64 = y as i64;
            let rm2: &[f32] =
                &horiz[(yi - 2 * d_i64).clamp(0, h_i64 - 1) as usize * width..][..width];
            let rm1: &[f32] = &horiz[(yi - d_i64).clamp(0, h_i64 - 1) as usize * width..][..width];
            let r0: &[f32] = &horiz[y * width..][..width];
            let rp1: &[f32] = &horiz[(yi + d_i64).clamp(0, h_i64 - 1) as usize * width..][..width];
            let rp2: &[f32] =
                &horiz[(yi + 2 * d_i64).clamp(0, h_i64 - 1) as usize * width..][..width];
            for x in 0..width {
                out_row[x] = K0 * (rm2[x] + rp2[x]) + K1 * (rm1[x] + rp1[x]) + K2 * r0[x];
            }
        });
}

/// Estimates robust noise standard deviation from a scalar detail plane via stratified MAD.
///
/// # Arguments
///
/// - `&[f32]` - Detail coefficient slice.
///
/// # Returns
///
/// - `f32` - Robust MAD-scaled sigma estimate.
fn estimate_plane_sigma(plane: &[f32]) -> f32 {
    if plane.is_empty() {
        return 0.0;
    }
    let step: usize = (plane.len() / NOISE_SAMPLE_CAP).max(1);
    let mut vals: Vec<f32> = Vec::with_capacity((plane.len() / step) + 1);
    let mut idx: usize = 0;
    while idx < plane.len() {
        let v: f32 = plane[idx];
        if v.is_finite() {
            vals.push(v);
        }
        idx += step;
    }
    if vals.is_empty() {
        return 0.0;
    }
    let mid: usize = vals.len() / 2;
    vals.select_nth_unstable_by(mid, f32::total_cmp);
    let med: f32 = vals[mid];
    for v in &mut vals {
        *v = (*v - med).abs();
    }
    vals.select_nth_unstable_by(mid, f32::total_cmp);
    vals[mid] * MAD_TO_SIGMA
}

/// Builds a continuous star footprint mask combining compact detections and adaptive wavelet halos.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source image for compact star detection.
/// - `&[f32]` - Luminance plane.
/// - `&[f32]` - Positive multi-scale wavelet support map.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `f32` - Detection threshold in sigmas.
/// - `usize` - Morphological halo dilation radius in pixels.
///
/// # Returns
///
/// - `Result<Vec<f32>, String>` - Continuous `[0, 1]` star mask or validation error.
fn build_star_mask(
    image: &Rgba32FImage,
    luma: &[f32],
    support: &[f32],
    width: usize,
    height: usize,
    sigma: f32,
    dilation: usize,
) -> Result<Vec<f32>, String> {
    let base_radius: f32 = (2.0 + dilation as f32).clamp(1.0, 12.0);
    let (mut mask, _count): (Vec<f32>, usize) =
        selection::star_mask(image, sigma, base_radius, 2.0)?;
    let max_rad: i32 = (dilation as i32 * 2 + 6).min(14);
    let w_i32: i32 = width as i32;
    let h_i32: i32 = height as i32;
    for y in 2..height.saturating_sub(2) {
        let row: usize = y * width;
        for x in 2..width.saturating_sub(2) {
            let idx: usize = row + x;
            let s_val: f32 = support[idx];
            if s_val <= 0.0 || mask[idx] < 0.5 {
                continue;
            }
            if luma[idx] < luma[idx - 1]
                || luma[idx] < luma[idx + 1]
                || luma[idx] < luma[idx - width]
                || luma[idx] < luma[idx + width]
            {
                continue;
            }
            let mut wing_r: f32 = base_radius;
            for r in 2..=max_rad {
                let mut active: usize = 0;
                for (dx, dy) in [(r, 0), (-r, 0), (0, r), (0, -r)] {
                    let nx: i32 = x as i32 + dx;
                    let ny: i32 = y as i32 + dy;
                    if nx >= 0 && ny >= 0 && nx < w_i32 && ny < h_i32 {
                        let n_idx: usize = ny as usize * width + nx as usize;
                        if support[n_idx] > s_val * 0.03 {
                            active += 1;
                        }
                    }
                }
                if active >= 2 {
                    wing_r = (r as f32 + dilation as f32).min(max_rad as f32);
                } else {
                    break;
                }
            }
            let feather: f32 = 2.0;
            let outer: i32 = (wing_r + feather).ceil() as i32;
            let y0: i32 = (y as i32 - outer).max(0);
            let y1: i32 = (y as i32 + outer).min(h_i32 - 1);
            let x0: i32 = (x as i32 - outer).max(0);
            let x1: i32 = (x as i32 + outer).min(w_i32 - 1);
            for py in y0..=y1 {
                let p_row: usize = py as usize * width;
                for px in x0..=x1 {
                    let dist: f32 = ((px - x as i32) as f32).hypot((py - y as i32) as f32);
                    let w_val: f32 = if dist <= wing_r {
                        1.0
                    } else if dist < wing_r + feather {
                        let t: f32 = 1.0 - (dist - wing_r) / feather;
                        t * t * (3.0 - 2.0 * t)
                    } else {
                        0.0
                    };
                    if w_val > mask[p_row + px as usize] {
                        mask[p_row + px as usize] = w_val;
                    }
                }
            }
        }
    }
    Ok(mask)
}

/// Initializes masked star interiors using nearby unmasked background pixels.
///
/// # Arguments
///
/// - `&mut [[f32; 3]]` - RGB buffer initialized in place.
/// - `&[f32]` - Continuous star mask in `[0, 1]`.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `usize` - Search radius for unmasked boundary samples.
fn seed_masked_background(
    rgb: &mut [[f32; 3]],
    mask: &[f32],
    width: usize,
    height: usize,
    radius: usize,
) {
    let source: Vec<[f32; 3]> = rgb.to_vec();
    let max_r: i32 = (radius as i32 * 2).clamp(4, 16);
    let w_i32: i32 = width as i32;
    let h_i32: i32 = height as i32;
    rgb.par_chunks_mut(width)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [[f32; 3]])| {
            let row_base: usize = y * width;
            for (x, slot) in out_row.iter_mut().enumerate() {
                if mask[row_base + x] <= 0.05 {
                    continue;
                }
                let mut sum: [f32; 3] = [0.0; 3];
                let mut w_sum: f32 = 0.0;
                for r in 1..=max_r {
                    for (dx, dy) in [
                        (r, 0),
                        (-r, 0),
                        (0, r),
                        (0, -r),
                        (r, r),
                        (-r, r),
                        (r, -r),
                        (-r, -r),
                    ] {
                        let nx: i32 = x as i32 + dx;
                        let ny: i32 = y as i32 + dy;
                        if nx >= 0 && ny >= 0 && nx < w_i32 && ny < h_i32 {
                            let n_idx: usize = ny as usize * width + nx as usize;
                            if mask[n_idx] <= 0.05 {
                                let w_val: f32 = 1.0 / (dx as f32).hypot(dy as f32);
                                let s: [f32; 3] = source[n_idx];
                                sum[0] += s[0] * w_val;
                                sum[1] += s[1] * w_val;
                                sum[2] += s[2] * w_val;
                                w_sum += w_val;
                            }
                        }
                    }
                    if w_sum > 0.0 {
                        break;
                    }
                }
                if w_sum > 0.0 {
                    *slot = [sum[0] / w_sum, sum[1] / w_sum, sum[2] / w_sum];
                }
            }
        });
}

/// Executes one parallel isotropic harmonic diffusion step inside masked star footprints.
///
/// # Arguments
///
/// - `&[[f32; 3]]` - Previous RGB inpainting state.
/// - `&mut [[f32; 3]]` - Next RGB inpainting state.
/// - `&[f32]` - Continuous star mask in `[0, 1]`.
/// - `&[[f32; 4]]` - Original RGBA pixels clamping unmasked boundary values.
/// - `usize` - Image width.
/// - `usize` - Image height.
fn diffuse_masked_step(
    prev: &[[f32; 3]],
    next: &mut [[f32; 3]],
    mask: &[f32],
    orig: &[[f32; 4]],
    width: usize,
    height: usize,
) {
    let last_x: usize = width - 1;
    let last_y: usize = height - 1;
    next.par_chunks_mut(width)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [[f32; 3]])| {
            let ym: usize = y.saturating_sub(1) * width;
            let y0: usize = y * width;
            let yp: usize = (y + 1).min(last_y) * width;
            let r_top: &[[f32; 3]] = &prev[ym..ym + width];
            let r_mid: &[[f32; 3]] = &prev[y0..y0 + width];
            let r_bot: &[[f32; 3]] = &prev[yp..yp + width];
            for (x, slot) in out_row.iter_mut().enumerate() {
                let idx: usize = y0 + x;
                if mask[idx] <= 0.05 {
                    let o: [f32; 4] = orig[idx];
                    *slot = [o[0], o[1], o[2]];
                    continue;
                }
                let xm: usize = x.saturating_sub(1);
                let xp: usize = (x + 1).min(last_x);
                let n: [f32; 3] = r_top[x];
                let s: [f32; 3] = r_bot[x];
                let w_p: [f32; 3] = r_mid[xm];
                let e_p: [f32; 3] = r_mid[xp];
                let nw: [f32; 3] = r_top[xm];
                let ne: [f32; 3] = r_top[xp];
                let sw: [f32; 3] = r_bot[xm];
                let se: [f32; 3] = r_bot[xp];
                *slot = [
                    0.2 * (n[0] + s[0] + w_p[0] + e_p[0]) + 0.05 * (nw[0] + ne[0] + sw[0] + se[0]),
                    0.2 * (n[1] + s[1] + w_p[1] + e_p[1]) + 0.05 * (nw[1] + ne[1] + sw[1] + se[1]),
                    0.2 * (n[2] + s[2] + w_p[2] + e_p[2]) + 0.05 * (nw[2] + ne[2] + sw[2] + se[2]),
                ];
            }
        });
}

/// Applies a single 3x3 binomial feather pass to soften mask edges.
///
/// # Arguments
///
/// - `&mut [f32]` - Star mask modified in place.
/// - `usize` - Image width.
/// - `usize` - Image height.
fn smooth_feather_mask(mask: &mut [f32], width: usize, height: usize) {
    let src: Vec<f32> = mask.to_vec();
    let last_x: usize = width - 1;
    let last_y: usize = height - 1;
    mask.par_chunks_mut(width)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [f32])| {
            let ym: usize = y.saturating_sub(1) * width;
            let y0: usize = y * width;
            let yp: usize = (y + 1).min(last_y) * width;
            for (x, slot) in out_row.iter_mut().enumerate() {
                let xm: usize = x.saturating_sub(1);
                let xp: usize = (x + 1).min(last_x);
                let avg: f32 = (src[ym + xm]
                    + 2.0 * src[ym + x]
                    + src[ym + xp]
                    + 2.0 * src[y0 + xm]
                    + 4.0 * src[y0 + x]
                    + 2.0 * src[y0 + xp]
                    + src[yp + xm]
                    + 2.0 * src[yp + x]
                    + src[yp + xp])
                    * 0.0625;
                *slot = src[y0 + x].max(avg).clamp(0.0, 1.0);
            }
        });
}
