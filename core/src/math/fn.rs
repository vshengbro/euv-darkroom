use super::*;

/// Transpose one horizontal band of `TRANSPOSE_TILE` destination rows using a stack L1 tile.
///
/// # Arguments
///
/// - `&[f32]` - Source row-major plane (`width * height`).
/// - `usize` - Source width.
/// - `usize` - Source height.
/// - `usize` - Band index in units of `TRANSPOSE_TILE`.
/// - `&mut [f32]` - Contiguous destination band slice.
fn transpose_band(src: &[f32], width: usize, height: usize, band_idx: usize, dst_band: &mut [f32]) {
    let sx0: usize = band_idx * TRANSPOSE_TILE;
    let band_cols: usize = dst_band.len() / height;
    let mut tile: [[f32; TRANSPOSE_TILE]; TRANSPOSE_TILE] = [[0.0; TRANSPOSE_TILE]; TRANSPOSE_TILE];
    let mut sy0: usize = 0;
    while sy0 < height {
        let sy_len: usize = (height - sy0).min(TRANSPOSE_TILE);
        for (local_y, tile_row) in tile[..sy_len].iter_mut().enumerate() {
            let src_off: usize = (sy0 + local_y) * width + sx0;
            tile_row[..band_cols].copy_from_slice(&src[src_off..src_off + band_cols]);
        }
        for (local_x, dst_row) in dst_band.chunks_mut(height).enumerate() {
            let dst_slice: &mut [f32] = &mut dst_row[sy0..sy0 + sy_len];
            for (d_val, tile_row) in dst_slice.iter_mut().zip(tile[..sy_len].iter()) {
                *d_val = tile_row[local_x];
            }
        }
        sy0 += TRANSPOSE_TILE;
    }
}

/// Transpose a row-major `width x height` plane into a row-major `height x width` plane using L1-resident 32x32 tiles.
///
/// # Arguments
///
/// - `&[f32]` - Source row-major plane (`width * height` elements).
/// - `&mut [f32]` - Destination transposed plane (`height * width` elements).
/// - `usize` - Source width (becomes destination height).
/// - `usize` - Source height (becomes destination width).
pub(crate) fn transpose_plane_tiled(src: &[f32], dst: &mut [f32], width: usize, height: usize) {
    if width == 0 || height == 0 {
        return;
    }
    let band_elems: usize = TRANSPOSE_TILE * height;
    if width * height >= MATH_PAR_THRESHOLD {
        dst.par_chunks_mut(band_elems).enumerate().for_each(
            |(band_idx, dst_band): (usize, &mut [f32])| {
                transpose_band(src, width, height, band_idx, dst_band);
            },
        );
    } else {
        dst.chunks_mut(band_elems).enumerate().for_each(
            |(band_idx, dst_band): (usize, &mut [f32])| {
                transpose_band(src, width, height, band_idx, dst_band);
            },
        );
    }
}

/// Compute exact 1D squared Euclidean distances along one boolean mask row via forward-backward scan.
///
/// # Arguments
///
/// - `&[bool]` - Input foreground row slice.
/// - `&mut [f32]` - Output squared-distance row slice (`f32::INFINITY` if no `true` entries exist).
fn edt_row_bool(row_mask: &[bool], row_out: &mut [f32]) {
    let n: usize = row_mask.len();
    let mut last: usize = usize::MAX;
    for x in 0..n {
        if row_mask[x] {
            last = x;
            row_out[x] = 0.0;
        } else if last != usize::MAX {
            let d: f32 = (x - last) as f32;
            row_out[x] = d * d;
        } else {
            row_out[x] = f32::INFINITY;
        }
    }
    let mut next: usize = usize::MAX;
    for x in (0..n).rev() {
        if row_mask[x] {
            next = x;
        } else if next != usize::MAX {
            let d: f32 = (next - x) as f32;
            let d2: f32 = d * d;
            if d2 < row_out[x] {
                row_out[x] = d2;
            }
        }
    }
}

/// Compute the exact 1D Felzenszwalb-Huttenlocher parabolic lower envelope in `O(n)` time.
///
/// # Arguments
///
/// - `&[f32]` - Input 1D squared distances (may contain `f32::INFINITY`).
/// - `&mut [f32]` - Output 1D squared Euclidean distances.
/// - `&mut [usize]` - Scratch parabola index buffer (`len >= src.len()`).
/// - `&mut [f64]` - Scratch intersection coordinate buffer (`len >= src.len() + 1`).
fn edt_1d_parabolic(src: &[f32], dst: &mut [f32], v: &mut [usize], z: &mut [f64]) {
    let n: usize = src.len();
    let mut count: usize = 0;
    for q in 0..n {
        let fq: f32 = src[q];
        if !fq.is_finite() {
            continue;
        }
        let q_f: f64 = q as f64;
        let q_term: f64 = f64::from(fq) + q_f * q_f;
        while count > 0 {
            let vk: usize = v[count - 1];
            let vk_f: f64 = vk as f64;
            let s: f64 = (q_term - (f64::from(src[vk]) + vk_f * vk_f)) / (2.0 * (q_f - vk_f));
            if s <= z[count - 1] {
                count -= 1;
            } else {
                v[count] = q;
                z[count] = s;
                z[count + 1] = f64::INFINITY;
                count += 1;
                break;
            }
        }
        if count == 0 {
            v[0] = q;
            z[0] = f64::NEG_INFINITY;
            z[1] = f64::INFINITY;
            count = 1;
        }
    }
    if count == 0 {
        dst.fill(f32::INFINITY);
        return;
    }
    let mut k: usize = 0;
    for (q, dst_val) in dst.iter_mut().enumerate().take(n) {
        let q_f: f64 = q as f64;
        while z[k + 1] < q_f {
            k += 1;
        }
        let vk: usize = v[k];
        let diff: f64 = q_f - vk as f64;
        *dst_val = (diff * diff + f64::from(src[vk])) as f32;
    }
}

/// Execute the 2D Felzenszwalb-Huttenlocher exact squared Euclidean distance transform.
///
/// # Arguments
///
/// - `&[bool]` - Row-major foreground mask (`len == width * height`).
/// - `usize` - Image width in pixels.
/// - `usize` - Image height in pixels.
///
/// # Returns
///
/// - `Result<Vec<f32>, String>` - Squared Euclidean distances or dimension mismatch error.
pub(crate) fn distance_transform_2d_inner(
    mask: &[bool],
    width: usize,
    height: usize,
) -> Result<Vec<f32>, String> {
    if width.checked_mul(height) != Some(mask.len()) {
        return Err(ERROR_PLANE_MISMATCH.to_owned());
    }
    if width == 0 || height == 0 {
        return Ok(Vec::new());
    }
    let n: usize = width * height;
    let mut horiz: Vec<f32> = vec![0.0; n];
    if n >= MATH_PAR_THRESHOLD {
        horiz
            .par_chunks_mut(width)
            .zip(mask.par_chunks(width))
            .for_each(|(out_row, mask_row): (&mut [f32], &[bool])| {
                edt_row_bool(mask_row, out_row);
            });
    } else {
        for (out_row, mask_row) in horiz.chunks_mut(width).zip(mask.chunks(width)) {
            edt_row_bool(mask_row, out_row);
        }
    }
    if height == 1 {
        return Ok(horiz);
    }
    let mut trans_in: Vec<f32> = vec![0.0; n];
    transpose_plane_tiled(&horiz, &mut trans_in, width, height);
    let mut trans_out: Vec<f32> = vec![0.0; n];
    let rows_per_chunk: usize = TRANSPOSE_TILE;
    let chunk_elems: usize = rows_per_chunk * height;
    if n >= MATH_PAR_THRESHOLD {
        trans_out
            .par_chunks_mut(chunk_elems)
            .zip(trans_in.par_chunks(chunk_elems))
            .for_each(|(dst_chunk, src_chunk): (&mut [f32], &[f32])| {
                edt_chunk_parabolic(src_chunk, dst_chunk, height);
            });
    } else {
        trans_out
            .chunks_mut(chunk_elems)
            .zip(trans_in.chunks(chunk_elems))
            .for_each(|(dst_chunk, src_chunk): (&mut [f32], &[f32])| {
                edt_chunk_parabolic(src_chunk, dst_chunk, height);
            });
    }
    transpose_plane_tiled(&trans_out, &mut horiz, height, width);
    Ok(horiz)
}

/// Run the 1D parabolic EDT across a chunk of contiguous rows reusing one scratch pair.
///
/// # Arguments
///
/// - `&[f32]` - Source chunk of contiguous rows.
/// - `&mut [f32]` - Destination chunk of contiguous rows.
/// - `usize` - Length of each row inside the chunk.
fn edt_chunk_parabolic(src_chunk: &[f32], dst_chunk: &mut [f32], row_len: usize) {
    let mut v: Vec<usize> = vec![0; row_len];
    let mut z: Vec<f64> = vec![0.0; row_len + 1];
    for (d_row, s_row) in dst_chunk.chunks_mut(row_len).zip(src_chunk.chunks(row_len)) {
        edt_1d_parabolic(s_row, d_row, &mut v, &mut z);
    }
}

/// Fill one row of a padded summed-area table with horizontal `f64` prefix sums.
///
/// # Arguments
///
/// - `&[f32]` - Source row of length `width`.
/// - `&mut [f64]` - Destination SAT row of length `width + 1`.
fn integral_row_prefix(src_row: &[f32], dst_row: &mut [f64]) {
    let mut acc: f64 = 0.0;
    dst_row[0] = 0.0;
    for (x, &val) in src_row.iter().enumerate() {
        acc += f64::from(val);
        dst_row[x + 1] = acc;
    }
}

/// Build a padded `(width + 1) x (height + 1)` summed-area table in `f64` precision.
///
/// # Arguments
///
/// - `&[f32]` - Row-major input scalar plane (`len == width * height`).
/// - `usize` - Plane width in pixels.
/// - `usize` - Plane height in pixels.
///
/// # Returns
///
/// - `Result<Vec<f64>, String>` - Summed-area table or dimension mismatch error.
pub(crate) fn integral_image_inner(
    plane: &[f32],
    width: usize,
    height: usize,
) -> Result<Vec<f64>, String> {
    if width.checked_mul(height) != Some(plane.len()) {
        return Err(ERROR_PLANE_MISMATCH.to_owned());
    }
    let stride: usize = width + 1;
    let mut sat: Vec<f64> = vec![0.0; stride * (height + 1)];
    if width == 0 || height == 0 {
        return Ok(sat);
    }
    let body: &mut [f64] = &mut sat[stride..];
    if width * height >= MATH_PAR_THRESHOLD {
        body.par_chunks_mut(stride)
            .zip(plane.par_chunks(width))
            .for_each(|(dst_row, src_row): (&mut [f64], &[f32])| {
                integral_row_prefix(src_row, dst_row);
            });
    } else {
        body.chunks_mut(stride).zip(plane.chunks(width)).for_each(
            |(dst_row, src_row): (&mut [f64], &[f32])| {
                integral_row_prefix(src_row, dst_row);
            },
        );
    }
    for y in 1..=height {
        let (top, bot): (&mut [f64], &mut [f64]) = sat.split_at_mut(y * stride);
        let prev: &[f64] = &top[(y - 1) * stride..];
        let cur: &mut [f64] = &mut bot[..stride];
        for (c, &p) in cur.iter_mut().zip(prev.iter()) {
            *c += p;
        }
    }
    Ok(sat)
}

