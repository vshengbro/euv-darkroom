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
                    ) = film_stock_pointwise_core(orig, stock);
                    if stock == FilmStock::Cinestill800T {
                        let h_val: f32 = halation[row_off + x] * 0.45;
                        graded[0] += HALATION_COLOR[0] * h_val;
                        graded[1] += HALATION_COLOR[1] * h_val;
                        graded[2] += HALATION_COLOR[2] * h_val;
                    }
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

    /// Apply depth-aware polygonal aperture optical lens blur with specular highlight bokeh blooming.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear RGBA32F input image.
    /// - `Option<&[f32]>` - Optional normalized per-pixel depth map (`0..=1`, length `w * h`).
    /// - `f32` - In-focus depth plane in `0..=1`.
    /// - `u32` - Maximum bokeh blur radius in pixels (`0` returns sanitized identity).
    /// - `u32` - Aperture blade count clamped to `5..=12` (e.g. `6` for hexagonal bokeh).
    /// - `f32` - Specular highlight bloom strength in `0..=2`.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Depth-blurred linear RGBA32F image with strictly finite pixels.
    pub fn lens_blur_bokeh(
        image: &Rgba32FImage,
        depth_map: Option<&[f32]>,
        focus_depth: f32,
        max_radius: u32,
        blades: u32,
        specular_boost: f32,
    ) -> Rgba32FImage {
        let (w, h): (u32, u32) = image.dimensions();
        if w == 0 || h == 0 {
            return image.clone();
        }
        if max_radius == 0 {
            let mut clean: Rgba32FImage = image.clone();
            sanitize_image_all_nonfinite(&mut clean);
            return clean;
        }
        let wu: usize = w as usize;
        let hu: usize = h as usize;
        let n: usize = wu * hu;
        let wi: i32 = w as i32;
        let hi: i32 = h as i32;
        let r_max: u32 = max_radius.min(MAX_BOKEH_RADIUS);
        let blade_count: u32 = blades.clamp(MIN_BOKEH_BLADES, MAX_BOKEH_BLADES);
        let focus: f32 = if focus_depth.is_finite() {
            focus_depth.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let boost: f32 = if specular_boost.is_finite() {
            specular_boost.clamp(0.0, 2.0)
        } else {
            0.0
        };
        let pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..n];
        let mut src_rgb: Vec<[f32; 3]> = vec![[0.0; 3]; n];
        let mut spec_w: Vec<f32> = vec![1.0; n];
        src_rgb
            .par_iter_mut()
            .zip(spec_w.par_iter_mut())
            .zip(pixels.par_iter())
            .for_each(
                |((rgb_dst, sw_dst), px): ((&mut [f32; 3], &mut f32), &[f32; 4])| {
                    if !px[3].is_finite() || px[3] <= 0.0 {
                        *rgb_dst = [0.0; 3];
                        *sw_dst = 0.0;
                        return;
                    }
                    let r: f32 = finite_nonnegative(px[0]);
                    let g: f32 = finite_nonnegative(px[1]);
                    let b: f32 = finite_nonnegative(px[2]);
                    *rgb_dst = [r, g, b];
                    if boost > 1.0e-5 {
                        let lum: f32 = luminance([r.min(1.0e4), g.min(1.0e4), b.min(1.0e4)]);
                        let excess: f32 =
                            (lum - BOKEH_SPECULAR_THRESHOLD).clamp(0.0, BOKEH_SPECULAR_MAX_EXCESS);
                        *sw_dst = 1.0 + boost * BOKEH_SPECULAR_GAIN * excess;
                    }
                },
            );
        let valid_depth: Option<&[f32]> = depth_map.filter(|d: &&[f32]| d.len() == n);
        if valid_depth.is_none() && r_max >= BOKEH_FFT_MIN_RADIUS && wu.min(hu) >= 16 {
            let (has_non_unit_w, max_val): (bool, f32) = src_rgb
                .par_iter()
                .zip(spec_w.par_iter())
                .fold(
                    || (false, 0.0_f32),
                    |(non_unit, peak): (bool, f32), (rgb, &sw): (&[f32; 3], &f32)| {
                        let p: f32 = rgb[0].max(rgb[1]).max(rgb[2]);
                        let nu: bool = non_unit || (sw - 1.0).abs() > 1.0e-5;
                        (nu, peak.max(p))
                    },
                )
                .reduce(
                    || (false, 0.0_f32),
                    |(nu0, p0): (bool, f32), (nu1, p1): (bool, f32)| (nu0 || nu1, p0.max(p1)),
                );
            if max_val <= BOKEH_FFT_MAX_CHANNEL
                && bokeh_should_use_fft(wu, hu, r_max, has_non_unit_w)
                && let Some(fft_raw) = lens_blur_bokeh_fft(
                    pixels,
                    &src_rgb,
                    &spec_w,
                    (wu, hu),
                    (r_max, blade_count),
                    has_non_unit_w,
                )
            {
                return Rgba32FImage::from_raw(w, h, fft_raw).unwrap_or_else(|| image.clone());
            }
        }
        let mut dst_raw: Vec<f32> = vec![0.0; n * 4];
        if let Some(depth_slice) = valid_depth {
            let max_dist: f32 = focus.max(1.0 - focus).max(1.0e-3);
            let clean_depth: Vec<f32> = depth_slice
                .iter()
                .map(|&d: &f32| {
                    if d.is_finite() {
                        d.clamp(0.0, 1.0)
                    } else {
                        focus
                    }
                })
                .collect();
            let kernels: Vec<Vec<(i32, i32, f32)>> = (1..=r_max)
                .map(|r: u32| build_polygonal_bokeh_kernel(r, blade_count))
                .collect();
            dst_raw.par_chunks_exact_mut(wu * 4).enumerate().for_each(
                |(y, dst_row): (usize, &mut [f32])| {
                    let dst_px: &mut [[f32; 4]] = dst_row.as_chunks_mut::<4>().0;
                    let yi: i32 = y as i32;
                    for (x, dst) in dst_px.iter_mut().enumerate() {
                        let idx: usize = y * wu + x;
                        let alpha: f32 = sanitize_finite(pixels[idx][3]);
                        dst[3] = alpha;
                        let d_c: f32 = clean_depth[idx];
                        let coc_c: f32 = ((d_c - focus).abs() / max_dist).clamp(0.0, 1.0);
                        if alpha <= 0.0 || coc_c <= 1.0e-4 {
                            dst[0] = sanitize_finite(pixels[idx][0]);
                            dst[1] = sanitize_finite(pixels[idx][1]);
                            dst[2] = sanitize_finite(pixels[idx][2]);
                            continue;
                        }
                        let r_px: usize =
                            ((coc_c * r_max as f32).round() as usize).clamp(1, r_max as usize);
                        let xi: i32 = x as i32;
                        let mut acc: [f64; 3] = [0.0; 3];
                        let mut w_sum: f64 = 0.0;
                        for &(dx, dy, kw) in &kernels[r_px - 1] {
                            let nx: usize = (xi + dx).clamp(0, wi - 1) as usize;
                            let ny: usize = (yi + dy).clamp(0, hi - 1) as usize;
                            let ni: usize = ny * wu + nx;
                            let d_n: f32 = clean_depth[ni];
                            let coc_n: f32 = ((d_n - focus).abs() / max_dist).clamp(0.0, 1.0);
                            if (dx != 0 || dy != 0) && coc_n < 0.05 && d_n + 0.05 < d_c {
                                continue;
                            }
                            let w_eff: f64 = f64::from(kw) * f64::from(spec_w[ni]);
                            let c: [f32; 3] = src_rgb[ni];
                            acc[0] += f64::from(c[0]) * w_eff;
                            acc[1] += f64::from(c[1]) * w_eff;
                            acc[2] += f64::from(c[2]) * w_eff;
                            w_sum += w_eff;
                        }
                        if w_sum > 0.0 {
                            let inv: f64 = 1.0 / w_sum;
                            dst[0] = finite_nonnegative((acc[0] * inv) as f32);
                            dst[1] = finite_nonnegative((acc[1] * inv) as f32);
                            dst[2] = finite_nonnegative((acc[2] * inv) as f32);
                        } else {
                            dst[0] = src_rgb[idx][0];
                            dst[1] = src_rgb[idx][1];
                            dst[2] = src_rgb[idx][2];
                        }
                    }
                },
            );
        } else {
            let kernel: Vec<(i32, i32, f32)> = build_polygonal_bokeh_kernel(r_max, blade_count);
            dst_raw.par_chunks_exact_mut(wu * 4).enumerate().for_each(
                |(y, dst_row): (usize, &mut [f32])| {
                    let dst_px: &mut [[f32; 4]] = dst_row.as_chunks_mut::<4>().0;
                    let yi: i32 = y as i32;
                    for (x, dst) in dst_px.iter_mut().enumerate() {
                        let idx: usize = y * wu + x;
                        let alpha: f32 = sanitize_finite(pixels[idx][3]);
                        dst[3] = alpha;
                        if alpha <= 0.0 {
                            dst[0] = sanitize_finite(pixels[idx][0]);
                            dst[1] = sanitize_finite(pixels[idx][1]);
                            dst[2] = sanitize_finite(pixels[idx][2]);
                            continue;
                        }
                        let xi: i32 = x as i32;
                        let mut acc: [f64; 3] = [0.0; 3];
                        let mut w_sum: f64 = 0.0;
                        for &(dx, dy, kw) in &kernel {
                            let nx: usize = (xi + dx).clamp(0, wi - 1) as usize;
                            let ny: usize = (yi + dy).clamp(0, hi - 1) as usize;
                            let ni: usize = ny * wu + nx;
                            let w_eff: f64 = f64::from(kw) * f64::from(spec_w[ni]);
                            let c: [f32; 3] = src_rgb[ni];
                            acc[0] += f64::from(c[0]) * w_eff;
                            acc[1] += f64::from(c[1]) * w_eff;
                            acc[2] += f64::from(c[2]) * w_eff;
                            w_sum += w_eff;
                        }
                        let inv: f64 = 1.0 / w_sum.max(1.0e-12);
                        dst[0] = finite_nonnegative((acc[0] * inv) as f32);
                        dst[1] = finite_nonnegative((acc[1] * inv) as f32);
                        dst[2] = finite_nonnegative((acc[2] * inv) as f32);
                    }
                },
            );
        }
        Rgba32FImage::from_raw(w, h, dst_raw).unwrap_or_else(|| image.clone())
    }

    /// Apply automated edge-preserving frequency-separation portrait retouch smoothing low-frequency blotches while retaining fine skin texture and protecting non-skin regions.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear RGBA32F input image.
    /// - `u32` - Separation scale radius in pixels (`0` returns sanitized identity).
    /// - `f32` - Low-frequency retouch smoothing strength in `0..=1`.
    /// - `f32` - High-frequency pore/texture retention in `0..=1` (`1.0` keeps fine texture intact).
    /// - `f32` - Skin-tone selectivity in `0..=1` (`1.0` restricts retouching to skin hues, shielding garments/eyes).
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Retouched linear RGBA32F image with strictly finite pixels.
    pub fn frequency_separation_retouch(
        image: &Rgba32FImage,
        radius: u32,
        smoothing: f32,
        texture_preserve: f32,
        skin_protect: f32,
    ) -> Rgba32FImage {
        let (w, h): (u32, u32) = image.dimensions();
        if w == 0 || h == 0 {
            return image.clone();
        }
        let sm: f32 = if smoothing.is_finite() {
            smoothing.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if radius == 0 || sm <= 1.0e-5 {
            let mut clean: Rgba32FImage = image.clone();
            sanitize_image_all_nonfinite(&mut clean);
            return clean;
        }
        let tex: f32 = if texture_preserve.is_finite() {
            texture_preserve.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let skin_p: f32 = if skin_protect.is_finite() {
            skin_protect.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let n: usize = w as usize * h as usize;
        let src_px: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..n];
        let mut r_src: Vec<f32> = vec![0.0; n];
        let mut g_src: Vec<f32> = vec![0.0; n];
        let mut b_src: Vec<f32> = vec![0.0; n];
        let mut guide: Vec<f32> = vec![0.0; n];
        join(
            || {
                r_src
                    .par_chunks_mut(4096)
                    .zip(g_src.par_chunks_mut(4096))
                    .zip(src_px.par_chunks(4096))
                    .for_each(|((rc, gc), pc): VisiblePlanePair<'_>| {
                        for i in 0..pc.len() {
                            let px: [f32; 4] = pc[i];
                            if !px[3].is_finite() || px[3] <= 0.0 {
                                continue;
                            }
                            rc[i] = if px[0].is_finite() {
                                px[0].clamp(0.0, 1.0e6)
                            } else {
                                0.0
                            };
                            gc[i] = if px[1].is_finite() {
                                px[1].clamp(0.0, 1.0e6)
                            } else {
                                0.0
                            };
                        }
                    });
            },
            || {
                b_src
                    .par_chunks_mut(4096)
                    .zip(guide.par_chunks_mut(4096))
                    .zip(src_px.par_chunks(4096))
                    .for_each(|((bc, yc), pc): VisiblePlanePair<'_>| {
                        for i in 0..pc.len() {
                            let px: [f32; 4] = pc[i];
                            if !px[3].is_finite() || px[3] <= 0.0 {
                                continue;
                            }
                            let r: f32 = if px[0].is_finite() {
                                px[0].clamp(0.0, 1.0e6)
                            } else {
                                0.0
                            };
                            let g: f32 = if px[1].is_finite() {
                                px[1].clamp(0.0, 1.0e6)
                            } else {
                                0.0
                            };
                            let b: f32 = if px[2].is_finite() {
                                px[2].clamp(0.0, 1.0e6)
                            } else {
                                0.0
                            };
                            bc[i] = b;
                            yc[i] = luminance([r, g, b]);
                        }
                    });
            },
        );
        let r_hf: u32 = (radius / 2).clamp(1, 4);
        let r_lf: u32 = (radius + radius.div_ceil(2)).clamp(2, MAX_FREQ_SEP_RADIUS);
        let (lf_r, (lf_g, lf_b)): (Vec<f32>, (Vec<f32>, Vec<f32>)) = join(
            || guided_filter_with_guide(&r_src, &guide, w, h, r_hf, FREQ_SEP_HF_EPS),
            || {
                join(
                    || guided_filter_with_guide(&g_src, &guide, w, h, r_hf, FREQ_SEP_HF_EPS),
                    || guided_filter_with_guide(&b_src, &guide, w, h, r_hf, FREQ_SEP_HF_EPS),
                )
            },
        );
        let (sm_r, (sm_g, sm_b)): (Vec<f32>, (Vec<f32>, Vec<f32>)) = join(
            || {
                let p1: Vec<f32> =
                    guided_filter_with_guide(&lf_r, &guide, w, h, r_lf, FREQ_SEP_LF_EPS);
                guided_filter_with_guide(&p1, &guide, w, h, r_lf, FREQ_SEP_LF_EPS)
            },
            || {
                join(
                    || {
                        let p1: Vec<f32> =
                            guided_filter_with_guide(&lf_g, &guide, w, h, r_lf, FREQ_SEP_LF_EPS);
                        guided_filter_with_guide(&p1, &guide, w, h, r_lf, FREQ_SEP_LF_EPS)
                    },
                    || {
                        let p1: Vec<f32> =
                            guided_filter_with_guide(&lf_b, &guide, w, h, r_lf, FREQ_SEP_LF_EPS);
                        guided_filter_with_guide(&p1, &guide, w, h, r_lf, FREQ_SEP_LF_EPS)
                    },
                )
            },
        );
        let l2s: &[f32] = lin_to_srgb_lut();
        let mut dst_raw: Vec<f32> = vec![0.0; n * 4];
        dst_raw.par_chunks_mut(4096 * 4).enumerate().for_each(
            |(chunk_idx, dst_chunk): (usize, &mut [f32])| {
                let base: usize = chunk_idx * 4096;
                let dst_px: &mut [[f32; 4]] = dst_chunk.as_chunks_mut::<4>().0;
                for (offset, dst) in dst_px.iter_mut().enumerate() {
                    let i: usize = base + offset;
                    let alpha: f32 = sanitize_finite(src_px[i][3]);
                    dst[3] = alpha;
                    if alpha <= 0.0 {
                        dst[0] = sanitize_finite(src_px[i][0]);
                        dst[1] = sanitize_finite(src_px[i][1]);
                        dst[2] = sanitize_finite(src_px[i][2]);
                        continue;
                    }
                    let orig: [f32; 3] = [r_src[i], g_src[i], b_src[i]];
                    let mask: f32 = if skin_p > 1.0e-5 {
                        (1.0 - skin_p) + skin_p * skin_tone_weight(orig, l2s)
                    } else {
                        1.0
                    };
                    let eff_w: f32 = sm * mask;
                    let hf_gain: f32 = 1.0 - (1.0 - tex) * eff_w;
                    let out_r: f32 =
                        lf_r[i] + (sm_r[i] - lf_r[i]) * eff_w + (orig[0] - lf_r[i]) * hf_gain;
                    let out_g: f32 =
                        lf_g[i] + (sm_g[i] - lf_g[i]) * eff_w + (orig[1] - lf_g[i]) * hf_gain;
                    let out_b: f32 =
                        lf_b[i] + (sm_b[i] - lf_b[i]) * eff_w + (orig[2] - lf_b[i]) * hf_gain;
                    dst[0] = finite_nonnegative(out_r);
                    dst[1] = finite_nonnegative(out_g);
                    dst[2] = finite_nonnegative(out_b);
                }
            },
        );
        Rgba32FImage::from_raw(w, h, dst_raw).unwrap_or_else(|| image.clone())
    }

    /// Apply CaptureOne-style perceptual OKLCh skin-tone uniformity pulling uneven portrait skin hues, chroma, and lightness smoothly toward a target skin swatch while leaving non-skin colors untouched.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear RGBA32F input image.
    /// - `[f32; 3]` - Reference skin swatch in linear sRGB.
    /// - `f32` - Hue uniformity pull strength in `0..=1`.
    /// - `f32` - Chroma uniformity pull strength in `0..=1`.
    /// - `f32` - Lightness uniformity pull strength in `0..=1`.
    /// - `f32` - Hue selection tolerance half-width in degrees (`5..=60`).
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Skin-uniformized linear RGBA32F image preserving alpha and non-skin pixels with strictly finite outputs.
    pub fn uniform_skin_tones(
        image: &Rgba32FImage,
        target_rgb: [f32; 3],
        hue_uniformity: f32,
        chroma_uniformity: f32,
        lightness_uniformity: f32,
        tolerance: f32,
    ) -> Rgba32FImage {
        let (w, h): (u32, u32) = image.dimensions();
        if w == 0 || h == 0 {
            return image.clone();
        }
        let hue_u: f32 = if hue_uniformity.is_finite() {
            hue_uniformity.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let chroma_u: f32 = if chroma_uniformity.is_finite() {
            chroma_uniformity.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let luma_u: f32 = if lightness_uniformity.is_finite() {
            lightness_uniformity.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let tol: f32 = if tolerance.is_finite() {
            tolerance.clamp(SKIN_UNIFORM_MIN_TOL, SKIN_UNIFORM_MAX_TOL)
        } else {
            SKIN_UNIFORM_DEFAULT_TOL
        };
        let clean_target: [f32; 3] = [
            finite_nonnegative(target_rgb[0]).min(SKIN_UNIFORM_HDR_LIMIT),
            finite_nonnegative(target_rgb[1]).min(SKIN_UNIFORM_HDR_LIMIT),
            finite_nonnegative(target_rgb[2]).min(SKIN_UNIFORM_HDR_LIMIT),
        ];
        let target_lch: [f32; 3] = ColorMath::linear_to_oklch(clean_target);
        let inert: bool = (hue_u <= 1.0e-5 && chroma_u <= 1.0e-5 && luma_u <= 1.0e-5)
            || !target_lch[0].is_finite()
            || !target_lch[1].is_finite()
            || !target_lch[2].is_finite()
            || target_lch[0] <= 1.0e-4
            || target_lch[1] <= 1.0e-4;
        if inert {
            let mut clean: Rgba32FImage = image.clone();
            sanitize_image_all_nonfinite(&mut clean);
            return clean;
        }
        let n: usize = w as usize * h as usize;
        let src_px: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..n];
        let mut dst_raw: Vec<f32> = vec![0.0; n * 4];
        dst_raw.par_chunks_mut(4096 * 4).enumerate().for_each(
            |(chunk_idx, dst_chunk): (usize, &mut [f32])| {
                let base: usize = chunk_idx * 4096;
                let dst_px: &mut [[f32; 4]] = dst_chunk.as_chunks_mut::<4>().0;
                let len: usize = dst_px.len();
                let mut rgb_in: Vec<[f32; 3]> = vec![[0.0; 3]; len];
                let mut lch_buf: Vec<[f32; 3]> = vec![[0.0; 3]; len];
                let mut eligible: Vec<u8> = vec![0; len];
                let mut any_eligible: bool = false;
                for i in 0..len {
                    let px: [f32; 4] = src_px[base + i];
                    let alpha: f32 = sanitize_finite(px[3]);
                    let r: f32 = sanitize_finite(px[0]);
                    let g: f32 = sanitize_finite(px[1]);
                    let b: f32 = sanitize_finite(px[2]);
                    dst_px[i] = [r, g, b, alpha];
                    if alpha > 0.0
                        && r >= 0.0
                        && g >= 0.0
                        && b >= 0.0
                        && r.max(g).max(b) <= SKIN_UNIFORM_HDR_LIMIT
                    {
                        rgb_in[i] = [r, g, b];
                        eligible[i] = 1;
                        any_eligible = true;
                    }
                }
                if !any_eligible {
                    return;
                }
                ColorMath::linear_to_oklch_batch(&rgb_in, &mut lch_buf);
                let mut modified: Vec<u8> = vec![0; len];
                let mut any_modified: bool = false;
                for i in 0..len {
                    if eligible[i] == 0 {
                        continue;
                    }
                    let lch: [f32; 3] = lch_buf[i];
                    let (w_skin, dh): (f32, f32) = skin_uniform_weight(lch, target_lch, tol);
                    if w_skin <= 1.0e-6 {
                        continue;
                    }
                    let h_out: f32 = (lch[2] + dh * (hue_u * w_skin)).rem_euclid(360.0);
                    let c_out: f32 =
                        (lch[1] + (target_lch[1] - lch[1]) * (chroma_u * w_skin)).max(0.0);
                    let l_out: f32 =
                        (lch[0] + (target_lch[0] - lch[0]) * (luma_u * w_skin)).clamp(0.0, 1.0);
                    lch_buf[i] = [l_out, c_out, h_out];
                    modified[i] = 1;
                    any_modified = true;
                }
                if !any_modified {
                    return;
                }
                ColorMath::oklch_to_linear_batch(&lch_buf, &mut rgb_in);
                for i in 0..len {
                    if modified[i] != 0 {
                        let out_rgb: [f32; 3] = rgb_in[i];
                        dst_px[i][0] = finite_nonnegative(out_rgb[0]);
                        dst_px[i][1] = finite_nonnegative(out_rgb[1]);
                        dst_px[i][2] = finite_nonnegative(out_rgb[2]);
                    }
                }
            },
        );
        Rgba32FImage::from_raw(w, h, dst_raw).unwrap_or_else(|| image.clone())
    }
}
