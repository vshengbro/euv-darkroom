use super::*;

/// Estimates an empirical elliptical Moffat PSF from isolated field stars.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear straight-alpha input starfield image.
/// - `f32` - Star detection threshold in sky noise sigmas, in `2.0..=12.0`.
///
/// # Returns
///
/// - `Result<MoffatPsf, String>` - Fitted elliptical Moffat parameters and unit-sum 2D kernel.
pub(crate) fn estimate_moffat_psf(image: &Rgba32FImage, sigma: f32) -> Result<MoffatPsf, String> {
    if !sigma.is_finite() || !(2.0..=12.0).contains(&sigma) {
        return Err(String::from(PSF_SIGMA_ERROR));
    }
    let (width, height): (u32, u32) = image.dimensions();
    if width < 15 || height < 15 {
        return Err(String::from(PSF_SMALL_ERROR));
    }
    let report: StarFieldReport = masters::measure_stars(image, sigma)?;
    let detected: &[StarMetric] = report.get_stars();
    if detected.is_empty() {
        return Err(String::from(PSF_NO_STARS_ERROR));
    }
    let w: usize = width as usize;
    let h: usize = height as usize;
    let count: usize = w * h;
    let src: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..count];
    let luma: Vec<f64> = src
        .par_iter()
        .map(|p: &[f32; 4]| {
            if p[3] > 0.0 && p[0].is_finite() && p[1].is_finite() && p[2].is_finite() {
                (f64::from(p[0]) * 0.2126 + f64::from(p[1]) * 0.7152 + f64::from(p[2]) * 0.0722)
                    .max(0.0)
            } else {
                f64::NAN
            }
        })
        .collect();
    let margin: f32 = STAMP_RAD as f32 + 2.0;
    let max_x: f32 = width as f32 - margin;
    let max_y: f32 = height as f32 - margin;
    let mut in_bounds: Vec<&StarMetric> = Vec::new();
    for star in detected {
        let sx: f32 = star.get_x();
        let sy: f32 = star.get_y();
        let valid_x: bool = sx >= margin && sx <= max_x;
        let valid_y: bool = sy >= margin && sy <= max_y;
        if valid_x && valid_y {
            in_bounds.push(star);
        }
    }
    if in_bounds.is_empty() {
        return Err(String::from(PSF_NO_STARS_ERROR));
    }
    let mut selected: Vec<&StarMetric> = Vec::with_capacity(MAX_PSF_STARS);
    for &cand in &in_bounds {
        let too_close: bool = selected.iter().any(|other: &&StarMetric| {
            (cand.get_x() - other.get_x()).hypot(cand.get_y() - other.get_y()) < ISOLATION_DIST
        });
        if !too_close {
            selected.push(cand);
            if selected.len() >= MAX_PSF_STARS {
                break;
            }
        }
    }
    if selected.is_empty() {
        selected.extend(in_bounds.into_iter().take(MAX_PSF_STARS));
    }
    let mut stamps: Vec<[f64; STAMP_LEN]> = Vec::with_capacity(selected.len());
    for star in &selected {
        if let Some(stamp) = extract_star_stamp(&luma, (w, h), star.get_x(), star.get_y()) {
            stamps.push(stamp);
        }
    }
    if stamps.is_empty() {
        return Err(String::from(PSF_NO_STARS_ERROR));
    }
    let stars_used: usize = stamps.len();
    let mut emp: [f64; STAMP_LEN] = [0.0; STAMP_LEN];
    let mut scratch: Vec<f64> = Vec::with_capacity(stars_used);
    for i in 0..STAMP_LEN {
        scratch.clear();
        for s in &stamps {
            scratch.push(s[i]);
        }
        emp[i] = combine::median(&mut scratch);
    }
    let (axis_ratio, position_angle): (f64, f64) = estimate_ellipse(&emp);
    let (alpha, beta): (f64, f64) = fit_moffat_params(&emp, axis_ratio, position_angle);
    let fwhm: f64 = 2.0 * alpha * (2.0_f64.powf(1.0 / beta) - 1.0).sqrt();
    let rad: usize = (fwhm * 2.2).ceil().clamp(3.0, 9.0) as usize;
    let kernel_size: usize = rad * 2 + 1;
    let kernel: Vec<f32> = build_moffat_kernel(
        kernel_size,
        alpha as f32,
        beta as f32,
        axis_ratio as f32,
        position_angle as f32,
    );
    Ok(MoffatPsf {
        alpha: alpha as f32,
        beta: beta as f32,
        fwhm: fwhm as f32,
        axis_ratio: axis_ratio as f32,
        position_angle: position_angle as f32,
        stars_used,
        kernel_size,
        kernel,
    })
}

