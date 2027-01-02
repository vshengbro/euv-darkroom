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
    let strip: usize = (h / 16).clamp(8, 64);
    let chunk: usize = w * strip;
    let mut sel_luma: Vec<f32> = vec![f32::NAN; count];
    sel_luma
        .par_chunks_mut(chunk)
        .enumerate()
        .for_each(|(si, s_blk): (usize, &mut [f32])| {
            let start: usize = si * chunk;
            let src_blk: &[[f32; 4]] = &src_pixels[start..start + s_blk.len()];
            for i in 0..s_blk.len() {
                let p: [f32; 4] = src_blk[i];
                let rgb_ok: bool = p[0].is_finite() && p[1].is_finite() && p[2].is_finite();
                if p[3] > 0.0 && p[3].is_finite() && rgb_ok {
                    let g: f64 = f64::from(p[1]);
                    s_blk[i] = (g + 0.2126 * (f64::from(p[0]) - g) + 0.0722 * (f64::from(p[2]) - g))
                        as f32;
                }
            }
        });
    let base_radius: f32 = (2.0 + dilation as f32).clamp(1.0, 12.0);
    let (mut mask, peaks): (Vec<f32>, Vec<(f32, f32)>) = selection::star_mask_and_peaks_from_luma(
        &sel_luma,
        width,
        height,
        sigma,
        base_radius,
        2.5,
    )?;
    if peaks.is_empty() {
        return Ok(passthrough_starless(src_pixels, width, height));
    }
    expand_star_wings_local(
        &sel_luma,
        &peaks,
        &mut mask,
        (w, h),
        dilation as usize,
        scales as usize,
    );
    let (active_xy, blend_indices): (Vec<(u32, u32)>, Vec<usize>) =
        collect_active_mask_pixels(&mask, &peaks, (w, h), dilation as usize, scales as usize);
    if active_xy.is_empty() {
        return Ok(passthrough_starless(src_pixels, width, height));
    }
    let mut starless: Rgba32FImage = Rgba32FImage::new(width, height);
    let mut stars_only: Rgba32FImage = Rgba32FImage::new(width, height);
    let sl_pixels: &mut [[f32; 4]] = &mut starless.as_mut().as_chunks_mut::<4>().0[..count];
    let st_pixels: &mut [[f32; 4]] = &mut stars_only.as_mut().as_chunks_mut::<4>().0[..count];
    sl_pixels
        .par_chunks_mut(chunk)
        .zip(st_pixels.par_chunks_mut(chunk))
        .enumerate()
        .for_each(|(si, (sl_blk, st_blk)): RgbaStripPair<'_>| {
            let start: usize = si * chunk;
            let src_blk: &[[f32; 4]] = &src_pixels[start..start + sl_blk.len()];
            for i in 0..sl_blk.len() {
                let p: [f32; 4] = src_blk[i];
                let ok: bool =
                    p[0].is_finite() && p[1].is_finite() && p[2].is_finite() && p[3].is_finite();
                if ok {
                    sl_blk[i] = p;
                    st_blk[i] = [0.0, 0.0, 0.0, p[3]];
                } else {
                    let a: f32 = if p[3].is_finite() { p[3] } else { 0.0 };
                    sl_blk[i] = [0.0, 0.0, 0.0, a];
                    st_blk[i] = [0.0, 0.0, 0.0, a];
                }
            }
        });
    seed_active_in_place(sl_pixels, &mask, &active_xy, w, h, dilation as usize + 3);
    diffuse_red_black_sor(sl_pixels, &active_xy, w, h, inpaint_iters as usize + 2);
    for &idx in &blend_indices {
        let m: f32 = mask[idx].clamp(0.0, 1.0);
        if m <= 0.0 {
            continue;
        }
        let orig: [f32; 4] = src_pixels[idx];
        let ok: bool = orig[0].is_finite()
            && orig[1].is_finite()
            && orig[2].is_finite()
            && orig[3].is_finite();
        if !ok || orig[3] <= 0.0 {
            continue;
        }
        let fill: [f32; 4] = sl_pixels[idx];
        let inv_m: f32 = 1.0 - m;
        let s0: f32 = (orig[0] - (orig[0] * inv_m + fill[0] * m)).max(0.0);
        let s1: f32 = (orig[1] - (orig[1] * inv_m + fill[1] * m)).max(0.0);
        let s2: f32 = (orig[2] - (orig[2] * inv_m + fill[2] * m)).max(0.0);
        sl_pixels[idx] = [orig[0] - s0, orig[1] - s1, orig[2] - s2, orig[3]];
        st_pixels[idx] = [s0, s1, s2, orig[3]];
    }
    Ok((starless, stars_only))
}

