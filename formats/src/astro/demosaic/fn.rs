use super::*;

/// Sample a single-channel sensor plane with mirror-clamped boundary reflection.
///
/// # Arguments
/// - `&[f32]` - Row-major sensor samples.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `isize` - Signed column coordinate.
/// - `isize` - Signed row coordinate.
///
/// # Returns
/// `f32` - Reflected in-bounds sensor value.
fn sample_mirror(samples: &[f32], w: usize, h: usize, x: isize, y: isize) -> f32 {
    let rx: usize = reflect_index(x, w);
    let ry: usize = reflect_index(y, h);
    samples[ry * w + rx]
}

/// Reflect a signed coordinate across `[0, len - 1]` preserving Bayer/X-Trans parity on 2-pixel offsets.
///
/// # Arguments
/// - `isize` - Signed coordinate.
/// - `usize` - Axis length (must be >= 1).
///
/// # Returns
/// `usize` - Clamped reflected index in `0..len`.
fn reflect_index(coord: isize, len: usize) -> usize {
    if len <= 1 {
        return 0;
    }
    let max_idx: isize = (len - 1) as isize;
    let mut v: isize = coord;
    if v < 0 {
        v = -v;
    }
    if v > max_idx {
        v = 2 * max_idx - v;
    }
    v.clamp(0, max_idx) as usize
}

/// Filter one Bayer CFA sample against its 4 same-color axial neighbors (`+-2` px).
///
/// # Arguments
/// - `f32` - Center normalized CFA sample.
/// - `f32` - Left same-color neighbor at `x - 2`.
/// - `f32` - Right same-color neighbor at `x + 2`.
/// - `f32` - Top same-color neighbor at `y - 2`.
/// - `f32` - Bottom same-color neighbor at `y + 2`.
///
/// # Returns
/// `f32` - Original sample or trimmed neighbor median when an impulse spike is detected.
fn filter_bayer_impulse(c: f32, n0: f32, n1: f32, n2: f32, n3: f32) -> f32 {
    let n_min: f32 = n0.min(n1).min(n2).min(n3);
    let n_max: f32 = n0.max(n1).max(n2).max(n3);
    let span: f32 = n_max - n_min;
    let tol: f32 = (span * 1.5).max(0.12);
    if c > n_max + tol || c < n_min - tol {
        (n0 + n1 + n2 + n3 - n_min - n_max) * 0.5
    } else {
        c
    }
}

/// Suppress stuck bright and dead dark Bayer CFA pixels in place using a same-color 4-neighbor impulse filter.
///
/// # Arguments
/// - `&mut [f32]` - Normalized row-major Bayer CFA samples updated in place.
/// - `usize` - Sensor width in samples.
/// - `usize` - Sensor height in samples.
///
/// # Returns
/// `()` - Replaces isolated impulse spikes in place while preserving edges and smooth regions.
pub(crate) fn suppress_bayer_hot_pixels_in_place(samples: &mut [f32], w: usize, h: usize) {
    let small: bool = w < 5 || h < 5;
    if small || samples.len() != w.saturating_mul(h) {
        return;
    }
    let src: Vec<f32> = samples.to_vec();
    samples
        .par_chunks_exact_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [f32])| {
            if y < 2 || y + 2 >= h {
                return;
            }
            let r_u2: &[f32] = &src[(y - 2) * w..(y - 1) * w];
            let r_c: &[f32] = &src[y * w..(y + 1) * w];
            let r_d2: &[f32] = &src[(y + 2) * w..(y + 3) * w];
            for x in 2..w - 2 {
                row[x] = filter_bayer_impulse(r_c[x], r_c[x - 2], r_c[x + 2], r_u2[x], r_d2[x]);
            }
        });
}

/// Suppress stuck bright and dead dark `u16` Bayer CFA pixels in place before rawler fallback development.
///
/// # Arguments
/// - `&mut [u16]` - Raw `u16` Bayer CFA samples updated in place.
/// - `usize` - Sensor width in samples.
/// - `usize` - Sensor height in samples.
/// - `f32` - Effective dynamic range (`white - black`) used to scale the impulse threshold.
///
/// # Returns
/// `()` - Replaces isolated integer impulse spikes in place.
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
pub(crate) fn suppress_bayer_hot_pixels_u16_in_place(
    samples: &mut [u16],
    w: usize,
    h: usize,
    range: f32,
) {
    let small: bool = w < 5 || h < 5;
    if small || samples.len() != w.saturating_mul(h) {
        return;
    }
    let min_tol: f32 = (range * 0.12).max(16.0);
    let src: Vec<u16> = samples.to_vec();
    samples
        .par_chunks_exact_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [u16])| {
            if y < 2 || y + 2 >= h {
                return;
            }
            let r_u2: &[u16] = &src[(y - 2) * w..(y - 1) * w];
            let r_c: &[u16] = &src[y * w..(y + 1) * w];
            let r_d2: &[u16] = &src[(y + 2) * w..(y + 3) * w];
            for x in 2..w - 2 {
                let c: f32 = f32::from(r_c[x]);
                let n0: f32 = f32::from(r_c[x - 2]);
                let n1: f32 = f32::from(r_c[x + 2]);
                let n2: f32 = f32::from(r_u2[x]);
                let n3: f32 = f32::from(r_d2[x]);
                let n_min: f32 = n0.min(n1).min(n2).min(n3);
                let n_max: f32 = n0.max(n1).max(n2).max(n3);
                let tol: f32 = ((n_max - n_min) * 1.5).max(min_tol);
                if c > n_max + tol || c < n_min - tol {
                    let rep: f32 = (n0 + n1 + n2 + n3 - n_min - n_max) * 0.5;
                    row[x] = rep.round().clamp(0.0, 65_535.0) as u16;
                }
            }
        });
}

