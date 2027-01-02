use super::*;

/// Broadcast display diagnostics and color-managed soft-proofing extensions on [`Develop`].
impl Develop {
    /// Render a cinema/broadcast False Color IRE exposure diagnostic map preserving alpha and transparent pixels.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Scene-referred linear RGBA32F image.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - False-color IRE diagnostic overlay image.
    pub fn render_false_color_ire(image: &Rgba32FImage) -> Rgba32FImage {
        let mut out: Rgba32FImage = image.clone();
        if image.width() == 0 || image.height() == 0 {
            return out;
        }
        out.as_mut()
            .par_chunks_mut(4096 * 4)
            .for_each(|chunk: &mut [f32]| {
                for px in chunk.as_chunks_mut::<4>().0 {
                    if px[3] <= 0.0 {
                        sanitize_rgb_nonfinite(px);
                        continue;
                    }
                    let fc: [f32; 3] = false_color_ire_pixel([px[0], px[1], px[2]]);
                    px[0] = fc[0];
                    px[1] = fc[1];
                    px[2] = fc[2];
                }
            });
        out
    }

    /// Overlay 45-degree broadcast zebra stripes onto pixels meeting or exceeding `threshold_ire`.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Scene-referred linear RGBA32F image.
    /// - `f32` - Luminance trigger threshold in IRE (`1..=109`, e.g. `70.0` or `95.0`).
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Image with diagonal zebra stripes over hot regions and untouched below-threshold pixels.
    pub fn render_zebra(image: &Rgba32FImage, threshold_ire: f32) -> Rgba32FImage {
        let mut out: Rgba32FImage = image.clone();
        let (w, h): (u32, u32) = image.dimensions();
        if w == 0 || h == 0 {
            return out;
        }
        let thr_ire: f32 = if threshold_ire.is_finite() {
            threshold_ire.clamp(1.0, 109.0)
        } else {
            95.0
        };
        let thr_norm: f32 = thr_ire * 0.01;
        let wu: usize = w as usize;
        out.as_mut()
            .par_chunks_exact_mut(wu * 4)
            .enumerate()
            .for_each(|(y, row): (usize, &mut [f32])| {
                for x in 0..wu {
                    let base: usize = x * 4;
                    if row[base + 3] <= 0.0 {
                        sanitize_rgb_nonfinite(&mut row[base..base + 4]);
                        continue;
                    }
                    let r: f32 = row[base];
                    let g: f32 = row[base + 1];
                    let b: f32 = row[base + 2];
                    let non_finite: bool = !r.is_finite() || !g.is_finite() || !b.is_finite();
                    let luma: f32 = ColorMath::luminance([r.max(0.0), g.max(0.0), b.max(0.0)]);
                    let srgb_ire: f32 = if luma >= 1.0 {
                        1.0 + (luma - 1.0).min(0.2)
                    } else {
                        ColorMath::linear_to_srgb(luma.clamp(0.0, 1.0))
                    };
                    let peak: f32 = r.max(g).max(b);
                    let trigger: bool =
                        non_finite || srgb_ire >= thr_norm || (thr_norm >= 1.0 && peak >= 1.0);
                    if trigger {
                        let stripe: [f32; 3] = if ((x + y) / ZEBRA_STRIPE_WIDTH).is_multiple_of(2) {
                            ZEBRA_LIGHT
                        } else {
                            ZEBRA_DARK
                        };
                        row[base] = stripe[0];
                        row[base + 1] = stripe[1];
                        row[base + 2] = stripe[2];
                    }
                }
            });
        out
    }