/// Collects sparse masked coordinates and blend indices bounded to detected star footprints.
///
/// # Arguments
///
/// - `&[f32]` - Continuous `[0, 1]` star mask.
/// - `&[(f32, f32)]` - Detected star `(x, y)` peak centers.
/// - `(usize, usize)` - Image `(width, height)`.
/// - `usize` - Dilation radius in pixels.
/// - `usize` - Requested multiscale depth.
///
/// # Returns
///
/// - `(Vec<(u32, u32)>, Vec<usize>)` - Active inpaint coordinates (`mask > 0.05`) and all blend indices (`mask > 0`).
fn collect_active_mask_pixels(
    mask: &[f32],
    peaks: &[(f32, f32)],
    dims: (usize, usize),
    dilation: usize,
    scales: usize,
) -> (Vec<(u32, u32)>, Vec<usize>) {
    let (w, h): (usize, usize) = dims;
    let count: usize = w * h;
    let max_rad: i32 = (dilation as i32 * 2 + scales as i32 * 2 + 4).min(20);
    let est_area: usize = peaks.len() * (2 * max_rad as usize + 1).pow(2);
    let mut active_xy: Vec<(u32, u32)> = Vec::with_capacity((count / 16).min(est_area));
    let mut blend_idx: Vec<usize> = Vec::with_capacity((count / 12).min(est_area));
    if est_area < count / 3 {
        let mut visited: Vec<u8> = vec![0; count];
        let w_i32: i32 = w as i32;
        let h_i32: i32 = h as i32;
        for &(px_f, py_f) in peaks {
            let cx: i32 = (px_f.floor() as i32).clamp(0, w_i32 - 1);
            let cy: i32 = (py_f.floor() as i32).clamp(0, h_i32 - 1);
            let y0: usize = (cy - max_rad).max(0) as usize;
            let y1: usize = (cy + max_rad).min(h_i32 - 1) as usize;
            let x0: usize = (cx - max_rad).max(0) as usize;
            let x1: usize = (cx + max_rad).min(w_i32 - 1) as usize;
            for y in y0..=y1 {
                let row: usize = y * w;
                for x in x0..=x1 {
                    let idx: usize = row + x;
                    let m: f32 = mask[idx];
                    if m > 0.0 && visited[idx] == 0 {
                        visited[idx] = 1;
                        blend_idx.push(idx);
                        if m > 0.05 {
                            active_xy.push((x as u32, y as u32));
                        }
                    }
                }
            }
        }
    } else {
        for y in 0..h {
            let row: usize = y * w;
            for x in 0..w {
                let idx: usize = row + x;
                let m: f32 = mask[idx];
                if m > 0.0 {
                    blend_idx.push(idx);
                    if m > 0.05 {
                        active_xy.push((x as u32, y as u32));
                    }
                }
            }
        }
    }
    (active_xy, blend_idx)
}