/// Apply one O(1) sliding-window clamp-to-edge 1D box blur pass with `f64` accumulation.
///
/// # Arguments
///
/// - `&[f32]` - Input 1D row slice.
/// - `&mut [f32]` - Output 1D row slice of identical length.
/// - `usize` - Non-negative integer box radius (`window = 2 * radius + 1`).
fn box_pass_1d_f64(src: &[f32], dst: &mut [f32], radius: usize) {
    let n: usize = src.len();
    if radius == 0 || n <= 1 {
        dst.copy_from_slice(src);
        return;
    }
    let window: usize = 2 * radius + 1;
    let inv_w: f64 = 1.0 / window as f64;
    let first: f64 = f64::from(src[0]);
    let last: f64 = f64::from(src[n - 1]);
    let mut acc: f64 = (radius + 1) as f64 * first;
    let direct_end: usize = radius.min(n - 1);
    for &val in &src[1..=direct_end] {
        acc += f64::from(val);
    }
    if radius > n - 1 {
        acc += (radius - (n - 1)) as f64 * last;
    }
    if n > window {
        for x in 0..radius {
            dst[x] = (acc * inv_w) as f32;
            acc += f64::from(src[x + radius + 1]) - first;
        }
        let mid_end: usize = n - 1 - radius;
        for x in radius..mid_end {
            dst[x] = (acc * inv_w) as f32;
            acc += f64::from(src[x + radius + 1]) - f64::from(src[x - radius]);
        }
        for x in mid_end..n {
            dst[x] = (acc * inv_w) as f32;
            if x + 1 < n {
                acc += last - f64::from(src[x - radius]);
            }
        }
    } else {
        for (x, dst_val) in dst.iter_mut().enumerate().take(n) {
            *dst_val = (acc * inv_w) as f32;
            if x + 1 < n {
                let drop_idx: usize = x.saturating_sub(radius);
                let add_idx: usize = (x + radius + 1).min(n - 1);
                acc += f64::from(src[add_idx]) - f64::from(src[drop_idx]);
            }
        }
    }
}

/// Apply up to three consecutive 1D box blur passes on one contiguous row inside L1 cache.
///
/// # Arguments
///
/// - `&[f32]` - Source row slice.
/// - `&mut [f32]` - Destination row slice.
/// - `&mut [f32]` - Row-sized scratch buffer A.
/// - `&mut [f32]` - Row-sized scratch buffer B.
/// - `[usize; 3]` - Integer box radii for the three passes.
fn box_3pass_row(
    src: &[f32],
    dst: &mut [f32],
    tmp_a: &mut [f32],
    tmp_b: &mut [f32],
    radii: [usize; 3],
) {
    box_pass_1d_f64(src, tmp_a, radii[0]);
    box_pass_1d_f64(tmp_a, tmp_b, radii[1]);
    box_pass_1d_f64(tmp_b, dst, radii[2]);
}

/// Compute Kovesi 3-pass integer box blur radii approximating a Gaussian with standard deviation `sigma`.
///
/// # Arguments
///
/// - `f32` - Positive Gaussian standard deviation.
///
/// # Returns
///
/// - `[usize; 3]` - Three integer box half-widths (guaranteed non-degenerate).
fn kovesi_box_radii(sigma: f32) -> [usize; 3] {
    let s: f64 = f64::from(sigma).min(1.0e6);
    let w_ideal: f64 = (4.0 * s * s + 1.0).sqrt();
    let mut wl: usize = w_ideal.floor() as usize;
    if wl.is_multiple_of(2) {
        wl = wl.saturating_sub(1);
    }
    let wl: usize = wl.max(1);
    let wu: usize = wl + 2;
    let wl_f: f64 = wl as f64;
    let m_ideal: f64 = (12.0 * s * s - 3.0 * wl_f * wl_f - 12.0 * wl_f - 9.0) / (-4.0 * wl_f - 4.0);
    let m: usize = (m_ideal.round() as isize).clamp(0, 3) as usize;
    let r_low: usize = (wl - 1) / 2;
    let r_high: usize = (wu - 1) / 2;
    let mut out: [usize; 3] = [
        if 0 < m { r_low } else { r_high },
        if 1 < m { r_low } else { r_high },
        if 2 < m { r_low } else { r_high },
    ];
    if out[0] == 0 && out[1] == 0 && out[2] == 0 {
        out[2] = 1;
    }
    out
}

/// Build a normalized symmetric 1D Gaussian convolution kernel for small radii.
///
/// # Arguments
///
/// - `f32` - Positive Gaussian standard deviation.
///
/// # Returns
///
/// - `Vec<f32>` - Normalized odd-length 1D Gaussian kernel summing to `1.0`.
fn gaussian_kernel_1d(sigma: f32) -> Vec<f32> {
    let s: f64 = f64::from(sigma).max(1.0e-4);
    let half: usize = (3.0 * s).ceil().max(1.0) as usize;
    let len: usize = 2 * half + 1;
    let inv_two_s2: f64 = 1.0 / (2.0 * s * s);
    let mut weights: Vec<f64> = Vec::with_capacity(len);
    let mut sum: f64 = 0.0;
    for i in 0..len {
        let d: f64 = i as f64 - half as f64;
        let w: f64 = (-d * d * inv_two_s2).exp();
        weights.push(w);
        sum += w;
    }
    let inv_sum: f64 = 1.0 / sum;
    weights
        .into_iter()
        .map(|w: f64| (w * inv_sum) as f32)
        .collect()
}

/// Apply 3-pass box blur across a chunk of contiguous rows reusing one pair of row scratch buffers.
///
/// # Arguments
///
/// - `&[f32]` - Source chunk of contiguous rows.
/// - `&mut [f32]` - Destination chunk of contiguous rows.
/// - `usize` - Length of each row.
/// - `[usize; 3]` - Integer box radii for the three passes.
fn box_3pass_chunk(src_chunk: &[f32], dst_chunk: &mut [f32], row_len: usize, radii: [usize; 3]) {
    let mut tmp_a: Vec<f32> = vec![0.0; row_len];
    let mut tmp_b: Vec<f32> = vec![0.0; row_len];
    for (d_row, s_row) in dst_chunk.chunks_mut(row_len).zip(src_chunk.chunks(row_len)) {
        box_3pass_row(s_row, d_row, &mut tmp_a, &mut tmp_b, radii);
    }
}

/// Execute 3-pass O(1) box blur with L1-tiled transpose and exact small-Gaussian fallback for `radius <= 2.0`.
///
/// # Arguments
///
/// - `&[f32]` - Row-major input scalar plane.
/// - `usize` - Plane width in pixels.
/// - `usize` - Plane height in pixels.
/// - `f32` - Blur radius in pixels (`sigma = radius * 0.5`).
///
/// # Returns
///
/// - `Result<Vec<f32>, String>` - Blurred scalar plane or dimension mismatch error.
pub(crate) fn box_blur_3pass_inner(
    plane: &[f32],
    width: usize,
    height: usize,
    radius: f32,
) -> Result<Vec<f32>, String> {
    if width.checked_mul(height) != Some(plane.len()) {
        return Err(ERROR_PLANE_MISMATCH.to_owned());
    }
    if width == 0 || height == 0 {
        return Ok(Vec::new());
    }
    if !radius.is_finite() || radius <= 0.0 || (width == 1 && height == 1) {
        return Ok(plane.to_vec());
    }
    if radius <= BOX_BLUR_SMALL_RADIUS {
        let kernel: Vec<f32> = gaussian_kernel_1d(radius * 0.5);
        return convolve_separable_inner(plane, width, height, &kernel, &kernel);
    }
    let radii: [usize; 3] = kovesi_box_radii(radius * 0.5);
    let n: usize = width * height;
    let mut horiz: Vec<f32> = vec![0.0; n];
    let h_chunk_elems: usize = TRANSPOSE_TILE * width;
    if n >= MATH_PAR_THRESHOLD {
        horiz
            .par_chunks_mut(h_chunk_elems)
            .zip(plane.par_chunks(h_chunk_elems))
            .for_each(|(dst_chunk, src_chunk): (&mut [f32], &[f32])| {
                box_3pass_chunk(src_chunk, dst_chunk, width, radii);
            });
    } else {
        horiz
            .chunks_mut(h_chunk_elems)
            .zip(plane.chunks(h_chunk_elems))
            .for_each(|(dst_chunk, src_chunk): (&mut [f32], &[f32])| {
                box_3pass_chunk(src_chunk, dst_chunk, width, radii);
            });
    }
    if height == 1 {
        return Ok(horiz);
    }
    let mut trans_in: Vec<f32> = vec![0.0; n];
    transpose_plane_tiled(&horiz, &mut trans_in, width, height);
    let mut trans_out: Vec<f32> = vec![0.0; n];
    let v_chunk_elems: usize = TRANSPOSE_TILE * height;
    if n >= MATH_PAR_THRESHOLD {
        trans_out
            .par_chunks_mut(v_chunk_elems)
            .zip(trans_in.par_chunks(v_chunk_elems))
            .for_each(|(dst_chunk, src_chunk): (&mut [f32], &[f32])| {
                box_3pass_chunk(src_chunk, dst_chunk, height, radii);
            });
    } else {
        trans_out
            .chunks_mut(v_chunk_elems)
            .zip(trans_in.chunks(v_chunk_elems))
            .for_each(|(dst_chunk, src_chunk): (&mut [f32], &[f32])| {
                box_3pass_chunk(src_chunk, dst_chunk, height, radii);
            });
    }
    transpose_plane_tiled(&trans_out, &mut horiz, height, width);
    Ok(horiz)
}

