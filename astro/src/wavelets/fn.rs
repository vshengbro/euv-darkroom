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
    let total: usize = count * 3;
    let src_pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..count];
    let mut current: Vec<f32> = vec![0.0; total];
    let mut smooth: Vec<f32> = vec![0.0; total];
    let mut accum: Vec<f32> = vec![0.0; total];
    let mut detail: Vec<f32> = if denoise > 0.0 {
        vec![0.0; total]
    } else {
        Vec::new()
    };
    let strip: usize = (h / 8).clamp(8, 32);
    let deint_chunk: usize = w * (h / 16).clamp(8, 64);
    let target_init: &mut [f32] = if denoise > 0.0 {
        &mut smooth
    } else {
        &mut current
    };
    target_init.par_chunks_mut(count).enumerate().for_each(
        |(ch, ch_plane): (usize, &mut [f32])| {
            for (slot, p) in ch_plane.iter_mut().zip(src_pixels.iter()) {
                *slot = if p[ch].is_finite() { p[ch] } else { 0.0 };
            }
        },
    );
    if denoise > 0.0 {
        reject_impulses_planes(&smooth, &mut current, w, h);
    }
    let threshold: f32 = denoise.max(0.0) * THRESHOLD;
    let mut horiz: Vec<f32> = Vec::new();
    let mut dilation: usize = 1;
    for &raw_gain in gains.iter().take(LEVELS) {
        let gain: f32 = 1.0 + raw_gain.clamp(-1.0, 32.0);
        if dilation <= 8 {
            if denoise > 0.0 {
                atrous_hv_detail_planes(
                    &current,
                    &mut smooth,
                    &mut detail,
                    (w, h, strip),
                    (dilation, threshold),
                );
                reject_isolated_planes(&detail, &mut accum, w, h, dilation, gain);
            } else {
                atrous_hv_accum_planes(
                    &current,
                    &mut smooth,
                    &mut accum,
                    (w, h, strip),
                    (dilation, gain),
                );
            }
        } else {
            if horiz.is_empty() {
                horiz.resize(total, 0.0);
            }
            atrous_h_planes(&current, &mut horiz, w, h, dilation);
            if denoise > 0.0 {
                atrous_v_detail_planes(
                    &horiz,
                    &current,
                    &mut smooth,
                    &mut detail,
                    (w, h),
                    dilation,
                    threshold,
                );
                reject_isolated_planes(&detail, &mut accum, w, h, dilation, gain);
            } else {
                atrous_v_accum_planes(
                    &horiz,
                    &current,
                    &mut smooth,
                    &mut accum,
                    (w, h),
                    dilation,
                    gain,
                );
            }
        }
        swap(&mut current, &mut smooth);
        dilation *= 2;
    }
    let mut output: Rgba32FImage = Rgba32FImage::new(width, height);
    let dst_pixels: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count];
    dst_pixels.par_chunks_mut(deint_chunk).enumerate().for_each(
        |(ci, dst_chunk): (usize, &mut [[f32; 4]])| {
            let start: usize = ci * deint_chunk;
            let len: usize = dst_chunk.len();
            let cr: &[f32] = &current[start..start + len];
            let cg: &[f32] = &current[count + start..count + start + len];
            let cb: &[f32] = &current[count * 2 + start..count * 2 + start + len];
            let ar: &[f32] = &accum[start..start + len];
            let ag: &[f32] = &accum[count + start..count + start + len];
            let ab: &[f32] = &accum[count * 2 + start..count * 2 + start + len];
            let sp: &[[f32; 4]] = &src_pixels[start..start + len];
            for i in 0..len {
                dst_chunk[i] = [cr[i] + ar[i], cg[i] + ag[i], cb[i] + ab[i], sp[i][3]];
            }
        },
    );
    output
}

