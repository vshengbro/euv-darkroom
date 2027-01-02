use super::*;

/// Applies Richardson-Lucy iterative PSF deconvolution with optional deringing.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear straight-alpha input image.
/// - `&DeconvolveOptions` - PSF sigma, iteration count, deringing strength and color mode.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Deconvolved image or validation error.
pub(crate) fn deconvolve_rl(
    image: &Rgba32FImage,
    options: &DeconvolveOptions,
) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = image.dimensions();
    if width == 0 || height == 0 {
        return Err(String::from(EMPTY_IMAGE_ERROR));
    }
    let sigma: f32 = options.get_psf_sigma();
    if !sigma.is_finite() || !(0.4..=6.0).contains(&sigma) {
        return Err(String::from(SIGMA_ERROR));
    }
    let iterations: u32 = options.get_iterations();
    if !(1..=50).contains(&iterations) {
        return Err(String::from(ITERS_ERROR));
    }
    let deringing: f32 = options.get_deringing();
    if !deringing.is_finite() || !(0.0..=1.0).contains(&deringing) {
        return Err(String::from(DERING_ERROR));
    }
    let half_kernel: Vec<f32> = gaussian_half_kernel(sigma);
    let w: usize = width as usize;
    let h: usize = height as usize;
    let count: usize = w * h;
    let src_pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..count];
    let mut output: Rgba32FImage = image.clone();
    let dst_pixels: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count];
    let mut obs: Vec<f32> = vec![0.0; count];
    let mut est: Vec<f32> = vec![0.0; count];
    let mut scratch: Vec<f32> = vec![0.0; count];
    let mut blurred: Vec<f32> = vec![0.0; count];
    if options.get_luma_only() {
        obs.par_iter_mut().zip(src_pixels.par_iter()).for_each(
            |(slot, p): (&mut f32, &[f32; 4])| {
                *slot = if p[3] > 0.0 && p[0].is_finite() && p[1].is_finite() && p[2].is_finite() {
                    (p[0].max(0.0) * 0.2126 + p[1].max(0.0) * 0.7152 + p[2].max(0.0) * 0.0722)
                        .max(0.0)
                } else {
                    0.0
                };
            },
        );
        run_rl_plane_in_place(
            &obs,
            &mut est,
            &mut scratch,
            &mut blurred,
            (w, h),
            &half_kernel,
            (iterations, deringing),
        );
        dst_pixels
            .par_iter_mut()
            .enumerate()
            .for_each(|(idx, dst): (usize, &mut [f32; 4])| {
                let src: [f32; 4] = src_pixels[idx];
                let orig_y: f32 = obs[idx];
                if src[3] <= 0.0 || orig_y <= FLOOR_EPSILON {
                    return;
                }
                let new_y: f32 = est[idx].max(0.0);
                let src_rgb: [f32; 3] = [src[0].max(0.0), src[1].max(0.0), src[2].max(0.0)];
                let lab: [f32; 3] = ColorMath::linear_to_oklab(src_rgb);
                let ratio: f32 = (new_y / orig_y).clamp(0.0, 16.0).cbrt();
                let chroma_scale: f32 = ratio.min(1.0);
                let rgb: [f32; 3] = ColorMath::oklab_to_linear([
                    (lab[0] * ratio).max(0.0),
                    lab[1] * chroma_scale,
                    lab[2] * chroma_scale,
                ]);
                dst[0] = rgb[0].max(0.0);
                dst[1] = rgb[1].max(0.0);
                dst[2] = rgb[2].max(0.0);
            });
    } else {
        for ch in 0..3 {
            obs.par_iter_mut().zip(src_pixels.par_iter()).for_each(
                |(slot, p): (&mut f32, &[f32; 4])| {
                    *slot = if p[3] > 0.0 && p[ch].is_finite() {
                        p[ch].max(0.0)
                    } else {
                        0.0
                    };
                },
            );
            run_rl_plane_in_place(
                &obs,
                &mut est,
                &mut scratch,
                &mut blurred,
                (w, h),
                &half_kernel,
                (iterations, deringing),
            );
            dst_pixels
                .par_iter_mut()
                .enumerate()
                .for_each(|(idx, dst): (usize, &mut [f32; 4])| {
                    if src_pixels[idx][3] > 0.0 {
                        dst[ch] = est[idx].max(0.0);
                    }
                });
        }
    }
    Ok(output)
}

/// Builds the nonnegative symmetric half of a normalized 1D Gaussian PSF kernel.
///
/// # Arguments
///
/// - `f32` - Standard deviation in pixels.
///
/// # Returns
///
/// - `Vec<f32>` - Half-kernel `[w0, w1, ..., wr]` where `w0 + 2 * sum(w1..=wr) == 1`.
fn gaussian_half_kernel(sigma: f32) -> Vec<f32> {
    let sigma64: f64 = f64::from(sigma);
    let radius: usize = (sigma64 * 3.0).ceil().clamp(1.0, 20.0) as usize;
    let denom: f64 = 2.0 * sigma64 * sigma64;
    let mut raw: Vec<f64> = Vec::with_capacity(radius + 1);
    let mut sum: f64 = 1.0;
    raw.push(1.0);
    for k in 1..=radius {
        let d: f64 = k as f64;
        let v: f64 = (-(d * d) / denom).exp();
        raw.push(v);
        sum += 2.0 * v;
    }
    raw.into_iter().map(|v: f64| (v / sum) as f32).collect()
}