/// Convolve one contiguous row with a 1D kernel using 8-wide autovectorizable interior chunks.
///
/// # Arguments
///
/// - `&[f32]` - Input row slice.
/// - `&mut [f32]` - Output row slice of identical length.
/// - `&[f32]` - Non-empty 1D convolution kernel centered at `kernel.len() / 2`.
fn convolve_row_1d(src: &[f32], dst: &mut [f32], kernel: &[f32]) {
    let width: usize = src.len();
    let k_len: usize = kernel.len();
    if k_len == 1 {
        let w0: f32 = kernel[0];
        for (d, &s) in dst.iter_mut().zip(src.iter()) {
            *d = s * w0;
        }
        return;
    }
    let rx: usize = k_len / 2;
    let right_pad: usize = k_len - 1 - rx;
    let left_end: usize = rx.min(width);
    let right_start: usize = width.saturating_sub(right_pad).max(left_end);
    let w_last: isize = width as isize - 1;
    for (x, dst_val) in dst[..left_end].iter_mut().enumerate() {
        let mut acc: f32 = 0.0;
        for (k, &w) in kernel.iter().enumerate() {
            let sx: usize = (x as isize + k as isize - rx as isize).clamp(0, w_last) as usize;
            acc += src[sx] * w;
        }
        *dst_val = acc;
    }
    if right_start > left_end {
        let interior: &mut [f32] = &mut dst[left_end..right_start];
        let (chunks, rem): (&mut [[f32; 8]], &mut [f32]) = interior.as_chunks_mut::<8>();
        for (chunk_idx, out8) in chunks.iter_mut().enumerate() {
            let base_x: usize = left_end + chunk_idx * 8 - rx;
            let mut acc: [f32; 8] = [0.0; 8];
            for (k, &w) in kernel.iter().enumerate() {
                let s_off: usize = base_x + k;
                let s8: &[f32] = &src[s_off..s_off + 8];
                for lane in 0..8 {
                    acc[lane] += s8[lane] * w;
                }
            }
            *out8 = acc;
        }
        let rem_start: usize = left_end + chunks.len() * 8;
        for (i, d) in rem.iter_mut().enumerate() {
            let base_x: usize = rem_start + i - rx;
            let mut acc: f32 = 0.0;
            for (k, &w) in kernel.iter().enumerate() {
                acc += src[base_x + k] * w;
            }
            *d = acc;
        }
    }
    for (offset, dst_val) in dst[right_start..width].iter_mut().enumerate() {
        let x: usize = right_start + offset;
        let mut acc: f32 = 0.0;
        for (k, &w) in kernel.iter().enumerate() {
            let sx: usize = (x as isize + k as isize - rx as isize).clamp(0, w_last) as usize;
            acc += src[sx] * w;
        }
        *dst_val = acc;
    }
}

/// Apply the 1D vertical convolution pass to a strip of rows with L1 column tiling and 8-wide SIMD.
///
/// # Arguments
///
/// - `&[f32]` - Horizontally convolved intermediate strip starting at row `src_y0`.
/// - `&mut [f32]` - Destination strip covering rows `dst_y0..(dst_y0 + strip_rows)`.
/// - `(usize, usize, usize, usize, usize)` - Packed `(width, total_h, dst_y0, strip_rows, src_y0)`.
/// - `&[f32]` - Vertical 1D convolution kernel centered at `kernel_y.len() / 2`.
fn convolve_vertical_strip(
    tmp: &[f32],
    dst_strip: &mut [f32],
    dims: (usize, usize, usize, usize, usize),
    kernel_y: &[f32],
) {
    let (width, total_h, dst_y0, strip_rows, src_y0): (usize, usize, usize, usize, usize) = dims;
    let ry: isize = (kernel_y.len() / 2) as isize;
    let h_last: isize = total_h as isize - 1;
    let mut tx0: usize = 0;
    while tx0 < width {
        let tx1: usize = (tx0 + CONV_TILE_W).min(width);
        let tile_w: usize = tx1 - tx0;
        for local_y in 0..strip_rows {
            let dst_y: usize = dst_y0 + local_y;
            let dst_slice: &mut [f32] =
                &mut dst_strip[local_y * width + tx0..local_y * width + tx1];
            dst_slice.fill(0.0);
            let (dst_q, dst_rem): (&mut [[f32; 8]], &mut [f32]) = dst_slice.as_chunks_mut::<8>();
            for (k, &w) in kernel_y.iter().enumerate() {
                let sy: usize = (dst_y as isize + k as isize - ry).clamp(0, h_last) as usize;
                let tmp_off: usize = (sy - src_y0) * width + tx0;
                let src_slice: &[f32] = &tmp[tmp_off..tmp_off + tile_w];
                let (src_q, src_rem): (&[[f32; 8]], &[f32]) = src_slice.as_chunks::<8>();
                for (d8, s8) in dst_q.iter_mut().zip(src_q.iter()) {
                    for lane in 0..8 {
                        d8[lane] += s8[lane] * w;
                    }
                }
                for (d, &s) in dst_rem.iter_mut().zip(src_rem.iter()) {
                    *d += s * w;
                }
            }
        }
        tx0 = tx1;
    }
}

/// Execute one strip-fused horizontal-then-vertical separable convolution band.
///
/// # Arguments
///
/// - `&[f32]` - Full source plane.
/// - `(usize, usize, usize)` - Packed `(width, height, strip_idx)`.
/// - `&mut [f32]` - Contiguous destination strip slice.
/// - `&[f32]` - Horizontal 1D kernel.
/// - `&[f32]` - Vertical 1D kernel.
fn convolve_fused_strip(
    plane: &[f32],
    dims: (usize, usize, usize),
    dst_strip: &mut [f32],
    kernel_x: &[f32],
    kernel_y: &[f32],
) {
    let (width, height, strip_idx): (usize, usize, usize) = dims;
    let ry: usize = kernel_y.len() / 2;
    let right_pad_y: usize = kernel_y.len() - 1 - ry;
    let dst_y0: usize = strip_idx * CONV_STRIP_ROWS;
    let strip_rows: usize = dst_strip.len() / width;
    let dst_y1: usize = dst_y0 + strip_rows - 1;
    let src_y0: usize = dst_y0.saturating_sub(ry);
    let src_y1: usize = (dst_y1 + right_pad_y).min(height - 1);
    let src_rows: usize = src_y1 - src_y0 + 1;
    let mut tmp: Vec<f32> = vec![0.0; src_rows * width];
    for local_sy in 0..src_rows {
        let sy: usize = src_y0 + local_sy;
        convolve_row_1d(
            &plane[sy * width..(sy + 1) * width],
            &mut tmp[local_sy * width..(local_sy + 1) * width],
            kernel_x,
        );
    }
    convolve_vertical_strip(
        &tmp,
        dst_strip,
        (width, height, dst_y0, strip_rows, src_y0),
        kernel_y,
    );
}

/// Execute separable 2D plane convolution with L2 strip fusion and 8-wide SIMD kernels.
///
/// # Arguments
///
/// - `&[f32]` - Row-major input scalar plane (`len == width * height`).
/// - `usize` - Plane width in pixels.
/// - `usize` - Plane height in pixels.
/// - `&[f32]` - Horizontal 1D kernel.
/// - `&[f32]` - Vertical 1D kernel.
///
/// # Returns
///
/// - `Result<Vec<f32>, String>` - Convolved plane or dimension mismatch error.
pub(crate) fn convolve_separable_inner(
    plane: &[f32],
    width: usize,
    height: usize,
    kernel_x: &[f32],
    kernel_y: &[f32],
) -> Result<Vec<f32>, String> {
    if width.checked_mul(height) != Some(plane.len()) {
        return Err(ERROR_PLANE_MISMATCH.to_owned());
    }
    if width == 0 || height == 0 {
        return Ok(Vec::new());
    }
    if kernel_x.is_empty() || kernel_y.is_empty() {
        return Ok(plane.to_vec());
    }
    let n: usize = width * height;
    let mut out: Vec<f32> = vec![0.0; n];
    if kernel_y.len() <= CONV_MAX_STRIP_KERNEL {
        let strip_elems: usize = CONV_STRIP_ROWS * width;
        if n >= MATH_PAR_THRESHOLD {
            out.par_chunks_mut(strip_elems).enumerate().for_each(
                |(strip_idx, dst_strip): (usize, &mut [f32])| {
                    convolve_fused_strip(
                        plane,
                        (width, height, strip_idx),
                        dst_strip,
                        kernel_x,
                        kernel_y,
                    );
                },
            );
        } else {
            out.chunks_mut(strip_elems).enumerate().for_each(
                |(strip_idx, dst_strip): (usize, &mut [f32])| {
                    convolve_fused_strip(
                        plane,
                        (width, height, strip_idx),
                        dst_strip,
                        kernel_x,
                        kernel_y,
                    );
                },
            );
        }
        return Ok(out);
    }
    let mut tmp: Vec<f32> = vec![0.0; n];
    if n >= MATH_PAR_THRESHOLD {
        tmp.par_chunks_mut(width)
            .zip(plane.par_chunks(width))
            .for_each(|(dst_row, src_row): (&mut [f32], &[f32])| {
                convolve_row_1d(src_row, dst_row, kernel_x);
            });
    } else {
        for (dst_row, src_row) in tmp.chunks_mut(width).zip(plane.chunks(width)) {
            convolve_row_1d(src_row, dst_row, kernel_x);
        }
    }
    let strip_elems: usize = CONV_STRIP_ROWS * width;
    if n >= MATH_PAR_THRESHOLD {
        out.par_chunks_mut(strip_elems).enumerate().for_each(
            |(strip_idx, dst_strip): (usize, &mut [f32])| {
                let dst_y0: usize = strip_idx * CONV_STRIP_ROWS;
                let strip_rows: usize = dst_strip.len() / width;
                convolve_vertical_strip(
                    &tmp,
                    dst_strip,
                    (width, height, dst_y0, strip_rows, 0),
                    kernel_y,
                );
            },
        );
    } else {
        out.chunks_mut(strip_elems).enumerate().for_each(
            |(strip_idx, dst_strip): (usize, &mut [f32])| {
                let dst_y0: usize = strip_idx * CONV_STRIP_ROWS;
                let strip_rows: usize = dst_strip.len() / width;
                convolve_vertical_strip(
                    &tmp,
                    dst_strip,
                    (width, height, dst_y0, strip_rows, 0),
                    kernel_y,
                );
            },
        );
    }
    Ok(out)
}

/// Sanitize a real sample for FFT butterfly stability (`NaN`/`±Inf` -> `0.0`, clamped to `±FFT_CLAMP_LIMIT`).
///
/// # Arguments
///
/// - `f32` - Raw scalar input sample.
///
/// # Returns
///
/// - `f32` - Finite bounded real value.
fn sanitize_fft_val(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(-FFT_CLAMP_LIMIT, FFT_CLAMP_LIMIT)
    } else {
        0.0
    }
}