/// Computes the exact median of nine scalars using a register-only sorting network.
///
/// # Arguments
///
/// - `[f32; 9]` - Nine neighborhood samples.
///
/// # Returns
///
/// - `f32` - Exact fifth order statistic.
fn median9_reg(n: [f32; 9]) -> f32 {
    let (mut a0, mut a1, mut a2): (f32, f32, f32) = (n[0], n[1], n[2]);
    let (mut a3, mut a4, mut a5): (f32, f32, f32) = (n[3], n[4], n[5]);
    let (mut a6, mut a7, mut a8): (f32, f32, f32) = (n[6], n[7], n[8]);
    let (t0, t1): (f32, f32) = (a1.min(a2), a1.max(a2));
    a1 = t0;
    a2 = t1;
    let (t0, t1): (f32, f32) = (a4.min(a5), a4.max(a5));
    a4 = t0;
    a5 = t1;
    let (t0, t1): (f32, f32) = (a7.min(a8), a7.max(a8));
    a7 = t0;
    a8 = t1;
    let (t0, t1): (f32, f32) = (a0.min(a1), a0.max(a1));
    a0 = t0;
    a1 = t1;
    let (t0, t1): (f32, f32) = (a3.min(a4), a3.max(a4));
    a3 = t0;
    a4 = t1;
    let (t0, t1): (f32, f32) = (a6.min(a7), a6.max(a7));
    a6 = t0;
    a7 = t1;
    let (t0, t1): (f32, f32) = (a1.min(a2), a1.max(a2));
    a1 = t0;
    a2 = t1;
    let (t0, t1): (f32, f32) = (a4.min(a5), a4.max(a5));
    a4 = t0;
    a5 = t1;
    let (t0, t1): (f32, f32) = (a7.min(a8), a7.max(a8));
    a7 = t0;
    a8 = t1;
    let (t0, t1): (f32, f32) = (a0.min(a3), a0.max(a3));
    a0 = t0;
    a3 = t1;
    let (t0, t1): (f32, f32) = (a5.min(a8), a5.max(a8));
    a5 = t0;
    a8 = t1;
    let (t0, t1): (f32, f32) = (a4.min(a7), a4.max(a7));
    a4 = t0;
    a7 = t1;
    let (t0, t1): (f32, f32) = (a3.min(a6), a3.max(a6));
    a3 = t0;
    a6 = t1;
    let (t0, t1): (f32, f32) = (a1.min(a4), a1.max(a4));
    a1 = t0;
    a4 = t1;
    let (t0, t1): (f32, f32) = (a2.min(a5), a2.max(a5));
    a2 = t0;
    a5 = t1;
    let (t0, t1): (f32, f32) = (a4.min(a7), a4.max(a7));
    a4 = t0;
    a7 = t1;
    let (t0, t1): (f32, f32) = (a4.min(a2), a4.max(a2));
    a4 = t0;
    a2 = t1;
    let (t0, t1): (f32, f32) = (a6.min(a4), a6.max(a4));
    a6 = t0;
    a4 = t1;
    let _unused: (f32, f32, f32, f32, f32, f32, f32) = (a0, a1, a3, a5, a6, a7, a8);
    a4.min(a2)
}