/// Returns a sanitized starless passthrough and zero stars-only image when no stars are detected.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Source pixel slice.
/// - `u32` - Image width.
/// - `u32` - Image height.
///
/// # Returns
///
/// - `(Rgba32FImage, Rgba32FImage)` - Sanitized `(starless, stars_only)` pair.
fn passthrough_starless(
    src_pixels: &[[f32; 4]],
    width: u32,
    height: u32,
) -> (Rgba32FImage, Rgba32FImage) {
    let count: usize = width as usize * height as usize;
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
    (starless, stars_only)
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
    let chunk: usize = (count / 32).clamp(2048, 16_384);
    let strength_f64: f64 = f64::from(strength);
    let max_f32: f64 = f64::from(f32::MAX);
    dst_px
        .par_chunks_mut(chunk)
        .enumerate()
        .for_each(|(ci, dst_blk): (usize, &mut [[f32; 4]])| {
            let start: usize = ci * chunk;
            let len: usize = dst_blk.len();
            let base_blk: &[[f32; 4]] = &base_px[start..start + len];
            let star_blk: &[[f32; 4]] = &star_px[start..start + len];
            for i in 0..len {
                let a_px: [f32; 4] = base_blk[i];
                let b_px: [f32; 4] = star_blk[i];
                let a_ok: bool = a_px[0].is_finite()
                    && a_px[1].is_finite()
                    && a_px[2].is_finite()
                    && a_px[3].is_finite();
                if !a_ok {
                    dst_blk[i] = [0.0; 4];
                    continue;
                }
                if a_px[3] <= 0.0 || strength == 0.0 {
                    dst_blk[i] = a_px;
                    continue;
                }
                let mut out: [f32; 4] = [0.0, 0.0, 0.0, a_px[3]];
                for ch in 0..3 {
                    let a: f64 = f64::from(a_px[ch]);
                    let star_c: f64 = if b_px[ch].is_finite() {
                        f64::from(b_px[ch])
                    } else {
                        0.0
                    };
                    let s: f64 = (star_c * strength_f64).max(0.0);
                    let res: f64 = match mode {
                        StarRecomposeMode::LinearAdd => a + s,
                        StarRecomposeMode::Screen => {
                            let a_sdr: f64 = a.clamp(0.0, 1.0);
                            let s_sdr: f64 = s.clamp(0.0, 1.0);
                            let a_hdr: f64 = (a - 1.0).max(0.0);
                            let s_hdr: f64 = (s - 1.0).max(0.0);
                            (a_sdr + s_sdr - a_sdr * s_sdr) + a_hdr + s_hdr
                        }
                        StarRecomposeMode::Unscreen => a + s / (1.0 + a.max(0.0)),
                    };
                    out[ch] = res.clamp(-max_f32, max_f32) as f32;
                }
                dst_blk[i] = out;
            }
        });
    Ok(output)
}

