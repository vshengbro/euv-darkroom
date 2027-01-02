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
        .map(|pixel: &[f32]| {
            luminance([
                sanitize_finite(pixel[0]),
                sanitize_finite(pixel[1]),
                sanitize_finite(pixel[2]),
            ])
        })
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
                    let val: f32 = sanitize_finite(src_row[col]);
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
                    let val: f32 = sanitize_finite(src_col[row]);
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

/// Downsample a 2D scalar plane by 2x using the separable 5-tap Burt-Adelson `[1, 4, 6, 4, 1] / 16` kernel.
///
/// # Arguments
///
/// - `&[f32]` - Row-major source plane of size `w * h`.
/// - `usize` - Source width.
/// - `usize` - Source height.
///
/// # Returns
///
/// - `(Vec<f32>, usize, usize)` - Downsampled plane and its `(new_w, new_h)` dimensions.
pub(crate) fn pyramid_downsample(src: &[f32], w: usize, h: usize) -> (Vec<f32>, usize, usize) {
    let nw: usize = w.div_ceil(2);
    let nh: usize = h.div_ceil(2);
    if nw == 0 || nh == 0 {
        return (Vec::new(), 0, 0);
    }
    let max_x: isize = (w - 1) as isize;
    let max_y: isize = (h - 1) as isize;
    let mut horiz: Vec<f32> = vec![0.0; nw * h];
    horiz
        .par_chunks_exact_mut(nw)
        .enumerate()
        .for_each(|(y, dst_row): (usize, &mut [f32])| {
            let src_row: &[f32] = &src[y * w..(y + 1) * w];
            for (x, slot) in dst_row.iter_mut().enumerate() {
                let cx: isize = (x * 2) as isize;
                let x0: usize = (cx - 2).clamp(0, max_x) as usize;
                let x1: usize = (cx - 1).clamp(0, max_x) as usize;
                let x2: usize = cx.clamp(0, max_x) as usize;
                let x3: usize = (cx + 1).clamp(0, max_x) as usize;
                let x4: usize = (cx + 2).clamp(0, max_x) as usize;
                *slot = 0.0625 * (src_row[x0] + src_row[x4])
                    + 0.25 * (src_row[x1] + src_row[x3])
                    + 0.375 * src_row[x2];
            }
        });
    let mut out: Vec<f32> = vec![0.0; nw * nh];
    out.par_chunks_exact_mut(nw)
        .enumerate()
        .for_each(|(y, dst_row): (usize, &mut [f32])| {
            let cy: isize = (y * 2) as isize;
            let r0: &[f32] = &horiz[(cy - 2).clamp(0, max_y) as usize * nw..][..nw];
            let r1: &[f32] = &horiz[(cy - 1).clamp(0, max_y) as usize * nw..][..nw];
            let r2: &[f32] = &horiz[cy.clamp(0, max_y) as usize * nw..][..nw];
            let r3: &[f32] = &horiz[(cy + 1).clamp(0, max_y) as usize * nw..][..nw];
            let r4: &[f32] = &horiz[(cy + 2).clamp(0, max_y) as usize * nw..][..nw];
            for x in 0..nw {
                dst_row[x] = 0.0625 * (r0[x] + r4[x]) + 0.25 * (r1[x] + r3[x]) + 0.375 * r2[x];
            }
        });
    (out, nw, nh)
}