/// Replaces isolated impulses from source planes into destination planes in one parallel dispatch.
///
/// # Arguments
///
/// - `&[f32]` - Three stacked input channel planes.
/// - `&mut [f32]` - Three stacked output channel planes.
/// - `usize` - Image width.
/// - `usize` - Image height.
fn reject_impulses_planes(source: &[f32], dest: &mut [f32], width: usize, height: usize) {
    let count: usize = width * height;
    let fast_span: f32 = 4.0 * THRESHOLD;
    let last_x: usize = width - 1;
    let last_y: usize = height - 1;
    let strip: usize = (height * 3 / 24).clamp(8, 64);
    dest.par_chunks_mut(width * strip)
        .enumerate()
        .for_each(|(si, block): (usize, &mut [f32])| {
            let row_start: usize = si * strip;
            let rows_in_block: usize = block.len() / width;
            for ry in 0..rows_in_block {
                let g_row: usize = row_start + ry;
                let ch_base: usize = (g_row / height) * count;
                let y: usize = g_row % height;
                let r_top: &[f32] = &source[ch_base + y.saturating_sub(1) * width..][..width];
                let r_mid: &[f32] = &source[ch_base + y * width..][..width];
                let r_bot: &[f32] = &source[ch_base + (y + 1).min(last_y) * width..][..width];
                let out_row: &mut [f32] = &mut block[ry * width..(ry + 1) * width];
                for x in 0..width {
                    let xm: usize = x.saturating_sub(1);
                    let xp: usize = (x + 1).min(last_x);
                    let n: [f32; 9] = [
                        r_top[xm], r_top[x], r_top[xp], r_mid[xm], r_mid[x], r_mid[xp], r_bot[xm],
                        r_bot[x], r_bot[xp],
                    ];
                    let lo: f32 = n[0]
                        .min(n[1])
                        .min(n[2])
                        .min(n[3])
                        .min(n[4])
                        .min(n[5])
                        .min(n[6])
                        .min(n[7])
                        .min(n[8]);
                    let hi: f32 = n[0]
                        .max(n[1])
                        .max(n[2])
                        .max(n[3])
                        .max(n[4])
                        .max(n[5])
                        .max(n[6])
                        .max(n[7])
                        .max(n[8]);
                    if hi - lo <= fast_span {
                        out_row[x] = n[4];
                        continue;
                    }
                    let med: f32 = median9_reg(n);
                    let diff: f32 = (n[4] - med).abs();
                    if diff <= fast_span {
                        out_row[x] = n[4];
                        continue;
                    }
                    let dev: f32 = ((n[0] - med).abs()
                        + (n[1] - med).abs()
                        + (n[2] - med).abs()
                        + (n[3] - med).abs()
                        + diff
                        + (n[5] - med).abs()
                        + (n[6] - med).abs()
                        + (n[7] - med).abs()
                        + (n[8] - med).abs())
                        * (1.0 / 9.0);
                    out_row[x] = if diff > 4.0 * dev.max(THRESHOLD) {
                        med
                    } else {
                        n[4]
                    };
                }
            }
        });
}

/// Applies unit-stride horizontal B3 a-trous smoothing to one row.
///
/// # Arguments
///
/// - `&[f32]` - Input row slice.
/// - `&mut [f32]` - Output horizontally smoothed row slice.
/// - `usize` - Tap dilation spacing.
fn atrous_h_row(src_row: &[f32], out_row: &mut [f32], dilation: usize) {
    let width: usize = src_row.len();
    let d1: usize = dilation;
    let d2: usize = dilation * 2;
    let w_i64: i64 = width as i64;
    let d_i64: i64 = dilation as i64;
    let left_end: usize = d2.min(width);
    let right_start: usize = width.saturating_sub(d2).max(left_end);
    for x in 0..left_end {
        let xi: i64 = x as i64;
        let m2: f32 = src_row[(xi - 2 * d_i64).clamp(0, w_i64 - 1) as usize];
        let m1: f32 = src_row[(xi - d_i64).clamp(0, w_i64 - 1) as usize];
        let p1: f32 = src_row[(xi + d_i64).clamp(0, w_i64 - 1) as usize];
        let p2: f32 = src_row[(xi + 2 * d_i64).clamp(0, w_i64 - 1) as usize];
        out_row[x] = K0 * (m2 + p2) + K1 * (m1 + p1) + K2 * src_row[x];
    }
    if left_end < right_start {
        let s_m2: &[f32] = &src_row[left_end - d2..right_start - d2];
        let s_m1: &[f32] = &src_row[left_end - d1..right_start - d1];
        let s_0: &[f32] = &src_row[left_end..right_start];
        let s_p1: &[f32] = &src_row[left_end + d1..right_start + d1];
        let s_p2: &[f32] = &src_row[left_end + d2..right_start + d2];
        let dst: &mut [f32] = &mut out_row[left_end..right_start];
        for i in 0..dst.len() {
            dst[i] = K0 * (s_m2[i] + s_p2[i]) + K1 * (s_m1[i] + s_p1[i]) + K2 * s_0[i];
        }
    }
    for x in right_start..width {
        let xi: i64 = x as i64;
        let m2: f32 = src_row[(xi - 2 * d_i64).clamp(0, w_i64 - 1) as usize];
        let m1: f32 = src_row[(xi - d_i64).clamp(0, w_i64 - 1) as usize];
        let p1: f32 = src_row[(xi + d_i64).clamp(0, w_i64 - 1) as usize];
        let p2: f32 = src_row[(xi + 2 * d_i64).clamp(0, w_i64 - 1) as usize];
        out_row[x] = K0 * (m2 + p2) + K1 * (m1 + p1) + K2 * src_row[x];
    }
}

