use super::*;

/// Evaluate the support radius of a reconstruction kernel.
///
/// # Arguments
///
/// - `ResampleFilter` - Reconstruction kernel.
///
/// # Returns
///
/// - `f32` - Kernel half-width in source pixels.
pub(crate) fn kernel_radius(filter: ResampleFilter) -> f32 {
    match filter {
        ResampleFilter::Nearest => 0.5,
        ResampleFilter::Bilinear => 1.0,
        ResampleFilter::Bicubic => 2.0,
        ResampleFilter::Lanczos3 => 3.0,
    }
}

/// Evaluate the 1D reconstruction kernel weight at normalized distance `x`.
///
/// # Arguments
///
/// - `ResampleFilter` - Reconstruction kernel.
/// - `f32` - Distance from kernel center.
///
/// # Returns
///
/// - `f32` - Filter kernel weight.
pub(crate) fn kernel_weight(filter: ResampleFilter, x: f32) -> f32 {
    let ax: f32 = x.abs();
    match filter {
        ResampleFilter::Nearest => {
            if ax < 0.5 {
                1.0
            } else {
                0.0
            }
        }
        ResampleFilter::Bilinear => (1.0 - ax).max(0.0),
        ResampleFilter::Bicubic => {
            if ax < 1.0 {
                (1.5 * ax - 2.5) * ax * ax + 1.0
            } else if ax < 2.0 {
                ((-0.5 * ax + 2.5) * ax - 4.0) * ax + 2.0
            } else {
                0.0
            }
        }
        ResampleFilter::Lanczos3 => {
            if ax < 1.0e-6 {
                1.0
            } else if ax < 3.0 {
                let px: f32 = PI * ax;
                let px3: f32 = px / 3.0;
                (px.sin() / px) * (px3.sin() / px3)
            } else {
                0.0
            }
        }
    }
}

/// Compute normalized 1D resampling taps for every destination index along an axis.
///
/// # Arguments
///
/// - `u32` - Source axis length.
/// - `u32` - Destination axis length.
/// - `ResampleFilter` - Reconstruction kernel.
///
/// # Returns
///
/// - `Vec<(usize, Vec<f32>)>` - Starting source index and normalized tap weights per destination coordinate.
pub(crate) fn axis_taps(
    src_len: u32,
    dst_len: u32,
    filter: ResampleFilter,
) -> Vec<(usize, Vec<f32>)> {
    let scale: f32 = src_len as f32 / dst_len as f32;
    let support_scale: f32 = scale.max(1.0);
    let radius: f32 = kernel_radius(filter) * support_scale;
    let max_idx: i32 = src_len as i32 - 1;
    let mut table: Vec<(usize, Vec<f32>)> = Vec::with_capacity(dst_len as usize);
    for d in 0..dst_len {
        let center: f32 = (d as f32 + 0.5) * scale - 0.5;
        if filter == ResampleFilter::Nearest {
            let idx: usize = center.round().clamp(0.0, max_idx as f32) as usize;
            table.push((idx, vec![1.0]));
            continue;
        }
        let start: i32 = (center - radius).floor().max(0.0) as i32;
        let end: i32 = (center + radius).ceil().min(max_idx as f32) as i32;
        let count: usize = (end - start + 1).max(1) as usize;
        let mut weights: Vec<f32> = Vec::with_capacity(count);
        let mut sum: f32 = 0.0;
        for s in start..=end {
            let w: f32 = kernel_weight(filter, (s as f32 - center) / support_scale);
            weights.push(w);
            sum += w;
        }
        if sum.abs() > ALPHA_EPSILON {
            for w in &mut weights {
                *w /= sum;
            }
        } else {
            weights.clear();
            let nearest: usize = center.round().clamp(0.0, max_idx as f32) as usize;
            table.push((nearest, vec![1.0]));
            continue;
        }
        table.push((start as usize, weights));
    }
    table
}

