use super::*;

/// Evaluates cubic Bezier, smoothstep, linear or step-hold easing for normalized progress `raw_t`.
///
/// # Arguments
/// - `KeyframeInterp` - Selected interpolation curve.
/// - `f32` - Normalized segment progress in `0..=1`.
///
/// # Returns
/// - `f32` - Eased blend weight (exact `0.0` at `0.0` and `1.0` at `1.0` for continuous curves).
pub(crate) fn eval_keyframe_easing(interp: KeyframeInterp, raw_t: f32) -> f32 {
    let x: f32 = raw_t.clamp(0.0, 1.0);
    match interp {
        KeyframeInterp::Hold => 0.0,
        KeyframeInterp::Linear => x,
        KeyframeInterp::Smooth => {
            if x <= 0.0 {
                return 0.0;
            }
            if x >= 1.0 {
                return 1.0;
            }
            x * x * (3.0 - 2.0 * x)
        }
        KeyframeInterp::Bezier {
            out_x,
            out_y,
            in_x,
            in_y,
        } => {
            if x <= 0.0 {
                return 0.0;
            }
            if x >= 1.0 {
                return 1.0;
            }
            let x1: f64 = f64::from(out_x.clamp(0.0, 1.0));
            let y1: f64 = f64::from(out_y);
            let x2: f64 = f64::from(in_x.clamp(0.0, 1.0));
            let y2: f64 = f64::from(in_y);
            let target_x: f64 = f64::from(x);
            let cx: f64 = 3.0 * x1;
            let bx: f64 = 3.0 * (x2 - x1) - cx;
            let ax: f64 = 1.0 - cx - bx;
            let cy: f64 = 3.0 * y1;
            let by: f64 = 3.0 * (y2 - y1) - cy;
            let ay: f64 = 1.0 - cy - by;
            let mut lo: f64 = 0.0;
            let mut hi: f64 = 1.0;
            let mut u: f64 = target_x;
            for _ in 0..8usize {
                let xu: f64 = ((ax * u + bx) * u + cx) * u;
                let err: f64 = xu - target_x;
                if err.abs() < 1.0e-7 {
                    break;
                }
                if err < 0.0 {
                    lo = u;
                } else {
                    hi = u;
                }
                let dx: f64 = (3.0 * ax * u + 2.0 * bx) * u + cx;
                if dx.abs() > 1.0e-6 {
                    let next: f64 = u - err / dx;
                    if next > lo && next < hi {
                        u = next;
                        continue;
                    }
                }
                u = 0.5 * (lo + hi);
            }
            (((ay * u + by) * u + cy) * u) as f32
        }
    }
}

/// Interpolates a sorted slice of [`MaskKeyframe`]s at `time_sec`.
///
/// # Arguments
/// - `&[MaskKeyframe]` - Time-sorted keyframes.
/// - `f64` - Query timestamp in seconds.
///
/// # Returns
/// `MaskKeyframe` - Interpolated mask state.
pub(crate) fn sample_mask_keyframe(keys: &[MaskKeyframe], time_sec: f64) -> MaskKeyframe {
    if keys.is_empty() {
        return MaskKeyframe::default();
    }
    if keys.len() == 1 || time_sec <= keys[0].get_time_sec() {
        return keys[0];
    }
    let last: usize = keys.len() - 1;
    if time_sec >= keys[last].get_time_sec() {
        return keys[last];
    }
    for i in 0..last {
        let a: MaskKeyframe = keys[i];
        let b: MaskKeyframe = keys[i + 1];
        if time_sec >= a.get_time_sec() && time_sec <= b.get_time_sec() {
            let span: f64 = (b.get_time_sec() - a.get_time_sec()).max(1.0e-9);
            let raw_t: f32 = ((time_sec - a.get_time_sec()) / span).clamp(0.0, 1.0) as f32;
            let t: f32 = a.get_interp().evaluate(raw_t);
            return MaskKeyframe {
                time_sec,
                tx: lerp(a.get_tx(), b.get_tx(), t),
                ty: lerp(a.get_ty(), b.get_ty(), t),
                scale_x: lerp(a.get_scale_x(), b.get_scale_x(), t),
                scale_y: lerp(a.get_scale_y(), b.get_scale_y(), t),
                rotation_deg: lerp(a.get_rotation_deg(), b.get_rotation_deg(), t),
                opacity: lerp(a.get_opacity(), b.get_opacity(), t),
                interp: a.get_interp(),
            };
        }
    }
    keys[last]
}