/// Sharpens optical blur via TV or wavelet-regularized Richardson-Lucy deconvolution with deringing.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear straight-alpha input image.
/// - `&DeconvolveRegularizedOptions` - PSF, regularization penalty, iterations and deringing settings.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Regularized deconvolved image or validation error.
pub(crate) fn deconvolve_rl_regularized(
    image: &Rgba32FImage,
    options: &DeconvolveRegularizedOptions,
) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = image.dimensions();
    if width == 0 || height == 0 {
        return Err(String::from(PSF_EMPTY_ERROR));
    }
    let sigma: f32 = options.get_psf_sigma();
    if !sigma.is_finite() || !(0.4..=6.0).contains(&sigma) {
        return Err(String::from(DECONV_SIGMA_ERROR));
    }
    let iterations: u32 = options.get_iterations();
    if !(1..=50).contains(&iterations) {
        return Err(String::from(DECONV_ITERS_ERROR));
    }
    let reg_weight: f32 = options.get_regularization_weight();
    if !reg_weight.is_finite() || !(0.0..=1.0).contains(&reg_weight) {
        return Err(String::from(DECONV_REG_ERROR));
    }
    let dering_dark: f32 = options.get_deringing_dark();
    let dering_bright: f32 = options.get_deringing_bright();
    let dark_bad: bool = !dering_dark.is_finite() || !(0.0..=1.0).contains(&dering_dark);
    let bright_bad: bool = !dering_bright.is_finite() || !(0.0..=1.0).contains(&dering_bright);
    if dark_bad || bright_bad {
        return Err(String::from(DECONV_DERING_ERROR));
    }
    let (kernel, ksize): (Vec<f32>, usize) = resolve_kernel(image, options)?;
    let mut kernel_t: Vec<f32> = vec![0.0; ksize * ksize];
    for ky in 0..ksize {
        for kx in 0..ksize {
            kernel_t[(ksize - 1 - ky) * ksize + (ksize - 1 - kx)] = kernel[ky * ksize + kx];
        }
    }
    let w: usize = width as usize;
    let h: usize = height as usize;
    let count: usize = w * h;
    let src_pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..count];
    let mut output: Rgba32FImage = image.clone();
    let dst_pixels: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count];
    let strip: usize = (h / 16).clamp(8, 64);
    let chunk: usize = w * strip;
    if options.get_luma_only() {
        let obs: Vec<f32> = src_pixels
            .par_iter()
            .map(|p: &[f32; 4]| {
                if p[3] > 0.0 && p[0].is_finite() && p[1].is_finite() && p[2].is_finite() {
                    (p[0].max(0.0) * 0.2126 + p[1].max(0.0) * 0.7152 + p[2].max(0.0) * 0.0722)
                        .max(0.0)
                } else {
                    0.0
                }
            })
            .collect();
        let est: Vec<f32> =
            run_regularized_rl_plane(&obs, (w, h), (&kernel, &kernel_t, ksize), options);
        dst_pixels.par_chunks_mut(chunk).enumerate().for_each(
            |(ci, dst_chunk): (usize, &mut [[f32; 4]])| {
                let start: usize = ci * chunk;
                let len: usize = dst_chunk.len();
                let src_slice: &[[f32; 4]] = &src_pixels[start..start + len];
                let obs_slice: &[f32] = &obs[start..start + len];
                let est_slice: &[f32] = &est[start..start + len];
                for i in 0..len {
                    let src: [f32; 4] = src_slice[i];
                    let finite_src: bool = src[0].is_finite()
                        && src[1].is_finite()
                        && src[2].is_finite()
                        && src[3].is_finite();
                    if !finite_src {
                        dst_chunk[i] = [0.0; 4];
                        continue;
                    }
                    let orig_y: f32 = obs_slice[i];
                    if src[3] <= 0.0 || orig_y <= FLOOR_EPSILON {
                        continue;
                    }
                    let new_y: f32 = est_slice[i].max(0.0);
                    let src_rgb: [f32; 3] = [src[0].max(0.0), src[1].max(0.0), src[2].max(0.0)];
                    let lab: [f32; 3] = ColorMath::linear_to_oklab(src_rgb);
                    let ratio: f32 = (new_y / orig_y).clamp(0.0, 16.0).cbrt();
                    let chroma_scale: f32 = ratio.min(1.0);
                    let rgb: [f32; 3] = ColorMath::oklab_to_linear([
                        (lab[0] * ratio).max(0.0),
                        lab[1] * chroma_scale,
                        lab[2] * chroma_scale,
                    ]);
                    dst_chunk[i][0] = rgb[0].max(0.0);
                    dst_chunk[i][1] = rgb[1].max(0.0);
                    dst_chunk[i][2] = rgb[2].max(0.0);
                }
            },
        );
    } else {
        let channels: Vec<Vec<f32>> = (0..3_usize)
            .into_par_iter()
            .map(|ch: usize| {
                let obs: Vec<f32> = src_pixels
                    .iter()
                    .map(|p: &[f32; 4]| {
                        if p[3] > 0.0 && p[ch].is_finite() {
                            p[ch].max(0.0)
                        } else {
                            0.0
                        }
                    })
                    .collect();
                run_regularized_rl_plane(&obs, (w, h), (&kernel, &kernel_t, ksize), options)
            })
            .collect();
        dst_pixels.par_chunks_mut(chunk).enumerate().for_each(
            |(ci, dst_chunk): (usize, &mut [[f32; 4]])| {
                let start: usize = ci * chunk;
                let len: usize = dst_chunk.len();
                let src_slice: &[[f32; 4]] = &src_pixels[start..start + len];
                let r_slice: &[f32] = &channels[0][start..start + len];
                let g_slice: &[f32] = &channels[1][start..start + len];
                let b_slice: &[f32] = &channels[2][start..start + len];
                for i in 0..len {
                    let src: [f32; 4] = src_slice[i];
                    let rgb_bad: bool =
                        !(src[0].is_finite() && src[1].is_finite() && src[2].is_finite());
                    if !src[3].is_finite() {
                        dst_chunk[i] = [0.0; 4];
                    } else if src[3] > 0.0 {
                        dst_chunk[i][0] = r_slice[i].max(0.0);
                        dst_chunk[i][1] = g_slice[i].max(0.0);
                        dst_chunk[i][2] = b_slice[i].max(0.0);
                    } else if rgb_bad {
                        dst_chunk[i] = [0.0, 0.0, 0.0, src[3]];
                    }
                }
            },
        );
    }
    Ok(output)
}

