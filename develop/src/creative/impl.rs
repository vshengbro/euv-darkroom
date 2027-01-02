use super::*;

/// Inherent helpers for [`FilmStock`].
impl FilmStock {
    /// Return the stable snake_case key for this analog film stock preset.
    ///
    /// # Returns
    ///
    /// - `&'static str` - Machine-readable film stock key.
    pub fn key(self) -> &'static str {
        match self {
            Self::Portra400 => STOCK_PORTRA_400,
            Self::Velvia50 => STOCK_VELVIA_50,
            Self::Kodachrome64 => STOCK_KODACHROME_64,
            Self::Cinestill800T => STOCK_CINESTILL_800T,
            Self::TriX400 => STOCK_TRIX_400,
            Self::IlfordHp5 => STOCK_ILFORD_HP5,
        }
    }

    /// Parse a [`FilmStock`] preset from its snake_case key name.
    ///
    /// # Arguments
    ///
    /// - `&str` - Film stock key.
    ///
    /// # Returns
    ///
    /// - `Option<FilmStock>` - Parsed film stock when recognized.
    pub fn from_key(name: &str) -> Option<FilmStock> {
        match name.trim().to_ascii_lowercase().as_str() {
            STOCK_PORTRA_400 => Some(Self::Portra400),
            STOCK_VELVIA_50 => Some(Self::Velvia50),
            STOCK_KODACHROME_64 => Some(Self::Kodachrome64),
            STOCK_CINESTILL_800T => Some(Self::Cinestill800T),
            STOCK_TRIX_400 => Some(Self::TriX400),
            STOCK_ILFORD_HP5 => Some(Self::IlfordHp5),
            _ => None,
        }
    }
}

