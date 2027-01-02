use super::*;

/// Check whether an [`Adjustments`] bundle activates any spatial neighborhood or hot-pixel operator.
///
/// # Arguments
///
/// - `&Adjustments` - Active creative adjustments.
///
/// # Returns
///
/// - `bool` - `true` when any spatial filter or hot-pixel repair is non-zero.
pub(crate) fn adjustments_has_spatial(settings: &Adjustments) -> bool {
    settings.get_hot_pixel() > 0.0
        || settings.get_texture() != 0.0
        || settings.get_clarity() != 0.0
        || settings.get_dehaze() != 0.0
        || settings.get_denoise() != 0.0
        || settings.get_chroma_noise() != 0.0
        || settings.get_sharpen() != 0.0
        || settings.get_vignette() != 0.0
        || settings.get_gradient() != 0.0
}

/// Build the hoisted per-image execution plan for [`Develop::develop_and_grade_fused`].
///
/// # Arguments
///
/// - `&Adjustments` - Creative development settings.
/// - `bool` - Whether global pixel adjustments should execute inside the fused pass.
/// - `&CameraCalibration` - Camera primary calibration settings.
/// - `&ParametricCurve` - Parametric and point tone curves.
/// - `&ColorGrade` - Color grading specification.
///
/// # Returns
///
/// - `FusedPipelinePlan` - Hoisted per-image constants and lookup tables.
pub(crate) fn build_fused_plan(
    adjustments: &Adjustments,
    include_global: bool,
    calibration: &CameraCalibration,
    curve: &ParametricCurve,
    grade: &ColorGrade,
) -> FusedPipelinePlan {
    let global_active: bool = include_global && !grade_is_neutral(adjustments);
    let global: GlobalDevelopParams = build_global_params(adjustments);
    let cal_active: bool = !calibration.is_neutral();
    let cal_mat: [[f32; 3]; 3] = if cal_active {
        calibration.primary_matrix()
    } else {
        [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
    };
    let cal_sh_tint: f32 = bounded(calibration.get_shadow_tint(), MIN_SIGNED, MAX_SIGNED);
    let curve_active: bool = !curve.is_identity();
    let curve_uniform: bool = curve.get_red_curve().is_identity()
        && curve.get_green_curve().is_identity()
        && curve.get_blue_curve().is_identity();
    let (curve_luts, curve_tops, curve_slopes): ([Vec<f32>; 3], [f32; 3], [f32; 3]) =
        if curve_active {
            build_curve_tables(curve)
        } else {
            ([Vec::new(), Vec::new(), Vec::new()], [1.0; 3], [1.0; 3])
        };
    let mixer: ChannelMixer = grade.get_mixer();
    let mixer_r: [f32; 3] = mixer.get_red();
    let mixer_g: [f32; 3] = mixer.get_green();
    let mixer_b: [f32; 3] = mixer.get_blue();
    let mixer_mono: bool = mixer.get_monochrome();
    let mixer_active: bool = mixer_mono
        || mixer_r != [1.0, 0.0, 0.0]
        || mixer_g != [0.0, 1.0, 0.0]
        || mixer_b != [0.0, 0.0, 1.0];
    let hsl: HslMixer = grade.get_hsl();
    let hsl_hues: [f32; 8] = hsl.get_hue();
    let hsl_sats: [f32; 8] = hsl.get_saturation();
    let hsl_lums: [f32; 8] = hsl.get_luminance();
    let has_hsl_h: bool = hsl_hues.iter().any(|&v: &f32| v.abs() > 1.0e-5);
    let has_hsl_s: bool = hsl_sats.iter().any(|&v: &f32| v.abs() > 1.0e-5);
    let has_hsl_l: bool = hsl_lums.iter().any(|&v: &f32| v.abs() > 1.0e-5);
    let hsl_active: bool = [has_hsl_h, has_hsl_s, has_hsl_l].contains(&true);
    let wheels: ColorWheels = grade.get_wheels();
    let sh: ColorWheel = wheels.get_shadows();
    let mid: ColorWheel = wheels.get_midtones();
    let hi: ColorWheel = wheels.get_highlights();
    let wheels_active: bool = sh.get_saturation() > 0.0
        || sh.get_luminance().abs() > 1.0e-5
        || mid.get_saturation() > 0.0
        || mid.get_luminance().abs() > 1.0e-5
        || hi.get_saturation() > 0.0
        || hi.get_luminance().abs() > 1.0e-5;
    let wheel_pivot: f32 = (0.5 - bounded(wheels.get_balance(), -1.0, 1.0) * 0.35).clamp(0.1, 0.9);
    let wheel_exp: f32 = 1.0 + (1.0 - bounded(wheels.get_blending(), 0.0, 1.0)) * 2.0;
    let mut wheel_tint_scale: [[f32; 3]; 3] = [[0.0; 3]; 3];
    let mut wheel_lum_scale: [f32; 3] = [0.0; 3];
    for (idx, wheel) in [sh, mid, hi].iter().enumerate() {
        let sat: f32 = bounded(wheel.get_saturation(), 0.0, 1.0);
        if sat > 0.0 {
            let hue: f32 = if wheel.get_hue_deg().is_finite() {
                wheel.get_hue_deg()
            } else {
                0.0
            };
            let tint: [f32; 3] = ColorMath::hsl_to_rgb([hue, 1.0, 0.5]);
            wheel_tint_scale[idx] = [
                (tint[0] - 0.5) * sat * 0.45,
                (tint[1] - 0.5) * sat * 0.45,
                (tint[2] - 0.5) * sat * 0.45,
            ];
        }
        wheel_lum_scale[idx] = bounded(wheel.get_luminance(), -1.0, 1.0) * 0.6;
    }
    let grain: FilmGrain = grade.get_grain();
    let grain_amt: f32 = bounded(grain.get_amount(), 0.0, 1.0);
    let grain_size: f32 = bounded(grain.get_size(), 1.0, 8.0).max(1.0);
    let grain_rough: f32 = bounded(grain.get_roughness(), 0.0, 1.0);
    FusedPipelinePlan {
        global_active,
        global,
        cal_active,
        cal_mat,
        cal_sh_tint,
        curve_active,
        curve_uniform,
        curve_luts,
        curve_tops,
        curve_slopes,
        mixer_active,
        mixer_mono,
        mixer_r,
        mixer_g,
        mixer_b,
        hsl_active,
        hsl_hues,
        hsl_sats,
        hsl_lums,
        wheels_active,
        wheel_pivot,
        wheel_exp,
        wheel_tint_scale,
        wheel_lum_scale,
        tone_map: grade.get_tone_map(),
        grain_amt,
        grain_size,
        grain_rough,
        grain_seed: grain.get_seed(),
    }
}

/// Build the borrowed LUT execution context from an optional `(&CubeLut, f32)` argument.
///
/// # Arguments
///
/// - `Option<(&'a CubeLut, f32)>` - Optional LUT reference and requested blend strength.
///
/// # Returns
///
/// - `FusedLutCtx<'a>` - Hoisted LUT slices and domain multipliers.
pub(crate) fn build_fused_lut_ctx<'a>(lut: Option<(&'a CubeLut, f32)>) -> FusedLutCtx<'a> {
    let (lut_ref, amount): (Option<&'a CubeLut>, f32) = match lut {
        Some((l, s)) => {
            let a: f32 = if s.is_finite() {
                s.clamp(0.0, 1.0)
            } else {
                0.0
            };
            if a > 0.0 { (Some(l), a) } else { (None, 0.0) }
        }
        None => (None, 0.0),
    };
    let Some(l) = lut_ref else {
        return FusedLutCtx {
            active: false,
            is_hdr: false,
            is_unit_3d: false,
            is_1d: false,
            full_strength: false,
            amount: 0.0,
            dmin: [0.0; 3],
            inv_span: [1.0; 3],
            size: 0,
            table: &[],
            shaper: &[],
        };
    };
    let is_hdr: bool = l.is_hdr_domain();
    let dmin: [f32; 3] = l.get_domain_min();
    let dmax: [f32; 3] = l.get_domain_max();
    let inv_span: [f32; 3] = [
        1.0 / (dmax[0] - dmin[0]).max(1.0e-6),
        1.0 / (dmax[1] - dmin[1]).max(1.0e-6),
        1.0 / (dmax[2] - dmin[2]).max(1.0e-6),
    ];
    let shaper: &'a [[f32; 3]] = l.get_shaper_1d().as_slice();
    let is_1d: bool = l.get_is_1d();
    let is_unit_3d: bool =
        !is_hdr && dmin == [0.0; 3] && dmax == [1.0; 3] && shaper.len() < 2 && !is_1d;
    FusedLutCtx {
        active: true,
        is_hdr,
        is_unit_3d,
        is_1d,
        full_strength: (amount - 1.0).abs() <= 1.0e-6,
        amount,
        dmin,
        inv_span,
        size: l.get_size(),
        table: l.get_table().as_slice(),
        shaper,
    }
}

