use super::*;

/// Fast SIMD-vectorizable cube root accurate to full `f32` precision (`< 2e-7` relative error).
///
/// # Arguments
///
/// - `f32` - Input scalar value.
///
/// # Returns
///
/// - `f32` - Cube root preserving sign and zero.
fn fast_cbrt(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let ax: f32 = x.abs();
    if ax < 1.0e-30 {
        return 0.0;
    }
    if ax > 1.0e36 {
        return x.cbrt();
    }
    let seed: u32 = ax.to_bits() / 3 + 0x2a51_7d47;
    let y0: f32 = f32::from_bits(seed);
    let y1: f32 = (2.0 * y0 + ax / (y0 * y0)) * (1.0 / 3.0);
    let y2: f32 = (2.0 * y1 + ax / (y1 * y1)) * (1.0 / 3.0);
    y2.copysign(x)
}

/// Convert one RGBA32F pixel into finite OKLab `(L, a, b)` coordinates using fast `cbrt`.
///
/// # Arguments
///
/// - `&[f32; 4]` - Source linear RGBA pixel.
///
/// # Returns
///
/// - `(f32, f32, f32)` - Finite `(L, a, b)` tuple.
fn rgba_to_oklab_scalar(px: &[f32; 4]) -> (f32, f32, f32) {
    let r: f32 = if px[0].is_finite() {
        px[0].clamp(-1.0e12, 1.0e12)
    } else {
        0.0
    };
    let g: f32 = if px[1].is_finite() {
        px[1].clamp(-1.0e12, 1.0e12)
    } else {
        0.0
    };
    let b: f32 = if px[2].is_finite() {
        px[2].clamp(-1.0e12, 1.0e12)
    } else {
        0.0
    };
    let l_: f32 = fast_cbrt(0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b);
    let m_: f32 = fast_cbrt(0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b);
    let s_: f32 = fast_cbrt(0.088_302_46 * r + 0.281_718_84 * g + 0.629_978_7 * b);
    (
        0.210_454_26 * l_ + 0.793_617_8 * m_ - 0.004_072_047 * s_,
        1.977_998_5 * l_ - 2.428_592_2 * m_ + 0.450_593_7 * s_,
        0.025_904_037 * l_ + 0.782_771_77 * m_ - 0.808_675_77 * s_,
    )
}

/// Convert one OKLab `(L, a, b)` triplet and alpha value into finite linear RGBA.
///
/// # Arguments
///
/// - `f32` - OKLab `L`.
/// - `f32` - OKLab `a`.
/// - `f32` - OKLab `b`.
/// - `f32` - Preserved alpha channel.
///
/// # Returns
///
/// - `[f32; 4]` - Reconstructed linear RGBA pixel.
fn oklab_to_rgba_scalar(lv: f32, av: f32, bv: f32, alpha: f32) -> [f32; 4] {
    let l_: f32 = lv + 0.396_337_78 * av + 0.215_803_76 * bv;
    let m_: f32 = lv - 0.105_561_346 * av - 0.063_854_17 * bv;
    let s_: f32 = lv - 0.089_484_18 * av - 1.291_485_5 * bv;
    let l: f32 = l_ * l_ * l_;
    let m: f32 = m_ * m_ * m_;
    let s: f32 = s_ * s_ * s_;
    [
        sanitize_finite(4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s),
        sanitize_finite(-1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s),
        sanitize_finite(-0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s),
        alpha,
    ]
}

/// Convert an RGBA32F image into three OKLab planes `(L, a, b)` using SIMD-friendly fast `cbrt`.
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
    let pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..n];
    if n < 262_144 {
        for i in 0..n {
            let (lv, av, bv): (f32, f32, f32) = rgba_to_oklab_scalar(&pixels[i]);
            l_plane[i] = lv;
            a_plane[i] = av;
            b_plane[i] = bv;
        }
    } else {
        (
            l_plane.par_chunks_mut(4096),
            a_plane.par_chunks_mut(4096),
            b_plane.par_chunks_mut(4096),
            pixels.par_chunks(4096),
        )
            .into_par_iter()
            .for_each(|(lc, ac, bc, pc): OklabChunkTuple<'_>| {
                for i in 0..pc.len() {
                    let (lv, av, bv): (f32, f32, f32) = rgba_to_oklab_scalar(&pc[i]);
                    lc[i] = lv;
                    ac[i] = av;
                    bc[i] = bv;
                }
            });
    }
    (l_plane, a_plane, b_plane)
}

/// Reconstruct an RGBA32F image from OKLab planes while preserving original alpha without redundant cloning.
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
    let (w, h): (u32, u32) = reference.dimensions();
    let n: usize = w as usize * h as usize;
    let src_px: &[[f32; 4]] = &reference.as_raw().as_chunks::<4>().0[..n];
    let mut raw: Vec<f32> = vec![0.0; n * 4];
    if n < 262_144 {
        let dst_px: &mut [[f32; 4]] = raw.as_chunks_mut::<4>().0;
        for i in 0..n {
            dst_px[i] = oklab_to_rgba_scalar(l_plane[i], a_plane[i], b_plane[i], src_px[i][3]);
        }
    } else {
        raw.par_chunks_mut(4096 * 4).enumerate().for_each(
            |(chunk_idx, chunk): (usize, &mut [f32])| {
                let start: usize = chunk_idx * 4096;
                let dst_px: &mut [[f32; 4]] = chunk.as_chunks_mut::<4>().0;
                for (k, slot) in dst_px.iter_mut().enumerate() {
                    let i: usize = start + k;
                    *slot = oklab_to_rgba_scalar(l_plane[i], a_plane[i], b_plane[i], src_px[i][3]);
                }
            },
        );
    }
    Rgba32FImage::from_raw(w, h, raw).unwrap_or_else(|| reference.clone())
}