/// Sample one straight-alpha linear image using premultiplied-alpha filtering with optional anisotropic minification scaling.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source straight-alpha image.
/// - `f32` - Source X coordinate (`0.0` is center of leftmost pixel).
/// - `f32` - Source Y coordinate (`0.0` is center of topmost pixel).
/// - `(f32, f32)` - Kernel support minification scale `(scale_x, scale_y)` clamped to `1.0..=8.0`.
/// - `ResampleFilter` - Reconstruction kernel.
/// - `bool` - Whether out-of-bounds samples clamp to border (`true`) or return transparent black (`false`).
///
/// # Returns
///
/// - `[f32; 4]` - Interpolated straight-alpha linear RGBA pixel free of alpha-ringing blowup.
pub(crate) fn sample_pixel_scaled(
    image: &Rgba32FImage,
    sx: f32,
    sy: f32,
    scales: (f32, f32),
    filter: ResampleFilter,
    clamp_edge: bool,
) -> [f32; 4] {
    let w: i32 = image.width() as i32;
    let h: i32 = image.height() as i32;
    if !clamp_edge {
        let out_x: bool = sx < -0.5 || sx > w as f32 - 0.5;
        let out_y: bool = sy < -0.5 || sy > h as f32 - 0.5;
        if out_x || out_y {
            return [0.0; 4];
        }
    }
    if filter == ResampleFilter::Nearest {
        let ix: i32 = sx.round() as i32;
        let iy: i32 = sy.round() as i32;
        let inside: bool = (0..w).contains(&ix) && (0..h).contains(&iy);
        if !clamp_edge && !inside {
            return [0.0; 4];
        }
        let cx: u32 = ix.clamp(0, w - 1) as u32;
        let cy: u32 = iy.clamp(0, h - 1) as u32;
        return image.get_pixel(cx, cy).0;
    }
    let scale_x: f32 = scales.0.clamp(1.0, 8.0);
    let scale_y: f32 = scales.1.clamp(1.0, 8.0);
    let base_radius: f32 = kernel_radius(filter);
    let rx: f32 = base_radius * scale_x;
    let ry: f32 = base_radius * scale_y;
    let x0: i32 = (sx - rx).floor() as i32;
    let x1: i32 = (sx + rx).ceil() as i32;
    let y0: i32 = (sy - ry).floor() as i32;
    let y1: i32 = (sy + ry).ceil() as i32;
    let raw: &[f32] = image.as_raw();
    let stride: usize = image.width() as usize * 4;
    let mut pr: f32 = 0.0;
    let mut pg: f32 = 0.0;
    let mut pb: f32 = 0.0;
    let mut pa: f32 = 0.0;
    let mut pos_pa: f32 = 0.0;
    let mut w_sum: f32 = 0.0;
    let mut min_rgb: [f32; 3] = [f32::INFINITY; 3];
    let mut max_rgb: [f32; 3] = [f32::NEG_INFINITY; 3];
    for iy in y0..=y1 {
        let wy: f32 = kernel_weight(filter, (iy as f32 - sy) / scale_y);
        if wy == 0.0 {
            continue;
        }
        let in_y: bool = iy >= 0 && iy < h;
        let cy: usize = iy.clamp(0, h - 1) as usize;
        let row_off: usize = cy * stride;
        for ix in x0..=x1 {
            let wx: f32 = kernel_weight(filter, (ix as f32 - sx) / scale_x);
            if wx == 0.0 {
                continue;
            }
            let wt: f32 = wx * wy;
            w_sum += wt;
            if !clamp_edge && (!in_y || !(0..w).contains(&ix)) {
                continue;
            }
            let cx: usize = ix.clamp(0, w - 1) as usize;
            let idx: usize = row_off + cx * 4;
            let a: f32 = raw[idx + 3].clamp(0.0, 1.0);
            if a > ALPHA_EPSILON {
                for c in 0..3 {
                    min_rgb[c] = min_rgb[c].min(raw[idx + c]);
                    max_rgb[c] = max_rgb[c].max(raw[idx + c]);
                }
            }
            pr += raw[idx] * a * wt;
            pg += raw[idx + 1] * a * wt;
            pb += raw[idx + 2] * a * wt;
            pa += a * wt;
            if wt > 0.0 {
                pos_pa += a * wt;
            }
        }
    }
    if w_sum.abs() <= ALPHA_EPSILON {
        return [0.0; 4];
    }
    let out_a: f32 = (pa / w_sum).clamp(0.0, 1.0);
    if out_a <= ALPHA_EPSILON || pa <= ALPHA_EPSILON {
        return [0.0; 4];
    }
    let inv_pa: f32 = 1.0 / pa;
    let mut rgb: [f32; 3] = [pr * inv_pa, pg * inv_pa, pb * inv_pa];
    let has_bounds: bool = min_rgb[0].is_finite() && max_rgb[0].is_finite();
    if has_bounds && (pa < pos_pa * 0.5 || filter == ResampleFilter::Lanczos3) {
        for c in 0..3 {
            rgb[c] = rgb[c].clamp(min_rgb[c], max_rgb[c]);
        }
    }
    [rgb[0], rgb[1], rgb[2], out_a]
}

