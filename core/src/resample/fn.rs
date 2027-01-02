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

/// Return the cached 4097-entry Lanczos-3 lookup table over `[0, 3]`.
///
/// # Returns
///
/// - `&'static [f32; LANCZOS3_LUT_LEN]` - Static Lanczos-3 kernel table.
pub(crate) fn lanczos3_lut() -> &'static [f32; LANCZOS3_LUT_LEN] {
    LANCZOS3_LUT.get_or_init(|| {
        let mut vec_table: Vec<f32> = vec![0.0; LANCZOS3_LUT_LEN];
        vec_table[0] = 1.0;
        for (i, slot) in vec_table.iter_mut().enumerate().skip(1) {
            let ax: f64 = 3.0 * (i as f64) / (LANCZOS3_LUT_STEPS as f64);
            if ax < 3.0 {
                let px: f64 = f64::from(PI) * ax;
                let px3: f64 = px / 3.0;
                *slot = ((px.sin() / px) * (px3.sin() / px3)) as f32;
            }
        }
        vec_table[LANCZOS3_LUT_STEPS] = 0.0;
        match vec_table.into_boxed_slice().try_into() {
            Ok(arr) => arr,
            Err(_) => unreachable!(),
        }
    })
}

/// Evaluate Lanczos-3 kernel weight at non-negative distance `ax` via cached LUT without `sin`.
///
/// # Arguments
///
/// - `f32` - Non-negative distance from kernel center.
/// - `&[f32; LANCZOS3_LUT_LEN]` - Pre-fetched Lanczos-3 lookup table.
///
/// # Returns
///
/// - `f32` - Interpolated Lanczos-3 kernel weight.
pub(crate) fn lanczos3_weight_fast(ax: f32, lut: &[f32; LANCZOS3_LUT_LEN]) -> f32 {
    if ax >= 3.0 {
        return 0.0;
    }
    let pos: f32 = ax * LANCZOS3_LUT_SCALE;
    let idx: usize = (pos as usize).min(LANCZOS3_LUT_STEPS - 1);
    let frac: f32 = pos - idx as f32;
    lut[idx] + (lut[idx + 1] - lut[idx]) * frac
}

/// Evaluate the 1D reconstruction kernel weight at normalized distance `x` using cached LUTs.
///
/// # Arguments
///
/// - `ResampleFilter` - Reconstruction kernel.
/// - `f32` - Distance from kernel center.
/// - `&[f32; LANCZOS3_LUT_LEN]` - Pre-fetched Lanczos-3 lookup table.
///
/// # Returns
///
/// - `f32` - Filter kernel weight.
pub(crate) fn kernel_weight_fast(
    filter: ResampleFilter,
    x: f32,
    lut: &[f32; LANCZOS3_LUT_LEN],
) -> f32 {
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
        ResampleFilter::Lanczos3 => lanczos3_weight_fast(ax, lut),
    }
}

/// Compute a flattened cache-contiguous 1D resampling weight table for one axis.
///
/// # Arguments
///
/// - `u32` - Source axis length.
/// - `u32` - Destination axis length.
/// - `ResampleFilter` - Reconstruction kernel.
///
/// # Returns
///
/// - `AxisTapTable` - Flat tap descriptors and normalized weights for every destination index.
pub(crate) fn build_axis_taps(src_len: u32, dst_len: u32, filter: ResampleFilter) -> AxisTapTable {
    let scale: f32 = src_len as f32 / dst_len as f32;
    let support_scale: f32 = scale.max(1.0);
    let inv_support: f32 = 1.0 / support_scale;
    let radius: f32 = kernel_radius(filter) * support_scale;
    let max_idx: i32 = src_len as i32 - 1;
    let lut: &'static [f32; LANCZOS3_LUT_LEN] = lanczos3_lut();
    let est_taps: usize = (radius.ceil() as usize * 2 + 2).max(1);
    let mut taps: Vec<AxisTap> = Vec::with_capacity(dst_len as usize);
    let mut weights: Vec<f32> = Vec::with_capacity(dst_len as usize * est_taps);
    for d in 0..dst_len {
        let center: f32 = (d as f32 + 0.5) * scale - 0.5;
        let offset: usize = weights.len();
        if filter == ResampleFilter::Nearest {
            let idx: usize = center.round().clamp(0.0, max_idx as f32) as usize;
            weights.push(1.0);
            taps.push(AxisTap {
                start: idx,
                offset,
                len: 1,
            });
            continue;
        }
        let start: i32 = (center - radius).floor().max(0.0) as i32;
        let end: i32 = (center + radius).ceil().min(max_idx as f32) as i32;
        let mut sum: f32 = 0.0;
        for s in start..=end {
            let w: f32 = kernel_weight_fast(filter, (s as f32 - center) * inv_support, lut);
            weights.push(w);
            sum += w;
        }
        if sum.abs() > ALPHA_EPSILON {
            let inv_sum: f32 = 1.0 / sum;
            for w in &mut weights[offset..] {
                *w *= inv_sum;
            }
            let mut trim_left: usize = 0;
            let raw_len: usize = weights.len() - offset;
            while trim_left + 1 < raw_len && weights[offset + trim_left] == 0.0 {
                trim_left += 1;
            }
            let mut trim_right: usize = raw_len;
            while trim_right > trim_left + 1 && weights[offset + trim_right - 1] == 0.0 {
                trim_right -= 1;
            }
            if trim_left > 0 {
                weights.copy_within(offset + trim_left..offset + trim_right, offset);
            }
            let final_len: usize = trim_right - trim_left;
            weights.truncate(offset + final_len);
            taps.push(AxisTap {
                start: start as usize + trim_left,
                offset,
                len: final_len,
            });
        } else {
            weights.truncate(offset);
            let nearest: usize = center.round().clamp(0.0, max_idx as f32) as usize;
            weights.push(1.0);
            taps.push(AxisTap {
                start: nearest,
                offset,
                len: 1,
            });
        }
    }
    AxisTapTable { taps, weights }
}

/// Resize an image using single-pass nearest-neighbor row gathering in parallel.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Validated source image.
/// - `u32` - Target width.
/// - `u32` - Target height.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Nearest-neighbor resized image.
pub(crate) fn resize_nearest_fast(
    image: &Rgba32FImage,
    width: u32,
    height: u32,
) -> Result<Rgba32FImage, String> {
    let src_w: u32 = image.width();
    let src_h: u32 = image.height();
    let scale_x: f32 = src_w as f32 / width as f32;
    let scale_y: f32 = src_h as f32 / height as f32;
    let max_x: f32 = (src_w - 1) as f32;
    let max_y: f32 = (src_h - 1) as f32;
    let x_map: Vec<usize> = (0..width)
        .map(|dx: u32| {
            (((dx as f32 + 0.5) * scale_x - 0.5)
                .round()
                .clamp(0.0, max_x) as usize)
                * 4
        })
        .collect();
    let y_map: Vec<usize> = (0..height)
        .map(|dy: u32| {
            ((dy as f32 + 0.5) * scale_y - 0.5)
                .round()
                .clamp(0.0, max_y) as usize
        })
        .collect();
    let src_raw: &[f32] = image.as_raw();
    let src_stride: usize = src_w as usize * 4;
    let dst_stride: usize = width as usize * 4;
    let mut out_raw: Vec<f32> = vec![0.0; height as usize * dst_stride];
    let dst_pixels: usize = width as usize * height as usize;
    if dst_pixels >= RESAMPLE_PAR_THRESHOLD {
        let strip_floats: usize = RESIZE_STRIP_ROWS * dst_stride;
        out_raw.par_chunks_mut(strip_floats).enumerate().for_each(
            |(strip_idx, strip): (usize, &mut [f32])| {
                let y0: usize = strip_idx * RESIZE_STRIP_ROWS;
                for (local_y, dst_row) in strip.chunks_exact_mut(dst_stride).enumerate() {
                    let sy: usize = y_map[y0 + local_y];
                    let src_row: &[f32] = &src_raw[sy * src_stride..(sy + 1) * src_stride];
                    for (dst_px, &sx_off) in
                        dst_row.as_chunks_mut::<4>().0.iter_mut().zip(x_map.iter())
                    {
                        dst_px[0] = src_row[sx_off];
                        dst_px[1] = src_row[sx_off + 1];
                        dst_px[2] = src_row[sx_off + 2];
                        dst_px[3] = src_row[sx_off + 3];
                    }
                }
            },
        );
    } else {
        for (dy, dst_row) in out_raw.chunks_exact_mut(dst_stride).enumerate() {
            let sy: usize = y_map[dy];
            let src_row: &[f32] = &src_raw[sy * src_stride..(sy + 1) * src_stride];
            for (dst_px, &sx_off) in dst_row.as_chunks_mut::<4>().0.iter_mut().zip(x_map.iter()) {
                dst_px[0] = src_row[sx_off];
                dst_px[1] = src_row[sx_off + 1];
                dst_px[2] = src_row[sx_off + 2];
                dst_px[3] = src_row[sx_off + 3];
            }
        }
    }
    Rgba32FImage::from_raw(width, height, out_raw).ok_or_else(|| ERROR_ZERO_TARGET.to_owned())
}

/// Convolve one horizontal row of opaque RGBA pixels without premultiply overhead.
///
/// # Arguments
///
/// - `&[f32]` - Source row (`src_w * 4`).
/// - `&mut [f32]` - Intermediate row (`dst_w * 4`).
/// - `&AxisTapTable` - Horizontal tap table.
fn convolve_row_h_opaque(src_row: &[f32], dst_row: &mut [f32], x_table: &AxisTapTable) {
    let src_px: &[[f32; 4]] = src_row.as_chunks::<4>().0;
    let dst_px: &mut [[f32; 4]] = dst_row.as_chunks_mut::<4>().0;
    for (out, tap) in dst_px.iter_mut().zip(x_table.taps.iter()) {
        let w_slice: &[f32] = &x_table.weights[tap.offset..tap.offset + tap.len];
        let src_slice: &[[f32; 4]] = &src_px[tap.start..tap.start + tap.len];
        let mut acc: [f32; 4] = [0.0; 4];
        for (px, &wt) in src_slice.iter().zip(w_slice.iter()) {
            acc[0] += px[0] * wt;
            acc[1] += px[1] * wt;
            acc[2] += px[2] * wt;
            acc[3] += px[3] * wt;
        }
        out[0] = acc[0];
        out[1] = acc[1];
        out[2] = acc[2];
        out[3] = 1.0;
    }
}