/// Resolves the active 2D unit-sum PSF kernel from options, auto-estimation or Gaussian fallback.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Input image for automatic PSF estimation when needed.
/// - `&DeconvolveRegularizedOptions` - Regularized deconvolution configuration.
///
/// # Returns
///
/// - `Result<(Vec<f32>, usize), String>` - Normalized 2D kernel and odd side length.
fn resolve_kernel(
    image: &Rgba32FImage,
    options: &DeconvolveRegularizedOptions,
) -> Result<(Vec<f32>, usize), String> {
    if let Some(psf) = options.try_get_psf() {
        let ksize: usize = psf.get_kernel_size();
        let raw: &[f32] = psf.get_kernel();
        let size_bad: bool = ksize < 3 || ksize.is_multiple_of(2) || raw.len() != ksize * ksize;
        if size_bad {
            return Err(String::from(DECONV_KERNEL_ERROR));
        }
        let mut sum: f64 = 0.0;
        for &v in raw {
            if !v.is_finite() || v < 0.0 {
                return Err(String::from(DECONV_KERNEL_ERROR));
            }
            sum += f64::from(v);
        }
        if sum <= 1.0e-12 {
            return Err(String::from(DECONV_KERNEL_ERROR));
        }
        let inv: f64 = 1.0 / sum;
        let normalized: Vec<f32> = raw
            .iter()
            .map(|&v: &f32| (f64::from(v) * inv) as f32)
            .collect();
        return Ok((normalized, ksize));
    }
    if let Ok(auto_psf) = estimate_moffat_psf(image, 4.0) {
        let ksize: usize = auto_psf.get_kernel_size();
        return Ok((auto_psf.get_kernel().to_vec(), ksize));
    }
    let half: Vec<f32> = deconvolution::gaussian_half_kernel(options.get_psf_sigma());
    let rad: usize = half.len().saturating_sub(1);
    let ksize: usize = rad * 2 + 1;
    let mut k1d: Vec<f32> = vec![0.0; ksize];
    k1d[rad] = half[0];
    for i in 1..=rad {
        k1d[rad - i] = half[i];
        k1d[rad + i] = half[i];
    }
    let mut k2d: Vec<f32> = vec![0.0; ksize * ksize];
    let mut sum: f64 = 0.0;
    for ky in 0..ksize {
        for kx in 0..ksize {
            let v: f32 = k1d[ky] * k1d[kx];
            k2d[ky * ksize + kx] = v;
            sum += f64::from(v);
        }
    }
    let inv: f64 = 1.0 / sum.max(1.0e-12);
    for v in &mut k2d {
        *v = (f64::from(*v) * inv) as f32;
    }
    Ok((k2d, ksize))
}

/// Extracts one sky-subtracted, peak-normalized subpixel-centered star stamp.
///
/// # Arguments
///
/// - `&[f64]` - Image luminance plane.
/// - `(usize, usize)` - Image `(width, height)`.
/// - `f32` - Star horizontal centroid in pixel-edge coordinates.
/// - `f32` - Star vertical centroid in pixel-edge coordinates.
///
/// # Returns
///
/// - `Option<[f64; STAMP_LEN]>` - Normalized 15x15 star stamp or `None` if invalid.
fn extract_star_stamp(
    luma: &[f64],
    dims: (usize, usize),
    cx: f32,
    cy: f32,
) -> Option<[f64; STAMP_LEN]> {
    let (w, h): (usize, usize) = dims;
    let mut ring: Vec<f64> = Vec::with_capacity(64);
    let icx: i32 = cx.floor() as i32;
    let icy: i32 = cy.floor() as i32;
    for dy in -8_i32..=8 {
        let py: i32 = icy + dy;
        if py < 0 || py >= h as i32 {
            continue;
        }
        let row: usize = py as usize * w;
        for dx in -8_i32..=8 {
            let px: i32 = icx + dx;
            if px < 0 || px >= w as i32 {
                continue;
            }
            let r2: i32 = dx * dx + dy * dy;
            if (42..=72).contains(&r2) {
                let sample: f64 = luma[row + px as usize];
                if sample.is_finite() {
                    ring.push(sample);
                }
            }
        }
    }
    if ring.is_empty() {
        return None;
    }
    let local_sky: f64 = combine::median(&mut ring);
    let mut stamp: [f64; STAMP_LEN] = [0.0; STAMP_LEN];
    for sy in 0..STAMP_SIZE {
        let oy: f64 = (sy as i32 - STAMP_RAD) as f64;
        let py: f64 = f64::from(cy) + oy - 0.5;
        for sx in 0..STAMP_SIZE {
            let ox: f64 = (sx as i32 - STAMP_RAD) as f64;
            let px: f64 = f64::from(cx) + ox - 0.5;
            let val: f64 = sample_bilinear_f64(luma, w, h, px, py)?;
            stamp[sy * STAMP_SIZE + sx] = (val - local_sky).max(0.0);
        }
    }
    let center: f64 = stamp[STAMP_RAD as usize * STAMP_SIZE + STAMP_RAD as usize];
    if !center.is_finite() || center <= 1.0e-6 {
        return None;
    }
    let inv: f64 = 1.0 / center;
    for v in &mut stamp {
        *v *= inv;
    }
    Some(stamp)
}

/// Bilinearly samples a scalar luminance plane at floating-point pixel-center coordinates.
///
/// # Arguments
///
/// - `&[f64]` - Source luminance plane.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `f64` - Horizontal pixel-center coordinate.
/// - `f64` - Vertical pixel-center coordinate.
///
/// # Returns
///
/// - `Option<f64>` - Interpolated sample or `None` when out of bounds or non-finite.
fn sample_bilinear_f64(luma: &[f64], w: usize, h: usize, x: f64, y: f64) -> Option<f64> {
    if x < 0.0 || y < 0.0 {
        return None;
    }
    let x0: usize = x.floor() as usize;
    let y0: usize = y.floor() as usize;
    if x0 + 1 >= w || y0 + 1 >= h {
        return None;
    }
    let tx: f64 = x - x0 as f64;
    let ty: f64 = y - y0 as f64;
    let v00: f64 = luma[y0 * w + x0];
    let v10: f64 = luma[y0 * w + x0 + 1];
    let v01: f64 = luma[(y0 + 1) * w + x0];
    let v11: f64 = luma[(y0 + 1) * w + x0 + 1];
    let finite_a: bool = v00.is_finite() && v10.is_finite();
    let finite_b: bool = v01.is_finite() && v11.is_finite();
    if !finite_a || !finite_b {
        return None;
    }
    let top: f64 = v00 + (v10 - v00) * tx;
    let bot: f64 = v01 + (v11 - v01) * tx;
    Some(top + (bot - top) * ty)
}