/// Evaluate directional 5x5 Malvar-He-Cutler interpolation at a Green Bayer sensel.
///
/// # Arguments
/// - `&[f32]` - Row `y - 2` padded strip slice.
/// - `&[f32]` - Row `y - 1` padded strip slice.
/// - `&[f32]` - Row `y` padded strip slice.
/// - `&[f32]` - Row `y + 1` padded strip slice.
/// - `&[f32]` - Row `y + 2` padded strip slice.
/// - `usize` - Column index `col >= 2` within the padded strip row.
/// - `bool` - True when horizontal neighbors (`col +- 1`) are Red, false when Blue.
///
/// # Returns
/// `[f32; 3]` - Interpolated camera-space `[R, G, B]` pixel.
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
fn mhc_green_pixel(
    ru2: &[f32],
    ru1: &[f32],
    rc: &[f32],
    rd1: &[f32],
    rd2: &[f32],
    col: usize,
    horiz_red: bool,
) -> [f32; 3] {
    let c: f32 = rc[col];
    let s_l1: f32 = rc[col - 1];
    let s_r1: f32 = rc[col + 1];
    let s_u1: f32 = ru1[col];
    let s_d1: f32 = rd1[col];
    let s_l2: f32 = rc[col - 2];
    let s_r2: f32 = rc[col + 2];
    let s_u2: f32 = ru2[col];
    let s_d2: f32 = rd2[col];
    let same_diag: f32 = ru1[col - 1] + ru1[col + 1] + rd1[col - 1] + rd1[col + 1];
    let c_h: f32 =
        (5.0 * c + 4.0 * (s_l1 + s_r1) - same_diag - (s_l2 + s_r2) + 0.5 * (s_u2 + s_d2)) * 0.125;
    let c_v: f32 =
        (5.0 * c + 4.0 * (s_u1 + s_d1) - same_diag - (s_u2 + s_d2) + 0.5 * (s_l2 + s_r2)) * 0.125;
    if horiz_red {
        [c_h.max(0.0), c, c_v.max(0.0)]
    } else {
        [c_v.max(0.0), c, c_h.max(0.0)]
    }
}

/// Evaluate directional 5x5 Malvar-He-Cutler interpolation at a Red or Blue Bayer sensel.
///
/// # Arguments
/// - `&[f32]` - Row `y - 2` padded strip slice.
/// - `&[f32]` - Row `y - 1` padded strip slice.
/// - `&[f32]` - Row `y` padded strip slice.
/// - `&[f32]` - Row `y + 1` padded strip slice.
/// - `&[f32]` - Row `y + 2` padded strip slice.
/// - `usize` - Column index `col >= 2` within the padded strip row.
/// - `bool` - True when the center sensel is Red, false when Blue.
///
/// # Returns
/// `[f32; 3]` - Interpolated camera-space `[R, G, B]` pixel.
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
fn mhc_rb_pixel(
    ru2: &[f32],
    ru1: &[f32],
    rc: &[f32],
    rd1: &[f32],
    rd2: &[f32],
    col: usize,
    is_red: bool,
) -> [f32; 3] {
    let eps: f32 = 1.0e-5;
    let c: f32 = rc[col];
    let s_l1: f32 = rc[col - 1];
    let s_r1: f32 = rc[col + 1];
    let s_u1: f32 = ru1[col];
    let s_d1: f32 = rd1[col];
    let s_l2: f32 = rc[col - 2];
    let s_r2: f32 = rc[col + 2];
    let s_u2: f32 = ru2[col];
    let s_d2: f32 = rd2[col];
    let s_ul: f32 = ru1[col - 1];
    let s_ur: f32 = ru1[col + 1];
    let s_dl: f32 = rd1[col - 1];
    let s_dr: f32 = rd1[col + 1];
    let dh: f32 = (s_l1 - s_r1).abs() + (2.0 * c - s_l2 - s_r2).abs();
    let dv: f32 = (s_u1 - s_d1).abs() + (2.0 * c - s_u2 - s_d2).abs();
    let g_h: f32 = 0.5 * (s_l1 + s_r1) + 0.25 * (2.0 * c - s_l2 - s_r2);
    let g_v: f32 = 0.5 * (s_u1 + s_d1) + 0.25 * (2.0 * c - s_u2 - s_d2);
    let wh: f32 = (dv + eps) / (dh + dv + 2.0 * eps);
    let g_est: f32 = (wh * g_h + (1.0 - wh) * g_v).max(0.0);
    let dd1: f32 = (s_ul - s_dr).abs();
    let dd2: f32 = (s_ur - s_dl).abs();
    let w1: f32 = (dd2 + eps) / (dd1 + dd2 + 2.0 * eps);
    let diag_est: f32 = w1 * 0.5 * (s_ul + s_dr) + (1.0 - w1) * 0.5 * (s_ur + s_dl);
    let opp: f32 = (diag_est + 0.1875 * (4.0 * c - s_l2 - s_r2 - s_u2 - s_d2)).max(0.0);
    if is_red {
        [c, g_est, opp]
    } else {
        [opp, g_est, c]
    }
}

/// Apply camera white-clipping and 3x3 Camera-to-Linear-sRGB color matrix to one RGB pixel.
///
/// # Arguments
/// - `[f32; 3]` - Demosaiced camera RGB pixel.
/// - `&[[f32; 3]; 3]` - 3x3 Camera-to-Linear-sRGB matrix.
///
/// # Returns
/// `[f32; 4]` - Linear sRGB straight-alpha RGBA pixel.
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
fn apply_camera_matrix_rgba(rgb: [f32; 3], m: &[[f32; 3]; 3]) -> [f32; 4] {
    let r: f32 = rgb[0].min(1.0);
    let g: f32 = rgb[1].min(1.0);
    let b: f32 = rgb[2].min(1.0);
    [
        m[0][0] * r + m[0][1] * g + m[0][2] * b,
        m[1][0] * r + m[1][1] * g + m[1][2] * b,
        m[2][0] * r + m[2][1] * g + m[2][2] * b,
        1.0,
    ]
}

