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
    let strip: usize = (h / 16).clamp(8, 64);
    let chunk: usize = w * strip;
    if options.get_luma_only() {
        let mut obs: Vec<f32> = vec![0.0; count];
        let mut est: Vec<f32> = vec![0.0; count];
        let mut ratio: Vec<f32> = vec![0.0; count];
        obs.par_chunks_mut(chunk)
            .zip(est.par_chunks_mut(chunk))
            .enumerate()
            .for_each(|(ci, (o_blk, e_blk)): (usize, (&mut [f32], &mut [f32]))| {
                let start: usize = ci * chunk;
                let src_slice: &[[f32; 4]] = &src_pixels[start..start + o_blk.len()];
                for i in 0..o_blk.len() {
                    let p: [f32; 4] = src_slice[i];
                    let v: f32 =
                        if p[3] > 0.0 && p[0].is_finite() && p[1].is_finite() && p[2].is_finite() {
                            (p[0].max(0.0) * 0.2126
                                + p[1].max(0.0) * 0.7152
                                + p[2].max(0.0) * 0.0722)
                                .max(0.0)
                        } else {
                            0.0
                        };
                    o_blk[i] = v;
                    e_blk[i] = v.max(FLOOR_EPSILON);
                }
            });
        run_rl_planes_fused(
            &obs,
            &mut est,
            &mut ratio,
            (w, h, 1),
            &half_kernel,
            (iterations, deringing),
        );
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
                    let ratio_y: f32 = (new_y / orig_y).clamp(0.0, 16.0).cbrt();
                    let chroma_scale: f32 = ratio_y.min(1.0);
                    let rgb: [f32; 3] = ColorMath::oklab_to_linear([
                        (lab[0] * ratio_y).max(0.0),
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
        let total: usize = count * 3;
        let mut obs: Vec<f32> = vec![0.0; total];
        let mut est: Vec<f32> = vec![0.0; total];
        let mut ratio: Vec<f32> = vec![0.0; total];
        obs.par_chunks_mut(count)
            .zip(est.par_chunks_mut(count))
            .enumerate()
            .for_each(|(ch, (o_ch, e_ch)): (usize, (&mut [f32], &mut [f32]))| {
                for i in 0..count {
                    let p: [f32; 4] = src_pixels[i];
                    let v: f32 = if p[3] > 0.0 && p[ch].is_finite() {
                        p[ch].max(0.0)
                    } else {
                        0.0
                    };
                    o_ch[i] = v;
                    e_ch[i] = v.max(FLOOR_EPSILON);
                }
            });
        run_rl_planes_fused(
            &obs,
            &mut est,
            &mut ratio,
            (w, h, 3),
            &half_kernel,
            (iterations, deringing),
        );
        let (er_all, egb_all): (&[f32], &[f32]) = est.split_at(count);
        let (eg_all, eb_all): (&[f32], &[f32]) = egb_all.split_at(count);
        dst_pixels.par_chunks_mut(chunk).enumerate().for_each(
            |(ci, dst_chunk): (usize, &mut [[f32; 4]])| {
                let start: usize = ci * chunk;
                let len: usize = dst_chunk.len();
                let src_slice: &[[f32; 4]] = &src_pixels[start..start + len];
                let er: &[f32] = &er_all[start..start + len];
                let eg: &[f32] = &eg_all[start..start + len];
                let eb: &[f32] = &eb_all[start..start + len];
                for i in 0..len {
                    let src: [f32; 4] = src_slice[i];
                    let rgb_bad: bool =
                        !(src[0].is_finite() && src[1].is_finite() && src[2].is_finite());
                    if !src[3].is_finite() {
                        dst_chunk[i] = [0.0; 4];
                    } else if src[3] > 0.0 {
                        dst_chunk[i][0] = er[i].max(0.0);
                        dst_chunk[i][1] = eg[i].max(0.0);
                        dst_chunk[i][2] = eb[i].max(0.0);
                    } else if rgb_bad {
                        dst_chunk[i] = [0.0, 0.0, 0.0, src[3]];
                    }
                }
            },
        );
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
pub(crate) fn gaussian_half_kernel(sigma: f32) -> Vec<f32> {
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

/// Runs L1-cache strip-fused Richardson-Lucy iterations across one or three stacked planes.
///
/// # Arguments
///
/// - `&[f32]` - Observed nonnegative stacked planes.
/// - `&mut [f32]` - Estimate stacked planes updated in place.
/// - `&mut [f32]` - Reusable ratio stacked planes.
/// - `(usize, usize, usize)` - Dimensions `(width, height, channels)`.
/// - `&[f32]` - Symmetric half-kernel `[w0, w1, ..., wr]`.
/// - `(u32, f32)` - `(iterations, deringing)` settings.
fn run_rl_planes_fused(
    obs: &[f32],
    est: &mut [f32],
    ratio: &mut [f32],
    dims: (usize, usize, usize),
    half_kernel: &[f32],
    params: (u32, f32),
) {
    let (width, height, channels): (usize, usize, usize) = dims;
    let (iterations, deringing): (u32, f32) = params;
    let strip: usize = (height / 8).clamp(8, 32);
    let radius: usize = half_kernel.len() - 1;
    let tile_cap: usize = (strip + 2 * radius) * width;
    for _ in 0..iterations {
        convolve_hv_ratio_planes(
            est,
            obs,
            ratio,
            (width, height, channels),
            half_kernel,
            (strip, tile_cap),
        );
        convolve_hv_mul_planes(
            ratio,
            est,
            (width, height, channels),
            half_kernel,
            (strip, tile_cap),
        );
    }
    if deringing > 0.0 {
        apply_deringing_planes(obs, est, ratio, (width, height, channels), deringing);
        est.copy_from_slice(ratio);
    }
}

/// Convolves one row horizontally with a 16-wide register-blocked symmetric Gaussian kernel.
///
/// # Arguments
///
/// - `&[f32]` - Input row slice of length `width`.
/// - `&mut [f32]` - Output row slice of length `width`.
/// - `&[f32]` - Symmetric half-kernel `[w0, w1, ..., wr]`.
fn convolve_h_row(src_row: &[f32], out_row: &mut [f32], half_kernel: &[f32]) {
    let width: usize = src_row.len();
    let radius: usize = half_kernel.len() - 1;
    let w0: f32 = half_kernel[0];
    let taps: &[f32] = &half_kernel[1..];
    let left_end: usize = radius.min(width);
    let right_start: usize = width.saturating_sub(radius).max(left_end);
    let last_x: usize = width - 1;
    for x in 0..left_end {
        let mut sum: f32 = w0 * src_row[x];
        for (idx, &wk) in taps.iter().enumerate() {
            let k: usize = idx + 1;
            sum += wk * (src_row[x.saturating_sub(k)] + src_row[(x + k).min(last_x)]);
        }
        out_row[x] = sum;
    }
    if left_end < right_start {
        let mut x: usize = left_end;
        while x + 16 <= right_start {
            let mut acc: [f32; 16] = [0.0; 16];
            let c_slice: &[f32] = &src_row[x..x + 16];
            for j in 0..16 {
                acc[j] = w0 * c_slice[j];
            }
            for (idx, &wk) in taps.iter().enumerate() {
                let k: usize = idx + 1;
                let l: &[f32] = &src_row[x - k..x - k + 16];
                let r: &[f32] = &src_row[x + k..x + k + 16];
                for j in 0..16 {
                    acc[j] += wk * (l[j] + r[j]);
                }
            }
            out_row[x..x + 16].copy_from_slice(&acc);
            x += 16;
        }
        while x < right_start {
            let mut sum: f32 = w0 * src_row[x];
            for (idx, &wk) in taps.iter().enumerate() {
                let k: usize = idx + 1;
                sum += wk * (src_row[x - k] + src_row[x + k]);
            }
            out_row[x] = sum;
            x += 1;
        }
    }
    for x in right_start..width {
        let mut sum: f32 = w0 * src_row[x];
        for (idx, &wk) in taps.iter().enumerate() {
            let k: usize = idx + 1;
            sum += wk * (src_row[x.saturating_sub(k)] + src_row[(x + k).min(last_x)]);
        }
        out_row[x] = sum;
    }
}

/// Fuses horizontal + vertical Gaussian blur and RL ratio into L1-resident strips across planes.
///
/// # Arguments
///
/// - `&[f32]` - Stacked estimate planes.
/// - `&[f32]` - Stacked observed planes.
/// - `&mut [f32]` - Stacked output ratio planes.
/// - `(usize, usize, usize)` - Dimensions `(width, height, channels)`.
/// - `&[f32]` - Symmetric half-kernel `[w0, w1, ..., wr]`.
/// - `(usize, usize)` - `(strip_rows, tile_capacity)`.
fn convolve_hv_ratio_planes(
    est: &[f32],
    obs: &[f32],
    ratio: &mut [f32],
    dims: (usize, usize, usize),
    half_kernel: &[f32],
    tile_cfg: (usize, usize),
) {
    let (width, height, channels): (usize, usize, usize) = dims;
    let (strip, tile_cap): (usize, usize) = tile_cfg;
    let w0: f32 = half_kernel[0];
    let taps: &[f32] = &half_kernel[1..];
    let r_len: usize = taps.len();
    let last_y: usize = height - 1;
    let plane_len: usize = width * height;
    let strips_per_ch: usize = height.div_ceil(strip);
    let total_strips: usize = channels * strips_per_ch;
    let mut blocks: Vec<(usize, usize, &mut [f32])> = Vec::with_capacity(total_strips);
    let mut rem: &mut [f32] = ratio;
    for ch in 0..channels {
        let (ch_slice, rest): (&mut [f32], &mut [f32]) = rem.split_at_mut(plane_len);
        rem = rest;
        let mut ch_rem: &mut [f32] = ch_slice;
        let mut y0: usize = 0;
        while y0 < height {
            let rows: usize = strip.min(height - y0);
            let (blk, tail): (&mut [f32], &mut [f32]) = ch_rem.split_at_mut(rows * width);
            blocks.push((ch, y0, blk));
            ch_rem = tail;
            y0 += rows;
        }
    }
    blocks.into_par_iter().for_each_init(
        || vec![0.0_f32; tile_cap],
        |tile: &mut Vec<f32>, (ch, y0, out_blk): (usize, usize, &mut [f32])| {
            let rows: usize = out_blk.len() / width;
            let y1: usize = y0 + rows;
            let hy0: usize = y0.saturating_sub(r_len);
            let hy1: usize = (y1 - 1 + r_len).min(last_y);
            let ch_base: usize = ch * plane_len;
            for sy in hy0..=hy1 {
                let src_row: &[f32] = &est[ch_base + sy * width..ch_base + (sy + 1) * width];
                let dst_off: usize = (sy - hy0) * width;
                convolve_h_row(src_row, &mut tile[dst_off..dst_off + width], half_kernel);
            }
            let mut ym_arr: [usize; 20] = [0; 20];
            let mut yp_arr: [usize; 20] = [0; 20];
            for ry in 0..rows {
                let y: usize = y0 + ry;
                let t0: usize = (y - hy0) * width;
                let r0: &[f32] = &tile[t0..t0 + width];
                let obs_row: &[f32] = &obs[ch_base + y * width..ch_base + (y + 1) * width];
                let out_row: &mut [f32] = &mut out_blk[ry * width..(ry + 1) * width];
                for idx in 0..r_len {
                    let k: usize = idx + 1;
                    ym_arr[idx] = (y.saturating_sub(k) - hy0) * width;
                    yp_arr[idx] = ((y + k).min(last_y) - hy0) * width;
                }
                let mut x: usize = 0;
                while x + 16 <= width {
                    let mut acc: [f32; 16] = [0.0; 16];
                    let c0: &[f32] = &r0[x..x + 16];
                    for j in 0..16 {
                        acc[j] = w0 * c0[j];
                    }
                    for idx in 0..r_len {
                        let wk: f32 = taps[idx];
                        let a: &[f32] = &tile[ym_arr[idx] + x..ym_arr[idx] + x + 16];
                        let b: &[f32] = &tile[yp_arr[idx] + x..yp_arr[idx] + x + 16];
                        for j in 0..16 {
                            acc[j] += wk * (a[j] + b[j]);
                        }
                    }
                    let o: &[f32] = &obs_row[x..x + 16];
                    for j in 0..16 {
                        out_row[x + j] = (o[j] / acc[j].max(FLOOR_EPSILON)).clamp(0.0, 20.0);
                    }
                    x += 16;
                }
                while x < width {
                    let mut sum: f32 = w0 * r0[x];
                    for idx in 0..r_len {
                        sum += taps[idx] * (tile[ym_arr[idx] + x] + tile[yp_arr[idx] + x]);
                    }
                    out_row[x] = (obs_row[x] / sum.max(FLOOR_EPSILON)).clamp(0.0, 20.0);
                    x += 1;
                }
            }
        },
    );
}

/// Fuses horizontal + vertical Gaussian correlation and `est *= corr` into L1-resident strips.
///
/// # Arguments
///
/// - `&[f32]` - Stacked ratio planes.
/// - `&mut [f32]` - Stacked estimate planes updated in place.
/// - `(usize, usize, usize)` - Dimensions `(width, height, channels)`.
/// - `&[f32]` - Symmetric half-kernel `[w0, w1, ..., wr]`.
/// - `(usize, usize)` - `(strip_rows, tile_capacity)`.
fn convolve_hv_mul_planes(
    ratio: &[f32],
    est: &mut [f32],
    dims: (usize, usize, usize),
    half_kernel: &[f32],
    tile_cfg: (usize, usize),
) {
    let (width, height, channels): (usize, usize, usize) = dims;
    let (strip, tile_cap): (usize, usize) = tile_cfg;
    let w0: f32 = half_kernel[0];
    let taps: &[f32] = &half_kernel[1..];
    let r_len: usize = taps.len();
    let last_y: usize = height - 1;
    let plane_len: usize = width * height;
    let strips_per_ch: usize = height.div_ceil(strip);
    let total_strips: usize = channels * strips_per_ch;
    let mut blocks: Vec<(usize, usize, &mut [f32])> = Vec::with_capacity(total_strips);
    let mut rem: &mut [f32] = est;
    for ch in 0..channels {
        let (ch_slice, rest): (&mut [f32], &mut [f32]) = rem.split_at_mut(plane_len);
        rem = rest;
        let mut ch_rem: &mut [f32] = ch_slice;
        let mut y0: usize = 0;
        while y0 < height {
            let rows: usize = strip.min(height - y0);
            let (blk, tail): (&mut [f32], &mut [f32]) = ch_rem.split_at_mut(rows * width);
            blocks.push((ch, y0, blk));
            ch_rem = tail;
            y0 += rows;
        }
    }
    blocks.into_par_iter().for_each_init(
        || vec![0.0_f32; tile_cap],
        |tile: &mut Vec<f32>, (ch, y0, est_blk): (usize, usize, &mut [f32])| {
            let rows: usize = est_blk.len() / width;
            let y1: usize = y0 + rows;
            let hy0: usize = y0.saturating_sub(r_len);
            let hy1: usize = (y1 - 1 + r_len).min(last_y);
            let ch_base: usize = ch * plane_len;
            for sy in hy0..=hy1 {
                let src_row: &[f32] = &ratio[ch_base + sy * width..ch_base + (sy + 1) * width];
                let dst_off: usize = (sy - hy0) * width;
                convolve_h_row(src_row, &mut tile[dst_off..dst_off + width], half_kernel);
            }
            let mut ym_arr: [usize; 20] = [0; 20];
            let mut yp_arr: [usize; 20] = [0; 20];
            for ry in 0..rows {
                let y: usize = y0 + ry;
                let t0: usize = (y - hy0) * width;
                let r0: &[f32] = &tile[t0..t0 + width];
                let est_row: &mut [f32] = &mut est_blk[ry * width..(ry + 1) * width];
                for idx in 0..r_len {
                    let k: usize = idx + 1;
                    ym_arr[idx] = (y.saturating_sub(k) - hy0) * width;
                    yp_arr[idx] = ((y + k).min(last_y) - hy0) * width;
                }
                let mut x: usize = 0;
                while x + 16 <= width {
                    let mut acc: [f32; 16] = [0.0; 16];
                    let c0: &[f32] = &r0[x..x + 16];
                    for j in 0..16 {
                        acc[j] = w0 * c0[j];
                    }
                    for idx in 0..r_len {
                        let wk: f32 = taps[idx];
                        let a: &[f32] = &tile[ym_arr[idx] + x..ym_arr[idx] + x + 16];
                        let b: &[f32] = &tile[yp_arr[idx] + x..yp_arr[idx] + x + 16];
                        for j in 0..16 {
                            acc[j] += wk * (a[j] + b[j]);
                        }
                    }
                    for j in 0..16 {
                        est_row[x + j] = (est_row[x + j] * acc[j]).max(0.0);
                    }
                    x += 16;
                }
                while x < width {
                    let mut sum: f32 = w0 * r0[x];
                    for idx in 0..r_len {
                        sum += taps[idx] * (tile[ym_arr[idx] + x] + tile[yp_arr[idx] + x]);
                    }
                    est_row[x] = (est_row[x] * sum).max(0.0);
                    x += 1;
                }
            }
        },
    );
}

/// Applies local 3x3 range deringing damping across one or three stacked planes in one dispatch.
///
/// # Arguments
///
/// - `&[f32]` - Observed stacked planes.
/// - `&[f32]` - Deconvolved stacked estimate planes.
/// - `&mut [f32]` - Damped stacked output planes.
/// - `(usize, usize, usize)` - Dimensions `(width, height, channels)`.
/// - `f32` - Deringing blend factor in `0..=1`.
fn apply_deringing_planes(
    obs: &[f32],
    est: &[f32],
    damped: &mut [f32],
    dims: (usize, usize, usize),
    deringing: f32,
) {
    let (width, height, channels): (usize, usize, usize) = dims;
    let plane_len: usize = width * height;
    let inv: f32 = 1.0 - deringing;
    let last_y: usize = height - 1;
    let last_x: usize = width - 1;
    let strip: usize = (height * channels / 24).clamp(8, 64);
    damped.par_chunks_mut(width * strip).enumerate().for_each(
        |(si, block): (usize, &mut [f32])| {
            let row_start: usize = si * strip;
            let rows_in_block: usize = block.len() / width;
            for ry in 0..rows_in_block {
                let g_row: usize = row_start + ry;
                let ch_base: usize = (g_row / height) * plane_len;
                let y: usize = g_row % height;
                let ym: usize = ch_base + y.saturating_sub(1) * width;
                let y0: usize = ch_base + y * width;
                let yp: usize = ch_base + (y + 1).min(last_y) * width;
                let r_top: &[f32] = &obs[ym..ym + width];
                let r_mid: &[f32] = &obs[y0..y0 + width];
                let r_bot: &[f32] = &obs[yp..yp + width];
                let est_row: &[f32] = &est[y0..y0 + width];
                let out_row: &mut [f32] = &mut block[ry * width..(ry + 1) * width];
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
            }
        },
    );
}