/// Estimates minor-to-major axis ratio and position angle from isophote second moments.
///
/// # Arguments
///
/// - `&[f64; STAMP_LEN]` - Peak-normalized empirical 15x15 median star stamp.
///
/// # Returns
///
/// - `(f64, f64)` - Axis ratio in `0.2..=1.0` and major-axis orientation angle in radians.
fn estimate_ellipse(stamp: &[f64; STAMP_LEN]) -> (f64, f64) {
    let peak: f64 = stamp[STAMP_RAD as usize * STAMP_SIZE + STAMP_RAD as usize].max(1.0e-6);
    let iso: f64 = peak * 0.12;
    let mut sum_w: f64 = 0.0;
    let mut m_xx: f64 = 0.0;
    let mut m_yy: f64 = 0.0;
    let mut m_xy: f64 = 0.0;
    for sy in 0..STAMP_SIZE {
        let oy: f64 = (sy as i32 - STAMP_RAD) as f64;
        for sx in 0..STAMP_SIZE {
            let ox: f64 = (sx as i32 - STAMP_RAD) as f64;
            if ox * ox + oy * oy > 42.25 {
                continue;
            }
            let val: f64 = stamp[sy * STAMP_SIZE + sx];
            if val >= iso {
                sum_w += val;
                m_xx += val * ox * ox;
                m_yy += val * oy * oy;
                m_xy += val * ox * oy;
            }
        }
    }
    if sum_w <= 1.0e-12 {
        return (1.0, 0.0);
    }
    let vx: f64 = m_xx / sum_w;
    let vy: f64 = m_yy / sum_w;
    let vxy: f64 = m_xy / sum_w;
    let trace: f64 = vx + vy;
    let disc: f64 = ((vx - vy) * (vx - vy) + 4.0 * vxy * vxy).max(0.0).sqrt();
    let lam1: f64 = (trace + disc) * 0.5;
    let lam2: f64 = ((trace - disc) * 0.5).max(0.0);
    let axis_ratio: f64 = if lam1 > 1.0e-12 {
        (lam2 / lam1).sqrt().clamp(0.2, 1.0)
    } else {
        1.0
    };
    let pa: f64 = 0.5 * (2.0 * vxy).atan2(vx - vy);
    (axis_ratio, pa)
}

/// Fits Moffat `(alpha, beta)` parameters to an empirical stamp via grid search and refinement.
///
/// # Arguments
///
/// - `&[f64; STAMP_LEN]` - Empirical 15x15 median star stamp.
/// - `f64` - Estimated minor-to-major axis ratio.
/// - `f64` - Estimated major-axis orientation angle in radians.
///
/// # Returns
///
/// - `(f64, f64)` - Optimal `(alpha, beta)` parameters.
fn fit_moffat_params(stamp: &[f64; STAMP_LEN], axis_ratio: f64, pa: f64) -> (f64, f64) {
    let (sin_p, cos_p): (f64, f64) = pa.sin_cos();
    let inv_q2: f64 = 1.0 / (axis_ratio * axis_ratio);
    let mut r2_vals: Vec<(f64, f64, f64)> = Vec::with_capacity(STAMP_LEN);
    for sy in 0..STAMP_SIZE {
        let oy: f64 = (sy as i32 - STAMP_RAD) as f64;
        for sx in 0..STAMP_SIZE {
            let ox: f64 = (sx as i32 - STAMP_RAD) as f64;
            let u: f64 = cos_p * ox + sin_p * oy;
            let v: f64 = -sin_p * ox + cos_p * oy;
            let r2: f64 = u * u + v * v * inv_q2;
            if r2 <= 42.25 {
                let weight: f64 = 1.0 / (1.0 + 0.1 * r2.sqrt());
                r2_vals.push((r2, stamp[sy * STAMP_SIZE + sx], weight));
            }
        }
    }
    let mut best_alpha: f64 = 2.0;
    let mut best_beta: f64 = 3.0;
    let mut best_err: f64 = f64::INFINITY;
    for &beta in &BETA_GRID {
        let mut a_step: i32 = 2;
        while a_step <= 32 {
            let alpha: f64 = f64::from(a_step) * 0.25;
            let err: f64 = eval_moffat_sse(&r2_vals, alpha, beta);
            if err < best_err {
                best_err = err;
                best_alpha = alpha;
                best_beta = beta;
            }
            a_step += 1;
        }
    }
    for (da, db) in [(0.05_f64, 0.10_f64), (0.01_f64, 0.025_f64)] {
        let base_a: f64 = best_alpha;
        let base_b: f64 = best_beta;
        for ib in -5_i32..=5 {
            let beta: f64 = (base_b + f64::from(ib) * db).clamp(1.5, 6.0);
            for ia in -5_i32..=5 {
                let alpha: f64 = (base_a + f64::from(ia) * da).clamp(0.4, 10.0);
                let err: f64 = eval_moffat_sse(&r2_vals, alpha, beta);
                if err < best_err {
                    best_err = err;
                    best_alpha = alpha;
                    best_beta = beta;
                }
            }
        }
    }
    (best_alpha, best_beta)
}

/// Evaluates weighted Moffat profile residual sum of squares with optimal amplitude scaling.
///
/// # Arguments
///
/// - `&[(f64, f64, f64)]` - Sample tuples `(elliptical_r2, observed_value, weight)`.
/// - `f64` - Candidate Moffat `alpha`.
/// - `f64` - Candidate Moffat `beta`.
///
/// # Returns
///
/// - `f64` - Weighted sum of squared residuals.
fn eval_moffat_sse(samples: &[(f64, f64, f64)], alpha: f64, beta: f64) -> f64 {
    let inv_a2: f64 = 1.0 / (alpha * alpha);
    let mut num: f64 = 0.0;
    let mut den: f64 = 0.0;
    for &(r2, obs, w) in samples {
        let m: f64 = (1.0 + r2 * inv_a2).powf(-beta);
        num += w * obs * m;
        den += w * m * m;
    }
    let scale: f64 = if den > 1.0e-12 {
        (num / den).clamp(0.85, 1.15)
    } else {
        1.0
    };
    let mut sse: f64 = 0.0;
    for &(r2, obs, w) in samples {
        let m: f64 = scale * (1.0 + r2 * inv_a2).powf(-beta);
        let diff: f64 = obs - m;
        sse += w * diff * diff;
    }
    sse
}

