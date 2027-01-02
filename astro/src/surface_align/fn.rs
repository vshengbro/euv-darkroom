use super::*;

/// Measures subpixel translation via FFT phase correlation and resamples `target` onto `reference`.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Reference straight-alpha frame.
/// - `&Rgba32FImage` - Target straight-alpha frame of identical dimensions.
/// - `ResampleFilter` - Subpixel resampling kernel for warping `target`.
///
/// # Returns
///
/// - `Result<(Rgba32FImage, f32, f32, f32), String>` - `(aligned_target, dx, dy, peak_response)` or error.
pub(crate) fn align_surface_fft(
    reference: &Rgba32FImage,
    target: &Rgba32FImage,
    filter: ResampleFilter,
) -> Result<(Rgba32FImage, f32, f32, f32), String> {
    let (rw, rh): (u32, u32) = reference.dimensions();
    let (tw, th): (u32, u32) = target.dimensions();
    if rw == 0 || rh == 0 || tw == 0 || th == 0 {
        return Err(String::from(SURFACE_EMPTY_ERROR));
    }
    if rw != tw || rh != th {
        return Err(String::from(SURFACE_DIM_ERROR));
    }
    let w: usize = rw as usize;
    let h: usize = rh as usize;
    let count: usize = w * h;
    let ref_px: &[[f32; 4]] = &reference.as_raw().as_chunks::<4>().0[..count];
    let tgt_px: &[[f32; 4]] = &target.as_raw().as_chunks::<4>().0[..count];
    let ref_luma: Vec<f32> = build_normalized_luma(ref_px);
    let tgt_luma: Vec<f32> = build_normalized_luma(tgt_px);
    let (dx, dy, peak): (f32, f32, f32) =
        ImageMath::phase_correlate_subpixel(&ref_luma, &tgt_luma, w, h)?;
    let safe_dx: f64 = if dx.is_finite() { f64::from(dx) } else { 0.0 };
    let safe_dy: f64 = if dy.is_finite() { f64::from(dy) } else { 0.0 };
    let safe_peak: f32 = if peak.is_finite() { peak } else { 0.0 };
    let mut output: Rgba32FImage = Rgba32FImage::new(rw, rh);
    let dst_px: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count];
    dst_px
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, dst_row): (usize, &mut [[f32; 4]])| {
            let sy: f64 = y as f64 + safe_dy;
            for (x, slot) in dst_row.iter_mut().enumerate() {
                let sx: f64 = x as f64 + safe_dx;
                *slot = sample_rgba_filtered(tgt_px, w, h, sx, sy, filter);
            }
        });
    Ok((output, safe_dx as f32, safe_dy as f32, safe_peak))
}

/// Extracts a finite luminance plane normalized into FFT-safe range for extreme HDR scenes.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Source RGBA pixels.
///
/// # Returns
///
/// - `Vec<f32>` - Finite luminance plane scaled below `1e12` when peak exceeds HDR threshold.
fn build_normalized_luma(pixels: &[[f32; 4]]) -> Vec<f32> {
    let count: usize = pixels.len();
    let chunk: usize = (count / 16).clamp(1024, 32_768);
    let peak: f64 = pixels
        .par_chunks(chunk)
        .map(|blk: &[[f32; 4]]| {
            let mut local_max: f64 = 0.0;
            for &p in blk {
                if p[3].is_finite()
                    && p[3] > 0.0
                    && p[0].is_finite()
                    && p[1].is_finite()
                    && p[2].is_finite()
                {
                    let y: f64 = (0.2126 * f64::from(p[0])
                        + 0.7152 * f64::from(p[1])
                        + 0.0722 * f64::from(p[2]))
                    .abs();
                    if y > local_max {
                        local_max = y;
                    }
                }
            }
            local_max
        })
        .reduce(|| 0.0, f64::max);
    let inv_scale: f64 = if peak > SURFACE_HDR_SCALE_THRESHOLD {
        1.0 / peak
    } else {
        1.0
    };
    let mut luma: Vec<f32> = vec![0.0; count];
    luma.par_chunks_mut(chunk)
        .enumerate()
        .for_each(|(ci, dst): (usize, &mut [f32])| {
            let start: usize = ci * chunk;
            let src: &[[f32; 4]] = &pixels[start..start + dst.len()];
            for i in 0..dst.len() {
                let p: [f32; 4] = src[i];
                if p[3].is_finite()
                    && p[3] > 0.0
                    && p[0].is_finite()
                    && p[1].is_finite()
                    && p[2].is_finite()
                {
                    let y: f64 = (0.2126 * f64::from(p[0])
                        + 0.7152 * f64::from(p[1])
                        + 0.0722 * f64::from(p[2]))
                        * inv_scale;
                    dst[i] = y as f32;
                }
            }
        });
    luma
}

