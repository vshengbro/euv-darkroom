use super::*;

/// Finalize a raw mask coverage in `[0, 1]` with inversion and opacity scaling.
///
/// # Arguments
///
/// - `f32` - Raw uninverted mask coverage in `[0, 1]`.
/// - `bool` - Invert coverage when `true`.
/// - `f32` - Global mask opacity multiplier in `[0, 1]`.
///
/// # Returns
///
/// - `f32` - Final effective weight in `[0, 1]`.
fn finalize_weight(raw: f32, invert: bool, opacity: f32) -> f32 {
    let clamped: f32 = clamp01(raw);
    let flipped: f32 = if invert { 1.0 - clamped } else { clamped };
    clamp01(flipped * clamp01(opacity))
}

/// Evaluate a [`LocalMask`] into a full-resolution row-major `[0, 1]` weight plane in parallel.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Reference linear RGBA32F image.
/// - `&LocalMask` - Mask specification.
///
/// # Returns
///
/// - `Vec<f32>` - Full-resolution per-pixel weights in `[0, 1]`.
pub(crate) fn evaluate_mask(image: &Rgba32FImage, mask: &LocalMask) -> Vec<f32> {
    let (w, h): (u32, u32) = image.dimensions();
    let wu: usize = w as usize;
    let hu: usize = h as usize;
    if wu == 0 || hu == 0 {
        return Vec::new();
    }
    let wf: f32 = w as f32;
    let hf: f32 = h as f32;
    let inv_w: f32 = 1.0 / wf;
    let inv_h: f32 = 1.0 / hf;
    let mut weights: Vec<f32> = vec![0.0; wu * hu];
    match mask {
        LocalMask::RadialGradient {
            center_x,
            center_y,
            radius_x,
            radius_y,
            rotation_deg,
            feather,
            invert,
            opacity,
        } => {
            let rx: f32 = radius_x.abs().max(MIN_MASK_RADIUS);
            let ry: f32 = radius_y.abs().max(MIN_MASK_RADIUS);
            let inv_rx: f32 = 1.0 / rx;
            let inv_ry: f32 = 1.0 / ry;
            let (sin_a, cos_a): (f32, f32) = (-rotation_deg.to_radians()).sin_cos();
            let f_clamped: f32 = clamp01(*feather);
            let inner: f32 = (1.0 - f_clamped).clamp(0.0, 1.0);
            let inv_flag: bool = *invert;
            let op: f32 = clamp01(*opacity);
            weights.par_chunks_exact_mut(wu).enumerate().for_each(
                |(y, row): (usize, &mut [f32])| {
                    let ny: f32 = (y as f32 + 0.5) * inv_h - *center_y;
                    for (x, slot) in row.iter_mut().enumerate() {
                        let nx: f32 = (x as f32 + 0.5) * inv_w - *center_x;
                        let lx: f32 = (nx * cos_a - ny * sin_a) * inv_rx;
                        let ly: f32 = (nx * sin_a + ny * cos_a) * inv_ry;
                        let d: f32 = (lx * lx + ly * ly).sqrt();
                        let raw: f32 = if f_clamped <= 1.0e-6 {
                            if d <= 1.0 { 1.0 } else { 0.0 }
                        } else {
                            1.0 - smoothstep(inner, 1.0, d)
                        };
                        *slot = finalize_weight(raw, inv_flag, op);
                    }
                },
            );
        }
        LocalMask::LinearGradient {
            start_x,
            start_y,
            end_x,
            end_y,
            feather,
            invert,
            opacity,
        } => {
            let dx: f32 = *end_x - *start_x;
            let dy: f32 = *end_y - *start_y;
            let len2: f32 = (dx * dx + dy * dy).max(1.0e-10);
            let inv_len2: f32 = 1.0 / len2;
            let half_span: f32 = 0.5 * clamp01(*feather);
            let inv_flag: bool = *invert;
            let op: f32 = clamp01(*opacity);
            weights.par_chunks_exact_mut(wu).enumerate().for_each(
                |(y, row): (usize, &mut [f32])| {
                    let py: f32 = (y as f32 + 0.5) * inv_h - *start_y;
                    let py_term: f32 = py * dy;
                    for (x, slot) in row.iter_mut().enumerate() {
                        let px: f32 = (x as f32 + 0.5) * inv_w - *start_x;
                        let t: f32 = (px * dx + py_term) * inv_len2;
                        let raw: f32 = if half_span <= 1.0e-6 {
                            if t <= 0.5 { 1.0 } else { 0.0 }
                        } else {
                            1.0 - smoothstep(0.5 - half_span, 0.5 + half_span, t)
                        };
                        *slot = finalize_weight(raw, inv_flag, op);
                    }
                },
            );
        }
        LocalMask::BrushMask {
            dabs,
            feather,
            invert,
            opacity,
        } => {
            let min_dim: f32 = wf.min(hf).max(1.0);
            let f_clamped: f32 = clamp01(*feather);
            let inv_flag: bool = *invert;
            let op: f32 = clamp01(*opacity);
            let precomp: Vec<(f32, f32, f32, f32, f32, f32)> = dabs
                .iter()
                .filter_map(|dab: &BrushDab| {
                    let rad_px: f32 = dab.get_radius().abs() * min_dim;
                    let flow: f32 = clamp01(dab.get_flow());
                    if rad_px <= 1.0e-4 || flow <= 1.0e-6 {
                        return None;
                    }
                    let cx: f32 = dab.get_x() * wf;
                    let cy: f32 = dab.get_y() * hf;
                    let hard: f32 =
                        (clamp01(dab.get_hardness()) * (1.0 - f_clamped * 0.5)).clamp(0.0, 1.0);
                    Some((cx, cy, rad_px, 1.0 / rad_px, hard, flow))
                })
                .collect();
            weights.par_chunks_exact_mut(wu).enumerate().for_each(
                |(y, row): (usize, &mut [f32])| {
                    let py: f32 = y as f32 + 0.5;
                    for (x, slot) in row.iter_mut().enumerate() {
                        let px: f32 = x as f32 + 0.5;
                        let mut cov: f32 = 0.0;
                        for &(cx, cy, rad_px, inv_r, hard, flow) in &precomp {
                            let dy: f32 = py - cy;
                            if dy.abs() > rad_px {
                                continue;
                            }
                            let dx: f32 = px - cx;
                            if dx.abs() > rad_px {
                                continue;
                            }
                            let dist: f32 = (dx * dx + dy * dy).sqrt() * inv_r;
                            if dist >= 1.0 {
                                continue;
                            }
                            let w_dab: f32 = if hard >= 0.999 {
                                1.0
                            } else {
                                1.0 - smoothstep(hard, 1.0, dist)
                            };
                            cov = 1.0 - (1.0 - cov) * (1.0 - w_dab * flow);
                        }
                        *slot = finalize_weight(cov, inv_flag, op);
                    }
                },
            );
        }
        LocalMask::LuminanceRange {
            min_luma,
            max_luma,
            feather,
            invert,
            opacity,
        } => {
            let lo: f32 = clamp01(*min_luma);
            let hi: f32 = clamp01(*max_luma).max(lo);
            let fw: f32 = clamp01(*feather) * LUMA_RANGE_FEATHER_SCALE;
            let inv_flag: bool = *invert;
            let op: f32 = clamp01(*opacity);
            let pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..wu * hu];
            weights.par_iter_mut().zip(pixels.par_iter()).for_each(
                |(slot, px): (&mut f32, &[f32; 4])| {
                    if px[3] <= 0.0 {
                        *slot = 0.0;
                        return;
                    }
                    let lin_l: f32 = luminance([
                        sanitize_finite(px[0]),
                        sanitize_finite(px[1]),
                        sanitize_finite(px[2]),
                    ])
                    .max(0.0);
                    let s_l: f32 = ColorMath::linear_to_srgb(lin_l.clamp(0.0, 1.0));
                    let lo_w: f32 = if fw <= 1.0e-6 {
                        if s_l >= lo { 1.0 } else { 0.0 }
                    } else {
                        smoothstep(lo - fw, lo, s_l)
                    };
                    let hi_w: f32 = if hi >= 0.999 {
                        1.0
                    } else if fw <= 1.0e-6 {
                        if s_l <= hi { 1.0 } else { 0.0 }
                    } else {
                        1.0 - smoothstep(hi, hi + fw, s_l)
                    };
                    *slot = finalize_weight(lo_w * hi_w, inv_flag, op);
                },
            );
        }
        LocalMask::ColorRange {
            target_rgb,
            tolerance,
            feather,
            invert,
            opacity,
        } => {
            let target_lab: [f32; 3] = ColorMath::linear_to_oklab(*target_rgb);
            let tol: f32 = clamp01(*tolerance) * COLOR_RANGE_SCALE;
            let fw: f32 = clamp01(*feather) * COLOR_RANGE_FEATHER_SCALE;
            let inv_flag: bool = *invert;
            let op: f32 = clamp01(*opacity);
            let pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..wu * hu];
            weights.par_iter_mut().zip(pixels.par_iter()).for_each(
                |(slot, px): (&mut f32, &[f32; 4])| {
                    if px[3] <= 0.0 {
                        *slot = 0.0;
                        return;
                    }
                    let lab: [f32; 3] = ColorMath::linear_to_oklab([
                        sanitize_finite(px[0]).clamp(-1.0e12, 1.0e12),
                        sanitize_finite(px[1]).clamp(-1.0e12, 1.0e12),
                        sanitize_finite(px[2]).clamp(-1.0e12, 1.0e12),
                    ]);
                    let dl: f32 = lab[0] - target_lab[0];
                    let da: f32 = lab[1] - target_lab[1];
                    let db: f32 = lab[2] - target_lab[2];
                    let dist: f32 = (dl * dl * 0.5 + da * da + db * db).sqrt();
                    let raw: f32 = if fw <= 1.0e-6 {
                        if dist <= tol { 1.0 } else { 0.0 }
                    } else {
                        1.0 - smoothstep(tol, tol + fw, dist)
                    };
                    *slot = finalize_weight(raw, inv_flag, op);
                },
            );
        }
    }
    weights
}