/// Evaluates a [`VideoMask`] into a row-major `0..=1` coverage plane.
///
/// # Arguments
/// - `&VideoMask` - Mask specification.
/// - `&mut Rgba32FImage` - Source frame (updated only for chroma spill suppression).
/// - `f64` - Timeline timestamp in seconds.
///
/// # Returns
/// `Vec<f32>` - Row-major mask weights.
pub(crate) fn rasterize_video_mask(
    mask: &VideoMask,
    frame: &mut Rgba32FImage,
    time_sec: f64,
) -> Vec<f32> {
    let (width, height): (u32, u32) = frame.dimensions();
    let w: usize = width as usize;
    let h: usize = height as usize;
    let total: usize = w * h;
    let key: MaskKeyframe = sample_mask_keyframe(mask.get_keyframes(), time_sec);
    let mut weights: Vec<f32> = vec![0.0; total];
    match mask.get_shape() {
        MaskShape::Rectangle {
            x,
            y,
            width: rw,
            height: rh,
            corner_radius,
        } => {
            let cx: f32 = *x + *rw * 0.5 + key.get_tx();
            let cy: f32 = *y + *rh * 0.5 + key.get_ty();
            let hw: f32 = (*rw * 0.5 * key.get_scale_x().abs()).max(KEY_EPSILON);
            let hh: f32 = (*rh * 0.5 * key.get_scale_y().abs()).max(KEY_EPSILON);
            let rad: f32 = corner_radius.clamp(0.0, hw.min(hh));
            let (sin_r, cos_r): (f32, f32) = (-key.get_rotation_deg()).to_radians().sin_cos();
            let inv_w: f32 = 1.0 / width.max(1) as f32;
            let inv_h: f32 = 1.0 / height.max(1) as f32;
            weights
                .par_chunks_mut(w)
                .enumerate()
                .for_each(|(py, row): (usize, &mut [f32])| {
                    let ny: f32 = (py as f32 + 0.5) * inv_h - cy;
                    for (px, slot) in row.iter_mut().enumerate() {
                        let nx: f32 = (px as f32 + 0.5) * inv_w - cx;
                        let lx: f32 = (cos_r * nx - sin_r * ny).abs();
                        let ly: f32 = (sin_r * nx + cos_r * ny).abs();
                        let qx: f32 = (lx - (hw - rad)).max(0.0);
                        let qy: f32 = (ly - (hh - rad)).max(0.0);
                        let dist: f32 = qx.hypot(qy) - rad;
                        *slot = if dist <= 0.0 { 1.0 } else { 0.0 };
                    }
                });
        }
        MaskShape::Ellipse { cx, cy, rx, ry } => {
            let ecx: f32 = *cx + key.get_tx();
            let ecy: f32 = *cy + key.get_ty();
            let erx: f32 = (*rx * key.get_scale_x().abs()).max(KEY_EPSILON);
            let ery: f32 = (*ry * key.get_scale_y().abs()).max(KEY_EPSILON);
            let (sin_r, cos_r): (f32, f32) = (-key.get_rotation_deg()).to_radians().sin_cos();
            let inv_w: f32 = 1.0 / width.max(1) as f32;
            let inv_h: f32 = 1.0 / height.max(1) as f32;
            weights
                .par_chunks_mut(w)
                .enumerate()
                .for_each(|(py, row): (usize, &mut [f32])| {
                    let ny: f32 = (py as f32 + 0.5) * inv_h - ecy;
                    for (px, slot) in row.iter_mut().enumerate() {
                        let nx: f32 = (px as f32 + 0.5) * inv_w - ecx;
                        let lx: f32 = (cos_r * nx - sin_r * ny) / erx;
                        let ly: f32 = (sin_r * nx + cos_r * ny) / ery;
                        *slot = if lx * lx + ly * ly <= 1.0 { 1.0 } else { 0.0 };
                    }
                });
        }
        MaskShape::Polygon { points } => {
            if points.len() >= 3 {
                let mut cx: f32 = 0.0;
                let mut cy: f32 = 0.0;
                for pt in points {
                    cx += pt[0];
                    cy += pt[1];
                }
                cx /= points.len() as f32;
                cy /= points.len() as f32;
                let (sin_r, cos_r): (f32, f32) = key.get_rotation_deg().to_radians().sin_cos();
                let sx: f32 = key.get_scale_x();
                let sy: f32 = key.get_scale_y();
                let tx: f32 = key.get_tx();
                let ty: f32 = key.get_ty();
                let transformed: Vec<[f32; 2]> = points
                    .iter()
                    .map(|p: &[f32; 2]| {
                        let dx: f32 = (p[0] - cx) * sx;
                        let dy: f32 = (p[1] - cy) * sy;
                        [
                            cx + cos_r * dx - sin_r * dy + tx,
                            cy + sin_r * dx + cos_r * dy + ty,
                        ]
                    })
                    .collect();
                let inv_w: f32 = 1.0 / width.max(1) as f32;
                let inv_h: f32 = 1.0 / height.max(1) as f32;
                weights
                    .par_chunks_mut(w)
                    .enumerate()
                    .for_each(|(py, row): (usize, &mut [f32])| {
                        let ny: f32 = (py as f32 + 0.5) * inv_h;
                        for (px, slot) in row.iter_mut().enumerate() {
                            let nx: f32 = (px as f32 + 0.5) * inv_w;
                            *slot = if point_in_polygon(nx, ny, &transformed) {
                                1.0
                            } else {
                                0.0
                            };
                        }
                    });
            }
        }
        MaskShape::LuminosityKey {
            min_luma,
            max_luma,
            softness,
        } => {
            let src: &[[f32; 4]] = &frame.as_raw().as_chunks::<4>().0[..total];
            let lo: f32 = min_luma.min(*max_luma);
            let hi: f32 = max_luma.max(*min_luma);
            let soft: f32 = softness.max(KEY_EPSILON);
            weights.par_iter_mut().zip(src.par_iter()).for_each(
                |(slot, p): (&mut f32, &[f32; 4])| {
                    let y: f32 = ColorMath::luminance([p[0], p[1], p[2]]);
                    let in_lo: f32 = smoothstep(lo - soft, lo, y);
                    let in_hi: f32 = 1.0 - smoothstep(hi, hi + soft, y);
                    *slot = (in_lo * in_hi).clamp(0.0, 1.0);
                },
            );
        }
        MaskShape::ChromaKey {
            key_rgb,
            tolerance,
            softness,
            spill_suppress,
        } => {
            let key_lab: [f32; 3] = ColorMath::linear_to_oklab(*key_rgb);
            let tol: f32 = tolerance.clamp(0.0, 1.0);
            let soft: f32 = softness.max(0.001);
            let spill: f32 = spill_suppress.clamp(0.0, 1.0);
            let key_is_green: bool = key_rgb[1] >= key_rgb[0] && key_rgb[1] >= key_rgb[2];
            let key_is_blue: bool = key_rgb[2] > key_rgb[0] && key_rgb[2] > key_rgb[1];
            let pixels: &mut [[f32; 4]] = &mut frame.as_mut().as_chunks_mut::<4>().0[..total];
            weights.par_iter_mut().zip(pixels.par_iter_mut()).for_each(
                |(slot, p): (&mut f32, &mut [f32; 4])| {
                    let lab: [f32; 3] =
                        ColorMath::linear_to_oklab([p[0].max(0.0), p[1].max(0.0), p[2].max(0.0)]);
                    let da: f32 = lab[1] - key_lab[1];
                    let db: f32 = lab[2] - key_lab[2];
                    let dl: f32 = (lab[0] - key_lab[0]) * 0.25;
                    let dist: f32 = (da * da + db * db + dl * dl).sqrt();
                    let keep_fg: f32 = smoothstep(tol, tol + soft, dist);
                    *slot = keep_fg;
                    if spill > 0.0 && keep_fg > 0.0 {
                        if key_is_green {
                            let limit: f32 = p[0].max(p[2]);
                            if p[1] > limit {
                                p[1] = lerp(p[1], limit, spill * (1.0 - keep_fg * 0.35));
                            }
                        } else if key_is_blue {
                            let limit: f32 = p[0].max(p[1]);
                            if p[2] > limit {
                                p[2] = lerp(p[2], limit, spill * (1.0 - keep_fg * 0.35));
                            }
                        }
                    }
                },
            );
        }
    }
    let feather: f32 = mask.get_feather_px();
    if feather > 0.5 {
        box_blur_mask(
            &mut weights,
            w,
            h,
            feather.round().clamp(1.0, 128.0) as usize,
        );
    }
    let strength: f32 = (mask.get_opacity() * key.get_opacity()).clamp(0.0, 1.0);
    let invert: bool = mask.get_invert();
    weights.par_iter_mut().for_each(|v: &mut f32| {
        let base: f32 = if invert { 1.0 - *v } else { *v };
        *v = (base * strength).clamp(0.0, 1.0);
    });
    weights
}