/// Fill one linearized padded row slice of a column window `[src_x0 - pad .. src_x0 + col_w + pad]` from raw `u16` sensor data.
///
/// # Arguments
/// - `&[u16]` - Complete sensor sample plane.
/// - `&mut [f32]` - Destination padded row slice of length `col_w + 2 * pad`.
/// - `isize` - Signed sensor row coordinate.
/// - `usize` - Starting source column `src_x0`.
/// - `usize` - Horizontal padding on each side (`2` or `4`).
/// - `&FusedBayerParams` - Sensor geometry, black levels, WB scales, and clip limit.
///
/// # Returns
/// `()` - Populates `dst` with black-subtracted, white-balanced, clipped linear CFA samples.
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
fn fill_fused_strip_row_window(
    samples: &[u16],
    dst: &mut [f32],
    sy_raw: isize,
    src_x0: usize,
    pad: usize,
    p: &FusedBayerParams,
) {
    let rel_y: usize = reflect_index(sy_raw - p.active_y as isize, p.active_h);
    let sensor_y: usize = p.active_y + rel_y;
    let row_slice: &[u16] = &samples[sensor_y * p.full_w..(sensor_y + 1) * p.full_w];
    let py: usize = sensor_y & 1;
    let b0: f32 = p.black_2x2[py][0];
    let b1: f32 = p.black_2x2[py][1];
    let s0: f32 = p.scale_2x2[py][0];
    let s1: f32 = p.scale_2x2[py][1];
    let limit: f32 = p.clip_limit;
    let buf_w: usize = dst.len();
    let x_start: isize = src_x0 as isize - pad as isize;
    let act_l: isize = p.active_x as isize;
    let act_r: isize = (p.active_x + p.active_w) as isize;
    let interior_start: usize = (act_l - x_start).max(0) as usize;
    let interior_end: usize = ((act_r - x_start).clamp(0, buf_w as isize)) as usize;
    for (bx, slot) in dst.iter_mut().enumerate().take(interior_start.min(buf_w)) {
        let rel_x: usize = reflect_index(x_start + bx as isize - act_l, p.active_w);
        let sx: usize = p.active_x + rel_x;
        let (bk, sc): (f32, f32) = if (sx & 1) == 0 { (b0, s0) } else { (b1, s1) };
        *slot = ((f32::from(row_slice[sx]) - bk).max(0.0) * sc).min(limit);
    }
    if interior_start < interior_end {
        let sx0: usize = (x_start + interior_start as isize) as usize;
        let count: usize = interior_end - interior_start;
        let src_mid: &[u16] = &row_slice[sx0..sx0 + count];
        let dst_mid: &mut [f32] = &mut dst[interior_start..interior_end];
        let (ba, sa, bb, sb): (f32, f32, f32, f32) = if (sx0 & 1) == 0 {
            (b0, s0, b1, s1)
        } else {
            (b1, s1, b0, s0)
        };
        let mut idx: usize = 0;
        while idx + 1 < count {
            dst_mid[idx] = ((f32::from(src_mid[idx]) - ba).max(0.0) * sa).min(limit);
            dst_mid[idx + 1] = ((f32::from(src_mid[idx + 1]) - bb).max(0.0) * sb).min(limit);
            idx += 2;
        }
        if idx < count {
            dst_mid[idx] = ((f32::from(src_mid[idx]) - ba).max(0.0) * sa).min(limit);
        }
    }
    for (bx, slot) in dst.iter_mut().enumerate().take(buf_w).skip(interior_end) {
        let rel_x: usize = reflect_index(x_start + bx as isize - act_l, p.active_w);
        let sx: usize = p.active_x + rel_x;
        let (bk, sc): (f32, f32) = if (sx & 1) == 0 { (b0, s0) } else { (b1, s1) };
        *slot = ((f32::from(row_slice[sx]) - bk).max(0.0) * sc).min(limit);
    }
}

/// Develop a raw `u16` Bayer sensor plane into a transposed (`90/270` deg) linear RGBA32F image in one output buffer.
///
/// Streams narrow `32`-column by `256`-row L1-resident tiles directly into the single transposed
/// output buffer with zero extra RGBA32F frame allocation.
///
/// # Arguments
/// - `&[u16]` - Complete raw sensor integer sample buffer.
/// - `&FusedBayerParams` - Validated crop, black/white levels, WB scales, 3x3 matrix, and orientation.
///
/// # Returns
/// `Option<Rgba32FImage>` - Transposed linear RGBA32F image (`crop_h x crop_w`).
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
fn demosaic_bayer_fused_transposed_u16_to_rgba(
    samples: &[u16],
    p: &FusedBayerParams,
) -> Option<Rgba32FImage> {
    let crop_w: usize = p.crop_w;
    let crop_h: usize = p.crop_h;
    let out_w: usize = crop_h;
    let out_h: usize = crop_w;
    let (_, flip_h, flip_v): (bool, bool, bool) = p.flips;
    let strip_cols: usize = 32;
    let tile_y: usize = 256;
    let pad: usize = if p.hot_pixel { 4 } else { 2 };
    let max_buf_w: usize = strip_cols + 2 * pad;
    let max_work_w: usize = strip_cols + 4;
    let mut rgba: Vec<f32> = vec![0.0; out_w * out_h * 4];
    rgba.par_chunks_mut(strip_cols * out_w * 4)
        .enumerate()
        .for_each_init(
            || -> (Vec<f32>, Vec<f32>) {
                (
                    vec![0.0; (tile_y + 2 * pad) * max_buf_w],
                    if p.hot_pixel {
                        vec![0.0; (tile_y + 4) * max_work_w]
                    } else {
                        Vec::new()
                    },
                )
            },
            |(raw_buf, filt_buf): &mut (Vec<f32>, Vec<f32>),
             (band_idx, band_out): (usize, &mut [f32])| {
                let oy0: usize = band_idx * strip_cols;
                let band_rows: usize = band_out.len() / (out_w * 4);
                let oy1: usize = oy0 + band_rows;
                let src_x0: usize = if flip_h {
                    p.crop_x + (crop_w - oy1)
                } else {
                    p.crop_x + oy0
                };
                let buf_w: usize = band_rows + 2 * pad;
                let work_w: usize = band_rows + 4;
                let band_px: &mut [[f32; 4]] = band_out.as_chunks_mut::<4>().0;
                let mut rel_y0: usize = 0;
                while rel_y0 < crop_h {
                    let rows_now: usize = (crop_h - rel_y0).min(tile_y);
                    let src_y0: usize = p.crop_y + rel_y0;
                    let buf_h: usize = rows_now + 2 * pad;
                    for by in 0..buf_h {
                        let sy_raw: isize = src_y0 as isize + by as isize - pad as isize;
                        let dst_row: &mut [f32] = &mut raw_buf[by * buf_w..(by + 1) * buf_w];
                        fill_fused_strip_row_window(samples, dst_row, sy_raw, src_x0, pad, p);
                    }
                    let work: &[f32] = if p.hot_pixel {
                        let work_h: usize = rows_now + 4;
                        for ry in 0..work_h {
                            let sry: usize = ry + 2;
                            let r_u2: &[f32] = &raw_buf[(sry - 2) * buf_w..(sry - 1) * buf_w];
                            let r_c: &[f32] = &raw_buf[sry * buf_w..(sry + 1) * buf_w];
                            let r_d2: &[f32] = &raw_buf[(sry + 2) * buf_w..(sry + 3) * buf_w];
                            let dst_r: &mut [f32] = &mut filt_buf[ry * work_w..(ry + 1) * work_w];
                            for (cx, slot) in dst_r.iter_mut().enumerate().take(work_w) {
                                let scx: usize = cx + 2;
                                *slot = filter_bayer_impulse(
                                    r_c[scx],
                                    r_c[scx - 2],
                                    r_c[scx + 2],
                                    r_u2[scx],
                                    r_d2[scx],
                                );
                            }
                        }
                        filt_buf.as_slice()
                    } else {
                        raw_buf.as_slice()
                    };
                    for local_y in 0..rows_now {
                        let sy: usize = src_y0 + local_y;
                        let ox: usize = if flip_v {
                            crop_h - 1 - (rel_y0 + local_y)
                        } else {
                            rel_y0 + local_y
                        };
                        let ru2: &[f32] = &work[local_y * work_w..(local_y + 1) * work_w];
                        let ru1: &[f32] = &work[(local_y + 1) * work_w..(local_y + 2) * work_w];
                        let rc: &[f32] = &work[(local_y + 2) * work_w..(local_y + 3) * work_w];
                        let rd1: &[f32] = &work[(local_y + 3) * work_w..(local_y + 4) * work_w];
                        let rd2: &[f32] = &work[(local_y + 4) * work_w..(local_y + 5) * work_w];
                        let row_parity: usize = (sy & 1) * 2;
                        let c0: usize = p.tile[row_parity + (src_x0 & 1)];
                        let c1: usize = p.tile[row_parity + ((src_x0 + 1) & 1)];
                        for local_x in 0..band_rows {
                            let col: usize = local_x + 2;
                            let ch: usize = if (local_x & 1) == 0 { c0 } else { c1 };
                            let other: usize = if (local_x & 1) == 0 { c1 } else { c0 };
                            let rgb: [f32; 3] = if ch == 1 {
                                mhc_green_pixel(ru2, ru1, rc, rd1, rd2, col, other == 0)
                            } else {
                                mhc_rb_pixel(ru2, ru1, rc, rd1, rd2, col, ch == 0)
                            };
                            let px: [f32; 4] = apply_camera_matrix_rgba(rgb, &p.cam2rgb);
                            let out_local_y: usize = if flip_h {
                                band_rows - 1 - local_x
                            } else {
                                local_x
                            };
                            band_px[out_local_y * out_w + ox] = px;
                        }
                    }
                    rel_y0 += rows_now;
                }
            },
        );
    Rgba32FImage::from_raw(out_w as u32, out_h as u32, rgba)
}