/// Convolve one horizontal row with premultiplied alpha using a reusable scratch row.
///
/// # Arguments
///
/// - `&[f32]` - Source straight-alpha row (`src_w * 4`).
/// - `&mut [f32]` - Reusable scratch buffer (`src_w * 4`).
/// - `&mut [f32]` - Intermediate premultiplied row (`dst_w * 4`).
/// - `&AxisTapTable` - Horizontal tap table.
fn convolve_row_h_alpha(
    src_row: &[f32],
    premul_row: &mut [f32],
    dst_row: &mut [f32],
    x_table: &AxisTapTable,
) {
    let src_px: &[[f32; 4]] = src_row.as_chunks::<4>().0;
    let premul_px: &mut [[f32; 4]] = premul_row.as_chunks_mut::<4>().0;
    for (dst_p, src_p) in premul_px.iter_mut().zip(src_px.iter()) {
        let a: f32 = src_p[3].clamp(0.0, 1.0);
        dst_p[0] = src_p[0] * a;
        dst_p[1] = src_p[1] * a;
        dst_p[2] = src_p[2] * a;
        dst_p[3] = a;
    }
    let dst_px: &mut [[f32; 4]] = dst_row.as_chunks_mut::<4>().0;
    for (out, tap) in dst_px.iter_mut().zip(x_table.taps.iter()) {
        let w_slice: &[f32] = &x_table.weights[tap.offset..tap.offset + tap.len];
        let src_slice: &[[f32; 4]] = &premul_px[tap.start..tap.start + tap.len];
        let mut acc: [f32; 4] = [0.0; 4];
        for (px, &wt) in src_slice.iter().zip(w_slice.iter()) {
            acc[0] += px[0] * wt;
            acc[1] += px[1] * wt;
            acc[2] += px[2] * wt;
            acc[3] += px[3] * wt;
        }
        *out = acc;
    }
}

/// Convolve one vertical destination row for opaque images without any alpha divisions.
///
/// # Arguments
///
/// - `&[f32]` - Horizontal intermediate buffer (`span_rows * mid_stride`).
/// - `(usize, usize)` - Intermediate row layout `(mid_y_base, mid_stride)`.
/// - `&AxisTap` - Vertical tap descriptor for this destination row.
/// - `&[f32]` - Normalized vertical tap weights.
/// - `bool` - Whether Lanczos-3 anti-ringing clamping is active.
/// - `&mut (&mut [f32], &mut [f32])` - Reusable `(min, max)` bounds scratch (`mid_stride`) when clamping.
/// - `&mut [f32]` - Destination RGBA row (`mid_stride`).
fn convolve_row_v_opaque(
    mid: &[f32],
    mid_layout: (usize, usize),
    tap: &AxisTap,
    w_slice: &[f32],
    clamp_ringing: bool,
    bounds: &mut (&mut [f32], &mut [f32]),
    dst_row: &mut [f32],
) {
    let (mid_y_base, mid_stride): (usize, usize) = mid_layout;
    if clamp_ringing {
        for (k, &wt) in w_slice.iter().enumerate() {
            let mid_off: usize = (tap.start - mid_y_base + k) * mid_stride;
            let mid_row: &[f32] = &mid[mid_off..mid_off + mid_stride];
            if k == 0 {
                for (((d, &m), lo), hi) in dst_row
                    .iter_mut()
                    .zip(mid_row.iter())
                    .zip(bounds.0.iter_mut())
                    .zip(bounds.1.iter_mut())
                {
                    *d = m * wt;
                    *lo = m;
                    *hi = m;
                }
            } else {
                for (((d, &m), lo), hi) in dst_row
                    .iter_mut()
                    .zip(mid_row.iter())
                    .zip(bounds.0.iter_mut())
                    .zip(bounds.1.iter_mut())
                {
                    *d += m * wt;
                    *lo = (*lo).min(m);
                    *hi = (*hi).max(m);
                }
            }
        }
        for ((d, &lo), &hi) in dst_row.iter_mut().zip(bounds.0.iter()).zip(bounds.1.iter()) {
            *d = (*d).clamp(lo, hi);
        }
        for px in dst_row.as_chunks_mut::<4>().0.iter_mut() {
            px[3] = 1.0;
        }
    } else {
        for (k, &wt) in w_slice.iter().enumerate() {
            let mid_off: usize = (tap.start - mid_y_base + k) * mid_stride;
            let mid_row: &[f32] = &mid[mid_off..mid_off + mid_stride];
            if k == 0 {
                for (d, &m) in dst_row.iter_mut().zip(mid_row.iter()) {
                    *d = m * wt;
                }
            } else {
                for (d, &m) in dst_row.iter_mut().zip(mid_row.iter()) {
                    *d += m * wt;
                }
            }
        }
        for px in dst_row.as_chunks_mut::<4>().0.iter_mut() {
            px[3] = 1.0;
        }
    }
}

/// Convolve one vertical destination row for alpha-bearing images with premultiplied unpremultiplication.
///
/// # Arguments
///
/// - `&[f32]` - Horizontal intermediate premultiplied buffer.
/// - `(usize, usize)` - Intermediate row layout `(mid_y_base, mid_stride)`.
/// - `&AxisTap` - Vertical tap descriptor.
/// - `&[f32]` - Normalized vertical tap weights.
/// - `bool` - Whether Lanczos-3 anti-ringing clamping is active.
/// - `&mut (&mut [f32], &mut [f32])` - Reusable `(min, max)` RGB bounds scratch (`width * 3`).
/// - `&mut [f32]` - Destination straight-alpha row (`mid_stride`).
fn convolve_row_v_alpha(
    mid: &[f32],
    mid_layout: (usize, usize),
    tap: &AxisTap,
    w_slice: &[f32],
    clamp_ringing: bool,
    bounds: &mut (&mut [f32], &mut [f32]),
    dst_row: &mut [f32],
) {
    let (mid_y_base, mid_stride): (usize, usize) = mid_layout;
    if clamp_ringing {
        bounds.0.fill(f32::INFINITY);
        bounds.1.fill(f32::NEG_INFINITY);
        for (k, &wt) in w_slice.iter().enumerate() {
            let mid_off: usize = (tap.start - mid_y_base + k) * mid_stride;
            let mid_row: &[f32] = &mid[mid_off..mid_off + mid_stride];
            if k == 0 {
                for (d, &m) in dst_row.iter_mut().zip(mid_row.iter()) {
                    *d = m * wt;
                }
            } else {
                for (d, &m) in dst_row.iter_mut().zip(mid_row.iter()) {
                    *d += m * wt;
                }
            }
            for ((m_px, min_px), max_px) in mid_row
                .as_chunks::<4>()
                .0
                .iter()
                .zip(bounds.0.as_chunks_mut::<3>().0.iter_mut())
                .zip(bounds.1.as_chunks_mut::<3>().0.iter_mut())
            {
                let tap_a: f32 = m_px[3];
                if tap_a > ALPHA_EPSILON {
                    let inv_tap: f32 = 1.0 / tap_a;
                    let r: f32 = m_px[0] * inv_tap;
                    let g: f32 = m_px[1] * inv_tap;
                    let b: f32 = m_px[2] * inv_tap;
                    min_px[0] = min_px[0].min(r);
                    min_px[1] = min_px[1].min(g);
                    min_px[2] = min_px[2].min(b);
                    max_px[0] = max_px[0].max(r);
                    max_px[1] = max_px[1].max(g);
                    max_px[2] = max_px[2].max(b);
                }
            }
        }
        for ((d_px, min_px), max_px) in dst_row
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(bounds.0.as_chunks::<3>().0.iter())
            .zip(bounds.1.as_chunks::<3>().0.iter())
        {
            let pa: f32 = d_px[3];
            let out_a: f32 = pa.clamp(0.0, 1.0);
            if out_a > ALPHA_EPSILON && pa > ALPHA_EPSILON {
                let inv: f32 = 1.0 / pa;
                let mut r: f32 = d_px[0] * inv;
                let mut g: f32 = d_px[1] * inv;
                let mut b: f32 = d_px[2] * inv;
                if min_px[0].is_finite() && max_px[0].is_finite() {
                    r = r.clamp(min_px[0], max_px[0]);
                    g = g.clamp(min_px[1], max_px[1]);
                    b = b.clamp(min_px[2], max_px[2]);
                }
                d_px[0] = r;
                d_px[1] = g;
                d_px[2] = b;
                d_px[3] = out_a;
            } else {
                *d_px = [0.0; 4];
            }
        }
    } else {
        for (k, &wt) in w_slice.iter().enumerate() {
            let mid_off: usize = (tap.start - mid_y_base + k) * mid_stride;
            let mid_row: &[f32] = &mid[mid_off..mid_off + mid_stride];
            if k == 0 {
                for (d, &m) in dst_row.iter_mut().zip(mid_row.iter()) {
                    *d = m * wt;
                }
            } else {
                for (d, &m) in dst_row.iter_mut().zip(mid_row.iter()) {
                    *d += m * wt;
                }
            }
        }
        for d_px in dst_row.as_chunks_mut::<4>().0.iter_mut() {
            let pa: f32 = d_px[3];
            let out_a: f32 = pa.clamp(0.0, 1.0);
            if out_a > ALPHA_EPSILON && pa > ALPHA_EPSILON {
                let inv: f32 = 1.0 / pa;
                d_px[0] *= inv;
                d_px[1] *= inv;
                d_px[2] *= inv;
                d_px[3] = out_a;
            } else {
                *d_px = [0.0; 4];
            }
        }
    }
}

/// Compute the inclusive-exclusive source row range `[sy_min, sy_max)` needed by destination rows `dy0..dy1`.
///
/// # Arguments
///
/// - `&[AxisTap]` - Vertical tap table slice.
/// - `usize` - First destination row index.
/// - `usize` - Exclusive last destination row index.
///
/// # Returns
///
/// - `(usize, usize)` - `(sy_min, sy_max)` source row bounds.
fn strip_source_span(y_taps: &[AxisTap], dy0: usize, dy1: usize) -> (usize, usize) {
    let mut sy_min: usize = usize::MAX;
    let mut sy_max: usize = 0;
    for tap in &y_taps[dy0..dy1] {
        sy_min = sy_min.min(tap.start);
        sy_max = sy_max.max(tap.start + tap.len);
    }
    (sy_min, sy_max)
}