/// Synthesizes a unit-sum odd square 2D elliptical Moffat kernel.
///
/// # Arguments
///
/// - `usize` - Odd side length of the square kernel.
/// - `f32` - Moffat core parameter `alpha`.
/// - `f32` - Moffat wing exponent `beta`.
/// - `f32` - Minor-to-major axis ratio.
/// - `f32` - Major-axis position angle in radians.
///
/// # Returns
///
/// - `Vec<f32>` - Unit-sum row-major 2D PSF kernel.
fn build_moffat_kernel(ksize: usize, alpha: f32, beta: f32, axis_ratio: f32, pa: f32) -> Vec<f32> {
    let rad: i32 = (ksize / 2) as i32;
    let (sin_p, cos_p): (f32, f32) = pa.sin_cos();
    let inv_a2: f32 = 1.0 / (alpha * alpha);
    let inv_q2: f32 = 1.0 / (axis_ratio * axis_ratio);
    let mut kernel: Vec<f32> = vec![0.0; ksize * ksize];
    let mut sum: f64 = 0.0;
    for ky in 0..ksize {
        let dy: f32 = (ky as i32 - rad) as f32;
        for kx in 0..ksize {
            let dx: f32 = (kx as i32 - rad) as f32;
            let u: f32 = cos_p * dx + sin_p * dy;
            let v: f32 = -sin_p * dx + cos_p * dy;
            let r2: f32 = u * u + v * v * inv_q2;
            let val: f32 = (1.0 + r2 * inv_a2).powf(-beta);
            kernel[ky * ksize + kx] = val;
            sum += f64::from(val);
        }
    }
    let inv: f64 = 1.0 / sum.max(1.0e-12);
    for v in &mut kernel {
        *v = (f64::from(*v) * inv) as f32;
    }
    kernel
}

/// Runs regularized Richardson-Lucy iterations with star-support deringing on one scalar plane.
///
/// # Arguments
///
/// - `&[f32]` - Observed non-negative scalar plane.
/// - `(usize, usize)` - Plane `(width, height)`.
/// - `(&[f32], &[f32], usize)` - Forward kernel, flipped adjoint kernel and odd kernel side length.
/// - `&DeconvolveRegularizedOptions` - Regularization and deringing settings.
///
/// # Returns
///
/// - `Vec<f32>` - Deconvolved scalar plane.
fn run_regularized_rl_plane(
    obs: &[f32],
    dims: (usize, usize),
    psf: (&[f32], &[f32], usize),
    options: &DeconvolveRegularizedOptions,
) -> Vec<f32> {
    let (w, h): (usize, usize) = dims;
    let (kernel, kernel_t, ksize): (&[f32], &[f32], usize) = psf;
    let count: usize = w * h;
    let mut est: Vec<f32> = obs.to_vec();
    let mut blurred: Vec<f32> = vec![0.0; count];
    let mut ratio: Vec<f32> = vec![0.0; count];
    let mut corr: Vec<f32> = vec![0.0; count];
    let (sky_bg, sky_noise): (f32, f32) = estimate_plane_sky(obs);
    let reg_weight: f32 = options.get_regularization_weight();
    let reg_mode: RlRegularization = options.get_regularization();
    let dering_dark: f32 = options.get_deringing_dark();
    let dering_bright: f32 = options.get_deringing_bright();
    let use_dering: bool = dering_dark > 0.0 || dering_bright > 0.0;
    let (local_min, local_max): (Vec<f32>, Vec<f32>) = if use_dering {
        local_bounds_3x3(obs, w, h)
    } else {
        (Vec::new(), Vec::new())
    };
    let ring_mask: Vec<f32> = if use_dering {
        build_star_ring_mask(obs, (w, h), (sky_bg, sky_noise), ksize / 2 + 2)
    } else {
        Vec::new()
    };
    let mut tv_div: Vec<f32> = if reg_mode == RlRegularization::TotalVariation && reg_weight > 0.0 {
        vec![0.0; count]
    } else {
        Vec::new()
    };
    let mut wav_res: Vec<f32> = if reg_mode == RlRegularization::Wavelet && reg_weight > 0.0 {
        vec![0.0; count]
    } else {
        Vec::new()
    };
    let mut wav_h: Vec<f32> = if !wav_res.is_empty() {
        vec![0.0; count]
    } else {
        Vec::new()
    };
    let mut wav_s1: Vec<f32> = if !wav_res.is_empty() {
        vec![0.0; count]
    } else {
        Vec::new()
    };
    let mut wav_s2: Vec<f32> = if !wav_res.is_empty() {
        vec![0.0; count]
    } else {
        Vec::new()
    };
    let tv_eps: f32 = (sky_noise * 0.5).max(1.0e-4);
    let tv_lambda: f32 = reg_weight * 0.45;
    let dark_sky_floor: f32 = (sky_bg - 0.5 * sky_noise).max(0.0);
    for _ in 0..options.get_iterations() {
        convolve_2d(&est, &mut blurred, (w, h), kernel, ksize);
        if reg_mode == RlRegularization::Wavelet && reg_weight > 0.0 {
            wavelet_regularized_ratio(
                obs,
                &blurred,
                &mut ratio,
                (&mut wav_res, &mut wav_h, &mut wav_s1, &mut wav_s2),
                (w, h),
                reg_weight,
            );
        } else {
            ratio
                .par_iter_mut()
                .zip(obs.par_iter())
                .zip(blurred.par_iter())
                .for_each(|((r, &o), &b): ((&mut f32, &f32), &f32)| {
                    *r = if b > FLOOR_EPSILON {
                        (o / b).clamp(0.0, 10.0)
                    } else {
                        1.0
                    };
                });
        }
        convolve_2d(&ratio, &mut corr, (w, h), kernel_t, ksize);
        if reg_mode == RlRegularization::TotalVariation && reg_weight > 0.0 {
            compute_tv_divergence(&est, &mut tv_div, w, h, tv_eps);
        }
        est.par_iter_mut()
            .enumerate()
            .for_each(|(i, slot): (usize, &mut f32)| {
                let mut next: f32 = (*slot * corr[i]).max(0.0);
                if !tv_div.is_empty() {
                    let denom: f32 = (1.0 - tv_lambda * tv_div[i]).clamp(0.55, 2.0);
                    next /= denom;
                }
                if use_dering {
                    if dering_dark > 0.0 {
                        let floor: f32 = local_min[i].max(ring_mask[i] * dark_sky_floor);
                        if next < floor {
                            next += dering_dark * (floor - next);
                        }
                    }
                    if dering_bright > 0.0 {
                        let cap: f32 = local_max[i] * (1.0 + 1.8 * (1.0 - dering_bright * 0.5));
                        if next > cap {
                            next = cap + (next - cap) * (1.0 - dering_bright);
                        }
                    }
                }
                *slot = next.max(0.0);
            });
    }
    est
}

