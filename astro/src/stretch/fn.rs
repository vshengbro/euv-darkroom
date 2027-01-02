use super::*;

/// Applies Subtractive Chromatic Noise Reduction (SCNR) to suppress a target color cast.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear straight-alpha input image.
/// - `ScnrChannel` - Target color channel to suppress.
/// - `ScnrMethod` - Neutral protection bound computed from the other two channels.
/// - `f32` - Suppression strength in `0.0..=1.0`.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Neutralized image or validation error.
pub(crate) fn scnr(
    image: &Rgba32FImage,
    channel: ScnrChannel,
    method: ScnrMethod,
    amount: f32,
) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = image.dimensions();
    if width == 0 || height == 0 {
        return Err(String::from(EMPTY_IMAGE_ERROR));
    }
    if !amount.is_finite() || !(0.0..=1.0).contains(&amount) {
        return Err(String::from(AMOUNT_ERROR));
    }
    let count: usize = width as usize * height as usize;
    let src_px: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..count];
    let mut output: Rgba32FImage = Rgba32FImage::new(width, height);
    let dst_px: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count];
    let chunk: usize = (count / 32).clamp(2048, 16_384);
    let (target, other_a, other_b): (usize, usize, usize) = match channel {
        ScnrChannel::Red => (0, 1, 2),
        ScnrChannel::Green => (1, 0, 2),
        ScnrChannel::Blue => (2, 0, 1),
    };
    let inv_amt: f32 = 1.0 - amount;
    dst_px
        .par_chunks_mut(chunk)
        .enumerate()
        .for_each(|(ci, dst_blk): (usize, &mut [[f32; 4]])| {
            let start: usize = ci * chunk;
            let src_blk: &[[f32; 4]] = &src_px[start..start + dst_blk.len()];
            match method {
                ScnrMethod::AverageNeutral => {
                    for i in 0..dst_blk.len() {
                        let s: [f32; 4] = sanitize_passthrough(src_blk[i]);
                        let mut out: [f32; 4] = s;
                        if s[3] > 0.0 && amount > 0.0 {
                            let bound: f32 = 0.5 * s[other_a] + 0.5 * s[other_b];
                            let cur: f32 = s[target];
                            out[target] = (cur * inv_amt + cur.min(bound) * amount)
                                .clamp(-f32::MAX, f32::MAX);
                        }
                        dst_blk[i] = out;
                    }
                }
                ScnrMethod::MaximumNeutral => {
                    for i in 0..dst_blk.len() {
                        let s: [f32; 4] = sanitize_passthrough(src_blk[i]);
                        let mut out: [f32; 4] = s;
                        if s[3] > 0.0 && amount > 0.0 {
                            let bound: f32 = s[other_a].max(s[other_b]);
                            let cur: f32 = s[target];
                            out[target] = (cur * inv_amt + cur.min(bound) * amount)
                                .clamp(-f32::MAX, f32::MAX);
                        }
                        dst_blk[i] = out;
                    }
                }
                ScnrMethod::MinimumNeutral => {
                    for i in 0..dst_blk.len() {
                        let s: [f32; 4] = sanitize_passthrough(src_blk[i]);
                        let mut out: [f32; 4] = s;
                        if s[3] > 0.0 && amount > 0.0 {
                            let bound: f32 = s[other_a].min(s[other_b]);
                            let cur: f32 = s[target];
                            out[target] = (cur * inv_amt + cur.min(bound) * amount)
                                .clamp(-f32::MAX, f32::MAX);
                        }
                        dst_blk[i] = out;
                    }
                }
            }
        });
    Ok(output)
}

/// Applies the Midtones Transfer Function (MTF) with shadows and highlights clipping.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear straight-alpha input image.
/// - `f32` - Shadows clip point in `0.0..1.0`.
/// - `f32` - Midtones balance parameter in `(0.0, 1.0)`.
/// - `f32` - Highlights clip point in `(shadows, 1.0]`.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Stretched image or validation error.
pub(crate) fn stretch_mtf(
    image: &Rgba32FImage,
    shadows: f32,
    midtones: f32,
    highlights: f32,
) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = image.dimensions();
    if width == 0 || height == 0 {
        return Err(String::from(EMPTY_IMAGE_ERROR));
    }
    if !shadows.is_finite() || !(0.0..1.0).contains(&shadows) {
        return Err(String::from(MTF_SHADOWS_ERROR));
    }
    let hi_bad: bool = !highlights.is_finite() || highlights <= shadows;
    if hi_bad || highlights > 1.0 {
        return Err(String::from(MTF_HIGHLIGHTS_ERROR));
    }
    let mid_bad: bool = !midtones.is_finite() || midtones <= 0.0;
    if mid_bad || midtones >= 1.0 {
        return Err(String::from(MTF_MIDTONES_ERROR));
    }
    let s: [f64; 3] = [f64::from(shadows); 3];
    let m: [f64; 3] = [f64::from(midtones); 3];
    let h: [f64; 3] = [f64::from(highlights); 3];
    Ok(apply_mtf_channels(image, s, m, h))
}

