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