    /// Highlight high-frequency in-focus edges with a colored focus-peaking overlay.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Scene-referred linear RGBA32F image.
    /// - `f32` - Sensitivity threshold in `0.01..=1.0` (lower highlights finer edges).
    /// - `[f32; 3]` - Linear RGB overlay highlight color (e.g. `[1.0, 0.05, 0.05]`).
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Image with crisp focus-peaking highlights over sharp edges.
    pub fn render_focus_peaking(
        image: &Rgba32FImage,
        threshold: f32,
        overlay_rgb: [f32; 3],
    ) -> Rgba32FImage {
        let (w, h): (u32, u32) = image.dimensions();
        let mut out: Rgba32FImage = image.clone();
        if w < 3 || h < 3 {
            for px in out.as_mut().as_chunks_mut::<4>().0 {
                for ch in px.iter_mut().take(3) {
                    if !ch.is_finite() {
                        *ch = 0.0;
                    }
                }
            }
            return out;
        }
        let wu: usize = w as usize;
        let hu: usize = h as usize;
        let thr: f32 = if threshold.is_finite() {
            threshold.clamp(0.01, 1.0) * 0.45
        } else {
            0.15
        };
        let srgb_luma: Vec<f32> = image
            .as_raw()
            .par_chunks_exact(4)
            .map(|px: &[f32]| {
                if px[3] <= 0.0 || !px[0].is_finite() || !px[1].is_finite() || !px[2].is_finite() {
                    0.0
                } else {
                    let lum: f32 =
                        ColorMath::luminance([px[0].max(0.0), px[1].max(0.0), px[2].max(0.0)]);
                    ColorMath::linear_to_srgb(lum.clamp(0.0, 1.0))
                }
            })
            .collect();
        out.as_mut()
            .par_chunks_exact_mut(wu * 4)
            .enumerate()
            .for_each(|(y, row): (usize, &mut [f32])| {
                let ym: usize = y.saturating_sub(1) * wu;
                let y0: usize = y * wu;
                let yp: usize = (y + 1).min(hu - 1) * wu;
                for x in 0..wu {
                    let base: usize = x * 4;
                    if row[base + 3] <= 0.0 {
                        sanitize_rgb_nonfinite(&mut row[base..base + 4]);
                        continue;
                    }
                    let r: f32 = if row[base].is_finite() {
                        row[base]
                    } else {
                        0.0
                    };
                    let g: f32 = if row[base + 1].is_finite() {
                        row[base + 1]
                    } else {
                        0.0
                    };
                    let b: f32 = if row[base + 2].is_finite() {
                        row[base + 2]
                    } else {
                        0.0
                    };
                    let xm: usize = x.saturating_sub(1);
                    let xp: usize = (x + 1).min(wu - 1);
                    let gx: f32 =
                        (srgb_luma[ym + xp] + 2.0 * srgb_luma[y0 + xp] + srgb_luma[yp + xp])
                            - (srgb_luma[ym + xm] + 2.0 * srgb_luma[y0 + xm] + srgb_luma[yp + xm]);
                    let gy: f32 =
                        (srgb_luma[yp + xm] + 2.0 * srgb_luma[yp + x] + srgb_luma[yp + xp])
                            - (srgb_luma[ym + xm] + 2.0 * srgb_luma[ym + x] + srgb_luma[ym + xp]);
                    let mag: f32 = (gx * gx + gy * gy).sqrt() * 0.25;
                    if mag > thr {
                        let blend: f32 = ((mag - thr) / thr).clamp(0.0, 1.0);
                        row[base] = r + (overlay_rgb[0] - r) * blend;
                        row[base + 1] = g + (overlay_rgb[1] - g) * blend;
                        row[base + 2] = b + (overlay_rgb[2] - b) * blend;
                    } else {
                        row[base] = r;
                        row[base + 1] = g;
                        row[base + 2] = b;
                    }
                }
            });
        out
    }