/// Fuses horizontal + vertical B3 smoothing and detail accumulation in L1-resident strips across planes.
///
/// # Arguments
///
/// - `&[f32]` - Three stacked input planes.
/// - `&mut [f32]` - Three stacked coarse destination planes.
/// - `&mut [f32]` - Three stacked weighted detail accumulators.
/// - `(usize, usize, usize)` - `(width, height, strip_rows)`.
/// - `(usize, f32)` - `(dilation, gain)`.
fn atrous_hv_accum_planes(
    current: &[f32],
    smooth: &mut [f32],
    accum: &mut [f32],
    dims: (usize, usize, usize),
    params: (usize, f32),
) {
    let (width, height, strip): (usize, usize, usize) = dims;
    let (dilation, gain): (usize, f32) = params;
    let d1: usize = dilation;
    let d2: usize = dilation * 2;
    let last_y: usize = height - 1;
    let count: usize = width * height;
    let tile_cap: usize = (strip + 2 * d2) * width;
    let mut blocks: Vec<(usize, usize, &mut [f32], &mut [f32])> =
        Vec::with_capacity(3 * height.div_ceil(strip));
    let mut rem_sm: &mut [f32] = smooth;
    let mut rem_ac: &mut [f32] = accum;
    for ch in 0..3_usize {
        let (sm_ch, sm_rest): (&mut [f32], &mut [f32]) = rem_sm.split_at_mut(count);
        let (ac_ch, ac_rest): (&mut [f32], &mut [f32]) = rem_ac.split_at_mut(count);
        rem_sm = sm_rest;
        rem_ac = ac_rest;
        let mut sm_cur: &mut [f32] = sm_ch;
        let mut ac_cur: &mut [f32] = ac_ch;
        let mut y0: usize = 0;
        while y0 < height {
            let rows: usize = strip.min(height - y0);
            let len: usize = rows * width;
            let (sm_b, sm_t): (&mut [f32], &mut [f32]) = sm_cur.split_at_mut(len);
            let (ac_b, ac_t): (&mut [f32], &mut [f32]) = ac_cur.split_at_mut(len);
            blocks.push((ch, y0, sm_b, ac_b));
            sm_cur = sm_t;
            ac_cur = ac_t;
            y0 += rows;
        }
    }
    blocks.into_par_iter().for_each_init(
        || vec![0.0_f32; tile_cap],
        |tile: &mut Vec<f32>, (ch, y0, sm_blk, acc_blk): (usize, usize, &mut [f32], &mut [f32])| {
            let rows: usize = sm_blk.len() / width;
            let y1: usize = y0 + rows;
            let hy0: usize = y0.saturating_sub(d2);
            let hy1: usize = (y1 - 1 + d2).min(last_y);
            let ch_base: usize = ch * count;
            for sy in hy0..=hy1 {
                let src_row: &[f32] = &current[ch_base + sy * width..ch_base + (sy + 1) * width];
                let dst_off: usize = (sy - hy0) * width;
                atrous_h_row(src_row, &mut tile[dst_off..dst_off + width], dilation);
            }
            for ry in 0..rows {
                let y: usize = y0 + ry;
                let r_m2: &[f32] = &tile[(y.saturating_sub(d2) - hy0) * width..][..width];
                let r_m1: &[f32] = &tile[(y.saturating_sub(d1) - hy0) * width..][..width];
                let r_0: &[f32] = &tile[(y - hy0) * width..][..width];
                let r_p1: &[f32] = &tile[((y + d1).min(last_y) - hy0) * width..][..width];
                let r_p2: &[f32] = &tile[((y + d2).min(last_y) - hy0) * width..][..width];
                let cur_row: &[f32] = &current[ch_base + y * width..ch_base + (y + 1) * width];
                let sm_row: &mut [f32] = &mut sm_blk[ry * width..(ry + 1) * width];
                let acc_row: &mut [f32] = &mut acc_blk[ry * width..(ry + 1) * width];
                for x in 0..width {
                    let s: f32 = K0 * (r_m2[x] + r_p2[x]) + K1 * (r_m1[x] + r_p1[x]) + K2 * r_0[x];
                    sm_row[x] = s;
                    acc_row[x] += gain * (cur_row[x] - s);
                }
            }
        },
    );
}