/// Computes and applies an automatic MAD/median Screen Transfer Function (STF) stretch.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear straight-alpha input image.
/// - `&AutoStfOptions` - Target median background, shadow clip sigma and channel linking.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Stretched image or validation error.
pub(crate) fn auto_stf(
    image: &Rgba32FImage,
    options: &AutoStfOptions,
) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = image.dimensions();
    if width == 0 || height == 0 {
        return Err(String::from(EMPTY_IMAGE_ERROR));
    }
    let target_bg: f32 = options.get_target_background();
    if !target_bg.is_finite() || !(0.01..=0.5).contains(&target_bg) {
        return Err(String::from(STF_TARGET_ERROR));
    }
    let shadows_clip: f32 = options.get_shadows_clip();
    if !shadows_clip.is_finite() || !(-10.0..=0.0).contains(&shadows_clip) {
        return Err(String::from(STF_CLIP_ERROR));
    }
    let (medians, mads): ([f64; 3], [f64; 3]) = channel_median_and_mad(image);
    let mut shadows: [f64; 3] = [0.0; 3];
    let mut midtones: [f64; 3] = [0.5; 3];
    let mut highlights: [f64; 3] = [1.0; 3];
    let target: f64 = f64::from(target_bg);
    let clip: f64 = f64::from(shadows_clip);
    if options.get_linked() {
        let med: f64 = (medians[0] + medians[1] + medians[2]) / 3.0;
        let mad: f64 = (mads[0] + mads[1] + mads[2]) / 3.0;
        let (c0, m, c1): (f64, f64, f64) = solve_stf_channel(med, mad, target, clip);
        shadows = [c0; 3];
        midtones = [m; 3];
        highlights = [c1; 3];
    } else {
        for ch in 0..3 {
            let (c0, m, c1): (f64, f64, f64) =
                solve_stf_channel(medians[ch], mads[ch], target, clip);
            shadows[ch] = c0;
            midtones[ch] = m;
            highlights[ch] = c1;
        }
    }
    Ok(apply_mtf_channels(image, shadows, midtones, highlights))
}

