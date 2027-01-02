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

/// Apply an exact centered separable box blur into caller-provided buffers with zero per-row allocations or transposes.
///
/// # Arguments
///
/// - `&[f32]` - Row-major input plane.
/// - `&mut [f32]` - Reusable scratch plane of identical length.
/// - `&mut [f32]` - Destination row-major plane of identical length.
/// - `u32` - Plane width.
/// - `u32` - Plane height.
/// - `u32` - Symmetric blur radius in pixels.
pub(crate) fn box_blur_into(
    plane: &[f32],
    scratch: &mut [f32],
    output: &mut [f32],
    width: u32,
    height: u32,
    radius: u32,
) {
    if width == 0 || height == 0 {
        return;
    }
    if radius == 0 {
        output.copy_from_slice(plane);
        return;
    }
    let w: usize = width as usize;
    let h: usize = height as usize;
    let r: usize = radius as usize;
    let max_x: usize = w - 1;
    let max_y: usize = h - 1;
    scratch
        .par_chunks_exact_mut(w)
        .enumerate()
        .for_each(|(row, dst_row): (usize, &mut [f32])| {
            let src_row: &[f32] = &plane[row * w..(row + 1) * w];
            let init_end: usize = r.min(max_x);
            let mut acc: f64 = 0.0;
            for &val in &src_row[..=init_end] {
                acc += f64::from(val);
            }
            for col in 0..w {
                let left: usize = col.saturating_sub(r);
                let right: usize = (col + r).min(max_x);
                let inv_count: f64 = 1.0 / (right - left + 1) as f64;
                dst_row[col] = (acc * inv_count) as f32;
                let mut need_resum: bool = false;
                if col >= r {
                    let drop_val: f64 = f64::from(src_row[col - r]);
                    if drop_val.abs() > 1.0e9 {
                        need_resum = true;
                    } else {
                        acc -= drop_val;
                    }
                }
                let next_right: usize = col + r + 1;
                if !need_resum && next_right < w {
                    acc += f64::from(src_row[next_right]);
                }
                if need_resum && col + 1 < w {
                    let n_left: usize = (col + 1).saturating_sub(r);
                    let n_right: usize = (col + 1 + r).min(max_x);
                    acc = 0.0;
                    for &val in &src_row[n_left..=n_right] {
                        acc += f64::from(val);
                    }
                }
            }
        });
    let threads: usize = current_num_threads().max(1);
    let band_rows: usize = h.div_ceil(threads * 2).max(32).min(h);
    let tile_w: usize = 64;
    output.par_chunks_mut(band_rows * w).enumerate().for_each(
        |(band_idx, dst_band): (usize, &mut [f32])| {
            let y0: usize = band_idx * band_rows;
            let rows_in_band: usize = dst_band.len() / w;
            let y1: usize = y0 + rows_in_band;
            let mut col_sum: [f64; 64] = [0.0; 64];
            let mut x0: usize = 0;
            while x0 < w {
                let tw: usize = (w - x0).min(tile_w);
                col_sum[..tw].fill(0.0);
                let init_top: usize = y0.saturating_sub(r);
                let init_bot: usize = (y0 + r).min(max_y);
                for sy in init_top..=init_bot {
                    let src_slice: &[f32] = &scratch[sy * w + x0..sy * w + x0 + tw];
                    for k in 0..tw {
                        col_sum[k] += f64::from(src_slice[k]);
                    }
                }
                for y in y0..y1 {
                    let top: usize = y.saturating_sub(r);
                    let bot: usize = (y + r).min(max_y);
                    let inv_count: f64 = 1.0 / (bot - top + 1) as f64;
                    let dst_slice: &mut [f32] =
                        &mut dst_band[(y - y0) * w + x0..(y - y0) * w + x0 + tw];
                    for k in 0..tw {
                        dst_slice[k] = (col_sum[k] * inv_count) as f32;
                    }
                    if y + 1 < y1 {
                        let mut need_resum: bool = false;
                        if y >= r {
                            let drop_row: &[f32] =
                                &scratch[(y - r) * w + x0..(y - r) * w + x0 + tw];
                            for k in 0..tw {
                                let dv: f64 = f64::from(drop_row[k]);
                                if dv.abs() > 1.0e9 {
                                    need_resum = true;
                                }
                                col_sum[k] -= dv;
                            }
                        }
                        if need_resum {
                            col_sum[..tw].fill(0.0);
                            let nt: usize = (y + 1).saturating_sub(r);
                            let nb: usize = (y + 1 + r).min(max_y);
                            for sy in nt..=nb {
                                let src_slice: &[f32] = &scratch[sy * w + x0..sy * w + x0 + tw];
                                for k in 0..tw {
                                    col_sum[k] += f64::from(src_slice[k]);
                                }
                            }
                        } else if y + r + 1 < h {
                            let add_row: &[f32] =
                                &scratch[(y + r + 1) * w + x0..(y + r + 1) * w + x0 + tw];
                            for k in 0..tw {
                                col_sum[k] += f64::from(add_row[k]);
                            }
                        }
                    }
                }
                x0 += tile_w;
            }
        },
    );
}

/// Apply an exact centered separable box blur in parallel using zero-allocation sliding sums.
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
    let mut scratch: Vec<f32> = vec![0.0; plane.len()];
    let mut output: Vec<f32> = vec![0.0; plane.len()];
    box_blur_into(plane, &mut scratch, &mut output, width, height, radius);
    output
}

/// Transpose a row-major `w x h` plane into a row-major `h x w` plane in parallel cache-friendly tiles.
///
/// # Arguments
///
/// - `&[f32]` - Source plane of length `w * h`.
/// - `usize` - Source width.
/// - `usize` - Source height.
///
/// # Returns
///
/// - `Vec<f32>` - Transposed plane of length `h * w`.
fn parallel_transpose(src: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut dst: Vec<f32> = vec![0.0; src.len()];
    let tile: usize = 32;
    dst.par_chunks_mut(tile * h).enumerate().for_each(
        |(block_idx, dst_strip): (usize, &mut [f32])| {
            let c0: usize = block_idx * tile;
            let cols: usize = dst_strip.len() / h;
            let mut r0: usize = 0;
            while r0 < h {
                let r1: usize = (r0 + tile).min(h);
                for r in r0..r1 {
                    let src_base: usize = r * w + c0;
                    for dc in 0..cols {
                        dst_strip[dc * h + r] = src[src_base + dc];
                    }
                }
                r0 += tile;
            }
        },
    );
    dst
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
    horizontal
        .par_chunks_exact_mut(w)
        .enumerate()
        .for_each_init(
            || VecDeque::<(usize, f32)>::with_capacity(window + 2),
            |queue: &mut VecDeque<(usize, f32)>, (row, dst_row): (usize, &mut [f32])| {
                queue.clear();
                let src_row: &[f32] = &plane[row * w..(row + 1) * w];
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
    let transposed: Vec<f32> = parallel_transpose(&horizontal, w, h);
    let mut filtered_t: Vec<f32> = vec![0.0; plane.len()];
    filtered_t
        .par_chunks_exact_mut(h)
        .enumerate()
        .for_each_init(
            || VecDeque::<(usize, f32)>::with_capacity(window + 2),
            |queue: &mut VecDeque<(usize, f32)>, (col, dst_col): (usize, &mut [f32])| {
                queue.clear();
                let src_col: &[f32] = &transposed[col * h..(col + 1) * h];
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
    parallel_transpose(&filtered_t, h, w)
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
