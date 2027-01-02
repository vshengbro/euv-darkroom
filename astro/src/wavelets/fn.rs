use super::*;

/// Applies six-scale B3 wavelet filtering to linear RGB channels.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source linear straight-alpha image.
/// - `[f32; 6]` - Additive detail gain for each scale.
/// - `f32` - Nonnegative detail threshold multiplier.
///
/// # Returns
///
/// - `Rgba32FImage` - Filtered RGB image with bit-preserved source alpha.
pub(crate) fn apply_wavelets(image: &Rgba32FImage, gains: [f32; 6], denoise: f32) -> Rgba32FImage {
    let (width, height): (u32, u32) = image.dimensions();
    if width == 0 || height == 0 {
        return Rgba32FImage::new(width, height);
    }
    let w: usize = width as usize;
    let h: usize = height as usize;
    let count: usize = w * h;
    let stride: usize = w * 3;
    let src_pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..count];
    let mut current: Vec<f32> = vec![0.0; count * 3];
    current
        .par_chunks_mut(stride)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [f32])| {
            let base: usize = y * w;
            for x in 0..w {
                let p: [f32; 4] = src_pixels[base + x];
                let dst: usize = x * 3;
                row[dst] = p[0];
                row[dst + 1] = p[1];
                row[dst + 2] = p[2];
            }
        });
    let mut smooth: Vec<f32> = vec![0.0; count * 3];
    let mut horiz: Vec<f32> = vec![0.0; count * 3];
    let mut accum: Vec<f32> = vec![0.0; count * 3];
    if denoise > 0.0 {
        reject_impulses(&mut current, &mut smooth, w, h);
    }
    let mut detail_buf: Vec<f32> = if denoise > 0.0 {
        vec![0.0; count * 3]
    } else {
        Vec::new()
    };
    let threshold: f32 = denoise.max(0.0) * THRESHOLD;
    let mut dilation: usize = 1;
    for &raw_gain in gains.iter().take(LEVELS) {
        let gain: f32 = 1.0 + raw_gain.clamp(-1.0, 32.0);
        atrous_horizontal(&current, &mut horiz, w, h, dilation);
        if denoise > 0.0 {
            atrous_vertical_detail(
                &horiz,
                &current,
                &mut smooth,
                &mut detail_buf,
                (w, h),
                dilation,
                threshold,
            );
            reject_isolated_accum(&detail_buf, &mut accum, w, h, dilation, gain);
        } else {
            atrous_vertical_accum(
                &horiz,
                &current,
                &mut smooth,
                &mut accum,
                (w, h),
                dilation,
                gain,
            );
        }
        swap(&mut current, &mut smooth);
        dilation *= 2;
    }
    let mut output: Rgba32FImage = Rgba32FImage::new(width, height);
    let dst_pixels: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count];
    dst_pixels
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [[f32; 4]])| {
            let base_p: usize = y * w;
            let base_c: usize = y * stride;
            for x in 0..w {
                let c_idx: usize = base_c + x * 3;
                out_row[x] = [
                    current[c_idx] + accum[c_idx],
                    current[c_idx + 1] + accum[c_idx + 1],
                    current[c_idx + 2] + accum[c_idx + 2],
                    src_pixels[base_p + x][3],
                ];
            }
        });
    output
}

/// Computes the exact median of nine floats via a 19-comparator sorting network.
///
/// # Arguments
///
/// - `[f32; 9]` - Unsorted nine-element neighborhood.
///
/// # Returns
///
/// - `f32` - Exact fifth order statistic.
fn median9(mut v: [f32; 9]) -> f32 {
    let sort2: fn(&mut [f32; 9], usize, usize) = |arr: &mut [f32; 9], a: usize, b: usize| {
        if arr[a] > arr[b] {
            arr.swap(a, b);
        }
    };
    sort2(&mut v, 1, 2);
    sort2(&mut v, 4, 5);
    sort2(&mut v, 7, 8);
    sort2(&mut v, 0, 1);
    sort2(&mut v, 3, 4);
    sort2(&mut v, 6, 7);
    sort2(&mut v, 1, 2);
    sort2(&mut v, 4, 5);
    sort2(&mut v, 7, 8);
    sort2(&mut v, 0, 3);
    sort2(&mut v, 5, 8);
    sort2(&mut v, 4, 7);
    sort2(&mut v, 3, 6);
    sort2(&mut v, 1, 4);
    sort2(&mut v, 2, 5);
    sort2(&mut v, 4, 7);
    sort2(&mut v, 4, 2);
    sort2(&mut v, 6, 4);
    sort2(&mut v, 4, 2);
    v[4]
}