/// Applies hue-preserving inverse hyperbolic sine (Arcsinh) astrophotography stretch.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear straight-alpha input image.
/// - `f32` - Stretch factor `beta` in `0.0..=1000.0`, where `0.0` is linear.
/// - `f32` - Black point pedestal in `0.0..1.0`.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Hue-preserving stretched image or validation error.
pub(crate) fn stretch_arcsinh(
    image: &Rgba32FImage,
    stretch_factor: f32,
    black_point: f32,
) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = image.dimensions();
    if width == 0 || height == 0 {
        return Err(String::from(EMPTY_IMAGE_ERROR));
    }
    if !stretch_factor.is_finite() || !(0.0..=1000.0).contains(&stretch_factor) {
        return Err(String::from(ARCSINH_STRETCH_ERROR));
    }
    if !black_point.is_finite() || !(0.0..1.0).contains(&black_point) {
        return Err(String::from(ARCSINH_BLACK_ERROR));
    }
    let count: usize = width as usize * height as usize;
    let src_px: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..count];
    let mut output: Rgba32FImage = Rgba32FImage::new(width, height);
    let dst_px: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count];
    let chunk: usize = (count / 32).clamp(2048, 16_384);
    let bp: f64 = f64::from(black_point);
    let inv_span: f64 = 1.0 / (1.0 - bp);
    let beta: f64 = f64::from(stretch_factor);
    let inv_norm: f64 = if beta > 1.0e-6 {
        1.0 / beta.asinh()
    } else {
        1.0
    };
    let linear_only: bool = beta <= 1.0e-6;
    let max_f32: f64 = f64::from(f32::MAX);
    dst_px
        .par_chunks_mut(chunk)
        .enumerate()
        .for_each(|(ci, dst_blk): (usize, &mut [[f32; 4]])| {
            let start: usize = ci * chunk;
            let src_blk: &[[f32; 4]] = &src_px[start..start + dst_blk.len()];
            for i in 0..dst_blk.len() {
                let s: [f32; 4] = sanitize_passthrough(src_blk[i]);
                if s[3] <= 0.0 {
                    dst_blk[i] = s;
                    continue;
                }
                let r0: f64 = ((f64::from(s[0]) - bp) * inv_span).max(0.0);
                let g0: f64 = ((f64::from(s[1]) - bp) * inv_span).max(0.0);
                let b0: f64 = ((f64::from(s[2]) - bp) * inv_span).max(0.0);
                if linear_only {
                    dst_blk[i] = [
                        r0.min(max_f32) as f32,
                        g0.min(max_f32) as f32,
                        b0.min(max_f32) as f32,
                        s[3],
                    ];
                    continue;
                }
                let y: f64 = 0.2126 * r0 + 0.7152 * g0 + 0.0722 * b0;
                if y <= 1.0e-12 {
                    dst_blk[i] = [0.0, 0.0, 0.0, s[3]];
                    continue;
                }
                let scale: f64 = (beta * y).asinh() * inv_norm / y;
                let mut r: f64 = r0 * scale;
                let mut g: f64 = g0 * scale;
                let mut b: f64 = b0 * scale;
                let max_in: f64 = r0.max(g0).max(b0);
                let max_out: f64 = r.max(g).max(b);
                if max_in <= 1.0 && max_out > 1.0 {
                    let s_clamp: f64 = 1.0 / max_out;
                    r *= s_clamp;
                    g *= s_clamp;
                    b *= s_clamp;
                }
                dst_blk[i] = [
                    r.clamp(0.0, max_f32) as f32,
                    g.clamp(0.0, max_f32) as f32,
                    b.clamp(0.0, max_f32) as f32,
                    s[3],
                ];
            }
        });
    Ok(output)
}