/// Linearly interpolates between two floats.
///
/// # Arguments
/// - `f32` - Start value.
/// - `f32` - End value.
/// - `f32` - Interpolation parameter in `0..=1`.
///
/// # Returns
/// `f32` - Interpolated scalar.
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Evaluates cubic Hermite smoothstep between `edge0` and `edge1`.
///
/// # Arguments
/// - `f32` - Lower edge.
/// - `f32` - Upper edge.
/// - `f32` - Input sample.
///
/// # Returns
/// `f32` - Smooth transition in `0..=1`.
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t: f32 = ((x - edge0) / (edge1 - edge0).max(KEY_EPSILON)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Even-odd ray-casting point-in-polygon test.
///
/// # Arguments
/// - `f32` - Query X coordinate.
/// - `f32` - Query Y coordinate.
/// - `&[[f32; 2]]` - Polygon vertices.
///
/// # Returns
/// `bool` - True when the point lies inside the polygon.
fn point_in_polygon(x: f32, y: f32, pts: &[[f32; 2]]) -> bool {
    let mut inside: bool = false;
    let n: usize = pts.len();
    let mut j: usize = n - 1;
    for i in 0..n {
        let xi: f32 = pts[i][0];
        let yi: f32 = pts[i][1];
        let xj: f32 = pts[j][0];
        let yj: f32 = pts[j][1];
        let crosses_y: bool = (yi > y) != (yj > y);
        if crosses_y {
            let x_int: f32 = (xj - xi) * (y - yi) / (yj - yi) + xi;
            if x < x_int {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

/// Applies separable 3-pass box blur to approximate Gaussian feathering on a mask plane.
///
/// # Arguments
/// - `&mut [f32]` - Row-major mask plane modified in place.
/// - `usize` - Width.
/// - `usize` - Height.
/// - `usize` - Blur radius in pixels.
fn box_blur_mask(mask: &mut [f32], width: usize, height: usize, radius: usize) {
    if width == 0 || height == 0 || radius == 0 {
        return;
    }
    let mut temp: Vec<f32> = vec![0.0; mask.len()];
    let r: isize = radius as isize;
    let win: f64 = (radius * 2 + 1) as f64;
    for _ in 0..3 {
        temp.par_chunks_mut(width)
            .enumerate()
            .for_each(|(y, out_row): (usize, &mut [f32])| {
                let row: &[f32] = &mask[y * width..(y + 1) * width];
                let mut acc: f64 = 0.0;
                for dx in -r..=r {
                    let sx: usize = dx.clamp(0, width as isize - 1) as usize;
                    acc += f64::from(row[sx]);
                }
                for (x, slot) in out_row.iter_mut().enumerate() {
                    *slot = (acc / win) as f32;
                    let leave: usize = (x as isize - r).clamp(0, width as isize - 1) as usize;
                    let enter: usize = (x as isize + r + 1).clamp(0, width as isize - 1) as usize;
                    acc += f64::from(row[enter]) - f64::from(row[leave]);
                }
            });
        for x in 0..width {
            let mut acc: f64 = 0.0;
            for dy in -r..=r {
                let sy: usize = dy.clamp(0, height as isize - 1) as usize;
                acc += f64::from(temp[sy * width + x]);
            }
            for y in 0..height {
                mask[y * width + x] = (acc / win) as f32;
                let leave: usize = (y as isize - r).clamp(0, height as isize - 1) as usize;
                let enter: usize = (y as isize + r + 1).clamp(0, height as isize - 1) as usize;
                acc += f64::from(temp[enter * width + x]) - f64::from(temp[leave * width + x]);
            }
        }
    }
}