/// Evaluate fast L1-LUT-accelerated 8-band HSL mixer on one linear RGB pixel.
///
/// # Arguments
///
/// - `[f32; 3]` - Input linear RGB.
/// - `&FusedPipelinePlan` - Precomputed HSL band deltas.
/// - `&[f32]` - Pre-fetched linear-to-sRGB 4K LUT.
/// - `&[f32]` - Pre-fetched sRGB-to-linear 4K LUT.
///
/// # Returns
///
/// - `[f32; 3]` - HSL-graded linear RGB.
pub(crate) fn fused_hsl_pixel(
    rgb: [f32; 3],
    plan: &FusedPipelinePlan,
    l2s: &[f32],
    s2l: &[f32],
) -> [f32; 3] {
    let scale: f32 = rgb[0].max(rgb[1]).max(rgb[2]).max(1.0);
    let inv_s: f32 = 1.0 / scale;
    let srgb: [f32; 3] = [
        fast_lin_to_srgb(rgb[0] * inv_s, l2s),
        fast_lin_to_srgb(rgb[1] * inv_s, l2s),
        fast_lin_to_srgb(rgb[2] * inv_s, l2s),
    ];
    let [h, s, l]: [f32; 3] = ColorMath::rgb_to_hsl(srgb);
    if s <= 1.0e-4 {
        return rgb;
    }
    let hr: f32 = h.rem_euclid(360.0);
    let mut i0: usize = 7;
    let mut i1: usize = 0;
    let mut t: f32 = 0.0;
    for (i, &c0) in HSL_BAND_CENTERS.iter().enumerate() {
        let next_idx: usize = (i + 1) % 8;
        let c1: f32 = if next_idx == 0 {
            360.0
        } else {
            HSL_BAND_CENTERS[next_idx]
        };
        if hr >= c0 && hr <= c1 {
            let lin: f32 = ((hr - c0) / (c1 - c0).max(1.0e-5)).clamp(0.0, 1.0);
            t = lin * lin * (3.0 - 2.0 * lin);
            i0 = i;
            i1 = next_idx;
            break;
        }
    }
    let w0: f32 = 1.0 - t;
    let dh: f32 = plan.hsl_hues[i0] * w0 + plan.hsl_hues[i1] * t;
    let ds: f32 = (plan.hsl_sats[i0] * w0 + plan.hsl_sats[i1] * t).clamp(-1.0, 1.0);
    let dl: f32 = (plan.hsl_lums[i0] * w0 + plan.hsl_lums[i1] * t).clamp(-1.0, 1.0);
    let nh: f32 = (h + dh.clamp(-60.0, 60.0)).rem_euclid(360.0);
    let ns: f32 = if ds >= 0.0 {
        s + (1.0 - s) * ds
    } else {
        s * (1.0 + ds)
    }
    .clamp(0.0, 1.0);
    let nl: f32 = (l + dl * 0.35 * s).clamp(0.0, 1.0);
    let out_srgb: [f32; 3] = ColorMath::hsl_to_rgb([nh, ns, nl]);
    [
        fast_srgb_to_lin(out_srgb[0], s2l) * scale,
        fast_srgb_to_lin(out_srgb[1], s2l) * scale,
        fast_srgb_to_lin(out_srgb[2], s2l) * scale,
    ]
}