/// Applies Generalized Hyperbolic Stretch (GHS) non-linear tone mapping.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear straight-alpha input image.
/// - `&GhsOptions` - Stretch factor `D`, local intensity `b`, `SP`, `HP`, `LP` and color mode.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Stretched image or validation error.
pub(crate) fn stretch_ghs(
    image: &Rgba32FImage,
    options: &GhsOptions,
) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = image.dimensions();
    if width == 0 || height == 0 {
        return Err(String::from(EMPTY_IMAGE_ERROR));
    }
    let d: f64 = f64::from(options.get_stretch_factor());
    if !d.is_finite() || !(0.0..=20.0).contains(&d) {
        return Err(String::from(GHS_STRETCH_ERROR));
    }
    let b: f64 = f64::from(options.get_local_intensity());
    if !b.is_finite() || !(-5.0..=15.0).contains(&b) {
        return Err(String::from(GHS_INTENSITY_ERROR));
    }
    let sp: f64 = f64::from(options.get_symmetry_point());
    let hp: f64 = f64::from(options.get_highlight_protect());
    let lp: f64 = f64::from(options.get_shadow_protect());
    let pts_finite: bool = sp.is_finite() && hp.is_finite() && lp.is_finite();
    let pts_ordered: bool = lp >= 0.0 && lp <= sp && sp <= hp && hp <= 1.0;
    if !pts_finite || !pts_ordered {
        return Err(String::from(GHS_POINTS_ERROR));
    }
    let count: usize = width as usize * height as usize;
    let src_px: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..count];
    let mut output: Rgba32FImage = Rgba32FImage::new(width, height);
    let dst_px: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count];
    let chunk: usize = (count / 32).clamp(2048, 16_384);
    if d <= EPSILON {
        dst_px.par_chunks_mut(chunk).enumerate().for_each(
            |(ci, dst_blk): (usize, &mut [[f32; 4]])| {
                let start: usize = ci * chunk;
                let src_blk: &[[f32; 4]] = &src_px[start..start + dst_blk.len()];
                for i in 0..dst_blk.len() {
                    dst_blk[i] = sanitize_passthrough(src_blk[i]);
                }
            },
        );
        return Ok(output);
    }
    let (h_lp, hp_lp): (f64, f64) = ghs_branch(sp - lp, d, b);
    let (h_hp, hp_hp): (f64, f64) = ghs_branch(hp - sp, d, b);
    let bounds: [f64; 7] = [sp, lp, hp, h_lp, hp_lp, h_hp, hp_hp];
    let q0: f64 = ghs_eval_fast(0.0, d, b, &bounds);
    let q1: f64 = ghs_eval_fast(1.0, d, b, &bounds);
    let inv_span: f64 = 1.0 / (q1 - q0).max(EPSILON);
    let color_mode: bool = options.get_color_stretch();
    let unit_b: bool = (b - 1.0).abs() < 1.0e-6;
    let max_f32: f64 = f64::from(f32::MAX);
    dst_px
        .par_chunks_mut(chunk)
        .enumerate()
        .for_each(|(ci, dst_blk): (usize, &mut [[f32; 4]])| {
            let start: usize = ci * chunk;
            let src_blk: &[[f32; 4]] = &src_px[start..start + dst_blk.len()];
            if color_mode {
                for i in 0..dst_blk.len() {
                    let s: [f32; 4] = sanitize_passthrough(src_blk[i]);
                    if s[3] <= 0.0 {
                        dst_blk[i] = s;
                        continue;
                    }
                    let r0: f64 = f64::from(s[0]).max(0.0);
                    let g0: f64 = f64::from(s[1]).max(0.0);
                    let b0: f64 = f64::from(s[2]).max(0.0);
                    let y: f64 = 0.2126 * r0 + 0.7152 * g0 + 0.0722 * b0;
                    if y <= 1.0e-12 {
                        dst_blk[i] = [0.0, 0.0, 0.0, s[3]];
                        continue;
                    }
                    let qv: f64 = if unit_b {
                        ghs_eval_unit_b(y, d, &bounds)
                    } else {
                        ghs_eval_fast(y, d, b, &bounds)
                    };
                    let y_out: f64 = ((qv - q0) * inv_span).max(0.0);
                    let scale: f64 = y_out / y;
                    let mut r: f64 = r0 * scale;
                    let mut g: f64 = g0 * scale;
                    let mut b_v: f64 = b0 * scale;
                    let max_in: f64 = r0.max(g0).max(b0);
                    let max_out: f64 = r.max(g).max(b_v);
                    if max_in <= 1.0 && max_out > 1.0 {
                        let s_clamp: f64 = 1.0 / max_out;
                        r *= s_clamp;
                        g *= s_clamp;
                        b_v *= s_clamp;
                    }
                    dst_blk[i] = [
                        r.clamp(0.0, max_f32) as f32,
                        g.clamp(0.0, max_f32) as f32,
                        b_v.clamp(0.0, max_f32) as f32,
                        s[3],
                    ];
                }
            } else if unit_b {
                for i in 0..dst_blk.len() {
                    let s: [f32; 4] = sanitize_passthrough(src_blk[i]);
                    if s[3] <= 0.0 {
                        dst_blk[i] = s;
                        continue;
                    }
                    let r: f32 = ((ghs_eval_unit_b(f64::from(s[0]).max(0.0), d, &bounds) - q0)
                        * inv_span)
                        .clamp(0.0, max_f32) as f32;
                    let g: f32 = ((ghs_eval_unit_b(f64::from(s[1]).max(0.0), d, &bounds) - q0)
                        * inv_span)
                        .clamp(0.0, max_f32) as f32;
                    let bv: f32 = ((ghs_eval_unit_b(f64::from(s[2]).max(0.0), d, &bounds) - q0)
                        * inv_span)
                        .clamp(0.0, max_f32) as f32;
                    dst_blk[i] = [r, g, bv, s[3]];
                }
            } else {
                for i in 0..dst_blk.len() {
                    let s: [f32; 4] = sanitize_passthrough(src_blk[i]);
                    if s[3] <= 0.0 {
                        dst_blk[i] = s;
                        continue;
                    }
                    let r: f32 = ((ghs_eval_fast(f64::from(s[0]).max(0.0), d, b, &bounds) - q0)
                        * inv_span)
                        .clamp(0.0, max_f32) as f32;
                    let g: f32 = ((ghs_eval_fast(f64::from(s[1]).max(0.0), d, b, &bounds) - q0)
                        * inv_span)
                        .clamp(0.0, max_f32) as f32;
                    let bv: f32 = ((ghs_eval_fast(f64::from(s[2]).max(0.0), d, b, &bounds) - q0)
                        * inv_span)
                        .clamp(0.0, max_f32) as f32;
                    dst_blk[i] = [r, g, bv, s[3]];
                }
            }
        });
    Ok(output)
}