/// Runs iterative Richardson-Lucy deconvolution into reusable plane buffers.
///
/// # Arguments
///
/// - `&[f32]` - Observed nonnegative scalar plane.
/// - `&mut [f32]` - Output estimate plane.
/// - `&mut [f32]` - Reusable horizontal convolution scratch buffer.
/// - `&mut [f32]` - Reusable vertical/ratio scratch buffer.
/// - `(usize, usize)` - Image `(width, height)`.
/// - `&[f32]` - Symmetric half-kernel `[w0, w1, ..., wr]`.
/// - `(u32, f32)` - `(iterations, deringing)` settings.
fn run_rl_plane_in_place(
    obs: &[f32],
    est: &mut [f32],
    scratch: &mut [f32],
    blurred: &mut [f32],
    dims: (usize, usize),
    half_kernel: &[f32],
    params: (u32, f32),
) {
    let (width, height): (usize, usize) = dims;
    let (iterations, deringing): (u32, f32) = params;
    est.par_iter_mut()
        .zip(obs.par_iter())
        .for_each(|(dst, src): (&mut f32, &f32)| {
            *dst = src.max(FLOOR_EPSILON);
        });
    for _ in 0..iterations {
        convolve_h_sym(est, scratch, width, half_kernel);
        convolve_v_ratio(scratch, obs, blurred, width, height, half_kernel);
        convolve_h_sym(blurred, scratch, width, half_kernel);
        convolve_v_mul_est(scratch, est, blurred, width, height, half_kernel);
    }
    if deringing > 0.0 {
        apply_deringing(obs, est, blurred, width, height, deringing);
        est.copy_from_slice(blurred);
    }
}

/// Performs symmetric interior-unclamped 1D horizontal Gaussian convolution.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane.
/// - `&mut [f32]` - Output horizontally convolved plane.
/// - `usize` - Row width in pixels.
/// - `&[f32]` - Symmetric half-kernel `[w0, w1, ..., wr]`.
fn convolve_h_sym(input: &[f32], output: &mut [f32], width: usize, half_kernel: &[f32]) {
    let radius: usize = half_kernel.len() - 1;
    let w0: f32 = half_kernel[0];
    let left_end: usize = radius.min(width);
    let right_start: usize = width.saturating_sub(radius).max(left_end);
    let last_x: usize = width - 1;
    output
        .par_chunks_mut(width)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [f32])| {
            let src_row: &[f32] = &input[y * width..(y + 1) * width];
            for (x, slot) in out_row.iter_mut().enumerate().take(left_end) {
                let mut sum: f32 = w0 * src_row[x];
                for (k, &wk) in half_kernel.iter().enumerate().skip(1) {
                    let xm: usize = x.saturating_sub(k);
                    let xp: usize = (x + k).min(last_x);
                    sum += wk * (src_row[xm] + src_row[xp]);
                }
                *slot = sum;
            }
            if left_end < right_start {
                let dst: &mut [f32] = &mut out_row[left_end..right_start];
                let center: &[f32] = &src_row[left_end..right_start];
                for (d, &c) in dst.iter_mut().zip(center.iter()) {
                    *d = w0 * c;
                }
                for (k, &wk) in half_kernel.iter().enumerate().skip(1) {
                    let left: &[f32] = &src_row[left_end - k..right_start - k];
                    let right: &[f32] = &src_row[left_end + k..right_start + k];
                    for i in 0..dst.len() {
                        dst[i] += wk * (left[i] + right[i]);
                    }
                }
            }
            for (x, slot) in out_row.iter_mut().enumerate().skip(right_start) {
                let mut sum: f32 = w0 * src_row[x];
                for (k, &wk) in half_kernel.iter().enumerate().skip(1) {
                    let xm: usize = x.saturating_sub(k);
                    let xp: usize = (x + k).min(last_x);
                    sum += wk * (src_row[xm] + src_row[xp]);
                }
                *slot = sum;
            }
        });
}