    /// Highlight pixels whose colors fall outside the `[0, 1]^3` cube of `target_space`.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear RGBA32F image encoded in `source_space`.
    /// - `WorkingColorSpace` - Color space of the input image.
    /// - `WorkingColorSpace` - Target output/display gamut to validate against.
    /// - `[f32; 3]` - Warning overlay RGB color painted onto out-of-gamut pixels.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Gamut-warning diagnostic image preserving alpha and in-gamut pixels.
    pub fn render_gamut_warning(
        image: &Rgba32FImage,
        source_space: WorkingColorSpace,
        target_space: WorkingColorSpace,
        overlay_rgb: [f32; 3],
    ) -> Rgba32FImage {
        let mut out: Rgba32FImage = image.clone();
        if image.width() == 0 || image.height() == 0 {
            return out;
        }
        out.as_mut()
            .par_chunks_mut(4096 * 4)
            .for_each(|chunk: &mut [f32]| {
                for px in chunk.as_chunks_mut::<4>().0 {
                    if px[3] <= 0.0 {
                        sanitize_rgb_nonfinite(px);
                        continue;
                    }
                    let rgb: [f32; 3] = [px[0], px[1], px[2]];
                    let target: [f32; 3] = if source_space == target_space {
                        rgb
                    } else {
                        target_space.from_linear_srgb(source_space.to_linear_srgb(rgb))
                    };
                    let out_of_gamut: bool = target.iter().any(|&c: &f32| {
                        !c.is_finite() || c < -GAMUT_TOLERANCE || c > 1.0 + GAMUT_TOLERANCE
                    });
                    if out_of_gamut {
                        px[0] = overlay_rgb[0];
                        px[1] = overlay_rgb[1];
                        px[2] = overlay_rgb[2];
                    }
                }
            });
        out
    }

    /// Simulate rendering in `target_space` with optional matte/print black-point lift and convert back into `source_space`.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear RGBA32F image encoded in `source_space`.
    /// - `WorkingColorSpace` - Working color space of the input and returned preview.
    /// - `WorkingColorSpace` - Simulated target display or print gamut.
    /// - `f32` - Simulated paper black-point lift in `0.0..=0.15` (`0.0` performs pure gamut clipping).
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Soft-proofed linear RGBA32F image in `source_space` preserving alpha.
    pub fn soft_proof(
        image: &Rgba32FImage,
        source_space: WorkingColorSpace,
        target_space: WorkingColorSpace,
        black_point_lift: f32,
    ) -> Rgba32FImage {
        let mut out: Rgba32FImage = image.clone();
        if image.width() == 0 || image.height() == 0 {
            return out;
        }
        let lift: f32 = if black_point_lift.is_finite() {
            black_point_lift.clamp(0.0, 0.15)
        } else {
            0.0
        };
        let white_ceil: f32 = 1.0 - lift * 0.5;
        let span: f32 = (white_ceil - lift).max(0.1);
        out.as_mut()
            .par_chunks_mut(4096 * 4)
            .for_each(|chunk: &mut [f32]| {
                for px in chunk.as_chunks_mut::<4>().0 {
                    if px[3] <= 0.0 {
                        sanitize_rgb_nonfinite(px);
                        continue;
                    }
                    let src: [f32; 3] = [
                        if px[0].is_finite() { px[0] } else { 0.0 },
                        if px[1].is_finite() { px[1] } else { 0.0 },
                        if px[2].is_finite() { px[2] } else { 0.0 },
                    ];
                    let target: [f32; 3] = if source_space == target_space {
                        src
                    } else {
                        target_space.from_linear_srgb(source_space.to_linear_srgb(src))
                    };
                    let mut clamped: [f32; 3] = [
                        target[0].clamp(0.0, 1.0),
                        target[1].clamp(0.0, 1.0),
                        target[2].clamp(0.0, 1.0),
                    ];
                    if lift > 0.0 {
                        for c in &mut clamped {
                            *c = lift + *c * span;
                        }
                    }
                    let back: [f32; 3] = if source_space == target_space {
                        clamped
                    } else {
                        source_space.from_linear_srgb(target_space.to_linear_srgb(clamped))
                    };
                    px[0] = back[0];
                    px[1] = back[1];
                    px[2] = back[2];
                }
            });
        out
    }
}