/// Convolves a scalar plane with an arbitrary odd square 2D kernel in parallel strips.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane.
/// - `&mut [f32]` - Output convolved plane.
/// - `(usize, usize)` - Plane `(width, height)`.
/// - `&[f32]` - Row-major 2D kernel of length `ksize * ksize`.
/// - `usize` - Odd kernel side length.
fn convolve_2d(src: &[f32], dst: &mut [f32], dims: (usize, usize), kernel: &[f32], ksize: usize) {
    let (w, h): (usize, usize) = dims;
    let rad: usize = ksize / 2;
    let w_i32: i32 = w as i32;
    let h_i32: i32 = h as i32;
    let rad_i32: i32 = rad as i32;
    let strip: usize = (h / 16).clamp(8, 64);
    let inner_start: usize = rad.min(w);
    let inner_end: usize = w.saturating_sub(rad).max(inner_start);
    dst.par_chunks_mut(w * strip).enumerate().for_each_init(
        || vec![0_usize; ksize],
        |src_rows: &mut Vec<usize>, (si, block): (usize, &mut [f32])| {
            let y_base: usize = si * strip;
            let rows_in_blk: usize = block.len() / w;
            for ry in 0..rows_in_blk {
                let y: usize = y_base + ry;
                let out_row: &mut [f32] = &mut block[ry * w..(ry + 1) * w];
                for (ky, slot) in src_rows.iter_mut().enumerate().take(ksize) {
                    let sy: usize = (y as i32 + ky as i32 - rad_i32).clamp(0, h_i32 - 1) as usize;
                    *slot = sy * w;
                }
                for (x, slot) in out_row.iter_mut().enumerate().take(inner_start) {
                    let mut acc: f32 = 0.0;
                    for (ky, &row_off) in src_rows.iter().enumerate().take(ksize) {
                        let s_row: &[f32] = &src[row_off..row_off + w];
                        let k_row: &[f32] = &kernel[ky * ksize..(ky + 1) * ksize];
                        for (kx, &kw) in k_row.iter().enumerate() {
                            let sx: usize =
                                (x as i32 + kx as i32 - rad_i32).clamp(0, w_i32 - 1) as usize;
                            acc += s_row[sx] * kw;
                        }
                    }
                    *slot = acc;
                }
                if inner_start < inner_end {
                    out_row[inner_start..inner_end].fill(0.0);
                    for (ky, &row_off) in src_rows.iter().enumerate().take(ksize) {
                        let s_row: &[f32] = &src[row_off..row_off + w];
                        let k_row: &[f32] = &kernel[ky * ksize..(ky + 1) * ksize];
                        for (kx, &kw) in k_row.iter().enumerate() {
                            let src_slice: &[f32] =
                                &s_row[inner_start + kx - rad..inner_end + kx - rad];
                            let dst_slice: &mut [f32] = &mut out_row[inner_start..inner_end];
                            for i in 0..dst_slice.len() {
                                dst_slice[i] += src_slice[i] * kw;
                            }
                        }
                    }
                }
                for (x, slot) in out_row.iter_mut().enumerate().skip(inner_end) {
                    let mut acc: f32 = 0.0;
                    for (ky, &row_off) in src_rows.iter().enumerate().take(ksize) {
                        let s_row: &[f32] = &src[row_off..row_off + w];
                        let k_row: &[f32] = &kernel[ky * ksize..(ky + 1) * ksize];
                        for (kx, &kw) in k_row.iter().enumerate() {
                            let sx: usize =
                                (x as i32 + kx as i32 - rad_i32).clamp(0, w_i32 - 1) as usize;
                            acc += s_row[sx] * kw;
                        }
                    }
                    *slot = acc;
                }
            }
        },
    );
}

/// Computes normalized Total Variation divergence `div(grad u / |grad u|_eps)` in parallel.
///
/// # Arguments
///
/// - `&[f32]` - Current RL estimate plane.
/// - `&mut [f32]` - Output divergence plane.
/// - `usize` - Plane width.
/// - `usize` - Plane height.
/// - `f32` - Smoothing epsilon preventing zero-gradient singularities.
fn compute_tv_divergence(src: &[f32], div: &mut [f32], w: usize, h: usize, eps: f32) {
    let eps2: f32 = eps * eps;
    let last_x: usize = w - 1;
    let last_y: usize = h - 1;
    let count: usize = w * h;
    let mut px: Vec<f32> = vec![0.0; count];
    let mut py: Vec<f32> = vec![0.0; count];
    px.par_chunks_mut(w)
        .zip(py.par_chunks_mut(w))
        .enumerate()
        .for_each(|(y, (rx, ry)): (usize, (&mut [f32], &mut [f32]))| {
            let row: &[f32] = &src[y * w..(y + 1) * w];
            let next_row: &[f32] = &src[(y + 1).min(last_y) * w..][..w];
            for x in 0..w {
                let c: f32 = row[x];
                let dx: f32 = row[(x + 1).min(last_x)] - c;
                let dy: f32 = next_row[x] - c;
                let inv_norm: f32 = 1.0 / (dx * dx + dy * dy + eps2).sqrt();
                rx[x] = dx * inv_norm;
                ry[x] = dy * inv_norm;
            }
        });
    div.par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [f32])| {
            let px_row: &[f32] = &px[y * w..(y + 1) * w];
            let py_row: &[f32] = &py[y * w..(y + 1) * w];
            let py_prev: &[f32] = &py[y.saturating_sub(1) * w..][..w];
            for x in 0..w {
                let div_x: f32 = if x == 0 {
                    px_row[0]
                } else if x == last_x {
                    -px_row[x - 1]
                } else {
                    px_row[x] - px_row[x - 1]
                };
                let div_y: f32 = if y == 0 {
                    py_row[x]
                } else if y == last_y {
                    -py_prev[x]
                } else {
                    py_row[x] - py_prev[x]
                };
                out_row[x] = div_x + div_y;
            }
        });
}