/// Expands star mask halos adaptively around detected star peaks by local sky-subtracted profile probing.
///
/// # Arguments
///
/// - `&[f32]` - Full-resolution luminance plane (`NaN` for invalid pixels).
/// - `&[(f32, f32)]` - Detected star `(x, y)` peak centers.
/// - `&mut [f32]` - Continuous `[0, 1]` star mask expanded in place.
/// - `(usize, usize)` - Full-resolution `(width, height)`.
/// - `usize` - Morphological halo dilation radius in pixels.
/// - `usize` - Requested multiscale depth controlling maximum wing reach.
fn expand_star_wings_local(
    luma: &[f32],
    peaks: &[(f32, f32)],
    mask: &mut [f32],
    dims: (usize, usize),
    dilation: usize,
    scales: usize,
) {
    let (width, height): (usize, usize) = dims;
    let base_radius: f32 = (2.0 + dilation as f32).clamp(1.0, 12.0);
    let max_rad: i32 = (dilation as i32 * 2 + scales as i32 + 2).min(14);
    let ring_r: i32 = (max_rad + 2).min(16);
    let w_i32: i32 = width as i32;
    let h_i32: i32 = height as i32;
    let mut ring_vals: [f32; 16] = [0.0; 16];
    let ring_offsets: [(i32, i32); 16] = [
        (ring_r, 0),
        (-ring_r, 0),
        (0, ring_r),
        (0, -ring_r),
        (ring_r, ring_r / 2),
        (-ring_r, ring_r / 2),
        (ring_r, -ring_r / 2),
        (-ring_r, -ring_r / 2),
        (ring_r / 2, ring_r),
        (-ring_r / 2, ring_r),
        (ring_r / 2, -ring_r),
        (-ring_r / 2, -ring_r),
        (ring_r, ring_r),
        (-ring_r, ring_r),
        (ring_r, -ring_r),
        (-ring_r, -ring_r),
    ];
    for &(px_f, py_f) in peaks {
        let x: i32 = (px_f.floor() as i32).clamp(0, w_i32 - 1);
        let y: i32 = (py_f.floor() as i32).clamp(0, h_i32 - 1);
        let peak_v: f32 = luma[y as usize * width + x as usize];
        if !peak_v.is_finite() {
            continue;
        }
        let mut rn: usize = 0;
        for &(dx, dy) in &ring_offsets {
            let nx: i32 = (x + dx).clamp(0, w_i32 - 1);
            let ny: i32 = (y + dy).clamp(0, h_i32 - 1);
            let v: f32 = luma[ny as usize * width + nx as usize];
            if v.is_finite() {
                ring_vals[rn] = v;
                rn += 1;
            }
        }
        if rn == 0 {
            continue;
        }
        let mid: usize = rn / 2;
        ring_vals[..rn].select_nth_unstable_by(mid, f32::total_cmp);
        let local_bg: f32 = ring_vals[mid];
        let peak_ex: f32 = peak_v - local_bg;
        if peak_ex <= 1.0e-5 {
            continue;
        }
        let wing_thr: f32 = peak_ex * 0.03;
        let mut wing_r: f32 = base_radius;
        for r in 2..=max_rad {
            let mut active: usize = 0;
            for (dx, dy) in [(r, 0), (-r, 0), (0, r), (0, -r)] {
                let nx: i32 = x + dx;
                let ny: i32 = y + dy;
                if nx >= 0 && ny >= 0 && nx < w_i32 && ny < h_i32 {
                    let v: f32 = luma[ny as usize * width + nx as usize];
                    if v.is_finite() && v - local_bg > wing_thr {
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
        if wing_r <= base_radius {
            continue;
        }
        let feather: f32 = 2.5;
        let outer: i32 = (wing_r + feather).ceil() as i32;
        let y0: i32 = (y - outer).max(0);
        let y1: i32 = (y + outer).min(h_i32 - 1);
        let x0: i32 = (x - outer).max(0);
        let x1: i32 = (x + outer).min(w_i32 - 1);
        for py in y0..=y1 {
            let p_row: usize = py as usize * width;
            for px in x0..=x1 {
                let dist: f32 = ((px - x) as f32).hypot((py - y) as f32);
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

/// Initializes active masked pixels in place directly inside the starless RGBA buffer.
///
/// # Arguments
///
/// - `&mut [[f32; 4]]` - Starless RGBA buffer seeded in place at active masked coordinates.
/// - `&[f32]` - Continuous star mask in `[0, 1]`.
/// - `&[(u32, u32)]` - Sparse list of active masked `(x, y)` coordinates.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `usize` - Search radius for unmasked boundary samples.
fn seed_active_in_place(
    rgba: &mut [[f32; 4]],
    mask: &[f32],
    active_xy: &[(u32, u32)],
    width: usize,
    height: usize,
    radius: usize,
) {
    let max_r: i32 = (radius as i32 * 2).clamp(4, 16);
    let w_i32: i32 = width as i32;
    let h_i32: i32 = height as i32;
    let seeded: Vec<[f32; 3]> = active_xy
        .par_iter()
        .with_min_len(1024)
        .map(|&(xu, yu): &(u32, u32)| {
            let x: i32 = xu as i32;
            let y: i32 = yu as i32;
            let idx: usize = yu as usize * width + xu as usize;
            let mut sum: [f32; 3] = [0.0; 3];
            let mut w_sum: f32 = 0.0;
            for r in 1..=max_r {
                let diag_w: f32 = 1.0 / (r as f32 * SQRT_2);
                let axis_w: f32 = 1.0 / r as f32;
                for (dx, dy, w_val) in [
                    (r, 0, axis_w),
                    (-r, 0, axis_w),
                    (0, r, axis_w),
                    (0, -r, axis_w),
                    (r, r, diag_w),
                    (-r, r, diag_w),
                    (r, -r, diag_w),
                    (-r, -r, diag_w),
                ] {
                    let nx: i32 = x + dx;
                    let ny: i32 = y + dy;
                    if nx >= 0 && ny >= 0 && nx < w_i32 && ny < h_i32 {
                        let n_idx: usize = ny as usize * width + nx as usize;
                        if mask[n_idx] <= 0.05 {
                            let s: [f32; 4] = rgba[n_idx];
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
                let inv: f32 = 1.0 / w_sum;
                [sum[0] * inv, sum[1] * inv, sum[2] * inv]
            } else {
                [rgba[idx][0], rgba[idx][1], rgba[idx][2]]
            }
        })
        .collect();
    for (&(xu, yu), &val) in active_xy.iter().zip(seeded.iter()) {
        let idx: usize = yu as usize * width + xu as usize;
        rgba[idx][0] = val[0];
        rgba[idx][1] = val[1];
        rgba[idx][2] = val[2];
    }
}

/// Runs in-place Red-Black SOR harmonic diffusion strictly over active masked coordinates.
///
/// # Arguments
///
/// - `&mut [[f32; 4]]` - Starless RGBA buffer updated in place at active masked coordinates.
/// - `&[(u32, u32)]` - Sparse list of active masked `(x, y)` coordinates.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `usize` - Number of Red-Black SOR iterations.
fn diffuse_red_black_sor(
    rgba: &mut [[f32; 4]],
    active_xy: &[(u32, u32)],
    width: usize,
    height: usize,
    passes: usize,
) {
    let last_x: usize = width - 1;
    let last_y: usize = height - 1;
    let mut red: Vec<(usize, usize, usize, usize, usize)> =
        Vec::with_capacity(active_xy.len() / 2 + 1);
    let mut black: Vec<(usize, usize, usize, usize, usize)> =
        Vec::with_capacity(active_xy.len() / 2 + 1);
    for &(xu, yu) in active_xy {
        let x: usize = xu as usize;
        let y: usize = yu as usize;
        let y0: usize = y * width;
        let idx: usize = y0 + x;
        let n_i: usize = y.saturating_sub(1) * width + x;
        let s_i: usize = (y + 1).min(last_y) * width + x;
        let w_i: usize = y0 + x.saturating_sub(1);
        let e_i: usize = y0 + (x + 1).min(last_x);
        if (x + y).is_multiple_of(2) {
            red.push((idx, n_i, s_i, w_i, e_i));
        } else {
            black.push((idx, n_i, s_i, w_i, e_i));
        }
    }
    let omega: f32 = 1.35;
    let inv_omega: f32 = 1.0 - omega;
    let w_avg: f32 = 0.25 * omega;
    for _ in 0..passes {
        for &(idx, n_i, s_i, w_i, e_i) in &red {
            let cur: [f32; 4] = rgba[idx];
            let n: [f32; 4] = rgba[n_i];
            let s: [f32; 4] = rgba[s_i];
            let w_p: [f32; 4] = rgba[w_i];
            let e_p: [f32; 4] = rgba[e_i];
            rgba[idx][0] = (inv_omega * cur[0] + w_avg * (n[0] + s[0] + w_p[0] + e_p[0])).max(0.0);
            rgba[idx][1] = (inv_omega * cur[1] + w_avg * (n[1] + s[1] + w_p[1] + e_p[1])).max(0.0);
            rgba[idx][2] = (inv_omega * cur[2] + w_avg * (n[2] + s[2] + w_p[2] + e_p[2])).max(0.0);
        }
        for &(idx, n_i, s_i, w_i, e_i) in &black {
            let cur: [f32; 4] = rgba[idx];
            let n: [f32; 4] = rgba[n_i];
            let s: [f32; 4] = rgba[s_i];
            let w_p: [f32; 4] = rgba[w_i];
            let e_p: [f32; 4] = rgba[e_i];
            rgba[idx][0] = (inv_omega * cur[0] + w_avg * (n[0] + s[0] + w_p[0] + e_p[0])).max(0.0);
            rgba[idx][1] = (inv_omega * cur[1] + w_avg * (n[1] + s[1] + w_p[1] + e_p[1])).max(0.0);
            rgba[idx][2] = (inv_omega * cur[2] + w_avg * (n[2] + s[2] + w_p[2] + e_p[2])).max(0.0);
        }
    }
}
