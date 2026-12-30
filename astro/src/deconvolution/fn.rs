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
    let kernel: Vec<f64> = gaussian_kernel(f64::from(sigma));
    let w: usize = width as usize;
    let h: usize = height as usize;
    let count: usize = w * h;
    let src_pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..count];
    let mut output: Rgba32FImage = image.clone();
    let dst_pixels: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count];
    if options.get_luma_only() {
        let obs: Vec<f64> = src_pixels
            .par_iter()
            .map(|p: &[f32; 4]| {
                if p[3] > 0.0 && p[0].is_finite() && p[1].is_finite() && p[2].is_finite() {
                    let y: f64 = f64::from(p[0].max(0.0)) * 0.2126
                        + f64::from(p[1].max(0.0)) * 0.7152
                        + f64::from(p[2].max(0.0)) * 0.0722;
                    y.max(0.0)
                } else {
                    0.0
                }
            })
            .collect();
        let deconvolved: Vec<f64> =
            run_rl_plane(&obs, w, h, &kernel, iterations, f64::from(deringing));
        dst_pixels
            .par_iter_mut()
            .enumerate()
            .for_each(|(idx, dst): (usize, &mut [f32; 4])| {
                let src: [f32; 4] = src_pixels[idx];
                let orig_y: f64 = obs[idx];
                if src[3] <= 0.0 || orig_y <= FLOOR_EPSILON {
                    return;
                }
                let new_y: f64 = deconvolved[idx].max(0.0);
                let src_rgb: [f32; 3] = [src[0].max(0.0), src[1].max(0.0), src[2].max(0.0)];
                let lab: [f32; 3] = ColorMath::linear_to_oklab(src_rgb);
                let ratio: f32 = ((new_y / orig_y).clamp(0.0, 16.0) as f32).cbrt();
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
            let obs: Vec<f64> = src_pixels
                .par_iter()
                .map(|p: &[f32; 4]| {
                    if p[3] > 0.0 && p[ch].is_finite() {
                        f64::from(p[ch].max(0.0))
                    } else {
                        0.0
                    }
                })
                .collect();
            let deconvolved: Vec<f64> =
                run_rl_plane(&obs, w, h, &kernel, iterations, f64::from(deringing));
            dst_pixels
                .par_iter_mut()
                .enumerate()
                .for_each(|(idx, dst): (usize, &mut [f32; 4])| {
                    if src_pixels[idx][3] > 0.0 {
                        dst[ch] = deconvolved[idx].max(0.0) as f32;
                    }
                });
        }
    }
    Ok(output)
}

/// Builds a normalized 1D symmetric Gaussian PSF kernel.
///
/// # Arguments
///
/// - `f64` - Standard deviation in pixels.
///
/// # Returns
///
/// - `Vec<f64>` - Normalized 1D kernel of odd length `2*r + 1`.
fn gaussian_kernel(sigma: f64) -> Vec<f64> {
    let radius: i32 = (sigma * 3.0).ceil().clamp(1.0, 20.0) as i32;
    let denom: f64 = 2.0 * sigma * sigma;
    let mut kernel: Vec<f64> = Vec::with_capacity((radius * 2 + 1) as usize);
    let mut sum: f64 = 0.0;
    for i in -radius..=radius {
        let d: f64 = f64::from(i);
        let v: f64 = (-(d * d) / denom).exp();
        kernel.push(v);
        sum += v;
    }
    for v in &mut kernel {
        *v /= sum;
    }
    kernel
}