/// Develop a raw `u16` Bayer sensor plane into an oriented linear RGBA32F image in one L1/L2 strip-fused pass.
///
/// Eliminates intermediate full-frame rescale, demosaic, and crop allocations by streaming 32-row
/// strips through cache-resident buffers directly into the output `Rgba32FImage`.
///
/// # Arguments
/// - `&[u16]` - Complete raw sensor integer sample buffer.
/// - `&FusedBayerParams` - Validated crop, black/white levels, WB scales, 3x3 matrix, and orientation.
///
/// # Returns
/// `Option<Rgba32FImage>` - Developed oriented linear RGBA32F image when dimensions are valid.
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
pub(crate) fn demosaic_bayer_fused_u16_to_rgba(
    samples: &[u16],
    p: &FusedBayerParams,
) -> Option<Rgba32FImage> {
    let crop_w: usize = p.crop_w;
    let crop_h: usize = p.crop_h;
    let empty_crop: bool = crop_w == 0 || crop_h == 0;
    if empty_crop || samples.len() != p.full_w.checked_mul(p.full_h)? {
        return None;
    }
    let (transpose, flip_h, flip_v): (bool, bool, bool) = p.flips;
    if transpose {
        return demosaic_bayer_fused_transposed_u16_to_rgba(samples, p);
    }
    let strip_h: usize = 32;
    let pad: usize = if p.hot_pixel { 4 } else { 2 };
    let buf_w: usize = crop_w + 2 * pad;
    let work_w: usize = crop_w + 4;
    let mut rgba: Vec<f32> = vec![0.0; crop_w * crop_h * 4];
    rgba.par_chunks_mut(strip_h * crop_w * 4)
        .enumerate()
        .for_each_init(
            || -> (Vec<f32>, Vec<f32>) {
                (
                    vec![0.0; (strip_h + 2 * pad) * buf_w],
                    if p.hot_pixel {
                        vec![0.0; (strip_h + 4) * work_w]
                    } else {
                        Vec::new()
                    },
                )
            },
            |(raw_buf, filt_buf): &mut (Vec<f32>, Vec<f32>),
             (strip_idx, strip_out): (usize, &mut [f32])| {
                let dst_y0: usize = strip_idx * strip_h;
                let strip_rows: usize = strip_out.len() / (crop_w * 4);
                let dst_y1: usize = dst_y0 + strip_rows;
                let src_y0: usize = if flip_v {
                    p.crop_y + (crop_h - dst_y1)
                } else {
                    p.crop_y + dst_y0
                };
                let buf_h: usize = strip_rows + 2 * pad;
                for by in 0..buf_h {
                    let sy_raw: isize = src_y0 as isize + by as isize - pad as isize;
                    let dst_row: &mut [f32] = &mut raw_buf[by * buf_w..(by + 1) * buf_w];
                    fill_fused_strip_row_window(samples, dst_row, sy_raw, p.crop_x, pad, p);
                }
                let work: &[f32] = if p.hot_pixel {
                    let work_h: usize = strip_rows + 4;
                    for ry in 0..work_h {
                        let sry: usize = ry + 2;
                        let r_u2: &[f32] = &raw_buf[(sry - 2) * buf_w..(sry - 1) * buf_w];
                        let r_c: &[f32] = &raw_buf[sry * buf_w..(sry + 1) * buf_w];
                        let r_d2: &[f32] = &raw_buf[(sry + 2) * buf_w..(sry + 3) * buf_w];
                        let dst_r: &mut [f32] = &mut filt_buf[ry * work_w..(ry + 1) * work_w];
                        for (cx, slot) in dst_r.iter_mut().enumerate().take(work_w) {
                            let scx: usize = cx + 2;
                            *slot = filter_bayer_impulse(
                                r_c[scx],
                                r_c[scx - 2],
                                r_c[scx + 2],
                                r_u2[scx],
                                r_d2[scx],
                            );
                        }
                    }
                    filt_buf.as_slice()
                } else {
                    raw_buf.as_slice()
                };
                let out_px: &mut [[f32; 4]] = strip_out.as_chunks_mut::<4>().0;
                for local_y in 0..strip_rows {
                    let sy: usize = src_y0 + local_y;
                    let out_local_y: usize = if flip_v {
                        strip_rows - 1 - local_y
                    } else {
                        local_y
                    };
                    let dst_row: &mut [[f32; 4]] =
                        &mut out_px[out_local_y * crop_w..(out_local_y + 1) * crop_w];
                    let ru2: &[f32] = &work[local_y * work_w..(local_y + 1) * work_w];
                    let ru1: &[f32] = &work[(local_y + 1) * work_w..(local_y + 2) * work_w];
                    let rc: &[f32] = &work[(local_y + 2) * work_w..(local_y + 3) * work_w];
                    let rd1: &[f32] = &work[(local_y + 3) * work_w..(local_y + 4) * work_w];
                    let rd2: &[f32] = &work[(local_y + 4) * work_w..(local_y + 5) * work_w];
                    let row_parity: usize = (sy & 1) * 2;
                    let c0: usize = p.tile[row_parity + (p.crop_x & 1)];
                    let c1: usize = p.tile[row_parity + ((p.crop_x + 1) & 1)];
                    let mut x: usize = 0;
                    while x + 1 < crop_w {
                        let col0: usize = x + 2;
                        let col1: usize = x + 3;
                        let rgb0: [f32; 3] = if c0 == 1 {
                            mhc_green_pixel(ru2, ru1, rc, rd1, rd2, col0, c1 == 0)
                        } else {
                            mhc_rb_pixel(ru2, ru1, rc, rd1, rd2, col0, c0 == 0)
                        };
                        let rgb1: [f32; 3] = if c1 == 1 {
                            mhc_green_pixel(ru2, ru1, rc, rd1, rd2, col1, c0 == 0)
                        } else {
                            mhc_rb_pixel(ru2, ru1, rc, rd1, rd2, col1, c1 == 0)
                        };
                        let px0: [f32; 4] = apply_camera_matrix_rgba(rgb0, &p.cam2rgb);
                        let px1: [f32; 4] = apply_camera_matrix_rgba(rgb1, &p.cam2rgb);
                        if flip_h {
                            dst_row[crop_w - 1 - x] = px0;
                            dst_row[crop_w - 2 - x] = px1;
                        } else {
                            dst_row[x] = px0;
                            dst_row[x + 1] = px1;
                        }
                        x += 2;
                    }
                    if x < crop_w {
                        let col0: usize = x + 2;
                        let rgb0: [f32; 3] = if c0 == 1 {
                            mhc_green_pixel(ru2, ru1, rc, rd1, rd2, col0, c1 == 0)
                        } else {
                            mhc_rb_pixel(ru2, ru1, rc, rd1, rd2, col0, c0 == 0)
                        };
                        let px0: [f32; 4] = apply_camera_matrix_rgba(rgb0, &p.cam2rgb);
                        if flip_h {
                            dst_row[crop_w - 1 - x] = px0;
                        } else {
                            dst_row[x] = px0;
                        }
                    }
                }
            },
        );
    Rgba32FImage::from_raw(crop_w as u32, crop_h as u32, rgba)
}