/// Computes Starck-Murtagh two-scale B3 wavelet-thresholded RL ratio plane.
///
/// # Arguments
///
/// - `&[f32]` - Observed image plane.
/// - `&[f32]` - Forward-convolved estimate plane.
/// - `&mut [f32]` - Output regularized RL ratio plane.
/// - `(&mut [f32], &mut [f32], &mut [f32], &mut [f32])` - Reusable residual, horizontal, scale-1 and scale-2 scratch buffers.
/// - `(usize, usize)` - Plane `(width, height)`.
/// - `f32` - Regularization weight in `0.0..=1.0`.
fn wavelet_regularized_ratio(
    obs: &[f32],
    blurred: &[f32],
    ratio: &mut [f32],
    scratch: (&mut [f32], &mut [f32], &mut [f32], &mut [f32]),
    dims: (usize, usize),
    reg_weight: f32,
) {
    let (res, horiz, s1, s2): (&mut [f32], &mut [f32], &mut [f32], &mut [f32]) = scratch;
    let (w, h): (usize, usize) = dims;
    res.par_iter_mut()
        .zip(obs.par_iter())
        .zip(blurred.par_iter())
        .for_each(|((d, &o), &b): ((&mut f32, &f32), &f32)| {
            *d = o - b;
        });
    b3_atrous_pass(res, horiz, s1, (w, h), 1);
    b3_atrous_pass(s1, horiz, s2, (w, h), 2);
    let mut w1_samples: Vec<f32> = Vec::with_capacity(SAMPLE_CAP);
    let mut w2_samples: Vec<f32> = Vec::with_capacity(SAMPLE_CAP);
    let step: usize = (res.len() / SAMPLE_CAP).max(1);
    let mut idx: usize = 0;
    while idx < res.len() {
        w1_samples.push(res[idx] - s1[idx]);
        w2_samples.push(s1[idx] - s2[idx]);
        idx += step;
    }
    let sigma1: f32 = robust_mad_f32(&mut w1_samples);
    let sigma2: f32 = robust_mad_f32(&mut w2_samples);
    let t1: f32 = reg_weight * 45.0 * sigma1;
    let t2: f32 = reg_weight * 25.0 * sigma2;
    ratio
        .par_iter_mut()
        .enumerate()
        .for_each(|(i, slot): (usize, &mut f32)| {
            let b: f32 = blurred[i];
            if b <= FLOOR_EPSILON {
                *slot = 1.0;
                return;
            }
            let w1: f32 = soft_thresh(res[i] - s1[i], t1);
            let w2: f32 = soft_thresh(s1[i] - s2[i], t2);
            let clean_obs: f32 = (b + w1 + w2 + s2[i]).max(0.0);
            *slot = (clean_obs / b).clamp(0.0, 10.0);
        });
}

/// Applies symmetric soft thresholding to one wavelet coefficient.
///
/// # Arguments
///
/// - `f32` - Raw wavelet coefficient.
/// - `f32` - Non-negative threshold magnitude.
///
/// # Returns
///
/// - `f32` - Thresholded wavelet coefficient.
fn soft_thresh(val: f32, thresh: f32) -> f32 {
    let mag: f32 = val.abs();
    if mag > thresh {
        val.signum() * (mag - thresh)
    } else {
        0.0
    }
}

/// Executes one separable B3 a-trous smoothing pass on a scalar plane.
///
/// # Arguments
///
/// - `&[f32]` - Input plane.
/// - `&mut [f32]` - Reusable horizontal scratch buffer.
/// - `&mut [f32]` - Smoothed destination plane.
/// - `(usize, usize)` - Plane `(width, height)`.
/// - `usize` - Tap dilation spacing.
fn b3_atrous_pass(
    src: &[f32],
    horiz: &mut [f32],
    dst: &mut [f32],
    dims: (usize, usize),
    dilation: usize,
) {
    let (w, h): (usize, usize) = dims;
    let d1: usize = dilation;
    let d2: usize = dilation * 2;
    let w_i32: i32 = w as i32;
    let h_i32: i32 = h as i32;
    let d_i32: i32 = dilation as i32;
    let left_end: usize = d2.min(w);
    let right_start: usize = w.saturating_sub(d2).max(left_end);
    horiz
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [f32])| {
            let row: &[f32] = &src[y * w..(y + 1) * w];
            for x in 0..left_end {
                let xi: i32 = x as i32;
                let m2: f32 = row[(xi - 2 * d_i32).clamp(0, w_i32 - 1) as usize];
                let m1: f32 = row[(xi - d_i32).clamp(0, w_i32 - 1) as usize];
                let p1: f32 = row[(xi + d_i32).clamp(0, w_i32 - 1) as usize];
                let p2: f32 = row[(xi + 2 * d_i32).clamp(0, w_i32 - 1) as usize];
                out_row[x] = B3_K0 * (m2 + p2) + B3_K1 * (m1 + p1) + B3_K2 * row[x];
            }
            for x in left_end..right_start {
                out_row[x] = B3_K0 * (row[x - d2] + row[x + d2])
                    + B3_K1 * (row[x - d1] + row[x + d1])
                    + B3_K2 * row[x];
            }
            for x in right_start..w {
                let xi: i32 = x as i32;
                let m2: f32 = row[(xi - 2 * d_i32).clamp(0, w_i32 - 1) as usize];
                let m1: f32 = row[(xi - d_i32).clamp(0, w_i32 - 1) as usize];
                let p1: f32 = row[(xi + d_i32).clamp(0, w_i32 - 1) as usize];
                let p2: f32 = row[(xi + 2 * d_i32).clamp(0, w_i32 - 1) as usize];
                out_row[x] = B3_K0 * (m2 + p2) + B3_K1 * (m1 + p1) + B3_K2 * row[x];
            }
        });
    dst.par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [f32])| {
            let yi: i32 = y as i32;
            let rm2: &[f32] = &horiz[(yi - 2 * d_i32).clamp(0, h_i32 - 1) as usize * w..][..w];
            let rm1: &[f32] = &horiz[(yi - d_i32).clamp(0, h_i32 - 1) as usize * w..][..w];
            let r0: &[f32] = &horiz[y * w..][..w];
            let rp1: &[f32] = &horiz[(yi + d_i32).clamp(0, h_i32 - 1) as usize * w..][..w];
            let rp2: &[f32] = &horiz[(yi + 2 * d_i32).clamp(0, h_i32 - 1) as usize * w..][..w];
            for x in 0..w {
                out_row[x] = B3_K0 * (rm2[x] + rp2[x]) + B3_K1 * (rm1[x] + rp1[x]) + B3_K2 * r0[x];
            }
        });
}