/// Replaces isolated RGB impulses with their local 3x3 median.
///
/// # Arguments
///
/// - `&mut [f32]` - Interleaved RGB image modified in place.
/// - `&mut [f32]` - Reusable scratch copy of the source RGB plane.
/// - `usize` - Image width in pixels.
/// - `usize` - Image height in pixels.
fn reject_impulses(image: &mut [f32], scratch: &mut [f32], width: usize, height: usize) {
    scratch.copy_from_slice(image);
    let stride: usize = width * 3;
    let source: &[f32] = scratch;
    image
        .par_chunks_mut(stride)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [f32])| {
            let ym: usize = y.saturating_sub(1) * stride;
            let y0: usize = y * stride;
            let yp: usize = (y + 1).min(height - 1) * stride;
            let r_top: &[f32] = &source[ym..ym + stride];
            let r_mid: &[f32] = &source[y0..y0 + stride];
            let r_bot: &[f32] = &source[yp..yp + stride];
            for x in 0..width {
                let xm: usize = x.saturating_sub(1) * 3;
                let x0: usize = x * 3;
                let xp: usize = (x + 1).min(width - 1) * 3;
                for ch in 0..3 {
                    let n: [f32; 9] = [
                        r_top[xm + ch],
                        r_top[x0 + ch],
                        r_top[xp + ch],
                        r_mid[xm + ch],
                        r_mid[x0 + ch],
                        r_mid[xp + ch],
                        r_bot[xm + ch],
                        r_bot[x0 + ch],
                        r_bot[xp + ch],
                    ];
                    let value: f32 = n[4];
                    let med: f32 = median9(n);
                    let dev: f32 = ((n[0] - med).abs()
                        + (n[1] - med).abs()
                        + (n[2] - med).abs()
                        + (n[3] - med).abs()
                        + (n[4] - med).abs()
                        + (n[5] - med).abs()
                        + (n[6] - med).abs()
                        + (n[7] - med).abs()
                        + (n[8] - med).abs())
                        / 9.0;
                    let limit: f32 = 4.0 * dev.max(THRESHOLD);
                    if (value - med).abs() > limit {
                        out_row[x0 + ch] = med;
                    }
                }
            }
        });
}

/// Computes the horizontal five-tap symmetric B3 a-trous pass into a scratch buffer.
///
/// # Arguments
///
/// - `&[f32]` - Interleaved RGB source plane.
/// - `&mut [f32]` - Interleaved RGB horizontal scratch destination.
/// - `usize` - Image width in pixels.
/// - `usize` - Image height in pixels.
/// - `usize` - Current tap spacing.
fn atrous_horizontal(
    source: &[f32],
    horiz: &mut [f32],
    width: usize,
    height: usize,
    dilation: usize,
) {
    let _h: usize = height;
    let stride: usize = width * 3;
    let d1: usize = dilation;
    let d2: usize = dilation * 2;
    let d1_c: usize = d1 * 3;
    let d2_c: usize = d2 * 3;
    let w_i64: i64 = width as i64;
    let d_i64: i64 = dilation as i64;
    let left_end: usize = d2.min(width);
    let right_start: usize = width.saturating_sub(d2).max(left_end);
    horiz
        .par_chunks_mut(stride)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [f32])| {
            let src_row: &[f32] = &source[y * stride..(y + 1) * stride];
            for x in 0..left_end {
                let xi: i64 = x as i64;
                let xm2: usize = (xi - 2 * d_i64).clamp(0, w_i64 - 1) as usize * 3;
                let xm1: usize = (xi - d_i64).clamp(0, w_i64 - 1) as usize * 3;
                let x0: usize = x * 3;
                let xp1: usize = (xi + d_i64).clamp(0, w_i64 - 1) as usize * 3;
                let xp2: usize = (xi + 2 * d_i64).clamp(0, w_i64 - 1) as usize * 3;
                for ch in 0..3 {
                    out_row[x0 + ch] = K0 * (src_row[xm2 + ch] + src_row[xp2 + ch])
                        + K1 * (src_row[xm1 + ch] + src_row[xp1 + ch])
                        + K2 * src_row[x0 + ch];
                }
            }
            if left_end < right_start {
                let start_c: usize = left_end * 3;
                let end_c: usize = right_start * 3;
                let s_m2: &[f32] = &src_row[start_c - d2_c..end_c - d2_c];
                let s_m1: &[f32] = &src_row[start_c - d1_c..end_c - d1_c];
                let s_0: &[f32] = &src_row[start_c..end_c];
                let s_p1: &[f32] = &src_row[start_c + d1_c..end_c + d1_c];
                let s_p2: &[f32] = &src_row[start_c + d2_c..end_c + d2_c];
                let dst: &mut [f32] = &mut out_row[start_c..end_c];
                for i in 0..dst.len() {
                    dst[i] = K0 * (s_m2[i] + s_p2[i]) + K1 * (s_m1[i] + s_p1[i]) + K2 * s_0[i];
                }
            }
            for x in right_start..width {
                let xi: i64 = x as i64;
                let xm2: usize = (xi - 2 * d_i64).clamp(0, w_i64 - 1) as usize * 3;
                let xm1: usize = (xi - d_i64).clamp(0, w_i64 - 1) as usize * 3;
                let x0: usize = x * 3;
                let xp1: usize = (xi + d_i64).clamp(0, w_i64 - 1) as usize * 3;
                let xp2: usize = (xi + 2 * d_i64).clamp(0, w_i64 - 1) as usize * 3;
                for ch in 0..3 {
                    out_row[x0 + ch] = K0 * (src_row[xm2 + ch] + src_row[xp2 + ch])
                        + K1 * (src_row[xm1 + ch] + src_row[xp1 + ch])
                        + K2 * src_row[x0 + ch];
                }
            }
        });
}

