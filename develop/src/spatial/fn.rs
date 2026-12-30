use super::*;

/// Compute a Rec. 709 linear luminance plane in parallel.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source linear RGBA32F image.
///
/// # Returns
///
/// - `Vec<f32>` - Row-major linear luminance samples.
pub(crate) fn luma_plane(image: &Rgba32FImage) -> Vec<f32> {
    image
        .as_raw()
        .par_chunks_exact(4)
        .map(|pixel: &[f32]| luminance([pixel[0], pixel[1], pixel[2]]))
        .collect()
}

/// Apply an exact centered separable box blur in parallel using f64 prefix sums.
///
/// # Arguments
///
/// - `&[f32]` - Row-major input plane.
/// - `u32` - Plane width.
/// - `u32` - Plane height.
/// - `u32` - Symmetric blur radius in pixels.
///
/// # Returns
///
/// - `Vec<f32>` - Box-blurred row-major plane without cancellation drift.
pub(crate) fn box_blur_plane(plane: &[f32], width: u32, height: u32, radius: u32) -> Vec<f32> {
    if width == 0 || height == 0 {
        return Vec::new();
    }
    if radius == 0 {
        return plane.to_vec();
    }
    let w: usize = width as usize;
    let h: usize = height as usize;
    let r: usize = radius as usize;
    let mut horizontal: Vec<f32> = vec![0.0; plane.len()];
    horizontal.par_chunks_exact_mut(w).enumerate().for_each(
        |(row, dst_row): (usize, &mut [f32])| {
            let src_row: &[f32] = &plane[row * w..(row + 1) * w];
            let mut prefix: Vec<f64> = Vec::with_capacity(w + 1);
            prefix.push(0.0);
            let mut acc: f64 = 0.0;
            for &val in src_row {
                acc += f64::from(val);
                prefix.push(acc);
            }
            for (col, slot) in dst_row.iter_mut().enumerate() {
                let left: usize = col.saturating_sub(r);
                let right: usize = (col + r).min(w - 1);
                let count: f64 = (right - left + 1) as f64;
                *slot = ((prefix[right + 1] - prefix[left]) / count) as f32;
            }
        },
    );
    let mut transposed: Vec<f32> = vec![0.0; plane.len()];
    for row in 0..h {
        let base: usize = row * w;
        for col in 0..w {
            transposed[col * h + row] = horizontal[base + col];
        }
    }
    let mut blurred_t: Vec<f32> = vec![0.0; plane.len()];
    blurred_t.par_chunks_exact_mut(h).enumerate().for_each(
        |(col, dst_col): (usize, &mut [f32])| {
            let src_col: &[f32] = &transposed[col * h..(col + 1) * h];
            let mut prefix: Vec<f64> = Vec::with_capacity(h + 1);
            prefix.push(0.0);
            let mut acc: f64 = 0.0;
            for &val in src_col {
                acc += f64::from(val);
                prefix.push(acc);
            }
            for (row, slot) in dst_col.iter_mut().enumerate() {
                let top: usize = row.saturating_sub(r);
                let bottom: usize = (row + r).min(h - 1);
                let count: f64 = (bottom - top + 1) as f64;
                *slot = ((prefix[bottom + 1] - prefix[top]) / count) as f32;
            }
        },
    );
    let mut output: Vec<f32> = vec![0.0; plane.len()];
    for col in 0..w {
        let base: usize = col * h;
        for row in 0..h {
            output[row * w + col] = blurred_t[base + row];
        }
    }
    output
}

/// Apply an exact centered separable min/max sliding-window filter in parallel.
///
/// # Arguments
///
/// - `&[f32]` - Row-major input plane.
/// - `u32` - Plane width.
/// - `u32` - Plane height.
/// - `u32` - Symmetric window half-width in pixels (`[c - r ..= c + r]`).
/// - `bool` - Compute local maximum when `true`, or local minimum when `false`.
///
/// # Returns
///
/// - `Vec<f32>` - Centered extrema-filtered plane.
pub(crate) fn extreme_filter_plane(
    plane: &[f32],
    width: u32,
    height: u32,
    radius: u32,
    maximum: bool,
) -> Vec<f32> {
    if width == 0 || height == 0 {
        return Vec::new();
    }
    if radius == 0 {
        return plane.to_vec();
    }
    let w: usize = width as usize;
    let h: usize = height as usize;
    let r: usize = radius as usize;
    let window: usize = r.saturating_mul(2);
    let mut horizontal: Vec<f32> = vec![0.0; plane.len()];
    horizontal.par_chunks_exact_mut(w).enumerate().for_each(
        |(row, dst_row): (usize, &mut [f32])| {
            let src_row: &[f32] = &plane[row * w..(row + 1) * w];
            let mut queue: VecDeque<(usize, f32)> = VecDeque::with_capacity(window + 2);
            for vcol in 0..w + r {
                let col: usize = vcol.min(w - 1);
                let val: f32 = src_row[col];
                while let Some(&(_, last)) = queue.back() {
                    if (maximum && last <= val) || (!maximum && last >= val) {
                        queue.pop_back();
                    } else {
                        break;
                    }
                }
                queue.push_back((vcol, val));
                while let Some(&(idx, _)) = queue.front() {
                    if idx + window < vcol {
                        queue.pop_front();
                    } else {
                        break;
                    }
                }
                if vcol >= r {
                    dst_row[vcol - r] = queue.front().map_or(0.0, |&(_, item)| item);
                }
            }
        },
    );
    let mut transposed: Vec<f32> = vec![0.0; plane.len()];
    for row in 0..h {
        let base: usize = row * w;
        for col in 0..w {
            transposed[col * h + row] = horizontal[base + col];
        }
    }
    let mut filtered_t: Vec<f32> = vec![0.0; plane.len()];
    filtered_t.par_chunks_exact_mut(h).enumerate().for_each(
        |(col, dst_col): (usize, &mut [f32])| {
            let src_col: &[f32] = &transposed[col * h..(col + 1) * h];
            let mut queue: VecDeque<(usize, f32)> = VecDeque::with_capacity(window + 2);
            for vrow in 0..h + r {
                let row: usize = vrow.min(h - 1);
                let val: f32 = src_col[row];
                while let Some(&(_, last)) = queue.back() {
                    if (maximum && last <= val) || (!maximum && last >= val) {
                        queue.pop_back();
                    } else {
                        break;
                    }
                }
                queue.push_back((vrow, val));
                while let Some(&(idx, _)) = queue.front() {
                    if idx + window < vrow {
                        queue.pop_front();
                    } else {
                        break;
                    }
                }
                if vrow >= r {
                    dst_col[vrow - r] = queue.front().map_or(0.0, |&(_, item)| item);
                }
            }
        },
    );
    let mut output: Vec<f32> = vec![0.0; plane.len()];
    for col in 0..w {
        let base: usize = col * h;
        for row in 0..h {
            output[row * w + col] = filtered_t[base + row];
        }
    }
    output
}

/// Compute scale-adaptive local neighborhood radius from image dimensions.
///
/// # Arguments
///
/// - `u32` - Image width.
/// - `u32` - Image height.
///
/// # Returns
///
/// - `u32` - Clamped local radius in pixels.
pub(crate) fn local_radius(width: u32, height: u32) -> u32 {
    ((width.max(height) as f32 / LOCAL_RADIUS_DIVISOR).ceil() as u32)
        .clamp(MIN_LOCAL_RADIUS, MAX_LOCAL_RADIUS)
}