/// Evaluate hoisted 3-way color wheels using fast sRGB LUT and branchless `fast_exp2_clamped`.
///
/// # Arguments
///
/// - `[f32; 3]` - Input linear RGB.
/// - `&FusedPipelinePlan` - Precomputed wheel tint vectors and luminance gains.
/// - `&[f32]` - Pre-fetched linear-to-sRGB 4K LUT.
///
/// # Returns
///
/// - `[f32; 3]` - Wheel-graded linear RGB.
pub(crate) fn fused_wheels_pixel(
    mut rgb: [f32; 3],
    plan: &FusedPipelinePlan,
    l2s: &[f32],
) -> [f32; 3] {
    let luma_srgb: f32 = fast_lin_to_srgb(
        luminance([
            rgb[0].clamp(0.0, 1.0e30),
            rgb[1].clamp(0.0, 1.0e30),
            rgb[2].clamp(0.0, 1.0e30),
        ]),
        l2s,
    );
    let pivot: f32 = plan.wheel_pivot;
    let w_sh: f32 = (1.0 - (luma_srgb / pivot).clamp(0.0, 1.0)).powf(plan.wheel_exp);
    let w_hi: f32 = ((luma_srgb - pivot) / (1.0 - pivot))
        .clamp(0.0, 1.0)
        .powf(plan.wheel_exp);
    let w_mid: f32 = (1.0 - w_sh - w_hi).max(0.0);
    let weights: [f32; 3] = [w_sh, w_mid, w_hi];
    let mut exp_ch: [f32; 3] = [0.0; 3];
    for i in 0..3 {
        let wt: f32 = weights[i];
        if wt <= 1.0e-5 {
            continue;
        }
        let lum_shift: f32 = plan.wheel_lum_scale[i] * wt;
        exp_ch[0] += plan.wheel_tint_scale[i][0] * wt + lum_shift;
        exp_ch[1] += plan.wheel_tint_scale[i][1] * wt + lum_shift;
        exp_ch[2] += plan.wheel_tint_scale[i][2] * wt + lum_shift;
    }
    rgb[0] = finite_nonnegative(rgb[0] * fast_exp2_clamped(exp_ch[0]));
    rgb[1] = finite_nonnegative(rgb[1] * fast_exp2_clamped(exp_ch[1]));
    rgb[2] = finite_nonnegative(rgb[2] * fast_exp2_clamped(exp_ch[2]));
    rgb
}