/// Fast branchless SIMD-vectorizable approximation to `exp(-z)` for non-negative `z`.
///
/// # Arguments
///
/// - `f32` - Non-negative exponent magnitude `z`.
///
/// # Returns
///
/// - `f32` - Accurate weight approximation in `[0, 1]`.
fn fast_exp_neg(z: f32) -> f32 {
    let zc: f32 = z.clamp(0.0, 14.0);
    let mask: f32 = if z < 14.0 { 1.0 } else { 0.0 };
    let t: f32 = -zc * LOG2_E;
    let n: f32 = t.floor();
    let f: f32 = t - n;
    let ni: i32 = n as i32;
    let pow2_n: f32 = f32::from_bits(((ni + 127) as u32) << 23);
    let poly: f32 =
        1.0 + f * (0.693_032_1 + f * (0.241_379_8 + f * (0.052_032_4 + f * 0.013_555_8)));
    pow2_n * poly * mask
}

/// Accumulate Darbon Integral-Image NLM weights for one tile across all half-shifts into a band slice.
///
/// # Arguments
///
/// - `&[f32]` - Full row-major input plane.
/// - `NlmTileSpec` - Immutable image dimensions, search radius, patch radius, and decay constant.
/// - `[usize; 4]` - Tile rectangle `[tx0, ty0, tw, th]`.
/// - `&mut NlmTileScratch` - Reusable per-thread L1 tile scratch buffers.
/// - `&mut [f32]` - Output row-band slice of width `spec.w` starting at row `ty0`.
fn nlm_process_tile(
    plane: &[f32],
    spec: NlmTileSpec,
    rect: [usize; 4],
    scratch: &mut NlmTileScratch,
    band_out: &mut [f32],
) {
    let w: usize = spec.w;
    let h: usize = spec.h;
    let sr: usize = spec.sr;
    let pr: usize = spec.pr;
    let inv_h2: f32 = spec.inv_h2;
    let [tx0, ty0, tw, th]: [usize; 4] = rect;
    let margin: usize = sr + pr;
    let pw: usize = tw + 2 * margin;
    let ph: usize = th + 2 * margin;
    scratch.src_pad.resize(pw * ph, 0.0);
    let max_x: isize = (w - 1) as isize;
    let max_y: isize = (h - 1) as isize;
    let m_i: isize = margin as isize;
    let tx0_i: isize = tx0 as isize;
    let ty0_i: isize = ty0 as isize;
    for py in 0..ph {
        let sy: usize = (ty0_i + py as isize - m_i).clamp(0, max_y) as usize;
        let src_row: &[f32] = &plane[sy * w..(sy + 1) * w];
        let dst_row: &mut [f32] = &mut scratch.src_pad[py * pw..(py + 1) * pw];
        for (px, dst) in dst_row.iter_mut().enumerate() {
            let sx: usize = (tx0_i + px as isize - m_i).clamp(0, max_x) as usize;
            *dst = src_row[sx];
        }
    }
    let tile_len: usize = tw * th;
    scratch.sum.clear();
    scratch.sum.resize(tile_len, 0.0);
    scratch.w_sum.clear();
    scratch.w_sum.resize(tile_len, 0.0);
    scratch.max_w.clear();
    scratch.max_w.resize(tile_len, 0.0);
    let sr_i: isize = sr as isize;
    let pr_i: isize = pr as isize;
    let patch_span: usize = 2 * pr + 1;
    let max_sd: f32 = 16.0 / inv_h2.max(1.0e-9);
    for dy in 0..=sr_i {
        let dx_start: isize = if dy == 0 { 1 } else { -sr_i };
        for dx in dx_start..=sr_i {
            let abs_dx: usize = dx.unsigned_abs();
            let abs_dy: usize = dy as usize;
            let u_min: isize = if dx > 0 { -dx } else { 0 } - pr_i;
            let v_min: isize = -dy - pr_i;
            let uw: usize = tw + abs_dx + 2 * pr;
            let uh: usize = th + abs_dy + 2 * pr;
            let sat_w: usize = uw + 1;
            scratch.sat.resize(sat_w * (uh + 1), 0.0);
            scratch.sat[..sat_w].fill(0.0);
            let pad_u0: usize = (m_i + u_min) as usize;
            let pad_v0: usize = (m_i + v_min) as usize;
            let sh_u0: usize = (m_i + u_min + dx) as usize;
            let sh_v0: usize = (m_i + v_min + dy) as usize;
            for rv in 0..uh {
                let row_a: &[f32] =
                    &scratch.src_pad[(pad_v0 + rv) * pw + pad_u0..(pad_v0 + rv) * pw + pad_u0 + uw];
                let row_b: &[f32] =
                    &scratch.src_pad[(sh_v0 + rv) * pw + sh_u0..(sh_v0 + rv) * pw + sh_u0 + uw];
                let (prev_all, curr_all): (&mut [f32], &mut [f32]) =
                    scratch.sat.split_at_mut((rv + 1) * sat_w);
                let prev_sat: &[f32] = &prev_all[rv * sat_w + 1..rv * sat_w + 1 + uw];
                let curr_sat: &mut [f32] = &mut curr_all[..sat_w];
                curr_sat[0] = 0.0;
                let curr_dst: &mut [f32] = &mut curr_sat[1..1 + uw];
                let mut row_acc: f32 = 0.0;
                for ru in 0..uw {
                    let d: f32 = row_a[ru] - row_b[ru];
                    let sd: f32 = (d * d).min(max_sd);
                    row_acc += sd;
                    curr_dst[ru] = prev_sat[ru] + row_acc;
                }
            }
            let pos_c0: usize = (-pr_i - u_min) as usize;
            let pos_r0: usize = (-pr_i - v_min) as usize;
            let neg_c0: usize = (-dx - pr_i - u_min) as usize;
            let neg_r0: usize = (-dy - pr_i - v_min) as usize;
            let pos_px_x0: usize = (m_i + dx) as usize;
            let pos_px_y0: usize = (m_i + dy) as usize;
            let neg_px_x0: usize = (m_i - dx) as usize;
            let neg_px_y0: usize = (m_i - dy) as usize;
            for y in 0..th {
                let t_base: usize = y * tw;
                let pr_top: usize = (pos_r0 + y) * sat_w + pos_c0;
                let pr_bot: usize = (pos_r0 + y + patch_span) * sat_w + pos_c0;
                let nr_top: usize = (neg_r0 + y) * sat_w + neg_c0;
                let nr_bot: usize = (neg_r0 + y + patch_span) * sat_w + neg_c0;
                let pt0: &[f32] = &scratch.sat[pr_top..pr_top + tw];
                let pt1: &[f32] = &scratch.sat[pr_top + patch_span..pr_top + patch_span + tw];
                let pb0: &[f32] = &scratch.sat[pr_bot..pr_bot + tw];
                let pb1: &[f32] = &scratch.sat[pr_bot + patch_span..pr_bot + patch_span + tw];
                let nt0: &[f32] = &scratch.sat[nr_top..nr_top + tw];
                let nt1: &[f32] = &scratch.sat[nr_top + patch_span..nr_top + patch_span + tw];
                let nb0: &[f32] = &scratch.sat[nr_bot..nr_bot + tw];
                let nb1: &[f32] = &scratch.sat[nr_bot + patch_span..nr_bot + patch_span + tw];
                let pos_nbr: &[f32] = &scratch.src_pad
                    [(pos_px_y0 + y) * pw + pos_px_x0..(pos_px_y0 + y) * pw + pos_px_x0 + tw];
                let neg_nbr: &[f32] = &scratch.src_pad
                    [(neg_px_y0 + y) * pw + neg_px_x0..(neg_px_y0 + y) * pw + neg_px_x0 + tw];
                let sum_row: &mut [f32] = &mut scratch.sum[t_base..t_base + tw];
                let wsum_row: &mut [f32] = &mut scratch.w_sum[t_base..t_base + tw];
                let maxw_row: &mut [f32] = &mut scratch.max_w[t_base..t_base + tw];
                for x in 0..tw {
                    let d2_pos: f32 = (pb1[x] - pb0[x]) - (pt1[x] - pt0[x]);
                    let w_pos: f32 = fast_exp_neg(d2_pos * inv_h2);
                    let d2_neg: f32 = (nb1[x] - nb0[x]) - (nt1[x] - nt0[x]);
                    let w_neg: f32 = fast_exp_neg(d2_neg * inv_h2);
                    sum_row[x] += w_pos * pos_nbr[x] + w_neg * neg_nbr[x];
                    wsum_row[x] += w_pos + w_neg;
                    maxw_row[x] = maxw_row[x].max(w_pos.max(w_neg));
                }
            }
        }
    }
    for y in 0..th {
        let t_base: usize = y * tw;
        let center_row: &[f32] =
            &scratch.src_pad[(margin + y) * pw + margin..(margin + y) * pw + margin + tw];
        let dst_row: &mut [f32] = &mut band_out[y * w + tx0..y * w + tx0 + tw];
        let sum_row: &[f32] = &scratch.sum[t_base..t_base + tw];
        let wsum_row: &[f32] = &scratch.w_sum[t_base..t_base + tw];
        let maxw_row: &[f32] = &scratch.max_w[t_base..t_base + tw];
        for x in 0..tw {
            let self_w: f32 = maxw_row[x].max(1.0e-4);
            dst_row[x] = (sum_row[x] + self_w * center_row[x]) / (wsum_row[x] + self_w);
        }
    }
}