/// Upsample a coarse 2D scalar plane to `(dst_w, dst_h)` using constant-preserving Burt-Adelson expansion.
///
/// # Arguments
///
/// - `&[f32]` - Row-major coarse plane of size `sw * sh`.
/// - `usize` - Coarse width.
/// - `usize` - Coarse height.
/// - `usize` - Target width.
/// - `usize` - Target height.
///
/// # Returns
///
/// - `Vec<f32>` - Upsampled plane of size `dst_w * dst_h`.
pub(crate) fn pyramid_upsample(
    src: &[f32],
    sw: usize,
    sh: usize,
    dst_w: usize,
    dst_h: usize,
) -> Vec<f32> {
    if sw == 0 || sh == 0 || dst_w == 0 || dst_h == 0 {
        return Vec::new();
    }
    let max_sx: isize = (sw - 1) as isize;
    let max_sy: isize = (sh - 1) as isize;
    let mut horiz: Vec<f32> = vec![0.0; dst_w * sh];
    horiz
        .par_chunks_exact_mut(dst_w)
        .enumerate()
        .for_each(|(y, dst_row): (usize, &mut [f32])| {
            let src_row: &[f32] = &src[y * sw..(y + 1) * sw];
            for (x, slot) in dst_row.iter_mut().enumerate() {
                let k: isize = (x / 2) as isize;
                if x.is_multiple_of(2) {
                    let km: usize = (k - 1).clamp(0, max_sx) as usize;
                    let k0: usize = k.clamp(0, max_sx) as usize;
                    let kp: usize = (k + 1).clamp(0, max_sx) as usize;
                    *slot = 0.125 * (src_row[km] + src_row[kp]) + 0.75 * src_row[k0];
                } else {
                    let k0: usize = k.clamp(0, max_sx) as usize;
                    let kp: usize = (k + 1).clamp(0, max_sx) as usize;
                    *slot = 0.5 * (src_row[k0] + src_row[kp]);
                }
            }
        });
    let mut out: Vec<f32> = vec![0.0; dst_w * dst_h];
    out.par_chunks_exact_mut(dst_w)
        .enumerate()
        .for_each(|(y, dst_row): (usize, &mut [f32])| {
            let k: isize = (y / 2) as isize;
            if y.is_multiple_of(2) {
                let rm: &[f32] = &horiz[(k - 1).clamp(0, max_sy) as usize * dst_w..][..dst_w];
                let r0: &[f32] = &horiz[k.clamp(0, max_sy) as usize * dst_w..][..dst_w];
                let rp: &[f32] = &horiz[(k + 1).clamp(0, max_sy) as usize * dst_w..][..dst_w];
                for x in 0..dst_w {
                    dst_row[x] = 0.125 * (rm[x] + rp[x]) + 0.75 * r0[x];
                }
            } else {
                let r0: &[f32] = &horiz[k.clamp(0, max_sy) as usize * dst_w..][..dst_w];
                let rp: &[f32] = &horiz[(k + 1).clamp(0, max_sy) as usize * dst_w..][..dst_w];
                for x in 0..dst_w {
                    dst_row[x] = 0.5 * (r0[x] + rp[x]);
                }
            }
        });
    out
}

/// Build a multi-scale Burt-Adelson Gaussian pyramid for a 2D scalar plane.
///
/// # Arguments
///
/// - `&[f32]` - Base-level row-major scalar plane.
/// - `usize` - Base width.
/// - `usize` - Base height.
/// - `usize` - Requested pyramid level count (`>= 1`).
///
/// # Returns
///
/// - `Vec<(Vec<f32>, usize, usize)>` - Pyramid levels from finest (`0`) to coarsest.
pub(crate) fn build_gaussian_pyramid(
    plane: &[f32],
    w: usize,
    h: usize,
    levels: usize,
) -> Vec<(Vec<f32>, usize, usize)> {
    let target: usize = levels.max(1);
    let mut pyr: Vec<(Vec<f32>, usize, usize)> = Vec::with_capacity(target);
    pyr.push((plane.to_vec(), w, h));
    for _ in 1..target {
        let (prev, pw, ph): &(Vec<f32>, usize, usize) = &pyr[pyr.len() - 1];
        if *pw <= 4 || *ph <= 4 {
            break;
        }
        pyr.push(pyramid_downsample(prev, *pw, *ph));
    }
    pyr
}

/// Build a multi-scale Burt-Adelson Laplacian pyramid for a 2D scalar plane.
///
/// # Arguments
///
/// - `&[f32]` - Base-level row-major scalar plane.
/// - `usize` - Base width.
/// - `usize` - Base height.
/// - `usize` - Requested pyramid level count (`>= 1`).
///
/// # Returns
///
/// - `Vec<(Vec<f32>, usize, usize)>` - Band-pass detail levels (`0..n-1`) and low-pass residual (`n-1`).
pub(crate) fn build_laplacian_pyramid(
    plane: &[f32],
    w: usize,
    h: usize,
    levels: usize,
) -> Vec<(Vec<f32>, usize, usize)> {
    let gauss: Vec<(Vec<f32>, usize, usize)> = build_gaussian_pyramid(plane, w, h, levels);
    let n: usize = gauss.len();
    let mut lap: Vec<(Vec<f32>, usize, usize)> = Vec::with_capacity(n);
    for l in 0..n - 1 {
        let (ref cur, cw, ch): (Vec<f32>, usize, usize) = gauss[l];
        let (ref next, nw, nh): (Vec<f32>, usize, usize) = gauss[l + 1];
        let up: Vec<f32> = pyramid_upsample(next, nw, nh, cw, ch);
        let diff: Vec<f32> = cur
            .par_iter()
            .zip(up.par_iter())
            .map(|(&a, &b): (&f32, &f32)| a - b)
            .collect();
        lap.push((diff, cw, ch));
    }
    lap.push(gauss[n - 1].clone());
    lap
}