/// Fuses horizontal + vertical B3 smoothing and soft-threshold detail extraction in L1 strips.
///
/// # Arguments
///
/// - `&[f32]` - Three stacked input planes.
/// - `&mut [f32]` - Three stacked coarse destination planes.
/// - `&mut [f32]` - Three stacked soft-thresholded detail planes.
/// - `(usize, usize, usize)` - `(width, height, strip_rows)`.
/// - `(usize, f32)` - `(dilation, threshold)`.
fn atrous_hv_detail_planes(
    current: &[f32],
    smooth: &mut [f32],
    detail: &mut [f32],
    dims: (usize, usize, usize),
    params: (usize, f32),
) {
    let (width, height, strip): (usize, usize, usize) = dims;
    let (dilation, threshold): (usize, f32) = params;
    let d1: usize = dilation;
    let d2: usize = dilation * 2;
    let last_y: usize = height - 1;
    let count: usize = width * height;
    let tile_cap: usize = (strip + 2 * d2) * width;
    let mut blocks: Vec<(usize, usize, &mut [f32], &mut [f32])> =
        Vec::with_capacity(3 * height.div_ceil(strip));
    let mut rem_sm: &mut [f32] = smooth;
    let mut rem_dt: &mut [f32] = detail;
    for ch in 0..3_usize {
        let (sm_ch, sm_rest): (&mut [f32], &mut [f32]) = rem_sm.split_at_mut(count);
        let (dt_ch, dt_rest): (&mut [f32], &mut [f32]) = rem_dt.split_at_mut(count);
        rem_sm = sm_rest;
        rem_dt = dt_rest;
        let mut sm_cur: &mut [f32] = sm_ch;
        let mut dt_cur: &mut [f32] = dt_ch;
        let mut y0: usize = 0;
        while y0 < height {
            let rows: usize = strip.min(height - y0);
            let len: usize = rows * width;
            let (sm_b, sm_t): (&mut [f32], &mut [f32]) = sm_cur.split_at_mut(len);
            let (dt_b, dt_t): (&mut [f32], &mut [f32]) = dt_cur.split_at_mut(len);
            blocks.push((ch, y0, sm_b, dt_b));
            sm_cur = sm_t;
            dt_cur = dt_t;
            y0 += rows;
        }
    }
    blocks.into_par_iter().for_each_init(
        || vec![0.0_f32; tile_cap],
        |tile: &mut Vec<f32>, (ch, y0, sm_blk, det_blk): (usize, usize, &mut [f32], &mut [f32])| {
            let rows: usize = sm_blk.len() / width;
            let y1: usize = y0 + rows;
            let hy0: usize = y0.saturating_sub(d2);
            let hy1: usize = (y1 - 1 + d2).min(last_y);
            let ch_base: usize = ch * count;
            for sy in hy0..=hy1 {
                let src_row: &[f32] = &current[ch_base + sy * width..ch_base + (sy + 1) * width];
                let dst_off: usize = (sy - hy0) * width;
                atrous_h_row(src_row, &mut tile[dst_off..dst_off + width], dilation);
            }
            for ry in 0..rows {
                let y: usize = y0 + ry;
                let r_m2: &[f32] = &tile[(y.saturating_sub(d2) - hy0) * width..][..width];
                let r_m1: &[f32] = &tile[(y.saturating_sub(d1) - hy0) * width..][..width];
                let r_0: &[f32] = &tile[(y - hy0) * width..][..width];
                let r_p1: &[f32] = &tile[((y + d1).min(last_y) - hy0) * width..][..width];
                let r_p2: &[f32] = &tile[((y + d2).min(last_y) - hy0) * width..][..width];
                let cur_row: &[f32] = &current[ch_base + y * width..ch_base + (y + 1) * width];
                let sm_row: &mut [f32] = &mut sm_blk[ry * width..(ry + 1) * width];
                let det_row: &mut [f32] = &mut det_blk[ry * width..(ry + 1) * width];
                for x in 0..width {
                    let s: f32 = K0 * (r_m2[x] + r_p2[x]) + K1 * (r_m1[x] + r_p1[x]) + K2 * r_0[x];
                    sm_row[x] = s;
                    let coeff: f32 = cur_row[x] - s;
                    let mag: f32 = coeff.abs();
                    det_row[x] = if mag > threshold {
                        coeff.signum() * (mag - threshold)
                    } else {
                        0.0
                    };
                }
            }
        },
    );
}