/// Estimates robust sky median and MAD sigma on a scalar plane.
///
/// # Arguments
///
/// - `&[f32]` - Scalar image plane.
///
/// # Returns
///
/// - `(f32, f32)` - Sky background median and robust noise standard deviation.
fn estimate_plane_sky(plane: &[f32]) -> (f32, f32) {
    if plane.is_empty() {
        return (0.0, 0.0);
    }
    let step: usize = (plane.len() / SAMPLE_CAP).max(1);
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
        return (0.0, 0.0);
    }
    let mid: usize = vals.len() / 2;
    vals.select_nth_unstable_by(mid, f32::total_cmp);
    let bg: f32 = vals[mid];
    for v in &mut vals {
        *v = (*v - bg).abs();
    }
    vals.select_nth_unstable_by(mid, f32::total_cmp);
    (bg, vals[mid] * MAD_TO_SIGMA)
}

/// Computes MAD-scaled standard deviation from a mutable sample buffer.
///
/// # Arguments
///
/// - `&mut [f32]` - Sample values partitioned in place.
///
/// # Returns
///
/// - `f32` - Robust MAD-scaled sigma.
fn robust_mad_f32(vals: &mut [f32]) -> f32 {
    if vals.is_empty() {
        return 0.0;
    }
    let mid: usize = vals.len() / 2;
    vals.select_nth_unstable_by(mid, f32::total_cmp);
    let med: f32 = vals[mid];
    for v in vals.iter_mut() {
        *v = (*v - med).abs();
    }
    vals.select_nth_unstable_by(mid, f32::total_cmp);
    vals[mid] * MAD_TO_SIGMA
}

/// Computes 3x3 neighborhood minimum and maximum bounds per pixel.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane.
/// - `usize` - Plane width.
/// - `usize` - Plane height.
///
/// # Returns
///
/// - `(Vec<f32>, Vec<f32>)` - Local 3x3 minimum and maximum planes.
fn local_bounds_3x3(src: &[f32], w: usize, h: usize) -> (Vec<f32>, Vec<f32>) {
    let mut mins: Vec<f32> = vec![0.0; w * h];
    let mut maxs: Vec<f32> = vec![0.0; w * h];
    let last_x: usize = w - 1;
    let last_y: usize = h - 1;
    mins.par_chunks_mut(w)
        .zip(maxs.par_chunks_mut(w))
        .enumerate()
        .for_each(|(y, (lo_row, hi_row)): (usize, (&mut [f32], &mut [f32]))| {
            let r0: &[f32] = &src[y.saturating_sub(1) * w..][..w];
            let r1: &[f32] = &src[y * w..][..w];
            let r2: &[f32] = &src[(y + 1).min(last_y) * w..][..w];
            for x in 0..w {
                let xm: usize = x.saturating_sub(1);
                let xp: usize = (x + 1).min(last_x);
                let lo: f32 = r0[xm]
                    .min(r0[x])
                    .min(r0[xp])
                    .min(r1[xm])
                    .min(r1[x])
                    .min(r1[xp])
                    .min(r2[xm])
                    .min(r2[x])
                    .min(r2[xp]);
                let hi: f32 = r0[xm]
                    .max(r0[x])
                    .max(r0[xp])
                    .max(r1[xm])
                    .max(r1[x])
                    .max(r1[xp])
                    .max(r2[xm])
                    .max(r2[x])
                    .max(r2[xp]);
                lo_row[x] = lo;
                hi_row[x] = hi;
            }
        });
    (mins, maxs)
}

/// Builds a dilated star-support halo mask around bright stellar sources.
///
/// # Arguments
///
/// - `&[f32]` - Observed scalar plane.
/// - `(usize, usize)` - Plane `(width, height)`.
/// - `(f32, f32)` - Global `(sky_bg, sky_noise)`.
/// - `usize` - Halo dilation radius in pixels.
///
/// # Returns
///
/// - `Vec<f32>` - `[0, 1]` halo protection weight map around bright stars.
fn build_star_ring_mask(
    obs: &[f32],
    dims: (usize, usize),
    sky: (f32, f32),
    radius: usize,
) -> Vec<f32> {
    let (w, h): (usize, usize) = dims;
    let (sky_bg, sky_noise): (f32, f32) = sky;
    let count: usize = w * h;
    let core_thresh: f32 = sky_bg + (sky_noise * 8.0).max(0.05);
    let mut seed: Vec<f32> = vec![0.0; count];
    for i in 0..count {
        if obs[i] > core_thresh {
            seed[i] = 1.0;
        }
    }
    let rad: usize = radius.clamp(2, 10);
    let mut horiz: Vec<f32> = vec![0.0; count];
    horiz
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [f32])| {
            let row: &[f32] = &seed[y * w..(y + 1) * w];
            for (x, slot) in out_row.iter_mut().enumerate() {
                let x0: usize = x.saturating_sub(rad);
                let x1: usize = (x + rad).min(w - 1);
                let mut m: f32 = 0.0;
                for &v in &row[x0..=x1] {
                    m = m.max(v);
                }
                *slot = m;
            }
        });
    let mut mask: Vec<f32> = vec![0.0; count];
    mask.par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [f32])| {
            let y0: usize = y.saturating_sub(rad);
            let y1: usize = (y + rad).min(h - 1);
            for (x, slot) in out_row.iter_mut().enumerate() {
                let mut m: f32 = 0.0;
                for py in y0..=y1 {
                    m = m.max(horiz[py * w + x]);
                }
                *slot = m;
            }
        });
    mask
}