/// Evaluate the exact pointwise fused pipeline (all stages except spatial film grain) on one finite pixel.
///
/// # Arguments
///
/// - `[f32; 3]` - Finite input linear RGB triplet.
/// - `f32` - Finite pixel alpha (`> 0.0` runs global/calibration/curve stages).
/// - `&FusedPipelinePlan` - Hoisted per-image execution plan.
/// - `&FusedLutCtx<'_>` - Hoisted optional LUT context.
/// - `&[f32]` - Pre-fetched 4097-entry linear-to-sRGB LUT slice.
/// - `&[f32]` - Pre-fetched 4097-entry sRGB-to-linear LUT slice.
///
/// # Returns
///
/// - `[f32; 3]` - Developed and graded linear RGB triplet.
pub(crate) fn eval_fused_pixel_exact(
    mut rgb: [f32; 3],
    alpha: f32,
    plan: &FusedPipelinePlan,
    lut_ctx: &FusedLutCtx<'_>,
    l2s: &[f32],
    s2l: &[f32],
) -> [f32; 3] {
    if alpha > 0.0 {
        if plan.global_active {
            let tmp: [f32; 4] = [rgb[0], rgb[1], rgb[2], alpha];
            let mut out_tmp: [f32; 4] = [0.0; 4];
            develop_global_pixel_into(&tmp, &mut out_tmp, &plan.global);
            rgb = [out_tmp[0], out_tmp[1], out_tmp[2]];
        }
        if plan.cal_active {
            let r0: f32 = finite_nonnegative(rgb[0]).min(1.0e12);
            let g0: f32 = finite_nonnegative(rgb[1]).min(1.0e12);
            let b0: f32 = finite_nonnegative(rgb[2]).min(1.0e12);
            let m: [[f32; 3]; 3] = plan.cal_mat;
            rgb = [
                finite_nonnegative(m[0][0] * r0 + m[0][1] * g0 + m[0][2] * b0),
                finite_nonnegative(m[1][0] * r0 + m[1][1] * g0 + m[1][2] * b0),
                finite_nonnegative(m[2][0] * r0 + m[2][1] * g0 + m[2][2] * b0),
            ];
            if plan.cal_sh_tint.abs() > 1.0e-6 {
                let lum: f32 = luminance(rgb);
                let w_sh: f32 = 1.0 - smoothstep(0.0, SHADOW_TINT_CUTOFF, lum);
                let sh2: f32 = w_sh * w_sh;
                if sh2 > 1.0e-6 {
                    let mag: f32 = fast_exp2_clamped(plan.cal_sh_tint * sh2 * SHADOW_TINT_GAIN);
                    rgb[0] = finite_nonnegative(rgb[0] * mag);
                    rgb[1] = finite_nonnegative(rgb[1] / mag);
                    rgb[2] = finite_nonnegative(rgb[2] * mag);
                }
            }
        }
        if plan.curve_active {
            let max_idx: f32 = (plan.curve_luts[0].len().saturating_sub(1)) as f32;
            let last_idx: usize = plan.curve_luts[0].len().saturating_sub(2);
            for c in 0..3 {
                let v: f32 = finite_nonnegative(rgb[c]).min(1.0e12);
                if v <= 1.0 {
                    let f_idx: f32 = v * max_idx;
                    let i0: usize = (f_idx as usize).min(last_idx);
                    let frac: f32 = f_idx - i0 as f32;
                    let lut_c: &[f32] = if plan.curve_uniform {
                        &plan.curve_luts[0]
                    } else {
                        &plan.curve_luts[c]
                    };
                    let y0: f32 = lut_c[i0];
                    rgb[c] = y0 + (lut_c[i0 + 1] - y0) * frac;
                } else {
                    rgb[c] =
                        finite_nonnegative(plan.curve_tops[c] + (v - 1.0) * plan.curve_slopes[c]);
                }
            }
        }
    }
    if plan.mixer_active {
        let c0: f32 = rgb[0].clamp(-1.0e12, 1.0e12);
        let c1: f32 = rgb[1].clamp(-1.0e12, 1.0e12);
        let c2: f32 = rgb[2].clamp(-1.0e12, 1.0e12);
        let r: f32 = plan.mixer_r[0] * c0 + plan.mixer_r[1] * c1 + plan.mixer_r[2] * c2;
        if plan.mixer_mono {
            rgb = [r, r, r];
        } else {
            rgb = [
                r,
                plan.mixer_g[0] * c0 + plan.mixer_g[1] * c1 + plan.mixer_g[2] * c2,
                plan.mixer_b[0] * c0 + plan.mixer_b[1] * c1 + plan.mixer_b[2] * c2,
            ];
        }
    }
    if plan.hsl_active {
        rgb = fused_hsl_pixel(rgb, plan, l2s, s2l);
    }
    if plan.wheels_active {
        rgb = fused_wheels_pixel(rgb, plan, l2s);
    }
    if plan.tone_map != ToneMapOperator::None {
        rgb = apply_tone_map_pixel(rgb, plan.tone_map);
    }
    if lut_ctx.active {
        rgb = eval_fused_lut_stage(rgb, lut_ctx, l2s, s2l);
    }
    rgb
}