/// Performs unit-stride horizontal B3 a-trous smoothing across all three planes in one dispatch.
///
/// # Arguments
///
/// - `&[f32]` - Three stacked input planes.
/// - `&mut [f32]` - Three stacked horizontal output planes.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `usize` - Tap dilation spacing.
fn atrous_h_planes(
    source: &[f32],
    horiz: &mut [f32],
    width: usize,
    height: usize,
    dilation: usize,
) {
    let strip: usize = (height * 3 / 24).clamp(8, 64);
    horiz
        .par_chunks_mut(width * strip)
        .enumerate()
        .for_each(|(si, block): (usize, &mut [f32])| {
            let row_start: usize = si * strip;
            let rows_in_block: usize = block.len() / width;
            for ry in 0..rows_in_block {
                let g_row: usize = row_start + ry;
                atrous_h_row(
                    &source[g_row * width..(g_row + 1) * width],
                    &mut block[ry * width..(ry + 1) * width],
                    dilation,
                );
            }
        });
}

/// Performs vertical B3 smoothing fused with detail accumulation across all three planes.
///
/// # Arguments
///
/// - `&[f32]` - Three stacked horizontal planes.
/// - `&[f32]` - Three stacked fine-scale planes.
/// - `&mut [f32]` - Three stacked coarse-scale output planes.
/// - `&mut [f32]` - Three stacked weighted detail accumulators.
/// - `(usize, usize)` - Image `(width, height)`.
/// - `usize` - Tap dilation spacing.
/// - `f32` - Band reconstruction gain multiplier.
fn atrous_v_accum_planes(
    horiz: &[f32],
    current: &[f32],
    smooth: &mut [f32],
    accum: &mut [f32],
    dims: (usize, usize),
    dilation: usize,
    gain: f32,
) {
    let (width, height): (usize, usize) = dims;
    let count: usize = width * height;
    let d1: usize = dilation;
    let d2: usize = dilation * 2;
    let last_y: usize = height - 1;
    let strip: usize = (height * 3 / 24).clamp(8, 64);
    smooth
        .par_chunks_mut(width * strip)
        .zip(accum.par_chunks_mut(width * strip))
        .enumerate()
        .for_each(
            |(si, (sm_blk, acc_blk)): (usize, (&mut [f32], &mut [f32]))| {
                let row_start: usize = si * strip;
                let rows_in_block: usize = sm_blk.len() / width;
                for ry in 0..rows_in_block {
                    let g_row: usize = row_start + ry;
                    let ch_base: usize = (g_row / height) * count;
                    let y: usize = g_row % height;
                    let r_m2: &[f32] = &horiz[ch_base + y.saturating_sub(d2) * width..][..width];
                    let r_m1: &[f32] = &horiz[ch_base + y.saturating_sub(d1) * width..][..width];
                    let r_0: &[f32] = &horiz[ch_base + y * width..][..width];
                    let r_p1: &[f32] = &horiz[ch_base + (y + d1).min(last_y) * width..][..width];
                    let r_p2: &[f32] = &horiz[ch_base + (y + d2).min(last_y) * width..][..width];
                    let cur_row: &[f32] = &current[ch_base + y * width..][..width];
                    let sm_row: &mut [f32] = &mut sm_blk[ry * width..(ry + 1) * width];
                    let acc_row: &mut [f32] = &mut acc_blk[ry * width..(ry + 1) * width];
                    for x in 0..width {
                        let s: f32 =
                            K0 * (r_m2[x] + r_p2[x]) + K1 * (r_m1[x] + r_p1[x]) + K2 * r_0[x];
                        sm_row[x] = s;
                        acc_row[x] += gain * (cur_row[x] - s);
                    }
                }
            },
        );
}