/// Resize an image using L2-cache strip-fused 2-pass separable filtering with opaque fast paths.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Validated source image.
/// - `u32` - Target width.
/// - `u32` - Target height.
/// - `ResampleFilter` - Reconstruction kernel (`Bilinear`, `Bicubic`, or `Lanczos3`).
/// - `bool` - Whether all source pixels have alpha equal to `1.0`.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Resized straight-alpha image.
pub(crate) fn resize_separable_fast(
    image: &Rgba32FImage,
    width: u32,
    height: u32,
    filter: ResampleFilter,
    all_opaque: bool,
) -> Result<Rgba32FImage, String> {
    let src_w: u32 = image.width();
    let src_h: u32 = image.height();
    let x_table: AxisTapTable = build_axis_taps(src_w, width, filter);
    let y_table: AxisTapTable = build_axis_taps(src_h, height, filter);
    let src_raw: &[f32] = image.as_raw();
    let src_stride: usize = src_w as usize * 4;
    let mid_stride: usize = width as usize * 4;
    let dst_pixels: usize = width as usize * height as usize;
    let clamp_ringing: bool = filter == ResampleFilter::Lanczos3;
    let scratch_len: usize = if clamp_ringing {
        if all_opaque {
            mid_stride
        } else {
            width as usize * 3
        }
    } else {
        0
    };
    let mut max_span: usize = 0;
    let mut dy_cursor: usize = 0;
    while dy_cursor < height as usize {
        let dy_end: usize = (dy_cursor + RESIZE_STRIP_ROWS).min(height as usize);
        let (sy0, sy1): (usize, usize) = strip_source_span(&y_table.taps, dy_cursor, dy_end);
        max_span = max_span.max(sy1.saturating_sub(sy0));
        dy_cursor = dy_end;
    }
    let mut out_raw: Vec<f32> = vec![0.0; height as usize * mid_stride];
    if dst_pixels >= RESAMPLE_PAR_THRESHOLD && max_span <= RESIZE_MAX_STRIP_SPAN {
        let strip_floats: usize = RESIZE_STRIP_ROWS * mid_stride;
        let init_mid: usize = max_span * mid_stride;
        let init_premul: usize = if all_opaque { 0 } else { src_stride };
        out_raw
            .par_chunks_mut(strip_floats)
            .enumerate()
            .for_each_init(
                || {
                    (
                        vec![0.0_f32; init_mid],
                        vec![0.0_f32; init_premul],
                        vec![0.0_f32; scratch_len],
                        vec![0.0_f32; scratch_len],
                    )
                },
                |bufs: &mut (Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>),
                 (strip_idx, strip): (usize, &mut [f32])| {
                    let dy0: usize = strip_idx * RESIZE_STRIP_ROWS;
                    let strip_rows: usize = strip.len() / mid_stride;
                    let (sy0, sy1): (usize, usize) =
                        strip_source_span(&y_table.taps, dy0, dy0 + strip_rows);
                    let span_rows: usize = sy1 - sy0;
                    let mid_slice: &mut [f32] = &mut bufs.0[..span_rows * mid_stride];
                    if all_opaque {
                        for (local_sy, mid_row) in
                            mid_slice.chunks_exact_mut(mid_stride).enumerate()
                        {
                            let sy: usize = sy0 + local_sy;
                            let src_row: &[f32] = &src_raw[sy * src_stride..(sy + 1) * src_stride];
                            convolve_row_h_opaque(src_row, mid_row, &x_table);
                        }
                    } else {
                        for (local_sy, mid_row) in
                            mid_slice.chunks_exact_mut(mid_stride).enumerate()
                        {
                            let sy: usize = sy0 + local_sy;
                            let src_row: &[f32] = &src_raw[sy * src_stride..(sy + 1) * src_stride];
                            convolve_row_h_alpha(src_row, &mut bufs.1, mid_row, &x_table);
                        }
                    }
                    for (local_y, dst_row) in strip.chunks_exact_mut(mid_stride).enumerate() {
                        let dy: usize = dy0 + local_y;
                        let tap: &AxisTap = &y_table.taps[dy];
                        let w_slice: &[f32] = &y_table.weights[tap.offset..tap.offset + tap.len];
                        let mut pair: (&mut [f32], &mut [f32]) = (&mut bufs.2, &mut bufs.3);
                        if all_opaque {
                            convolve_row_v_opaque(
                                mid_slice,
                                (sy0, mid_stride),
                                tap,
                                w_slice,
                                clamp_ringing,
                                &mut pair,
                                dst_row,
                            );
                        } else {
                            convolve_row_v_alpha(
                                mid_slice,
                                (sy0, mid_stride),
                                tap,
                                w_slice,
                                clamp_ringing,
                                &mut pair,
                                dst_row,
                            );
                        }
                    }
                },
            );
        return Rgba32FImage::from_raw(width, height, out_raw)
            .ok_or_else(|| ERROR_ZERO_TARGET.to_owned());
    }
    let mid_pixels: usize = width as usize * src_h as usize;
    let mut mid: Vec<f32> = vec![0.0; src_h as usize * mid_stride];
    if mid_pixels >= RESAMPLE_PAR_THRESHOLD {
        let strip_floats: usize = RESIZE_STRIP_ROWS * mid_stride;
        if all_opaque {
            mid.par_chunks_mut(strip_floats).enumerate().for_each(
                |(strip_idx, strip): (usize, &mut [f32])| {
                    let y0: usize = strip_idx * RESIZE_STRIP_ROWS;
                    for (local_y, dst_row) in strip.chunks_exact_mut(mid_stride).enumerate() {
                        let y: usize = y0 + local_y;
                        let src_row: &[f32] = &src_raw[y * src_stride..(y + 1) * src_stride];
                        convolve_row_h_opaque(src_row, dst_row, &x_table);
                    }
                },
            );
        } else {
            mid.par_chunks_mut(strip_floats).enumerate().for_each_init(
                || vec![0.0_f32; src_stride],
                |premul_row: &mut Vec<f32>, (strip_idx, strip): (usize, &mut [f32])| {
                    let y0: usize = strip_idx * RESIZE_STRIP_ROWS;
                    for (local_y, dst_row) in strip.chunks_exact_mut(mid_stride).enumerate() {
                        let y: usize = y0 + local_y;
                        let src_row: &[f32] = &src_raw[y * src_stride..(y + 1) * src_stride];
                        convolve_row_h_alpha(src_row, premul_row, dst_row, &x_table);
                    }
                },
            );
        }
    } else if all_opaque {
        for (y, dst_row) in mid.chunks_exact_mut(mid_stride).enumerate() {
            let src_row: &[f32] = &src_raw[y * src_stride..(y + 1) * src_stride];
            convolve_row_h_opaque(src_row, dst_row, &x_table);
        }
    } else {
        let mut premul_row: Vec<f32> = vec![0.0; src_stride];
        for (y, dst_row) in mid.chunks_exact_mut(mid_stride).enumerate() {
            let src_row: &[f32] = &src_raw[y * src_stride..(y + 1) * src_stride];
            convolve_row_h_alpha(src_row, &mut premul_row, dst_row, &x_table);
        }
    }
    if dst_pixels >= RESAMPLE_PAR_THRESHOLD {
        let strip_floats: usize = RESIZE_STRIP_ROWS * mid_stride;
        out_raw
            .par_chunks_mut(strip_floats)
            .enumerate()
            .for_each_init(
                || (vec![0.0_f32; scratch_len], vec![0.0_f32; scratch_len]),
                |scratch: &mut (Vec<f32>, Vec<f32>), (strip_idx, strip): (usize, &mut [f32])| {
                    let y0: usize = strip_idx * RESIZE_STRIP_ROWS;
                    for (local_y, dst_row) in strip.chunks_exact_mut(mid_stride).enumerate() {
                        let dy: usize = y0 + local_y;
                        let tap: &AxisTap = &y_table.taps[dy];
                        let w_slice: &[f32] = &y_table.weights[tap.offset..tap.offset + tap.len];
                        let mut pair: (&mut [f32], &mut [f32]) = (&mut scratch.0, &mut scratch.1);
                        if all_opaque {
                            convolve_row_v_opaque(
                                &mid,
                                (0, mid_stride),
                                tap,
                                w_slice,
                                clamp_ringing,
                                &mut pair,
                                dst_row,
                            );
                        } else {
                            convolve_row_v_alpha(
                                &mid,
                                (0, mid_stride),
                                tap,
                                w_slice,
                                clamp_ringing,
                                &mut pair,
                                dst_row,
                            );
                        }
                    }
                },
            );
    } else {
        let mut scratch_lo: Vec<f32> = vec![0.0; scratch_len];
        let mut scratch_hi: Vec<f32> = vec![0.0; scratch_len];
        for (dy, dst_row) in out_raw.chunks_exact_mut(mid_stride).enumerate() {
            let tap: &AxisTap = &y_table.taps[dy];
            let w_slice: &[f32] = &y_table.weights[tap.offset..tap.offset + tap.len];
            let mut pair: (&mut [f32], &mut [f32]) = (&mut scratch_lo, &mut scratch_hi);
            if all_opaque {
                convolve_row_v_opaque(
                    &mid,
                    (0, mid_stride),
                    tap,
                    w_slice,
                    clamp_ringing,
                    &mut pair,
                    dst_row,
                );
            } else {
                convolve_row_v_alpha(
                    &mid,
                    (0, mid_stride),
                    tap,
                    w_slice,
                    clamp_ringing,
                    &mut pair,
                    dst_row,
                );
            }
        }
    }
    Rgba32FImage::from_raw(width, height, out_raw).ok_or_else(|| ERROR_ZERO_TARGET.to_owned())
}

/// Premultiply an entire straight-alpha RGBA32F image into a flat float buffer in parallel.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source straight-alpha image.
///
/// # Returns
///
/// - `Vec<f32>` - Packed premultiplied `[r*a, g*a, b*a, a]` float buffer.
pub(crate) fn premultiply_image_raw(image: &Rgba32FImage) -> Vec<f32> {
    let src: &[f32] = image.as_raw();
    let mut premul: Vec<f32> = vec![0.0; src.len()];
    let chunk_elems: usize = RESAMPLE_PAR_THRESHOLD * 4;
    if src.len() >= chunk_elems {
        premul
            .par_chunks_mut(chunk_elems)
            .zip(src.par_chunks(chunk_elems))
            .for_each(|(dst_c, src_c): (&mut [f32], &[f32])| {
                for (d, s) in dst_c
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(src_c.as_chunks::<4>().0.iter())
                {
                    let a: f32 = s[3].clamp(0.0, 1.0);
                    d[0] = s[0] * a;
                    d[1] = s[1] * a;
                    d[2] = s[2] * a;
                    d[3] = a;
                }
            });
    } else {
        for (d, s) in premul
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(src.as_chunks::<4>().0.iter())
        {
            let a: f32 = s[3].clamp(0.0, 1.0);
            d[0] = s[0] * a;
            d[1] = s[1] * a;
            d[2] = s[2] * a;
            d[3] = a;
        }
    }
    premul
}