/// Computes the vertical B3 pass and fuses weighted detail accumulation in one sweep.
///
/// # Arguments
///
/// - `&[f32]` - Horizontally filtered RGB scratch plane.
/// - `&[f32]` - Fine-scale RGB plane before smoothing.
/// - `&mut [f32]` - Coarse-scale RGB output plane.
/// - `&mut [f32]` - Running weighted detail accumulator.
/// - `(usize, usize)` - Image `(width, height)` in pixels.
/// - `usize` - Current tap spacing.
/// - `f32` - Band reconstruction gain multiplier.
fn atrous_vertical_accum(
    horiz: &[f32],
    current: &[f32],
    smooth: &mut [f32],
    accum: &mut [f32],
    dims: (usize, usize),
    dilation: usize,
    gain: f32,
) {
    let (width, height): (usize, usize) = dims;
    let stride: usize = width * 3;
    let h_i64: i64 = height as i64;
    let d_i64: i64 = dilation as i64;
    smooth
        .par_chunks_mut(stride)
        .zip(accum.par_chunks_mut(stride))
        .enumerate()
        .for_each(
            |(y, (sm_row, acc_row)): (usize, (&mut [f32], &mut [f32]))| {
                let yi: i64 = y as i64;
                let ym2: usize = (yi - 2 * d_i64).clamp(0, h_i64 - 1) as usize * stride;
                let ym1: usize = (yi - d_i64).clamp(0, h_i64 - 1) as usize * stride;
                let y0: usize = y * stride;
                let yp1: usize = (yi + d_i64).clamp(0, h_i64 - 1) as usize * stride;
                let yp2: usize = (yi + 2 * d_i64).clamp(0, h_i64 - 1) as usize * stride;
                let r_m2: &[f32] = &horiz[ym2..ym2 + stride];
                let r_m1: &[f32] = &horiz[ym1..ym1 + stride];
                let r_0: &[f32] = &horiz[y0..y0 + stride];
                let r_p1: &[f32] = &horiz[yp1..yp1 + stride];
                let r_p2: &[f32] = &horiz[yp2..yp2 + stride];
                let cur_row: &[f32] = &current[y0..y0 + stride];
                for i in 0..stride {
                    let s: f32 = K0 * (r_m2[i] + r_p2[i]) + K1 * (r_m1[i] + r_p1[i]) + K2 * r_0[i];
                    sm_row[i] = s;
                    acc_row[i] += gain * (cur_row[i] - s);
                }
            },
        );
}

/// Computes the vertical B3 pass and soft-thresholded detail coefficients in one sweep.
///
/// # Arguments
///
/// - `&[f32]` - Horizontally filtered RGB scratch plane.
/// - `&[f32]` - Fine-scale RGB plane.
/// - `&mut [f32]` - Coarse-scale RGB output plane.
/// - `&mut [f32]` - Soft-thresholded detail plane.
/// - `(usize, usize)` - Image `(width, height)` in pixels.
/// - `usize` - Current tap spacing.
/// - `f32` - Soft-threshold magnitude.
fn atrous_vertical_detail(
    horiz: &[f32],
    current: &[f32],
    smooth: &mut [f32],
    detail: &mut [f32],
    dims: (usize, usize),
    dilation: usize,
    threshold: f32,
) {
    let (width, height): (usize, usize) = dims;
    let stride: usize = width * 3;
    let h_i64: i64 = height as i64;
    let d_i64: i64 = dilation as i64;
    smooth
        .par_chunks_mut(stride)
        .zip(detail.par_chunks_mut(stride))
        .enumerate()
        .for_each(
            |(y, (sm_row, det_row)): (usize, (&mut [f32], &mut [f32]))| {
                let yi: i64 = y as i64;
                let ym2: usize = (yi - 2 * d_i64).clamp(0, h_i64 - 1) as usize * stride;
                let ym1: usize = (yi - d_i64).clamp(0, h_i64 - 1) as usize * stride;
                let y0: usize = y * stride;
                let yp1: usize = (yi + d_i64).clamp(0, h_i64 - 1) as usize * stride;
                let yp2: usize = (yi + 2 * d_i64).clamp(0, h_i64 - 1) as usize * stride;
                let r_m2: &[f32] = &horiz[ym2..ym2 + stride];
                let r_m1: &[f32] = &horiz[ym1..ym1 + stride];
                let r_0: &[f32] = &horiz[y0..y0 + stride];
                let r_p1: &[f32] = &horiz[yp1..yp1 + stride];
                let r_p2: &[f32] = &horiz[yp2..yp2 + stride];
                let cur_row: &[f32] = &current[y0..y0 + stride];
                for i in 0..stride {
                    let s: f32 = K0 * (r_m2[i] + r_p2[i]) + K1 * (r_m1[i] + r_p1[i]) + K2 * r_0[i];
                    sm_row[i] = s;
                    let coeff: f32 = cur_row[i] - s;
                    let mag: f32 = coeff.abs();
                    det_row[i] = if mag > threshold {
                        coeff.signum() * (mag - threshold)
                    } else {
                        0.0
                    };
                }
            },
        );
}