/// Collapse a Burt-Adelson Laplacian pyramid back into a full-resolution 2D scalar plane.
///
/// # Arguments
///
/// - `&[(Vec<f32>, usize, usize)]` - Laplacian pyramid levels from finest to coarsest.
///
/// # Returns
///
/// - `Vec<f32>` - Reconstructed full-resolution plane.
pub(crate) fn collapse_laplacian_pyramid(pyr: &[(Vec<f32>, usize, usize)]) -> Vec<f32> {
    if pyr.is_empty() {
        return Vec::new();
    }
    let mut acc: Vec<f32> = pyr[pyr.len() - 1].0.clone();
    let mut aw: usize = pyr[pyr.len() - 1].1;
    let mut ah: usize = pyr[pyr.len() - 1].2;
    for l in (0..pyr.len() - 1).rev() {
        let (ref detail, dw, dh): (Vec<f32>, usize, usize) = pyr[l];
        let up: Vec<f32> = pyramid_upsample(&acc, aw, ah, dw, dh);
        acc = up
            .par_iter()
            .zip(detail.par_iter())
            .map(|(&u, &d): (&f32, &f32)| u + d)
            .collect();
        aw = dw;
        ah = dh;
    }
    acc
}

/// Blend multiple same-sized RGBA32F frames using normalized weight maps and Burt-Adelson multi-band Laplacian pyramids.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Input frames sharing identical dimensions.
/// - `&[Vec<f32>]` - Per-frame weight maps normalized to sum to `1.0` at every pixel.
/// - `usize` - Maximum pyramid levels (`1..=8`).
/// - `&Rgba32FImage` - Reference image supplying the output alpha channel.
///
/// # Returns
///
/// - `Rgba32FImage` - Halo-free multi-band blended linear RGBA32F image.
pub(crate) fn multiband_blend_frames(
    frames: &[&Rgba32FImage],
    norm_weights: &[Vec<f32>],
    max_levels: usize,
    alpha_ref: &Rgba32FImage,
) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = alpha_ref.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    let n: usize = w * h;
    let levels: usize = if w <= 2 || h <= 2 || max_levels <= 1 {
        1
    } else {
        ((w.min(h) as f32).log2().floor() as usize).clamp(1, max_levels)
    };
    if levels <= 1 {
        let mut out: Rgba32FImage = alpha_ref.clone();
        out.as_mut().par_chunks_exact_mut(4).enumerate().for_each(
            |(i, dst): (usize, &mut [f32])| {
                let mut acc: [f32; 3] = [0.0; 3];
                for (f_idx, frame) in frames.iter().enumerate() {
                    let wt: f32 = norm_weights[f_idx][i];
                    let raw: &[f32] = frame.as_raw();
                    let base: usize = i * 4;
                    acc[0] += sanitize_finite(raw[base]) * wt;
                    acc[1] += sanitize_finite(raw[base + 1]) * wt;
                    acc[2] += sanitize_finite(raw[base + 2]) * wt;
                }
                dst[0] = finite_nonnegative(acc[0]);
                dst[1] = finite_nonnegative(acc[1]);
                dst[2] = finite_nonnegative(acc[2]);
                dst[3] = sanitize_finite(dst[3]);
            },
        );
        return out;
    }
    let weight_pyrs: Vec<Vec<(Vec<f32>, usize, usize)>> = norm_weights
        .iter()
        .map(|wm: &Vec<f32>| build_gaussian_pyramid(wm, w, h, levels))
        .collect();
    let depth: usize = weight_pyrs[0].len();
    let mut channels: [Vec<f32>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut channel_max: [Vec<f32>; 3] = [vec![0.0; n], vec![0.0; n], vec![0.0; n]];
    for c in 0..3 {
        let mut acc_pyr: Vec<(Vec<f32>, usize, usize)> = weight_pyrs[0]
            .iter()
            .map(|(_, lw, lh): &(Vec<f32>, usize, usize)| (vec![0.0; lw * lh], *lw, *lh))
            .collect();
        let max_c: &mut Vec<f32> = &mut channel_max[c];
        for (f_idx, frame) in frames.iter().enumerate() {
            let raw: &[f32] = frame.as_raw();
            max_c
                .par_iter_mut()
                .enumerate()
                .for_each(|(i, slot): (usize, &mut f32)| {
                    let v: f32 = finite_nonnegative(raw[i * 4 + c]);
                    if v > *slot {
                        *slot = v;
                    }
                });
            let plane: Vec<f32> = (0..n)
                .into_par_iter()
                .map(|i: usize| {
                    let v: f32 = finite_nonnegative(raw[i * 4 + c]);
                    v / (0.25 + v)
                })
                .collect();
            let lap: Vec<(Vec<f32>, usize, usize)> = build_laplacian_pyramid(&plane, w, h, depth);
            for l in 0..depth {
                let wt_lvl: &[f32] = &weight_pyrs[f_idx][l].0;
                let lap_lvl: &[f32] = &lap[l].0;
                acc_pyr[l]
                    .0
                    .par_iter_mut()
                    .zip(wt_lvl.par_iter())
                    .zip(lap_lvl.par_iter())
                    .for_each(|((acc, &wt), &lv): ((&mut f32, &f32), &f32)| {
                        *acc += wt * lv;
                    });
            }
        }
        channels[c] = collapse_laplacian_pyramid(&acc_pyr);
    }
    let ref_raw: &[f32] = alpha_ref.as_raw();
    let mut out_raw: Vec<f32> = vec![0.0; n * 4];
    out_raw
        .par_chunks_exact_mut(4)
        .enumerate()
        .for_each(|(i, dst): (usize, &mut [f32])| {
            for c in 0..3 {
                let max_v: f64 = f64::from(channel_max[c][i]);
                let max_y: f64 = max_v / (0.25 + max_v);
                let y: f64 = f64::from(channels[c][i]).clamp(0.0, max_y);
                let lin: f64 = if y >= 1.0 - 1.0e-7 {
                    max_v
                } else {
                    (0.25 * y / (1.0 - y)).min(max_v)
                };
                dst[c] = finite_nonnegative(lin as f32);
            }
            dst[3] = ref_raw[i * 4 + 3];
        });
    Rgba32FImage::from_raw(w_u32, h_u32, out_raw).unwrap_or_else(|| alpha_ref.clone())
}