/// Pro film stock emulation and creative optical filter extensions on [`Develop`].
impl Develop {
    /// Apply a calibrated analog [`FilmStock`] emulation (color matrix, highlight rolloff, halation for CineStill 800T, and organic film grain).
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Scene-referred linear RGBA32F input image.
    /// - `FilmStock` - Target analog film stock profile.
    /// - `f32` - Blend strength in `0..=1` (`0.0` is identity).
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Film-emulated linear RGBA32F image preserving alpha with finite outputs.
    pub fn apply_film_emulation(
        image: &Rgba32FImage,
        stock: FilmStock,
        strength: f32,
    ) -> Rgba32FImage {
        let (w, h): (u32, u32) = image.dimensions();
        let amount: f32 = if strength.is_finite() {
            strength.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if w == 0 || h == 0 {
            return image.clone();
        }
        let wu: usize = w as usize;
        let hu: usize = h as usize;
        let n: usize = wu * hu;
        if amount <= 1.0e-5 {
            let mut out: Rgba32FImage = image.clone();
            for px in out.as_mut().as_chunks_mut::<4>().0 {
                for ch in px.iter_mut() {
                    if !ch.is_finite() {
                        *ch = 0.0;
                    }
                }
            }
            return out;
        }
        let halation: Vec<f32> = if stock == FilmStock::Cinestill800T {
            let bright: Vec<f32> = image
                .as_raw()
                .as_chunks::<4>()
                .0
                .par_iter()
                .take(n)
                .map(|px: &[f32; 4]| {
                    if px[3] <= 0.0
                        || !px[0].is_finite()
                        || !px[1].is_finite()
                        || !px[2].is_finite()
                    {
                        0.0
                    } else {
                        let lum: f32 = luminance([
                            px[0].clamp(0.0, 1.0e4),
                            px[1].clamp(0.0, 1.0e4),
                            px[2].clamp(0.0, 1.0e4),
                        ]);
                        (lum - HALATION_THRESHOLD).clamp(0.0, 6.0)
                    }
                })
                .collect();
            let halo_r: u32 = (w.min(h) / 16).clamp(2, 16);
            quasi_gaussian_plane(&bright, w, h, halo_r)
        } else {
            Vec::new()
        };
        let l2s: &[f32] = lin_to_srgb_lut();
        let src_raw: &[f32] = image.as_raw();
        let mut dst_raw: Vec<f32> = vec![0.0; n * 4];
        dst_raw
            .par_chunks_exact_mut(wu * 4)
            .zip(src_raw.par_chunks_exact(wu * 4))
            .enumerate()
            .for_each(|(y, (dst_row, src_row)): (usize, (&mut [f32], &[f32]))| {
                let fy: f32 = y as f32;
                let dst_px: &mut [[f32; 4]] = dst_row.as_chunks_mut::<4>().0;
                let src_px: &[[f32; 4]] = src_row.as_chunks::<4>().0;
                let row_off: usize = y * wu;
                for (x, (dst, src)) in dst_px.iter_mut().zip(src_px.iter()).enumerate() {
                    let alpha: f32 = if src[3].is_finite() { src[3] } else { 0.0 };
                    let orig: [f32; 3] = [
                        if src[0].is_finite() {
                            src[0].clamp(0.0, 1.0e6)
                        } else {
                            0.0
                        },
                        if src[1].is_finite() {
                            src[1].clamp(0.0, 1.0e6)
                        } else {
                            0.0
                        },
                        if src[2].is_finite() {
                            src[2].clamp(0.0, 1.0e6)
                        } else {
                            0.0
                        },
                    ];
                    dst[3] = alpha;
                    if alpha <= 0.0 {
                        dst[0] = orig[0];
                        dst[1] = orig[1];
                        dst[2] = orig[2];
                        continue;
                    }
                    let (mut graded, g_amt, g_size, g_rough, is_bw): (
                        [f32; 3],
                        f32,
                        f32,
                        f32,
                        bool,
                    ) = match stock {
                        FilmStock::Portra400 => {
                            let m: [f32; 3] = film_mat3(MAT_PORTRA_400, orig);
                            let c: [f32; 3] = [
                                film_channel_curve(m[0], 0.008, 0.94, 0.45),
                                film_channel_curve(m[1], 0.006, 0.96, 0.45),
                                film_channel_curve(m[2], 0.004, 0.98, 0.42),
                            ];
                            (c, 0.06, 1.6, 0.25, false)
                        }
                        FilmStock::Velvia50 => {
                            let m: [f32; 3] = film_mat3(MAT_VELVIA_50, orig);
                            let lum: f32 = luminance(m);
                            let sat: [f32; 3] = [
                                finite_nonnegative(lum + (m[0] - lum) * 1.24),
                                finite_nonnegative(lum + (m[1] - lum) * 1.24),
                                finite_nonnegative(lum + (m[2] - lum) * 1.24),
                            ];
                            let c: [f32; 3] = [
                                film_channel_curve(sat[0], 0.0, 1.12, 0.28),
                                film_channel_curve(sat[1], 0.0, 1.12, 0.28),
                                film_channel_curve(sat[2], 0.0, 1.14, 0.28),
                            ];
                            (c, 0.03, 1.2, 0.15, false)
                        }
                        FilmStock::Kodachrome64 => {
                            let m: [f32; 3] = film_mat3(MAT_KODACHROME_64, orig);
                            let c: [f32; 3] = [
                                film_channel_curve(m[0], 0.002, 1.08, 0.36),
                                film_channel_curve(m[1], 0.002, 1.09, 0.38),
                                film_channel_curve(m[2], 0.005, 1.06, 0.40),
                            ];
                            (c, 0.05, 1.4, 0.20, false)
                        }
                        FilmStock::Cinestill800T => {
                            let m: [f32; 3] = film_mat3(MAT_CINESTILL_800T, orig);
                            let h_val: f32 = halation[row_off + x] * 0.45;
                            let c: [f32; 3] = [
                                film_channel_curve(m[0], 0.004, 1.02, 0.38)
                                    + HALATION_COLOR[0] * h_val,
                                film_channel_curve(m[1], 0.007, 1.02, 0.38)
                                    + HALATION_COLOR[1] * h_val,
                                film_channel_curve(m[2], 0.011, 1.00, 0.38)
                                    + HALATION_COLOR[2] * h_val,
                            ];
                            (c, 0.11, 2.1, 0.45, false)
                        }
                        FilmStock::TriX400 => {
                            let mono: f32 = 0.32 * orig[0] + 0.56 * orig[1] + 0.12 * orig[2];
                            let v: f32 = film_channel_curve(mono, 0.0, 1.24, 0.32);
                            ([v, v, v], 0.16, 2.4, 0.60, true)
                        }
                        FilmStock::IlfordHp5 => {
                            let mono: f32 = 0.24 * orig[0] + 0.62 * orig[1] + 0.14 * orig[2];
                            let v: f32 = film_channel_curve(mono, 0.012, 0.94, 0.42);
                            ([v, v, v], 0.12, 1.9, 0.40, true)
                        }
                    };
                    let grain_s: f32 =
                        organic_film_grain(x as f32, fy, g_size, g_rough, FILM_GRAIN_SEED);
                    let g_lum: f32 = luminance(graded).max(0.0);
                    let s_l: f32 = fast_lin_to_srgb(g_lum, l2s);
                    let bell: f32 = (4.0 * s_l * (1.0 - s_l)).clamp(0.0, 1.0);
                    let delta: f32 = grain_s * g_amt * 0.06 * bell.powf(0.85);
                    if is_bw {
                        let bv: f32 = (graded[0] + delta).max(0.0);
                        graded = [bv, bv, bv];
                    } else {
                        graded[0] = (graded[0] + delta).max(0.0);
                        graded[1] = (graded[1] + delta).max(0.0);
                        graded[2] = (graded[2] + delta).max(0.0);
                    }
                    dst[0] = finite_nonnegative(orig[0] + (graded[0] - orig[0]) * amount);
                    dst[1] = finite_nonnegative(orig[1] + (graded[1] - orig[1]) * amount);
                    dst[2] = finite_nonnegative(orig[2] + (graded[2] - orig[2]) * amount);
                }
            });
        Rgba32FImage::from_raw(w, h, dst_raw).unwrap_or_else(|| image.clone())
    }

    /// Apply a dreamy Michael Orton highlight bloom filter with configurable blur radius, blend strength, and glow contrast.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear RGBA32F input image.
    /// - `u32` - Glow blur radius in pixels (`1..=64`).
    /// - `f32` - Bloom blend strength in `0..=1` (`0.0` is identity).
    /// - `f32` - Glow contrast punch in `0..=2`.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Orton-bloomed linear RGBA32F image preserving alpha with finite outputs.
    pub fn orton_glow(
        image: &Rgba32FImage,
        radius: u32,
        strength: f32,
        contrast: f32,
    ) -> Rgba32FImage {
        let (w, h): (u32, u32) = image.dimensions();
        let amount: f32 = if strength.is_finite() {
            strength.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if w == 0 || h == 0 {
            return image.clone();
        }
        if amount <= 1.0e-5 {
            let mut out: Rgba32FImage = image.clone();
            for px in out.as_mut().as_chunks_mut::<4>().0 {
                for ch in px.iter_mut() {
                    if !ch.is_finite() {
                        *ch = 0.0;
                    }
                }
            }
            return out;
        }
        let r: u32 = radius.clamp(1, MAX_OPTICAL_RADIUS);
        let cont: f32 = if contrast.is_finite() {
            contrast.clamp(0.0, 2.0)
        } else {
            0.5
        };
        let gamma: f32 = 1.0 + cont * 0.45;
        let (rp, gp, bp): (Vec<f32>, Vec<f32>, Vec<f32>) = sanitized_rgb_planes(image);
        let (br, (bg, bb)): (Vec<f32>, (Vec<f32>, Vec<f32>)) = join(
            || quasi_gaussian_plane(&rp, w, h, r),
            || {
                join(
                    || quasi_gaussian_plane(&gp, w, h, r),
                    || quasi_gaussian_plane(&bp, w, h, r),
                )
            },
        );
        let n: usize = w as usize * h as usize;
        let src_px: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..n];
        let mut dst_raw: Vec<f32> = vec![0.0; n * 4];
        dst_raw
            .par_chunks_exact_mut(4)
            .enumerate()
            .for_each(|(i, dst): (usize, &mut [f32])| {
                let alpha: f32 = if src_px[i][3].is_finite() {
                    src_px[i][3]
                } else {
                    0.0
                };
                dst[3] = alpha;
                let base: [f32; 3] = [rp[i], gp[i], bp[i]];
                if alpha <= 0.0 {
                    dst[0] = base[0];
                    dst[1] = base[1];
                    dst[2] = base[2];
                    return;
                }
                let blur: [f32; 3] = [br[i], bg[i], bb[i]];
                for c in 0..3 {
                    let b_val: f32 = blur[c].min(1.0e4);
                    let glow: f32 = if b_val > 1.0e-6 {
                        (SCENE_GRAY * (b_val / SCENE_GRAY).powf(gamma)).min(1.0e5)
                    } else {
                        0.0
                    };
                    let screen_w: f32 = 1.0 - base[c] / (1.0 + base[c]);
                    let bloomed: f32 = base[c] + glow * screen_w * 0.75;
                    dst[c] = finite_nonnegative(base[c] + (bloomed - base[c]) * amount);
                }
            });
        Rgba32FImage::from_raw(w, h, dst_raw).unwrap_or_else(|| image.clone())
    }

    /// Apply a linear tilt-shift variable depth-of-field miniature blur with optional specular bokeh boost.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear RGBA32F input image.
    /// - `f32` - Normalized vertical focus-plane center in `0..=1`.
    /// - `f32` - Normalized full-sharpness focus band width in `0..=1`.
    /// - `f32` - Normalized smooth blur transition width in `0.01..=1`.
    /// - `u32` - Maximum blur radius outside the focus band (`1..=64`).
    /// - `f32` - Specular highlight bokeh lift in `0..=1`.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Selective-focus linear RGBA32F image preserving alpha and in-band sharpness.
    pub fn tilt_shift_blur(
        image: &Rgba32FImage,
        center_y: f32,
        band_width: f32,
        transition: f32,
        max_radius: u32,
        bokeh_boost: f32,
    ) -> Rgba32FImage {
        let (w, h): (u32, u32) = image.dimensions();
        if w == 0 || h == 0 {
            return image.clone();
        }
        if max_radius == 0 {
            let mut out: Rgba32FImage = image.clone();
            for px in out.as_mut().as_chunks_mut::<4>().0 {
                for ch in px.iter_mut() {
                    if !ch.is_finite() {
                        *ch = 0.0;
                    }
                }
            }
            return out;
        }
        let cy: f32 = if center_y.is_finite() {
            center_y.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let half_band: f32 = if band_width.is_finite() {
            band_width.clamp(0.0, 1.0) * 0.5
        } else {
            0.1
        };
        let trans: f32 = if transition.is_finite() {
            transition.clamp(0.01, 1.0)
        } else {
            0.15
        };
        let max_r: u32 = max_radius.clamp(1, MAX_OPTICAL_RADIUS);
        let bokeh: f32 = if bokeh_boost.is_finite() {
            bokeh_boost.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let r1: u32 = (max_r / 3).max(1);
        let r2: u32 = ((max_r * 2) / 3).max(1);
        let (rp, gp, bp): (Vec<f32>, Vec<f32>, Vec<f32>) = sanitized_rgb_planes(image);
        let t1: [Vec<f32>; 3] = blur_rgb_planes(&rp, &gp, &bp, w, h, r1);
        let t2: [Vec<f32>; 3] = blur_rgb_planes(&rp, &gp, &bp, w, h, r2);
        let t3: [Vec<f32>; 3] = blur_rgb_planes(&rp, &gp, &bp, w, h, max_r);
        let bokeh_planes: Option<[Vec<f32>; 3]> = if bokeh > 1.0e-5 {
            let hi_r: Vec<f32> = rp
                .par_iter()
                .map(|&v: &f32| (v - 0.6).clamp(0.0, 8.0))
                .collect();
            let hi_g: Vec<f32> = gp
                .par_iter()
                .map(|&v: &f32| (v - 0.6).clamp(0.0, 8.0))
                .collect();
            let hi_b: Vec<f32> = bp
                .par_iter()
                .map(|&v: &f32| (v - 0.6).clamp(0.0, 8.0))
                .collect();
            Some(blur_rgb_planes(&hi_r, &hi_g, &hi_b, w, h, max_r))
        } else {
            None
        };
        let wu: usize = w as usize;
        let hf: f32 = h as f32;
        let src_raw: &[f32] = image.as_raw();
        let mut dst_raw: Vec<f32> = vec![0.0; wu * h as usize * 4];
        dst_raw
            .par_chunks_exact_mut(wu * 4)
            .zip(src_raw.par_chunks_exact(wu * 4))
            .enumerate()
            .for_each(|(y, (dst_row, src_row)): (usize, (&mut [f32], &[f32]))| {
                let ny: f32 = (y as f32 + 0.5) / hf;
                let dist: f32 = ((ny - cy).abs() - half_band).max(0.0);
                let blur_t: f32 = smoothstep(0.0, trans, dist);
                let row_off: usize = y * wu;
                let dst_px: &mut [[f32; 4]] = dst_row.as_chunks_mut::<4>().0;
                let src_px: &[[f32; 4]] = src_row.as_chunks::<4>().0;
                let scaled: f32 = blur_t * 3.0;
                for (x, (dst, src)) in dst_px.iter_mut().zip(src_px.iter()).enumerate() {
                    let idx: usize = row_off + x;
                    let alpha: f32 = if src[3].is_finite() { src[3] } else { 0.0 };
                    dst[3] = alpha;
                    if alpha <= 0.0 || blur_t <= 1.0e-6 {
                        dst[0] = rp[idx];
                        dst[1] = gp[idx];
                        dst[2] = bp[idx];
                        continue;
                    }
                    let sharp: [f32; 3] = [rp[idx], gp[idx], bp[idx]];
                    for c in 0..3 {
                        let blended: f32 = if scaled <= 1.0 {
                            sharp[c] + (t1[c][idx] - sharp[c]) * scaled
                        } else if scaled <= 2.0 {
                            let f: f32 = scaled - 1.0;
                            t1[c][idx] + (t2[c][idx] - t1[c][idx]) * f
                        } else {
                            let f: f32 = (scaled - 2.0).clamp(0.0, 1.0);
                            t2[c][idx] + (t3[c][idx] - t2[c][idx]) * f
                        };
                        let boost: f32 = match &bokeh_planes {
                            Some(bp_arr) => bp_arr[c][idx] * bokeh * blur_t * 0.65,
                            None => 0.0,
                        };
                        dst[c] = finite_nonnegative(blended + boost);
                    }
                }
            });
        Rgba32FImage::from_raw(w, h, dst_raw).unwrap_or_else(|| image.clone())
    }

    /// Convert an image to monochrome using a 6-color `[Red, Yellow, Green, Cyan, Blue, Magenta]` filter mixer plus optional darkroom split toning.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear RGBA32F input image.
    /// - `[f32; 6]` - Signed per-hue luminance filter weights `[R, Y, G, C, B, M]` in `-1..=1` (`0.0` is neutral Rec.709).
    /// - `f32` - Split-tone tint hue in degrees (`0..360`, e.g. `35.0` sepia, `220.0` selenium).
    /// - `f32` - Split-tone tint saturation in `0..=1` (`0.0` pure neutral monochrome).
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Monochrome or split-toned linear RGBA32F image preserving alpha and neutral gray luminance.
    pub fn bw_channel_mixer(
        image: &Rgba32FImage,
        weights: [f32; 6],
        tint_hue: f32,
        tint_sat: f32,
    ) -> Rgba32FImage {
        let (w, h): (u32, u32) = image.dimensions();
        if w == 0 || h == 0 {
            return image.clone();
        }
        let clamped_w: [f32; 6] = weights.map(|v: f32| bounded(v, -1.0, 1.0));
        let sat: f32 = bounded(tint_sat, 0.0, 1.0);
        let hue: f32 = if tint_hue.is_finite() {
            tint_hue.rem_euclid(360.0)
        } else {
            0.0
        };
        let tint_rgb: [f32; 3] = ColorMath::hsl_to_rgb([hue, 1.0, 0.5]);
        let l2s: &[f32] = lin_to_srgb_lut();
        let src_raw: &[f32] = image.as_raw();
        let mut dst_raw: Vec<f32> = vec![0.0; src_raw.len()];
        dst_raw
            .par_chunks_mut(4096 * 4)
            .zip(src_raw.par_chunks(4096 * 4))
            .for_each(|(dst_chunk, src_chunk): (&mut [f32], &[f32])| {
                let dst_px: &mut [[f32; 4]] = dst_chunk.as_chunks_mut::<4>().0;
                let src_px: &[[f32; 4]] = src_chunk.as_chunks::<4>().0;
                for (dst, src) in dst_px.iter_mut().zip(src_px.iter()) {
                    let alpha: f32 = if src[3].is_finite() { src[3] } else { 0.0 };
                    dst[3] = alpha;
                    let r: f32 = if src[0].is_finite() {
                        src[0].clamp(0.0, 1.0e6)
                    } else {
                        0.0
                    };
                    let g: f32 = if src[1].is_finite() {
                        src[1].clamp(0.0, 1.0e6)
                    } else {
                        0.0
                    };
                    let b: f32 = if src[2].is_finite() {
                        src[2].clamp(0.0, 1.0e6)
                    } else {
                        0.0
                    };
                    if alpha <= 0.0 {
                        dst[0] = r;
                        dst[1] = g;
                        dst[2] = b;
                        continue;
                    }
                    let base_luma: f32 = luminance([r, g, b]);
                    let max_c: f32 = r.max(g).max(b);
                    let min_c: f32 = r.min(g).min(b);
                    let delta_c: f32 = max_c - min_c;
                    let chroma: f32 = if max_c > EPSILON {
                        (delta_c / max_c).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let mono: f32 = if chroma > 1.0e-4 {
                        let hue_px: f32 = ColorMath::rgb_to_hsl([r / max_c, g / max_c, b / max_c])
                            [0]
                        .rem_euclid(360.0);
                        let sector_f: f32 = hue_px / 60.0;
                        let s0: usize = (sector_f.floor() as usize) % 6;
                        let s1: usize = (s0 + 1) % 6;
                        let frac: f32 = sector_f - sector_f.floor();
                        let smooth: f32 = frac * frac * (3.0 - 2.0 * frac);
                        let wt: f32 = clamped_w[s0] * (1.0 - smooth) + clamped_w[s1] * smooth;
                        finite_nonnegative(base_luma * (1.0 + wt * chroma * 0.85).max(0.0))
                    } else {
                        finite_nonnegative(base_luma)
                    };
                    if sat > 1.0e-5 {
                        let s_m: f32 = fast_lin_to_srgb(mono, l2s);
                        let mid_w: f32 = (4.0 * s_m * (1.0 - s_m)).clamp(0.0, 1.0);
                        let k: f32 = sat * mid_w * 0.9;
                        dst[0] = finite_nonnegative(mono * (1.0 + (tint_rgb[0] - 0.5) * k));
                        dst[1] = finite_nonnegative(mono * (1.0 + (tint_rgb[1] - 0.5) * k));
                        dst[2] = finite_nonnegative(mono * (1.0 + (tint_rgb[2] - 0.5) * k));
                    } else {
                        dst[0] = mono;
                        dst[1] = mono;
                        dst[2] = mono;
                    }
                }
            });
        Rgba32FImage::from_raw(w, h, dst_raw).unwrap_or_else(|| image.clone())
    }
}