/// Develop a raw `u16` Bayer sensor plane directly into a half-resolution 2x2 superpixel linear RGBA32F preview.
///
/// # Arguments
/// - `&[u16]` - Complete raw sensor integer sample buffer.
/// - `&FusedBayerParams` - Validated crop, black/white levels, WB scales, 3x3 matrix, and orientation.
///
/// # Returns
/// `Option<Rgba32FImage>` - Half-resolution oriented linear RGBA32F preview when dimensions are valid.
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
pub(crate) fn demosaic_bayer_half_size_fused_u16_to_rgba(
    samples: &[u16],
    p: &FusedBayerParams,
) -> Option<Rgba32FImage> {
    let half_w: usize = p.crop_w / 2;
    let half_h: usize = p.crop_h / 2;
    let empty_half: bool = half_w == 0 || half_h == 0;
    if empty_half || samples.len() != p.full_w.checked_mul(p.full_h)? {
        return None;
    }
    let (transpose, flip_h, flip_v): (bool, bool, bool) = p.flips;
    let py0: usize = p.crop_y & 1;
    let py1: usize = (p.crop_y + 1) & 1;
    let px0: usize = p.crop_x & 1;
    let px1: usize = (p.crop_x + 1) & 1;
    let c00: usize = p.tile[py0 * 2 + px0];
    let c01: usize = p.tile[py0 * 2 + px1];
    let c10: usize = p.tile[py1 * 2 + px0];
    let c11: usize = p.tile[py1 * 2 + px1];
    let b00: f32 = p.black_2x2[py0][px0];
    let b01: f32 = p.black_2x2[py0][px1];
    let b10: f32 = p.black_2x2[py1][px0];
    let b11: f32 = p.black_2x2[py1][px1];
    let s00: f32 = p.scale_2x2[py0][px0];
    let s01: f32 = p.scale_2x2[py0][px1];
    let s10: f32 = p.scale_2x2[py1][px0];
    let s11: f32 = p.scale_2x2[py1][px1];
    let limit: f32 = p.clip_limit;
    let (out_w, out_h): (usize, usize) = if transpose {
        (half_h, half_w)
    } else {
        (half_w, half_h)
    };
    let mut rgba: Vec<f32> = vec![0.0; out_w * out_h * 4];
    rgba.par_chunks_exact_mut(out_w * 4).enumerate().for_each(
        |(dst_y, dst_row): (usize, &mut [f32])| {
            let dst_px: &mut [[f32; 4]] = dst_row.as_chunks_mut::<4>().0;
            if transpose {
                let src_ox: usize = if flip_h { half_w - 1 - dst_y } else { dst_y };
                let sx: usize = p.crop_x + src_ox * 2;
                for (dst_x, out_slot) in dst_px.iter_mut().enumerate() {
                    let src_oy: usize = if flip_v { half_h - 1 - dst_x } else { dst_x };
                    let sy: usize = p.crop_y + src_oy * 2;
                    let r0: &[u16] = &samples[sy * p.full_w..(sy + 1) * p.full_w];
                    let r1: &[u16] = &samples[(sy + 1) * p.full_w..(sy + 2) * p.full_w];
                    let v00: f32 = ((f32::from(r0[sx]) - b00).max(0.0) * s00).min(limit);
                    let v01: f32 = ((f32::from(r0[sx + 1]) - b01).max(0.0) * s01).min(limit);
                    let v10: f32 = ((f32::from(r1[sx]) - b10).max(0.0) * s10).min(limit);
                    let v11: f32 = ((f32::from(r1[sx + 1]) - b11).max(0.0) * s11).min(limit);
                    let mut sum: [f32; 3] = [0.0; 3];
                    sum[c00] += v00;
                    sum[c01] += v01;
                    sum[c10] += v10;
                    sum[c11] += v11;
                    *out_slot =
                        apply_camera_matrix_rgba([sum[0], sum[1] * 0.5, sum[2]], &p.cam2rgb);
                }
            } else {
                let oy: usize = if flip_v { half_h - 1 - dst_y } else { dst_y };
                let sy: usize = p.crop_y + oy * 2;
                let r0: &[u16] = &samples[sy * p.full_w..(sy + 1) * p.full_w];
                let r1: &[u16] = &samples[(sy + 1) * p.full_w..(sy + 2) * p.full_w];
                for ox in 0..half_w {
                    let sx: usize = p.crop_x + ox * 2;
                    let v00: f32 = ((f32::from(r0[sx]) - b00).max(0.0) * s00).min(limit);
                    let v01: f32 = ((f32::from(r0[sx + 1]) - b01).max(0.0) * s01).min(limit);
                    let v10: f32 = ((f32::from(r1[sx]) - b10).max(0.0) * s10).min(limit);
                    let v11: f32 = ((f32::from(r1[sx + 1]) - b11).max(0.0) * s11).min(limit);
                    let mut sum: [f32; 3] = [0.0; 3];
                    sum[c00] += v00;
                    sum[c01] += v01;
                    sum[c10] += v10;
                    sum[c11] += v11;
                    let dst_x: usize = if flip_h { half_w - 1 - ox } else { ox };
                    dst_px[dst_x] =
                        apply_camera_matrix_rgba([sum[0], sum[1] * 0.5, sum[2]], &p.cam2rgb);
                }
            }
        },
    );
    Rgba32FImage::from_raw(out_w as u32, out_h as u32, rgba)
}