/// Bilinearly sample a 2D scalar plane at floating-point coordinates with edge clamping.
///
/// # Arguments
///
/// - `&[f32]` - Row-major scalar plane.
/// - `usize` - Width.
/// - `usize` - Height.
/// - `f32` - X coordinate.
/// - `f32` - Y coordinate.
///
/// # Returns
///
/// - `f32` - Bilinearly interpolated value.
pub(crate) fn sample_plane_bilinear(plane: &[f32], w: usize, h: usize, x: f32, y: f32) -> f32 {
    let cx: f32 = x.clamp(0.0, (w - 1) as f32);
    let cy: f32 = y.clamp(0.0, (h - 1) as f32);
    let x0: usize = cx.floor() as usize;
    let y0: usize = cy.floor() as usize;
    let x1: usize = (x0 + 1).min(w - 1);
    let y1: usize = (y0 + 1).min(h - 1);
    let fx: f32 = cx - x0 as f32;
    let fy: f32 = cy - y0 as f32;
    let p00: f32 = plane[y0 * w + x0];
    let p10: f32 = plane[y0 * w + x1];
    let p01: f32 = plane[y1 * w + x0];
    let p11: f32 = plane[y1 * w + x1];
    let top: f32 = p00 + (p10 - p00) * fx;
    let bot: f32 = p01 + (p11 - p01) * fx;
    top + (bot - top) * fy
}