/// Replaces non-finite pixel components with zero while keeping finite pixels bit-identical.
///
/// # Arguments
///
/// - `[f32; 4]` - Source RGBA pixel.
///
/// # Returns
///
/// - `[f32; 4]` - Finite RGBA pixel.
fn sanitize_passthrough(p: [f32; 4]) -> [f32; 4] {
    let ok: bool = p[0].is_finite() && p[1].is_finite() && p[2].is_finite() && p[3].is_finite();
    if ok {
        p
    } else {
        [
            if p[0].is_finite() { p[0] } else { 0.0 },
            if p[1].is_finite() { p[1] } else { 0.0 },
            if p[2].is_finite() { p[2] } else { 0.0 },
            if p[3].is_finite() {
                p[3].clamp(0.0, 1.0)
            } else {
                0.0
            },
        ]
    }
}

/// Evaluates the C1-continuous unnormalized GHS kernel `H(u)` and its slope `H'(u)`.
///
/// # Arguments
///
/// - `f64` - Nonnegative distance `u = |x - SP|`.
/// - `f64` - Stretch factor `D > 0`.
/// - `f64` - Local intensity parameter `b`.
///
/// # Returns
///
/// - `(f64, f64)` - Value `H(u)` and derivative `H'(u)`.
fn ghs_branch(u: f64, d: f64, b: f64) -> (f64, f64) {
    if b.abs() < 1.0e-5 {
        let e: f64 = (-d * u).exp();
        ((1.0 - e) / d, e)
    } else if b > 0.0 {
        let base: f64 = 1.0 + d * b * u;
        let val: f64 = (1.0 - base.powf(-1.0 / b)) / d;
        let deriv: f64 = base.powf(-(1.0 + b) / b);
        (val, deriv)
    } else if (b + 1.0).abs() < 1.0e-5 {
        let base: f64 = 1.0 + d * u;
        (base.ln() / d, 1.0 / base)
    } else {
        let a: f64 = -b;
        let base: f64 = 1.0 + d * a * u;
        let val: f64 = (base.powf((a - 1.0) / a) - 1.0) / (d * (a - 1.0));
        let deriv: f64 = base.powf(-1.0 / a);
        (val, deriv)
    }
}

/// Evaluates the unnormalized piecewise C1 GHS curve for `b == 1.0` without transcendental calls.
///
/// # Arguments
///
/// - `f64` - Input intensity `x >= 0`.
/// - `f64` - Stretch factor `D > 0`.
/// - `&[f64; 7]` - Precomputed `[sp, lp, hp, h_lp, hp_lp, h_hp, hp_hp]`.
///
/// # Returns
///
/// - `f64` - Unnormalized curve value `Q(x)`.
fn ghs_eval_unit_b(x: f64, d: f64, bounds: &[f64; 7]) -> f64 {
    let sp: f64 = bounds[0];
    let lp: f64 = bounds[1];
    let hp: f64 = bounds[2];
    if x < lp {
        -bounds[3] - bounds[4] * (lp - x)
    } else if x < sp {
        let u: f64 = sp - x;
        -(u / (1.0 + d * u))
    } else if x <= hp {
        let u: f64 = x - sp;
        u / (1.0 + d * u)
    } else {
        bounds[5] + bounds[6] * (x - hp)
    }
}

/// Evaluates the unnormalized piecewise C1 GHS curve using precomputed protection endpoints.
///
/// # Arguments
///
/// - `f64` - Input intensity `x >= 0`.
/// - `f64` - Stretch factor `D > 0`.
/// - `f64` - Local intensity parameter `b`.
/// - `&[f64; 7]` - Precomputed `[sp, lp, hp, h_lp, hp_lp, h_hp, hp_hp]`.
///
/// # Returns
///
/// - `f64` - Unnormalized curve value `Q(x)`.
fn ghs_eval_fast(x: f64, d: f64, b: f64, bounds: &[f64; 7]) -> f64 {
    let sp: f64 = bounds[0];
    let lp: f64 = bounds[1];
    let hp: f64 = bounds[2];
    if x < lp {
        -bounds[3] - bounds[4] * (lp - x)
    } else if x < sp {
        let (h_v, _): (f64, f64) = ghs_branch(sp - x, d, b);
        -h_v
    } else if x <= hp {
        let (h_v, _): (f64, f64) = ghs_branch(x - sp, d, b);
        h_v
    } else {
        bounds[5] + bounds[6] * (x - hp)
    }
}