/// Demosaic a Bayer CFA plane using directional edge-aware Malvar-He-Cutler 5x5 kernels in parallel.
///
/// # Arguments
/// - `&[f32]` - Row-major normalized CFA samples.
/// - `u32` - Image width.
/// - `u32` - Image height.
/// - `[usize; 4]` - 2x2 Bayer tile (`0 = R`, `1 = G`, `2 = B`).
///
/// # Returns
/// `Option<Rgba32FImage>` - Demosaiced linear RGBA32F image when dimensions are valid.
pub(crate) fn demosaic_bayer_mhc_rows(
    samples: &[f32],
    width: u32,
    height: u32,
    tile: [usize; 4],
) -> Option<Rgba32FImage> {
    let w: usize = width as usize;
    let h: usize = height as usize;
    if w == 0 || h == 0 || samples.len() != w.checked_mul(h)? {
        return None;
    }
    if w < 3 || h < 3 {
        return demosaic_bayer_bilinear_rows(samples, width, height, tile);
    }
    let mut rgba: Vec<f32> = vec![0.0; w * h * 4];
    let eps: f32 = 1.0e-5;
    rgba.par_chunks_exact_mut(w * 4)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [f32])| {
            let yi: isize = y as isize;
            let row_parity: usize = (y % 2) * 2;
            for x in 0..w {
                let xi: isize = x as isize;
                let known: usize = tile[row_parity + (x % 2)];
                let c: f32 = samples[y * w + x];
                let s_l1: f32 = sample_mirror(samples, w, h, xi - 1, yi);
                let s_r1: f32 = sample_mirror(samples, w, h, xi + 1, yi);
                let s_u1: f32 = sample_mirror(samples, w, h, xi, yi - 1);
                let s_d1: f32 = sample_mirror(samples, w, h, xi, yi + 1);
                let s_l2: f32 = sample_mirror(samples, w, h, xi - 2, yi);
                let s_r2: f32 = sample_mirror(samples, w, h, xi + 2, yi);
                let s_u2: f32 = sample_mirror(samples, w, h, xi, yi - 2);
                let s_d2: f32 = sample_mirror(samples, w, h, xi, yi + 2);
                let s_ul: f32 = sample_mirror(samples, w, h, xi - 1, yi - 1);
                let s_ur: f32 = sample_mirror(samples, w, h, xi + 1, yi - 1);
                let s_dl: f32 = sample_mirror(samples, w, h, xi - 1, yi + 1);
                let s_dr: f32 = sample_mirror(samples, w, h, xi + 1, yi + 1);
                let (r, g, b): (f32, f32, f32) = if known == 1 {
                    let h_ch: usize = tile[row_parity + ((x + 1) % 2)];
                    let same_diag: f32 = s_ul + s_ur + s_dl + s_dr;
                    let c_h: f32 = (5.0 * c + 4.0 * (s_l1 + s_r1) - same_diag - (s_l2 + s_r2)
                        + 0.5 * (s_u2 + s_d2))
                        * 0.125;
                    let c_v: f32 = (5.0 * c + 4.0 * (s_u1 + s_d1) - same_diag - (s_u2 + s_d2)
                        + 0.5 * (s_l2 + s_r2))
                        * 0.125;
                    if h_ch == 0 {
                        (c_h.max(0.0), c, c_v.max(0.0))
                    } else {
                        (c_v.max(0.0), c, c_h.max(0.0))
                    }
                } else {
                    let dh: f32 = (s_l1 - s_r1).abs() + (2.0 * c - s_l2 - s_r2).abs();
                    let dv: f32 = (s_u1 - s_d1).abs() + (2.0 * c - s_u2 - s_d2).abs();
                    let g_h: f32 = 0.5 * (s_l1 + s_r1) + 0.25 * (2.0 * c - s_l2 - s_r2);
                    let g_v: f32 = 0.5 * (s_u1 + s_d1) + 0.25 * (2.0 * c - s_u2 - s_d2);
                    let wh: f32 = (dv + eps) / (dh + dv + 2.0 * eps);
                    let g_est: f32 = (wh * g_h + (1.0 - wh) * g_v).max(0.0);
                    let dd1: f32 = (s_ul - s_dr).abs();
                    let dd2: f32 = (s_ur - s_dl).abs();
                    let w1: f32 = (dd2 + eps) / (dd1 + dd2 + 2.0 * eps);
                    let diag_est: f32 = w1 * 0.5 * (s_ul + s_dr) + (1.0 - w1) * 0.5 * (s_ur + s_dl);
                    let opp: f32 =
                        (diag_est + 0.1875 * (4.0 * c - s_l2 - s_r2 - s_u2 - s_d2)).max(0.0);
                    if known == 0 {
                        (c, g_est, opp)
                    } else {
                        (opp, g_est, c)
                    }
                };
                let base: usize = x * 4;
                row[base] = r;
                row[base + 1] = g;
                row[base + 2] = b;
                row[base + 3] = 1.0;
            }
        });
    Rgba32FImage::from_raw(width, height, rgba)
}