/// Transpose one band of complex `[f32; 2]` rows using a 16x16 L1 stack tile.
///
/// # Arguments
///
/// - `&[[f32; 2]]` - Source complex matrix (`width * height`).
/// - `usize` - Source width.
/// - `usize` - Source height.
/// - `usize` - Band index in units of `TRANSPOSE_TILE_WIDE`.
/// - `&mut [[f32; 2]]` - Destination transposed band slice.
fn transpose_complex_band(
    src: &[[f32; 2]],
    width: usize,
    height: usize,
    band_idx: usize,
    dst_band: &mut [[f32; 2]],
) {
    let sx0: usize = band_idx * TRANSPOSE_TILE_WIDE;
    let band_cols: usize = dst_band.len() / height;
    let mut tile: [[[f32; 2]; TRANSPOSE_TILE_WIDE]; TRANSPOSE_TILE_WIDE] =
        [[[0.0; 2]; TRANSPOSE_TILE_WIDE]; TRANSPOSE_TILE_WIDE];
    let mut sy0: usize = 0;
    while sy0 < height {
        let sy_len: usize = (height - sy0).min(TRANSPOSE_TILE_WIDE);
        for (local_y, tile_row) in tile[..sy_len].iter_mut().enumerate() {
            let src_off: usize = (sy0 + local_y) * width + sx0;
            tile_row[..band_cols].copy_from_slice(&src[src_off..src_off + band_cols]);
        }
        for (local_x, dst_row) in dst_band.chunks_mut(height).enumerate() {
            let dst_slice: &mut [[f32; 2]] = &mut dst_row[sy0..sy0 + sy_len];
            for (d_val, tile_row) in dst_slice.iter_mut().zip(tile[..sy_len].iter()) {
                *d_val = tile_row[local_x];
            }
        }
        sy0 += TRANSPOSE_TILE_WIDE;
    }
}

/// Transpose a `width x height` complex plane into `height x width` in parallel using L1-resident tiles.
///
/// # Arguments
///
/// - `&[[f32; 2]]` - Source complex matrix (`width * height`).
/// - `&mut [[f32; 2]]` - Destination complex matrix (`height * width`).
/// - `usize` - Source width.
/// - `usize` - Source height.
fn transpose_complex_tiled(src: &[[f32; 2]], dst: &mut [[f32; 2]], width: usize, height: usize) {
    if width == 0 || height == 0 {
        return;
    }
    let band_elems: usize = TRANSPOSE_TILE_WIDE * height;
    if width * height >= MATH_PAR_THRESHOLD {
        dst.par_chunks_mut(band_elems).enumerate().for_each(
            |(band_idx, dst_band): (usize, &mut [[f32; 2]])| {
                transpose_complex_band(src, width, height, band_idx, dst_band);
            },
        );
    } else {
        dst.chunks_mut(band_elems).enumerate().for_each(
            |(band_idx, dst_band): (usize, &mut [[f32; 2]])| {
                transpose_complex_band(src, width, height, band_idx, dst_band);
            },
        );
    }
}

/// Build bit-reversal indices and packed per-stage twiddle factors for a power-of-two 1D radix-2 FFT.
///
/// # Arguments
///
/// - `usize` - Power-of-two transform length.
/// - `bool` - Inverse FFT (`+2*pi` exponent) when `true`, forward (`-2*pi`) when `false`.
///
/// # Returns
///
/// - `(Vec<usize>, Vec<[f32; 2]>)` - Bit-reversal table of length `n` and packed twiddles for stages `len >= 8`.
fn build_fft_plan(n: usize, inverse: bool) -> (Vec<usize>, Vec<[f32; 2]>) {
    let bits: u32 = n.trailing_zeros();
    let mut bitrev: Vec<usize> = Vec::with_capacity(n);
    for i in 0..n {
        let rev: usize = if bits == 0 {
            0
        } else {
            i.reverse_bits() >> (usize::BITS - bits)
        };
        bitrev.push(rev);
    }
    let sign: f64 = if inverse { 2.0 } else { -2.0 };
    let mut twiddles: Vec<[f32; 2]> = Vec::with_capacity(n);
    let mut len: usize = 8;
    while len <= n {
        let half: usize = len / 2;
        let step: f64 = sign * consts::PI / len as f64;
        for k in 0..half {
            let (s, c): (f64, f64) = (step * k as f64).sin_cos();
            twiddles.push([c as f32, s as f32]);
        }
        len *= 2;
    }
    (bitrev, twiddles)
}

/// Execute an in-place iterative Cooley-Tukey radix-2 1D FFT using precomputed bit-reversal and twiddle tables.
///
/// # Arguments
///
/// - `&mut [[f32; 2]]` - Power-of-two complex buffer transformed in place.
/// - `&[usize]` - Precomputed bit-reversal permutation.
/// - `&[[f32; 2]]` - Precomputed packed stage twiddles for stages `len >= 8`.
/// - `bool` - Inverse transform flag controlling the radix-4 `±i` rotation sign.
fn fft_1d_in_place(buf: &mut [[f32; 2]], bitrev: &[usize], twiddles: &[[f32; 2]], inverse: bool) {
    let n: usize = buf.len();
    if n <= 1 {
        return;
    }
    for (i, &j) in bitrev.iter().enumerate() {
        if i < j {
            buf.swap(i, j);
        }
    }
    for pair in buf.as_chunks_mut::<2>().0.iter_mut() {
        let a: [f32; 2] = pair[0];
        let b: [f32; 2] = pair[1];
        pair[0] = [a[0] + b[0], a[1] + b[1]];
        pair[1] = [a[0] - b[0], a[1] - b[1]];
    }
    if n >= 4 {
        for quad in buf.as_chunks_mut::<4>().0.iter_mut() {
            let q0: [f32; 2] = quad[0];
            let q1: [f32; 2] = quad[1];
            let q2: [f32; 2] = quad[2];
            let q3: [f32; 2] = quad[3];
            let r3: [f32; 2] = if inverse {
                [-q3[1], q3[0]]
            } else {
                [q3[1], -q3[0]]
            };
            quad[0] = [q0[0] + q2[0], q0[1] + q2[1]];
            quad[2] = [q0[0] - q2[0], q0[1] - q2[1]];
            quad[1] = [q1[0] + r3[0], q1[1] + r3[1]];
            quad[3] = [q1[0] - r3[0], q1[1] - r3[1]];
        }
    }
    let mut len: usize = 8;
    let mut tw_off: usize = 0;
    while len <= n {
        let half: usize = len / 2;
        let stage_tw: &[[f32; 2]] = &twiddles[tw_off..tw_off + half];
        for chunk in buf.chunks_exact_mut(len) {
            let (lo, hi): (&mut [[f32; 2]], &mut [[f32; 2]]) = chunk.split_at_mut(half);
            for ((u_slot, v_slot), &w) in lo.iter_mut().zip(hi.iter_mut()).zip(stage_tw.iter()) {
                let u: [f32; 2] = *u_slot;
                let v: [f32; 2] = *v_slot;
                let tr: f32 = v[0] * w[0] - v[1] * w[1];
                let ti: f32 = v[0] * w[1] + v[1] * w[0];
                *u_slot = [u[0] + tr, u[1] + ti];
                *v_slot = [u[0] - tr, u[1] - ti];
            }
        }
        tw_off += half;
        len *= 2;
    }
}

/// Execute an in-place 2D radix-2 complex FFT via parallel row transforms and L1-tiled transposes.
///
/// # Arguments
///
/// - `&mut [[f32; 2]]` - Power-of-two `fft_w x fft_h` complex matrix.
/// - `usize` - Power-of-two width.
/// - `usize` - Power-of-two height.
/// - `bool` - Inverse transform flag.
fn fft_2d_complex_in_place(buf: &mut [[f32; 2]], fft_w: usize, fft_h: usize, inverse: bool) {
    let total: usize = fft_w * fft_h;
    if fft_w > 1 {
        let (bitrev_x, tw_x): (Vec<usize>, Vec<[f32; 2]>) = build_fft_plan(fft_w, inverse);
        if total >= MATH_PAR_THRESHOLD {
            buf.par_chunks_mut(fft_w).for_each(|row: &mut [[f32; 2]]| {
                fft_1d_in_place(row, &bitrev_x, &tw_x, inverse);
            });
        } else {
            for row in buf.chunks_mut(fft_w) {
                fft_1d_in_place(row, &bitrev_x, &tw_x, inverse);
            }
        }
    }
    if fft_h > 1 {
        let (bitrev_y, tw_y): (Vec<usize>, Vec<[f32; 2]>) = build_fft_plan(fft_h, inverse);
        let mut trans: Vec<[f32; 2]> = vec![[0.0; 2]; total];
        transpose_complex_tiled(buf, &mut trans, fft_w, fft_h);
        if total >= MATH_PAR_THRESHOLD {
            trans
                .par_chunks_mut(fft_h)
                .for_each(|col: &mut [[f32; 2]]| {
                    fft_1d_in_place(col, &bitrev_y, &tw_y, inverse);
                });
        } else {
            for col in trans.chunks_mut(fft_h) {
                fft_1d_in_place(col, &bitrev_y, &tw_y, inverse);
            }
        }
        transpose_complex_tiled(&trans, buf, fft_h, fft_w);
    }
}

/// Compute the forward 2D radix-2 FFT of a real plane zero-padded to powers of two.
///
/// # Arguments
///
/// - `&[f32]` - Input row-major scalar plane.
/// - `usize` - Plane width.
/// - `usize` - Plane height.
///
/// # Returns
///
/// - `Result<(Vec<[f32; 2]>, usize, usize), String>` - Complex spectrum and padded dimensions or error.
pub(crate) fn fft_2d_real_inner(
    plane: &[f32],
    width: usize,
    height: usize,
) -> Result<(Vec<[f32; 2]>, usize, usize), String> {
    if width.checked_mul(height) != Some(plane.len()) {
        return Err(ERROR_PLANE_MISMATCH.to_owned());
    }
    if width == 0 || height == 0 {
        return Ok((Vec::new(), 0, 0));
    }
    let fft_w: usize = width
        .checked_next_power_of_two()
        .ok_or_else(|| ERROR_FFT_DIMS.to_owned())?;
    let fft_h: usize = height
        .checked_next_power_of_two()
        .ok_or_else(|| ERROR_FFT_DIMS.to_owned())?;
    let total: usize = fft_w
        .checked_mul(fft_h)
        .ok_or_else(|| ERROR_FFT_DIMS.to_owned())?;
    let mut spec: Vec<[f32; 2]> = vec![[0.0; 2]; total];
    for (y, src_row) in plane.chunks_exact(width).enumerate() {
        let dst_row: &mut [[f32; 2]] = &mut spec[y * fft_w..y * fft_w + width];
        for (dst_c, &v) in dst_row.iter_mut().zip(src_row.iter()) {
            *dst_c = [sanitize_fft_val(v), 0.0];
        }
    }
    fft_2d_complex_in_place(&mut spec, fft_w, fft_h, false);
    Ok((spec, fft_w, fft_h))
}