/// Sample one opaque pixel using unrolled unit-scale bilinear filtering without alpha divisions.
///
/// # Arguments
///
/// - `&[f32]` - Opaque RGBA float buffer (`alpha == 1.0`).
/// - `i32` - Source width.
/// - `i32` - Source height.
/// - `usize` - Row stride in floats (`width * 4`).
/// - `f32` - Continuous source X coordinate.
/// - `f32` - Continuous source Y coordinate.
///
/// # Returns
///
/// - `[f32; 4]` - Interpolated RGBA pixel (`clamp_edge = false`).
pub(crate) fn sample_bilinear_opaque_unit(
    src: &[f32],
    w: i32,
    h: i32,
    stride: usize,
    sx: f32,
    sy: f32,
) -> [f32; 4] {
    if !sx.is_finite() || !sy.is_finite() {
        return [0.0; 4];
    }
    let out_x: bool = sx < -0.5 || sx > w as f32 - 0.5;
    let out_y: bool = sy < -0.5 || sy > h as f32 - 0.5;
    if out_x || out_y {
        return [0.0; 4];
    }
    let ix0: i32 = sx.floor() as i32;
    let iy0: i32 = sy.floor() as i32;
    let fx: f32 = sx - ix0 as f32;
    let fy: f32 = sy - iy0 as f32;
    let omx: f32 = 1.0 - fx;
    let omy: f32 = 1.0 - fy;
    let w00: f32 = omx * omy;
    let w10: f32 = fx * omy;
    let w01: f32 = omx * fy;
    let w11: f32 = fx * fy;
    if ix0 >= 0 && ix0 + 1 < w && iy0 >= 0 && iy0 + 1 < h {
        let r0: usize = iy0 as usize * stride + ix0 as usize * 4;
        let r1: usize = r0 + stride;
        let top: &[f32] = &src[r0..r0 + 8];
        let bot: &[f32] = &src[r1..r1 + 8];
        let mut acc: [f32; 4] = [0.0; 4];
        for c in 0..4 {
            acc[c] = top[c] * w00 + top[c + 4] * w10 + bot[c] * w01 + bot[c + 4] * w11;
        }
        acc[3] = 1.0;
        return acc;
    }
    sample_bilinear_premul_unit(src, w, h, stride, sx, sy)
}

/// Sample one straight-alpha pixel from a pre-premultiplied image using unrolled unit-scale bilinear filtering.
///
/// # Arguments
///
/// - `&[f32]` - Pre-premultiplied RGBA float buffer.
/// - `i32` - Source width.
/// - `i32` - Source height.
/// - `usize` - Row stride in floats (`width * 4`).
/// - `f32` - Continuous source X coordinate.
/// - `f32` - Continuous source Y coordinate.
///
/// # Returns
///
/// - `[f32; 4]` - Interpolated straight-alpha RGBA pixel (`clamp_edge = false`).
pub(crate) fn sample_bilinear_premul_unit(
    premul: &[f32],
    w: i32,
    h: i32,
    stride: usize,
    sx: f32,
    sy: f32,
) -> [f32; 4] {
    if !sx.is_finite() || !sy.is_finite() {
        return [0.0; 4];
    }
    let out_x: bool = sx < -0.5 || sx > w as f32 - 0.5;
    let out_y: bool = sy < -0.5 || sy > h as f32 - 0.5;
    if out_x || out_y {
        return [0.0; 4];
    }
    let ix0: i32 = sx.floor() as i32;
    let iy0: i32 = sy.floor() as i32;
    let fx: f32 = sx - ix0 as f32;
    let fy: f32 = sy - iy0 as f32;
    let omx: f32 = 1.0 - fx;
    let omy: f32 = 1.0 - fy;
    let w00: f32 = omx * omy;
    let w10: f32 = fx * omy;
    let w01: f32 = omx * fy;
    let w11: f32 = fx * fy;
    let (pr, pg, pb, pa): (f32, f32, f32, f32) =
        if ix0 >= 0 && ix0 + 1 < w && iy0 >= 0 && iy0 + 1 < h {
            let r0: usize = iy0 as usize * stride + ix0 as usize * 4;
            let r1: usize = r0 + stride;
            (
                premul[r0] * w00 + premul[r0 + 4] * w10 + premul[r1] * w01 + premul[r1 + 4] * w11,
                premul[r0 + 1] * w00
                    + premul[r0 + 5] * w10
                    + premul[r1 + 1] * w01
                    + premul[r1 + 5] * w11,
                premul[r0 + 2] * w00
                    + premul[r0 + 6] * w10
                    + premul[r1 + 2] * w01
                    + premul[r1 + 6] * w11,
                premul[r0 + 3] * w00
                    + premul[r0 + 7] * w10
                    + premul[r1 + 3] * w01
                    + premul[r1 + 7] * w11,
            )
        } else {
            let mut ar: f32 = 0.0;
            let mut ag: f32 = 0.0;
            let mut ab: f32 = 0.0;
            let mut aa: f32 = 0.0;
            let coords: [(i32, i32, f32); 4] = [
                (ix0, iy0, w00),
                (ix0 + 1, iy0, w10),
                (ix0, iy0 + 1, w01),
                (ix0 + 1, iy0 + 1, w11),
            ];
            for (cx, cy, wt) in coords {
                if cx >= 0 && cx < w && cy >= 0 && cy < h {
                    let idx: usize = cy as usize * stride + cx as usize * 4;
                    ar += premul[idx] * wt;
                    ag += premul[idx + 1] * wt;
                    ab += premul[idx + 2] * wt;
                    aa += premul[idx + 3] * wt;
                }
            }
            (ar, ag, ab, aa)
        };
    let out_a: f32 = pa.clamp(0.0, 1.0);
    if out_a <= ALPHA_EPSILON || pa <= ALPHA_EPSILON {
        return [0.0; 4];
    }
    let inv: f32 = 1.0 / pa;
    [pr * inv, pg * inv, pb * inv, out_a]
}

/// Evaluate all four Catmull-Rom cubic tap weights for fractional offset `t` in `[0, 1)`.
///
/// # Arguments
///
/// - `f32` - Fractional offset `sx - floor(sx)`.
///
/// # Returns
///
/// - `[f32; 4]` - Weights for taps `[-1, 0, +1, +2]`.
fn catmull_rom_weights4(t: f32) -> [f32; 4] {
    let t2: f32 = t * t;
    let t3: f32 = t2 * t;
    [
        -0.5 * t + t2 - 0.5 * t3,
        1.0 - 2.5 * t2 + 1.5 * t3,
        0.5 * t + 2.0 * t2 - 1.5 * t3,
        -0.5 * t2 + 0.5 * t3,
    ]
}

/// Sample one opaque pixel using unrolled unit-scale Catmull-Rom bicubic filtering without alpha divisions.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source opaque image (used for rare border fallback).
/// - `&[f32]` - Raw opaque RGBA float slice.
/// - `i32` - Source width.
/// - `i32` - Source height.
/// - `usize` - Row stride in floats (`width * 4`).
/// - `f32` - Continuous source X coordinate.
/// - `f32` - Continuous source Y coordinate.
///
/// # Returns
///
/// - `[f32; 4]` - Interpolated RGBA pixel (`clamp_edge = false`).
pub(crate) fn sample_bicubic_opaque_unit(
    image: &Rgba32FImage,
    src: &[f32],
    w: i32,
    h: i32,
    stride: usize,
    sx: f32,
    sy: f32,
) -> [f32; 4] {
    if !sx.is_finite() || !sy.is_finite() {
        return [0.0; 4];
    }
    let out_x: bool = sx < -0.5 || sx > w as f32 - 0.5;
    let out_y: bool = sy < -0.5 || sy > h as f32 - 0.5;
    if out_x || out_y {
        return [0.0; 4];
    }
    let ix0: i32 = sx.floor() as i32;
    let iy0: i32 = sy.floor() as i32;
    let in_x: bool = ix0 >= 1 && ix0 + 2 < w;
    let in_y: bool = iy0 >= 1 && iy0 + 2 < h;
    if !in_x || !in_y {
        return sample_pixel_scaled_fast(
            image,
            sx,
            sy,
            (1.0, 1.0),
            ResampleFilter::Bicubic,
            false,
            lanczos3_lut(),
        );
    }
    let wx: [f32; 4] = catmull_rom_weights4(sx - ix0 as f32);
    let wy: [f32; 4] = catmull_rom_weights4(sy - iy0 as f32);
    let x_base: usize = (ix0 - 1) as usize * 4;
    let mut acc: [f32; 4] = [0.0; 4];
    for (row_idx, &w_row) in wy.iter().enumerate() {
        let base: usize = (iy0 - 1 + row_idx as i32) as usize * stride + x_base;
        let row: &[f32] = &src[base..base + 16];
        for c in 0..4 {
            let rv: f32 =
                row[c] * wx[0] + row[c + 4] * wx[1] + row[c + 8] * wx[2] + row[c + 12] * wx[3];
            acc[c] += rv * w_row;
        }
    }
    acc[3] = 1.0;
    acc
}

/// Sample one straight-alpha pixel from a pre-premultiplied image using unrolled unit-scale bicubic filtering.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Original straight-alpha image (for rare border / semi-transparent clamping fallback).
/// - `&[f32]` - Pre-premultiplied RGBA float buffer.
/// - `i32` - Source width.
/// - `i32` - Source height.
/// - `usize` - Row stride in floats (`width * 4`).
/// - `f32` - Continuous source X coordinate.
/// - `f32` - Continuous source Y coordinate.
///
/// # Returns
///
/// - `[f32; 4]` - Interpolated straight-alpha RGBA pixel (`clamp_edge = false`).
pub(crate) fn sample_bicubic_premul_unit(
    image: &Rgba32FImage,
    premul: &[f32],
    w: i32,
    h: i32,
    stride: usize,
    sx: f32,
    sy: f32,
) -> [f32; 4] {
    if !sx.is_finite() || !sy.is_finite() {
        return [0.0; 4];
    }
    let out_x: bool = sx < -0.5 || sx > w as f32 - 0.5;
    let out_y: bool = sy < -0.5 || sy > h as f32 - 0.5;
    if out_x || out_y {
        return [0.0; 4];
    }
    let ix0: i32 = sx.floor() as i32;
    let iy0: i32 = sy.floor() as i32;
    let in_x: bool = ix0 >= 1 && ix0 + 2 < w;
    let in_y: bool = iy0 >= 1 && iy0 + 2 < h;
    if !in_x || !in_y {
        return sample_pixel_scaled_fast(
            image,
            sx,
            sy,
            (1.0, 1.0),
            ResampleFilter::Bicubic,
            false,
            lanczos3_lut(),
        );
    }
    let wx: [f32; 4] = catmull_rom_weights4(sx - ix0 as f32);
    let wy: [f32; 4] = catmull_rom_weights4(sy - iy0 as f32);
    let x_base: usize = (ix0 - 1) as usize * 4;
    let mut acc: [f32; 4] = [0.0; 4];
    for (row_idx, &w_row) in wy.iter().enumerate() {
        let base: usize = (iy0 - 1 + row_idx as i32) as usize * stride + x_base;
        let row: &[f32] = &premul[base..base + 16];
        for c in 0..4 {
            let rv: f32 =
                row[c] * wx[0] + row[c + 4] * wx[1] + row[c + 8] * wx[2] + row[c + 12] * wx[3];
            acc[c] += rv * w_row;
        }
    }
    let pa: f32 = acc[3];
    let out_a: f32 = pa.clamp(0.0, 1.0);
    if out_a <= ALPHA_EPSILON || pa <= ALPHA_EPSILON {
        return [0.0; 4];
    }
    if pa < BICUBIC_SAFE_ALPHA_BOUND {
        return sample_pixel_scaled_fast(
            image,
            sx,
            sy,
            (1.0, 1.0),
            ResampleFilter::Bicubic,
            false,
            lanczos3_lut(),
        );
    }
    let inv: f32 = 1.0 / pa;
    [acc[0] * inv, acc[1] * inv, acc[2] * inv, out_a]
}