/// Demosaic a Bayer CFA plane using fast 3x3 bilinear interpolation in parallel.
///
/// # Arguments
/// - `&[f32]` - Row-major normalized CFA samples.
/// - `u32` - Image width.
/// - `u32` - Image height.
/// - `[usize; 4]` - 2x2 Bayer tile (`0 = R`, `1 = G`, `2 = B`).
///
/// # Returns
/// `Option<Rgba32FImage>` - Demosaiced linear RGBA32F image when dimensions are valid.
pub(crate) fn demosaic_bayer_bilinear_rows(
    samples: &[f32],
    width: u32,
    height: u32,
    tile: [usize; 4],
) -> Option<Rgba32FImage> {
    let w: usize = width as usize;
    let h: usize = height as usize;
    if w == 0 || h == 0 || samples.len() != w.checked_mul(h)? {
        return None;
    }
    let mut rgba: Vec<f32> = vec![0.0; w * h * 4];
    rgba.par_chunks_exact_mut(w * 4)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [f32])| {
            let py0: usize = y.saturating_sub(1);
            let py1: usize = (y + 1).min(h - 1);
            for x in 0..w {
                let known: usize = tile[(y % 2) * 2 + x % 2];
                let mut pixel: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
                let mut count: [u8; 3] = [0; 3];
                let px0: usize = x.saturating_sub(1);
                let px1: usize = (x + 1).min(w - 1);
                for py in py0..=py1 {
                    let row_off: usize = py * w;
                    let tile_row: usize = (py % 2) * 2;
                    for px in px0..=px1 {
                        let channel: usize = tile[tile_row + px % 2];
                        if channel != known {
                            pixel[channel] += samples[row_off + px];
                            count[channel] += 1;
                        }
                    }
                }
                pixel[known] = samples[y * w + x];
                count[known] = 1;
                for channel in 0..3 {
                    if count[channel] > 0 {
                        pixel[channel] /= f32::from(count[channel]);
                    }
                }
                let base: usize = x * 4;
                row[base..base + 4].copy_from_slice(&pixel);
            }
        });
    Rgba32FImage::from_raw(width, height, rgba)
}

/// Demosaic a Bayer CFA plane at half resolution (2x2 superpixel averaging) in parallel.
///
/// # Arguments
/// - `&[f32]` - Row-major normalized CFA samples.
/// - `u32` - Full sensor width.
/// - `u32` - Full sensor height.
/// - `[usize; 4]` - 2x2 Bayer tile (`0 = R`, `1 = G`, `2 = B`).
///
/// # Returns
/// `Option<Rgba32FImage>` - Half-resolution linear RGBA32F preview image.
pub(crate) fn demosaic_bayer_half_size_rows(
    samples: &[f32],
    width: u32,
    height: u32,
    tile: [usize; 4],
) -> Option<Rgba32FImage> {
    let w: usize = width as usize;
    let h: usize = height as usize;
    let expected: usize = w.checked_mul(h)?;
    if samples.len() != expected {
        return None;
    }
    if w < 2 || h < 2 {
        return demosaic_bayer_bilinear_rows(samples, width, height, tile);
    }
    let out_w: usize = w / 2;
    let out_h: usize = h / 2;
    let mut rgba: Vec<f32> = vec![0.0; out_w * out_h * 4];
    rgba.par_chunks_exact_mut(out_w * 4)
        .enumerate()
        .for_each(|(oy, row): (usize, &mut [f32])| {
            let sy: usize = oy * 2;
            let row0: &[f32] = &samples[sy * w..(sy + 1) * w];
            let row1: &[f32] = &samples[(sy + 1) * w..(sy + 2) * w];
            for ox in 0..out_w {
                let sx: usize = ox * 2;
                let vals: [f32; 4] = [row0[sx], row0[sx + 1], row1[sx], row1[sx + 1]];
                let mut sum: [f32; 3] = [0.0; 3];
                let mut cnt: [u8; 3] = [0; 3];
                for i in 0..4 {
                    let ch: usize = tile[i];
                    sum[ch] += vals[i];
                    cnt[ch] += 1;
                }
                let base: usize = ox * 4;
                row[base] = if cnt[0] > 0 {
                    sum[0] / f32::from(cnt[0])
                } else {
                    0.0
                };
                row[base + 1] = if cnt[1] > 0 {
                    sum[1] / f32::from(cnt[1])
                } else {
                    0.0
                };
                row[base + 2] = if cnt[2] > 0 {
                    sum[2] / f32::from(cnt[2])
                } else {
                    0.0
                };
                row[base + 3] = 1.0;
            }
        });
    Rgba32FImage::from_raw(out_w as u32, out_h as u32, rgba)
}