/// Compute the inverse 2D radix-2 FFT returning a real plane cropped to `out_w x out_h`.
///
/// # Arguments
///
/// - `&[[f32; 2]]` - Power-of-two complex spectrum.
/// - `usize` - Spectrum width.
/// - `usize` - Spectrum height.
/// - `usize` - Output crop width.
/// - `usize` - Output crop height.
///
/// # Returns
///
/// - `Result<Vec<f32>, String>` - Reconstructed real plane or error.
pub(crate) fn ifft_2d_real_inner(
    spectrum: &[[f32; 2]],
    fft_w: usize,
    fft_h: usize,
    out_w: usize,
    out_h: usize,
) -> Result<Vec<f32>, String> {
    if fft_w == 0 || fft_h == 0 {
        if spectrum.is_empty() && out_w == 0 && out_h == 0 {
            return Ok(Vec::new());
        }
        return Err(ERROR_FFT_DIMS.to_owned());
    }
    if !fft_w.is_power_of_two()
        || !fft_h.is_power_of_two()
        || fft_w.checked_mul(fft_h) != Some(spectrum.len())
    {
        return Err(ERROR_FFT_DIMS.to_owned());
    }
    if out_w > fft_w || out_h > fft_h {
        return Err(ERROR_FFT_CROP.to_owned());
    }
    if out_w == 0 || out_h == 0 {
        return Ok(Vec::new());
    }
    let mut buf: Vec<[f32; 2]> = spectrum
        .iter()
        .map(|c: &[f32; 2]| [sanitize_fft_val(c[0]), sanitize_fft_val(c[1])])
        .collect();
    fft_2d_complex_in_place(&mut buf, fft_w, fft_h, true);
    let inv_n: f32 = 1.0 / (fft_w * fft_h) as f32;
    let mut out: Vec<f32> = vec![0.0; out_w * out_h];
    for (y, dst_row) in out.chunks_exact_mut(out_w).enumerate() {
        let src_row: &[[f32; 2]] = &buf[y * fft_w..y * fft_w + out_w];
        for (d, c) in dst_row.iter_mut().zip(src_row.iter()) {
            *d = c[0] * inv_n;
        }
    }
    Ok(out)
}

/// Evaluate symmetric 3-point parabolic subpixel offset from a peak and its two neighbors.
///
/// # Arguments
///
/// - `f32` - Left neighbor correlation response `C(p - 1)`.
/// - `f32` - Peak correlation response `C(p)`.
/// - `f32` - Right neighbor correlation response `C(p + 1)`.
///
/// # Returns
///
/// - `f32` - Symmetric subpixel offset in `[-0.5, 0.5]`.
fn parabolic_subpixel(c_minus: f32, c_center: f32, c_plus: f32) -> f32 {
    let denom: f32 = c_minus - 2.0 * c_center + c_plus;
    if !denom.is_finite() || denom.abs() <= 1.0e-12 {
        return 0.0;
    }
    (0.5 * (c_minus - c_plus) / denom).clamp(-0.5, 0.5)
}

/// Evaluate Catmull-Rom bicubic basis weights and analytical first derivatives for `t in [0, 1)`.
///
/// # Arguments
///
/// - `f64` - Fractional pixel offset in `[0, 1)`.
///
/// # Returns
///
/// - `([f64; 4], [f64; 4])` - Pair of `(weights, derivatives)` for taps `[-1, 0, +1, +2]`.
fn catmull_rom_val_deriv(t: f64) -> ([f64; 4], [f64; 4]) {
    let t2: f64 = t * t;
    let t3: f64 = t2 * t;
    let w: [f64; 4] = [
        -0.5 * t + t2 - 0.5 * t3,
        1.0 - 2.5 * t2 + 1.5 * t3,
        0.5 * t + 2.0 * t2 - 1.5 * t3,
        -0.5 * t2 + 0.5 * t3,
    ];
    let dw: [f64; 4] = [
        -0.5 + 2.0 * t - 1.5 * t2,
        -5.0 * t + 4.5 * t2,
        0.5 + 4.0 * t - 4.5 * t2,
        -t + 1.5 * t2,
    ];
    (w, dw)
}

/// Refine a coarse integer/parabolic FFT shift to sub-0.01px accuracy via zero-mean normalized bicubic Gauss-Newton.
///
/// # Arguments
///
/// - `&[f32]` - Reference plane (`width * height`).
/// - `&[f32]` - Target plane (`width * height`).
/// - `usize` - Plane width.
/// - `usize` - Plane height.
/// - `(f32, f32)` - Initial coarse `(dx, dy)` estimate from FFT phase correlation.
///
/// # Returns
///
/// - `(f32, f32)` - Refined `(dx, dy)` shift (falls back to initial estimate when overlap is too small or degenerate).
fn refine_shift_gauss_newton(
    reference: &[f32],
    target: &[f32],
    width: usize,
    height: usize,
    init: (f32, f32),
) -> (f32, f32) {
    let mut dx: f64 = f64::from(init.0);
    let mut dy: f64 = f64::from(init.1);
    let step: usize = if width * height > 65_536 { 2 } else { 1 };
    let w_i: isize = width as isize;
    let h_i: isize = height as isize;
    let ix0_init: isize = (2.0 - dx).ceil().max(2.0) as isize;
    let ix1_init: isize = (width as f64 - 2.0 - dx).floor().min(width as f64 - 2.0) as isize;
    let iy0_init: isize = (2.0 - dy).ceil().max(2.0) as isize;
    let iy1_init: isize = (height as f64 - 2.0 - dy).floor().min(height as f64 - 2.0) as isize;
    if ix1_init <= ix0_init + 4 || iy1_init <= iy0_init + 4 {
        return init;
    }
    let mut sum_r: f64 = 0.0;
    let mut sum_t: f64 = 0.0;
    let mut count: f64 = 0.0;
    let shift_ix: isize = dx.round() as isize;
    let shift_iy: isize = dy.round() as isize;
    let mut y_scan: isize = iy0_init;
    while y_scan < iy1_init {
        let ty_i: isize = (y_scan + shift_iy).clamp(0, h_i - 1);
        let mut x_scan: isize = ix0_init;
        while x_scan < ix1_init {
            let tx_i: isize = (x_scan + shift_ix).clamp(0, w_i - 1);
            sum_r += f64::from(sanitize_fft_val(
                reference[y_scan as usize * width + x_scan as usize],
            ));
            sum_t += f64::from(sanitize_fft_val(
                target[ty_i as usize * width + tx_i as usize],
            ));
            count += 1.0;
            x_scan += step as isize;
        }
        y_scan += step as isize;
    }
    if count < 16.0 {
        return init;
    }
    let mean_r: f64 = sum_r / count;
    let mean_t: f64 = sum_t / count;
    let mut var_r: f64 = 0.0;
    let mut var_t: f64 = 0.0;
    let mut y_var: isize = iy0_init;
    while y_var < iy1_init {
        let ty_i: isize = (y_var + shift_iy).clamp(0, h_i - 1);
        let mut x_var: isize = ix0_init;
        while x_var < ix1_init {
            let tx_i: isize = (x_var + shift_ix).clamp(0, w_i - 1);
            let dr: f64 = f64::from(sanitize_fft_val(
                reference[y_var as usize * width + x_var as usize],
            )) - mean_r;
            let dt: f64 = f64::from(sanitize_fft_val(
                target[ty_i as usize * width + tx_i as usize],
            )) - mean_t;
            var_r += dr * dr;
            var_t += dt * dt;
            x_var += step as isize;
        }
        y_var += step as isize;
    }
    if var_r <= 1.0e-12 || var_t <= 1.0e-12 {
        return init;
    }
    let inv_std_r: f64 = 1.0 / (var_r / count).sqrt();
    let inv_std_t: f64 = 1.0 / (var_t / count).sqrt();
    for _ in 0..6 {
        let x0: isize = (2.0 - dx).ceil().max(2.0) as isize;
        let x1: isize = (width as f64 - 2.0 - dx).floor().min(width as f64 - 2.0) as isize;
        let y0: isize = (2.0 - dy).ceil().max(2.0) as isize;
        let y1: isize = (height as f64 - 2.0 - dy).floor().min(height as f64 - 2.0) as isize;
        if x1 <= x0 + 2 || y1 <= y0 + 2 {
            break;
        }
        let fx_floor: f64 = dx.floor();
        let fy_floor: f64 = dy.floor();
        let off_x: isize = fx_floor as isize;
        let off_y: isize = fy_floor as isize;
        let (wx, dwx): ([f64; 4], [f64; 4]) = catmull_rom_val_deriv(dx - fx_floor);
        let (wy, dwy): ([f64; 4], [f64; 4]) = catmull_rom_val_deriv(dy - fy_floor);
        let mut h00: f64 = 0.0;
        let mut h01: f64 = 0.0;
        let mut h11: f64 = 0.0;
        let mut g0: f64 = 0.0;
        let mut g1: f64 = 0.0;
        let mut y: isize = y0;
        while y < y1 {
            let iy: isize = y + off_y;
            let row0: usize = (iy - 1).clamp(0, h_i - 1) as usize * width;
            let row1: usize = iy.clamp(0, h_i - 1) as usize * width;
            let row2: usize = (iy + 1).clamp(0, h_i - 1) as usize * width;
            let row3: usize = (iy + 2).clamp(0, h_i - 1) as usize * width;
            let ref_row: usize = y as usize * width;
            let mut x: isize = x0;
            while x < x1 {
                let ix: isize = x + off_x;
                let c0: usize = (ix - 1).clamp(0, w_i - 1) as usize;
                let c1: usize = ix.clamp(0, w_i - 1) as usize;
                let c2: usize = (ix + 1).clamp(0, w_i - 1) as usize;
                let c3: usize = (ix + 2).clamp(0, w_i - 1) as usize;
                let r_rows: [usize; 4] = [row0, row1, row2, row3];
                let mut val_t: f64 = 0.0;
                let mut gx: f64 = 0.0;
                let mut gy: f64 = 0.0;
                for j in 0..4 {
                    let rb: usize = r_rows[j];
                    let p0: f64 = f64::from(sanitize_fft_val(target[rb + c0]));
                    let p1: f64 = f64::from(sanitize_fft_val(target[rb + c1]));
                    let p2: f64 = f64::from(sanitize_fft_val(target[rb + c2]));
                    let p3: f64 = f64::from(sanitize_fft_val(target[rb + c3]));
                    let row_v: f64 = p0 * wx[0] + p1 * wx[1] + p2 * wx[2] + p3 * wx[3];
                    let row_dx: f64 = p0 * dwx[0] + p1 * dwx[1] + p2 * dwx[2] + p3 * dwx[3];
                    val_t += row_v * wy[j];
                    gx += row_dx * wy[j];
                    gy += row_v * dwy[j];
                }
                let nr: f64 = (f64::from(sanitize_fft_val(reference[ref_row + x as usize]))
                    - mean_r)
                    * inv_std_r;
                let nt: f64 = (val_t - mean_t) * inv_std_t;
                let gx_n: f64 = gx * inv_std_t;
                let gy_n: f64 = gy * inv_std_t;
                let err: f64 = nr - nt;
                h00 += gx_n * gx_n;
                h01 += gx_n * gy_n;
                h11 += gy_n * gy_n;
                g0 += gx_n * err;
                g1 += gy_n * err;
                x += step as isize;
            }
            y += step as isize;
        }
        let det: f64 = h00 * h11 - h01 * h01;
        if !det.is_finite() || det.abs() <= 1.0e-12 {
            break;
        }
        let ddx: f64 = ((h11 * g0 - h01 * g1) / det).clamp(-0.75, 0.75);
        let ddy: f64 = ((h00 * g1 - h01 * g0) / det).clamp(-0.75, 0.75);
        if !ddx.is_finite() || !ddy.is_finite() {
            break;
        }
        dx += ddx;
        dy += ddy;
        if ddx.abs() < 1.0e-5 && ddy.abs() < 1.0e-5 {
            break;
        }
    }
    let drift_x: f64 = (dx - f64::from(init.0)).abs();
    let drift_y: f64 = (dy - f64::from(init.1)).abs();
    if dx.is_finite() && dy.is_finite() && drift_x <= 1.5 && drift_y <= 1.5 {
        (dx as f32, dy as f32)
    } else {
        init
    }
}