/// Evaluate the optional LUT stage inside the exact fused pixel pipeline.
///
/// # Arguments
///
/// - `[f32; 3]` - Input linear RGB triplet.
/// - `&FusedLutCtx<'_>` - Hoisted LUT table slices and domain invariants.
/// - `&[f32]` - Pre-fetched 4097-entry linear-to-sRGB LUT slice.
/// - `&[f32]` - Pre-fetched 4097-entry sRGB-to-linear LUT slice.
///
/// # Returns
///
/// - `[f32; 3]` - LUT-mapped and strength-blended linear RGB triplet.
pub(crate) fn eval_fused_lut_stage(
    rgb: [f32; 3],
    lut_ctx: &FusedLutCtx<'_>,
    l2s: &[f32],
    s2l: &[f32],
) -> [f32; 3] {
    let mapped_lin: [f32; 3] = if lut_ctx.is_hdr {
        let mut norm: [f32; 3] = [
            sanitize_lut_coord(rgb[0], lut_ctx.dmin[0], lut_ctx.inv_span[0]),
            sanitize_lut_coord(rgb[1], lut_ctx.dmin[1], lut_ctx.inv_span[1]),
            sanitize_lut_coord(rgb[2], lut_ctx.dmin[2], lut_ctx.inv_span[2]),
        ];
        if lut_ctx.shaper.len() >= 2 {
            norm = sample_1d_table(lut_ctx.shaper, norm);
        }
        if lut_ctx.is_1d {
            sample_1d_table(lut_ctx.table, norm)
        } else {
            sample_tetrahedral_norm(lut_ctx.table, lut_ctx.size, norm)
        }
    } else if lut_ctx.is_unit_3d {
        let norm: [f32; 3] = [
            fast_lin_to_srgb(rgb[0], l2s),
            fast_lin_to_srgb(rgb[1], l2s),
            fast_lin_to_srgb(rgb[2], l2s),
        ];
        let m: [f32; 3] = sample_tetrahedral_norm(lut_ctx.table, lut_ctx.size, norm);
        [
            fast_srgb_to_lin(m[0], s2l),
            fast_srgb_to_lin(m[1], s2l),
            fast_srgb_to_lin(m[2], s2l),
        ]
    } else {
        let s0: f32 = fast_lin_to_srgb(rgb[0], l2s);
        let s1: f32 = fast_lin_to_srgb(rgb[1], l2s);
        let s2: f32 = fast_lin_to_srgb(rgb[2], l2s);
        let mut norm: [f32; 3] = [
            sanitize_lut_coord(s0, lut_ctx.dmin[0], lut_ctx.inv_span[0]),
            sanitize_lut_coord(s1, lut_ctx.dmin[1], lut_ctx.inv_span[1]),
            sanitize_lut_coord(s2, lut_ctx.dmin[2], lut_ctx.inv_span[2]),
        ];
        if lut_ctx.shaper.len() >= 2 {
            norm = sample_1d_table(lut_ctx.shaper, norm);
        }
        let m: [f32; 3] = if lut_ctx.is_1d {
            sample_1d_table(lut_ctx.table, norm)
        } else {
            sample_tetrahedral_norm(lut_ctx.table, lut_ctx.size, norm)
        };
        [
            fast_srgb_to_lin(m[0], s2l),
            fast_srgb_to_lin(m[1], s2l),
            fast_srgb_to_lin(m[2], s2l),
        ]
    };
    if lut_ctx.full_strength {
        mapped_lin
    } else {
        [
            rgb[0] + (mapped_lin[0] - rgb[0]) * lut_ctx.amount,
            rgb[1] + (mapped_lin[1] - rgb[1]) * lut_ctx.amount,
            rgb[2] + (mapped_lin[2] - rgb[2]) * lut_ctx.amount,
        ]
    }
}

