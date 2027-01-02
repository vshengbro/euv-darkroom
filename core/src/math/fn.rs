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