/// Build a 1D Tukey flat-top cosine-tapered window (`alpha = 0.25`) of length `n` (all ones when `n < 4`).
///
/// # Arguments
///
/// - `usize` - Axis length.
///
/// # Returns
///
/// - `Vec<f32>` - Window weights in `[0, 1]`.
fn tukey_window_1d(n: usize) -> Vec<f32> {
    if n < 4 {
        return vec![1.0; n];
    }
    let alpha: f64 = 0.25;
    let half_a: f64 = 0.5 * alpha;
    let inv_n1: f64 = 1.0 / (n - 1) as f64;
    (0..n)
        .map(|i: usize| {
            let t: f64 = i as f64 * inv_n1;
            let w: f64 = if t < half_a {
                0.5 * (1.0 - (2.0 * consts::PI * t / alpha).cos())
            } else if t > 1.0 - half_a {
                0.5 * (1.0 - (2.0 * consts::PI * (1.0 - t) / alpha).cos())
            } else {
                1.0
            };
            w as f32
        })
        .collect()
}

/// Estimate subpixel translation `(dx, dy, peak)` of `target` relative to `reference` via windowed 2D FFT phase correlation.
///
/// # Arguments
///
/// - `&[f32]` - Reference plane.
/// - `&[f32]` - Target plane.
/// - `usize` - Plane width.
/// - `usize` - Plane height.
///
/// # Returns
///
/// - `Result<(f32, f32, f32), String>` - Estimated `(dx, dy, peak)` or dimension error.
pub(crate) fn phase_correlate_subpixel_inner(
    reference: &[f32],
    target: &[f32],
    width: usize,
    height: usize,
) -> Result<(f32, f32, f32), String> {
    if width.checked_mul(height) != Some(reference.len()) || reference.len() != target.len() {
        return Err(ERROR_PLANE_MISMATCH.to_owned());
    }
    if width <= 1 || height <= 1 {
        return Ok((0.0, 0.0, 0.0));
    }
    let n: usize = width * height;
    let inv_count: f64 = 1.0 / n as f64;
    let ref_mean: f32 = (reference
        .iter()
        .map(|&v: &f32| f64::from(sanitize_fft_val(v)))
        .sum::<f64>()
        * inv_count) as f32;
    let tgt_mean: f32 = (target
        .iter()
        .map(|&v: &f32| f64::from(sanitize_fft_val(v)))
        .sum::<f64>()
        * inv_count) as f32;
    let wx: Vec<f32> = tukey_window_1d(width);
    let wy: Vec<f32> = tukey_window_1d(height);
    let fft_w: usize = width
        .checked_next_power_of_two()
        .ok_or_else(|| ERROR_FFT_DIMS.to_owned())?;
    let fft_h: usize = height
        .checked_next_power_of_two()
        .ok_or_else(|| ERROR_FFT_DIMS.to_owned())?;
    let total: usize = fft_w
        .checked_mul(fft_h)
        .ok_or_else(|| ERROR_FFT_DIMS.to_owned())?;
    let mut spec_ref: Vec<[f32; 2]> = vec![[0.0; 2]; total];
    let mut spec_tgt: Vec<[f32; 2]> = vec![[0.0; 2]; total];
    for (y, &wy_v) in wy.iter().enumerate() {
        let src_off: usize = y * width;
        let dst_off: usize = y * fft_w;
        for (x, &wx_v) in wx.iter().enumerate() {
            let win: f32 = wx_v * wy_v;
            spec_ref[dst_off + x] = [
                (sanitize_fft_val(reference[src_off + x]) - ref_mean) * win,
                0.0,
            ];
            spec_tgt[dst_off + x] = [
                (sanitize_fft_val(target[src_off + x]) - tgt_mean) * win,
                0.0,
            ];
        }
    }
    fft_2d_complex_in_place(&mut spec_ref, fft_w, fft_h, false);
    fft_2d_complex_in_place(&mut spec_tgt, fft_w, fft_h, false);
    let mut peak_r: f32 = 0.0;
    let mut peak_t: f32 = 0.0;
    for (r_c, t_c) in spec_ref.iter().zip(spec_tgt.iter()) {
        let mr: f32 = r_c[0].abs().max(r_c[1].abs());
        let mt: f32 = t_c[0].abs().max(t_c[1].abs());
        if mr > peak_r {
            peak_r = mr;
        }
        if mt > peak_t {
            peak_t = mt;
        }
    }
    if !peak_r.is_finite() || !peak_t.is_finite() || peak_r <= 1.0e-30 || peak_t <= 1.0e-30 {
        return Ok((0.0, 0.0, 0.0));
    }
    let inv_r: f32 = 1.0 / peak_r;
    let inv_t: f32 = 1.0 / peak_t;
    let mut max_mag: f32 = 0.0;
    for (r_c, t_c) in spec_ref.iter_mut().zip(spec_tgt.iter()) {
        let rr: f32 = r_c[0] * inv_r;
        let ri: f32 = r_c[1] * inv_r;
        let tr: f32 = t_c[0] * inv_t;
        let ti: f32 = t_c[1] * inv_t;
        let re: f32 = rr * tr + ri * ti;
        let im: f32 = rr * ti - ri * tr;
        let mag: f32 = (re * re + im * im).sqrt();
        if mag > max_mag {
            max_mag = mag;
        }
        *r_c = [re, im];
    }
    if !max_mag.is_finite() || max_mag <= 1.0e-12 {
        return Ok((0.0, 0.0, 0.0));
    }
    let eps: f32 = 1.0e-7 * max_mag.max(1.0e-6);
    if total >= MATH_PAR_THRESHOLD {
        spec_ref
            .par_chunks_mut(4096)
            .for_each(|chunk: &mut [[f32; 2]]| {
                for c in chunk.iter_mut() {
                    let inv_m: f32 = 1.0 / ((c[0] * c[0] + c[1] * c[1]).sqrt() + eps);
                    c[0] *= inv_m;
                    c[1] *= inv_m;
                }
            });
    } else {
        for c in spec_ref.iter_mut() {
            let inv_m: f32 = 1.0 / ((c[0] * c[0] + c[1] * c[1]).sqrt() + eps);
            c[0] *= inv_m;
            c[1] *= inv_m;
        }
    }
    fft_2d_complex_in_place(&mut spec_ref, fft_w, fft_h, true);
    let inv_total: f32 = 1.0 / total as f32;
    let mut peak_idx: usize = 0;
    let mut peak_val: f32 = f32::NEG_INFINITY;
    for (idx, c) in spec_ref.iter().enumerate() {
        let v: f32 = c[0] * inv_total;
        if v > peak_val {
            peak_val = v;
            peak_idx = idx;
        }
    }
    if !peak_val.is_finite() || peak_val <= 1.0e-9 {
        return Ok((0.0, 0.0, 0.0));
    }
    let px: usize = peak_idx % fft_w;
    let py: usize = peak_idx / fft_w;
    let xm: usize = (px + fft_w - 1) % fft_w;
    let xp: usize = (px + 1) % fft_w;
    let ym: usize = (py + fft_h - 1) % fft_h;
    let yp: usize = (py + 1) % fft_h;
    let frac_x: f32 = parabolic_subpixel(
        spec_ref[py * fft_w + xm][0] * inv_total,
        peak_val,
        spec_ref[py * fft_w + xp][0] * inv_total,
    );
    let frac_y: f32 = parabolic_subpixel(
        spec_ref[ym * fft_w + px][0] * inv_total,
        peak_val,
        spec_ref[yp * fft_w + px][0] * inv_total,
    );
    let base_x: f32 = if px * 2 > fft_w {
        px as f32 - fft_w as f32
    } else {
        px as f32
    };
    let base_y: f32 = if py * 2 > fft_h {
        py as f32 - fft_h as f32
    } else {
        py as f32
    };
    let coarse: (f32, f32) = (base_x + frac_x, base_y + frac_y);
    let (dx, dy): (f32, f32) = refine_shift_gauss_newton(reference, target, width, height, coarse);
    Ok((dx, dy, peak_val))
}

/// Sanitize NaN values to `0.0` for morphological min/max operations while preserving finite/infinite ordering.
///
/// # Arguments
///
/// - `f32` - Input sample.
///
/// # Returns
///
/// - `f32` - Non-NaN value.
fn sanitize_morph_val(v: f32) -> f32 {
    if v.is_nan() { 0.0 } else { v }
}