/// Performs vertical B3 smoothing fused with soft-threshold detail extraction across all three planes.
///
/// # Arguments
///
/// - `&[f32]` - Three stacked horizontal planes.
/// - `&[f32]` - Three stacked fine-scale planes.
/// - `&mut [f32]` - Three stacked coarse-scale output planes.
/// - `&mut [f32]` - Three stacked soft-thresholded detail planes.
/// - `(usize, usize)` - Image `(width, height)`.
/// - `usize` - Tap dilation spacing.
/// - `f32` - Soft-threshold level.
fn atrous_v_detail_planes(
    horiz: &[f32],
    current: &[f32],
    smooth: &mut [f32],
    detail: &mut [f32],
    dims: (usize, usize),
    dilation: usize,
    threshold: f32,
) {
    let (width, height): (usize, usize) = dims;
    let count: usize = width * height;
    let d1: usize = dilation;
    let d2: usize = dilation * 2;
    let last_y: usize = height - 1;
    let strip: usize = (height * 3 / 24).clamp(8, 64);
    smooth
        .par_chunks_mut(width * strip)
        .zip(detail.par_chunks_mut(width * strip))
        .enumerate()
        .for_each(
            |(si, (sm_blk, det_blk)): (usize, (&mut [f32], &mut [f32]))| {
                let row_start: usize = si * strip;
                let rows_in_block: usize = sm_blk.len() / width;
                for ry in 0..rows_in_block {
                    let g_row: usize = row_start + ry;
                    let ch_base: usize = (g_row / height) * count;
                    let y: usize = g_row % height;
                    let r_m2: &[f32] = &horiz[ch_base + y.saturating_sub(d2) * width..][..width];
                    let r_m1: &[f32] = &horiz[ch_base + y.saturating_sub(d1) * width..][..width];
                    let r_0: &[f32] = &horiz[ch_base + y * width..][..width];
                    let r_p1: &[f32] = &horiz[ch_base + (y + d1).min(last_y) * width..][..width];
                    let r_p2: &[f32] = &horiz[ch_base + (y + d2).min(last_y) * width..][..width];
                    let cur_row: &[f32] = &current[ch_base + y * width..][..width];
                    let sm_row: &mut [f32] = &mut sm_blk[ry * width..(ry + 1) * width];
                    let det_row: &mut [f32] = &mut det_blk[ry * width..(ry + 1) * width];
                    for x in 0..width {
                        let s: f32 =
                            K0 * (r_m2[x] + r_p2[x]) + K1 * (r_m1[x] + r_p1[x]) + K2 * r_0[x];
                        sm_row[x] = s;
                        let coeff: f32 = cur_row[x] - s;
                        let mag: f32 = coeff.abs();
                        det_row[x] = if mag > threshold {
                            coeff.signum() * (mag - threshold)
                        } else {
                            0.0
                        };
                    }
                }
            },
        );
}

