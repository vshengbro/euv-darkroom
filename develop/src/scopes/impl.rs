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
            let mut vx_lut: [u16; 512] = [0; 512];
            let mut vy_off_lut: [usize; 512] = [0; 512];
            for idx in 0..512_usize {
                let clamped_idx: usize = idx.min(256);
                let norm: f32 = (clamped_idx as f32 / 256.0).clamp(0.0, 1.0);
                vx_lut[idx] = (norm * vs_m1 + 0.5).clamp(0.0, vs_m1) as u16;
                let vy: usize = ((1.0 - norm) * vs_m1 + 0.5).clamp(0.0, vs_m1) as usize;
                vy_off_lut[idx] = vy * vs;
            }
            let mut col_spans: Vec<(usize, usize, usize)> = Vec::with_capacity(sw);
            let mut cur_sx: usize = 0;
            let mut span_start: usize = 0;
            for x in 0..wu {
                let sx: usize = (x * sw / wu).min(sw - 1);
                if sx != cur_sx {
                    if x > span_start {
                        col_spans.push((cur_sx, span_start, x));
                    }
                    cur_sx = sx;
                    span_start = x;
                }
            }
            if wu > span_start {
                col_spans.push((cur_sx, span_start, wu));
            }
            let pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..total_px];
            let threads: usize = current_num_threads().max(1);
            let stripe_rows: usize = hu.div_ceil(threads).max(1);
            let stripes: usize = hu.div_ceil(stripe_rows);
            let mid_vec_idx: usize = (vy_off_lut[128] + vx_lut[128] as usize) & vec_mask;
            let row_sample_step: usize = (hu / 256).max(1);
            (0..stripes)
                .into_par_iter()
                .map(|stripe_idx: usize| {
                    let mut local: ScopeAccum = new_scope_accum(sw, sh_pad, vec_pad);
                    let y_start: usize = stripe_idx * stripe_rows;
                    let y_end: usize = (y_start + stripe_rows).min(hu);
                    let wave_raw: &mut [u32] = &mut local.wave_raw;
                    let (p_r_slice, p_gb_slice): (&mut [Vec<u32>], &mut [Vec<u32>]) =
                        local.parade_raw.split_at_mut(1);
                    let (p_g_slice, p_b_slice): (&mut [Vec<u32>], &mut [Vec<u32>]) =
                        p_gb_slice.split_at_mut(1);
                    let pr_all: &mut [u32] = &mut p_r_slice[0];
                    let pg_all: &mut [u32] = &mut p_g_slice[0];
                    let pb_all: &mut [u32] = &mut p_b_slice[0];
                    let vec_raw: &mut [u32] = &mut local.vec_raw;
                    let mut hist_r: [u32; 256] = [0; 256];
                    let mut hist_g: [u32; 256] = [0; 256];
                    let mut hist_b: [u32; 256] = [0; 256];
                    let mut hist_y: [u32; 256] = [0; 256];
                    let mut vis: u64 = 0;
                    let mut chroma_u64: u64 = 0;
                    let mut h_cos: i64 = 0;
                    let mut h_sin: i64 = 0;
                    let mut below: [u64; 3] = [0; 3];
                    let mut above: [u64; 3] = [0; 3];
                    let mut shadows: u64 = 0;
                    let mut highlights: u64 = 0;
                    for y in y_start..y_end {
                        let row_px: &[[f32; 4]] = &pixels[y * wu..(y + 1) * wu];
                        if y % row_sample_step == 0 {
                            let x_step: usize = (wu / 64).max(1);
                            let mut sx_p: usize = 0;
                            while sx_p < wu {
                                let p0: [f32; 4] = row_px[sx_p];
                                if p0[3] > 0.0
                                    && p0[0].is_finite()
                                    && p0[1].is_finite()
                                    && p0[2].is_finite()
                                {
                                    let y_lin: f32 = ColorMath::luminance([p0[0], p0[1], p0[2]]);
                                    if y_lin > 0.0 {
                                        local.luma_samples.push(y_lin);
                                    }
                                }
                                sx_p += x_step;
                            }
                        }
                        for &(sx, x0, x1) in &col_spans {
                            let col_off: usize = sx * sh_pad;
                            let wave_col: &mut [u32] = &mut wave_raw[col_off..col_off + sh_pad];
                            let pr_col: &mut [u32] = &mut pr_all[col_off..col_off + sh_pad];
                            let pg_col: &mut [u32] = &mut pg_all[col_off..col_off + sh_pad];
                            let pb_col: &mut [u32] = &mut pb_all[col_off..col_off + sh_pad];
                            for &[r_lin, g_lin, b_lin, a] in &row_px[x0..x1] {
                                if a <= 0.0 {
                                    continue;
                                }
                                let (sr, sg, sb): (usize, usize, usize) = if (0.0..=1.0)
                                    .contains(&r_lin)
                                    && (0.0..=1.0).contains(&g_lin)
                                    && (0.0..=1.0).contains(&b_lin)
                                {
                                    (
                                        srgb_lut[((r_lin * 4095.0) as usize) & 4095] as usize,
                                        srgb_lut[((g_lin * 4095.0) as usize) & 4095] as usize,
                                        srgb_lut[((b_lin * 4095.0) as usize) & 4095] as usize,
                                    )
                                } else {
                                    if !r_lin.is_finite()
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
                                        srgb_lut[((r_lin.clamp(0.0, 1.0) * 4095.0) as usize) & 4095]
                                            as usize,
                                        srgb_lut[((g_lin.clamp(0.0, 1.0) * 4095.0) as usize) & 4095]
                                            as usize,
                                        srgb_lut[((b_lin.clamp(0.0, 1.0) * 4095.0) as usize) & 4095]
                                            as usize,
                                    )
                                };
                                let sy: usize = ((54 * sr + 183 * sg + 18 * sb + 128) >> 8) & 255;
                                hist_r[sr] += 1;
                                hist_g[sg] += 1;
                                hist_b[sb] += 1;
                                hist_y[sy] += 1;
                                vis += 1;
                                wave_col[(y_lut[sy] as usize) & sh_mask] += 1;
                                pr_col[(y_lut[sr] as usize) & sh_mask] += 1;
                                pg_col[(y_lut[sg] as usize) & sh_mask] += 1;
                                pb_col[(y_lut[sb] as usize) & sh_mask] += 1;
                                if sr == sg && sg == sb {
                                    vec_raw[mid_vec_idx] += 1;
                                } else {
                                    let sri: isize = sr as isize;
                                    let sgi: isize = sg as isize;
                                    let sbi: isize = sb as isize;
                                    let cb_i: isize = (-29 * sri - 99 * sgi + 128 * sbi + 128) >> 8;
                                    let cr_i: isize = (128 * sri - 116 * sgi - 12 * sbi + 128) >> 8;
                                    let cb_u: usize = ((cb_i + 128).max(0) as usize) & 511;
                                    let cr_u: usize = ((cr_i + 128).max(0) as usize) & 511;
                                    let v_idx: usize =
                                        (vy_off_lut[cr_u] + vx_lut[cb_u] as usize) & vec_mask;
                                    vec_raw[v_idx] += 1;
                                    let mag2: usize = (cb_i * cb_i + cr_i * cr_i) as usize;
                                    let lut_i: usize = (mag2 >> 3) & 4095;
                                    chroma_u64 += u64::from(c_lut[lut_i]);
                                    if mag2 > 6 {
                                        h_cos += (2 * sri - sgi - sbi) as i64;
                                        h_sin += (sgi - sbi) as i64;
                                    }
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
                })
                .reduce(|| new_scope_accum(sw, sh_pad, vec_pad), merge_scope_accum)
        } else {
            new_scope_accum(sw, sh_pad, vec_pad)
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
            waveform: normalize_column_major_grid(&acc.wave_raw, sw, sh, sh_pad),
            parade: [
                normalize_column_major_grid(&acc.parade_raw[0], sw, sh, sh_pad),
                normalize_column_major_grid(&acc.parade_raw[1], sw, sh, sh_pad),
                normalize_column_major_grid(&acc.parade_raw[2], sw, sh, sh_pad),
            ],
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
}