/// Execute O(1)-per-pixel 1D Van Herk / Gil-Werman sliding min or max on one row.
///
/// # Arguments
///
/// - `&[f32]` - Input row slice of length `n`.
/// - `&mut [f32]` - Output row slice of length `n`.
/// - `usize` - Non-negative structuring half-width.
/// - `bool` - Maximum (dilation) when `true`, minimum (erosion) when `false`.
/// - `&mut (&mut [f32], &mut [f32], &mut [f32])` - Reusable `(pad, g, h)` scratch buffers (`len >= n + 2 * radius`).
fn van_herk_1d(
    src: &[f32],
    dst: &mut [f32],
    radius: usize,
    is_dilate: bool,
    scratch: &mut (&mut [f32], &mut [f32], &mut [f32]),
) {
    let n: usize = src.len();
    if n == 0 {
        return;
    }
    if radius == 0 || n == 1 {
        for (d, &s) in dst.iter_mut().zip(src.iter()) {
            *d = sanitize_morph_val(s);
        }
        return;
    }
    if radius >= n - 1 {
        let mut extremum: f32 = sanitize_morph_val(src[0]);
        for &s in src[1..].iter() {
            let v: f32 = sanitize_morph_val(s);
            extremum = if is_dilate {
                extremum.max(v)
            } else {
                extremum.min(v)
            };
        }
        dst.fill(extremum);
        return;
    }
    let k: usize = 2 * radius + 1;
    let pad_len: usize = n + 2 * radius;
    let pad: &mut [f32] = &mut scratch.0[..pad_len];
    let g: &mut [f32] = &mut scratch.1[..pad_len];
    let h: &mut [f32] = &mut scratch.2[..pad_len];
    let first: f32 = sanitize_morph_val(src[0]);
    let last: f32 = sanitize_morph_val(src[n - 1]);
    pad[..radius].fill(first);
    for (p, &s) in pad[radius..radius + n].iter_mut().zip(src.iter()) {
        *p = sanitize_morph_val(s);
    }
    pad[radius + n..pad_len].fill(last);
    let mut b_start: usize = 0;
    while b_start < pad_len {
        let b_end: usize = (b_start + k).min(pad_len);
        let mut acc_g: f32 = pad[b_start];
        g[b_start] = acc_g;
        for (g_slot, &p_val) in g[b_start + 1..b_end]
            .iter_mut()
            .zip(pad[b_start + 1..b_end].iter())
        {
            acc_g = if is_dilate {
                acc_g.max(p_val)
            } else {
                acc_g.min(p_val)
            };
            *g_slot = acc_g;
        }
        let mut acc_h: f32 = pad[b_end - 1];
        h[b_end - 1] = acc_h;
        for (h_slot, &p_val) in h[b_start..b_end - 1]
            .iter_mut()
            .rev()
            .zip(pad[b_start..b_end - 1].iter().rev())
        {
            acc_h = if is_dilate {
                acc_h.max(p_val)
            } else {
                acc_h.min(p_val)
            };
            *h_slot = acc_h;
        }
        b_start = b_end;
    }
    let span_off: usize = k - 1;
    if is_dilate {
        for (d, (&hv, &gv)) in dst
            .iter_mut()
            .zip(h[..n].iter().zip(g[span_off..span_off + n].iter()))
        {
            *d = hv.max(gv);
        }
    } else {
        for (d, (&hv, &gv)) in dst
            .iter_mut()
            .zip(h[..n].iter().zip(g[span_off..span_off + n].iter()))
        {
            *d = hv.min(gv);
        }
    }
}

/// Apply 1D Van Herk morphology across a chunk of contiguous rows reusing one scratch triple.
///
/// # Arguments
///
/// - `&[f32]` - Source chunk of contiguous rows.
/// - `&mut [f32]` - Destination chunk of contiguous rows.
/// - `usize` - Length of each row.
/// - `usize` - Structuring half-width.
/// - `bool` - Dilation when `true`, erosion when `false`.
fn van_herk_chunk(
    src_chunk: &[f32],
    dst_chunk: &mut [f32],
    row_len: usize,
    radius: usize,
    is_dilate: bool,
) {
    let eff_pad: usize = if radius > 0 && radius < row_len.saturating_sub(1) {
        row_len + 2 * radius
    } else {
        1
    };
    let mut pad: Vec<f32> = vec![0.0; eff_pad];
    let mut g: Vec<f32> = vec![0.0; eff_pad];
    let mut h: Vec<f32> = vec![0.0; eff_pad];
    let mut scratch: (&mut [f32], &mut [f32], &mut [f32]) = (&mut pad, &mut g, &mut h);
    for (d_row, s_row) in dst_chunk.chunks_mut(row_len).zip(src_chunk.chunks(row_len)) {
        van_herk_1d(s_row, d_row, radius, is_dilate, &mut scratch);
    }
}

/// Execute separable 2D Van Herk rectangular erosion or dilation using L1-tiled transposes.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane.
/// - `usize` - Plane width.
/// - `usize` - Plane height.
/// - `usize` - Structuring half-width.
/// - `bool` - Dilation when `true`, erosion when `false`.
///
/// # Returns
///
/// - `Result<Vec<f32>, String>` - Morphologically filtered plane or dimension error.
pub(crate) fn morph_rect_inner(
    plane: &[f32],
    width: usize,
    height: usize,
    radius: usize,
    is_dilate: bool,
) -> Result<Vec<f32>, String> {
    if width.checked_mul(height) != Some(plane.len()) {
        return Err(ERROR_PLANE_MISMATCH.to_owned());
    }
    if width == 0 || height == 0 {
        return Ok(Vec::new());
    }
    let n: usize = width * height;
    let mut horiz: Vec<f32> = vec![0.0; n];
    let h_chunk_elems: usize = TRANSPOSE_TILE * width;
    if n >= MATH_PAR_THRESHOLD {
        horiz
            .par_chunks_mut(h_chunk_elems)
            .zip(plane.par_chunks(h_chunk_elems))
            .for_each(|(dst_chunk, src_chunk): (&mut [f32], &[f32])| {
                van_herk_chunk(src_chunk, dst_chunk, width, radius, is_dilate);
            });
    } else {
        horiz
            .chunks_mut(h_chunk_elems)
            .zip(plane.chunks(h_chunk_elems))
            .for_each(|(dst_chunk, src_chunk): (&mut [f32], &[f32])| {
                van_herk_chunk(src_chunk, dst_chunk, width, radius, is_dilate);
            });
    }
    if height == 1 || radius == 0 {
        return Ok(horiz);
    }
    let mut trans_in: Vec<f32> = vec![0.0; n];
    transpose_plane_tiled(&horiz, &mut trans_in, width, height);
    let mut trans_out: Vec<f32> = vec![0.0; n];
    let v_chunk_elems: usize = TRANSPOSE_TILE * height;
    if n >= MATH_PAR_THRESHOLD {
        trans_out
            .par_chunks_mut(v_chunk_elems)
            .zip(trans_in.par_chunks(v_chunk_elems))
            .for_each(|(dst_chunk, src_chunk): (&mut [f32], &[f32])| {
                van_herk_chunk(src_chunk, dst_chunk, height, radius, is_dilate);
            });
    } else {
        trans_out
            .chunks_mut(v_chunk_elems)
            .zip(trans_in.chunks(v_chunk_elems))
            .for_each(|(dst_chunk, src_chunk): (&mut [f32], &[f32])| {
                van_herk_chunk(src_chunk, dst_chunk, height, radius, is_dilate);
            });
    }
    transpose_plane_tiled(&trans_out, &mut horiz, height, width);
    Ok(horiz)
}

/// Dilate a binary mask by an exact Euclidean disk of radius `radius` using O(N) 2D EDT.
///
/// # Arguments
///
/// - `&[bool]` - Input binary mask.
/// - `usize` - Mask width.
/// - `usize` - Mask height.
/// - `f32` - Disk radius in pixels.
///
/// # Returns
///
/// - `Result<Vec<bool>, String>` - Disk-dilated mask or dimension error.
pub(crate) fn dilate_disk_mask_inner(
    mask: &[bool],
    width: usize,
    height: usize,
    radius: f32,
) -> Result<Vec<bool>, String> {
    if width.checked_mul(height) != Some(mask.len()) {
        return Err(ERROR_PLANE_MISMATCH.to_owned());
    }
    if width == 0 || height == 0 {
        return Ok(Vec::new());
    }
    if !radius.is_finite() || radius <= 0.0 {
        return Ok(mask.to_vec());
    }
    let dt2: Vec<f32> = distance_transform_2d_inner(mask, width, height)?;
    let r2: f64 = f64::from(radius) * f64::from(radius);
    Ok(dt2.into_iter().map(|d2: f32| f64::from(d2) <= r2).collect())
}

/// Erode a binary mask by an exact Euclidean disk of radius `radius` using O(N) 2D EDT duality.
///
/// # Arguments
///
/// - `&[bool]` - Input binary mask.
/// - `usize` - Mask width.
/// - `usize` - Mask height.
/// - `f32` - Disk radius in pixels.
///
/// # Returns
///
/// - `Result<Vec<bool>, String>` - Disk-eroded mask or dimension error.
pub(crate) fn erode_disk_mask_inner(
    mask: &[bool],
    width: usize,
    height: usize,
    radius: f32,
) -> Result<Vec<bool>, String> {
    if width.checked_mul(height) != Some(mask.len()) {
        return Err(ERROR_PLANE_MISMATCH.to_owned());
    }
    if width == 0 || height == 0 {
        return Ok(Vec::new());
    }
    if !radius.is_finite() || radius <= 0.0 {
        return Ok(mask.to_vec());
    }
    let bg: Vec<bool> = mask.iter().map(|&v: &bool| !v).collect();
    let dt2: Vec<f32> = distance_transform_2d_inner(&bg, width, height)?;
    let r2: f64 = f64::from(radius) * f64::from(radius);
    Ok(dt2.into_iter().map(|d2: f32| f64::from(d2) > r2).collect())
}

/// Sanitize a scalar input for `box_mean_var_plane` preventing `f64` squared overflow or NaN poison.
///
/// # Arguments
///
/// - `f32` - Raw scalar input.
///
/// # Returns
///
/// - `f64` - Finite bounded value in `[-MEAN_VAR_CLAMP_LIMIT, MEAN_VAR_CLAMP_LIMIT]`.
fn sanitize_mean_var_val(v: f32) -> f64 {
    if v.is_finite() {
        f64::from(v.clamp(-MEAN_VAR_CLAMP_LIMIT, MEAN_VAR_CLAMP_LIMIT))
    } else {
        0.0
    }
}