/// Sample one straight-alpha linear image using premultiplied-alpha filtering at pixel-center coordinates `(sx, sy)`.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source straight-alpha image.
/// - `f32` - Source X coordinate (`0.0` is center of leftmost pixel).
/// - `f32` - Source Y coordinate (`0.0` is center of topmost pixel).
/// - `ResampleFilter` - Reconstruction kernel.
/// - `bool` - Whether out-of-bounds samples clamp to border (`true`) or return transparent black (`false`).
///
/// # Returns
///
/// - `[f32; 4]` - Interpolated straight-alpha linear RGBA pixel.
pub(crate) fn sample_pixel(
    image: &Rgba32FImage,
    sx: f32,
    sy: f32,
    filter: ResampleFilter,
    clamp_edge: bool,
) -> [f32; 4] {
    sample_pixel_scaled(image, sx, sy, (1.0, 1.0), filter, clamp_edge)
}

/// Invert a 3x3 row-major matrix, returning `None` when singular or non-finite.
///
/// # Arguments
///
/// - `[[f64; 3]; 3]` - Input 3x3 matrix.
///
/// # Returns
///
/// - `Option<[[f64; 3]; 3]>` - Inverse matrix when nonsingular.
pub(crate) fn invert_mat3(m: [[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    let c00: f64 = m[1][1] * m[2][2] - m[1][2] * m[2][1];
    let c01: f64 = m[1][2] * m[2][0] - m[1][0] * m[2][2];
    let c02: f64 = m[1][0] * m[2][1] - m[1][1] * m[2][0];
    let det: f64 = m[0][0] * c00 + m[0][1] * c01 + m[0][2] * c02;
    if !det.is_finite() || det.abs() <= 1.0e-12 {
        return None;
    }
    let inv: f64 = 1.0 / det;
    let out: [[f64; 3]; 3] = [
        [
            c00 * inv,
            (m[0][2] * m[2][1] - m[0][1] * m[2][2]) * inv,
            (m[0][1] * m[1][2] - m[0][2] * m[1][1]) * inv,
        ],
        [
            c01 * inv,
            (m[0][0] * m[2][2] - m[0][2] * m[2][0]) * inv,
            (m[0][2] * m[1][0] - m[0][0] * m[1][2]) * inv,
        ],
        [
            c02 * inv,
            (m[0][1] * m[2][0] - m[0][0] * m[2][1]) * inv,
            (m[0][0] * m[1][1] - m[0][1] * m[1][0]) * inv,
        ],
    ];
    let finite: bool = out
        .iter()
        .all(|row: &[f64; 3]| row.iter().all(|v: &f64| v.is_finite()));
    finite.then_some(out)
}