/// Apply O(N * S^2) Darbon Integral-Image Non-Local Means denoising to a 2D scalar plane in parallel tiles.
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
    let wu: usize = w as usize;
    let hu: usize = h as usize;
    let sr: usize = search.clamp(1, MAX_NLM_SEARCH) as usize;
    let pr: usize = if wu >= 32 && hu >= 32 { 2 } else { 1 };
    let patch_area: f32 = ((2 * pr + 1) * (2 * pr + 1)) as f32;
    let inv_h2: f32 = 1.0 / (sigma * sigma * patch_area).max(1.0e-9);
    let mut out: Vec<f32> = vec![0.0; plane.len()];
    let threads: usize = current_num_threads().max(1);
    let tile_rows: usize = hu.div_ceil(threads * 2).clamp(16, NLM_TILE_SIZE);
    let tile_cols: usize = NLM_TILE_SIZE;
    let cols_per_band: usize = wu.div_ceil(tile_cols);
    let spec: NlmTileSpec = NlmTileSpec {
        w: wu,
        h: hu,
        sr,
        pr,
        inv_h2,
    };
    out.par_chunks_mut(tile_rows * wu)
        .enumerate()
        .for_each_init(
            || NlmTileScratch {
                src_pad: Vec::with_capacity((tile_cols + 24) * (tile_rows + 24)),
                sat: Vec::with_capacity((tile_cols + 24) * (tile_rows + 24)),
                sum: Vec::with_capacity(tile_cols * tile_rows),
                w_sum: Vec::with_capacity(tile_cols * tile_rows),
                max_w: Vec::with_capacity(tile_cols * tile_rows),
            },
            |scratch: &mut NlmTileScratch, (band_y, band_slice): (usize, &mut [f32])| {
                let ty0: usize = band_y * tile_rows;
                let th: usize = band_slice.len() / wu;
                for tx_idx in 0..cols_per_band {
                    let tx0: usize = tx_idx * tile_cols;
                    let tw: usize = (wu - tx0).min(tile_cols);
                    nlm_process_tile(plane, spec, [tx0, ty0, tw, th], scratch, band_slice);
                }
            },
        );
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
    let len: usize = plane.len();
    let mut current: Vec<f32> = plane.to_vec();
    let mut h_pass: Vec<f32> = vec![0.0; len];
    let mut smooth: Vec<f32> = vec![0.0; len];
    let mut details: Vec<Vec<f32>> = Vec::with_capacity(4);
    for scale in 0..4_u32 {
        let step: usize = 1_usize << scale;
        let step_i: i32 = step as i32;
        let pad: usize = 2 * step;
        h_pass.par_chunks_exact_mut(wu).enumerate().for_each(
            |(y, dst_row): (usize, &mut [f32])| {
                let src_row: &[f32] = &current[y * wu..(y + 1) * wu];
                let left_end: usize = pad.min(wu);
                for x in 0..left_end {
                    let xi: i32 = x as i32;
                    let c0: usize = (xi - 2 * step_i).clamp(0, wi - 1) as usize;
                    let c1: usize = (xi - step_i).clamp(0, wi - 1) as usize;
                    let c3: usize = (xi + step_i).clamp(0, wi - 1) as usize;
                    let c4: usize = (xi + 2 * step_i).clamp(0, wi - 1) as usize;
                    dst_row[x] = 0.0625 * (src_row[c0] + src_row[c4])
                        + 0.25 * (src_row[c1] + src_row[c3])
                        + 0.375 * src_row[x];
                }
                if wu > 2 * pad {
                    let right_start: usize = wu - pad;
                    for x in pad..right_start {
                        dst_row[x] = 0.0625 * (src_row[x - pad] + src_row[x + pad])
                            + 0.25 * (src_row[x - step] + src_row[x + step])
                            + 0.375 * src_row[x];
                    }
                    for x in right_start..wu {
                        let xi: i32 = x as i32;
                        let c0: usize = (xi - 2 * step_i).clamp(0, wi - 1) as usize;
                        let c1: usize = (xi - step_i).clamp(0, wi - 1) as usize;
                        let c3: usize = (xi + step_i).clamp(0, wi - 1) as usize;
                        let c4: usize = (xi + 2 * step_i).clamp(0, wi - 1) as usize;
                        dst_row[x] = 0.0625 * (src_row[c0] + src_row[c4])
                            + 0.25 * (src_row[c1] + src_row[c3])
                            + 0.375 * src_row[x];
                    }
                } else {
                    for x in left_end..wu {
                        let xi: i32 = x as i32;
                        let c0: usize = (xi - 2 * step_i).clamp(0, wi - 1) as usize;
                        let c1: usize = (xi - step_i).clamp(0, wi - 1) as usize;
                        let c3: usize = (xi + step_i).clamp(0, wi - 1) as usize;
                        let c4: usize = (xi + 2 * step_i).clamp(0, wi - 1) as usize;
                        dst_row[x] = 0.0625 * (src_row[c0] + src_row[c4])
                            + 0.25 * (src_row[c1] + src_row[c3])
                            + 0.375 * src_row[x];
                    }
                }
            },
        );
        let mut detail: Vec<f32> = vec![0.0; len];
        smooth
            .par_chunks_exact_mut(wu)
            .zip(detail.par_chunks_exact_mut(wu))
            .enumerate()
            .for_each(
                |(y, (dst_row, det_row)): (usize, (&mut [f32], &mut [f32]))| {
                    let yi: i32 = y as i32;
                    let r0: &[f32] =
                        &h_pass[(yi - 2 * step_i).clamp(0, hi - 1) as usize * wu..][..wu];
                    let r1: &[f32] = &h_pass[(yi - step_i).clamp(0, hi - 1) as usize * wu..][..wu];
                    let r2: &[f32] = &h_pass[y * wu..][..wu];
                    let r3: &[f32] = &h_pass[(yi + step_i).clamp(0, hi - 1) as usize * wu..][..wu];
                    let r4: &[f32] =
                        &h_pass[(yi + 2 * step_i).clamp(0, hi - 1) as usize * wu..][..wu];
                    let cur_row: &[f32] = &current[y * wu..][..wu];
                    for x in 0..wu {
                        let sm: f32 =
                            0.0625 * (r0[x] + r4[x]) + 0.25 * (r1[x] + r3[x]) + 0.375 * r2[x];
                        dst_row[x] = sm;
                        det_row[x] = cur_row[x] - sm;
                    }
                },
            );
        details.push(detail);
        swap(&mut current, &mut smooth);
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

/// Apply linear-time He-Sun-Tang edge-preserving guided filter with an arbitrary guide plane and minimal reusable buffers.
///
/// # Arguments
///
/// - `&[f32]` - Edge-defining guide plane `I`.
/// - `&[f32]` - Input filtering plane `p`.
/// - `u32` - Width.
/// - `u32` - Height.
/// - `u32` - Box window radius.
/// - `f32` - Regularization variance `eps`.
///
/// # Returns
///
/// - `Vec<f32>` - Edge-preserving filtered plane.
pub(crate) fn guided_filter_with_guide(
    guide: &[f32],
    src: &[f32],
    w: u32,
    h: u32,
    radius: u32,
    eps: f32,
) -> Vec<f32> {
    if eps <= 1.0e-9 || w == 0 || h == 0 {
        return src.to_vec();
    }
    let n: usize = guide.len();
    let r: u32 = radius.clamp(1, MAX_LOCAL_RADIUS);
    let mut scratch: Vec<f32> = vec![0.0; n];
    let mut mean_i: Vec<f32> = vec![0.0; n];
    let mut mean_p: Vec<f32> = vec![0.0; n];
    let mut buf_a: Vec<f32> = vec![0.0; n];
    let mut buf_b: Vec<f32> = vec![0.0; n];
    box_blur_into(guide, &mut scratch, &mut mean_i, w, h, r);
    box_blur_into(src, &mut scratch, &mut mean_p, w, h, r);
    buf_a
        .par_iter_mut()
        .zip(guide.par_iter())
        .for_each(|(dst, &g): (&mut f32, &f32)| {
            *dst = g * g;
        });
    let mut mean_ii: Vec<f32> = vec![0.0; n];
    box_blur_into(&buf_a, &mut scratch, &mut mean_ii, w, h, r);
    buf_b
        .par_iter_mut()
        .zip(guide.par_iter())
        .zip(src.par_iter())
        .for_each(|((dst, &g), &p): ((&mut f32, &f32), &f32)| {
            *dst = g * p;
        });
    let mut mean_ip: Vec<f32> = vec![0.0; n];
    box_blur_into(&buf_b, &mut scratch, &mut mean_ip, w, h, r);
    buf_a
        .par_iter_mut()
        .zip(buf_b.par_iter_mut())
        .enumerate()
        .for_each(|(i, (a, b)): (usize, (&mut f32, &mut f32))| {
            let mi: f32 = mean_i[i];
            let mp: f32 = mean_p[i];
            let var: f32 = (mean_ii[i] - mi * mi).max(0.0);
            let cov: f32 = mean_ip[i] - mi * mp;
            let coef: f32 = cov / (var + eps);
            *a = coef;
            *b = mp - coef * mi;
        });
    box_blur_into(&buf_a, &mut scratch, &mut mean_i, w, h, r);
    box_blur_into(&buf_b, &mut scratch, &mut mean_p, w, h, r);
    buf_a
        .par_iter_mut()
        .enumerate()
        .for_each(|(i, out): (usize, &mut f32)| {
            *out = mean_i[i] * guide[i] + mean_p[i];
        });
    buf_a
}

/// Apply linear-time He-Sun-Tang edge-preserving self-guided filter with minimal buffer reuse.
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
    let n: usize = plane.len();
    let r: u32 = radius.clamp(1, MAX_LOCAL_RADIUS);
    let mut scratch: Vec<f32> = vec![0.0; n];
    let mut mean_i: Vec<f32> = vec![0.0; n];
    let mut buf_a: Vec<f32> = vec![0.0; n];
    let mut buf_b: Vec<f32> = vec![0.0; n];
    box_blur_into(plane, &mut scratch, &mut mean_i, w, h, r);
    buf_a
        .par_iter_mut()
        .zip(plane.par_iter())
        .for_each(|(dst, &v): (&mut f32, &f32)| {
            *dst = v * v;
        });
    box_blur_into(&buf_a, &mut scratch, &mut buf_b, w, h, r);
    buf_a
        .par_iter_mut()
        .zip(buf_b.par_iter_mut())
        .enumerate()
        .for_each(|(i, (a, b)): (usize, (&mut f32, &mut f32))| {
            let mi: f32 = mean_i[i];
            let var: f32 = (*b - mi * mi).max(0.0);
            let coef: f32 = var / (var + eps);
            *a = coef;
            *b = mi - coef * mi;
        });
    let mut mean_b: Vec<f32> = vec![0.0; n];
    box_blur_into(&buf_a, &mut scratch, &mut mean_i, w, h, r);
    box_blur_into(&buf_b, &mut scratch, &mut mean_b, w, h, r);
    buf_a
        .par_iter_mut()
        .enumerate()
        .for_each(|(i, out): (usize, &mut f32)| {
            *out = mean_i[i] * plane[i] + mean_b[i];
        });
    buf_a
}