/// Compute fast strided overlap ZNCC between `ref_plane[y, x]` and `mov_plane[y + oy, x + ox]`.
///
/// # Arguments
///
/// - `&[f32]` - Reference scalar plane.
/// - `&[f32]` - Moving scalar plane.
/// - `usize` - Plane width.
/// - `usize` - Plane height.
/// - `f32` - Horizontal shift `ox`.
/// - `f32` - Vertical shift `oy`.
///
/// # Returns
///
/// - `f64` - Normalized cross-correlation in `[-1, 1]` (`-1.0` when overlap is insufficient).
fn plane_shift_zncc(
    ref_plane: &[f32],
    mov_plane: &[f32],
    w: usize,
    h: usize,
    ox: f32,
    oy: f32,
) -> f64 {
    let x0: usize = (2.0_f32.max(-ox + 2.0)).ceil() as usize;
    let y0: usize = (2.0_f32.max(-oy + 2.0)).ceil() as usize;
    let x1: usize = ((w as f32 - 2.0).min(w as f32 - 2.0 - ox)).floor().max(0.0) as usize;
    let y1: usize = ((h as f32 - 2.0).min(h as f32 - 2.0 - oy)).floor().max(0.0) as usize;
    if x1 <= x0 + 4 || y1 <= y0 + 4 {
        return -1.0;
    }
    let step: usize = (w.max(h) / 96).max(1);
    let mut sum_a: f64 = 0.0;
    let mut sum_b: f64 = 0.0;
    let mut sum_aa: f64 = 0.0;
    let mut sum_bb: f64 = 0.0;
    let mut sum_ab: f64 = 0.0;
    let mut cnt: f64 = 0.0;
    let mut y: usize = y0;
    while y < y1 {
        let mut x: usize = x0;
        while x < x1 {
            let a: f64 = f64::from(ref_plane[y * w + x]);
            let b: f64 = f64::from(sample_plane_bilinear(
                mov_plane,
                w,
                h,
                x as f32 + ox,
                y as f32 + oy,
            ));
            if a.is_finite() && b.is_finite() {
                sum_a += a;
                sum_b += b;
                sum_aa += a * a;
                sum_bb += b * b;
                sum_ab += a * b;
                cnt += 1.0;
            }
            x += step;
        }
        y += step;
    }
    if cnt < 16.0 {
        return -1.0;
    }
    let va: f64 = (sum_aa - sum_a * sum_a / cnt).max(0.0);
    let vb: f64 = (sum_bb - sum_b * sum_b / cnt).max(0.0);
    let denom: f64 = (va * vb).sqrt();
    if denom <= 1.0e-9 {
        return 0.0;
    }
    (sum_ab - sum_a * sum_b / cnt) / denom
}

