use super::*;

/// Convert an RGBA32F image into three parallel OKLab planes `(L, a, b)`.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear RGBA32F image.
///
/// # Returns
///
/// - `(Vec<f32>, Vec<f32>, Vec<f32>)` - Separate `L`, `a`, and `b` planes.
pub(crate) fn image_to_oklab_planes(image: &Rgba32FImage) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
    let n: usize = image.width() as usize * image.height() as usize;
    let mut l_plane: Vec<f32> = vec![0.0; n];
    let mut a_plane: Vec<f32> = vec![0.0; n];
    let mut b_plane: Vec<f32> = vec![0.0; n];
    let raw: &[f32] = image.as_raw();
    l_plane
        .par_iter_mut()
        .zip(a_plane.par_iter_mut())
        .zip(b_plane.par_iter_mut())
        .enumerate()
        .for_each(
            |(i, ((lv, av), bv)): (usize, ((&mut f32, &mut f32), &mut f32))| {
                let base: usize = i * 4;
                let [l, a, b]: [f32; 3] =
                    ColorMath::linear_to_oklab([raw[base], raw[base + 1], raw[base + 2]]);
                *lv = l;
                *av = a;
                *bv = b;
            },
        );
    (l_plane, a_plane, b_plane)
}

/// Reconstruct an RGBA32F image from OKLab planes while preserving original alpha.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Reference image providing dimensions and alpha channel.
/// - `&[f32]` - Filtered OKLab `L` plane.
/// - `&[f32]` - Filtered OKLab `a` plane.
/// - `&[f32]` - Filtered OKLab `b` plane.
///
/// # Returns
///
/// - `Rgba32FImage` - Reconstructed linear RGBA32F image.
pub(crate) fn oklab_planes_to_image(
    reference: &Rgba32FImage,
    l_plane: &[f32],
    a_plane: &[f32],
    b_plane: &[f32],
) -> Rgba32FImage {
    let mut out: Rgba32FImage = reference.clone();
    out.as_mut()
        .par_chunks_exact_mut(4)
        .enumerate()
        .for_each(|(i, px): (usize, &mut [f32])| {
            let rgb: [f32; 3] = ColorMath::oklab_to_linear([l_plane[i], a_plane[i], b_plane[i]]);
            px[0] = rgb[0];
            px[1] = rgb[1];
            px[2] = rgb[2];
        });
    out
}

/// Apply patch-based Non-Local Means denoising to one 2D scalar plane in parallel.
///
/// # Arguments
///
/// - `&[f32]` - Row-major input plane.
/// - `u32` - Width.
/// - `u32` - Height.
/// - `f32` - Filter decay parameter `h` (noise scale).
/// - `u32` - Search window half-width (`1..=8`).
///
/// # Returns
///
/// - `Vec<f32>` - Denoised scalar plane.
pub(crate) fn nlm_plane(plane: &[f32], w: u32, h: u32, sigma: f32, search: u32) -> Vec<f32> {
    if sigma <= 1.0e-6 || w == 0 || h == 0 {
        return plane.to_vec();
    }
    let wi: i32 = w as i32;
    let hi: i32 = h as i32;
    let wu: usize = w as usize;
    let sr: i32 = search.clamp(1, MAX_NLM_SEARCH) as i32;
    let inv_h2: f32 = 1.0 / (sigma * sigma * 9.0).max(1.0e-9);
    let mut out: Vec<f32> = vec![0.0; plane.len()];
    out.par_chunks_exact_mut(wu)
        .enumerate()
        .for_each(|(y_u, dst_row): (usize, &mut [f32])| {
            let y: i32 = y_u as i32;
            for (x_u, slot) in dst_row.iter_mut().enumerate() {
                let x: i32 = x_u as i32;
                let center: f32 = plane[y_u * wu + x_u];
                let mut sum: f32 = 0.0;
                let mut w_sum: f32 = 0.0;
                let mut max_w: f32 = 0.0;
                for dy in -sr..=sr {
                    let ny: i32 = (y + dy).clamp(0, hi - 1);
                    for dx in -sr..=sr {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let nx: i32 = (x + dx).clamp(0, wi - 1);
                        let mut dist2: f32 = 0.0;
                        for py in -1..=1 {
                            let y1: usize = (y + py).clamp(0, hi - 1) as usize * wu;
                            let y2: usize = (ny + py).clamp(0, hi - 1) as usize * wu;
                            for px in -1..=1 {
                                let x1: usize = (x + px).clamp(0, wi - 1) as usize;
                                let x2: usize = (nx + px).clamp(0, wi - 1) as usize;
                                let d: f32 = plane[y1 + x1] - plane[y2 + x2];
                                dist2 += d * d;
                            }
                        }
                        let weight: f32 = (-dist2 * inv_h2).exp();
                        if weight > max_w {
                            max_w = weight;
                        }
                        sum += weight * plane[ny as usize * wu + nx as usize];
                        w_sum += weight;
                    }
                }
                let self_w: f32 = max_w.max(1.0e-4);
                *slot = (sum + self_w * center) / (w_sum + self_w);
            }
        });
    out
}