/// Sample one straight-alpha linear image using premultiplied-alpha filtering with hoisted 1D weights.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source straight-alpha image.
/// - `f32` - Source X coordinate (`0.0` is center of leftmost pixel).
/// - `f32` - Source Y coordinate (`0.0` is center of topmost pixel).
/// - `(f32, f32)` - Kernel support minification scale `(scale_x, scale_y)` clamped to `1.0..=8.0`.
/// - `ResampleFilter` - Reconstruction kernel.
/// - `bool` - Whether out-of-bounds samples clamp to border (`true`) or return transparent black (`false`).
/// - `&[f32; LANCZOS3_LUT_LEN]` - Pre-fetched Lanczos-3 lookup table.
///
/// # Returns
///
/// - `[f32; 4]` - Interpolated straight-alpha linear RGBA pixel free of alpha-ringing blowup.
pub(crate) fn sample_pixel_scaled_fast(
    image: &Rgba32FImage,
    sx: f32,
    sy: f32,
    scales: (f32, f32),
    filter: ResampleFilter,
    clamp_edge: bool,
    lut: &[f32; LANCZOS3_LUT_LEN],
) -> [f32; 4] {
    let w: i32 = image.width() as i32;
    let h: i32 = image.height() as i32;
    if w == 0 || h == 0 || !sx.is_finite() || !sy.is_finite() {
        return [0.0; 4];
    }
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
    let inv_scale_x: f32 = 1.0 / scale_x;
    let inv_scale_y: f32 = 1.0 / scale_y;
    let base_radius: f32 = kernel_radius(filter);
    let rx: f32 = base_radius * scale_x;
    let ry: f32 = base_radius * scale_y;
    let sx: f32 = if clamp_edge {
        sx.clamp(-(rx + 1.0), (w - 1) as f32 + rx + 1.0)
    } else {
        sx
    };
    let sy: f32 = if clamp_edge {
        sy.clamp(-(ry + 1.0), (h - 1) as f32 + ry + 1.0)
    } else {
        sy
    };
    let x0: i32 = (sx - rx).floor() as i32;
    let x1: i32 = (sx + rx).ceil() as i32;
    let y0: i32 = (sy - ry).floor() as i32;
    let y1: i32 = (sy + ry).ceil() as i32;
    let mut wx_buf: [f32; MAX_FILTER_TAPS] = [0.0; MAX_FILTER_TAPS];
    let nx: usize = ((x1 - x0 + 1).max(0) as usize).min(MAX_FILTER_TAPS);
    let mut wx_sum: f32 = 0.0;
    for (k, slot) in wx_buf[..nx].iter_mut().enumerate() {
        let ix: i32 = x0 + k as i32;
        let wx: f32 = kernel_weight_fast(filter, (ix as f32 - sx) * inv_scale_x, lut);
        *slot = wx;
        wx_sum += wx;
    }
    let raw: &[f32] = image.as_raw();
    let stride: usize = image.width() as usize * 4;
    let mut pr: f32 = 0.0;
    let mut pg: f32 = 0.0;
    let mut pb: f32 = 0.0;
    let mut pa: f32 = 0.0;
    let mut pos_pa: f32 = 0.0;
    let mut wy_sum: f32 = 0.0;
    let mut min_rgb: [f32; 3] = [f32::INFINITY; 3];
    let mut max_rgb: [f32; 3] = [f32::NEG_INFINITY; 3];
    let ny: usize = ((y1 - y0 + 1).max(0) as usize).min(MAX_FILTER_TAPS);
    for ky in 0..ny {
        let iy: i32 = y0 + ky as i32;
        let wy: f32 = kernel_weight_fast(filter, (iy as f32 - sy) * inv_scale_y, lut);
        if wy == 0.0 {
            continue;
        }
        wy_sum += wy;
        let in_y: bool = iy >= 0 && iy < h;
        if !clamp_edge && !in_y {
            continue;
        }
        let cy: usize = iy.clamp(0, h - 1) as usize;
        let row_off: usize = cy * stride;
        for (kx, &wx) in wx_buf[..nx].iter().enumerate() {
            if wx == 0.0 {
                continue;
            }
            let ix: i32 = x0 + kx as i32;
            if !clamp_edge && !(0..w).contains(&ix) {
                continue;
            }
            let wt: f32 = wx * wy;
            let cx: usize = ix.clamp(0, w - 1) as usize;
            let idx: usize = row_off + cx * 4;
            let a: f32 = raw[idx + 3].clamp(0.0, 1.0);
            if a > ALPHA_EPSILON {
                min_rgb[0] = min_rgb[0].min(raw[idx]);
                min_rgb[1] = min_rgb[1].min(raw[idx + 1]);
                min_rgb[2] = min_rgb[2].min(raw[idx + 2]);
                max_rgb[0] = max_rgb[0].max(raw[idx]);
                max_rgb[1] = max_rgb[1].max(raw[idx + 1]);
                max_rgb[2] = max_rgb[2].max(raw[idx + 2]);
            }
            let aw: f32 = a * wt;
            pr += raw[idx] * aw;
            pg += raw[idx + 1] * aw;
            pb += raw[idx + 2] * aw;
            pa += aw;
            if wt > 0.0 {
                pos_pa += aw;
            }
        }
    }
    let w_sum: f32 = wx_sum * wy_sum;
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
        rgb[0] = rgb[0].clamp(min_rgb[0], max_rgb[0]);
        rgb[1] = rgb[1].clamp(min_rgb[1], max_rgb[1]);
        rgb[2] = rgb[2].clamp(min_rgb[2], max_rgb[2]);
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
    sample_pixel_scaled_fast(
        image,
        sx,
        sy,
        (1.0, 1.0),
        filter,
        clamp_edge,
        lanczos3_lut(),
    )
}