/// Runs iterative Richardson-Lucy deconvolution on one nonnegative scalar plane.
///
/// # Arguments
///
/// - `&[f64]` - Observed blurred plane.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `&[f64]` - 1D symmetric Gaussian kernel.
/// - `u32` - Iteration count.
/// - `f64` - Deringing clamp blend in `0..=1`.
///
/// # Returns
///
/// - `Vec<f64>` - Deconvolved scalar plane.
fn run_rl_plane(
    obs: &[f64],
    width: usize,
    height: usize,
    kernel: &[f64],
    iterations: u32,
    deringing: f64,
) -> Vec<f64> {
    let count: usize = obs.len();
    let mut est: Vec<f64> = obs.iter().map(|v: &f64| v.max(FLOOR_EPSILON)).collect();
    let mut scratch: Vec<f64> = vec![0.0; count];
    let mut blurred: Vec<f64> = vec![0.0; count];
    let mut ratio: Vec<f64> = vec![0.0; count];
    let mut corr: Vec<f64> = vec![0.0; count];
    for _ in 0..iterations {
        convolve_separable(&est, &mut scratch, &mut blurred, width, height, kernel);
        ratio
            .par_iter_mut()
            .enumerate()
            .for_each(|(i, slot): (usize, &mut f64)| {
                let denom: f64 = blurred[i].max(FLOOR_EPSILON);
                *slot = (obs[i] / denom).clamp(0.0, 20.0);
            });
        convolve_separable(&ratio, &mut scratch, &mut corr, width, height, kernel);
        est.par_iter_mut()
            .enumerate()
            .for_each(|(i, slot): (usize, &mut f64)| {
                *slot = (*slot * corr[i]).max(0.0);
            });
    }
    if deringing > 0.0 {
        let mut damped: Vec<f64> = vec![0.0; count];
        damped
            .par_chunks_mut(width)
            .enumerate()
            .for_each(|(y, row): (usize, &mut [f64])| {
                let y0: usize = y.saturating_sub(1);
                let y1: usize = (y + 1).min(height - 1);
                for (x, slot) in row.iter_mut().enumerate() {
                    let x0: usize = x.saturating_sub(1);
                    let x1: usize = (x + 1).min(width - 1);
                    let mut lo: f64 = f64::INFINITY;
                    let mut hi: f64 = f64::NEG_INFINITY;
                    for sy in y0..=y1 {
                        let base: usize = sy * width;
                        for sx in x0..=x1 {
                            let v: f64 = obs[base + sx];
                            lo = lo.min(v);
                            hi = hi.max(v);
                        }
                    }
                    let idx: usize = y * width + x;
                    let val: f64 = est[idx];
                    let clamped: f64 = val.clamp(lo * 0.9, hi * 1.15);
                    *slot = val * (1.0 - deringing) + clamped * deringing;
                }
            });
        return damped;
    }
    est
}

/// Performs separable 2D convolution using a symmetric 1D kernel.
///
/// # Arguments
///
/// - `&[f64]` - Input scalar plane.
/// - `&mut [f64]` - Intermediate horizontal scratch buffer.
/// - `&mut [f64]` - Output scalar plane.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `&[f64]` - Symmetric 1D kernel.
fn convolve_separable(
    input: &[f64],
    horiz: &mut [f64],
    output: &mut [f64],
    width: usize,
    height: usize,
    kernel: &[f64],
) {
    let radius: i64 = (kernel.len() / 2) as i64;
    let w_i64: i64 = width as i64;
    let h_i64: i64 = height as i64;
    horiz
        .par_chunks_mut(width)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [f64])| {
            let base: usize = y * width;
            for (x, slot) in row.iter_mut().enumerate() {
                let mut sum: f64 = 0.0;
                for (tap, weight) in kernel.iter().enumerate() {
                    let sx: usize = (x as i64 + tap as i64 - radius).clamp(0, w_i64 - 1) as usize;
                    sum += input[base + sx] * weight;
                }
                *slot = sum;
            }
        });
    output
        .par_chunks_mut(width)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [f64])| {
            for (x, slot) in row.iter_mut().enumerate() {
                let mut sum: f64 = 0.0;
                for (tap, weight) in kernel.iter().enumerate() {
                    let sy: usize = (y as i64 + tap as i64 - radius).clamp(0, h_i64 - 1) as usize;
                    sum += horiz[sy * width + x] * weight;
                }
                *slot = sum;
            }
        });
}