/// Rejects isolated detail spikes and accumulates surviving coefficients across all three planes.
///
/// # Arguments
///
/// - `&[f32]` - Three stacked detail planes.
/// - `&mut [f32]` - Three stacked weighted detail accumulators.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `usize` - Current tap dilation.
/// - `f32` - Band reconstruction gain multiplier.
fn reject_isolated_planes(
    detail: &[f32],
    accum: &mut [f32],
    width: usize,
    height: usize,
    dilation: usize,
    gain: f32,
) {
    let count: usize = width * height;
    let last_y: usize = height - 1;
    let w_i64: i64 = width as i64;
    let d_i64: i64 = dilation as i64;
    let d1: usize = dilation;
    let d2: usize = dilation * 2;
    let margin: usize = d2.min(width);
    let right_start: usize = width.saturating_sub(d2).max(margin);
    let strip: usize = (height * 3 / 24).clamp(8, 64);
    accum
        .par_chunks_mut(width * strip)
        .enumerate()
        .for_each(|(si, block): (usize, &mut [f32])| {
            let row_start: usize = si * strip;
            let rows_in_block: usize = block.len() / width;
            for ry in 0..rows_in_block {
                let g_row: usize = row_start + ry;
                let ch_base: usize = (g_row / height) * count;
                let y: usize = g_row % height;
                let rows: [&[f32]; 5] = [
                    &detail[ch_base + y.saturating_sub(d2) * width..][..width],
                    &detail[ch_base + y.saturating_sub(d1) * width..][..width],
                    &detail[ch_base + y * width..][..width],
                    &detail[ch_base + (y + d1).min(last_y) * width..][..width],
                    &detail[ch_base + (y + d2).min(last_y) * width..][..width],
                ];
                let center_row: &[f32] = rows[2];
                let acc_row: &mut [f32] = &mut block[ry * width..(ry + 1) * width];
                for x in 0..width {
                    let coeff: f32 = center_row[x];
                    if coeff == 0.0 {
                        continue;
                    }
                    let mag: f32 = coeff.abs();
                    if mag <= THRESHOLD {
                        acc_row[x] += gain * coeff;
                        continue;
                    }
                    let cols: [usize; 5] = if x >= margin && x < right_start {
                        [x - d2, x - d1, x, x + d1, x + d2]
                    } else {
                        let xi: i64 = x as i64;
                        [
                            (xi - 2 * d_i64).clamp(0, w_i64 - 1) as usize,
                            (xi - d_i64).clamp(0, w_i64 - 1) as usize,
                            x,
                            (xi + d_i64).clamp(0, w_i64 - 1) as usize,
                            (xi + 2 * d_i64).clamp(0, w_i64 - 1) as usize,
                        ]
                    };
                    let limit: f32 = (mag - THRESHOLD) * 0.125;
                    let mut below: usize = 0;
                    let mut keep: usize = 0;
                    let mut rejected: bool = false;
                    'scan: for row in rows {
                        for col in cols {
                            if row[col].abs() < limit {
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
                        acc_row[x] += gain * coeff;
                    }
                }
            }
        });
}