/// Compile the full pointwise 8-stage pipeline into one L2-resident 16-byte-aligned 33^3 linear-output shaper 3D LUT in parallel.
///
/// # Arguments
///
/// - `&FusedPipelinePlan` - Hoisted per-image execution plan.
/// - `&FusedLutCtx<'_>` - Hoisted optional LUT context.
/// - `&[f32]` - Pre-fetched 4097-entry linear-to-sRGB LUT slice.
/// - `&[f32]` - Pre-fetched 4097-entry sRGB-to-linear LUT slice.
///
/// # Returns
///
/// - `Vec<[f32; 4]>` - Flat 33^3 table ordered red fastest, green, blue slowest with 16-byte alignment for SIMD loads.
pub(crate) fn bake_fused_lut_33(
    plan: &FusedPipelinePlan,
    lut_ctx: &FusedLutCtx<'_>,
    l2s: &[f32],
    s2l: &[f32],
) -> Vec<[f32; 4]> {
    let mut lin_axis: [f32; BAKED_LUT_N] = [0.0; BAKED_LUT_N];
    let inv_last: f32 = 1.0 / BAKED_LUT_LAST_F;
    for (i, slot) in lin_axis.iter_mut().enumerate() {
        *slot = ColorMath::srgb_to_linear(i as f32 * inv_last);
    }
    let mut table: Vec<[f32; 4]> = vec![[0.0; 4]; BAKED_LUT_N * BAKED_LUT_N2];
    table
        .par_chunks_exact_mut(BAKED_LUT_N2)
        .enumerate()
        .for_each(|(bi, plane): (usize, &mut [[f32; 4]])| {
            let b_lin: f32 = lin_axis[bi];
            for gi in 0..BAKED_LUT_N {
                let g_lin: f32 = lin_axis[gi];
                let row: &mut [[f32; 4]] = &mut plane[gi * BAKED_LUT_N..(gi + 1) * BAKED_LUT_N];
                for (ri, slot) in row.iter_mut().enumerate() {
                    let out: [f32; 3] = eval_fused_pixel_exact(
                        [lin_axis[ri], g_lin, b_lin],
                        1.0,
                        plan,
                        lut_ctx,
                        l2s,
                        s2l,
                    );
                    *slot = [
                        sanitize_finite(out[0]),
                        sanitize_finite(out[1]),
                        sanitize_finite(out[2]),
                        0.0,
                    ];
                }
            }
        });
    table
}