/// Invert the affine top 2x3 rows of a 3x3 matrix, rejecting projective or singular inputs.
///
/// # Arguments
///
/// - `[[f64; 3]; 3]` - Forward 3x3 affine matrix (`bottom row = [0, 0, s]`).
///
/// # Returns
///
/// - `Option<[f64; 6]>` - Inverse affine coefficients `[ia, ib, itx, ic, id, ity]` when invertible.
pub(crate) fn invert_affine_mat3(m: [[f64; 3]; 3]) -> Option<[f64; 6]> {
    let all_finite: bool = m
        .iter()
        .all(|row: &[f64; 3]| row.iter().all(|v: &f64| v.is_finite()));
    if !all_finite {
        return None;
    }
    if m[2][0].abs() > 1.0e-9 || m[2][1].abs() > 1.0e-9 || m[2][2].abs() <= 1.0e-12 {
        return None;
    }
    let inv_w: f64 = 1.0 / m[2][2];
    let a: f64 = m[0][0] * inv_w;
    let b: f64 = m[0][1] * inv_w;
    let tx: f64 = m[0][2] * inv_w;
    let c: f64 = m[1][0] * inv_w;
    let d: f64 = m[1][1] * inv_w;
    let ty: f64 = m[1][2] * inv_w;
    let det: f64 = a * d - b * c;
    if !det.is_finite() || det.abs() <= 1.0e-12 {
        return None;
    }
    let inv_det: f64 = 1.0 / det;
    let ia: f64 = d * inv_det;
    let ib: f64 = -b * inv_det;
    let itx: f64 = -(ia * tx + ib * ty);
    let ic: f64 = -c * inv_det;
    let id: f64 = a * inv_det;
    let ity: f64 = -(ic * tx + id * ty);
    let inv: [f64; 6] = [ia, ib, itx, ic, id, ity];
    inv.iter().all(|v: &f64| v.is_finite()).then_some(inv)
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

/// Warp an image with pre-inverted affine coefficients using tiled parallel row strips and fast coordinate stepping.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Validated source image.
/// - `[f64; 6]` - Inverse affine coefficients `[ia, ib, itx, ic, id, ity]`.
/// - `u32` - Output canvas width.
/// - `u32` - Output canvas height.
/// - `ResampleFilter` - Reconstruction kernel.
/// - `bool` - Whether all source pixels have alpha equal to `1.0`.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Warped linear RGBA32F image.
pub(crate) fn warp_affine_with_inverse(
    image: &Rgba32FImage,
    inv: [f64; 6],
    width: u32,
    height: u32,
    filter: ResampleFilter,
    all_opaque: bool,
) -> Result<Rgba32FImage, String> {
    let ia: f64 = inv[0];
    let ib: f64 = inv[1];
    let itx: f64 = inv[2];
    let ic: f64 = inv[3];
    let id: f64 = inv[4];
    let ity: f64 = inv[5];
    let scale_x: f32 = ia.hypot(ib).clamp(1.0, 8.0) as f32;
    let scale_y: f32 = ic.hypot(id).clamp(1.0, 8.0) as f32;
    let unit_scale: bool = scale_x == 1.0 && scale_y == 1.0;
    let src_w: i32 = image.width() as i32;
    let src_h: i32 = image.height() as i32;
    let src_stride: usize = image.width() as usize * 4;
    let src_raw: &[f32] = image.as_raw();
    let dst_w: usize = width as usize;
    let dst_stride: usize = dst_w * 4;
    let strip_elems: usize = WARP_TILE_H * dst_stride;
    let mut raw: Vec<f32> = vec![0.0; height as usize * dst_stride];
    let lut: &'static [f32; LANCZOS3_LUT_LEN] = lanczos3_lut();
    let premul: Option<Vec<f32>> = if !all_opaque
        && unit_scale
        && (filter == ResampleFilter::Bilinear || filter == ResampleFilter::Bicubic)
    {
        Some(premultiply_image_raw(image))
    } else {
        None
    };
    let premul_ref: Option<&[f32]> = premul.as_deref();
    raw.par_chunks_mut(strip_elems).enumerate().for_each(
        |(strip_idx, strip): (usize, &mut [f32])| {
            let y_start: usize = strip_idx * WARP_TILE_H;
            let strip_rows: usize = strip.len() / dst_stride;
            let mut tx0: usize = 0;
            while tx0 < dst_w {
                let tx1: usize = (tx0 + WARP_TILE_W).min(dst_w);
                for local_y in 0..strip_rows {
                    let dy: f64 = (y_start + local_y) as f64;
                    let row_off: usize = local_y * dst_stride;
                    let mut sx_f64: f64 = ia * tx0 as f64 + ib * dy + itx;
                    let mut sy_f64: f64 = ic * tx0 as f64 + id * dy + ity;
                    match (filter, unit_scale, all_opaque, premul_ref) {
                        (ResampleFilter::Nearest, _, _, _) => {
                            for dx in tx0..tx1 {
                                let sx: f32 = sx_f64 as f32;
                                let sy: f32 = sy_f64 as f32;
                                sx_f64 += ia;
                                sy_f64 += ic;
                                if sx >= -0.5
                                    && sx <= src_w as f32 - 0.5
                                    && sy >= -0.5
                                    && sy <= src_h as f32 - 0.5
                                {
                                    let ix: i32 = sx.round() as i32;
                                    let iy: i32 = sy.round() as i32;
                                    if ix >= 0 && ix < src_w && iy >= 0 && iy < src_h {
                                        let s_idx: usize =
                                            iy as usize * src_stride + ix as usize * 4;
                                        let d_idx: usize = row_off + dx * 4;
                                        strip[d_idx..d_idx + 4]
                                            .copy_from_slice(&src_raw[s_idx..s_idx + 4]);
                                    }
                                }
                            }
                        }
                        (ResampleFilter::Bilinear, true, true, _) => {
                            for dx in tx0..tx1 {
                                let px: [f32; 4] = sample_bilinear_opaque_unit(
                                    src_raw,
                                    src_w,
                                    src_h,
                                    src_stride,
                                    sx_f64 as f32,
                                    sy_f64 as f32,
                                );
                                sx_f64 += ia;
                                sy_f64 += ic;
                                let d_idx: usize = row_off + dx * 4;
                                strip[d_idx..d_idx + 4].copy_from_slice(&px);
                            }
                        }
                        (ResampleFilter::Bilinear, true, false, Some(pbuf)) => {
                            for dx in tx0..tx1 {
                                let px: [f32; 4] = sample_bilinear_premul_unit(
                                    pbuf,
                                    src_w,
                                    src_h,
                                    src_stride,
                                    sx_f64 as f32,
                                    sy_f64 as f32,
                                );
                                sx_f64 += ia;
                                sy_f64 += ic;
                                let d_idx: usize = row_off + dx * 4;
                                strip[d_idx..d_idx + 4].copy_from_slice(&px);
                            }
                        }
                        (ResampleFilter::Bicubic, true, true, _) => {
                            for dx in tx0..tx1 {
                                let px: [f32; 4] = sample_bicubic_opaque_unit(
                                    image,
                                    src_raw,
                                    src_w,
                                    src_h,
                                    src_stride,
                                    sx_f64 as f32,
                                    sy_f64 as f32,
                                );
                                sx_f64 += ia;
                                sy_f64 += ic;
                                let d_idx: usize = row_off + dx * 4;
                                strip[d_idx..d_idx + 4].copy_from_slice(&px);
                            }
                        }
                        (ResampleFilter::Bicubic, true, false, Some(pbuf)) => {
                            for dx in tx0..tx1 {
                                let px: [f32; 4] = sample_bicubic_premul_unit(
                                    image,
                                    pbuf,
                                    src_w,
                                    src_h,
                                    src_stride,
                                    sx_f64 as f32,
                                    sy_f64 as f32,
                                );
                                sx_f64 += ia;
                                sy_f64 += ic;
                                let d_idx: usize = row_off + dx * 4;
                                strip[d_idx..d_idx + 4].copy_from_slice(&px);
                            }
                        }
                        _ => {
                            for dx in tx0..tx1 {
                                let px: [f32; 4] = sample_pixel_scaled_fast(
                                    image,
                                    sx_f64 as f32,
                                    sy_f64 as f32,
                                    (scale_x, scale_y),
                                    filter,
                                    false,
                                    lut,
                                );
                                sx_f64 += ia;
                                sy_f64 += ic;
                                let d_idx: usize = row_off + dx * 4;
                                strip[d_idx..d_idx + 4].copy_from_slice(&px);
                            }
                        }
                    }
                }
                tx0 = tx1;
            }
        },
    );
    Rgba32FImage::from_raw(width, height, raw).ok_or_else(|| ERROR_ZERO_TARGET.to_owned())
}

/// Warp an image with a general 3x3 inverse projective homography using parallel tiled stepping.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Validated source image.
/// - `[[f64; 3]; 3]` - Inverse 3x3 projective homography matrix.
/// - `u32` - Output canvas width.
/// - `u32` - Output canvas height.
/// - `ResampleFilter` - Reconstruction kernel.
/// - `bool` - Whether all source pixels have alpha equal to `1.0`.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Warped linear RGBA32F image.
pub(crate) fn warp_homography_with_inverse(
    image: &Rgba32FImage,
    inv: [[f64; 3]; 3],
    width: u32,
    height: u32,
    filter: ResampleFilter,
    all_opaque: bool,
) -> Result<Rgba32FImage, String> {
    if inv[2][0].abs() <= 1.0e-12 && inv[2][1].abs() <= 1.0e-12 && inv[2][2].abs() > 1.0e-12 {
        let inv_w: f64 = 1.0 / inv[2][2];
        let aff: [f64; 6] = [
            inv[0][0] * inv_w,
            inv[0][1] * inv_w,
            inv[0][2] * inv_w,
            inv[1][0] * inv_w,
            inv[1][1] * inv_w,
            inv[1][2] * inv_w,
        ];
        return warp_affine_with_inverse(image, aff, width, height, filter, all_opaque);
    }
    let src_w_f64: f64 = image.width() as f64;
    let src_h_f64: f64 = image.height() as f64;
    let dst_w: usize = width as usize;
    let dst_stride: usize = dst_w * 4;
    let strip_elems: usize = WARP_TILE_H * dst_stride;
    let mut raw: Vec<f32> = vec![0.0; height as usize * dst_stride];
    let lut: &'static [f32; LANCZOS3_LUT_LEN] = lanczos3_lut();
    raw.par_chunks_mut(strip_elems).enumerate().for_each(
        |(strip_idx, strip): (usize, &mut [f32])| {
            let y_start: usize = strip_idx * WARP_TILE_H;
            let strip_rows: usize = strip.len() / dst_stride;
            let mut tx0: usize = 0;
            while tx0 < dst_w {
                let tx1: usize = (tx0 + WARP_TILE_W).min(dst_w);
                for local_y in 0..strip_rows {
                    let fy: f64 = (y_start + local_y) as f64;
                    let row_off: usize = local_y * dst_stride;
                    let fx0: f64 = tx0 as f64;
                    let mut num_x: f64 = inv[0][0] * fx0 + inv[0][1] * fy + inv[0][2];
                    let mut num_y: f64 = inv[1][0] * fx0 + inv[1][1] * fy + inv[1][2];
                    let mut w: f64 = inv[2][0] * fx0 + inv[2][1] * fy + inv[2][2];
                    for dx in tx0..tx1 {
                        let cur_nx: f64 = num_x;
                        let cur_ny: f64 = num_y;
                        let cur_w: f64 = w;
                        num_x += inv[0][0];
                        num_y += inv[1][0];
                        w += inv[2][0];
                        if cur_w.abs() <= 1.0e-9 {
                            continue;
                        }
                        let inv_w: f64 = 1.0 / cur_w;
                        let sx_f64: f64 = cur_nx * inv_w;
                        let sy_f64: f64 = cur_ny * inv_w;
                        if sx_f64 < -0.5
                            || sx_f64 > src_w_f64 - 0.5
                            || sy_f64 < -0.5
                            || sy_f64 > src_h_f64 - 0.5
                        {
                            continue;
                        }
                        let dsx_dx: f64 = (inv[0][0] - sx_f64 * inv[2][0]) * inv_w;
                        let dsx_dy: f64 = (inv[0][1] - sx_f64 * inv[2][1]) * inv_w;
                        let dsy_dx: f64 = (inv[1][0] - sy_f64 * inv[2][0]) * inv_w;
                        let dsy_dy: f64 = (inv[1][1] - sy_f64 * inv[2][1]) * inv_w;
                        let scale_x: f32 = dsx_dx.hypot(dsx_dy).clamp(1.0, 8.0) as f32;
                        let scale_y: f32 = dsy_dx.hypot(dsy_dy).clamp(1.0, 8.0) as f32;
                        let px: [f32; 4] = sample_pixel_scaled_fast(
                            image,
                            sx_f64 as f32,
                            sy_f64 as f32,
                            (scale_x, scale_y),
                            filter,
                            false,
                            lut,
                        );
                        let base: usize = row_off + dx * 4;
                        strip[base..base + 4].copy_from_slice(&px);
                    }
                }
                tx0 = tx1;
            }
        },
    );
    Rgba32FImage::from_raw(width, height, raw).ok_or_else(|| ERROR_ZERO_TARGET.to_owned())
}

/// Check that all three RGB channels of an RGBA pixel are finite without branching.
///
/// # Arguments
///
/// - `[f32; 4]` - RGBA pixel sample.
///
/// # Returns
///
/// - `bool` - `true` when R, G, and B are finite.
fn rgb_finite(px: [f32; 4]) -> bool {
    px[0].abs() <= f32::MAX && px[1].abs() <= f32::MAX && px[2].abs() <= f32::MAX
}

/// Check that an RGBA pixel is completely finite with alpha in `[0, 1]`.
///
/// # Arguments
///
/// - `[f32; 4]` - RGBA pixel sample.
///
/// # Returns
///
/// - `bool` - `true` when all channels are finite and `0.0 <= alpha <= 1.0`.
fn pixel_valid(px: [f32; 4]) -> bool {
    let a: f32 = px[3];
    rgb_finite(px) && a.abs() <= f32::MAX && (0.0..=1.0).contains(&a)
}

/// Compute the exact premultiplied-alpha area average over a rectangular `[x0..x1) x [y0..y1)` source block.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Source pixels as row-major RGBA slice.
/// - `usize` - Source image width in pixels.
/// - `(usize, usize, usize, usize)` - Packed `(x0, x1, y0, y1)` source block bounds.
///
/// # Returns
///
/// - `([f32; 4], bool)` - Averaged straight-alpha RGBA pixel and validity flag for all sampled inputs.
fn downscale_block_general(
    src_px: &[[f32; 4]],
    src_w: usize,
    bounds: (usize, usize, usize, usize),
) -> ([f32; 4], bool) {
    let (x0, x1, y0, y1): (usize, usize, usize, usize) = bounds;
    let mut r_sum: f64 = 0.0;
    let mut g_sum: f64 = 0.0;
    let mut b_sum: f64 = 0.0;
    let mut a_sum: f64 = 0.0;
    let mut count: f64 = 0.0;
    let mut valid: bool = true;
    for sy in y0..y1 {
        let row_off: usize = sy * src_w;
        for sx in x0..x1 {
            let p: [f32; 4] = src_px[row_off + sx];
            valid &= pixel_valid(p);
            let a: f64 = f64::from(p[3]);
            r_sum += f64::from(p[0]) * a;
            g_sum += f64::from(p[1]) * a;
            b_sum += f64::from(p[2]) * a;
            a_sum += a;
            count += 1.0;
        }
    }
    let out_a: f32 = (a_sum / count) as f32;
    let px: [f32; 4] = if a_sum > f64::from(ALPHA_EPSILON) {
        [
            (r_sum / a_sum) as f32,
            (g_sum / a_sum) as f32,
            (b_sum / a_sum) as f32,
            out_a,
        ]
    } else {
        [0.0; 4]
    };
    (px, valid)
}

/// Downscale one strip of output rows with fused pixel validation and 4-wide SIMD 2x2 opaque/premul fast paths.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Source RGBA pixels.
/// - `(usize, usize, usize, usize)` - Packed `(src_w, src_h, dst_w, dst_h)`.
/// - `usize` - Strip index in units of `DOWNSCALE_STRIP_ROWS`.
/// - `&mut [[f32; 4]]` - Destination pixel strip.
///
/// # Returns
///
/// - `bool` - `true` when every source pixel contributing to this strip passed validation.
fn downscale_half_strip(
    src_px: &[[f32; 4]],
    dims: (usize, usize, usize, usize),
    strip_idx: usize,
    dst_strip: &mut [[f32; 4]],
) -> bool {
    let (src_w, src_h, dst_w, dst_h): (usize, usize, usize, usize) = dims;
    let y_start: usize = strip_idx * DOWNSCALE_STRIP_ROWS;
    let strip_rows: usize = dst_strip.len() / dst_w;
    let even_w: usize = if src_w.is_multiple_of(2) {
        dst_w
    } else {
        dst_w.saturating_sub(1)
    };
    let even_h: usize = if src_h.is_multiple_of(2) {
        dst_h
    } else {
        dst_h.saturating_sub(1)
    };
    let mut ok: bool = true;
    for local_y in 0..strip_rows {
        let dy: usize = y_start + local_y;
        let dst_row: &mut [[f32; 4]] = &mut dst_strip[local_y * dst_w..(local_y + 1) * dst_w];
        if dy < even_h && src_w >= 2 {
            let row0: &[[f32; 4]] = &src_px[(dy * 2) * src_w..(dy * 2 + 1) * src_w];
            let row1: &[[f32; 4]] = &src_px[(dy * 2 + 1) * src_w..(dy * 2 + 2) * src_w];
            let (dst_q, dst_rem): (&mut [[[f32; 4]; 4]], &mut [[f32; 4]]) =
                dst_row[..even_w].as_chunks_mut::<4>();
            let r0_pairs: &[[[f32; 4]; 8]] = row0[..even_w * 2].as_chunks::<8>().0;
            let r1_pairs: &[[[f32; 4]; 8]] = row1[..even_w * 2].as_chunks::<8>().0;
            for ((dq, s0), s1) in dst_q.iter_mut().zip(r0_pairs.iter()).zip(r1_pairs.iter()) {
                let mut all_opaque: bool = true;
                for lane in 0..8 {
                    all_opaque &= s0[lane][3] == 1.0 && s1[lane][3] == 1.0;
                }
                if all_opaque {
                    for k in 0..4 {
                        let p00: [f32; 4] = s0[k * 2];
                        let p01: [f32; 4] = s0[k * 2 + 1];
                        let p10: [f32; 4] = s1[k * 2];
                        let p11: [f32; 4] = s1[k * 2 + 1];
                        ok &= rgb_finite(p00)
                            && rgb_finite(p01)
                            && rgb_finite(p10)
                            && rgb_finite(p11);
                        dq[k] = [
                            0.25 * (p00[0] + p01[0] + p10[0] + p11[0]),
                            0.25 * (p00[1] + p01[1] + p10[1] + p11[1]),
                            0.25 * (p00[2] + p01[2] + p10[2] + p11[2]),
                            1.0,
                        ];
                    }
                } else {
                    for k in 0..4 {
                        let p00: [f32; 4] = s0[k * 2];
                        let p01: [f32; 4] = s0[k * 2 + 1];
                        let p10: [f32; 4] = s1[k * 2];
                        let p11: [f32; 4] = s1[k * 2 + 1];
                        ok &= pixel_valid(p00)
                            && pixel_valid(p01)
                            && pixel_valid(p10)
                            && pixel_valid(p11);
                        let a00: f32 = p00[3];
                        let a01: f32 = p01[3];
                        let a10: f32 = p10[3];
                        let a11: f32 = p11[3];
                        let a_sum: f32 = a00 + a01 + a10 + a11;
                        let inv_a: f32 = if a_sum > ALPHA_EPSILON {
                            1.0 / a_sum
                        } else {
                            0.0
                        };
                        dq[k] = [
                            (p00[0] * a00 + p01[0] * a01 + p10[0] * a10 + p11[0] * a11) * inv_a,
                            (p00[1] * a00 + p01[1] * a01 + p10[1] * a10 + p11[1] * a11) * inv_a,
                            (p00[2] * a00 + p01[2] * a01 + p10[2] * a10 + p11[2] * a11) * inv_a,
                            0.25 * a_sum,
                        ];
                    }
                }
            }
            let rem_start: usize = dst_q.len() * 4;
            for (offset, d_px) in dst_rem.iter_mut().enumerate() {
                let sx: usize = (rem_start + offset) * 2;
                let p00: [f32; 4] = row0[sx];
                let p01: [f32; 4] = row0[sx + 1];
                let p10: [f32; 4] = row1[sx];
                let p11: [f32; 4] = row1[sx + 1];
                ok &= pixel_valid(p00) && pixel_valid(p01) && pixel_valid(p10) && pixel_valid(p11);
                let a00: f32 = p00[3];
                let a01: f32 = p01[3];
                let a10: f32 = p10[3];
                let a11: f32 = p11[3];
                let a_sum: f32 = a00 + a01 + a10 + a11;
                let inv_a: f32 = if a_sum > ALPHA_EPSILON {
                    1.0 / a_sum
                } else {
                    0.0
                };
                *d_px = [
                    (p00[0] * a00 + p01[0] * a01 + p10[0] * a10 + p11[0] * a11) * inv_a,
                    (p00[1] * a00 + p01[1] * a01 + p10[1] * a10 + p11[1] * a11) * inv_a,
                    (p00[2] * a00 + p01[2] * a01 + p10[2] * a10 + p11[2] * a11) * inv_a,
                    0.25 * a_sum,
                ];
            }
            if even_w < dst_w {
                let x0: usize = even_w * 2;
                let (px, b_ok): ([f32; 4], bool) =
                    downscale_block_general(src_px, src_w, (x0, src_w, dy * 2, dy * 2 + 2));
                dst_row[even_w] = px;
                ok &= b_ok;
            }
        } else {
            let y0: usize = dy * 2;
            let y1: usize = if dy + 1 == dst_h { src_h } else { y0 + 2 };
            for (dx, d_px) in dst_row.iter_mut().enumerate() {
                let x0: usize = dx * 2;
                let x1: usize = if dx + 1 == dst_w { src_w } else { x0 + 2 };
                let (px, b_ok): ([f32; 4], bool) =
                    downscale_block_general(src_px, src_w, (x0, x1, y0, y1));
                *d_px = px;
                ok &= b_ok;
            }
        }
    }
    ok
}

/// Downscale an RGBA32F image by 2x along each dimension via fused-validation single-pass premultiplied mipmap averaging.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source linear straight-alpha RGBA32F image.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Half-resolution mipmap image or validation error.
pub(crate) fn downscale_half_rgba_inner(image: &Rgba32FImage) -> Result<Rgba32FImage, String> {
    let src_w: usize = image.width() as usize;
    let src_h: usize = image.height() as usize;
    if src_w == 0 || src_h == 0 {
        return Err(ERROR_ZERO_TARGET.to_owned());
    }
    let dst_w: usize = (src_w / 2).max(1);
    let dst_h: usize = (src_h / 2).max(1);
    let src_px: &[[f32; 4]] = image.as_raw().as_chunks::<4>().0;
    let mut raw: Vec<f32> = vec![0.0; dst_w * dst_h * 4];
    let dst_px: &mut [[f32; 4]] = raw.as_chunks_mut::<4>().0;
    let strip_px: usize = DOWNSCALE_STRIP_ROWS * dst_w;
    let dims: (usize, usize, usize, usize) = (src_w, src_h, dst_w, dst_h);
    let all_valid: bool = if src_w * src_h >= DOWNSCALE_PAR_THRESHOLD {
        dst_px
            .par_chunks_mut(strip_px)
            .enumerate()
            .map(|(strip_idx, strip): (usize, &mut [[f32; 4]])| {
                downscale_half_strip(src_px, dims, strip_idx, strip)
            })
            .reduce(|| true, |a: bool, b: bool| a && b)
    } else {
        dst_px.chunks_mut(strip_px).enumerate().all(
            |(strip_idx, strip): (usize, &mut [[f32; 4]])| {
                downscale_half_strip(src_px, dims, strip_idx, strip)
            },
        )
    };
    if !all_valid {
        ImageMath::validate_rgba(image)?;
    }
    Rgba32FImage::from_raw(dst_w as u32, dst_h as u32, raw)
        .ok_or_else(|| ERROR_ZERO_TARGET.to_owned())
}

/// Build precomputed 1D mesh interpolation taps (bilinear or linear-reflected Catmull-Rom) along one axis.
///
/// # Arguments
///
/// - `usize` - Image extent along this axis in pixels.
/// - `usize` - Mesh vertex count along this axis (`>= 2`).
/// - `bool` - Use reflected Catmull-Rom bicubic interpolation when `true` and `grid_len >= 4`, else bilinear.
///
/// # Returns
///
/// - `Vec<MeshTap1D>` - Per-pixel interpolation taps.
fn build_mesh_taps_1d(extent: usize, grid_len: usize, use_bicubic: bool) -> Vec<MeshTap1D> {
    let mut taps: Vec<MeshTap1D> = Vec::with_capacity(extent);
    let denom: f32 = if extent > 1 { (extent - 1) as f32 } else { 1.0 };
    let max_coord: f32 = (grid_len - 1) as f32;
    let max_cell: usize = grid_len - 2;
    let bicubic: bool = use_bicubic && grid_len >= 4;
    for p in 0..extent {
        let pos: f32 = if extent > 1 {
            (p as f32 * max_coord) / denom
        } else {
            0.0
        };
        let cell: usize = (pos.floor() as usize).min(max_cell);
        let t: f32 = pos - cell as f32;
        if bicubic {
            let t2: f32 = t * t;
            let t3: f32 = t2 * t;
            let w0: f32 = -0.5 * t + t2 - 0.5 * t3;
            let w1: f32 = 1.0 - 2.5 * t2 + 1.5 * t3;
            let w2: f32 = 0.5 * t + 2.0 * t2 - 1.5 * t3;
            let w3: f32 = -0.5 * t2 + 0.5 * t3;
            if cell == 0 {
                taps.push(MeshTap1D {
                    idx: [0, 1, 2, 0],
                    w: [2.0 * w0 + w1, w2 - w0, w3, 0.0],
                });
            } else if cell == max_cell {
                taps.push(MeshTap1D {
                    idx: [cell - 1, cell, cell + 1, cell + 1],
                    w: [w0, w1 - w3, w2 + 2.0 * w3, 0.0],
                });
            } else {
                taps.push(MeshTap1D {
                    idx: [cell - 1, cell, cell + 1, cell + 2],
                    w: [w0, w1, w2, w3],
                });
            }
        } else {
            taps.push(MeshTap1D {
                idx: [cell, cell + 1, 0, 0],
                w: [1.0 - t, t, 0.0, 0.0],
            });
        }
    }
    taps
}

/// Evaluate one 1D mesh tap across a row of interpolated 2D displacement control points.
///
/// # Arguments
///
/// - `&[[f32; 2]]` - Interpolated horizontal displacement control row.
/// - `MeshTap1D` - Precomputed 4-tap weights and indices.
///
/// # Returns
///
/// - `[f32; 2]` - Interpolated `[dx, dy]` displacement vector.
fn eval_mesh_tap(ctrl: &[[f32; 2]], tap: MeshTap1D) -> [f32; 2] {
    let p0: [f32; 2] = ctrl[tap.idx[0]];
    let p1: [f32; 2] = ctrl[tap.idx[1]];
    let p2: [f32; 2] = ctrl[tap.idx[2]];
    let p3: [f32; 2] = ctrl[tap.idx[3]];
    [
        p0[0] * tap.w[0] + p1[0] * tap.w[1] + p2[0] * tap.w[2] + p3[0] * tap.w[3],
        p0[1] * tap.w[0] + p1[1] * tap.w[1] + p2[1] * tap.w[2] + p3[1] * tap.w[3],
    ]
}

/// Warp an image through a regular displacement-vector mesh grid using parallel separable field evaluation.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Validated source linear RGBA32F image.
/// - `&[[f32; 2]]` - Row-major finite displacement grid (`len == grid_cols * grid_rows`).
/// - `usize` - Grid column count (`>= 2`).
/// - `usize` - Grid row count (`>= 2`).
/// - `ResampleFilter` - Reconstruction kernel.
/// - `bool` - Whether all source pixels have alpha equal to `1.0`.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Warped linear RGBA32F image or validation error.
pub(crate) fn warp_mesh_grid_inner(
    image: &Rgba32FImage,
    displacements: &[[f32; 2]],
    grid_cols: usize,
    grid_rows: usize,
    filter: ResampleFilter,
    all_opaque: bool,
) -> Result<Rgba32FImage, String> {
    if grid_cols < 2
        || grid_rows < 2
        || grid_cols.checked_mul(grid_rows) != Some(displacements.len())
    {
        return Err(ERROR_INVALID_MESH_GRID.to_owned());
    }
    if displacements
        .iter()
        .any(|d: &[f32; 2]| !d[0].is_finite() || !d[1].is_finite())
    {
        return Err(ERROR_NON_FINITE_MESH.to_owned());
    }
    let width: usize = image.width() as usize;
    let height: usize = image.height() as usize;
    let src_w: i32 = image.width() as i32;
    let src_h: i32 = image.height() as i32;
    let src_stride: usize = width * 4;
    let src_raw: &[f32] = image.as_raw();
    let dst_stride: usize = width * 4;
    let use_bicubic: bool = filter == ResampleFilter::Bicubic || filter == ResampleFilter::Lanczos3;
    let x_taps: Vec<MeshTap1D> = build_mesh_taps_1d(width, grid_cols, use_bicubic);
    let y_taps: Vec<MeshTap1D> = build_mesh_taps_1d(height, grid_rows, use_bicubic);
    let lut: &'static [f32; LANCZOS3_LUT_LEN] = lanczos3_lut();
    let premul: Option<Vec<f32>> = if !all_opaque
        && (filter == ResampleFilter::Bilinear || filter == ResampleFilter::Bicubic)
    {
        Some(premultiply_image_raw(image))
    } else {
        None
    };
    let premul_ref: Option<&[f32]> = premul.as_deref();
    let mut raw: Vec<f32> = vec![0.0; height * dst_stride];
    let strip_elems: usize = WARP_TILE_H * dst_stride;
    raw.par_chunks_mut(strip_elems).enumerate().for_each(
        |(strip_idx, strip): (usize, &mut [f32])| {
            let y_start: usize = strip_idx * WARP_TILE_H;
            let strip_rows: usize = strip.len() / dst_stride;
            let mut row_ctrl: Vec<[f32; 2]> = vec![[0.0; 2]; grid_cols];
            for local_y in 0..strip_rows {
                let y: usize = y_start + local_y;
                let yt: MeshTap1D = y_taps[y];
                let r0: usize = yt.idx[0] * grid_cols;
                let r1: usize = yt.idx[1] * grid_cols;
                let r2: usize = yt.idx[2] * grid_cols;
                let r3: usize = yt.idx[3] * grid_cols;
                for gx in 0..grid_cols {
                    let p0: [f32; 2] = displacements[r0 + gx];
                    let p1: [f32; 2] = displacements[r1 + gx];
                    let p2: [f32; 2] = displacements[r2 + gx];
                    let p3: [f32; 2] = displacements[r3 + gx];
                    row_ctrl[gx] = [
                        p0[0] * yt.w[0] + p1[0] * yt.w[1] + p2[0] * yt.w[2] + p3[0] * yt.w[3],
                        p0[1] * yt.w[0] + p1[1] * yt.w[1] + p2[1] * yt.w[2] + p3[1] * yt.w[3],
                    ];
                }
                let fy: f32 = y as f32;
                let row_off: usize = local_y * dst_stride;
                match (filter, all_opaque, premul_ref) {
                    (ResampleFilter::Nearest, _, _) => {
                        for (dx, &xt) in x_taps.iter().enumerate() {
                            let disp: [f32; 2] = eval_mesh_tap(&row_ctrl, xt);
                            let sx: f32 = dx as f32 + disp[0];
                            let sy: f32 = fy + disp[1];
                            let in_x: bool = sx >= -0.5 && sx <= src_w as f32 - 0.5;
                            let in_y: bool = sy >= -0.5 && sy <= src_h as f32 - 0.5;
                            if in_x && in_y {
                                let ix: i32 = sx.round() as i32;
                                let iy: i32 = sy.round() as i32;
                                if ix >= 0 && ix < src_w && iy >= 0 && iy < src_h {
                                    let s_idx: usize = iy as usize * src_stride + ix as usize * 4;
                                    let d_idx: usize = row_off + dx * 4;
                                    strip[d_idx..d_idx + 4]
                                        .copy_from_slice(&src_raw[s_idx..s_idx + 4]);
                                }
                            }
                        }
                    }
                    (ResampleFilter::Bilinear, true, _) => {
                        for (dx, &xt) in x_taps.iter().enumerate() {
                            let disp: [f32; 2] = eval_mesh_tap(&row_ctrl, xt);
                            let px: [f32; 4] = sample_bilinear_opaque_unit(
                                src_raw,
                                src_w,
                                src_h,
                                src_stride,
                                dx as f32 + disp[0],
                                fy + disp[1],
                            );
                            let d_idx: usize = row_off + dx * 4;
                            strip[d_idx..d_idx + 4].copy_from_slice(&px);
                        }
                    }
                    (ResampleFilter::Bilinear, false, Some(pbuf)) => {
                        for (dx, &xt) in x_taps.iter().enumerate() {
                            let disp: [f32; 2] = eval_mesh_tap(&row_ctrl, xt);
                            let px: [f32; 4] = sample_bilinear_premul_unit(
                                pbuf,
                                src_w,
                                src_h,
                                src_stride,
                                dx as f32 + disp[0],
                                fy + disp[1],
                            );
                            let d_idx: usize = row_off + dx * 4;
                            strip[d_idx..d_idx + 4].copy_from_slice(&px);
                        }
                    }
                    (ResampleFilter::Bicubic, true, _) => {
                        for (dx, &xt) in x_taps.iter().enumerate() {
                            let disp: [f32; 2] = eval_mesh_tap(&row_ctrl, xt);
                            let px: [f32; 4] = sample_bicubic_opaque_unit(
                                image,
                                src_raw,
                                src_w,
                                src_h,
                                src_stride,
                                dx as f32 + disp[0],
                                fy + disp[1],
                            );
                            let d_idx: usize = row_off + dx * 4;
                            strip[d_idx..d_idx + 4].copy_from_slice(&px);
                        }
                    }
                    (ResampleFilter::Bicubic, false, Some(pbuf)) => {
                        for (dx, &xt) in x_taps.iter().enumerate() {
                            let disp: [f32; 2] = eval_mesh_tap(&row_ctrl, xt);
                            let px: [f32; 4] = sample_bicubic_premul_unit(
                                image,
                                pbuf,
                                src_w,
                                src_h,
                                src_stride,
                                dx as f32 + disp[0],
                                fy + disp[1],
                            );
                            let d_idx: usize = row_off + dx * 4;
                            strip[d_idx..d_idx + 4].copy_from_slice(&px);
                        }
                    }
                    _ => {
                        for (dx, &xt) in x_taps.iter().enumerate() {
                            let disp: [f32; 2] = eval_mesh_tap(&row_ctrl, xt);
                            let px: [f32; 4] = sample_pixel_scaled_fast(
                                image,
                                dx as f32 + disp[0],
                                fy + disp[1],
                                (1.0, 1.0),
                                filter,
                                false,
                                lut,
                            );
                            let d_idx: usize = row_off + dx * 4;
                            strip[d_idx..d_idx + 4].copy_from_slice(&px);
                        }
                    }
                }
            }
        },
    );
    Rgba32FImage::from_raw(image.width(), image.height(), raw)
        .ok_or_else(|| ERROR_ZERO_TARGET.to_owned())
}
