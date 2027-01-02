use super::*;

/// Single-pass fused interactive 4K pipeline on [`Develop`].
impl Develop {
    /// Fuse global adjustments, camera calibration, parametric/point tone curves, commercial color grading, and optional 1D/3D/HDR LUT into a single zero-intermediate Rayon pass.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Scene-referred linear RGBA32F input image.
    /// - `&Adjustments` - Global and optional spatial development settings.
    /// - `&CameraCalibration` - Shadow tint and primary hue/saturation calibration.
    /// - `&ParametricCurve` - Parametric and per-channel Fritsch-Carlson tone curves.
    /// - `&ColorGrade` - Channel mixer, 8-band HSL, 3-way wheels, tone mapping, and grain.
    /// - `Option<(&CubeLut, f32)>` - Optional LUT and blend strength in `0..=1`.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Fully developed and graded linear RGBA32F image with strictly finite pixels.
    pub fn develop_and_grade_fused(
        image: &Rgba32FImage,
        adjustments: &Adjustments,
        calibration: &CameraCalibration,
        curve: &ParametricCurve,
        grade: &ColorGrade,
        lut: Option<(&CubeLut, f32)>,
    ) -> Rgba32FImage {
        let (w, h): (u32, u32) = image.dimensions();
        if w == 0 || h == 0 {
            return image.clone();
        }
        let spatial_adj: bool = adjustments_has_spatial(adjustments);
        let pre_owned: Option<Rgba32FImage> = if spatial_adj {
            Some(Self::develop(image, adjustments))
        } else {
            None
        };
        let src_img: &Rgba32FImage = pre_owned.as_ref().unwrap_or(image);
        let plan: FusedPipelinePlan =
            build_fused_plan(adjustments, !spatial_adj, calibration, curve, grade);
        let lut_ctx: FusedLutCtx<'_> = build_fused_lut_ctx(lut);
        let any_active: bool = plan.global_active
            || plan.cal_active
            || plan.curve_active
            || plan.mixer_active
            || plan.hsl_active
            || plan.wheels_active
            || plan.tone_map != ToneMapOperator::None
            || plan.grain_amt > 0.0
            || lut_ctx.active;
        if !any_active {
            let mut clean: Rgba32FImage = src_img.clone();
            clean
                .as_mut()
                .par_chunks_mut(4096 * 4)
                .for_each(|chunk: &mut [f32]| {
                    for px in chunk.as_chunks_mut::<4>().0 {
                        px[0] = sanitize_finite(px[0]);
                        px[1] = sanitize_finite(px[1]);
                        px[2] = sanitize_finite(px[2]);
                        px[3] = sanitize_finite(px[3]);
                    }
                });
            return clean;
        }
        let l2s: &[f32] = lin_to_srgb_lut();
        let s2l: &[f32] = srgb_to_lin_lut();
        let wu: usize = w as usize;
        let pixel_count: usize = wu * h as usize;
        let src_raw: &[f32] = src_img.as_raw();
        let mut dst_raw: Vec<f32> = vec![0.0; src_raw.len()];
        if pixel_count >= BAKED_LUT_MIN_PIXELS && plan.grain_amt <= 0.0 {
            let baked: Vec<[f32; 4]> = bake_fused_lut_33(&plan, &lut_ctx, l2s, s2l);
            let table: &[[f32; 4]] = baked.as_slice();
            dst_raw
                .par_chunks_mut(4096 * 4)
                .zip(src_raw.par_chunks(4096 * 4))
                .for_each(|(dst_chunk, src_chunk): (&mut [f32], &[f32])| {
                    run_fused_baked_chunk(dst_chunk, src_chunk, table, &plan, &lut_ctx, l2s, s2l);
                });
            return Rgba32FImage::from_raw(w, h, dst_raw).unwrap_or_else(|| image.clone());
        }
        dst_raw
            .par_chunks_exact_mut(wu * 4)
            .zip(src_raw.par_chunks_exact(wu * 4))
            .enumerate()
            .for_each(|(y, (dst_row, src_row)): (usize, (&mut [f32], &[f32]))| {
                let fy: f32 = y as f32;
                let dst_px: &mut [[f32; 4]] = dst_row.as_chunks_mut::<4>().0;
                let src_px: &[[f32; 4]] = src_row.as_chunks::<4>().0;
                for (x, (dst, src)) in dst_px.iter_mut().zip(src_px.iter()).enumerate() {
                    let alpha: f32 = sanitize_finite(src[3]);
                    let clean_rgb: [f32; 3] = [
                        sanitize_finite(src[0]),
                        sanitize_finite(src[1]),
                        sanitize_finite(src[2]),
                    ];
                    let mut rgb: [f32; 3] = if plan.grain_amt > 0.0 {
                        let no_lut: FusedLutCtx<'_> = FusedLutCtx {
                            active: false,
                            ..lut_ctx
                        };
                        let mut graded: [f32; 3] =
                            eval_fused_pixel_exact(clean_rgb, alpha, &plan, &no_lut, l2s, s2l);
                        let sample: f32 = organic_film_grain(
                            x as f32,
                            fy,
                            plan.grain_size,
                            plan.grain_rough,
                            plan.grain_seed,
                        );
                        let lum: f32 = luminance(graded).max(0.0);
                        let s_lum: f32 = fast_lin_to_srgb(lum, l2s);
                        let bell: f32 = (4.0 * s_lum * (1.0 - s_lum)).clamp(0.0, 1.0);
                        let delta: f32 = sample * plan.grain_amt * 0.08 * bell.powf(0.85);
                        graded[0] = (graded[0] + delta).max(0.0);
                        graded[1] = (graded[1] + delta).max(0.0);
                        graded[2] = (graded[2] + delta).max(0.0);
                        if lut_ctx.active {
                            eval_fused_lut_stage(graded, &lut_ctx, l2s, s2l)
                        } else {
                            graded
                        }
                    } else {
                        eval_fused_pixel_exact(clean_rgb, alpha, &plan, &lut_ctx, l2s, s2l)
                    };
                    rgb[0] = sanitize_finite(rgb[0]);
                    rgb[1] = sanitize_finite(rgb[1]);
                    rgb[2] = sanitize_finite(rgb[2]);
                    dst[0] = rgb[0];
                    dst[1] = rgb[1];
                    dst[2] = rgb[2];
                    dst[3] = alpha;
                }
            });
        Rgba32FImage::from_raw(w, h, dst_raw).unwrap_or_else(|| image.clone())
    }

    /// Bake global adjustments, camera calibration, tone curves, commercial color grading, and optional pointwise analog film emulation into a reusable 3D [`CubeLut`].
    ///
    /// # Arguments
    ///
    /// - `&Adjustments` - Global development settings (spatial operators and film grain are excluded from 3D LUTs).
    /// - `&CameraCalibration` - Shadow tint and primary hue/saturation calibration.
    /// - `&ParametricCurve` - Parametric and per-channel Fritsch-Carlson tone curves.
    /// - `&ColorGrade` - Channel mixer, 8-band HSL, 3-way wheels, and filmic tone mapping.
    /// - `Option<(FilmStock, f32)>` - Optional analog film stock color profile and blend strength in `0..=1`.
    /// - `usize` - 3D LUT lattice edge size (`2..=65`, typically `17`, `33`, or `65`).
    ///
    /// # Returns
    ///
    /// - `Result<CubeLut, String>` - Baked unit-domain sRGB 3D lookup table or size validation error.
    pub fn bake_lut_3d(
        adjustments: &Adjustments,
        calibration: &CameraCalibration,
        curve: &ParametricCurve,
        grade: &ColorGrade,
        film_stock: Option<(FilmStock, f32)>,
        size: usize,
    ) -> Result<CubeLut, String> {
        if !(MIN_LUT_SIZE..=MAX_LUT_SIZE).contains(&size) {
            return build_baked_3d_lut(size, Vec::new());
        }
        let plan: FusedPipelinePlan =
            build_fused_plan(adjustments, true, calibration, curve, grade);
        let no_lut: FusedLutCtx<'_> = build_fused_lut_ctx(None);
        let l2s: &[f32] = lin_to_srgb_lut();
        let s2l: &[f32] = srgb_to_lin_lut();
        let film_opt: Option<(FilmStock, f32)> = match film_stock {
            Some((stock, strength)) => {
                let amt: f32 = if strength.is_finite() {
                    strength.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                if amt > 1.0e-5 {
                    Some((stock, amt))
                } else {
                    None
                }
            }
            None => None,
        };
        let inv_last: f32 = 1.0 / (size - 1) as f32;
        let lin_axis: Vec<f32> = (0..size)
            .map(|i: usize| ColorMath::srgb_to_linear(i as f32 * inv_last))
            .collect();
        let n2: usize = size * size;
        let mut table: Vec<[f32; 3]> = vec![[0.0; 3]; size * n2];
        table.par_chunks_exact_mut(n2).enumerate().for_each(
            |(bi, plane): (usize, &mut [[f32; 3]])| {
                let b_lin: f32 = lin_axis[bi];
                for gi in 0..size {
                    let g_lin: f32 = lin_axis[gi];
                    let row: &mut [[f32; 3]] = &mut plane[gi * size..(gi + 1) * size];
                    for (ri, slot) in row.iter_mut().enumerate() {
                        let mut lin_out: [f32; 3] = eval_fused_pixel_exact(
                            [lin_axis[ri], g_lin, b_lin],
                            1.0,
                            &plan,
                            &no_lut,
                            l2s,
                            s2l,
                        );
                        if let Some((stock, amt)) = film_opt {
                            lin_out = apply_film_stock_pointwise(lin_out, stock, amt);
                        }
                        *slot = [
                            ColorMath::linear_to_srgb(
                                finite_nonnegative(lin_out[0]).clamp(0.0, 1.0),
                            ),
                            ColorMath::linear_to_srgb(
                                finite_nonnegative(lin_out[1]).clamp(0.0, 1.0),
                            ),
                            ColorMath::linear_to_srgb(
                                finite_nonnegative(lin_out[2]).clamp(0.0, 1.0),
                            ),
                        ];
                    }
                }
            },
        );
        build_baked_3d_lut(size, table)
    }
}