/// Demosaic a Fuji X-Trans 6x6 CFA sensor plane using two-pass directional edge-aware interpolation in parallel.
///
/// # Arguments
/// - `&[f32]` - Row-major normalized CFA samples.
/// - `u32` - Sensor width in pixels.
/// - `u32` - Sensor height in pixels.
/// - `&[u8; 36]` - 6x6 X-Trans pattern (`0 = R`, `1 = G`, `2 = B`).
///
/// # Returns
/// `Option<Rgba32FImage>` - Demosaiced linear RGBA32F image when dimensions are valid.
pub(crate) fn demosaic_xtrans_rows(
    samples: &[f32],
    width: u32,
    height: u32,
    pattern: &[u8; 36],
) -> Option<Rgba32FImage> {
    let w: usize = width as usize;
    let h: usize = height as usize;
    if w == 0 || h == 0 || samples.len() != w.checked_mul(h)? {
        return None;
    }
    let eps: f32 = 1.0e-4;
    let dirs: [(isize, isize); 4] = [(1, 0), (0, 1), (1, 1), (1, -1)];
    let mut green: Vec<f32> = vec![0.0; w * h];
    green
        .par_chunks_exact_mut(w)
        .enumerate()
        .for_each(|(y, g_row): (usize, &mut [f32])| {
            let yi: isize = y as isize;
            let py: usize = y % 6;
            for x in 0..w {
                let ch: u8 = pattern[py * 6 + (x % 6)];
                if ch == 1 {
                    g_row[x] = samples[y * w + x];
                    continue;
                }
                let xi: isize = x as isize;
                let center: f32 = samples[y * w + x];
                let mut w_sum: f32 = 0.0;
                let mut g_sum: f32 = 0.0;
                for (dx, dy) in dirs {
                    let nx0: isize = xi - dx;
                    let ny0: isize = yi - dy;
                    let nx1: isize = xi + dx;
                    let ny1: isize = yi + dy;
                    if nx0 < 0
                        || nx1 < 0
                        || ny0 < 0
                        || ny1 < 0
                        || nx0 >= w as isize
                        || nx1 >= w as isize
                        || ny0 >= h as isize
                        || ny1 >= h as isize
                    {
                        continue;
                    }
                    let c0: u8 = pattern[(ny0 as usize % 6) * 6 + (nx0 as usize % 6)];
                    let c1: u8 = pattern[(ny1 as usize % 6) * 6 + (nx1 as usize % 6)];
                    if c0 == 1 && c1 == 1 {
                        let s0: f32 = samples[ny0 as usize * w + nx0 as usize];
                        let s1: f32 = samples[ny1 as usize * w + nx1 as usize];
                        let mut grad: f32 = (s0 - s1).abs();
                        let nx2a: isize = xi - 2 * dx;
                        let ny2a: isize = yi - 2 * dy;
                        let nx2b: isize = xi + 2 * dx;
                        let ny2b: isize = yi + 2 * dy;
                        if nx2a >= 0
                            && nx2a < w as isize
                            && ny2a >= 0
                            && ny2a < h as isize
                            && nx2b >= 0
                            && nx2b < w as isize
                            && ny2b >= 0
                            && ny2b < h as isize
                        {
                            let ca: u8 = pattern[(ny2a as usize % 6) * 6 + (nx2a as usize % 6)];
                            let cb: u8 = pattern[(ny2b as usize % 6) * 6 + (nx2b as usize % 6)];
                            if ca == ch && cb == ch {
                                let s2a: f32 = samples[ny2a as usize * w + nx2a as usize];
                                let s2b: f32 = samples[ny2b as usize * w + nx2b as usize];
                                grad += 0.5 * (2.0 * center - s2a - s2b).abs();
                            }
                        }
                        let weight: f32 = 1.0 / (grad + eps);
                        g_sum += weight * 0.5 * (s0 + s1);
                        w_sum += weight;
                    }
                }
                if w_sum > 0.0 {
                    g_row[x] = (g_sum / w_sum).max(0.0);
                } else {
                    let mut sum: f32 = 0.0;
                    let mut cnt: f32 = 0.0;
                    for sy in y.saturating_sub(2)..=(y + 2).min(h - 1) {
                        for sx in x.saturating_sub(2)..=(x + 2).min(w - 1) {
                            if pattern[(sy % 6) * 6 + (sx % 6)] == 1 {
                                sum += samples[sy * w + sx];
                                cnt += 1.0;
                            }
                        }
                    }
                    g_row[x] = if cnt > 0.0 { sum / cnt } else { center };
                }
            }
        });
    let mut rgba: Vec<f32> = vec![0.0; w * h * 4];
    rgba.par_chunks_exact_mut(w * 4)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [f32])| {
            let py: usize = y % 6;
            let sy0: usize = y.saturating_sub(2);
            let sy1: usize = (y + 2).min(h - 1);
            for x in 0..w {
                let known: u8 = pattern[py * 6 + (x % 6)];
                let g_cur: f32 = green[y * w + x];
                let sx0: usize = x.saturating_sub(2);
                let sx1: usize = (x + 2).min(w - 1);
                let mut dr_sum: f32 = 0.0;
                let mut dr_w: f32 = 0.0;
                let mut db_sum: f32 = 0.0;
                let mut db_w: f32 = 0.0;
                for sy in sy0..=sy1 {
                    let dy: isize = sy as isize - y as isize;
                    let row_p: usize = (sy % 6) * 6;
                    let row_off: usize = sy * w;
                    for sx in sx0..=sx1 {
                        let c: u8 = pattern[row_p + (sx % 6)];
                        if c == 1 {
                            continue;
                        }
                        let dx: isize = sx as isize - x as isize;
                        let dist2: f32 = (dx * dx + dy * dy).max(1) as f32;
                        let ng: f32 = green[row_off + sx];
                        let weight: f32 = 1.0 / (dist2 * (1.0 + (ng - g_cur).abs() * 8.0));
                        let diff: f32 = samples[row_off + sx] - ng;
                        if c == 0 {
                            dr_sum += diff * weight;
                            dr_w += weight;
                        } else if c == 2 {
                            db_sum += diff * weight;
                            db_w += weight;
                        }
                    }
                }
                let r: f32 = if known == 0 {
                    samples[y * w + x]
                } else if dr_w > 0.0 {
                    (g_cur + dr_sum / dr_w).max(0.0)
                } else {
                    g_cur
                };
                let b: f32 = if known == 2 {
                    samples[y * w + x]
                } else if db_w > 0.0 {
                    (g_cur + db_sum / db_w).max(0.0)
                } else {
                    g_cur
                };
                let base: usize = x * 4;
                out_row[base] = r;
                out_row[base + 1] = g_cur;
                out_row[base + 2] = b;
                out_row[base + 3] = 1.0;
            }
        });
    Rgba32FImage::from_raw(width, height, rgba)
}