/// Evaluates the scalar Midtones Transfer Function `MTF(m, u)` on `[0, 1]`.
///
/// # Arguments
///
/// - `f64` - Midtones balance parameter `m` in `(0, 1)`.
/// - `f64` - Normalized input `u` in `[0, 1]`.
///
/// # Returns
///
/// - `f64` - Transferred brightness in `[0, 1]`.
fn mtf_eval(m: f64, u: f64) -> f64 {
    if u <= 0.0 {
        return 0.0;
    }
    if u >= 1.0 {
        return 1.0;
    }
    if (m - 0.5).abs() < EPSILON {
        return u;
    }
    let num: f64 = (m - 1.0) * u;
    let den: f64 = (2.0 * m - 1.0) * u - m;
    (num / den).clamp(0.0, 1.0)
}

/// Applies per-channel MTF parameters in coarse parallel chunks while preserving alpha.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source image.
/// - `[f64; 3]` - Per-channel shadows clip points.
/// - `[f64; 3]` - Per-channel midtones balance parameters.
/// - `[f64; 3]` - Per-channel highlights clip points.
///
/// # Returns
///
/// - `Rgba32FImage` - Stretched image.
fn apply_mtf_channels(
    image: &Rgba32FImage,
    shadows: [f64; 3],
    midtones: [f64; 3],
    highlights: [f64; 3],
) -> Rgba32FImage {
    let (width, height): (u32, u32) = image.dimensions();
    let count: usize = width as usize * height as usize;
    let src_px: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..count];
    let mut output: Rgba32FImage = Rgba32FImage::new(width, height);
    let dst_px: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count];
    let chunk: usize = (count / 32).clamp(2048, 32_768);
    let s_f32: [f32; 3] = [shadows[0] as f32, shadows[1] as f32, shadows[2] as f32];
    let h_f32: [f32; 3] = [
        highlights[0] as f32,
        highlights[1] as f32,
        highlights[2] as f32,
    ];
    let inv_spans: [f32; 3] = [
        (1.0 / (highlights[0] - shadows[0]).max(EPSILON)) as f32,
        (1.0 / (highlights[1] - shadows[1]).max(EPSILON)) as f32,
        (1.0 / (highlights[2] - shadows[2]).max(EPSILON)) as f32,
    ];
    let m_f32: [f32; 3] = [midtones[0] as f32, midtones[1] as f32, midtones[2] as f32];
    let a_f32: [f32; 3] = [
        (midtones[0] - 1.0) as f32,
        (midtones[1] - 1.0) as f32,
        (midtones[2] - 1.0) as f32,
    ];
    let b_f32: [f32; 3] = [
        (2.0 * midtones[0] - 1.0) as f32,
        (2.0 * midtones[1] - 1.0) as f32,
        (2.0 * midtones[2] - 1.0) as f32,
    ];
    dst_px
        .par_chunks_mut(chunk)
        .enumerate()
        .for_each(|(ci, dst_blk): (usize, &mut [[f32; 4]])| {
            let start: usize = ci * chunk;
            let src_blk: &[[f32; 4]] = &src_px[start..start + dst_blk.len()];
            for i in 0..dst_blk.len() {
                let s: [f32; 4] = sanitize_passthrough(src_blk[i]);
                if s[3] <= 0.0 {
                    dst_blk[i] = s;
                    continue;
                }
                let u0: f32 = ((s[0].min(h_f32[0]) - s_f32[0]) * inv_spans[0]).clamp(0.0, 1.0);
                let u1: f32 = ((s[1].min(h_f32[1]) - s_f32[1]) * inv_spans[1]).clamp(0.0, 1.0);
                let u2: f32 = ((s[2].min(h_f32[2]) - s_f32[2]) * inv_spans[2]).clamp(0.0, 1.0);
                let r: f32 = (((a_f32[0] * u0) / (b_f32[0] * u0 - m_f32[0])) + 0.0).clamp(0.0, 1.0);
                let g: f32 = (((a_f32[1] * u1) / (b_f32[1] * u1 - m_f32[1])) + 0.0).clamp(0.0, 1.0);
                let bv: f32 =
                    (((a_f32[2] * u2) / (b_f32[2] * u2 - m_f32[2])) + 0.0).clamp(0.0, 1.0);
                dst_blk[i] = [r, g, bv, s[3]];
            }
        });
    output
}

