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
        let (w, h): (u32, u32) = image.dimensions();
        let lut: Vec<f32> = build_srgb_lut();
        let acc: ScopeAccum = if w > 0 && h > 0 {
            let wu: usize = w as usize;
            let hu: usize = h as usize;
            let step: usize = ((wu * hu) / 65536).max(1);
            let raw: &[f32] = image.as_raw();
            let sh_m1: f32 = (sh - 1) as f32;
            let vs_m1: f32 = (vs - 1) as f32;
            let col_map: Vec<usize> = (0..wu).map(|x: usize| (x * sw / wu).min(sw - 1)).collect();
            let stripe_rows: usize = 64;
            let stripes: usize = hu.div_ceil(stripe_rows);
            (0..stripes)
                .into_par_iter()
                .fold(
                    || new_scope_accum(sw, sh, vs),
                    |mut local: ScopeAccum, stripe_idx: usize| {
                        let y_start: usize = stripe_idx * stripe_rows;
                        let y_end: usize = (y_start + stripe_rows).min(hu);
                        for y in y_start..y_end {
                            let row_base: usize = y * wu;
                            for (x, &sx) in col_map.iter().enumerate() {
                                let i: usize = row_base + x;
                                let base: usize = i * 4;
                                let a: f32 = raw[base + 3];
                                let r_lin: f32 = raw[base];
                                let g_lin: f32 = raw[base + 1];
                                let b_lin: f32 = raw[base + 2];
                                if a <= 0.0
                                    || !r_lin.is_finite()
                                    || !g_lin.is_finite()
                                    || !b_lin.is_finite()
                                {
                                    continue;
                                }
                                let mut any_low: bool = false;
                                let mut any_high: bool = false;
                                for (c, val) in [r_lin, g_lin, b_lin].into_iter().enumerate() {
                                    if val < 0.0 {
                                        local.below[c] += 1;
                                        any_low = true;
                                    } else if val > 1.0 {
                                        local.above[c] += 1;
                                        any_high = true;
                                    }
                                }
                                if any_low {
                                    local.shadows += 1;
                                }
                                if any_high {
                                    local.highlights += 1;
                                }
                                let y_lin: f32 = ColorMath::luminance([r_lin, g_lin, b_lin]);
                                let sr: f32 = lut[(r_lin.clamp(0.0, 1.0) * 4095.0) as usize];
                                let sg: f32 = lut[(g_lin.clamp(0.0, 1.0) * 4095.0) as usize];
                                let sb: f32 = lut[(b_lin.clamp(0.0, 1.0) * 4095.0) as usize];
                                let sy: f32 =
                                    (0.2126 * sr + 0.7152 * sg + 0.0722 * sb).clamp(0.0, 1.0);
                                local.histograms[0][(sr * 255.0 + 0.5) as usize] += 1;
                                local.histograms[1][(sg * 255.0 + 0.5) as usize] += 1;
                                local.histograms[2][(sb * 255.0 + 0.5) as usize] += 1;
                                local.histograms[3][(sy * 255.0 + 0.5) as usize] += 1;
                                let zone: usize = ((sy * 10.0 + 0.5) as usize).min(10);
                                local.zones_raw[zone] += 1;
                                local.visible_count += 1;
                                if i.is_multiple_of(step) && y_lin > 0.0 {
                                    local.luma_samples.push(y_lin);
                                }
                                let wy: usize = ((1.0 - sy) * sh_m1 + 0.5) as usize;
                                local.wave_raw[wy * sw + sx] += 1;
                                let py_r: usize = ((1.0 - sr) * sh_m1 + 0.5) as usize;
                                let py_g: usize = ((1.0 - sg) * sh_m1 + 0.5) as usize;
                                let py_b: usize = ((1.0 - sb) * sh_m1 + 0.5) as usize;
                                local.parade_raw[0][py_r * sw + sx] += 1;
                                local.parade_raw[1][py_g * sw + sx] += 1;
                                local.parade_raw[2][py_b * sw + sx] += 1;
                                let cb: f32 = -0.1146 * sr - 0.3854 * sg + 0.5 * sb;
                                let cr: f32 = 0.5 * sr - 0.4542 * sg - 0.0458 * sb;
                                let vx: usize = ((cb + 0.5).clamp(0.0, 1.0) * vs_m1 + 0.5) as usize;
                                let vy: usize = ((0.5 - cr).clamp(0.0, 1.0) * vs_m1 + 0.5) as usize;
                                local.vec_raw[vy * vs + vx] += 1;
                                let chroma: f64 =
                                    f64::from((cb * cb + cr * cr).sqrt() * 2.0).min(1.0);
                                local.chroma_sum += chroma;
                                if chroma > 0.02 {
                                    let hx: f64 = f64::from(sr - 0.5 * sg - 0.5 * sb);
                                    let hy: f64 = f64::from(0.866_025_4 * (sg - sb));
                                    local.hue_cos += hx;
                                    local.hue_sin += hy;
                                }
                            }
                        }
                        local
                    },
                )
                .reduce(|| new_scope_accum(sw, sh, vs), merge_scope_accum)
        } else {
            new_scope_accum(sw, sh, vs)
        };
        let mut zones: [f32; 11] = [0.0; 11];
        if acc.visible_count > 0 {
            let inv: f64 = 1.0 / acc.visible_count as f64;
            for (dst, &cnt) in zones.iter_mut().zip(acc.zones_raw.iter()) {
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
            (acc.chroma_sum / acc.visible_count as f64) as f32
        } else {
            0.0
        };
        let dominant_hue_deg: f32 = if acc.hue_cos.hypot(acc.hue_sin) > 1.0e-6 {
            acc.hue_sin
                .atan2(acc.hue_cos)
                .to_degrees()
                .rem_euclid(360.0) as f32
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
            waveform: normalize_scope_grid(&acc.wave_raw),
            parade: [
                normalize_scope_grid(&acc.parade_raw[0]),
                normalize_scope_grid(&acc.parade_raw[1]),
                normalize_scope_grid(&acc.parade_raw[2]),
            ],
            vectorscope_size: vs,
            vectorscope: normalize_scope_grid(&acc.vec_raw),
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
        let r: u32 = radius.min(8);
        let x0: u32 = x.saturating_sub(r);
        let x1: u32 = x.saturating_add(r).min(w - 1);
        let y0: u32 = y.saturating_sub(r);
        let y1: u32 = y.saturating_add(r).min(h - 1);
        let mut sum: [f64; 4] = [0.0; 4];
        let mut count: f64 = 0.0;
        for py in y0..=y1 {
            for px in x0..=x1 {
                let p: [f32; 4] = image.get_pixel(px, py).0;
                if p.iter().all(|v: &f32| v.is_finite()) {
                    for c in 0..4 {
                        sum[c] += f64::from(p[c]);
                    }
                    count += 1.0;
                }
            }
        }
        if count <= 0.0 {
            return None;
        }
        let avg: [f32; 4] = [
            (sum[0] / count) as f32,
            (sum[1] / count) as f32,
            (sum[2] / count) as f32,
            (sum[3] / count) as f32,
        ];
        Some(ColorSample::from_linear(avg))
    }
}