/// Run one O(1) clamp-to-edge sliding horizontal mean and squared-mean box pass directly from `f32` into planar `f64`.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar row of length `n`.
/// - `&mut [f64]` - Output horizontal mean row of length `n`.
/// - `&mut [f64]` - Output horizontal squared-mean row of length `n`.
/// - `usize` - Non-negative box half-width (safe for arbitrarily large radii).
fn box_row_mean_sq_f64(src: &[f32], dst_m: &mut [f64], dst_s: &mut [f64], radius: usize) {
    let n: usize = src.len();
    if radius == 0 || n <= 1 {
        for ((dm, ds), &sv) in dst_m.iter_mut().zip(dst_s.iter_mut()).zip(src.iter()) {
            let x: f64 = sanitize_mean_var_val(sv);
            *dm = x;
            *ds = x * x;
        }
        return;
    }
    let inv_w: f64 = 1.0 / (2.0 * radius as f64 + 1.0);
    let first_x: f64 = sanitize_mean_var_val(src[0]);
    let first_s: f64 = first_x * first_x;
    let last_x: f64 = sanitize_mean_var_val(src[n - 1]);
    let last_s: f64 = last_x * last_x;
    let mut acc0: f64 = (radius as f64 + 1.0) * first_x;
    let mut acc1: f64 = (radius as f64 + 1.0) * first_s;
    let direct_end: usize = radius.min(n - 1);
    for &sv in &src[1..=direct_end] {
        let x: f64 = sanitize_mean_var_val(sv);
        acc0 += x;
        acc1 += x * x;
    }
    if radius > n - 1 {
        let extra: f64 = (radius - (n - 1)) as f64;
        acc0 += extra * last_x;
        acc1 += extra * last_s;
    }
    if radius < n / 2 && n > 2 * radius + 1 {
        for (x, (dm, ds)) in dst_m[..radius]
            .iter_mut()
            .zip(dst_s[..radius].iter_mut())
            .enumerate()
        {
            *dm = acc0 * inv_w;
            *ds = acc1 * inv_w;
            let add_v: f64 = sanitize_mean_var_val(src[x + radius + 1]);
            acc0 += add_v - first_x;
            acc1 += add_v * add_v - first_s;
        }
        let mid_end: usize = n - 1 - radius;
        for (offset, (dm, ds)) in dst_m[radius..mid_end]
            .iter_mut()
            .zip(dst_s[radius..mid_end].iter_mut())
            .enumerate()
        {
            let x: usize = radius + offset;
            *dm = acc0 * inv_w;
            *ds = acc1 * inv_w;
            let add_v: f64 = sanitize_mean_var_val(src[x + radius + 1]);
            let sub_v: f64 = sanitize_mean_var_val(src[x - radius]);
            acc0 += add_v - sub_v;
            acc1 += add_v * add_v - sub_v * sub_v;
        }
        for (offset, (dm, ds)) in dst_m[mid_end..n]
            .iter_mut()
            .zip(dst_s[mid_end..n].iter_mut())
            .enumerate()
        {
            let x: usize = mid_end + offset;
            *dm = acc0 * inv_w;
            *ds = acc1 * inv_w;
            if x + 1 < n {
                let sub_v: f64 = sanitize_mean_var_val(src[x - radius]);
                acc0 += last_x - sub_v;
                acc1 += last_s - sub_v * sub_v;
            }
        }
    } else {
        for (x, (dm, ds)) in dst_m.iter_mut().zip(dst_s.iter_mut()).enumerate().take(n) {
            *dm = acc0 * inv_w;
            *ds = acc1 * inv_w;
            if x + 1 < n {
                let drop_v: f64 = sanitize_mean_var_val(src[x.saturating_sub(radius)]);
                let add_idx: usize = x.saturating_add(radius).saturating_add(1).min(n - 1);
                let add_v: f64 = sanitize_mean_var_val(src[add_idx]);
                acc0 += add_v - drop_v;
                acc1 += add_v * add_v - drop_v * drop_v;
            }
        }
    }
}

/// Stream vertical O(1) sliding sums across a horizontal band of output rows with zero transpose.
///
/// # Arguments
///
/// - `&[f64]` - Horizontally filtered mean plane (`width * height`).
/// - `&[f64]` - Horizontally filtered squared-mean plane (`width * height`).
/// - `&mut [f32]` - Output mean band (`band_rows * width`).
/// - `&mut [f32]` - Output variance band (`band_rows * width`).
/// - `(usize, usize, usize, usize)` - Tuple `(width, height, y0, radius)`.
fn box_vertical_mean_var_band(
    horiz_m: &[f64],
    horiz_s: &[f64],
    out_m: &mut [f32],
    out_v: &mut [f32],
    meta: (usize, usize, usize, usize),
) {
    let (width, height, y0, radius): (usize, usize, usize, usize) = meta;
    let band_rows: usize = out_m.len() / width;
    if band_rows == 0 {
        return;
    }
    let inv_w: f64 = 1.0 / (2.0 * radius as f64 + 1.0);
    let mut acc_m: Vec<f64> = vec![0.0; width];
    let mut acc_s: Vec<f64> = vec![0.0; width];
    let y0_i: i128 = y0 as i128;
    let r_i: i128 = radius as i128;
    let h_last: i128 = (height - 1) as i128;
    let left_pad: f64 = (r_i - y0_i).max(0) as f64;
    let right_pad: f64 = (y0_i + r_i - h_last).max(0) as f64;
    let lo: usize = (y0_i - r_i).clamp(0, h_last) as usize;
    let hi: usize = (y0_i + r_i).clamp(0, h_last) as usize;
    if left_pad > 0.0 {
        let top_m: &[f64] = &horiz_m[..width];
        let top_s: &[f64] = &horiz_s[..width];
        for ((am, asq), (&tm, &ts)) in acc_m
            .iter_mut()
            .zip(acc_s.iter_mut())
            .zip(top_m.iter().zip(top_s.iter()))
        {
            *am += left_pad * tm;
            *asq += left_pad * ts;
        }
    }
    for ry in lo..=hi {
        let off: usize = ry * width;
        let row_m: &[f64] = &horiz_m[off..off + width];
        let row_s: &[f64] = &horiz_s[off..off + width];
        for ((am, asq), (&rm, &rs)) in acc_m
            .iter_mut()
            .zip(acc_s.iter_mut())
            .zip(row_m.iter().zip(row_s.iter()))
        {
            *am += rm;
            *asq += rs;
        }
    }
    if right_pad > 0.0 {
        let bot_off: usize = (height - 1) * width;
        let bot_m: &[f64] = &horiz_m[bot_off..bot_off + width];
        let bot_s: &[f64] = &horiz_s[bot_off..bot_off + width];
        for ((am, asq), (&bm, &bs)) in acc_m
            .iter_mut()
            .zip(acc_s.iter_mut())
            .zip(bot_m.iter().zip(bot_s.iter()))
        {
            *am += right_pad * bm;
            *asq += right_pad * bs;
        }
    }
    for (local_y, (dst_m_row, dst_v_row)) in out_m
        .chunks_exact_mut(width)
        .zip(out_v.chunks_exact_mut(width))
        .enumerate()
    {
        let y: usize = y0 + local_y;
        if local_y + 1 < band_rows {
            let sub_off: usize = y.saturating_sub(radius) * width;
            let add_off: usize = y.saturating_add(radius).saturating_add(1).min(height - 1) * width;
            let sub_m: &[f64] = &horiz_m[sub_off..sub_off + width];
            let sub_s: &[f64] = &horiz_s[sub_off..sub_off + width];
            let add_m: &[f64] = &horiz_m[add_off..add_off + width];
            let add_s: &[f64] = &horiz_s[add_off..add_off + width];
            for (x, (dm, dv)) in dst_m_row.iter_mut().zip(dst_v_row.iter_mut()).enumerate() {
                let m: f64 = acc_m[x] * inv_w;
                let s: f64 = acc_s[x] * inv_w;
                *dm = m as f32;
                *dv = (s - m * m).max(0.0) as f32;
                acc_m[x] += add_m[x] - sub_m[x];
                acc_s[x] += add_s[x] - sub_s[x];
            }
        } else {
            for (x, (dm, dv)) in dst_m_row.iter_mut().zip(dst_v_row.iter_mut()).enumerate() {
                let m: f64 = acc_m[x] * inv_w;
                let s: f64 = acc_s[x] * inv_w;
                *dm = m as f32;
                *dv = (s - m * m).max(0.0) as f32;
            }
        }
    }
}

/// Compute O(1) local box mean and non-negative variance planes in full `f64` intermediate precision without transposing.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane.
/// - `usize` - Plane width.
/// - `usize` - Plane height.
/// - `usize` - Box half-width.
///
/// # Returns
///
/// - `Result<(Vec<f32>, Vec<f32>), String>` - Pair of `(mean, variance)` planes or dimension error.
pub(crate) fn box_mean_var_inner(
    plane: &[f32],
    width: usize,
    height: usize,
    radius: usize,
) -> Result<(Vec<f32>, Vec<f32>), String> {
    if width.checked_mul(height) != Some(plane.len()) {
        return Err(ERROR_PLANE_MISMATCH.to_owned());
    }
    if width == 0 || height == 0 {
        return Ok((Vec::new(), Vec::new()));
    }
    let n: usize = width * height;
    if radius == 0 {
        let mean: Vec<f32> = plane
            .iter()
            .map(|&v: &f32| sanitize_mean_var_val(v) as f32)
            .collect();
        return Ok((mean, vec![0.0; n]));
    }
    let mut horiz_m: Vec<f64> = vec![0.0; n];
    let mut horiz_s: Vec<f64> = vec![0.0; n];
    let h_chunk_elems: usize = TRANSPOSE_TILE_WIDE * width;
    if n >= MATH_PAR_THRESHOLD {
        horiz_m
            .par_chunks_mut(h_chunk_elems)
            .zip(horiz_s.par_chunks_mut(h_chunk_elems))
            .zip(plane.par_chunks(h_chunk_elems))
            .for_each(
                |((dm_chunk, ds_chunk), s_chunk): ((&mut [f64], &mut [f64]), &[f32])| {
                    for ((dm_row, ds_row), s_row) in dm_chunk
                        .chunks_mut(width)
                        .zip(ds_chunk.chunks_mut(width))
                        .zip(s_chunk.chunks(width))
                    {
                        box_row_mean_sq_f64(s_row, dm_row, ds_row, radius);
                    }
                },
            );
    } else {
        for ((dm_row, ds_row), s_row) in horiz_m
            .chunks_mut(width)
            .zip(horiz_s.chunks_mut(width))
            .zip(plane.chunks(width))
        {
            box_row_mean_sq_f64(s_row, dm_row, ds_row, radius);
        }
    }
    let mut mean: Vec<f32> = vec![0.0; n];
    let mut var: Vec<f32> = vec![0.0; n];
    if height == 1 {
        for ((m_slot, v_slot), (&hm, &hs)) in mean
            .iter_mut()
            .zip(var.iter_mut())
            .zip(horiz_m.iter().zip(horiz_s.iter()))
        {
            *m_slot = hm as f32;
            *v_slot = (hs - hm * hm).max(0.0) as f32;
        }
        return Ok((mean, var));
    }
    let band_rows: usize = height
        .div_ceil(16)
        .max(radius.saturating_mul(2))
        .max(1)
        .min(height);
    let band_elems: usize = band_rows * width;
    if n >= MATH_PAR_THRESHOLD && band_rows < height {
        mean.par_chunks_mut(band_elems)
            .zip(var.par_chunks_mut(band_elems))
            .enumerate()
            .for_each(
                |(band_idx, (out_m, out_v)): (usize, (&mut [f32], &mut [f32]))| {
                    let y0: usize = band_idx * band_rows;
                    box_vertical_mean_var_band(
                        &horiz_m,
                        &horiz_s,
                        out_m,
                        out_v,
                        (width, height, y0, radius),
                    );
                },
            );
    } else {
        box_vertical_mean_var_band(
            &horiz_m,
            &horiz_s,
            &mut mean,
            &mut var,
            (width, height, 0, radius),
        );
    }
    Ok((mean, var))
}