/// Computes fast parallel per-channel medians and MAD sigmas via `ImageMath::quantile_plane_fast`.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source image.
///
/// # Returns
///
/// - `([f64; 3], [f64; 3])` - Per-channel medians and MAD sigmas.
fn channel_median_and_mad(image: &Rgba32FImage) -> ([f64; 3], [f64; 3]) {
    let count: usize = image.width() as usize * image.height() as usize;
    let pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..count];
    let step: usize = (count / SAMPLE_CAP).max(1);
    let n_chunks: usize = if count >= 65_536 { 16 } else { 1 };
    let chunk_len: usize = count.div_ceil(n_chunks);
    let parts: Vec<[Vec<f32>; 3]> = (0..n_chunks)
        .into_par_iter()
        .map(|ci: usize| {
            let start: usize = ci * chunk_len;
            let end: usize = (start + chunk_len).min(count);
            let est: usize = (end.saturating_sub(start)) / step + 1;
            let mut local: [Vec<f32>; 3] = [
                Vec::with_capacity(est),
                Vec::with_capacity(est),
                Vec::with_capacity(est),
            ];
            let rem: usize = start % step;
            let mut idx: usize = if rem == 0 {
                start
            } else {
                start + (step - rem)
            };
            while idx < end {
                let p: [f32; 4] = pixels[idx];
                if p[3] > 0.0 && p[0].is_finite() && p[1].is_finite() && p[2].is_finite() {
                    local[0].push(p[0]);
                    local[1].push(p[1]);
                    local[2].push(p[2]);
                }
                idx += step;
            }
            local
        })
        .collect();
    let total_samples: usize = parts.iter().map(|p: &[Vec<f32>; 3]| p[0].len()).sum();
    if total_samples == 0 {
        return ([0.0; 3], [0.0; 3]);
    }
    let mut planes: [Vec<f32>; 3] = [
        Vec::with_capacity(total_samples),
        Vec::with_capacity(total_samples),
        Vec::with_capacity(total_samples),
    ];
    for part in parts {
        planes[0].extend_from_slice(&part[0]);
        planes[1].extend_from_slice(&part[1]);
        planes[2].extend_from_slice(&part[2]);
    }
    let max_f32: f64 = f64::from(f32::MAX);
    let mut medians: [f64; 3] = [0.0; 3];
    let mut mads: [f64; 3] = [0.0; 3];
    for ch in 0..3 {
        let med_f32: f32 = ImageMath::quantile_plane_fast(&planes[ch], &[0.5])[0];
        let med_f64: f64 = f64::from(med_f32);
        planes[ch]
            .par_chunks_mut(16_384)
            .for_each(|blk: &mut [f32]| {
                for v in blk.iter_mut() {
                    *v = (f64::from(*v) - med_f64).abs().min(max_f32) as f32;
                }
            });
        let mad_f32: f32 = ImageMath::quantile_plane_fast(&planes[ch], &[0.5])[0];
        medians[ch] = med_f64;
        mads[ch] = f64::from(mad_f32) * MAD_TO_SIGMA;
    }
    (medians, mads)
}

/// Solves STF `(shadows, midtones, highlights)` for one channel targeting a background median.
///
/// # Arguments
///
/// - `f64` - Channel median brightness.
/// - `f64` - Channel MAD sigma.
/// - `f64` - Desired post-stretch background median.
/// - `f64` - Negative shadow clipping multiplier in MAD units.
///
/// # Returns
///
/// - `(f64, f64, f64)` - Solved `(shadows, midtones, highlights)` parameters.
fn solve_stf_channel(med: f64, mad: f64, target_bg: f64, shadows_clip: f64) -> (f64, f64, f64) {
    let clamped_med: f64 = med.clamp(0.0, 1.0);
    let c0: f64 = (clamped_med + shadows_clip * mad).clamp(0.0, 0.999);
    let c1: f64 = 1.0;
    let x: f64 = ((clamped_med - c0) / (c1 - c0)).clamp(1.0e-6, 1.0 - 1.0e-6);
    let m: f64 = mtf_eval(target_bg, x).clamp(1.0e-6, 1.0 - 1.0e-6);
    (c0, m, c1)
}