/// Apply O(1)-radius Paris & Durand Quantized Bilateral Grid filtering to a scalar plane.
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
    let wu: usize = w as usize;
    let hu: usize = h as usize;
    let r: u32 = radius.clamp(1, MAX_DENOISE_RADIUS);
    let (min_v, max_v): (f32, f32) = if plane.len() < 262_144 {
        let mut lo: f32 = f32::INFINITY;
        let mut hi: f32 = f32::NEG_INFINITY;
        for &v in plane {
            if v.is_finite() {
                lo = lo.min(v);
                hi = hi.max(v);
            }
        }
        (lo, hi)
    } else {
        plane
            .par_iter()
            .fold(
                || (f32::INFINITY, f32::NEG_INFINITY),
                |(lo, hi): (f32, f32), &v: &f32| {
                    if v.is_finite() {
                        (lo.min(v), hi.max(v))
                    } else {
                        (lo, hi)
                    }
                },
            )
            .reduce(
                || (f32::INFINITY, f32::NEG_INFINITY),
                |(l1, h1): (f32, f32), (l2, h2): (f32, f32)| (l1.min(l2), h1.max(h2)),
            )
    };
    let span: f32 = max_v - min_v;
    if !span.is_finite() || span <= 1.0e-7 {
        return plane
            .iter()
            .map(|&v: &f32| if v.is_finite() { v } else { 0.0 })
            .collect();
    }
    let spatial_s: f32 = (r as f32 * 0.6).max(0.8);
    let s_s: f32 = spatial_s.max(1.0);
    let s_r: f32 = range_sigma.max(span / (MAX_BILATERAL_DEPTH - 2 * BILATERAL_PAD - 2) as f32);
    let pad: usize = BILATERAL_PAD;
    let inner_w: usize = ((wu as f32 / s_s).ceil() as usize).max(1);
    let inner_h: usize = ((hu as f32 / s_s).ceil() as usize).max(1);
    let inner_d: usize = ((span / s_r).ceil() as usize).max(1) + 1;
    let gw: usize = inner_w + 2 * pad;
    let gh: usize = inner_h + 2 * pad;
    let gd: usize = inner_d + 2 * pad;
    let off_x: f32 = 0.5 * (inner_w as f32 * s_s - wu as f32);
    let off_y: f32 = 0.5 * (inner_h as f32 * s_s - hu as f32);
    let inv_ss: f32 = 1.0 / s_s;
    let inv_sr: f32 = 1.0 / s_r;
    let row_stride: usize = gw * gd;
    let mut grid: Vec<[f32; 2]> = vec![[0.0; 2]; gh * row_stride];
    if plane.len() < 262_144 {
        for (gy, g_row) in grid.chunks_exact_mut(row_stride).enumerate() {
            if gy < pad || gy >= pad + inner_h {
                continue;
            }
            let gy_rel: f32 = (gy - pad) as f32;
            let y_start: usize = if gy == pad {
                0
            } else {
                (((gy_rel * s_s - off_y - 0.5).floor() - 1.0).max(0.0) as usize).min(hu)
            };
            let y_end: usize = if gy == pad + inner_h - 1 {
                hu
            } else {
                (((gy_rel + 1.0) * s_s - off_y - 0.5).ceil() + 2.0).max(0.0) as usize
            }
            .min(hu);
            for y in y_start..y_end {
                let fy: f32 = (y as f32 + 0.5 + off_y) * inv_ss;
                let gy_check: usize = (fy.floor().max(0.0) as usize).min(inner_h - 1) + pad;
                if gy_check != gy {
                    continue;
                }
                let src_row: &[f32] = &plane[y * wu..(y + 1) * wu];
                for (x, &v) in src_row.iter().enumerate() {
                    if !v.is_finite() {
                        continue;
                    }
                    let fx: f32 = (x as f32 + 0.5 + off_x) * inv_ss;
                    let gx: usize = (fx.floor().max(0.0) as usize).min(inner_w - 1) + pad;
                    let fz: f32 = ((v - min_v) * inv_sr).clamp(0.0, (inner_d - 1) as f32);
                    let gz0: usize = (fz.floor() as usize).min(inner_d - 1) + pad;
                    let tz: f32 = fz - fz.floor();
                    let w0: f32 = 1.0 - tz;
                    let base: usize = gx * gd + gz0;
                    g_row[base][0] += v * w0;
                    g_row[base][1] += w0;
                    if gz0 + 1 < gd {
                        g_row[base + 1][0] += v * tz;
                        g_row[base + 1][1] += tz;
                    }
                }
            }
        }
    } else {
        grid.par_chunks_exact_mut(row_stride).enumerate().for_each(
            |(gy, g_row): (usize, &mut [[f32; 2]])| {
                if gy < pad || gy >= pad + inner_h {
                    return;
                }
                let gy_rel: f32 = (gy - pad) as f32;
                let y_start: usize = if gy == pad {
                    0
                } else {
                    (((gy_rel * s_s - off_y - 0.5).floor() - 1.0).max(0.0) as usize).min(hu)
                };
                let y_end: usize = if gy == pad + inner_h - 1 {
                    hu
                } else {
                    (((gy_rel + 1.0) * s_s - off_y - 0.5).ceil() + 2.0).max(0.0) as usize
                }
                .min(hu);
                for y in y_start..y_end {
                    let fy: f32 = (y as f32 + 0.5 + off_y) * inv_ss;
                    let gy_check: usize = (fy.floor().max(0.0) as usize).min(inner_h - 1) + pad;
                    if gy_check != gy {
                        continue;
                    }
                    let src_row: &[f32] = &plane[y * wu..(y + 1) * wu];
                    for (x, &v) in src_row.iter().enumerate() {
                        if !v.is_finite() {
                            continue;
                        }
                        let fx: f32 = (x as f32 + 0.5 + off_x) * inv_ss;
                        let gx: usize = (fx.floor().max(0.0) as usize).min(inner_w - 1) + pad;
                        let fz: f32 = ((v - min_v) * inv_sr).clamp(0.0, (inner_d - 1) as f32);
                        let gz0: usize = (fz.floor() as usize).min(inner_d - 1) + pad;
                        let tz: f32 = fz - fz.floor();
                        let w0: f32 = 1.0 - tz;
                        let base: usize = gx * gd + gz0;
                        g_row[base][0] += v * w0;
                        g_row[base][1] += w0;
                        if gz0 + 1 < gd {
                            g_row[base + 1][0] += v * tz;
                            g_row[base + 1][1] += tz;
                        }
                    }
                }
            },
        );
    }
    let mut blur_z: Vec<[f32; 2]> = vec![[0.0; 2]; grid.len()];
    let k0: f32 = GAUSS_5_TAP[0];
    let k1: f32 = GAUSS_5_TAP[1];
    let k2: f32 = GAUSS_5_TAP[2];
    if grid.len() < 262_144 {
        for gy in 0..gh {
            let src_row: &[[f32; 2]] = &grid[gy * row_stride..(gy + 1) * row_stride];
            let dst_row: &mut [[f32; 2]] = &mut blur_z[gy * row_stride..(gy + 1) * row_stride];
            for gx in 0..gw {
                let base: usize = gx * gd;
                for gz in 2..gd - 2 {
                    let s0: [f32; 2] = src_row[base + gz - 2];
                    let s1: [f32; 2] = src_row[base + gz - 1];
                    let s2: [f32; 2] = src_row[base + gz];
                    let s3: [f32; 2] = src_row[base + gz + 1];
                    let s4: [f32; 2] = src_row[base + gz + 2];
                    dst_row[base + gz] = [
                        k0 * (s0[0] + s4[0]) + k1 * (s1[0] + s3[0]) + k2 * s2[0],
                        k0 * (s0[1] + s4[1]) + k1 * (s1[1] + s3[1]) + k2 * s2[1],
                    ];
                }
            }
        }
        for gy in 0..gh {
            let src_row: &[[f32; 2]] = &blur_z[gy * row_stride..(gy + 1) * row_stride];
            let dst_row: &mut [[f32; 2]] = &mut grid[gy * row_stride..(gy + 1) * row_stride];
            for gx in 2..gw - 2 {
                let b0: usize = (gx - 2) * gd;
                let b1: usize = (gx - 1) * gd;
                let b2: usize = gx * gd;
                let b3: usize = (gx + 1) * gd;
                let b4: usize = (gx + 2) * gd;
                for gz in 0..gd {
                    dst_row[b2 + gz] = [
                        k0 * (src_row[b0 + gz][0] + src_row[b4 + gz][0])
                            + k1 * (src_row[b1 + gz][0] + src_row[b3 + gz][0])
                            + k2 * src_row[b2 + gz][0],
                        k0 * (src_row[b0 + gz][1] + src_row[b4 + gz][1])
                            + k1 * (src_row[b1 + gz][1] + src_row[b3 + gz][1])
                            + k2 * src_row[b2 + gz][1],
                    ];
                }
            }
        }
        for gy in 0..gh {
            let dst_row: &mut [[f32; 2]] = &mut blur_z[gy * row_stride..(gy + 1) * row_stride];
            if gy < 2 || gy >= gh - 2 {
                dst_row.fill([0.0; 2]);
                continue;
            }
            let r0: &[[f32; 2]] = &grid[(gy - 2) * row_stride..(gy - 1) * row_stride];
            let r1: &[[f32; 2]] = &grid[(gy - 1) * row_stride..gy * row_stride];
            let r2: &[[f32; 2]] = &grid[gy * row_stride..(gy + 1) * row_stride];
            let r3: &[[f32; 2]] = &grid[(gy + 1) * row_stride..(gy + 2) * row_stride];
            let r4: &[[f32; 2]] = &grid[(gy + 2) * row_stride..(gy + 3) * row_stride];
            for idx in 0..row_stride {
                dst_row[idx] = [
                    k0 * (r0[idx][0] + r4[idx][0])
                        + k1 * (r1[idx][0] + r3[idx][0])
                        + k2 * r2[idx][0],
                    k0 * (r0[idx][1] + r4[idx][1])
                        + k1 * (r1[idx][1] + r3[idx][1])
                        + k2 * r2[idx][1],
                ];
            }
        }
    } else {
        blur_z
            .par_chunks_exact_mut(row_stride)
            .enumerate()
            .for_each(|(gy, dst_row): (usize, &mut [[f32; 2]])| {
                let src_row: &[[f32; 2]] = &grid[gy * row_stride..(gy + 1) * row_stride];
                for gx in 0..gw {
                    let base: usize = gx * gd;
                    for gz in 2..gd - 2 {
                        let s0: [f32; 2] = src_row[base + gz - 2];
                        let s1: [f32; 2] = src_row[base + gz - 1];
                        let s2: [f32; 2] = src_row[base + gz];
                        let s3: [f32; 2] = src_row[base + gz + 1];
                        let s4: [f32; 2] = src_row[base + gz + 2];
                        dst_row[base + gz] = [
                            k0 * (s0[0] + s4[0]) + k1 * (s1[0] + s3[0]) + k2 * s2[0],
                            k0 * (s0[1] + s4[1]) + k1 * (s1[1] + s3[1]) + k2 * s2[1],
                        ];
                    }
                }
            });
        grid.par_chunks_exact_mut(row_stride).enumerate().for_each(
            |(gy, dst_row): (usize, &mut [[f32; 2]])| {
                let src_row: &[[f32; 2]] = &blur_z[gy * row_stride..(gy + 1) * row_stride];
                for gx in 2..gw - 2 {
                    let b0: usize = (gx - 2) * gd;
                    let b1: usize = (gx - 1) * gd;
                    let b2: usize = gx * gd;
                    let b3: usize = (gx + 1) * gd;
                    let b4: usize = (gx + 2) * gd;
                    for gz in 0..gd {
                        dst_row[b2 + gz] = [
                            k0 * (src_row[b0 + gz][0] + src_row[b4 + gz][0])
                                + k1 * (src_row[b1 + gz][0] + src_row[b3 + gz][0])
                                + k2 * src_row[b2 + gz][0],
                            k0 * (src_row[b0 + gz][1] + src_row[b4 + gz][1])
                                + k1 * (src_row[b1 + gz][1] + src_row[b3 + gz][1])
                                + k2 * src_row[b2 + gz][1],
                        ];
                    }
                }
            },
        );
        blur_z
            .par_chunks_exact_mut(row_stride)
            .enumerate()
            .for_each(|(gy, dst_row): (usize, &mut [[f32; 2]])| {
                if gy < 2 || gy >= gh - 2 {
                    dst_row.fill([0.0; 2]);
                    return;
                }
                let r0: &[[f32; 2]] = &grid[(gy - 2) * row_stride..(gy - 1) * row_stride];
                let r1: &[[f32; 2]] = &grid[(gy - 1) * row_stride..gy * row_stride];
                let r2: &[[f32; 2]] = &grid[gy * row_stride..(gy + 1) * row_stride];
                let r3: &[[f32; 2]] = &grid[(gy + 1) * row_stride..(gy + 2) * row_stride];
                let r4: &[[f32; 2]] = &grid[(gy + 2) * row_stride..(gy + 3) * row_stride];
                for idx in 0..row_stride {
                    dst_row[idx] = [
                        k0 * (r0[idx][0] + r4[idx][0])
                            + k1 * (r1[idx][0] + r3[idx][0])
                            + k2 * r2[idx][0],
                        k0 * (r0[idx][1] + r4[idx][1])
                            + k1 * (r1[idx][1] + r3[idx][1])
                            + k2 * r2[idx][1],
                    ];
                }
            });
    }
    let mut out: Vec<f32> = vec![0.0; plane.len()];
    let max_gx: f32 = (gw - 2) as f32;
    let max_gy: f32 = (gh - 2) as f32;
    let max_gz: f32 = (gd - 2) as f32;
    if plane.len() < 262_144 {
        for (y, dst_row) in out.chunks_exact_mut(wu).enumerate() {
            let fy: f32 = ((y as f32 + 0.5 + off_y) * inv_ss - 0.5 + pad as f32).clamp(0.0, max_gy);
            let y0: usize = fy.floor() as usize;
            let ty: f32 = fy - y0 as f32;
            let row0: &[[f32; 2]] = &blur_z[y0 * row_stride..(y0 + 1) * row_stride];
            let row1: &[[f32; 2]] = &blur_z[(y0 + 1) * row_stride..(y0 + 2) * row_stride];
            let src_row: &[f32] = &plane[y * wu..(y + 1) * wu];
            for x in 0..wu {
                let raw_v: f32 = src_row[x];
                let v: f32 = if raw_v.is_finite() { raw_v } else { min_v };
                let fx: f32 =
                    ((x as f32 + 0.5 + off_x) * inv_ss - 0.5 + pad as f32).clamp(0.0, max_gx);
                let x0: usize = fx.floor() as usize;
                let tx: f32 = fx - x0 as f32;
                let fz: f32 = ((v - min_v) * inv_sr + pad as f32).clamp(0.0, max_gz);
                let z0: usize = fz.floor() as usize;
                let tz: f32 = fz - z0 as f32;
                let i00: usize = x0 * gd + z0;
                let i10: usize = (x0 + 1) * gd + z0;
                let c000: [f32; 2] = row0[i00];
                let c001: [f32; 2] = row0[i00 + 1];
                let c010: [f32; 2] = row0[i10];
                let c011: [f32; 2] = row0[i10 + 1];
                let c100: [f32; 2] = row1[i00];
                let c101: [f32; 2] = row1[i00 + 1];
                let c110: [f32; 2] = row1[i10];
                let c111: [f32; 2] = row1[i10 + 1];
                let wx0: f32 = 1.0 - tx;
                let wy0: f32 = 1.0 - ty;
                let wz0: f32 = 1.0 - tz;
                let s00: [f32; 2] = [c000[0] * wz0 + c001[0] * tz, c000[1] * wz0 + c001[1] * tz];
                let s01: [f32; 2] = [c010[0] * wz0 + c011[0] * tz, c010[1] * wz0 + c011[1] * tz];
                let s10: [f32; 2] = [c100[0] * wz0 + c101[0] * tz, c100[1] * wz0 + c101[1] * tz];
                let s11: [f32; 2] = [c110[0] * wz0 + c111[0] * tz, c110[1] * wz0 + c111[1] * tz];
                let s0: [f32; 2] = [s00[0] * wx0 + s01[0] * tx, s00[1] * wx0 + s01[1] * tx];
                let s1: [f32; 2] = [s10[0] * wx0 + s11[0] * tx, s10[1] * wx0 + s11[1] * tx];
                let val_sum: f32 = s0[0] * wy0 + s1[0] * ty;
                let w_sum: f32 = s0[1] * wy0 + s1[1] * ty;
                dst_row[x] = if w_sum > 1.0e-7 { val_sum / w_sum } else { v };
            }
        }
    } else {
        out.par_chunks_exact_mut(wu)
            .enumerate()
            .for_each(|(y, dst_row): (usize, &mut [f32])| {
                let fy: f32 =
                    ((y as f32 + 0.5 + off_y) * inv_ss - 0.5 + pad as f32).clamp(0.0, max_gy);
                let y0: usize = fy.floor() as usize;
                let ty: f32 = fy - y0 as f32;
                let row0: &[[f32; 2]] = &blur_z[y0 * row_stride..(y0 + 1) * row_stride];
                let row1: &[[f32; 2]] = &blur_z[(y0 + 1) * row_stride..(y0 + 2) * row_stride];
                let src_row: &[f32] = &plane[y * wu..(y + 1) * wu];
                for x in 0..wu {
                    let raw_v: f32 = src_row[x];
                    let v: f32 = if raw_v.is_finite() { raw_v } else { min_v };
                    let fx: f32 =
                        ((x as f32 + 0.5 + off_x) * inv_ss - 0.5 + pad as f32).clamp(0.0, max_gx);
                    let x0: usize = fx.floor() as usize;
                    let tx: f32 = fx - x0 as f32;
                    let fz: f32 = ((v - min_v) * inv_sr + pad as f32).clamp(0.0, max_gz);
                    let z0: usize = fz.floor() as usize;
                    let tz: f32 = fz - z0 as f32;
                    let i00: usize = x0 * gd + z0;
                    let i10: usize = (x0 + 1) * gd + z0;
                    let c000: [f32; 2] = row0[i00];
                    let c001: [f32; 2] = row0[i00 + 1];
                    let c010: [f32; 2] = row0[i10];
                    let c011: [f32; 2] = row0[i10 + 1];
                    let c100: [f32; 2] = row1[i00];
                    let c101: [f32; 2] = row1[i00 + 1];
                    let c110: [f32; 2] = row1[i10];
                    let c111: [f32; 2] = row1[i10 + 1];
                    let wx0: f32 = 1.0 - tx;
                    let wy0: f32 = 1.0 - ty;
                    let wz0: f32 = 1.0 - tz;
                    let s00: [f32; 2] =
                        [c000[0] * wz0 + c001[0] * tz, c000[1] * wz0 + c001[1] * tz];
                    let s01: [f32; 2] =
                        [c010[0] * wz0 + c011[0] * tz, c010[1] * wz0 + c011[1] * tz];
                    let s10: [f32; 2] =
                        [c100[0] * wz0 + c101[0] * tz, c100[1] * wz0 + c101[1] * tz];
                    let s11: [f32; 2] =
                        [c110[0] * wz0 + c111[0] * tz, c110[1] * wz0 + c111[1] * tz];
                    let s0: [f32; 2] = [s00[0] * wx0 + s01[0] * tx, s00[1] * wx0 + s01[1] * tx];
                    let s1: [f32; 2] = [s10[0] * wx0 + s11[0] * tx, s10[1] * wx0 + s11[1] * tx];
                    let val_sum: f32 = s0[0] * wy0 + s1[0] * ty;
                    let w_sum: f32 = s0[1] * wy0 + s1[1] * ty;
                    dst_row[x] = if w_sum > 1.0e-7 { val_sum / w_sum } else { v };
                }
            });
    }
    out
}

/// Dispatches one planar denoising method on a single OKLab channel.
///
/// # Arguments
///
/// - `&[f32]` - Input plane.
/// - `(u32, u32)` - Image `(width, height)`.
/// - `u32` - Spatial filter radius.
/// - `DenoiseMethod` - Selected denoising algorithm.
/// - `f32` - Denoising strength in `0..=1`.
/// - `f32` - Channel scale multiplier.
///
/// # Returns
///
/// - `Vec<f32>` - Denoised plane.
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
