use super::*;

/// Automatic white-balance and tonal metering extensions on [`Develop`].
impl Develop {
    /// Estimate scene white balance `[temperature, tint]` using a hybrid Grey-World, Shades-of-Grey (`p = 6`), and Robust White-Patch algorithm.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Scene-referred linear RGBA32F image.
    ///
    /// # Returns
    ///
    /// - `[f32; 2]` - Estimated `[temperature, tint]` controls in `-1..=1` (`[0.0, 0.0]` when unusable).
    pub fn auto_white_balance(image: &Rgba32FImage) -> [f32; 2] {
        let pixel_count: usize = image.width() as usize * image.height() as usize;
        if pixel_count == 0 {
            return [0.0, 0.0];
        }
        let pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..pixel_count];
        let (gw_sum, peak_rgb, valid_count): ([f64; 3], f64, usize) = pixels
            .par_iter()
            .fold(
                || ([0.0_f64; 3], 0.0_f64, 0_usize),
                |(mut acc, mut peak, mut cnt): ([f64; 3], f64, usize), px: &[f32; 4]| {
                    if px[3] > 0.0
                        && px[0].is_finite()
                        && px[1].is_finite()
                        && px[2].is_finite()
                        && px[0] > AWB_MIN_LUMA
                        && px[1] > AWB_MIN_LUMA
                        && px[2] > AWB_MIN_LUMA
                    {
                        let r: f64 = f64::from(px[0]);
                        let g: f64 = f64::from(px[1]);
                        let b: f64 = f64::from(px[2]);
                        acc[0] += r;
                        acc[1] += g;
                        acc[2] += b;
                        peak = peak.max(r.max(g).max(b));
                        cnt += 1;
                    }
                    (acc, peak, cnt)
                },
            )
            .reduce(
                || ([0.0_f64; 3], 0.0_f64, 0_usize),
                |(a0, p0, c0): ([f64; 3], f64, usize), (a1, p1, c1): ([f64; 3], f64, usize)| {
                    (
                        [a0[0] + a1[0], a0[1] + a1[1], a0[2] + a1[2]],
                        p0.max(p1),
                        c0 + c1,
                    )
                },
            );
        if valid_count == 0 || peak_rgb <= 1.0e-9 {
            return [0.0, 0.0];
        }
        let inv_peak: f64 = 1.0 / peak_rgb;
        let stride: usize = (pixel_count / MAX_LEVEL_SAMPLES).max(1);
        let mut lum_samples: Vec<f32> = Vec::with_capacity(pixel_count.div_ceil(stride));
        for px in pixels.iter().step_by(stride) {
            if px[3] > 0.0
                && px[0].is_finite()
                && px[1].is_finite()
                && px[2].is_finite()
                && px[0] > AWB_MIN_LUMA
                && px[1] > AWB_MIN_LUMA
                && px[2] > AWB_MIN_LUMA
            {
                lum_samples.push(ColorMath::luminance([px[0], px[1], px[2]]));
            }
        }
        lum_samples.sort_unstable_by(f32::total_cmp);
        let wp_thresh: f32 = if lum_samples.is_empty() {
            0.0
        } else {
            sorted_quantile(&lum_samples, 0.98)
        };
        let (sog_pow, wp_sum, wp_cnt): ([f64; 3], [f64; 3], usize) = pixels
            .par_iter()
            .fold(
                || ([0.0_f64; 3], [0.0_f64; 3], 0_usize),
                |(mut sog, mut wp, mut wcnt): ([f64; 3], [f64; 3], usize), px: &[f32; 4]| {
                    if px[3] > 0.0
                        && px[0].is_finite()
                        && px[1].is_finite()
                        && px[2].is_finite()
                        && px[0] > AWB_MIN_LUMA
                        && px[1] > AWB_MIN_LUMA
                        && px[2] > AWB_MIN_LUMA
                    {
                        let r: f64 = f64::from(px[0]);
                        let g: f64 = f64::from(px[1]);
                        let b: f64 = f64::from(px[2]);
                        sog[0] += (r * inv_peak).powi(SHADES_OF_GREY_P);
                        sog[1] += (g * inv_peak).powi(SHADES_OF_GREY_P);
                        sog[2] += (b * inv_peak).powi(SHADES_OF_GREY_P);
                        let lum: f32 = ColorMath::luminance([px[0], px[1], px[2]]);
                        if lum >= wp_thresh {
                            wp[0] += r;
                            wp[1] += g;
                            wp[2] += b;
                            wcnt += 1;
                        }
                    }
                    (sog, wp, wcnt)
                },
            )
            .reduce(
                || ([0.0_f64; 3], [0.0_f64; 3], 0_usize),
                |(s0, w0, c0): ([f64; 3], [f64; 3], usize),
                 (s1, w1, c1): ([f64; 3], [f64; 3], usize)| {
                    (
                        [s0[0] + s1[0], s0[1] + s1[1], s0[2] + s1[2]],
                        [w0[0] + w1[0], w0[1] + w1[1], w0[2] + w1[2]],
                        c0 + c1,
                    )
                },
            );
        let cnt_f: f64 = valid_count as f64;
        let inv_p: f64 = 1.0 / f64::from(SHADES_OF_GREY_P);
        let gw_raw: [f64; 3] = [gw_sum[0] / cnt_f, gw_sum[1] / cnt_f, gw_sum[2] / cnt_f];
        let sog_raw: [f64; 3] = [
            (sog_pow[0] / cnt_f).powf(inv_p) * peak_rgb,
            (sog_pow[1] / cnt_f).powf(inv_p) * peak_rgb,
            (sog_pow[2] / cnt_f).powf(inv_p) * peak_rgb,
        ];
        let wp_raw: [f64; 3] = if wp_cnt > 0 {
            let wc: f64 = wp_cnt as f64;
            [wp_sum[0] / wc, wp_sum[1] / wc, wp_sum[2] / wc]
        } else {
            gw_raw
        };
        let Some(gw) = normalize_illuminant(gw_raw) else {
            return [0.0, 0.0];
        };
        let sog: [f64; 3] = normalize_illuminant(sog_raw).unwrap_or(gw);
        let wp: [f64; 3] = normalize_illuminant(wp_raw).unwrap_or(gw);
        let illum: [f32; 4] = [
            (AWB_WEIGHT_GW * gw[0] + AWB_WEIGHT_SOG * sog[0] + AWB_WEIGHT_WP * wp[0]) as f32,
            (AWB_WEIGHT_GW * gw[1] + AWB_WEIGHT_SOG * sog[1] + AWB_WEIGHT_WP * wp[1]) as f32,
            (AWB_WEIGHT_GW * gw[2] + AWB_WEIGHT_SOG * sog[2] + AWB_WEIGHT_WP * wp[2]) as f32,
            1.0,
        ];
        let Some(gains) = neutral_gains(illum) else {
            return [0.0, 0.0];
        };
        [
            (gains[0] as f32).clamp(MIN_SIGNED, MAX_SIGNED),
            (gains[1] as f32).clamp(MIN_SIGNED, MAX_SIGNED),
        ]
    }

    /// Analyze scene luminance percentiles and chroma to compute balanced automatic tonal [`Adjustments`].
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Scene-referred linear RGBA32F image.
    ///
    /// # Returns
    ///
    /// - `Adjustments` - Suggested automatic tonal and vibrance adjustments.
    pub fn auto_tone(image: &Rgba32FImage) -> Adjustments {
        let pixel_count: usize = image.width() as usize * image.height() as usize;
        if pixel_count == 0 {
            return Adjustments::default();
        }
        let pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..pixel_count];
        let stride: usize = (pixel_count / MAX_LEVEL_SAMPLES).max(1);
        let mut lumas: Vec<f32> = Vec::with_capacity(pixel_count.div_ceil(stride));
        let mut log_sum: f64 = 0.0;
        let mut chroma_sum: f64 = 0.0;
        let mut chroma_cnt: usize = 0;
        for px in pixels.iter().step_by(stride) {
            if px[3] <= 0.0 || !px[0].is_finite() || !px[1].is_finite() || !px[2].is_finite() {
                continue;
            }
            let r: f32 = px[0].max(0.0);
            let g: f32 = px[1].max(0.0);
            let b: f32 = px[2].max(0.0);
            let lum: f32 = ColorMath::luminance([r, g, b]);
            lumas.push(lum);
            log_sum += f64::from(lum.max(1.0e-4)).ln();
            let max_c: f32 = r.max(g).max(b);
            let min_c: f32 = r.min(g).min(b);
            if max_c > EPSILON {
                chroma_sum += f64::from((max_c - min_c) / max_c);
                chroma_cnt += 1;
            }
        }
        if lumas.is_empty() {
            return Adjustments::default();
        }
        let log_key: f32 = (log_sum / lumas.len() as f64).exp() as f32;
        lumas.sort_unstable_by(f32::total_cmp);
        let p01: f32 = sorted_quantile(&lumas, 0.01);
        let p10: f32 = sorted_quantile(&lumas, 0.10);
        let p90: f32 = sorted_quantile(&lumas, 0.90);
        let p99: f32 = sorted_quantile(&lumas, 0.99);
        if p99 <= EPSILON {
            return Adjustments::default();
        }
        let raw_ev: f32 = (AUTO_TONE_TARGET_MID / log_key.max(1.0e-4)).log2();
        let exposure: f32 = (raw_ev * 0.9).clamp(-AUTO_TONE_MAX_EV, AUTO_TONE_MAX_EV);
        let gain: f32 = exposure.exp2();
        let adj_p01: f32 = p01 * gain;
        let adj_p10: f32 = p10 * gain;
        let adj_p90: f32 = p90 * gain;
        let adj_p99: f32 = p99 * gain;
        let dr_stops: f32 = (adj_p90.max(1.0e-4) / adj_p10.max(1.0e-4)).log2();
        let has_spread: bool = (p99 - p01) > 0.01;
        let contrast: f32 = if !has_spread {
            0.0
        } else if dr_stops < 3.0 {
            ((3.0 - dr_stops) * 0.18).clamp(0.0, 0.55)
        } else if dr_stops > 6.5 {
            -((dr_stops - 6.5) * 0.08).clamp(0.0, 0.30)
        } else {
            0.0
        };
        let highlights: f32 = if !has_spread {
            0.0
        } else if adj_p90 > 0.72 {
            -((adj_p90 - 0.72) * 0.55).clamp(0.0, 0.85)
        } else if adj_p90 < 0.35 {
            ((0.35 - adj_p90) * 0.50).clamp(0.0, 0.35)
        } else {
            0.0
        };
        let shadows: f32 = if !has_spread {
            0.0
        } else if adj_p10 < 0.055 {
            ((0.055 - adj_p10) * 8.0).clamp(0.0, 0.75)
        } else if adj_p10 > 0.16 && adj_p90 > 0.50 {
            -((adj_p10 - 0.16) * 1.2).clamp(0.0, 0.30)
        } else {
            0.0
        };
        let whites: f32 = if !has_spread {
            0.0
        } else if adj_p99 > 1.05 {
            -((adj_p99 - 1.05) * 0.35).clamp(0.0, 0.65)
        } else if adj_p99 < 0.65 {
            ((0.65 - adj_p99) * 0.45).clamp(0.0, 0.40)
        } else {
            0.0
        };
        let blacks: f32 = if !has_spread {
            0.0
        } else if adj_p01 > 0.025 && adj_p99 > 0.35 {
            -((adj_p01 - 0.025) * 3.0).clamp(0.0, 0.40)
        } else if adj_p01 < 0.004 {
            ((0.004 - adj_p01) * 15.0).clamp(0.0, 0.25)
        } else {
            0.0
        };
        let mean_chroma: f32 = if chroma_cnt > 0 {
            (chroma_sum / chroma_cnt as f64) as f32
        } else {
            0.0
        };
        let vibrance: f32 = if mean_chroma > 0.02 && mean_chroma < 0.42 {
            ((0.42 - mean_chroma) * 0.45).clamp(0.0, 0.25)
        } else {
            0.0
        };
        let mut adj: Adjustments = Adjustments::default();
        adj.set_exposure(exposure)
            .set_contrast(contrast)
            .set_highlights(highlights)
            .set_shadows(shadows)
            .set_whites(whites)
            .set_blacks(blacks)
            .set_vibrance(vibrance);
        adj
    }
}