/// Samples a straight-alpha RGBA pixel buffer at subpixel coordinates in `f64` HDR-safe precision.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Row-major source pixels.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `f64` - Horizontal sample coordinate in pixel indices.
/// - `f64` - Vertical sample coordinate in pixel indices.
/// - `ResampleFilter` - Interpolation kernel.
///
/// # Returns
///
/// - `[f32; 4]` - Finite interpolated RGBA sample, or `[0.0; 4]` outside image bounds.
pub(crate) fn sample_rgba_filtered(
    src: &[[f32; 4]],
    w: usize,
    h: usize,
    x: f64,
    y: f64,
    filter: ResampleFilter,
) -> [f32; 4] {
    if !(x.is_finite() && y.is_finite() && x >= 0.0 && y >= 0.0) {
        return [0.0; 4];
    }
    let max_x: f64 = (w.saturating_sub(1)) as f64;
    let max_y: f64 = (h.saturating_sub(1)) as f64;
    if x > max_x || y > max_y {
        return [0.0; 4];
    }
    match filter {
        ResampleFilter::Nearest => {
            let ix: usize = x.round().clamp(0.0, max_x) as usize;
            let iy: usize = y.round().clamp(0.0, max_y) as usize;
            let p: [f32; 4] = sanitize_rgba(src[iy * w + ix]);
            if p[3] <= 0.0 { [0.0; 4] } else { p }
        }
        ResampleFilter::Bilinear => sample_bilinear_rgba(src, w, h, x, y),
        ResampleFilter::Bicubic => sample_separable_rgba(src, w, h, x, y, 2, false),
        ResampleFilter::Lanczos3 => sample_separable_rgba(src, w, h, x, y, 3, true),
    }
}

/// Evaluates premultiplied bilinear interpolation over four surrounding pixels in `f64` precision.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Row-major source pixels.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `f64` - Horizontal coordinate in `[0, w - 1]`.
/// - `f64` - Vertical coordinate in `[0, h - 1]`.
///
/// # Returns
///
/// - `[f32; 4]` - Finite straight-alpha bilinear sample free of hidden-RGB bleed and dark fringes.
fn sample_bilinear_rgba(src: &[[f32; 4]], w: usize, h: usize, x: f64, y: f64) -> [f32; 4] {
    let x0: usize = x.floor() as usize;
    let y0: usize = y.floor() as usize;
    let x1: usize = (x0 + 1).min(w - 1);
    let y1: usize = (y0 + 1).min(h - 1);
    let tx: f64 = x - x0 as f64;
    let ty: f64 = y - y0 as f64;
    let w00: f64 = (1.0 - tx) * (1.0 - ty);
    let w10: f64 = tx * (1.0 - ty);
    let w01: f64 = (1.0 - tx) * ty;
    let w11: f64 = tx * ty;
    let p00: [f32; 4] = sanitize_rgba(src[y0 * w + x0]);
    let p10: [f32; 4] = sanitize_rgba(src[y0 * w + x1]);
    let p01: [f32; 4] = sanitize_rgba(src[y1 * w + x0]);
    let p11: [f32; 4] = sanitize_rgba(src[y1 * w + x1]);
    let wa00: f64 = w00 * f64::from(p00[3]);
    let wa10: f64 = w10 * f64::from(p10[3]);
    let wa01: f64 = w01 * f64::from(p01[3]);
    let wa11: f64 = w11 * f64::from(p11[3]);
    let acc_a: f64 = wa00 + wa10 + wa01 + wa11;
    if acc_a <= 1.0e-6 {
        return [0.0; 4];
    }
    let inv_a: f64 = 1.0 / acc_a;
    let lim: f64 = f64::from(f32::MAX);
    let mut out: [f32; 4] = [0.0; 4];
    for ch in 0..3 {
        let v: f64 = (f64::from(p00[ch]) * wa00
            + f64::from(p10[ch]) * wa10
            + f64::from(p01[ch]) * wa01
            + f64::from(p11[ch]) * wa11)
            * inv_a;
        out[ch] = v.clamp(-lim, lim) as f32;
    }
    out[3] = acc_a.clamp(0.0, 1.0) as f32;
    out
}