/// Apply 4-scale B3-spline à trous Wavelet BayesShrink soft-thresholding to a scalar plane.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane.
/// - `u32` - Width.
/// - `u32` - Height.
/// - `f32` - Noise threshold multiplier in `0..=1`.
///
/// # Returns
///
/// - `Vec<f32>` - Wavelet-denoised plane.
pub(crate) fn wavelet_bayes_plane(plane: &[f32], w: u32, h: u32, strength: f32) -> Vec<f32> {
    if strength <= 1.0e-6 || w == 0 || h == 0 {
        return plane.to_vec();
    }
    let wu: usize = w as usize;
    let hi: i32 = h as i32;
    let wi: i32 = w as i32;
    let mut current: Vec<f32> = plane.to_vec();
    let mut details: Vec<Vec<f32>> = Vec::with_capacity(4);
    let kernel: [f32; 5] = [0.0625, 0.25, 0.375, 0.25, 0.0625];
    for scale in 0..4_u32 {
        let step: i32 = 1 << scale;
        let mut h_pass: Vec<f32> = vec![0.0; plane.len()];
        h_pass.par_chunks_exact_mut(wu).enumerate().for_each(
            |(y, dst_row): (usize, &mut [f32])| {
                let row_base: usize = y * wu;
                for (x, slot) in dst_row.iter_mut().enumerate() {
                    let mut acc: f32 = 0.0;
                    for (k, &wt) in kernel.iter().enumerate() {
                        let ox: i32 = x as i32 + (k as i32 - 2) * step;
                        let cx: usize = ox.clamp(0, wi - 1) as usize;
                        acc += current[row_base + cx] * wt;
                    }
                    *slot = acc;
                }
            },
        );
        let mut smooth: Vec<f32> = vec![0.0; plane.len()];
        smooth.par_chunks_exact_mut(wu).enumerate().for_each(
            |(y, dst_row): (usize, &mut [f32])| {
                for (x, slot) in dst_row.iter_mut().enumerate() {
                    let mut acc: f32 = 0.0;
                    for (k, &wt) in kernel.iter().enumerate() {
                        let oy: i32 = y as i32 + (k as i32 - 2) * step;
                        let cy: usize = oy.clamp(0, hi - 1) as usize;
                        acc += h_pass[cy * wu + x] * wt;
                    }
                    *slot = acc;
                }
            },
        );
        let detail: Vec<f32> = current
            .par_iter()
            .zip(smooth.par_iter())
            .map(|(&c, &s): (&f32, &f32)| c - s)
            .collect();
        details.push(detail);
        current = smooth;
    }
    let mut abs_fine: Vec<f32> = details[0]
        .iter()
        .step_by((details[0].len() / 8192).max(1))
        .map(|v: &f32| v.abs())
        .collect();
    let sigma_n: f32 = (ImageMath::median_f32(&mut abs_fine) / 0.6745).max(1.0e-5);
    let mut out: Vec<f32> = current;
    for (idx, detail) in details.iter().enumerate() {
        let decay: f32 = 0.65_f32.powi(idx as i32);
        let thr: f32 = sigma_n * strength * 2.8 * decay;
        out.par_iter_mut()
            .zip(detail.par_iter())
            .for_each(|(acc, &d): (&mut f32, &f32)| {
                let mag: f32 = d.abs();
                if mag > thr {
                    *acc += d.signum() * (mag - thr);
                }
            });
    }
    out
}