/// Filters isolated detail spikes and accumulates surviving band energy directly.
///
/// # Arguments
///
/// - `&[f32]` - Interleaved RGB detail coefficients.
/// - `&mut [f32]` - Running weighted detail accumulator.
/// - `usize` - Image width in pixels.
/// - `usize` - Image height in pixels.
/// - `usize` - Current wavelet dilation.
/// - `f32` - Band reconstruction gain multiplier.
fn reject_isolated_accum(
    detail: &[f32],
    accum: &mut [f32],
    width: usize,
    height: usize,
    dilation: usize,
    gain: f32,
) {
    let stride: usize = width * 3;
    let h_i64: i64 = height as i64;
    let w_i64: i64 = width as i64;
    let d_i64: i64 = dilation as i64;
    let margin: usize = (dilation * 2).min(width);
    let right_start: usize = width.saturating_sub(dilation * 2).max(margin);
    let d1_c: usize = dilation * 3;
    let d2_c: usize = dilation * 6;
    accum
        .par_chunks_mut(stride)
        .enumerate()
        .for_each(|(y, acc_row): (usize, &mut [f32])| {
            let yi: i64 = y as i64;
            let rows: [&[f32]; 5] = [
                {
                    let r: usize = (yi - 2 * d_i64).clamp(0, h_i64 - 1) as usize * stride;
                    &detail[r..r + stride]
                },
                {
                    let r: usize = (yi - d_i64).clamp(0, h_i64 - 1) as usize * stride;
                    &detail[r..r + stride]
                },
                &detail[y * stride..(y + 1) * stride],
                {
                    let r: usize = (yi + d_i64).clamp(0, h_i64 - 1) as usize * stride;
                    &detail[r..r + stride]
                },
                {
                    let r: usize = (yi + 2 * d_i64).clamp(0, h_i64 - 1) as usize * stride;
                    &detail[r..r + stride]
                },
            ];
            for x in 0..width {
                let x0: usize = x * 3;
                let cols: [usize; 5] = if x >= margin && x < right_start {
                    [x0 - d2_c, x0 - d1_c, x0, x0 + d1_c, x0 + d2_c]
                } else {
                    let xi: i64 = x as i64;
                    [
                        (xi - 2 * d_i64).clamp(0, w_i64 - 1) as usize * 3,
                        (xi - d_i64).clamp(0, w_i64 - 1) as usize * 3,
                        x0,
                        (xi + d_i64).clamp(0, w_i64 - 1) as usize * 3,
                        (xi + 2 * d_i64).clamp(0, w_i64 - 1) as usize * 3,
                    ]
                };
                for ch in 0..3 {
                    let coeff: f32 = rows[2][x0 + ch];
                    let mag: f32 = coeff.abs();
                    if mag <= THRESHOLD {
                        acc_row[x0 + ch] += gain * coeff;
                        continue;
                    }
                    let limit: f32 = (mag - THRESHOLD) * 0.125;
                    let mut below: usize = 0;
                    let mut keep: usize = 0;
                    let mut rejected: bool = false;
                    'scan: for row in rows {
                        for col in cols {
                            if row[col + ch].abs() < limit {
                                below += 1;
                                if below == 13 {
                                    rejected = true;
                                    break 'scan;
                                }
                            } else {
                                keep += 1;
                                if keep == 13 {
                                    break 'scan;
                                }
                            }
                        }
                    }
                    if !rejected {
                        acc_row[x0 + ch] += gain * coeff;
                    }
                }
            }
        });
}