/// Evaluate branchless linear-to-sRGB interpolation from the L1-resident 4097-entry LUT on a finite `[0, 1]` scalar.
///
/// # Arguments
///
/// - `f32` - Finite linear channel value in `[0, 1]`.
/// - `&[f32]` - Pre-fetched 4097-entry linear-to-sRGB LUT slice.
/// - `f32` - Maximum LUT index as float (`4096.0`).
/// - `usize` - Second-to-last LUT index (`4095`).
///
/// # Returns
///
/// - `f32` - Display sRGB value in `[0, 1]`.
fn branchless_lin_to_srgb_unit(v: f32, l2s: &[f32], max_f: f32, last_idx: usize) -> f32 {
    let p: f32 = v * max_f;
    let i: usize = (p as usize).min(last_idx);
    let lo: f32 = l2s[i];
    lo + (l2s[i + 1] - lo) * (p - i as f32)
}

/// Sample the compile-time-sized 16-byte-aligned 33^3 baked pipeline LUT using tetrahedral interpolation.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Baked 33^3 linear-output LUT slice.
/// - `[f32; 3]` - Normalized sRGB coordinates in `[0, 1]`.
///
/// # Returns
///
/// - `[f32; 3]` - Tetrahedrally interpolated linear RGB output.
fn sample_tet_baked_33(table: &[[f32; 4]], norm: [f32; 3]) -> [f32; 3] {
    let rx: f32 = norm[0] * BAKED_LUT_LAST_F;
    let gx: f32 = norm[1] * BAKED_LUT_LAST_F;
    let bx: f32 = norm[2] * BAKED_LUT_LAST_F;
    let r0: usize = (rx as usize).min(BAKED_LUT_LAST);
    let g0: usize = (gx as usize).min(BAKED_LUT_LAST);
    let b0: usize = (bx as usize).min(BAKED_LUT_LAST);
    let r1: usize = (r0 + 1).min(BAKED_LUT_LAST);
    let g1: usize = (g0 + 1).min(BAKED_LUT_LAST);
    let b1: usize = (b0 + 1).min(BAKED_LUT_LAST);
    let fr: f32 = rx - r0 as f32;
    let fg: f32 = gx - g0 as f32;
    let fb: f32 = bx - b0 as f32;
    let b0_off: usize = b0 * BAKED_LUT_N2;
    let b1_off: usize = b1 * BAKED_LUT_N2;
    let g0_off: usize = g0 * BAKED_LUT_N;
    let g1_off: usize = g1 * BAKED_LUT_N;
    let c000: [f32; 4] = table[b0_off + g0_off + r0];
    let c111: [f32; 4] = table[b1_off + g1_off + r1];
    let (v1, v2, w1, w2, w3): ([f32; 4], [f32; 4], f32, f32, f32) = if fr >= fg {
        if fg >= fb {
            (
                table[b0_off + g0_off + r1],
                table[b0_off + g1_off + r1],
                fr - fg,
                fg - fb,
                fb,
            )
        } else if fr >= fb {
            (
                table[b0_off + g0_off + r1],
                table[b1_off + g0_off + r1],
                fr - fb,
                fb - fg,
                fg,
            )
        } else {
            (
                table[b1_off + g0_off + r0],
                table[b1_off + g0_off + r1],
                fb - fr,
                fr - fg,
                fg,
            )
        }
    } else if fb > fg {
        (
            table[b1_off + g0_off + r0],
            table[b1_off + g1_off + r0],
            fb - fg,
            fg - fr,
            fr,
        )
    } else if fb > fr {
        (
            table[b0_off + g1_off + r0],
            table[b1_off + g1_off + r0],
            fg - fb,
            fb - fr,
            fr,
        )
    } else {
        (
            table[b0_off + g1_off + r0],
            table[b0_off + g1_off + r1],
            fg - fr,
            fr - fb,
            fb,
        )
    };
    let w0: f32 = 1.0 - (w1 + w2 + w3);
    [
        c000[0] * w0 + v1[0] * w1 + v2[0] * w2 + c111[0] * w3,
        c000[1] * w0 + v1[1] * w1 + v2[1] * w2 + c111[1] * w3,
        c000[2] * w0 + v1[2] * w1 + v2[2] * w2 + c111[2] * w3,
    ]
}

