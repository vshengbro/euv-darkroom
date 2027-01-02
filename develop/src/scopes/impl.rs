use super::*;

/// Visual scope and multi-space color probe extensions on [`Develop`].
impl Develop {
    /// Compute full photo and video broadcast scopes (Histogram, Luma Waveform, RGB Parade, Vectorscope, Zone System, Dynamic Range, Linear Excursions).
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear RGBA32F frame.
    /// - `usize` - Horizontal scope resolution (`32..=512`).
    /// - `usize` - Vertical scope resolution (`16..=256`).
    /// - `usize` - Square Vectorscope resolution (`32..=256`).
    ///
    /// # Returns
    ///
    /// - `ImageScopes` - Complete multi-dimensional visual telemetry.
    pub fn compute_scopes(
        image: &Rgba32FImage,
        scope_width: usize,
        scope_height: usize,
        vectorscope_size: usize,
    ) -> ImageScopes {
        let sw: usize = scope_width.clamp(MIN_SCOPE_WIDTH, MAX_SCOPE_WIDTH);
        let sh: usize = scope_height.clamp(MIN_SCOPE_HEIGHT, MAX_SCOPE_HEIGHT);
        let vs: usize = vectorscope_size.clamp(MIN_VECTOR_SIZE, MAX_VECTOR_SIZE);
        let sh_pad: usize = sh.next_power_of_two();
        let sh_mask: usize = sh_pad - 1;
        let vec_len: usize = vs * vs;
        let vec_pad: usize = vec_len.next_power_of_two();
        let vec_mask: usize = vec_pad - 1;
        let (w, h): (u32, u32) = image.dimensions();
        if w > 0 && h > 0 {
            let wu: usize = w as usize;
            let hu: usize = h as usize;
            let total_px: usize = wu * hu;
            let max_col_w: usize = wu.div_ceil(sw);
            let fits_u16: bool = max_col_w.saturating_mul(hu) <= usize::from(u16::MAX);
            if sh_pad == 128 && vs == 128 && total_px >= 65_536 && fits_u16 {
                let srgb_lut: &[u8; SRGB_LUT_LEN] = srgb_u8_lut();
                let sh_m1: f32 = (sh - 1) as f32;
                let vs_m1: f32 = (vs - 1) as f32;
                let mut y_lut: [u16; 256] = [0; 256];
                for (v, slot) in y_lut.iter_mut().enumerate() {
                    let s: f32 = v as f32 / 255.0;
                    *slot = ((1.0 - s) * sh_m1 + 0.5).clamp(0.0, sh_m1) as u16;
                }
                let srgb_wy: [u16; SRGB_LUT_LEN] = build_srgb_wy_arr(srgb_lut, &y_lut);
                let mut vx_lut: [u16; 512] = [0; 512];
                let mut vy_off_lut: [u16; 512] = [0; 512];
                for idx in 0..512_usize {
                    let clamped_idx: usize = idx.min(256);
                    let norm: f32 = (clamped_idx as f32 / 256.0).clamp(0.0, 1.0);
                    vx_lut[idx] = (norm * vs_m1 + 0.5).clamp(0.0, vs_m1) as u16;
                    let vy: usize = ((1.0 - norm) * vs_m1 + 0.5).clamp(0.0, vs_m1) as usize;
                    vy_off_lut[idx] = (vy * vs) as u16;
                }
                let mut col_x: Vec<(usize, usize)> = Vec::with_capacity(sw);
                for sx in 0..sw {
                    let x0: usize = (sx * wu).div_ceil(sw).min(wu);
                    let x1: usize = ((sx + 1) * wu).div_ceil(sw).min(wu);
                    col_x.push((x0, x1));
                }
                let pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..total_px];
                let row_sample_step: usize = (hu / 256).max(1);
                let x_step: usize = (wu / 64).max(1);
                let tile_rows: usize = 64;
                let num_tiles: usize = hu.div_ceil(tile_rows);
                let acc128: Fast128Accum = (0..num_tiles)
                    .into_par_iter()
                    .fold(
                        || new_fast128_accum(sw),
                        |mut local: Fast128Accum, tile_idx: usize| {
                            let y_start: usize = tile_idx * tile_rows;
                            let y_end: usize = (y_start + tile_rows).min(hu);
                            let mut hist_r: [u32; 256] = local.histograms[0];
                            let mut hist_g: [u32; 256] = local.histograms[1];
                            let mut hist_b: [u32; 256] = local.histograms[2];
                            let mut hist_y: [u32; 256] = local.histograms[3];
                            let mut vis: u64 = local.visible_count;
                            let mut below: [u64; 3] = local.below;
                            let mut above: [u64; 3] = local.above;
                            let mut shadows: u64 = local.shadows;
                            let mut highlights: u64 = local.highlights;
                            if let Ok(vec_arr) =
                                <&mut [u32; 16_384]>::try_from(local.vec_raw.as_mut_slice())
                            {
                                let grid: &mut [[[u16; 128]; 4]] = local.grid.as_mut_slice();
                                for y in y_start..y_end {
                                    let row_px: &[[f32; 4]] = &pixels[y * wu..(y + 1) * wu];
                                    if y % row_sample_step == 0 {
                                        let mut sx_p: usize = 0;
                                        while sx_p < wu {
                                            let p0: [f32; 4] = row_px[sx_p];
                                            if p0[3].is_finite()
                                                && p0[3] > 0.0
                                                && p0[0].is_finite()
                                                && p0[1].is_finite()
                                                && p0[2].is_finite()
                                            {
                                                let y_lin: f32 =
                                                    ColorMath::luminance([p0[0], p0[1], p0[2]]);
                                                if y_lin > 0.0 {
                                                    local.luma_samples.push(y_lin);
                                                }
                                            }
                                            sx_p += x_step;
                                        }
                                    }
                                    for (col, &(x0, x1)) in grid.iter_mut().zip(col_x.iter()) {
                                        if x0 >= x1 {
                                            continue;
                                        }
                                        let span: &[[f32; 4]] = &row_px[x0..x1];
                                        let q_cnt: usize = span.len() / 4;
                                        let q_end: usize = q_cnt * 4;
                                        for q in 0..q_cnt {
                                            let base: usize = q * 4;
                                            let sq: &[[f32; 4]] = &span[base..base + 4];
                                            let a_sum: f32 =
                                                sq[0][3] + sq[1][3] + sq[2][3] + sq[3][3];
                                            let a_min: f32 =
                                                sq[0][3].min(sq[1][3]).min(sq[2][3]).min(sq[3][3]);
                                            let rgb_sum: f32 = (sq[0][0] + sq[0][1] + sq[0][2])
                                                + (sq[1][0] + sq[1][1] + sq[1][2])
                                                + (sq[2][0] + sq[2][1] + sq[2][2])
                                                + (sq[3][0] + sq[3][1] + sq[3][2]);
                                            let rgb_min: f32 = sq[0][0]
                                                .min(sq[0][1])
                                                .min(sq[0][2])
                                                .min(sq[1][0])
                                                .min(sq[1][1])
                                                .min(sq[1][2])
                                                .min(sq[2][0])
                                                .min(sq[2][1])
                                                .min(sq[2][2])
                                                .min(sq[3][0])
                                                .min(sq[3][1])
                                                .min(sq[3][2]);
                                            let rgb_max: f32 = sq[0][0]
                                                .max(sq[0][1])
                                                .max(sq[0][2])
                                                .max(sq[1][0])
                                                .max(sq[1][1])
                                                .max(sq[1][2])
                                                .max(sq[2][0])
                                                .max(sq[2][1])
                                                .max(sq[2][2])
                                                .max(sq[3][0])
                                                .max(sq[3][1])
                                                .max(sq[3][2]);
                                            if a_sum.is_finite()
                                                && a_min > 0.0
                                                && rgb_sum.is_finite()
                                                && rgb_min >= 0.0
                                                && rgb_max <= 1.0
                                            {
                                                vis += 4;
                                                let mut ri: [usize; 4] = [0; 4];
                                                let mut gi: [usize; 4] = [0; 4];
                                                let mut bi: [usize; 4] = [0; 4];
                                                for i in 0..4 {
                                                    ri[i] = ((sq[i][0] * 4095.0) as usize) & 4095;
                                                    gi[i] = ((sq[i][1] * 4095.0) as usize) & 4095;
                                                    bi[i] = ((sq[i][2] * 4095.0) as usize) & 4095;
                                                }
                                                let mut pr_v: [usize; 4] = [0; 4];
                                                let mut pg_v: [usize; 4] = [0; 4];
                                                let mut pb_v: [usize; 4] = [0; 4];
                                                for i in 0..4 {
                                                    pr_v[i] = srgb_wy[ri[i]] as usize;
                                                    pg_v[i] = srgb_wy[gi[i]] as usize;
                                                    pb_v[i] = srgb_wy[bi[i]] as usize;
                                                }
                                                let mut sr_a: [usize; 4] = [0; 4];
                                                let mut sg_a: [usize; 4] = [0; 4];
                                                let mut sb_a: [usize; 4] = [0; 4];
                                                let mut sy_a: [usize; 4] = [0; 4];
                                                let mut v_idx_a: [usize; 4] = [0; 4];
                                                for i in 0..4 {
                                                    let sr: usize = pr_v[i] & 255;
                                                    let sg: usize = pg_v[i] & 255;
                                                    let sb: usize = pb_v[i] & 255;
                                                    sr_a[i] = sr;
                                                    sg_a[i] = sg;
                                                    sb_a[i] = sb;
                                                    sy_a[i] =
                                                        ((54 * sr + 183 * sg + 18 * sb + 128) >> 8)
                                                            & 255;
                                                    let sri: i32 = sr as i32;
                                                    let sgi: i32 = sg as i32;
                                                    let sbi: i32 = sb as i32;
                                                    let cb_u: usize = (((-29 * sri - 99 * sgi
                                                        + 128 * sbi
                                                        + 32_896)
                                                        >> 8)
                                                        as usize)
                                                        & 511;
                                                    let cr_u: usize =
                                                        (((128 * sri - 116 * sgi - 12 * sbi
                                                            + 32_896)
                                                            >> 8)
                                                            as usize)
                                                            & 511;
                                                    v_idx_a[i] = (vy_off_lut[cr_u] as usize
                                                        + vx_lut[cb_u] as usize)
                                                        & 16_383;
                                                }
                                                for i in 0..4 {
                                                    hist_r[sr_a[i]] += 1;
                                                    hist_g[sg_a[i]] += 1;
                                                    hist_b[sb_a[i]] += 1;
                                                    hist_y[sy_a[i]] += 1;
                                                    col[0][(y_lut[sy_a[i]] as usize) & 127] += 1;
                                                    col[1][(pr_v[i] >> 8) & 127] += 1;
                                                    col[2][(pg_v[i] >> 8) & 127] += 1;
                                                    col[3][(pb_v[i] >> 8) & 127] += 1;
                                                    vec_arr[v_idx_a[i]] += 1;
                                                }
                                            } else {
                                                for &[r_lin, g_lin, b_lin, a] in sq {
                                                    if !a.is_finite()
                                                        || a <= 0.0
                                                        || !r_lin.is_finite()
                                                        || !g_lin.is_finite()
                                                        || !b_lin.is_finite()
                                                    {
                                                        continue;
                                                    }
                                                    let mut any_low: bool = false;
                                                    let mut any_high: bool = false;
                                                    if r_lin < 0.0 {
                                                        below[0] += 1;
                                                        any_low = true;
                                                    } else if r_lin > 1.0 {
                                                        above[0] += 1;
                                                        any_high = true;
                                                    }
                                                    if g_lin < 0.0 {
                                                        below[1] += 1;
                                                        any_low = true;
                                                    } else if g_lin > 1.0 {
                                                        above[1] += 1;
                                                        any_high = true;
                                                    }
                                                    if b_lin < 0.0 {
                                                        below[2] += 1;
                                                        any_low = true;
                                                    } else if b_lin > 1.0 {
                                                        above[2] += 1;
                                                        any_high = true;
                                                    }
                                                    if any_low {
                                                        shadows += 1;
                                                    }
                                                    if any_high {
                                                        highlights += 1;
                                                    }
                                                    let pr_v: usize =
                                                        srgb_wy[((r_lin.clamp(0.0, 1.0) * 4095.0)
                                                            as usize)
                                                            & 4095]
                                                            as usize;
                                                    let pg_v: usize =
                                                        srgb_wy[((g_lin.clamp(0.0, 1.0) * 4095.0)
                                                            as usize)
                                                            & 4095]
                                                            as usize;
                                                    let pb_v: usize =
                                                        srgb_wy[((b_lin.clamp(0.0, 1.0) * 4095.0)
                                                            as usize)
                                                            & 4095]
                                                            as usize;
                                                    let sr: usize = pr_v & 255;
                                                    let sg: usize = pg_v & 255;
                                                    let sb: usize = pb_v & 255;
                                                    let sy: usize =
                                                        ((54 * sr + 183 * sg + 18 * sb + 128) >> 8)
                                                            & 255;
                                                    hist_r[sr] += 1;
                                                    hist_g[sg] += 1;
                                                    hist_b[sb] += 1;
                                                    hist_y[sy] += 1;
                                                    vis += 1;
                                                    col[0][(y_lut[sy] as usize) & 127] += 1;
                                                    col[1][(pr_v >> 8) & 127] += 1;
                                                    col[2][(pg_v >> 8) & 127] += 1;
                                                    col[3][(pb_v >> 8) & 127] += 1;
                                                    let sri: i32 = sr as i32;
                                                    let sgi: i32 = sg as i32;
                                                    let sbi: i32 = sb as i32;
                                                    let cb_u: usize = (((-29 * sri - 99 * sgi
                                                        + 128 * sbi
                                                        + 32_896)
                                                        >> 8)
                                                        as usize)
                                                        & 511;
                                                    let cr_u: usize =
                                                        (((128 * sri - 116 * sgi - 12 * sbi
                                                            + 32_896)
                                                            >> 8)
                                                            as usize)
                                                            & 511;
                                                    let v_idx: usize = (vy_off_lut[cr_u] as usize
                                                        + vx_lut[cb_u] as usize)
                                                        & 16_383;
                                                    vec_arr[v_idx] += 1;
                                                }
                                            }
                                        }
                                        for &[r_lin, g_lin, b_lin, a] in &span[q_end..] {
                                            let (pr_v, pg_v, pb_v): (usize, usize, usize) = if a
                                                .is_finite()
                                                && a > 0.0
                                                && (0.0..=1.0).contains(&r_lin)
                                                && (0.0..=1.0).contains(&g_lin)
                                                && (0.0..=1.0).contains(&b_lin)
                                            {
                                                (
                                                    srgb_wy[((r_lin * 4095.0) as usize) & 4095]
                                                        as usize,
                                                    srgb_wy[((g_lin * 4095.0) as usize) & 4095]
                                                        as usize,
                                                    srgb_wy[((b_lin * 4095.0) as usize) & 4095]
                                                        as usize,
                                                )
                                            } else {
                                                if !a.is_finite()
                                                    || a <= 0.0
                                                    || !r_lin.is_finite()
                                                    || !g_lin.is_finite()
                                                    || !b_lin.is_finite()
                                                {
                                                    continue;
                                                }
                                                let mut any_low: bool = false;
                                                let mut any_high: bool = false;
                                                if r_lin < 0.0 {
                                                    below[0] += 1;
                                                    any_low = true;
                                                } else if r_lin > 1.0 {
                                                    above[0] += 1;
                                                    any_high = true;
                                                }
                                                if g_lin < 0.0 {
                                                    below[1] += 1;
                                                    any_low = true;
                                                } else if g_lin > 1.0 {
                                                    above[1] += 1;
                                                    any_high = true;
                                                }
                                                if b_lin < 0.0 {
                                                    below[2] += 1;
                                                    any_low = true;
                                                } else if b_lin > 1.0 {
                                                    above[2] += 1;
                                                    any_high = true;
                                                }
                                                if any_low {
                                                    shadows += 1;
                                                }
                                                if any_high {
                                                    highlights += 1;
                                                }
                                                (
                                                    srgb_wy[((r_lin.clamp(0.0, 1.0) * 4095.0)
                                                        as usize)
                                                        & 4095]
                                                        as usize,
                                                    srgb_wy[((g_lin.clamp(0.0, 1.0) * 4095.0)
                                                        as usize)
                                                        & 4095]
                                                        as usize,
                                                    srgb_wy[((b_lin.clamp(0.0, 1.0) * 4095.0)
                                                        as usize)
                                                        & 4095]
                                                        as usize,
                                                )
                                            };
                                            let sr: usize = pr_v & 255;
                                            let sg: usize = pg_v & 255;
                                            let sb: usize = pb_v & 255;
                                            let sy: usize =
                                                ((54 * sr + 183 * sg + 18 * sb + 128) >> 8) & 255;
                                            hist_r[sr] += 1;
                                            hist_g[sg] += 1;
                                            hist_b[sb] += 1;
                                            hist_y[sy] += 1;
                                            vis += 1;
                                            col[0][(y_lut[sy] as usize) & 127] += 1;
                                            col[1][(pr_v >> 8) & 127] += 1;
                                            col[2][(pg_v >> 8) & 127] += 1;
                                            col[3][(pb_v >> 8) & 127] += 1;
                                            let sri: i32 = sr as i32;
                                            let sgi: i32 = sg as i32;
                                            let sbi: i32 = sb as i32;
                                            let cb_u: usize =
                                                (((-29 * sri - 99 * sgi + 128 * sbi + 32_896) >> 8)
                                                    as usize)
                                                    & 511;
                                            let cr_u: usize =
                                                (((128 * sri - 116 * sgi - 12 * sbi + 32_896) >> 8)
                                                    as usize)
                                                    & 511;
                                            let v_idx: usize = (vy_off_lut[cr_u] as usize
                                                + vx_lut[cb_u] as usize)
                                                & 16_383;
                                            vec_arr[v_idx] += 1;
                                        }
                                    }
                                }
                            }
                            local.histograms = [hist_r, hist_g, hist_b, hist_y];
                            local.visible_count = vis;
                            local.below = below;
                            local.above = above;
                            local.shadows = shadows;
                            local.highlights = highlights;
                            local
                        },
                    )
                    .reduce_with(merge_fast128_accum)
                    .unwrap_or_else(|| new_fast128_accum(sw));
                let z_lut: &[u8; 256] = zone_lut();
                let mut zones_raw: [u64; 11] = [0; 11];
                for (bin, &cnt) in acc128.histograms[3].iter().enumerate() {
                    zones_raw[z_lut[bin] as usize] += u64::from(cnt);
                }
                let mut zones: [f32; 11] = [0.0; 11];
                if acc128.visible_count > 0 {
                    let inv: f64 = 1.0 / acc128.visible_count as f64;
                    for (dst, &cnt) in zones.iter_mut().zip(zones_raw.iter()) {
                        *dst = (cnt as f64 * inv) as f32;
                    }
                }
                let mut luma_samples: Vec<f32> = acc128.luma_samples;
                let dynamic_range_ev: f32 = if luma_samples.len() >= 2 {
                    luma_samples.sort_unstable_by(|a: &f32, b: &f32| a.total_cmp(b));
                    let lo: f32 = luma_samples[luma_samples.len() / 100].max(1.0e-6);
                    let hi: f32 = luma_samples[(luma_samples.len() * 99) / 100].max(lo);
                    (hi / lo).log2().max(0.0)
                } else {
                    0.0
                };
                let mid_vx: usize = vx_lut[128] as usize;
                let mid_vy: usize = (vy_off_lut[128] as usize) / vs;
                let (mean_chroma, dominant_hue_deg): (f32, f32) = chroma_and_hue_from_vectorscope(
                    &acc128.vec_raw,
                    vs,
                    acc128.visible_count,
                    mid_vx,
                    mid_vy,
                );
                let mut traces: Vec<Vec<f32>> = (0..4_usize)
                    .into_par_iter()
                    .map(|p: usize| normalize_interleaved_u16_128(&acc128.grid, sw, sh, p))
                    .collect();
                let parade_b: Vec<f32> = traces.pop().unwrap_or_default();
                let parade_g: Vec<f32> = traces.pop().unwrap_or_default();
                let parade_r: Vec<f32> = traces.pop().unwrap_or_default();
                let waveform: Vec<f32> = traces.pop().unwrap_or_default();
                return ImageScopes {
                    percentiles_luma: histogram_percentiles(&acc128.histograms[3]),
                    histograms: [
                        acc128.histograms[0].to_vec(),
                        acc128.histograms[1].to_vec(),
                        acc128.histograms[2].to_vec(),
                        acc128.histograms[3].to_vec(),
                    ],
                    dynamic_range_ev,
                    linear_range: LinearRange {
                        visible: acc128.visible_count,
                        below: acc128.below,
                        above: acc128.above,
                        shadows: acc128.shadows,
                        highlights: acc128.highlights,
                    },
                    zones,
                    scope_width: sw,
                    scope_height: sh,
                    waveform,
                    parade: [parade_r, parade_g, parade_b],
                    vectorscope_size: vs,
                    vectorscope: normalize_scope_grid(&acc128.vec_raw[..vec_len]),
                    mean_chroma,
                    dominant_hue_deg,
                };
            }
        }
        let col_stride: usize = 4 * sh_pad;
        let mut grid_raw: Vec<u32> = vec![0; sw * col_stride];
        let acc: ScopeAccum = if w > 0 && h > 0 {
            let wu: usize = w as usize;
            let hu: usize = h as usize;
            let total_px: usize = wu * hu;
            let srgb_lut: &[u8; SRGB_LUT_LEN] = srgb_u8_lut();
            let c_lut: &[u16; CHROMA_LUT_LEN] = chroma_u16_lut();
            let sh_m1: f32 = (sh - 1) as f32;
            let vs_m1: f32 = (vs - 1) as f32;
            let mut y_lut: [u16; 256] = [0; 256];
            for (v, slot) in y_lut.iter_mut().enumerate() {
                let s: f32 = v as f32 / 255.0;
                *slot = ((1.0 - s) * sh_m1 + 0.5).clamp(0.0, sh_m1) as u16;
            }
            let srgb_wy: [u16; SRGB_LUT_LEN] = build_srgb_wy_arr(srgb_lut, &y_lut);
            let mut vx_lut: [u16; 512] = [0; 512];
            let mut vy_off_lut: [usize; 512] = [0; 512];
            for idx in 0..512_usize {
                let clamped_idx: usize = idx.min(256);
                let norm: f32 = (clamped_idx as f32 / 256.0).clamp(0.0, 1.0);
                vx_lut[idx] = (norm * vs_m1 + 0.5).clamp(0.0, vs_m1) as u16;
                let vy: usize = ((1.0 - norm) * vs_m1 + 0.5).clamp(0.0, vs_m1) as usize;
                vy_off_lut[idx] = vy * vs;
            }
            let mut col_x: Vec<(usize, usize)> = Vec::with_capacity(sw);
            for sx in 0..sw {
                let x0: usize = (sx * wu).div_ceil(sw).min(wu);
                let x1: usize = ((sx + 1) * wu).div_ceil(sw).min(wu);
                col_x.push((x0, x1));
            }
            let pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..total_px];
            let band_w: usize = if total_px < 65_536 {
                sw
            } else {
                4.min(sw).max(1)
            };
            let row_sample_step: usize = (hu / 256).max(1);
            let x_step: usize = (wu / 64).max(1);
            grid_raw
                .par_chunks_mut(band_w * col_stride)
                .enumerate()
                .fold(
                    || new_scope_accum(vec_pad),
                    |mut local: ScopeAccum, (band_idx, band_grid): (usize, &mut [u32])| {
                        let sx_start: usize = band_idx * band_w;
                        let sx_end: usize = (sx_start + band_w).min(sw);
                        let band_x0: usize = col_x[sx_start].0;
                        let band_x1: usize = col_x[sx_end - 1].1;
                        let mut hist_r: [u32; 256] = local.histograms[0];
                        let mut hist_g: [u32; 256] = local.histograms[1];
                        let mut hist_b: [u32; 256] = local.histograms[2];
                        let mut hist_y: [u32; 256] = local.histograms[3];
                        let mut vis: u64 = local.visible_count;
                        let mut chroma_u64: u64 = local.chroma_sum_u64;
                        let mut h_cos: i64 = local.hue_cos_i;
                        let mut h_sin: i64 = local.hue_sin_i;
                        let mut below: [u64; 3] = local.below;
                        let mut above: [u64; 3] = local.above;
                        let mut shadows: u64 = local.shadows;
                        let mut highlights: u64 = local.highlights;
                        if sh_pad == 128
                            && let Ok(vec_arr) =
                                <&mut [u32; 16_384]>::try_from(local.vec_raw.as_mut_slice())
                        {
                            let band_cols: &mut [[u32; 128]] = band_grid.as_chunks_mut::<128>().0;
                            for y in 0..hu {
                                let row_px: &[[f32; 4]] = &pixels[y * wu..(y + 1) * wu];
                                if y % row_sample_step == 0 && band_x0 < band_x1 {
                                    let mut sx_p: usize = band_x0.div_ceil(x_step) * x_step;
                                    while sx_p < band_x1 {
                                        let p0: [f32; 4] = row_px[sx_p];
                                        if p0[3].is_finite()
                                            && p0[3] > 0.0
                                            && p0[0].is_finite()
                                            && p0[1].is_finite()
                                            && p0[2].is_finite()
                                        {
                                            let y_lin: f32 =
                                                ColorMath::luminance([p0[0], p0[1], p0[2]]);
                                            if y_lin > 0.0 {
                                                local.luma_samples.push(y_lin);
                                            }
                                        }
                                        sx_p += x_step;
                                    }
                                }
                                for (local_sx, &(x0, x1)) in
                                    col_x[sx_start..sx_end].iter().enumerate()
                                {
                                    if x0 >= x1 {
                                        continue;
                                    }
                                    let c4: usize = local_sx * 4;
                                    let (w_head, rest_rgb): (&mut [[u32; 128]], &mut [[u32; 128]]) =
                                        band_cols[c4..c4 + 4].split_at_mut(1);
                                    let (r_head, rest_gb): (&mut [[u32; 128]], &mut [[u32; 128]]) =
                                        rest_rgb.split_at_mut(1);
                                    let (g_head, b_head): (&mut [[u32; 128]], &mut [[u32; 128]]) =
                                        rest_gb.split_at_mut(1);
                                    let wave_col: &mut [u32; 128] = &mut w_head[0];
                                    let pr_col: &mut [u32; 128] = &mut r_head[0];
                                    let pg_col: &mut [u32; 128] = &mut g_head[0];
                                    let pb_col: &mut [u32; 128] = &mut b_head[0];
                                    for &[r_lin, g_lin, b_lin, a] in &row_px[x0..x1] {
                                        let (pr_v, pg_v, pb_v): (usize, usize, usize) = if a
                                            .is_finite()
                                            && a > 0.0
                                            && (0.0..=1.0).contains(&r_lin)
                                            && (0.0..=1.0).contains(&g_lin)
                                            && (0.0..=1.0).contains(&b_lin)
                                        {
                                            (
                                                srgb_wy[((r_lin * 4095.0) as usize) & 4095]
                                                    as usize,
                                                srgb_wy[((g_lin * 4095.0) as usize) & 4095]
                                                    as usize,
                                                srgb_wy[((b_lin * 4095.0) as usize) & 4095]
                                                    as usize,
                                            )
                                        } else {
                                            if !a.is_finite()
                                                || a <= 0.0
                                                || !r_lin.is_finite()
                                                || !g_lin.is_finite()
                                                || !b_lin.is_finite()
                                            {
                                                continue;
                                            }
                                            let mut any_low: bool = false;
                                            let mut any_high: bool = false;
                                            if r_lin < 0.0 {
                                                below[0] += 1;
                                                any_low = true;
                                            } else if r_lin > 1.0 {
                                                above[0] += 1;
                                                any_high = true;
                                            }
                                            if g_lin < 0.0 {
                                                below[1] += 1;
                                                any_low = true;
                                            } else if g_lin > 1.0 {
                                                above[1] += 1;
                                                any_high = true;
                                            }
                                            if b_lin < 0.0 {
                                                below[2] += 1;
                                                any_low = true;
                                            } else if b_lin > 1.0 {
                                                above[2] += 1;
                                                any_high = true;
                                            }
                                            if any_low {
                                                shadows += 1;
                                            }
                                            if any_high {
                                                highlights += 1;
                                            }
                                            (
                                                srgb_wy[((r_lin.clamp(0.0, 1.0) * 4095.0) as usize)
                                                    & 4095]
                                                    as usize,
                                                srgb_wy[((g_lin.clamp(0.0, 1.0) * 4095.0) as usize)
                                                    & 4095]
                                                    as usize,
                                                srgb_wy[((b_lin.clamp(0.0, 1.0) * 4095.0) as usize)
                                                    & 4095]
                                                    as usize,
                                            )
                                        };
                                        let sr: usize = pr_v & 255;
                                        let sg: usize = pg_v & 255;
                                        let sb: usize = pb_v & 255;
                                        let sy: usize =
                                            ((54 * sr + 183 * sg + 18 * sb + 128) >> 8) & 255;
                                        hist_r[sr] += 1;
                                        hist_g[sg] += 1;
                                        hist_b[sb] += 1;
                                        hist_y[sy] += 1;
                                        vis += 1;
                                        wave_col[(y_lut[sy] as usize) & 127] += 1;
                                        pr_col[(pr_v >> 8) & 127] += 1;
                                        pg_col[(pg_v >> 8) & 127] += 1;
                                        pb_col[(pb_v >> 8) & 127] += 1;
                                        let sri: isize = sr as isize;
                                        let sgi: isize = sg as isize;
                                        let sbi: isize = sb as isize;
                                        let cb_i: isize =
                                            (-29 * sri - 99 * sgi + 128 * sbi + 128) >> 8;
                                        let cr_i: isize =
                                            (128 * sri - 116 * sgi - 12 * sbi + 128) >> 8;
                                        let cb_u: usize = ((cb_i + 128) as usize) & 511;
                                        let cr_u: usize = ((cr_i + 128) as usize) & 511;
                                        let v_idx: usize =
                                            (vy_off_lut[cr_u] + vx_lut[cb_u] as usize) & 16_383;
                                        vec_arr[v_idx] += 1;
                                        let mag2: usize = (cb_i * cb_i + cr_i * cr_i) as usize;
                                        chroma_u64 += u64::from(c_lut[(mag2 >> 3) & 4095]);
                                        let hue_mask: i64 = -i64::from(mag2 > 6);
                                        h_cos += ((2 * sri - sgi - sbi) as i64) & hue_mask;
                                        h_sin += ((sgi - sbi) as i64) & hue_mask;
                                    }
                                }
                            }
                        } else {
                            let vec_raw: &mut [u32] = &mut local.vec_raw;
                            for y in 0..hu {
                                let row_px: &[[f32; 4]] = &pixels[y * wu..(y + 1) * wu];
                                if y % row_sample_step == 0 && band_x0 < band_x1 {
                                    let mut sx_p: usize = band_x0.div_ceil(x_step) * x_step;
                                    while sx_p < band_x1 {
                                        let p0: [f32; 4] = row_px[sx_p];
                                        if p0[3].is_finite()
                                            && p0[3] > 0.0
                                            && p0[0].is_finite()
                                            && p0[1].is_finite()
                                            && p0[2].is_finite()
                                        {
                                            let y_lin: f32 =
                                                ColorMath::luminance([p0[0], p0[1], p0[2]]);
                                            if y_lin > 0.0 {
                                                local.luma_samples.push(y_lin);
                                            }
                                        }
                                        sx_p += x_step;
                                    }
                                }
                                for (local_sx, &(x0, x1)) in
                                    col_x[sx_start..sx_end].iter().enumerate()
                                {
                                    if x0 >= x1 {
                                        continue;
                                    }
                                    let col_off: usize = local_sx * col_stride;
                                    let col_buf: &mut [u32] =
                                        &mut band_grid[col_off..col_off + col_stride];
                                    let (wave_col, rest_rgb): (&mut [u32], &mut [u32]) =
                                        col_buf.split_at_mut(sh_pad);
                                    let (pr_col, rest_gb): (&mut [u32], &mut [u32]) =
                                        rest_rgb.split_at_mut(sh_pad);
                                    let (pg_col, pb_col): (&mut [u32], &mut [u32]) =
                                        rest_gb.split_at_mut(sh_pad);
                                    for &[r_lin, g_lin, b_lin, a] in &row_px[x0..x1] {
                                        let (pr_v, pg_v, pb_v): (usize, usize, usize) = if a
                                            .is_finite()
                                            && a > 0.0
                                            && (0.0..=1.0).contains(&r_lin)
                                            && (0.0..=1.0).contains(&g_lin)
                                            && (0.0..=1.0).contains(&b_lin)
                                        {
                                            (
                                                srgb_wy[((r_lin * 4095.0) as usize) & 4095]
                                                    as usize,
                                                srgb_wy[((g_lin * 4095.0) as usize) & 4095]
                                                    as usize,
                                                srgb_wy[((b_lin * 4095.0) as usize) & 4095]
                                                    as usize,
                                            )
                                        } else {
                                            if !a.is_finite()
                                                || a <= 0.0
                                                || !r_lin.is_finite()
                                                || !g_lin.is_finite()
                                                || !b_lin.is_finite()
                                            {
                                                continue;
                                            }
                                            let mut any_low: bool = false;
                                            let mut any_high: bool = false;
                                            if r_lin < 0.0 {
                                                below[0] += 1;
                                                any_low = true;
                                            } else if r_lin > 1.0 {
                                                above[0] += 1;
                                                any_high = true;
                                            }
                                            if g_lin < 0.0 {
                                                below[1] += 1;
                                                any_low = true;
                                            } else if g_lin > 1.0 {
                                                above[1] += 1;
                                                any_high = true;
                                            }
                                            if b_lin < 0.0 {
                                                below[2] += 1;
                                                any_low = true;
                                            } else if b_lin > 1.0 {
                                                above[2] += 1;
                                                any_high = true;
                                            }
                                            if any_low {
                                                shadows += 1;
                                            }
                                            if any_high {
                                                highlights += 1;
                                            }
                                            (
                                                srgb_wy[((r_lin.clamp(0.0, 1.0) * 4095.0) as usize)
                                                    & 4095]
                                                    as usize,
                                                srgb_wy[((g_lin.clamp(0.0, 1.0) * 4095.0) as usize)
                                                    & 4095]
                                                    as usize,
                                                srgb_wy[((b_lin.clamp(0.0, 1.0) * 4095.0) as usize)
                                                    & 4095]
                                                    as usize,
                                            )
                                        };
                                        let sr: usize = pr_v & 255;
                                        let sg: usize = pg_v & 255;
                                        let sb: usize = pb_v & 255;
                                        let sy: usize =
                                            ((54 * sr + 183 * sg + 18 * sb + 128) >> 8) & 255;
                                        hist_r[sr] += 1;
                                        hist_g[sg] += 1;
                                        hist_b[sb] += 1;
                                        hist_y[sy] += 1;
                                        vis += 1;
                                        wave_col[(y_lut[sy] as usize) & sh_mask] += 1;
                                        pr_col[(pr_v >> 8) & sh_mask] += 1;
                                        pg_col[(pg_v >> 8) & sh_mask] += 1;
                                        pb_col[(pb_v >> 8) & sh_mask] += 1;
                                        let sri: isize = sr as isize;
                                        let sgi: isize = sg as isize;
                                        let sbi: isize = sb as isize;
                                        let cb_i: isize =
                                            (-29 * sri - 99 * sgi + 128 * sbi + 128) >> 8;
                                        let cr_i: isize =
                                            (128 * sri - 116 * sgi - 12 * sbi + 128) >> 8;
                                        let cb_u: usize = ((cb_i + 128) as usize) & 511;
                                        let cr_u: usize = ((cr_i + 128) as usize) & 511;
                                        let v_idx: usize =
                                            (vy_off_lut[cr_u] + vx_lut[cb_u] as usize) & vec_mask;
                                        vec_raw[v_idx] += 1;
                                        let mag2: usize = (cb_i * cb_i + cr_i * cr_i) as usize;
                                        chroma_u64 += u64::from(c_lut[(mag2 >> 3) & 4095]);
                                        let hue_mask: i64 = -i64::from(mag2 > 6);
                                        h_cos += ((2 * sri - sgi - sbi) as i64) & hue_mask;
                                        h_sin += ((sgi - sbi) as i64) & hue_mask;
                                    }
                                }
                            }
                        }
                        local.histograms = [hist_r, hist_g, hist_b, hist_y];
                        local.visible_count = vis;
                        local.chroma_sum_u64 = chroma_u64;
                        local.hue_cos_i = h_cos;
                        local.hue_sin_i = h_sin;
                        local.below = below;
                        local.above = above;
                        local.shadows = shadows;
                        local.highlights = highlights;
                        local
                    },
                )
                .reduce(|| new_scope_accum(vec_pad), merge_scope_accum)
        } else {
            new_scope_accum(vec_pad)
        };
        let z_lut: &[u8; 256] = zone_lut();
        let mut zones_raw: [u64; 11] = [0; 11];
        for (bin, &cnt) in acc.histograms[3].iter().enumerate() {
            zones_raw[z_lut[bin] as usize] += u64::from(cnt);
        }
        let mut zones: [f32; 11] = [0.0; 11];
        if acc.visible_count > 0 {
            let inv: f64 = 1.0 / acc.visible_count as f64;
            for (dst, &cnt) in zones.iter_mut().zip(zones_raw.iter()) {
                *dst = (cnt as f64 * inv) as f32;
            }
        }
        let mut luma_samples: Vec<f32> = acc.luma_samples;
        let dynamic_range_ev: f32 = if luma_samples.len() >= 2 {
            luma_samples.sort_unstable_by(|a: &f32, b: &f32| a.total_cmp(b));
            let lo: f32 = luma_samples[luma_samples.len() / 100].max(1.0e-6);
            let hi: f32 = luma_samples[(luma_samples.len() * 99) / 100].max(lo);
            (hi / lo).log2().max(0.0)
        } else {
            0.0
        };
        let mean_chroma: f32 = if acc.visible_count > 0 {
            (acc.chroma_sum_u64 as f64 / (acc.visible_count as f64 * 65_535.0)) as f32
        } else {
            0.0
        };
        let hue_cos: f64 = acc.hue_cos_i as f64 * (0.5 / 255.0);
        let hue_sin: f64 = acc.hue_sin_i as f64 * (0.866_025_4 / 255.0);
        let dominant_hue_deg: f32 = if hue_cos.hypot(hue_sin) > 1.0e-6 {
            hue_sin.atan2(hue_cos).to_degrees().rem_euclid(360.0) as f32
        } else {
            0.0
        };
        let linear_range: LinearRange = LinearRange {
            visible: acc.visible_count,
            below: acc.below,
            above: acc.above,
            shadows: acc.shadows,
            highlights: acc.highlights,
        };
        let mut traces: Vec<Vec<f32>> = (0..4_usize)
            .into_par_iter()
            .map(|p: usize| normalize_interleaved_column_grid(&grid_raw, sw, sh, sh_pad, p))
            .collect();
        let parade_b: Vec<f32> = traces.pop().unwrap_or_default();
        let parade_g: Vec<f32> = traces.pop().unwrap_or_default();
        let parade_r: Vec<f32> = traces.pop().unwrap_or_default();
        let waveform: Vec<f32> = traces.pop().unwrap_or_default();
        ImageScopes {
            percentiles_luma: histogram_percentiles(&acc.histograms[3]),
            histograms: [
                acc.histograms[0].to_vec(),
                acc.histograms[1].to_vec(),
                acc.histograms[2].to_vec(),
                acc.histograms[3].to_vec(),
            ],
            dynamic_range_ev,
            linear_range,
            zones,
            scope_width: sw,
            scope_height: sh,
            waveform,
            parade: [parade_r, parade_g, parade_b],
            vectorscope_size: vs,
            vectorscope: normalize_scope_grid(&acc.vec_raw[..vec_len]),
            mean_chroma,
            dominant_hue_deg,
        }
    }

    /// Sample an area-averaged multi-space color probe (`radius = 0` for 1x1, `1` for 3x3, `2` for 5x5).
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear RGBA32F image.
    /// - `u32` - Center column.
    /// - `u32` - Center row.
    /// - `u32` - Half-window radius (`0..=8`).
    ///
    /// # Returns
    ///
    /// - `Option<ColorSample>` - Multi-space readout across Linear, sRGB8/16, Hex, HSL, HSV, Lab, OKLab, CMYK, and EV.
    pub fn probe_color(image: &Rgba32FImage, x: u32, y: u32, radius: u32) -> Option<ColorSample> {
        let (w, h): (u32, u32) = image.dimensions();
        if x >= w || y >= h {
            return None;
        }
        let r: i32 = radius.min(8) as i32;
        let xi: i32 = x as i32;
        let yi: i32 = y as i32;
        let wi: i32 = w as i32;
        let hi: i32 = h as i32;
        let mut acc: [f64; 4] = [0.0; 4];
        let mut count: u64 = 0;
        for dy in -r..=r {
            let py: i32 = yi + dy;
            if py < 0 || py >= hi {
                continue;
            }
            for dx in -r..=r {
                let px: i32 = xi + dx;
                if px < 0 || px >= wi {
                    continue;
                }
                let p: [f32; 4] = image.get_pixel(px as u32, py as u32).0;
                if p.iter().all(|v: &f32| v.is_finite()) {
                    for c in 0..4 {
                        acc[c] += f64::from(p[c]);
                    }
                    count += 1;
                }
            }
        }
        if count == 0 {
            return None;
        }
        let inv: f64 = 1.0 / count as f64;
        let avg: [f32; 4] = [
            (acc[0] * inv) as f32,
            (acc[1] * inv) as f32,
            (acc[2] * inv) as f32,
            (acc[3] * inv) as f32,
        ];
        Some(ColorSample::from_linear(avg))
    }

    /// Compute a log-normalized CIE 1931 `(x, y)` chromaticity gamut density grid (`x in [0.0, 0.8]`, `y in [0.0, 0.9]`, row `0` = top `y = 0.9`) using `ColorMath::cie_1931_xy_slice`.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear RGBA32F input image.
    /// - `usize` - Square gamut grid side length (`32..=256`).
    ///
    /// # Returns
    ///
    /// - `Vec<f32>` - Row-major `size * size` log-normalized density values in `[0.0, 1.0]`.
    pub fn compute_cie_1931_gamut_grid(image: &Rgba32FImage, grid_size: usize) -> Vec<f32> {
        let size: usize = grid_size.clamp(MIN_VECTOR_SIZE, MAX_VECTOR_SIZE);
        let grid_len: usize = size * size;
        let (w, h): (u32, u32) = image.dimensions();
        let total_px: usize = w as usize * h as usize;
        if total_px == 0 {
            return vec![0.0; grid_len];
        }
        let pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..total_px];
        let max_idx: f32 = (size - 1) as f32;
        let scale_x: f32 = max_idx / CIE_XY_MAX_X;
        let scale_y: f32 = max_idx / CIE_XY_MAX_Y;
        let counts: Vec<u32> = pixels
            .par_chunks(CIE_XY_CHUNK_LEN)
            .fold(
                || {
                    (
                        vec![0_u32; grid_len],
                        Vec::<[f32; 3]>::with_capacity(CIE_XY_CHUNK_LEN),
                        vec![[0.0_f32; 2]; CIE_XY_CHUNK_LEN],
                    )
                },
                |(mut local, mut rgb_buf, mut xy_buf): (Vec<u32>, Vec<[f32; 3]>, Vec<[f32; 2]>),
                 chunk: &[[f32; 4]]| {
                    rgb_buf.clear();
                    for px in chunk {
                        if !px[3].is_finite()
                            || px[3] <= 0.0
                            || !px[0].is_finite()
                            || !px[1].is_finite()
                            || !px[2].is_finite()
                        {
                            continue;
                        }
                        let r: f32 = px[0].max(0.0);
                        let g: f32 = px[1].max(0.0);
                        let b: f32 = px[2].max(0.0);
                        let peak: f32 = r.max(g).max(b);
                        if peak <= 1.0e-7 {
                            continue;
                        }
                        if peak > CIE_XY_HDR_SCALE_LIMIT {
                            let inv: f32 = 1.0 / peak;
                            rgb_buf.push([r * inv, g * inv, b * inv]);
                        } else {
                            rgb_buf.push([r, g, b]);
                        }
                    }
                    let count: usize = rgb_buf.len();
                    if count > 0 {
                        ColorMath::cie_1931_xy_slice(&rgb_buf[..count], &mut xy_buf[..count]);
                        for &[cx, cy] in &xy_buf[..count] {
                            if cx.is_finite() && cy.is_finite() {
                                let gx: usize = (cx * scale_x + 0.5).clamp(0.0, max_idx) as usize;
                                let gy: usize =
                                    (max_idx - cy * scale_y + 0.5).clamp(0.0, max_idx) as usize;
                                local[gy * size + gx] += 1;
                            }
                        }
                    }
                    (local, rgb_buf, xy_buf)
                },
            )
            .map(|(local, _, _): (Vec<u32>, Vec<[f32; 3]>, Vec<[f32; 2]>)| local)
            .reduce(
                || vec![0_u32; grid_len],
                |mut a: Vec<u32>, b: Vec<u32>| {
                    for (da, &sb) in a.iter_mut().zip(b.iter()) {
                        *da += sb;
                    }
                    a
                },
            );
        normalize_scope_grid(&counts)
    }
}