/// Estimate subpixel translation `(ox, oy)` aligning `mov_plane` onto `ref_plane` using `ImageMath::phase_correlate_subpixel` with pyramid ZNCC + Huber-IRLS fallback.
///
/// # Arguments
///
/// - `&[f32]` - Reference luminance/irradiance plane.
/// - `&[f32]` - Moving luminance/irradiance plane.
/// - `usize` - Plane width.
/// - `usize` - Plane height.
/// - `i32` - Maximum shift search radius in pixels.
///
/// # Returns
///
/// - `(f32, f32)` - Subpixel sampling offset `(ox, oy)` mapping reference coordinates into moving coordinates.
pub(crate) fn estimate_subpixel_shift(
    ref_plane: &[f32],
    mov_plane: &[f32],
    w: usize,
    h: usize,
    max_shift: i32,
) -> (f32, f32) {
    if w < 8 || h < 8 {
        return (0.0, 0.0);
    }
    let lim_full: f32 = max_shift.max(2) as f32;
    if let Ok((dx, dy, peak)) = ImageMath::phase_correlate_subpixel(ref_plane, mov_plane, w, h)
        && dx.is_finite()
        && dy.is_finite()
        && peak >= 0.025
        && dx.abs() <= lim_full + 0.5
        && dy.abs() <= lim_full + 0.5
    {
        let cx: f32 = dx.clamp(-lim_full, lim_full);
        let cy: f32 = dy.clamp(-lim_full, lim_full);
        let z_pc: f64 = plane_shift_zncc(ref_plane, mov_plane, w, h, cx, cy);
        let z_zero: f64 = plane_shift_zncc(ref_plane, mov_plane, w, h, 0.0, 0.0);
        if z_pc >= 0.55 && z_pc >= z_zero - 0.02 {
            return (cx, cy);
        }
    }
    let levels: usize = (((w.min(h) as f32 / 16.0).log2().floor() as usize) + 1).clamp(1, 4);
    let ref_pyr: Vec<(Vec<f32>, usize, usize)> = build_gaussian_pyramid(ref_plane, w, h, levels);
    let mov_pyr: Vec<(Vec<f32>, usize, usize)> = build_gaussian_pyramid(mov_plane, w, h, levels);
    let depth: usize = ref_pyr.len().min(mov_pyr.len());
    let mut ox: f32 = 0.0;
    let mut oy: f32 = 0.0;
    for l in (0..depth).rev() {
        if l < depth - 1 {
            ox *= 2.0;
            oy *= 2.0;
        }
        let (ref rp, lw, lh): (Vec<f32>, usize, usize) = ref_pyr[l];
        let mp: &[f32] = &mov_pyr[l].0;
        let base_x: i32 = ox.round() as i32;
        let base_y: i32 = oy.round() as i32;
        let sr: i32 = if l == depth - 1 {
            (max_shift >> l).clamp(2, 10)
        } else {
            2
        };
        let step: usize = (lw.max(lh) / 192).max(1);
        let mut best_score: f64 = f64::NEG_INFINITY;
        let mut best_ix: i32 = base_x;
        let mut best_iy: i32 = base_y;
        for dy in base_y - sr..=base_y + sr {
            for dx in base_x - sr..=base_x + sr {
                let x0: i32 = (0_i32).max(-dx).max(2);
                let y0: i32 = (0_i32).max(-dy).max(2);
                let x1: i32 = (lw as i32 - 2).min(lw as i32 - 2 - dx);
                let y1: i32 = (lh as i32 - 2).min(lh as i32 - 2 - dy);
                if x1 - x0 < 4 || y1 - y0 < 4 {
                    continue;
                }
                let mut sum_a: f64 = 0.0;
                let mut sum_b: f64 = 0.0;
                let mut sum_aa: f64 = 0.0;
                let mut sum_bb: f64 = 0.0;
                let mut sum_ab: f64 = 0.0;
                let mut cnt: f64 = 0.0;
                let mut y: i32 = y0;
                while y < y1 {
                    let ry_off: usize = y as usize * lw;
                    let my_off: usize = (y + dy) as usize * lw;
                    let mut x: i32 = x0;
                    while x < x1 {
                        let a: f64 = f64::from(rp[ry_off + x as usize]);
                        let b: f64 = f64::from(mp[my_off + (x + dx) as usize]);
                        sum_a += a;
                        sum_b += b;
                        sum_aa += a * a;
                        sum_bb += b * b;
                        sum_ab += a * b;
                        cnt += 1.0;
                        x += step as i32;
                    }
                    y += step as i32;
                }
                if cnt < 16.0 {
                    continue;
                }
                let va: f64 = (sum_aa - sum_a * sum_a / cnt).max(0.0);
                let vb: f64 = (sum_bb - sum_b * sum_b / cnt).max(0.0);
                let denom: f64 = (va * vb).sqrt();
                let score: f64 = if denom > 1.0e-9 {
                    (sum_ab - sum_a * sum_b / cnt) / denom
                } else {
                    0.0
                };
                if score > best_score {
                    best_score = score;
                    best_ix = dx;
                    best_iy = dy;
                }
            }
        }
        ox = best_ix as f32;
        oy = best_iy as f32;
        let lim: f32 = ((max_shift >> l).max(2) + 2) as f32;
        for _ in 0..6 {
            let mut hxx: f64 = 1.0e-4;
            let mut hxy: f64 = 0.0;
            let mut hyy: f64 = 1.0e-4;
            let mut bx: f64 = 0.0;
            let mut by: f64 = 0.0;
            let mut sum_diff: f64 = 0.0;
            let mut cnt: f64 = 0.0;
            let x_lo: usize = (2.0_f32.max(-ox + 2.0)).ceil() as usize;
            let y_lo: usize = (2.0_f32.max(-oy + 2.0)).ceil() as usize;
            let x_hi: usize = ((lw as f32 - 2.0).min(lw as f32 - 2.0 - ox))
                .floor()
                .max(0.0) as usize;
            let y_hi: usize = ((lh as f32 - 2.0).min(lh as f32 - 2.0 - oy))
                .floor()
                .max(0.0) as usize;
            if x_hi <= x_lo + 4 || y_hi <= y_lo + 4 {
                break;
            }
            let mut y: usize = y_lo;
            while y < y_hi {
                let mut x: usize = x_lo;
                while x < x_hi {
                    let mv: f32 = sample_plane_bilinear(mp, lw, lh, x as f32 + ox, y as f32 + oy);
                    sum_diff += f64::from(mv - rp[y * lw + x]);
                    cnt += 1.0;
                    x += step;
                }
                y += step;
            }
            let bias: f32 = if cnt > 0.0 {
                (sum_diff / cnt) as f32
            } else {
                0.0
            };
            let huber: f64 = 0.06;
            let mut y2: usize = y_lo;
            while y2 < y_hi {
                let mut x2: usize = x_lo;
                while x2 < x_hi {
                    let fx: f32 = x2 as f32 + ox;
                    let fy: f32 = y2 as f32 + oy;
                    let mv: f32 = sample_plane_bilinear(mp, lw, lh, fx, fy);
                    let gx: f64 = f64::from(
                        0.5 * (sample_plane_bilinear(mp, lw, lh, fx + 1.0, fy)
                            - sample_plane_bilinear(mp, lw, lh, fx - 1.0, fy)),
                    );
                    let gy: f64 = f64::from(
                        0.5 * (sample_plane_bilinear(mp, lw, lh, fx, fy + 1.0)
                            - sample_plane_bilinear(mp, lw, lh, fx, fy - 1.0)),
                    );
                    let res: f64 = f64::from(mv - rp[y2 * lw + x2] - bias);
                    let w_h: f64 = if res.abs() <= huber {
                        1.0
                    } else {
                        huber / res.abs()
                    };
                    hxx += w_h * gx * gx;
                    hxy += w_h * gx * gy;
                    hyy += w_h * gy * gy;
                    bx += w_h * gx * res;
                    by += w_h * gy * res;
                    x2 += step;
                }
                y2 += step;
            }
            let det: f64 = hxx * hyy - hxy * hxy;
            if det.abs() <= 1.0e-12 {
                break;
            }
            let du: f32 = (-(hyy * bx - hxy * by) / det).clamp(-0.75, 0.75) as f32;
            let dv: f32 = (-(-hxy * bx + hxx * by) / det).clamp(-0.75, 0.75) as f32;
            ox = (ox + du).clamp(-lim, lim);
            oy = (oy + dv).clamp(-lim, lim);
            if du.abs() < 1.0e-3 && dv.abs() < 1.0e-3 {
                break;
            }
        }
    }
    (ox, oy)
}