/// Process one contiguous RGBA chunk through the baked 33^3 3D shaper LUT with exact HDR/transparent fallback.
///
/// # Arguments
///
/// - `&mut [f32]` - Destination RGBA32F chunk slice.
/// - `&[f32]` - Source RGBA32F chunk slice of identical length.
/// - `&[[f32; 4]]` - Baked 33^3 linear-output LUT table.
/// - `&FusedPipelinePlan` - Hoisted per-image execution plan for HDR/transparent fallback.
/// - `&FusedLutCtx<'_>` - Hoisted optional LUT context for HDR/transparent fallback.
/// - `&[f32]` - Pre-fetched 4097-entry linear-to-sRGB LUT slice.
/// - `&[f32]` - Pre-fetched 4097-entry sRGB-to-linear LUT slice.
pub(crate) fn run_fused_baked_chunk(
    dst_chunk: &mut [f32],
    src_chunk: &[f32],
    table: &[[f32; 4]],
    plan: &FusedPipelinePlan,
    lut_ctx: &FusedLutCtx<'_>,
    l2s: &[f32],
    s2l: &[f32],
) {
    let l2s_max_f: f32 = (l2s.len().saturating_sub(1)) as f32;
    let l2s_last: usize = l2s.len().saturating_sub(2);
    let dst_px: &mut [[f32; 4]] = dst_chunk.as_chunks_mut::<4>().0;
    let src_px: &[[f32; 4]] = src_chunk.as_chunks::<4>().0;
    for (dst, src) in dst_px.iter_mut().zip(src_px.iter()) {
        let r: f32 = src[0];
        let g: f32 = src[1];
        let b: f32 = src[2];
        let a: f32 = src[3];
        if a > 0.0
            && a.is_finite()
            && (0.0..=1.0).contains(&r)
            && (0.0..=1.0).contains(&g)
            && (0.0..=1.0).contains(&b)
        {
            let norm: [f32; 3] = [
                branchless_lin_to_srgb_unit(r, l2s, l2s_max_f, l2s_last),
                branchless_lin_to_srgb_unit(g, l2s, l2s_max_f, l2s_last),
                branchless_lin_to_srgb_unit(b, l2s, l2s_max_f, l2s_last),
            ];
            let mapped: [f32; 3] = sample_tet_baked_33(table, norm);
            dst[0] = mapped[0];
            dst[1] = mapped[1];
            dst[2] = mapped[2];
            dst[3] = a;
        } else {
            let clean_a: f32 = sanitize_finite(a);
            let clean_rgb: [f32; 3] = [sanitize_finite(r), sanitize_finite(g), sanitize_finite(b)];
            let mapped: [f32; 3] =
                eval_fused_pixel_exact(clean_rgb, clean_a, plan, lut_ctx, l2s, s2l);
            dst[0] = sanitize_finite(mapped[0]);
            dst[1] = sanitize_finite(mapped[1]);
            dst[2] = sanitize_finite(mapped[2]);
            dst[3] = clean_a;
        }
    }
}