/// Performs cache-friendly vertical Gaussian convolution fused with the RL ratio step.
///
/// # Arguments
///
/// - `&[f32]` - Horizontally convolved estimate plane.
/// - `&[f32]` - Observed input plane.
/// - `&mut [f32]` - Output ratio plane `clamp(obs / blurred, 0, 20)`.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `&[f32]` - Symmetric half-kernel `[w0, w1, ..., wr]`.
fn convolve_v_ratio(
    horiz: &[f32],
    obs: &[f32],
    ratio: &mut [f32],
    width: usize,
    height: usize,
    half_kernel: &[f32],
) {
    let w0: f32 = half_kernel[0];
    let last_y: usize = height - 1;
    ratio
        .par_chunks_mut(width)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [f32])| {
            let base: usize = y * width;
            let r0: &[f32] = &horiz[base..base + width];
            for (d, &v) in out_row.iter_mut().zip(r0.iter()) {
                *d = w0 * v;
            }
            for (k, &wk) in half_kernel.iter().enumerate().skip(1) {
                let ym: usize = y.saturating_sub(k) * width;
                let yp: usize = (y + k).min(last_y) * width;
                let r_m: &[f32] = &horiz[ym..ym + width];
                let r_p: &[f32] = &horiz[yp..yp + width];
                for i in 0..width {
                    out_row[i] += wk * (r_m[i] + r_p[i]);
                }
            }
            let obs_row: &[f32] = &obs[base..base + width];
            for (slot, &o) in out_row.iter_mut().zip(obs_row.iter()) {
                let denom: f32 = slot.max(FLOOR_EPSILON);
                *slot = (o / denom).clamp(0.0, 20.0);
            }
        });
}

/// Performs cache-friendly vertical Gaussian convolution fused with RL estimate update.
///
/// # Arguments
///
/// - `&[f32]` - Horizontally convolved ratio plane.
/// - `&mut [f32]` - Estimate plane updated in place (`est *= corr`).
/// - `&mut [f32]` - Reusable row scratch buffer.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `&[f32]` - Symmetric half-kernel `[w0, w1, ..., wr]`.
fn convolve_v_mul_est(
    horiz: &[f32],
    est: &mut [f32],
    corr_scratch: &mut [f32],
    width: usize,
    height: usize,
    half_kernel: &[f32],
) {
    let w0: f32 = half_kernel[0];
    let last_y: usize = height - 1;
    est.par_chunks_mut(width)
        .zip(corr_scratch.par_chunks_mut(width))
        .enumerate()
        .for_each(
            |(y, (est_row, corr_row)): (usize, (&mut [f32], &mut [f32]))| {
                let base: usize = y * width;
                let r0: &[f32] = &horiz[base..base + width];
                for (d, &v) in corr_row.iter_mut().zip(r0.iter()) {
                    *d = w0 * v;
                }
                for (k, &wk) in half_kernel.iter().enumerate().skip(1) {
                    let ym: usize = y.saturating_sub(k) * width;
                    let yp: usize = (y + k).min(last_y) * width;
                    let r_m: &[f32] = &horiz[ym..ym + width];
                    let r_p: &[f32] = &horiz[yp..yp + width];
                    for i in 0..width {
                        corr_row[i] += wk * (r_m[i] + r_p[i]);
                    }
                }
                for (slot, &c) in est_row.iter_mut().zip(corr_row.iter()) {
                    *slot = (*slot * c).max(0.0);
                }
            },
        );
}

/// Applies local 3x3 range deringing damping into a reusable output buffer.
///
/// # Arguments
///
/// - `&[f32]` - Observed input plane.
/// - `&[f32]` - Deconvolved estimate plane.
/// - `&mut [f32]` - Damped output plane.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `f32` - Deringing blend factor in `0..=1`.
fn apply_deringing(
    obs: &[f32],
    est: &[f32],
    damped: &mut [f32],
    width: usize,
    height: usize,
    deringing: f32,
) {
    let inv: f32 = 1.0 - deringing;
    let last_y: usize = height - 1;
    let last_x: usize = width - 1;
    damped
        .par_chunks_mut(width)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [f32])| {
            let ym: usize = y.saturating_sub(1) * width;
            let y0: usize = y * width;
            let yp: usize = (y + 1).min(last_y) * width;
            let r_top: &[f32] = &obs[ym..ym + width];
            let r_mid: &[f32] = &obs[y0..y0 + width];
            let r_bot: &[f32] = &obs[yp..yp + width];
            let est_row: &[f32] = &est[y0..y0 + width];
            for (x, slot) in out_row.iter_mut().enumerate() {
                let xm: usize = x.saturating_sub(1);
                let xp: usize = (x + 1).min(last_x);
                let lo: f32 = r_top[xm]
                    .min(r_top[x])
                    .min(r_top[xp])
                    .min(r_mid[xm])
                    .min(r_mid[x])
                    .min(r_mid[xp])
                    .min(r_bot[xm])
                    .min(r_bot[x])
                    .min(r_bot[xp]);
                let hi: f32 = r_top[xm]
                    .max(r_top[x])
                    .max(r_top[xp])
                    .max(r_mid[xm])
                    .max(r_mid[x])
                    .max(r_mid[xp])
                    .max(r_bot[xm])
                    .max(r_bot[x])
                    .max(r_bot[xp]);
                let val: f32 = est_row[x];
                let clamped: f32 = val.clamp(lo * 0.9, hi * 1.15);
                *slot = val * inv + clamped * deringing;
            }
        });
}