/// Evaluates separable cubic or Lanczos interpolation in `f64` precision with weight normalization.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Row-major source pixels.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `f64` - Horizontal sample coordinate.
/// - `f64` - Vertical sample coordinate.
/// - `isize` - Kernel support radius (`2` for bicubic, `3` for Lanczos3).
/// - `bool` - Use 3-lobe Lanczos kernel when `true`, Catmull-Rom cubic when `false`.
///
/// # Returns
///
/// - `[f32; 4]` - Finite interpolated straight-alpha sample.
fn sample_separable_rgba(
    src: &[[f32; 4]],
    w: usize,
    h: usize,
    x: f64,
    y: f64,
    radius: isize,
    is_lanczos: bool,
) -> [f32; 4] {
    let margin: f64 = (radius - 1).max(1) as f64;
    let near_x_edge: bool = x < margin || x > (w.saturating_sub(1)) as f64 - margin;
    let near_y_edge: bool = y < margin || y > (h.saturating_sub(1)) as f64 - margin;
    if near_x_edge || near_y_edge {
        return sample_bilinear_rgba(src, w, h, x, y);
    }
    let ix: isize = x.floor() as isize;
    let iy: isize = y.floor() as isize;
    let w_last: isize = (w - 1) as isize;
    let h_last: isize = (h - 1) as isize;
    let mut acc: [f64; 4] = [0.0; 4];
    let mut w_sum: f64 = 0.0;
    let mut wy_arr: [f64; 6] = [0.0; 6];
    let mut wx_arr: [f64; 6] = [0.0; 6];
    let taps: usize = (radius * 2) as usize;
    for k in 0..taps {
        let off: isize = k as isize - radius + 1;
        let dx: f64 = x - (ix + off) as f64;
        let dy: f64 = y - (iy + off) as f64;
        wx_arr[k] = if is_lanczos {
            lanczos3_weight(dx)
        } else {
            catmull_rom_weight(dx)
        };
        wy_arr[k] = if is_lanczos {
            lanczos3_weight(dy)
        } else {
            catmull_rom_weight(dy)
        };
    }
    for (ky, &wy) in wy_arr.iter().enumerate().take(taps) {
        let sy: usize = (iy + ky as isize - radius + 1).clamp(0, h_last) as usize;
        let row: usize = sy * w;
        for (kx, &wx) in wx_arr.iter().enumerate().take(taps) {
            let sx: usize = (ix + kx as isize - radius + 1).clamp(0, w_last) as usize;
            let weight: f64 = wx * wy;
            let p: [f32; 4] = sanitize_rgba(src[row + sx]);
            let wa: f64 = weight * f64::from(p[3]);
            acc[0] += f64::from(p[0]) * wa;
            acc[1] += f64::from(p[1]) * wa;
            acc[2] += f64::from(p[2]) * wa;
            acc[3] += wa;
            w_sum += weight;
        }
    }
    if w_sum.abs() <= 1.0e-12 || acc[3] <= 1.0e-6 {
        return [0.0; 4];
    }
    let inv_a: f64 = 1.0 / acc[3];
    let lim: f64 = f64::from(f32::MAX);
    [
        (acc[0] * inv_a).clamp(-lim, lim) as f32,
        (acc[1] * inv_a).clamp(-lim, lim) as f32,
        (acc[2] * inv_a).clamp(-lim, lim) as f32,
        (acc[3] / w_sum).clamp(0.0, 1.0) as f32,
    ]
}

/// Evaluates the Catmull-Rom cubic interpolation kernel at distance `t`.
///
/// # Arguments
///
/// - `f64` - Signed sample offset.
///
/// # Returns
///
/// - `f64` - Kernel weight.
fn catmull_rom_weight(t: f64) -> f64 {
    let a: f64 = t.abs();
    if a < 1.0 {
        (1.5 * a - 2.5) * a * a + 1.0
    } else if a < 2.0 {
        ((-0.5 * a + 2.5) * a - 4.0) * a + 2.0
    } else {
        0.0
    }
}

/// Evaluates the 3-lobe Lanczos interpolation kernel at distance `t`.
///
/// # Arguments
///
/// - `f64` - Signed sample offset.
///
/// # Returns
///
/// - `f64` - Kernel weight.
fn lanczos3_weight(t: f64) -> f64 {
    let a: f64 = t.abs();
    if a < 1.0e-9 {
        return 1.0;
    }
    if a >= 3.0 {
        return 0.0;
    }
    let x: f64 = PI * a;
    let x3: f64 = x / 3.0;
    (x.sin() / x) * (x3.sin() / x3)
}

/// Sanitizes non-finite RGBA channels to zero and clamps alpha into `[0, 1]`.
///
/// # Arguments
///
/// - `[f32; 4]` - Source pixel.
///
/// # Returns
///
/// - `[f32; 4]` - Finite RGBA pixel.
fn sanitize_rgba(p: [f32; 4]) -> [f32; 4] {
    let ok: bool = p[0].is_finite() && p[1].is_finite() && p[2].is_finite() && p[3].is_finite();
    if ok {
        [p[0], p[1], p[2], p[3].clamp(0.0, 1.0)]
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