/// Apply linear-time He-Sun-Tang edge-preserving guided filter to a scalar plane.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane (also serves as self-guide).
/// - `u32` - Width.
/// - `u32` - Height.
/// - `u32` - Box window radius.
/// - `f32` - Regularization variance `eps`.
///
/// # Returns
///
/// - `Vec<f32>` - Edge-preserving smoothed plane.
pub(crate) fn guided_filter_plane(
    plane: &[f32],
    w: u32,
    h: u32,
    radius: u32,
    eps: f32,
) -> Vec<f32> {
    if eps <= 1.0e-9 || w == 0 || h == 0 {
        return plane.to_vec();
    }
    let r: u32 = radius.clamp(1, MAX_DENOISE_RADIUS);
    let mean_i: Vec<f32> = box_blur_plane(plane, w, h, r);
    let sq: Vec<f32> = plane.par_iter().map(|&v: &f32| v * v).collect();
    let mean_ii: Vec<f32> = box_blur_plane(&sq, w, h, r);
    let mut a_plane: Vec<f32> = vec![0.0; plane.len()];
    let mut b_plane: Vec<f32> = vec![0.0; plane.len()];
    a_plane
        .par_iter_mut()
        .zip(b_plane.par_iter_mut())
        .enumerate()
        .for_each(|(i, (a, b)): (usize, (&mut f32, &mut f32))| {
            let var: f32 = (mean_ii[i] - mean_i[i] * mean_i[i]).max(0.0);
            let coef: f32 = var / (var + eps);
            *a = coef;
            *b = mean_i[i] - coef * mean_i[i];
        });
    let mean_a: Vec<f32> = box_blur_plane(&a_plane, w, h, r);
    let mean_b: Vec<f32> = box_blur_plane(&b_plane, w, h, r);
    plane
        .par_iter()
        .enumerate()
        .map(|(i, &val): (usize, &f32)| mean_a[i] * val + mean_b[i])
        .collect()
}

/// Apply true Gaussian-spatial and Gaussian-range bilateral filtering to a scalar plane.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane.
/// - `u32` - Width.
/// - `u32` - Height.
/// - `u32` - Spatial radius (`1..=16`).
/// - `f32` - Range sigma.
///
/// # Returns
///
/// - `Vec<f32>` - Bilaterally denoised plane.
pub(crate) fn gaussian_bilateral_plane(
    plane: &[f32],
    w: u32,
    h: u32,
    radius: u32,
    range_sigma: f32,
) -> Vec<f32> {
    if range_sigma <= 1.0e-6 || w == 0 || h == 0 {
        return plane.to_vec();
    }
    let r: i32 = radius.clamp(1, MAX_DENOISE_RADIUS) as i32;
    let wi: i32 = w as i32;
    let hi: i32 = h as i32;
    let wu: usize = w as usize;
    let spatial_s: f32 = (r as f32 * 0.6).max(0.8);
    let inv_2s2: f32 = 1.0 / (2.0 * spatial_s * spatial_s);
    let inv_2r2: f32 = 1.0 / (2.0 * range_sigma * range_sigma).max(1.0e-9);
    let mut out: Vec<f32> = vec![0.0; plane.len()];
    out.par_chunks_exact_mut(wu)
        .enumerate()
        .for_each(|(y_u, dst_row): (usize, &mut [f32])| {
            let y: i32 = y_u as i32;
            for (x_u, slot) in dst_row.iter_mut().enumerate() {
                let x: i32 = x_u as i32;
                let center: f32 = plane[y_u * wu + x_u];
                let mut sum: f32 = 0.0;
                let mut w_sum: f32 = 0.0;
                for dy in -r..=r {
                    let ny: usize = (y + dy).clamp(0, hi - 1) as usize * wu;
                    let dy2: f32 = (dy * dy) as f32;
                    for dx in -r..=r {
                        let nx: usize = (x + dx).clamp(0, wi - 1) as usize;
                        let sample: f32 = plane[ny + nx];
                        let diff: f32 = sample - center;
                        let wt: f32 =
                            (-((dx * dx) as f32 + dy2) * inv_2s2 - diff * diff * inv_2r2).exp();
                        sum += sample * wt;
                        w_sum += wt;
                    }
                }
                *slot = if w_sum > 1.0e-9 { sum / w_sum } else { center };
            }
        });
    out
}

/// Dispatches one planar denoising method on a single OKLab channel.
///
/// # Arguments
/// - `&[f32]` - Input plane.
/// - `(u32, u32)` - Image `(width, height)`.
/// - `u32` - Spatial filter radius.
/// - `DenoiseMethod` - Selected denoising algorithm.
/// - `f32` - Denoising strength in `0..=1`.
/// - `f32` - Channel scale multiplier.
///
/// # Returns
/// `Vec<f32>` - Denoised plane.
pub(crate) fn denoise_plane(
    plane: &[f32],
    dims: (u32, u32),
    radius: u32,
    method: DenoiseMethod,
    strength: f32,
    scale: f32,
) -> Vec<f32> {
    let (w, h): (u32, u32) = dims;
    match method {
        DenoiseMethod::NonLocalMeans => {
            nlm_plane(plane, w, h, strength * scale, radius.min(MAX_NLM_SEARCH))
        }
        DenoiseMethod::WaveletBayes => wavelet_bayes_plane(plane, w, h, strength),
        DenoiseMethod::GuidedFilter => {
            let eps: f32 = (strength * scale).powi(2);
            guided_filter_plane(plane, w, h, radius, eps)
        }
        DenoiseMethod::GaussianBilateral => {
            gaussian_bilateral_plane(plane, w, h, radius, strength * scale)
        }
    }
}