/// Resample an RGBA32F image shifted by `(ox, oy)` using parallel bicubic interpolation.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source image.
/// - `f32` - Horizontal sampling offset `ox` (samples `x + ox`).
/// - `f32` - Vertical sampling offset `oy` (samples `y + oy`).
///
/// # Returns
///
/// - `Rgba32FImage` - Warped aligned image sharing dimensions.
pub(crate) fn warp_image_shift(image: &Rgba32FImage, ox: f32, oy: f32) -> Rgba32FImage {
    if ox.abs() < 1.0e-3 && oy.abs() < 1.0e-3 {
        return image.clone();
    }
    let (w, h): (u32, u32) = image.dimensions();
    let wu: usize = w as usize;
    let max_x: f32 = (w.saturating_sub(1)) as f32;
    let max_y: f32 = (h.saturating_sub(1)) as f32;
    let mut raw: Vec<f32> = vec![0.0; wu * h as usize * 4];
    raw.par_chunks_exact_mut(wu * 4)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [f32])| {
            let sy: f32 = (y as f32 + oy).clamp(0.0, max_y);
            for x in 0..wu {
                let sx: f32 = (x as f32 + ox).clamp(0.0, max_x);
                let mut px: [f32; 4] =
                    Resampler::sample(image, sx, sy, ResampleFilter::Bicubic, false);
                if !px.iter().all(|v: &f32| v.is_finite()) {
                    let nx: u32 = sx.round().clamp(0.0, max_x) as u32;
                    let ny: u32 = sy.round().clamp(0.0, max_y) as u32;
                    px = image.get_pixel(nx, ny).0;
                }
                let base: usize = x * 4;
                row[base..base + 4].copy_from_slice(&px);
            }
        });
    Rgba32FImage::from_raw(w, h, raw).unwrap_or_else(|| image.clone())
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
