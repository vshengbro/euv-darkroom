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

/// Run one O(1) clamp-to-edge sliding horizontal mean box pass across a pair of `f64` rows.
///
/// # Arguments
///
/// - `&[f64]` - First input `f64` row.
/// - `&[f64]` - Second input `f64` row.
/// - `&mut [f64]` - First output `f64` row.
/// - `&mut [f64]` - Second output `f64` row.
/// - `usize` - Non-negative box half-width (safe up to `usize::MAX`).
fn box_row_pair_f64(src0: &[f64], src1: &[f64], dst0: &mut [f64], dst1: &mut [f64], radius: usize) {
    let n: usize = src0.len();
    if radius == 0 || n <= 1 {
        dst0.copy_from_slice(src0);
        dst1.copy_from_slice(src1);
        return;
    }
    let inv_w: f64 = 1.0 / (2.0 * radius as f64 + 1.0);
    let first0: f64 = src0[0];
    let first1: f64 = src1[0];
    let last0: f64 = src0[n - 1];
    let last1: f64 = src1[n - 1];
    let mut acc0: f64 = (radius as f64 + 1.0) * first0;
    let mut acc1: f64 = (radius as f64 + 1.0) * first1;
    let direct_end: usize = radius.min(n - 1);
    for (&v0, &v1) in src0[1..=direct_end].iter().zip(src1[1..=direct_end].iter()) {
        acc0 += v0;
        acc1 += v1;
    }
    if radius > n - 1 {
        let extra: f64 = (radius - (n - 1)) as f64;
        acc0 += extra * last0;
        acc1 += extra * last1;
    }
    if radius < n / 2 && n > 2 * radius + 1 {
        for (x, (d0, d1)) in dst0[..radius]
            .iter_mut()
            .zip(dst1[..radius].iter_mut())
            .enumerate()
        {
            *d0 = acc0 * inv_w;
            *d1 = acc1 * inv_w;
            let add_i: usize = x + radius + 1;
            acc0 += src0[add_i] - first0;
            acc1 += src1[add_i] - first1;
        }
        let mid_end: usize = n - 1 - radius;
        for (offset, (d0, d1)) in dst0[radius..mid_end]
            .iter_mut()
            .zip(dst1[radius..mid_end].iter_mut())
            .enumerate()
        {
            let x: usize = radius + offset;
            *d0 = acc0 * inv_w;
            *d1 = acc1 * inv_w;
            let add_i: usize = x + radius + 1;
            let sub_i: usize = x - radius;
            acc0 += src0[add_i] - src0[sub_i];
            acc1 += src1[add_i] - src1[sub_i];
        }
        for (offset, (d0, d1)) in dst0[mid_end..n]
            .iter_mut()
            .zip(dst1[mid_end..n].iter_mut())
            .enumerate()
        {
            let x: usize = mid_end + offset;
            *d0 = acc0 * inv_w;
            *d1 = acc1 * inv_w;
            if x + 1 < n {
                let sub_i: usize = x - radius;
                acc0 += last0 - src0[sub_i];
                acc1 += last1 - src1[sub_i];
            }
        }
    } else {
        for (x, (d0, d1)) in dst0.iter_mut().zip(dst1.iter_mut()).enumerate().take(n) {
            *d0 = acc0 * inv_w;
            *d1 = acc1 * inv_w;
            if x + 1 < n {
                let drop_i: usize = x.saturating_sub(radius);
                let add_i: usize = x.saturating_add(radius).saturating_add(1).min(n - 1);
                acc0 += src0[add_i] - src0[drop_i];
                acc1 += src1[add_i] - src1[drop_i];
            }
        }
    }
}

/// Run one O(1) horizontal box pass computing local means of `(src, guide * src)` from sanitized `f32` rows.
///
/// # Arguments
///
/// - `&[f32]` - Guide row slice.
/// - `&[f32]` - Source row slice.
/// - `&mut [f64]` - Output horizontal mean of `src`.
/// - `&mut [f64]` - Output horizontal mean of `guide * src`.
/// - `usize` - Non-negative box half-width.
fn box_row_cross_f64(
    guide: &[f32],
    src: &[f32],
    dst_p: &mut [f64],
    dst_gp: &mut [f64],
    radius: usize,
) {
    let n: usize = src.len();
    if radius == 0 || n <= 1 {
        for ((dp, dgp), (&gv, &sv)) in dst_p
            .iter_mut()
            .zip(dst_gp.iter_mut())
            .zip(guide.iter().zip(src.iter()))
        {
            let g: f64 = sanitize_mean_var_val(gv);
            let p: f64 = sanitize_mean_var_val(sv);
            *dp = p;
            *dgp = g * p;
        }
        return;
    }
    let inv_w: f64 = 1.0 / (2.0 * radius as f64 + 1.0);
    let first_g: f64 = sanitize_mean_var_val(guide[0]);
    let first_p: f64 = sanitize_mean_var_val(src[0]);
    let first_gp: f64 = first_g * first_p;
    let last_g: f64 = sanitize_mean_var_val(guide[n - 1]);
    let last_p: f64 = sanitize_mean_var_val(src[n - 1]);
    let last_gp: f64 = last_g * last_p;
    let mut acc_p: f64 = (radius as f64 + 1.0) * first_p;
    let mut acc_gp: f64 = (radius as f64 + 1.0) * first_gp;
    let direct_end: usize = radius.min(n - 1);
    for (&gv, &sv) in guide[1..=direct_end].iter().zip(src[1..=direct_end].iter()) {
        let g: f64 = sanitize_mean_var_val(gv);
        let p: f64 = sanitize_mean_var_val(sv);
        acc_p += p;
        acc_gp += g * p;
    }
    if radius > n - 1 {
        let extra: f64 = (radius - (n - 1)) as f64;
        acc_p += extra * last_p;
        acc_gp += extra * last_gp;
    }
    if radius < n / 2 && n > 2 * radius + 1 {
        for (x, (dp, dgp)) in dst_p[..radius]
            .iter_mut()
            .zip(dst_gp[..radius].iter_mut())
            .enumerate()
        {
            *dp = acc_p * inv_w;
            *dgp = acc_gp * inv_w;
            let add_i: usize = x + radius + 1;
            let ag: f64 = sanitize_mean_var_val(guide[add_i]);
            let ap: f64 = sanitize_mean_var_val(src[add_i]);
            acc_p += ap - first_p;
            acc_gp += ag * ap - first_gp;
        }
        let mid_end: usize = n - 1 - radius;
        for (offset, (dp, dgp)) in dst_p[radius..mid_end]
            .iter_mut()
            .zip(dst_gp[radius..mid_end].iter_mut())
            .enumerate()
        {
            let x: usize = radius + offset;
            *dp = acc_p * inv_w;
            *dgp = acc_gp * inv_w;
            let add_i: usize = x + radius + 1;
            let sub_i: usize = x - radius;
            let ag: f64 = sanitize_mean_var_val(guide[add_i]);
            let ap: f64 = sanitize_mean_var_val(src[add_i]);
            let sg: f64 = sanitize_mean_var_val(guide[sub_i]);
            let sp: f64 = sanitize_mean_var_val(src[sub_i]);
            acc_p += ap - sp;
            acc_gp += ag * ap - sg * sp;
        }
        for (offset, (dp, dgp)) in dst_p[mid_end..n]
            .iter_mut()
            .zip(dst_gp[mid_end..n].iter_mut())
            .enumerate()
        {
            let x: usize = mid_end + offset;
            *dp = acc_p * inv_w;
            *dgp = acc_gp * inv_w;
            if x + 1 < n {
                let sub_i: usize = x - radius;
                let sg: f64 = sanitize_mean_var_val(guide[sub_i]);
                let sp: f64 = sanitize_mean_var_val(src[sub_i]);
                acc_p += last_p - sp;
                acc_gp += last_gp - sg * sp;
            }
        }
    } else {
        for (x, (dp, dgp)) in dst_p.iter_mut().zip(dst_gp.iter_mut()).enumerate().take(n) {
            *dp = acc_p * inv_w;
            *dgp = acc_gp * inv_w;
            if x + 1 < n {
                let drop_i: usize = x.saturating_sub(radius);
                let add_i: usize = x.saturating_add(radius).saturating_add(1).min(n - 1);
                let dg: f64 = sanitize_mean_var_val(guide[drop_i]);
                let dp_v: f64 = sanitize_mean_var_val(src[drop_i]);
                let ag: f64 = sanitize_mean_var_val(guide[add_i]);
                let ap_v: f64 = sanitize_mean_var_val(src[add_i]);
                acc_p += ap_v - dp_v;
                acc_gp += ag * ap_v - dg * dp_v;
            }
        }
    }
}

/// Initialize vertical band sliding accumulators for one `f64` plane at starting row `y0`.
///
/// # Arguments
///
/// - `&[f64]` - Horizontally filtered `f64` plane (`width * height`).
/// - `&mut [f64]` - Accumulator buffer of length `width` (zero-initialized).
/// - `(usize, usize, usize, usize)` - Tuple `(width, height, y0, radius)`.
fn init_vertical_box_acc(plane: &[f64], acc: &mut [f64], meta: (usize, usize, usize, usize)) {
    let (width, height, y0, radius): (usize, usize, usize, usize) = meta;
    let y0_i: i128 = y0 as i128;
    let r_i: i128 = radius as i128;
    let h_last: i128 = (height - 1) as i128;
    let left_pad: f64 = (r_i - y0_i).max(0) as f64;
    let right_pad: f64 = (y0_i + r_i - h_last).max(0) as f64;
    let lo: usize = (y0_i - r_i).clamp(0, h_last) as usize;
    let hi: usize = (y0_i + r_i).clamp(0, h_last) as usize;
    if left_pad > 0.0 {
        for (a, &top) in acc.iter_mut().zip(plane[..width].iter()) {
            *a += left_pad * top;
        }
    }
    for ry in lo..=hi {
        let off: usize = ry * width;
        for (a, &val) in acc.iter_mut().zip(plane[off..off + width].iter()) {
            *a += val;
        }
    }
    if right_pad > 0.0 {
        let bot_off: usize = (height - 1) * width;
        for (a, &bot) in acc.iter_mut().zip(plane[bot_off..bot_off + width].iter()) {
            *a += right_pad * bot;
        }
    }
}

/// Stream vertical self-guided coefficients `(a, b)` for one band of rows.
///
/// # Arguments
///
/// - `&[f64]` - Horizontal mean plane `h_i`.
/// - `&[f64]` - Horizontal squared-mean plane `h_ii`.
/// - `&mut [f64]` - Output `a` coefficient band.
/// - `&mut [f64]` - Output `b` coefficient band.
/// - `(usize, usize, usize, usize, f64)` - Tuple `(width, height, y0, radius, eps)`.
fn guided_self_ab_band(
    h_i: &[f64],
    h_ii: &[f64],
    out_a: &mut [f64],
    out_b: &mut [f64],
    meta: (usize, usize, usize, usize, f64),
) {
    let (width, height, y0, radius, eps_d): (usize, usize, usize, usize, f64) = meta;
    let band_rows: usize = out_a.len() / width;
    if band_rows == 0 {
        return;
    }
    let inv_w: f64 = 1.0 / (2.0 * radius as f64 + 1.0);
    let mut acc_i: Vec<f64> = vec![0.0; width];
    let mut acc_ii: Vec<f64> = vec![0.0; width];
    init_vertical_box_acc(h_i, &mut acc_i, (width, height, y0, radius));
    init_vertical_box_acc(h_ii, &mut acc_ii, (width, height, y0, radius));
    for (local_y, (a_row, b_row)) in out_a
        .chunks_exact_mut(width)
        .zip(out_b.chunks_exact_mut(width))
        .enumerate()
    {
        let y: usize = y0 + local_y;
        if local_y + 1 < band_rows {
            let sub_off: usize = y.saturating_sub(radius) * width;
            let add_off: usize = y.saturating_add(radius).saturating_add(1).min(height - 1) * width;
            let sub_i: &[f64] = &h_i[sub_off..sub_off + width];
            let sub_ii: &[f64] = &h_ii[sub_off..sub_off + width];
            let add_i: &[f64] = &h_i[add_off..add_off + width];
            let add_ii: &[f64] = &h_ii[add_off..add_off + width];
            for (x, (da, db)) in a_row.iter_mut().zip(b_row.iter_mut()).enumerate() {
                let mi: f64 = acc_i[x] * inv_w;
                let mii: f64 = acc_ii[x] * inv_w;
                let var_i: f64 = (mii - mi * mi).max(0.0);
                let a: f64 = var_i / (var_i + eps_d);
                *da = a;
                *db = mi * (1.0 - a);
                acc_i[x] += add_i[x] - sub_i[x];
                acc_ii[x] += add_ii[x] - sub_ii[x];
            }
        } else {
            for (x, (da, db)) in a_row.iter_mut().zip(b_row.iter_mut()).enumerate() {
                let mi: f64 = acc_i[x] * inv_w;
                let mii: f64 = acc_ii[x] * inv_w;
                let var_i: f64 = (mii - mi * mi).max(0.0);
                let a: f64 = var_i / (var_i + eps_d);
                *da = a;
                *db = mi * (1.0 - a);
            }
        }
    }
}

/// Stream vertical cross-guided coefficients `(a, b)` for one band of rows.
///
/// # Arguments
///
/// - `(&[f64], &[f64], &[f64], &[f64])` - Tuple `(h_i, h_ii, h_p, h_ip)` horizontal mean planes.
/// - `&mut [f64]` - Output `a` coefficient band.
/// - `&mut [f64]` - Output `b` coefficient band.
/// - `(usize, usize, usize, usize, f64)` - Tuple `(width, height, y0, radius, eps)`.
fn guided_cross_ab_band(
    horiz: (&[f64], &[f64], &[f64], &[f64]),
    out_a: &mut [f64],
    out_b: &mut [f64],
    meta: (usize, usize, usize, usize, f64),
) {
    let (h_i, h_ii, h_p, h_ip): (&[f64], &[f64], &[f64], &[f64]) = horiz;
    let (width, height, y0, radius, eps_d): (usize, usize, usize, usize, f64) = meta;
    let band_rows: usize = out_a.len() / width;
    if band_rows == 0 {
        return;
    }
    let inv_w: f64 = 1.0 / (2.0 * radius as f64 + 1.0);
    let mut acc_i: Vec<f64> = vec![0.0; width];
    let mut acc_ii: Vec<f64> = vec![0.0; width];
    let mut acc_p: Vec<f64> = vec![0.0; width];
    let mut acc_ip: Vec<f64> = vec![0.0; width];
    let init_meta: (usize, usize, usize, usize) = (width, height, y0, radius);
    init_vertical_box_acc(h_i, &mut acc_i, init_meta);
    init_vertical_box_acc(h_ii, &mut acc_ii, init_meta);
    init_vertical_box_acc(h_p, &mut acc_p, init_meta);
    init_vertical_box_acc(h_ip, &mut acc_ip, init_meta);
    for (local_y, (a_row, b_row)) in out_a
        .chunks_exact_mut(width)
        .zip(out_b.chunks_exact_mut(width))
        .enumerate()
    {
        let y: usize = y0 + local_y;
        if local_y + 1 < band_rows {
            let sub_off: usize = y.saturating_sub(radius) * width;
            let add_off: usize = y.saturating_add(radius).saturating_add(1).min(height - 1) * width;
            let sub_i: &[f64] = &h_i[sub_off..sub_off + width];
            let sub_ii: &[f64] = &h_ii[sub_off..sub_off + width];
            let sub_p: &[f64] = &h_p[sub_off..sub_off + width];
            let sub_ip: &[f64] = &h_ip[sub_off..sub_off + width];
            let add_i: &[f64] = &h_i[add_off..add_off + width];
            let add_ii: &[f64] = &h_ii[add_off..add_off + width];
            let add_p: &[f64] = &h_p[add_off..add_off + width];
            let add_ip: &[f64] = &h_ip[add_off..add_off + width];
            for (x, (da, db)) in a_row.iter_mut().zip(b_row.iter_mut()).enumerate() {
                let mi: f64 = acc_i[x] * inv_w;
                let mii: f64 = acc_ii[x] * inv_w;
                let mp: f64 = acc_p[x] * inv_w;
                let mip: f64 = acc_ip[x] * inv_w;
                let var_i: f64 = (mii - mi * mi).max(0.0);
                let cov_ip: f64 = mip - mi * mp;
                let a: f64 = cov_ip / (var_i + eps_d);
                *da = a;
                *db = mp - a * mi;
                acc_i[x] += add_i[x] - sub_i[x];
                acc_ii[x] += add_ii[x] - sub_ii[x];
                acc_p[x] += add_p[x] - sub_p[x];
                acc_ip[x] += add_ip[x] - sub_ip[x];
            }
        } else {
            for (x, (da, db)) in a_row.iter_mut().zip(b_row.iter_mut()).enumerate() {
                let mi: f64 = acc_i[x] * inv_w;
                let mii: f64 = acc_ii[x] * inv_w;
                let mp: f64 = acc_p[x] * inv_w;
                let mip: f64 = acc_ip[x] * inv_w;
                let var_i: f64 = (mii - mi * mi).max(0.0);
                let cov_ip: f64 = mip - mi * mp;
                let a: f64 = cov_ip / (var_i + eps_d);
                *da = a;
                *db = mp - a * mi;
            }
        }
    }
}

/// Stream final vertical `(mean_a, mean_b)` averages and evaluate `q = mean_a * guide + mean_b` for one row band.
///
/// # Arguments
///
/// - `&[f64]` - Horizontal mean of `a` coefficients.
/// - `&[f64]` - Horizontal mean of `b` coefficients.
/// - `&[f32]` - Guide slice for this output band (`band_rows * width`).
/// - `&mut [f32]` - Output filtered slice for this band (`band_rows * width`).
/// - `(usize, usize, usize, usize)` - Tuple `(width, height, y0, radius)`.
fn guided_apply_ab_band(
    h_a: &[f64],
    h_b: &[f64],
    guide_band: &[f32],
    out_band: &mut [f32],
    meta: (usize, usize, usize, usize),
) {
    let (width, height, y0, radius): (usize, usize, usize, usize) = meta;
    let band_rows: usize = out_band.len() / width;
    if band_rows == 0 {
        return;
    }
    let inv_w: f64 = 1.0 / (2.0 * radius as f64 + 1.0);
    let mut acc_a: Vec<f64> = vec![0.0; width];
    let mut acc_b: Vec<f64> = vec![0.0; width];
    init_vertical_box_acc(h_a, &mut acc_a, (width, height, y0, radius));
    init_vertical_box_acc(h_b, &mut acc_b, (width, height, y0, radius));
    for (local_y, (dst_row, g_row)) in out_band
        .chunks_exact_mut(width)
        .zip(guide_band.chunks_exact(width))
        .enumerate()
    {
        let y: usize = y0 + local_y;
        if local_y + 1 < band_rows {
            let sub_off: usize = y.saturating_sub(radius) * width;
            let add_off: usize = y.saturating_add(radius).saturating_add(1).min(height - 1) * width;
            let sub_a: &[f64] = &h_a[sub_off..sub_off + width];
            let sub_b: &[f64] = &h_b[sub_off..sub_off + width];
            let add_a: &[f64] = &h_a[add_off..add_off + width];
            let add_b: &[f64] = &h_b[add_off..add_off + width];
            for (x, (dst, &gv)) in dst_row.iter_mut().zip(g_row.iter()).enumerate() {
                let ma: f64 = acc_a[x] * inv_w;
                let mb: f64 = acc_b[x] * inv_w;
                *dst = (ma * sanitize_mean_var_val(gv) + mb) as f32;
                acc_a[x] += add_a[x] - sub_a[x];
                acc_b[x] += add_b[x] - sub_b[x];
            }
        } else {
            for (x, (dst, &gv)) in dst_row.iter_mut().zip(g_row.iter()).enumerate() {
                let ma: f64 = acc_a[x] * inv_w;
                let mb: f64 = acc_b[x] * inv_w;
                *dst = (ma * sanitize_mean_var_val(gv) + mb) as f32;
            }
        }
    }
}

/// Execute exact O(N) edge-preserving guided image filtering in `f64` precision with zero transpose.
///
/// # Arguments
///
/// - `&[f32]` - Guidance plane (`width * height`).
/// - `&[f32]` - Input filtering plane (`width * height`).
/// - `usize` - Plane width in pixels.
/// - `usize` - Plane height in pixels.
/// - `usize` - Non-negative box radius.
/// - `f32` - Regularization parameter `eps`.
///
/// # Returns
///
/// - `Result<Vec<f32>, String>` - Guided-filtered plane or dimension mismatch error.
pub(crate) fn guided_filter_inner(
    guide: &[f32],
    src: &[f32],
    width: usize,
    height: usize,
    radius: usize,
    eps: f32,
) -> Result<Vec<f32>, String> {
    let mismatch: bool = width.checked_mul(height) != Some(guide.len()) || guide.len() != src.len();
    if mismatch {
        return Err(ERROR_PLANE_MISMATCH.to_owned());
    }
    if width == 0 || height == 0 {
        return Ok(Vec::new());
    }
    if radius == 0 {
        return Ok(src
            .iter()
            .map(|&v: &f32| sanitize_mean_var_val(v) as f32)
            .collect());
    }
    let eps_d: f64 = if eps.is_finite() {
        f64::from(eps).max(1.0e-12)
    } else {
        1.0e-6
    };
    let n: usize = width * height;
    let self_guided: bool = ptr::eq(guide.as_ptr(), src.as_ptr());
    let mut h_i: Vec<f64> = vec![0.0; n];
    let mut h_ii: Vec<f64> = vec![0.0; n];
    let h_chunk_elems: usize = TRANSPOSE_TILE_WIDE * width;
    if n >= MATH_PAR_THRESHOLD {
        h_i.par_chunks_mut(h_chunk_elems)
            .zip(h_ii.par_chunks_mut(h_chunk_elems))
            .zip(guide.par_chunks(h_chunk_elems))
            .for_each(|((di_c, dii_c), g_c): ((&mut [f64], &mut [f64]), &[f32])| {
                for ((di_r, dii_r), g_r) in di_c
                    .chunks_mut(width)
                    .zip(dii_c.chunks_mut(width))
                    .zip(g_c.chunks(width))
                {
                    box_row_mean_sq_f64(g_r, di_r, dii_r, radius);
                }
            });
    } else {
        for ((di_r, dii_r), g_r) in h_i
            .chunks_mut(width)
            .zip(h_ii.chunks_mut(width))
            .zip(guide.chunks(width))
        {
            box_row_mean_sq_f64(g_r, di_r, dii_r, radius);
        }
    }
    let band_rows: usize = height
        .div_ceil(16)
        .max(radius.saturating_mul(2))
        .max(1)
        .min(height);
    let band_elems: usize = band_rows * width;
    let mut a_plane: Vec<f64> = vec![0.0; n];
    let mut b_plane: Vec<f64> = vec![0.0; n];
    if self_guided {
        if height == 1 {
            for ((da, db), (&mi, &mii)) in a_plane
                .iter_mut()
                .zip(b_plane.iter_mut())
                .zip(h_i.iter().zip(h_ii.iter()))
            {
                let var_i: f64 = (mii - mi * mi).max(0.0);
                let a: f64 = var_i / (var_i + eps_d);
                *da = a;
                *db = mi * (1.0 - a);
            }
        } else if n >= MATH_PAR_THRESHOLD && band_rows < height {
            a_plane
                .par_chunks_mut(band_elems)
                .zip(b_plane.par_chunks_mut(band_elems))
                .enumerate()
                .for_each(|(band_idx, (oa, ob)): (usize, (&mut [f64], &mut [f64]))| {
                    let y0: usize = band_idx * band_rows;
                    guided_self_ab_band(&h_i, &h_ii, oa, ob, (width, height, y0, radius, eps_d));
                });
        } else {
            guided_self_ab_band(
                &h_i,
                &h_ii,
                &mut a_plane,
                &mut b_plane,
                (width, height, 0, radius, eps_d),
            );
        }
    } else {
        let mut h_p: Vec<f64> = vec![0.0; n];
        let mut h_ip: Vec<f64> = vec![0.0; n];
        if n >= MATH_PAR_THRESHOLD {
            h_p.par_chunks_mut(h_chunk_elems)
                .zip(h_ip.par_chunks_mut(h_chunk_elems))
                .enumerate()
                .for_each(
                    |(chunk_idx, (dp_c, dip_c)): (usize, (&mut [f64], &mut [f64]))| {
                        let start: usize = chunk_idx * h_chunk_elems;
                        let end: usize = start + dp_c.len();
                        let g_c: &[f32] = &guide[start..end];
                        let s_c: &[f32] = &src[start..end];
                        for (((dp_r, dip_r), g_r), s_r) in dp_c
                            .chunks_mut(width)
                            .zip(dip_c.chunks_mut(width))
                            .zip(g_c.chunks(width))
                            .zip(s_c.chunks(width))
                        {
                            box_row_cross_f64(g_r, s_r, dp_r, dip_r, radius);
                        }
                    },
                );
        } else {
            for (((dp_r, dip_r), g_r), s_r) in h_p
                .chunks_mut(width)
                .zip(h_ip.chunks_mut(width))
                .zip(guide.chunks(width))
                .zip(src.chunks(width))
            {
                box_row_cross_f64(g_r, s_r, dp_r, dip_r, radius);
            }
        }
        if height == 1 {
            for (((da, db), (&mi, &mii)), (&mp, &mip)) in a_plane
                .iter_mut()
                .zip(b_plane.iter_mut())
                .zip(h_i.iter().zip(h_ii.iter()))
                .zip(h_p.iter().zip(h_ip.iter()))
            {
                let var_i: f64 = (mii - mi * mi).max(0.0);
                let cov_ip: f64 = mip - mi * mp;
                let a: f64 = cov_ip / (var_i + eps_d);
                *da = a;
                *db = mp - a * mi;
            }
        } else if n >= MATH_PAR_THRESHOLD && band_rows < height {
            a_plane
                .par_chunks_mut(band_elems)
                .zip(b_plane.par_chunks_mut(band_elems))
                .enumerate()
                .for_each(|(band_idx, (oa, ob)): (usize, (&mut [f64], &mut [f64]))| {
                    let y0: usize = band_idx * band_rows;
                    guided_cross_ab_band(
                        (&h_i, &h_ii, &h_p, &h_ip),
                        oa,
                        ob,
                        (width, height, y0, radius, eps_d),
                    );
                });
        } else {
            guided_cross_ab_band(
                (&h_i, &h_ii, &h_p, &h_ip),
                &mut a_plane,
                &mut b_plane,
                (width, height, 0, radius, eps_d),
            );
        }
    }
    if n >= MATH_PAR_THRESHOLD {
        h_i.par_chunks_mut(h_chunk_elems)
            .zip(h_ii.par_chunks_mut(h_chunk_elems))
            .enumerate()
            .for_each(
                |(chunk_idx, (da_c, db_c)): (usize, (&mut [f64], &mut [f64]))| {
                    let start: usize = chunk_idx * h_chunk_elems;
                    let end: usize = start + da_c.len();
                    let a_c: &[f64] = &a_plane[start..end];
                    let b_c: &[f64] = &b_plane[start..end];
                    for (((da_r, db_r), a_r), b_r) in da_c
                        .chunks_mut(width)
                        .zip(db_c.chunks_mut(width))
                        .zip(a_c.chunks(width))
                        .zip(b_c.chunks(width))
                    {
                        box_row_pair_f64(a_r, b_r, da_r, db_r, radius);
                    }
                },
            );
    } else {
        for (((da_r, db_r), a_r), b_r) in h_i
            .chunks_mut(width)
            .zip(h_ii.chunks_mut(width))
            .zip(a_plane.chunks(width))
            .zip(b_plane.chunks(width))
        {
            box_row_pair_f64(a_r, b_r, da_r, db_r, radius);
        }
    }
    let mut out: Vec<f32> = vec![0.0; n];
    if height == 1 {
        for ((dst, &gv), (&ma, &mb)) in out
            .iter_mut()
            .zip(guide.iter())
            .zip(h_i.iter().zip(h_ii.iter()))
        {
            *dst = (ma * sanitize_mean_var_val(gv) + mb) as f32;
        }
        return Ok(out);
    }
    if n >= MATH_PAR_THRESHOLD && band_rows < height {
        out.par_chunks_mut(band_elems)
            .zip(guide.par_chunks(band_elems))
            .enumerate()
            .for_each(|(band_idx, (out_b, g_b)): (usize, (&mut [f32], &[f32]))| {
                let y0: usize = band_idx * band_rows;
                guided_apply_ab_band(&h_i, &h_ii, g_b, out_b, (width, height, y0, radius));
            });
    } else {
        guided_apply_ab_band(&h_i, &h_ii, guide, &mut out, (width, height, 0, radius));
    }
    Ok(out)
}

/// Build a normalized symmetric 1D `f64` Gaussian kernel for 3D bilateral grid blurring.
///
/// # Arguments
///
/// - `f64` - Effective grid-space standard deviation.
///
/// # Returns
///
/// - `Vec<f64>` - Normalized 1D odd-length kernel (`[1.0]` when `sigma < 0.25`).
fn build_grid_gaussian_1d(sigma: f64) -> Vec<f64> {
    if sigma < 0.25 {
        return vec![1.0];
    }
    let radius: usize = (sigma * 3.0).ceil().clamp(1.0, 12.0) as usize;
    let inv_2s2: f64 = 1.0 / (2.0 * sigma * sigma);
    let mut k: Vec<f64> = Vec::with_capacity(2 * radius + 1);
    let mut sum: f64 = 0.0;
    for d in -(radius as isize)..=(radius as isize) {
        let w: f64 = (-((d * d) as f64) * inv_2s2).exp();
        k.push(w);
        sum += w;
    }
    let inv_sum: f64 = 1.0 / sum;
    for w in k.iter_mut() {
        *w *= inv_sum;
    }
    k
}

/// Blur one `[value_sum, weight_sum]` 3D bilateral grid along Z (stride 1), X (stride `gz`), and Y (stride `gx * gz`).
///
/// # Arguments
///
/// - `&mut [[f64; 2]]` - Primary 3D homogeneous grid (`gy * gx * gz`).
/// - `&mut [[f64; 2]]` - Scratch 3D grid of identical length.
/// - `(usize, usize, usize)` - Grid dimensions `(gx, gy, gz)`.
/// - `&[f64]` - Spatial 1D Gaussian kernel.
/// - `&[f64]` - Range 1D Gaussian kernel.
fn blur_bilateral_grid_3d(
    grid: &mut [[f64; 2]],
    tmp: &mut [[f64; 2]],
    dims: (usize, usize, usize),
    ks: &[f64],
    kr: &[f64],
) {
    let (gx, gy, gz): (usize, usize, usize) = dims;
    let plane_stride: usize = gx * gz;
    if kr.len() > 1 {
        let rz: isize = (kr.len() / 2) as isize;
        let gz_i: isize = gz as isize;
        tmp.par_chunks_mut(gz).zip(grid.par_chunks(gz)).for_each(
            |(dst_z, src_z): (&mut [[f64; 2]], &[[f64; 2]])| {
                for (z, out_c) in dst_z.iter_mut().enumerate() {
                    let mut s0: f64 = 0.0;
                    let mut s1: f64 = 0.0;
                    for (ki, &w) in kr.iter().enumerate() {
                        let nz: isize = z as isize + ki as isize - rz;
                        if nz >= 0 && nz < gz_i {
                            let c: [f64; 2] = src_z[nz as usize];
                            s0 += c[0] * w;
                            s1 += c[1] * w;
                        }
                    }
                    *out_c = [s0, s1];
                }
            },
        );
    } else {
        tmp.copy_from_slice(grid);
    }
    if ks.len() > 1 {
        let rx: isize = (ks.len() / 2) as isize;
        let gx_i: isize = gx as isize;
        grid.par_chunks_mut(plane_stride)
            .zip(tmp.par_chunks(plane_stride))
            .for_each(|(dst_p, src_p): (&mut [[f64; 2]], &[[f64; 2]])| {
                for x in 0..gx {
                    let dst_col: &mut [[f64; 2]] = &mut dst_p[x * gz..(x + 1) * gz];
                    dst_col.fill([0.0, 0.0]);
                    for (ki, &w) in ks.iter().enumerate() {
                        let nx: isize = x as isize + ki as isize - rx;
                        if nx >= 0 && nx < gx_i {
                            let src_col: &[[f64; 2]] =
                                &src_p[nx as usize * gz..(nx as usize + 1) * gz];
                            for (dc, sc) in dst_col.iter_mut().zip(src_col.iter()) {
                                dc[0] += sc[0] * w;
                                dc[1] += sc[1] * w;
                            }
                        }
                    }
                }
            });
        let gy_i: isize = gy as isize;
        tmp.par_chunks_mut(plane_stride).enumerate().for_each(
            |(y, dst_p): (usize, &mut [[f64; 2]])| {
                dst_p.fill([0.0, 0.0]);
                for (ki, &w) in ks.iter().enumerate() {
                    let ny: isize = y as isize + ki as isize - rx;
                    if ny >= 0 && ny < gy_i {
                        let src_p: &[[f64; 2]] =
                            &grid[ny as usize * plane_stride..(ny as usize + 1) * plane_stride];
                        for (dc, sc) in dst_p.iter_mut().zip(src_p.iter()) {
                            dc[0] += sc[0] * w;
                            dc[1] += sc[1] * w;
                        }
                    }
                }
            },
        );
        grid.copy_from_slice(tmp);
    } else {
        grid.copy_from_slice(tmp);
    }
}

/// Splat all input rows touching bilateral grid slice `gy_k` into `dst_plane` using trilinear hat weights.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane (`width * height`).
/// - `&mut [[f64; 2]]` - Disjoint `[value_sum, weight_sum]` slice for grid coordinate `gy_k`.
/// - `(usize, usize, usize, usize, usize)` - Tuple `(width, height, gy_k, gx, gz)`.
/// - `(f64, f64, f64, f64)` - Tuple `(min_v, ss, inv_ss, inv_sr)`.
fn splat_bilateral_grid_y(
    plane: &[f32],
    dst_plane: &mut [[f64; 2]],
    dims: (usize, usize, usize, usize, usize),
    scale: (f64, f64, f64, f64),
) {
    let (width, height, gy_k, gx, gz): (usize, usize, usize, usize, usize) = dims;
    let (min_v, ss, inv_ss, inv_sr): (f64, f64, f64, f64) = scale;
    let pad_f: f64 = BILATERAL_GRID_PAD as f64;
    let max_kx: usize = gx - 2;
    let max_kz: usize = gz - 2;
    let y_start: usize = ((gy_k as f64 - pad_f - 1.0) * ss).floor().max(0.0) as usize;
    let y_end: usize = ((gy_k as f64 - pad_f + 1.0) * ss)
        .ceil()
        .clamp(0.0, height as f64) as usize;
    for y in y_start..y_end {
        let yf: f64 = y as f64 * inv_ss + pad_f;
        let wy: f64 = 1.0 - (yf - gy_k as f64).abs();
        if wy <= 0.0 {
            continue;
        }
        let row: &[f32] = &plane[y * width..(y + 1) * width];
        for (x, &raw_v) in row.iter().enumerate() {
            if !raw_v.is_finite() {
                continue;
            }
            let vd: f64 = f64::from(raw_v);
            let xf: f64 = x as f64 * inv_ss + pad_f;
            let zf: f64 = ((vd - min_v) * inv_sr + pad_f).clamp(pad_f, (gz - 2) as f64);
            let kx: usize = (xf.floor() as usize).min(max_kx);
            let kz: usize = (zf.floor() as usize).min(max_kz);
            let fx: f64 = xf - kx as f64;
            let fz: f64 = zf - kz as f64;
            let wx0: f64 = wy * (1.0 - fx);
            let wx1: f64 = wy * fx;
            let w00: f64 = wx0 * (1.0 - fz);
            let w01: f64 = wx0 * fz;
            let w10: f64 = wx1 * (1.0 - fz);
            let w11: f64 = wx1 * fz;
            let idx0: usize = kx * gz + kz;
            let idx1: usize = (kx + 1) * gz + kz;
            dst_plane[idx0][0] += w00 * vd;
            dst_plane[idx0][1] += w00;
            dst_plane[idx0 + 1][0] += w01 * vd;
            dst_plane[idx0 + 1][1] += w01;
            dst_plane[idx1][0] += w10 * vd;
            dst_plane[idx1][1] += w10;
            dst_plane[idx1 + 1][0] += w11 * vd;
            dst_plane[idx1 + 1][1] += w11;
        }
    }
}

/// Slice one output row from the blurred 3D bilateral grid via trilinear interpolation.
///
/// # Arguments
///
/// - `&[[f64; 2]]` - Blurred 3D homogeneous grid (`gy * gx * gz`).
/// - `&[f32]` - Input source row of length `width`.
/// - `&mut [f32]` - Output filtered row of length `width`.
/// - `(usize, usize, usize, usize)` - Tuple `(y, gx, gy, gz)`.
/// - `(f64, f64, f64)` - Tuple `(min_v, inv_ss, inv_sr)`.
fn slice_bilateral_grid_row(
    grid: &[[f64; 2]],
    src_row: &[f32],
    dst_row: &mut [f32],
    dims: (usize, usize, usize, usize),
    scale: (f64, f64, f64),
) {
    let (y, gx, gy, gz): (usize, usize, usize, usize) = dims;
    let (min_v, inv_ss, inv_sr): (f64, f64, f64) = scale;
    let pad_f: f64 = BILATERAL_GRID_PAD as f64;
    let plane_stride: usize = gx * gz;
    let max_kx: usize = gx - 2;
    let max_ky: usize = gy - 2;
    let max_kz: usize = gz - 2;
    let yf: f64 = y as f64 * inv_ss + pad_f;
    let ky: usize = (yf.floor() as usize).min(max_ky);
    let fy: f64 = yf - ky as f64;
    let wy0: f64 = 1.0 - fy;
    let wy1: f64 = fy;
    let plane0: &[[f64; 2]] = &grid[ky * plane_stride..(ky + 1) * plane_stride];
    let plane1: &[[f64; 2]] = &grid[(ky + 1) * plane_stride..(ky + 2) * plane_stride];
    for (x, (dst, &raw_v)) in dst_row.iter_mut().zip(src_row.iter()).enumerate() {
        let vd: f64 = if raw_v.is_finite() {
            f64::from(raw_v)
        } else {
            min_v
        };
        let xf: f64 = x as f64 * inv_ss + pad_f;
        let zf: f64 = ((vd - min_v) * inv_sr + pad_f).clamp(pad_f, (gz - 2) as f64);
        let kx: usize = (xf.floor() as usize).min(max_kx);
        let kz: usize = (zf.floor() as usize).min(max_kz);
        let fx: f64 = xf - kx as f64;
        let fz: f64 = zf - kz as f64;
        let wx0: f64 = 1.0 - fx;
        let wx1: f64 = fx;
        let wz0: f64 = 1.0 - fz;
        let wz1: f64 = fz;
        let idx0: usize = kx * gz + kz;
        let idx1: usize = (kx + 1) * gz + kz;
        let c000: [f64; 2] = plane0[idx0];
        let c001: [f64; 2] = plane0[idx0 + 1];
        let c010: [f64; 2] = plane0[idx1];
        let c011: [f64; 2] = plane0[idx1 + 1];
        let c100: [f64; 2] = plane1[idx0];
        let c101: [f64; 2] = plane1[idx0 + 1];
        let c110: [f64; 2] = plane1[idx1];
        let c111: [f64; 2] = plane1[idx1 + 1];
        let v00: f64 = c000[0] * wz0 + c001[0] * wz1;
        let w00: f64 = c000[1] * wz0 + c001[1] * wz1;
        let v01: f64 = c010[0] * wz0 + c011[0] * wz1;
        let w01: f64 = c010[1] * wz0 + c011[1] * wz1;
        let v10: f64 = c100[0] * wz0 + c101[0] * wz1;
        let w10: f64 = c100[1] * wz0 + c101[1] * wz1;
        let v11: f64 = c110[0] * wz0 + c111[0] * wz1;
        let w11: f64 = c110[1] * wz0 + c111[1] * wz1;
        let sv: f64 = (v00 * wx0 + v01 * wx1) * wy0 + (v10 * wx0 + v11 * wx1) * wy1;
        let sw: f64 = (w00 * wx0 + w01 * wx1) * wy0 + (w10 * wx0 + w11 * wx1) * wy1;
        *dst = if sw > 1.0e-12 {
            (sv / sw) as f32
        } else if raw_v.is_finite() {
            raw_v
        } else {
            0.0
        };
    }
}

/// Execute O(N) edge-aware bilateral filtering using a Paris-Durand 3D bilateral grid with zero-atomic parallel splatting.
///
/// # Arguments
///
/// - `&[f32]` - Input row-major scalar plane (`width * height`).
/// - `usize` - Plane width in pixels.
/// - `usize` - Plane height in pixels.
/// - `f32` - Spatial Gaussian standard deviation in pixels.
/// - `f32` - Intensity range Gaussian standard deviation.
///
/// # Returns
///
/// - `Result<Vec<f32>, String>` - Edge-preserving filtered plane or dimension mismatch error.
pub(crate) fn bilateral_grid_inner(
    plane: &[f32],
    width: usize,
    height: usize,
    sigma_spatial: f32,
    sigma_range: f32,
) -> Result<Vec<f32>, String> {
    if width.checked_mul(height) != Some(plane.len()) {
        return Err(ERROR_PLANE_MISMATCH.to_owned());
    }
    if width == 0 || height == 0 {
        return Ok(Vec::new());
    }
    let bad_s: bool = !sigma_spatial.is_finite() || sigma_spatial <= 0.0;
    let bad_r: bool = !sigma_range.is_finite() || sigma_range <= 0.0;
    let invalid_sigma: bool = bad_s || bad_r;
    if invalid_sigma || (width == 1 && height == 1) {
        return Ok(plane
            .iter()
            .map(|&v: &f32| if v.is_finite() { v } else { 0.0 })
            .collect());
    }
    let mut min_v: f64 = f64::INFINITY;
    let mut max_v: f64 = f64::NEG_INFINITY;
    let mut has_finite: bool = false;
    for &v in plane.iter() {
        if v.is_finite() {
            let vd: f64 = f64::from(v);
            if vd < min_v {
                min_v = vd;
            }
            if vd > max_v {
                max_v = vd;
            }
            has_finite = true;
        }
    }
    if !has_finite {
        return Ok(vec![0.0; width * height]);
    }
    let span: f64 = max_v - min_v;
    if !span.is_finite() || span <= 1.0e-12 {
        return Ok(vec![min_v as f32; width * height]);
    }
    let mut ss: f64 = f64::from(sigma_spatial).max(1.0);
    let mut sr: f64 = f64::from(sigma_range);
    let max_rb: f64 = BILATERAL_MAX_RANGE_BINS as f64;
    if span / sr > max_rb {
        sr = span / max_rb;
    }
    let pad: usize = BILATERAL_GRID_PAD;
    let pad_total: usize = 2 * pad + 1;
    let mut raw_gx: usize = (width as f64 / ss).ceil().max(1.0) as usize;
    let mut raw_gy: usize = (height as f64 / ss).ceil().max(1.0) as usize;
    let mut raw_gz: usize = (span / sr).ceil().max(1.0) as usize;
    while (raw_gx + pad_total)
        .saturating_mul(raw_gy + pad_total)
        .saturating_mul(raw_gz + pad_total)
        > BILATERAL_MAX_GRID_CELLS
    {
        ss *= 1.5;
        raw_gx = (width as f64 / ss).ceil().max(1.0) as usize;
        raw_gy = (height as f64 / ss).ceil().max(1.0) as usize;
        if raw_gx <= 16 && raw_gy <= 16 && raw_gz > 8 {
            raw_gz = (raw_gz / 2).max(8);
            sr = span / raw_gz as f64;
        }
    }
    let gx: usize = raw_gx + pad_total;
    let gy: usize = raw_gy + pad_total;
    let gz: usize = raw_gz + pad_total;
    let plane_stride: usize = gx * gz;
    let total_cells: usize = gy * plane_stride;
    let mut grid: Vec<[f64; 2]> = vec![[0.0; 2]; total_cells];
    let inv_ss: f64 = 1.0 / ss;
    let inv_sr: f64 = 1.0 / sr;
    if width * height >= MATH_PAR_THRESHOLD {
        grid.par_chunks_mut(plane_stride).enumerate().for_each(
            |(gy_k, dst_plane): (usize, &mut [[f64; 2]])| {
                splat_bilateral_grid_y(
                    plane,
                    dst_plane,
                    (width, height, gy_k, gx, gz),
                    (min_v, ss, inv_ss, inv_sr),
                );
            },
        );
    } else {
        grid.chunks_mut(plane_stride).enumerate().for_each(
            |(gy_k, dst_plane): (usize, &mut [[f64; 2]])| {
                splat_bilateral_grid_y(
                    plane,
                    dst_plane,
                    (width, height, gy_k, gx, gz),
                    (min_v, ss, inv_ss, inv_sr),
                );
            },
        );
    }
    let gs_ratio: f64 = f64::from(sigma_spatial) * inv_ss;
    let gr_ratio: f64 = f64::from(sigma_range) * inv_sr;
    let ks: Vec<f64> = build_grid_gaussian_1d((gs_ratio * gs_ratio - 0.16).max(0.0).sqrt());
    let kr: Vec<f64> = build_grid_gaussian_1d((gr_ratio * gr_ratio - 0.16).max(0.0).sqrt());
    let mut tmp: Vec<[f64; 2]> = vec![[0.0; 2]; total_cells];
    blur_bilateral_grid_3d(&mut grid, &mut tmp, (gx, gy, gz), &ks, &kr);
    let mut out: Vec<f32> = vec![0.0; width * height];
    if width * height >= MATH_PAR_THRESHOLD {
        out.par_chunks_mut(width)
            .zip(plane.par_chunks(width))
            .enumerate()
            .for_each(|(y, (dst_row, src_row)): (usize, (&mut [f32], &[f32]))| {
                slice_bilateral_grid_row(
                    &grid,
                    src_row,
                    dst_row,
                    (y, gx, gy, gz),
                    (min_v, inv_ss, inv_sr),
                );
            });
    } else {
        out.chunks_mut(width)
            .zip(plane.chunks(width))
            .enumerate()
            .for_each(|(y, (dst_row, src_row)): (usize, (&mut [f32], &[f32]))| {
                slice_bilateral_grid_row(
                    &grid,
                    src_row,
                    dst_row,
                    (y, gx, gy, gz),
                    (min_v, inv_ss, inv_sr),
                );
            });
    }
    Ok(out)
}

/// Place a 2D spatial kernel into a zero-filled `fft_w x fft_h` complex buffer with wrap-around centering at `(k_w / 2, k_h / 2)`.
///
/// # Arguments
///
/// - `&[f32]` - Row-major 2D kernel (`k_w * k_h`).
/// - `usize` - Kernel width.
/// - `usize` - Kernel height.
/// - `usize` - Power-of-two FFT width.
/// - `usize` - Power-of-two FFT height.
///
/// # Returns
///
/// - `Vec<[f32; 2]>` - Complex spatial buffer ready for forward 2D FFT.
fn embed_kernel_fft_buffer(
    kernel: &[f32],
    k_w: usize,
    k_h: usize,
    fft_w: usize,
    fft_h: usize,
) -> Vec<[f32; 2]> {
    let rx: isize = (k_w / 2) as isize;
    let ry: isize = (k_h / 2) as isize;
    let mut ker_buf: Vec<[f32; 2]> = vec![[0.0; 2]; fft_w * fft_h];
    for ky in 0..k_h {
        let sy: usize = (ky as isize - ry).rem_euclid(fft_h as isize) as usize;
        let dst_row: usize = sy * fft_w;
        let src_row: usize = ky * k_w;
        for kx in 0..k_w {
            let sx: usize = (kx as isize - rx).rem_euclid(fft_w as isize) as usize;
            ker_buf[dst_row + sx][0] += sanitize_fft_val(kernel[src_row + kx]);
        }
    }
    ker_buf
}

/// Multiply two complex spectrum chunks elementwise in `f64` precision.
///
/// # Arguments
///
/// - `&mut [[f32; 2]]` - Target spectrum chunk multiplied in place.
/// - `&[[f32; 2]]` - Kernel spectrum chunk.
fn complex_mul_spectrum_chunk(dst: &mut [[f32; 2]], ker: &[[f32; 2]]) {
    let lim: f64 = 1.0e30;
    for (a, b) in dst.iter_mut().zip(ker.iter()) {
        let ar: f64 = f64::from(a[0]);
        let ai: f64 = f64::from(a[1]);
        let br: f64 = f64::from(b[0]);
        let bi: f64 = f64::from(b[1]);
        let re: f64 = ar * br - ai * bi;
        let im: f64 = ar * bi + ai * br;
        *a = [
            if re.is_finite() {
                re.clamp(-lim, lim) as f32
            } else {
                0.0
            },
            if im.is_finite() {
                im.clamp(-lim, lim) as f32
            } else {
                0.0
            },
        ];
    }
}

/// Execute O(N log N) exact clamp-to-edge 2D linear convolution via radix-2 2D FFT.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane (`width * height`).
/// - `usize` - Plane width.
/// - `usize` - Plane height.
/// - `&[f32]` - Row-major 2D kernel (`k_w * k_h`).
/// - `usize` - Kernel width.
/// - `usize` - Kernel height.
///
/// # Returns
///
/// - `Result<Vec<f32>, String>` - Convolved plane or dimension mismatch error.
pub(crate) fn fft_convolve_2d_inner(
    plane: &[f32],
    width: usize,
    height: usize,
    kernel: &[f32],
    k_w: usize,
    k_h: usize,
) -> Result<Vec<f32>, String> {
    if width.checked_mul(height) != Some(plane.len()) {
        return Err(ERROR_PLANE_MISMATCH.to_owned());
    }
    if k_w.checked_mul(k_h) != Some(kernel.len()) {
        return Err(ERROR_KERNEL_MISMATCH.to_owned());
    }
    if width == 0 || height == 0 {
        return Ok(Vec::new());
    }
    if k_w == 0 || k_h == 0 {
        return Ok(plane.iter().map(|&v: &f32| sanitize_fft_val(v)).collect());
    }
    if k_w == 1 && k_h == 1 {
        let w0: f64 = f64::from(sanitize_fft_val(kernel[0]));
        return Ok(plane
            .iter()
            .map(|&v: &f32| (f64::from(sanitize_fft_val(v)) * w0) as f32)
            .collect());
    }
    let rx: usize = k_w / 2;
    let ry: usize = k_h / 2;
    let pad_l: usize = k_w - 1 - rx;
    let pad_t: usize = k_h - 1 - ry;
    let padded_w: usize = width
        .checked_add(k_w - 1)
        .ok_or_else(|| ERROR_FFT_DIMS.to_owned())?;
    let padded_h: usize = height
        .checked_add(k_h - 1)
        .ok_or_else(|| ERROR_FFT_DIMS.to_owned())?;
    let fft_w: usize = padded_w
        .checked_next_power_of_two()
        .ok_or_else(|| ERROR_FFT_DIMS.to_owned())?;
    let fft_h: usize = padded_h
        .checked_next_power_of_two()
        .ok_or_else(|| ERROR_FFT_DIMS.to_owned())?;
    let total: usize = fft_w
        .checked_mul(fft_h)
        .ok_or_else(|| ERROR_FFT_DIMS.to_owned())?;
    let mut img_buf: Vec<[f32; 2]> = vec![[0.0; 2]; total];
    let w_last: isize = (width - 1) as isize;
    let h_last: isize = (height - 1) as isize;
    for py in 0..padded_h {
        let sy: usize = (py as isize - pad_t as isize).clamp(0, h_last) as usize;
        let src_row: &[f32] = &plane[sy * width..(sy + 1) * width];
        let dst_row: &mut [[f32; 2]] = &mut img_buf[py * fft_w..py * fft_w + padded_w];
        for (px, slot) in dst_row.iter_mut().enumerate() {
            let sx: usize = (px as isize - pad_l as isize).clamp(0, w_last) as usize;
            *slot = [sanitize_fft_val(src_row[sx]), 0.0];
        }
    }
    let mut ker_buf: Vec<[f32; 2]> = embed_kernel_fft_buffer(kernel, k_w, k_h, fft_w, fft_h);
    fft_2d_complex_in_place(&mut img_buf, fft_w, fft_h, false);
    fft_2d_complex_in_place(&mut ker_buf, fft_w, fft_h, false);
    if total >= MATH_PAR_THRESHOLD {
        img_buf
            .par_chunks_mut(4096)
            .zip(ker_buf.par_chunks(4096))
            .for_each(|(ic, kc): (&mut [[f32; 2]], &[[f32; 2]])| {
                complex_mul_spectrum_chunk(ic, kc);
            });
    } else {
        complex_mul_spectrum_chunk(&mut img_buf, &ker_buf);
    }
    fft_2d_complex_in_place(&mut img_buf, fft_w, fft_h, true);
    let inv_n: f64 = 1.0 / total as f64;
    let mut out: Vec<f32> = vec![0.0; width * height];
    for (y, dst_row) in out.chunks_exact_mut(width).enumerate() {
        let src_off: usize = (y + pad_t) * fft_w + pad_l;
        let src_row: &[[f32; 2]] = &img_buf[src_off..src_off + width];
        for (d, c) in dst_row.iter_mut().zip(src_row.iter()) {
            let val: f64 = f64::from(c[0]) * inv_n;
            *d = if val.is_finite() { val as f32 } else { 0.0 };
        }
    }
    Ok(out)
}

/// Apply regularized Wiener filter `Y * conj(H) / (|H|^2 + nsr)` across one spectrum chunk in `f64` precision.
///
/// # Arguments
///
/// - `&mut [[f32; 2]]` - Observed spectrum chunk updated in place.
/// - `&[[f32; 2]]` - PSF spectrum chunk.
/// - `f64` - Regularization floor `nsr`.
fn wiener_filter_spectrum_chunk(obs: &mut [[f32; 2]], psf: &[[f32; 2]], nsr: f64) {
    let lim: f64 = 1.0e30;
    for (y_slot, h_slot) in obs.iter_mut().zip(psf.iter()) {
        let yr: f64 = f64::from(y_slot[0]);
        let yi: f64 = f64::from(y_slot[1]);
        let hr: f64 = f64::from(h_slot[0]);
        let hi: f64 = f64::from(h_slot[1]);
        let denom: f64 = hr * hr + hi * hi + nsr;
        if !denom.is_finite() || denom <= 1.0e-30 {
            *y_slot = [0.0, 0.0];
        } else {
            let inv_d: f64 = 1.0 / denom;
            let re: f64 = (yr * hr + yi * hi) * inv_d;
            let im: f64 = (yi * hr - yr * hi) * inv_d;
            *y_slot = [
                if re.is_finite() {
                    re.clamp(-lim, lim) as f32
                } else {
                    0.0
                },
                if im.is_finite() {
                    im.clamp(-lim, lim) as f32
                } else {
                    0.0
                },
            ];
        }
    }
}

/// Execute regularized frequency-domain Wiener deconvolution with smooth periodic boundary tapering.
///
/// # Arguments
///
/// - `&[f32]` - Observed blurred scalar plane (`width * height`).
/// - `usize` - Plane width.
/// - `usize` - Plane height.
/// - `&[f32]` - Row-major 2D point-spread function (`psf_w * psf_h`).
/// - `usize` - PSF width.
/// - `usize` - PSF height.
/// - `f32` - Noise-to-signal regularization ratio (`>= 0`).
///
/// # Returns
///
/// - `Result<Vec<f32>, String>` - Deconvolved plane or dimension mismatch error.
pub(crate) fn fft_wiener_deconvolve_2d_inner(
    observed: &[f32],
    width: usize,
    height: usize,
    psf: &[f32],
    psf_w: usize,
    psf_h: usize,
    noise_to_signal: f32,
) -> Result<Vec<f32>, String> {
    if width.checked_mul(height) != Some(observed.len()) {
        return Err(ERROR_PLANE_MISMATCH.to_owned());
    }
    if psf_w.checked_mul(psf_h) != Some(psf.len()) {
        return Err(ERROR_KERNEL_MISMATCH.to_owned());
    }
    if width == 0 || height == 0 {
        return Ok(Vec::new());
    }
    if psf_w == 0 || psf_h == 0 {
        return Ok(observed
            .iter()
            .map(|&v: &f32| sanitize_fft_val(v))
            .collect());
    }
    let psf_energy: f64 = psf
        .iter()
        .map(|&v: &f32| {
            let s: f64 = f64::from(sanitize_fft_val(v));
            s * s
        })
        .sum();
    if !psf_energy.is_finite() || psf_energy <= 1.0e-30 {
        return Ok(vec![0.0; width * height]);
    }
    let nsr: f64 = if noise_to_signal.is_finite() && noise_to_signal >= 0.0 {
        f64::from(noise_to_signal).max(1.0e-12)
    } else {
        1.0e-6
    };
    let padded_w: usize = width
        .checked_add(psf_w - 1)
        .ok_or_else(|| ERROR_FFT_DIMS.to_owned())?;
    let padded_h: usize = height
        .checked_add(psf_h - 1)
        .ok_or_else(|| ERROR_FFT_DIMS.to_owned())?;
    let fft_w: usize = padded_w
        .checked_next_power_of_two()
        .ok_or_else(|| ERROR_FFT_DIMS.to_owned())?;
    let fft_h: usize = padded_h
        .checked_next_power_of_two()
        .ok_or_else(|| ERROR_FFT_DIMS.to_owned())?;
    let total: usize = fft_w
        .checked_mul(fft_h)
        .ok_or_else(|| ERROR_FFT_DIMS.to_owned())?;
    let m_w: usize = fft_w - width;
    let m_h: usize = fft_h - height;
    let pad_l: usize = m_w / 2;
    let pad_r: usize = m_w - pad_l;
    let pad_t: usize = m_h / 2;
    let pad_b: usize = m_h - pad_t;
    let mut obs_buf: Vec<[f32; 2]> = vec![[0.0; 2]; total];
    for y in 0..height {
        let dst_row: &mut [[f32; 2]] = &mut obs_buf[(y + pad_t) * fft_w..(y + pad_t + 1) * fft_w];
        let src_row: &[f32] = &observed[y * width..(y + 1) * width];
        for (x, &v) in src_row.iter().enumerate() {
            dst_row[pad_l + x] = [sanitize_fft_val(v), 0.0];
        }
        if m_w > 0 {
            let l_val: f64 = f64::from(dst_row[pad_l][0]);
            let r_val: f64 = f64::from(dst_row[pad_l + width - 1][0]);
            let denom: f64 = (m_w + 1) as f64;
            for k in 0..pad_r {
                let t: f64 = 0.5 * (1.0 - (consts::PI * (k + 1) as f64 / denom).cos());
                dst_row[pad_l + width + k] = [(r_val * (1.0 - t) + l_val * t) as f32, 0.0];
            }
            for (k, slot) in dst_row.iter_mut().enumerate().take(pad_l) {
                let t: f64 = 0.5 * (1.0 - (consts::PI * (pad_r + k + 1) as f64 / denom).cos());
                *slot = [(r_val * (1.0 - t) + l_val * t) as f32, 0.0];
            }
        }
    }
    if m_h > 0 {
        let denom_y: f64 = (m_h + 1) as f64;
        let top_row_off: usize = pad_t * fft_w;
        let bot_row_off: usize = (pad_t + height - 1) * fft_w;
        for k in 0..pad_b {
            let t: f64 = 0.5 * (1.0 - (consts::PI * (k + 1) as f64 / denom_y).cos());
            let dst_off: usize = (pad_t + height + k) * fft_w;
            for x in 0..fft_w {
                let t_val: f64 = f64::from(obs_buf[top_row_off + x][0]);
                let b_val: f64 = f64::from(obs_buf[bot_row_off + x][0]);
                obs_buf[dst_off + x] = [(b_val * (1.0 - t) + t_val * t) as f32, 0.0];
            }
        }
        for k in 0..pad_t {
            let t: f64 = 0.5 * (1.0 - (consts::PI * (pad_b + k + 1) as f64 / denom_y).cos());
            let dst_off: usize = k * fft_w;
            for x in 0..fft_w {
                let t_val: f64 = f64::from(obs_buf[top_row_off + x][0]);
                let b_val: f64 = f64::from(obs_buf[bot_row_off + x][0]);
                obs_buf[dst_off + x] = [(b_val * (1.0 - t) + t_val * t) as f32, 0.0];
            }
        }
    }
    let mut psf_buf: Vec<[f32; 2]> = embed_kernel_fft_buffer(psf, psf_w, psf_h, fft_w, fft_h);
    fft_2d_complex_in_place(&mut obs_buf, fft_w, fft_h, false);
    fft_2d_complex_in_place(&mut psf_buf, fft_w, fft_h, false);
    if total >= MATH_PAR_THRESHOLD {
        obs_buf
            .par_chunks_mut(4096)
            .zip(psf_buf.par_chunks(4096))
            .for_each(|(yc, hc): (&mut [[f32; 2]], &[[f32; 2]])| {
                wiener_filter_spectrum_chunk(yc, hc, nsr);
            });
    } else {
        wiener_filter_spectrum_chunk(&mut obs_buf, &psf_buf, nsr);
    }
    fft_2d_complex_in_place(&mut obs_buf, fft_w, fft_h, true);
    let inv_n: f64 = 1.0 / total as f64;
    let mut out: Vec<f32> = vec![0.0; width * height];
    for (y, dst_row) in out.chunks_exact_mut(width).enumerate() {
        let src_off: usize = (y + pad_t) * fft_w + pad_l;
        let src_row: &[[f32; 2]] = &obs_buf[src_off..src_off + width];
        for (d, c) in dst_row.iter_mut().zip(src_row.iter()) {
            let val: f64 = f64::from(c[0]) * inv_n;
            *d = if val.is_finite() { val as f32 } else { 0.0 };
        }
    }
    Ok(out)
}

/// Find the disjoint-set root of provisional label `x` with path halving.
///
/// # Arguments
///
/// - `&mut [u32]` - Union-find parent table.
/// - `u32` - Provisional label index.
///
/// # Returns
///
/// - `u32` - Canonical root label.
fn uf_find(parent: &mut [u32], mut x: u32) -> u32 {
    while parent[x as usize] != x {
        let grand: u32 = parent[parent[x as usize] as usize];
        parent[x as usize] = grand;
        x = grand;
    }
    x
}

/// Merge two union-find equivalence classes under the smaller root label.
///
/// # Arguments
///
/// - `&mut [u32]` - Union-find parent table.
/// - `u32` - First provisional label.
/// - `u32` - Second provisional label.
///
/// # Returns
///
/// - `u32` - Shared canonical root label after union.
fn uf_union(parent: &mut [u32], a: u32, b: u32) -> u32 {
    let ra: u32 = uf_find(parent, a);
    let rb: u32 = uf_find(parent, b);
    if ra == rb {
        return ra;
    }
    if ra < rb {
        parent[rb as usize] = ra;
        ra
    } else {
        parent[ra as usize] = rb;
        rb
    }
}

/// Label connected components in a binary mask using run-based two-pass union-find and branchless parallel relabeling.
///
/// # Arguments
///
/// - `&[bool]` - Row-major binary foreground mask (`width * height`).
/// - `usize` - Mask width.
/// - `usize` - Mask height.
/// - `bool` - Use 8-connectivity when `true`, 4-connectivity when `false`.
///
/// # Returns
///
/// - `Result<ConnectedComponentsResult, String>` - Per-pixel labels and component metadata or dimension error.
pub(crate) fn connected_components_inner(
    mask: &[bool],
    width: usize,
    height: usize,
    eight_connected: bool,
) -> Result<ConnectedComponentsResult, String> {
    if width.checked_mul(height) != Some(mask.len()) {
        return Err(ERROR_PLANE_MISMATCH.to_owned());
    }
    if width == 0 || height == 0 {
        return Ok(ConnectedComponentsResult {
            labels: Vec::new(),
            components: Vec::new(),
        });
    }
    let n: usize = width * height;
    let mut labels: Vec<u32> = vec![0; n];
    let mut parent: Vec<u32> = Vec::with_capacity(256);
    let mut stats: Vec<ProvComponentStat> = Vec::with_capacity(256);
    parent.push(0);
    stats.push(ProvComponentStat {
        area: 0,
        min_x: u32::MAX,
        min_y: u32::MAX,
        max_x: 0,
        max_y: 0,
        sum_x: 0.0,
        sum_y: 0.0,
    });
    for y in 0..height {
        let row_off: usize = y * width;
        let row_mask: &[bool] = &mask[row_off..row_off + width];
        let mut x: usize = 0;
        while x < width {
            if !row_mask[x] {
                x += 1;
                continue;
            }
            let x0: usize = x;
            while x < width && row_mask[x] {
                x += 1;
            }
            let x1: usize = x;
            let mut lbl: u32 = 0;
            if y > 0 {
                let prev_off: usize = (y - 1) * width;
                let lo: usize = if eight_connected {
                    x0.saturating_sub(1)
                } else {
                    x0
                };
                let hi: usize = if eight_connected {
                    (x1 + 1).min(width)
                } else {
                    x1
                };
                let mut prev_seen: u32 = 0;
                for &pl in &labels[prev_off + lo..prev_off + hi] {
                    if pl != 0 && pl != prev_seen {
                        prev_seen = pl;
                        lbl = if lbl == 0 {
                            uf_find(&mut parent, pl)
                        } else {
                            uf_union(&mut parent, lbl, pl)
                        };
                    }
                }
            }
            if lbl == 0 {
                lbl = parent.len() as u32;
                parent.push(lbl);
                stats.push(ProvComponentStat {
                    area: 0,
                    min_x: u32::MAX,
                    min_y: u32::MAX,
                    max_x: 0,
                    max_y: 0,
                    sum_x: 0.0,
                    sum_y: 0.0,
                });
            }
            labels[row_off + x0..row_off + x1].fill(lbl);
            let run_len: u64 = (x1 - x0) as u64;
            let st: &mut ProvComponentStat = &mut stats[lbl as usize];
            st.area += run_len;
            st.min_x = st.min_x.min(x0 as u32);
            st.min_y = st.min_y.min(y as u32);
            st.max_x = st.max_x.max(x1 as u32);
            st.max_y = st.max_y.max(y as u32 + 1);
            st.sum_x += run_len as f64 * 0.5 * (x0 + x1 - 1) as f64;
            st.sum_y += run_len as f64 * y as f64;
        }
    }
    let prov_count: usize = parent.len();
    let mut remap: Vec<u32> = vec![0; prov_count];
    let mut merged: Vec<ProvComponentStat> = Vec::new();
    for p in 1..prov_count {
        let root: usize = uf_find(&mut parent, p as u32) as usize;
        if remap[root] == 0 {
            let cid: u32 = merged.len() as u32 + 1;
            remap[root] = cid;
            merged.push(ProvComponentStat {
                area: 0,
                min_x: u32::MAX,
                min_y: u32::MAX,
                max_x: 0,
                max_y: 0,
                sum_x: 0.0,
                sum_y: 0.0,
            });
        }
        let cid: u32 = remap[root];
        remap[p] = cid;
        let ps: ProvComponentStat = stats[p];
        if ps.area > 0 {
            let acc: &mut ProvComponentStat = &mut merged[(cid - 1) as usize];
            acc.area += ps.area;
            acc.min_x = acc.min_x.min(ps.min_x);
            acc.min_y = acc.min_y.min(ps.min_y);
            acc.max_x = acc.max_x.max(ps.max_x);
            acc.max_y = acc.max_y.max(ps.max_y);
            acc.sum_x += ps.sum_x;
            acc.sum_y += ps.sum_y;
        }
    }
    let components: Vec<ConnectedComponent> = merged
        .into_iter()
        .enumerate()
        .map(|(idx, st): (usize, ProvComponentStat)| {
            let inv_area: f64 = 1.0 / st.area.max(1) as f64;
            ConnectedComponent {
                label: idx as u32 + 1,
                area: st.area,
                min_x: st.min_x,
                min_y: st.min_y,
                max_x: st.max_x,
                max_y: st.max_y,
                centroid_x: (st.sum_x * inv_area) as f32,
                centroid_y: (st.sum_y * inv_area) as f32,
            }
        })
        .collect();
    if !components.is_empty() {
        if n >= MATH_PAR_THRESHOLD {
            labels.par_chunks_mut(16_384).for_each(|chunk: &mut [u32]| {
                for l in chunk.iter_mut() {
                    *l = remap[*l as usize];
                }
            });
        } else {
            for l in labels.iter_mut() {
                *l = remap[*l as usize];
            }
        }
    }
    Ok(ConnectedComponentsResult { labels, components })
}

/// Push all unvisited foreground span starts within `[scan_lo, scan_hi)` on row `ny` onto the flood-fill stack.
///
/// # Arguments
///
/// - `&[bool]` - Input foreground mask.
/// - `&[bool]` - Current visited/filled mask.
/// - `usize` - Mask width.
/// - `usize` - Adjacent row index `ny`.
/// - `(usize, usize)` - Inclusive-exclusive horizontal span `[scan_lo, scan_hi)`.
/// - `&mut Vec<(usize, usize)>` - Non-recursive scanline seed stack.
fn push_flood_row_spans(
    mask: &[bool],
    filled: &[bool],
    width: usize,
    ny: usize,
    span: (usize, usize),
    stack: &mut Vec<(usize, usize)>,
) {
    let (scan_lo, scan_hi): (usize, usize) = span;
    let row_off: usize = ny * width;
    let mut x: usize = scan_lo;
    while x < scan_hi {
        while x < scan_hi && (!mask[row_off + x] || filled[row_off + x]) {
            x += 1;
        }
        if x < scan_hi {
            stack.push((x, ny));
            while x < scan_hi && mask[row_off + x] && !filled[row_off + x] {
                x += 1;
            }
        }
    }
}

/// Flood-fill the contiguous foreground (`true`) component reachable from `(seed_x, seed_y)` using a non-recursive scanline stack.
///
/// # Arguments
///
/// - `&[bool]` - Row-major input foreground mask (`width * height`).
/// - `usize` - Mask width.
/// - `usize` - Mask height.
/// - `usize` - Seed X coordinate.
/// - `usize` - Seed Y coordinate.
/// - `bool` - Use 8-connectivity when `true`, 4-connectivity when `false`.
///
/// # Returns
///
/// - `Result<Vec<bool>, String>` - Filled binary mask or dimension mismatch error.
pub(crate) fn flood_fill_mask_inner(
    mask: &[bool],
    width: usize,
    height: usize,
    seed_x: usize,
    seed_y: usize,
    eight_connected: bool,
) -> Result<Vec<bool>, String> {
    if width.checked_mul(height) != Some(mask.len()) {
        return Err(ERROR_PLANE_MISMATCH.to_owned());
    }
    if width == 0 || height == 0 {
        return Ok(Vec::new());
    }
    let mut filled: Vec<bool> = vec![false; width * height];
    if seed_x >= width || seed_y >= height || !mask[seed_y * width + seed_x] {
        return Ok(filled);
    }
    let mut stack: Vec<(usize, usize)> = Vec::with_capacity(256);
    stack.push((seed_x, seed_y));
    while let Some((sx, sy)) = stack.pop() {
        let row_off: usize = sy * width;
        if filled[row_off + sx] || !mask[row_off + sx] {
            continue;
        }
        let mut x0: usize = sx;
        while x0 > 0 && mask[row_off + x0 - 1] && !filled[row_off + x0 - 1] {
            x0 -= 1;
        }
        let mut x1: usize = sx + 1;
        while x1 < width && mask[row_off + x1] && !filled[row_off + x1] {
            x1 += 1;
        }
        filled[row_off + x0..row_off + x1].fill(true);
        let scan_lo: usize = if eight_connected {
            x0.saturating_sub(1)
        } else {
            x0
        };
        let scan_hi: usize = if eight_connected {
            (x1 + 1).min(width)
        } else {
            x1
        };
        if sy > 0 {
            push_flood_row_spans(mask, &filled, width, sy - 1, (scan_lo, scan_hi), &mut stack);
        }
        if sy + 1 < height {
            push_flood_row_spans(mask, &filled, width, sy + 1, (scan_lo, scan_hi), &mut stack);
        }
    }
    Ok(filled)
}

/// Accumulate finite samples from one slice chunk into a histogram bin slice.
///
/// # Arguments
///
/// - `&[f32]` - Input sample chunk.
/// - `&mut [u64]` - Mutable histogram bin array.
/// - `f32` - Lower histogram range bound.
/// - `f32` - Upper histogram range bound.
/// - `f64` - Precomputed `bins / (max_val - min_val)` scale factor.
fn accumulate_hist_chunk(chunk: &[f32], hist: &mut [u64], min_val: f32, max_val: f32, scale: f64) {
    let min_d: f64 = f64::from(min_val);
    let max_bin: usize = hist.len() - 1;
    for &v in chunk.iter() {
        if !v.is_finite() {
            continue;
        }
        let bin: usize = if v <= min_val {
            0
        } else if v >= max_val {
            max_bin
        } else {
            (((f64::from(v) - min_d) * scale) as usize).min(max_bin)
        };
        hist[bin] += 1;
    }
}

/// Compute a parallel thread-local histogram of finite samples over `[min_val, max_val]`.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane.
/// - `usize` - Number of histogram bins (`> 0`).
/// - `f32` - Lower bound (finite samples below clamp to bin `0`).
/// - `f32` - Upper bound (must exceed `min_val`; finite samples above clamp to `bins - 1`).
///
/// # Returns
///
/// - `Result<Vec<u64>, String>` - Histogram bin counts or parameter error.
pub(crate) fn histogram_luma_inner(
    plane: &[f32],
    bins: usize,
    min_val: f32,
    max_val: f32,
) -> Result<Vec<u64>, String> {
    if bins == 0 {
        return Err(ERROR_HISTOGRAM_BINS.to_owned());
    }
    let valid_range: bool = min_val.is_finite() && max_val.is_finite() && max_val > min_val;
    if !valid_range {
        return Err(ERROR_HISTOGRAM_RANGE.to_owned());
    }
    if plane.is_empty() {
        return Ok(vec![0; bins]);
    }
    let scale: f64 = bins as f64 / (f64::from(max_val) - f64::from(min_val));
    if plane.len() >= MATH_PAR_THRESHOLD && bins <= HIST_MAX_PAR_BINS {
        let hist: Vec<u64> = plane
            .par_chunks(HIST_PAR_CHUNK)
            .fold(
                || vec![0u64; bins],
                |mut local: Vec<u64>, chunk: &[f32]| {
                    accumulate_hist_chunk(chunk, &mut local, min_val, max_val, scale);
                    local
                },
            )
            .reduce(
                || vec![0u64; bins],
                |mut a: Vec<u64>, b: Vec<u64>| {
                    for (da, &sb) in a.iter_mut().zip(b.iter()) {
                        *da += sb;
                    }
                    a
                },
            );
        Ok(hist)
    } else {
        let mut hist: Vec<u64> = vec![0; bins];
        accumulate_hist_chunk(plane, &mut hist, min_val, max_val, scale);
        Ok(hist)
    }
}

/// Convert a finite `f32` into an order-preserving unsigned `u32` radix key without branches.
///
/// # Arguments
///
/// - `f32` - Finite IEEE-754 floating-point sample.
///
/// # Returns
///
/// - `u32` - Monotonically ordered unsigned key across all finite `f32` values.
fn f32_to_ordered_u32(v: f32) -> u32 {
    let bits: u32 = v.to_bits();
    let mask: u32 = ((bits as i32) >> 31) as u32 | 0x8000_0000;
    bits ^ mask
}

/// Convert an order-preserving `u32` radix key back to its exact `f32` value.
///
/// # Arguments
///
/// - `u32` - Monotonic radix key created by `f32_to_ordered_u32`.
///
/// # Returns
///
/// - `f32` - Restored IEEE-754 floating-point value.
fn ordered_u32_to_f32(key: u32) -> f32 {
    let bits: u32 = if (key & 0x8000_0000) != 0 {
        key ^ 0x8000_0000
    } else {
        !key
    };
    f32::from_bits(bits)
}

/// Compute exact sorted quantiles for small planes or large batch-slot fallback.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane.
/// - `&[f32]` - Requested quantiles in `[0, 1]`.
///
/// # Returns
///
/// - `Vec<f32>` - Quantile values (`0.0` when no finite samples exist).
fn quantile_plane_exact(plane: &[f32], quantiles: &[f32]) -> Vec<f32> {
    let mut keys: Vec<u32> = Vec::with_capacity(plane.len());
    for &v in plane.iter() {
        if v.is_finite() {
            keys.push(f32_to_ordered_u32(v));
        }
    }
    if keys.is_empty() {
        return vec![0.0; quantiles.len()];
    }
    keys.sort_unstable();
    let last: usize = keys.len() - 1;
    quantiles
        .iter()
        .map(|&q: &f32| {
            let safe_q: f64 = if q.is_finite() {
                f64::from(q).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let rank: f64 = safe_q * last as f64;
            let lo: usize = rank.floor() as usize;
            let hi: usize = rank.ceil() as usize;
            let frac: f64 = rank - lo as f64;
            let vlo: f64 = f64::from(ordered_u32_to_f32(keys[lo]));
            let vhi: f64 = f64::from(ordered_u32_to_f32(keys[hi]));
            (vlo + (vhi - vlo) * frac) as f32
        })
        .collect()
}

/// Locate the 11-bit top radix bucket containing `rank_idx` using prefix sums.
///
/// # Arguments
///
/// - `&[u64]` - Prefix sums of length `QUANTILE_RADIX_BINS + 1`.
/// - `&[u64]` - Per-bucket counts of length `QUANTILE_RADIX_BINS`.
/// - `u64` - Zero-based order-statistic index (`< total_finite`).
///
/// # Returns
///
/// - `usize` - Matching non-empty top bucket index.
fn find_top_radix_bucket(top_prefix: &[u64], top_counts: &[u64], rank_idx: u64) -> usize {
    let mut lo_b: usize = 0;
    let mut hi_b: usize = QUANTILE_RADIX_BINS;
    while lo_b + 1 < hi_b {
        let mid: usize = lo_b + (hi_b - lo_b) / 2;
        if top_prefix[mid] <= rank_idx {
            lo_b = mid;
        } else {
            hi_b = mid;
        }
    }
    while lo_b < QUANTILE_RADIX_BINS && top_counts[lo_b] == 0 {
        lo_b += 1;
    }
    lo_b
}

/// Refine up to `QUANTILE_MAX_BATCH_SLOTS` top-level radix buckets into flat 256-bin L1 sub-histograms in parallel.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane.
/// - `&[usize]` - Unique top-level 11-bit bucket indices to refine.
///
/// # Returns
///
/// - `Vec<RadixSubBin>` - Flattened `slots * QUANTILE_SUB_BINS` refined sub-bin array.
fn refine_radix_sub_bins(plane: &[f32], unique_tops: &[usize]) -> Vec<RadixSubBin> {
    let slots: usize = unique_tops.len();
    let total_bins: usize = slots * QUANTILE_SUB_BINS;
    let mut top_to_slot: [i16; QUANTILE_RADIX_BINS] = [-1; QUANTILE_RADIX_BINS];
    for (slot_idx, &top_b) in unique_tops.iter().enumerate() {
        top_to_slot[top_b] = slot_idx as i16;
    }
    let empty_bin: RadixSubBin = RadixSubBin {
        count: 0,
        min_key: u32::MAX,
        max_key: 0,
    };
    plane
        .par_chunks(HIST_PAR_CHUNK)
        .fold(
            || vec![empty_bin; total_bins],
            |mut local: Vec<RadixSubBin>, chunk: &[f32]| {
                for &v in chunk.iter() {
                    let bits: u32 = v.to_bits();
                    if (bits & 0x7F80_0000) == 0x7F80_0000 {
                        continue;
                    }
                    let mask: u32 = ((bits as i32) >> 31) as u32 | 0x8000_0000;
                    let key: u32 = bits ^ mask;
                    let slot: i16 = top_to_slot[(key >> 21) as usize];
                    if slot >= 0 {
                        let mid: usize = ((key >> 13) & 0xFF) as usize;
                        let sb: &mut RadixSubBin =
                            &mut local[slot as usize * QUANTILE_SUB_BINS + mid];
                        sb.count += 1;
                        if key < sb.min_key {
                            sb.min_key = key;
                        }
                        if key > sb.max_key {
                            sb.max_key = key;
                        }
                    }
                }
                local
            },
        )
        .reduce(
            || vec![empty_bin; total_bins],
            |mut a: Vec<RadixSubBin>, b: Vec<RadixSubBin>| {
                for (da, db) in a.iter_mut().zip(b.iter()) {
                    if db.count > 0 {
                        da.count += db.count;
                        if db.min_key < da.min_key {
                            da.min_key = db.min_key;
                        }
                        if db.max_key > da.max_key {
                            da.max_key = db.max_key;
                        }
                    }
                }
                a
            },
        )
}

/// Evaluate one order statistic `rank_idx` inside a refined 256-entry sub-bin slice.
///
/// # Arguments
///
/// - `&[RadixSubBin]` - Refined 256-entry sub-bin slice for the target top bucket.
/// - `u64` - Cumulative count preceding this top bucket.
/// - `u64` - Exact integer order-statistic rank index to estimate.
///
/// # Returns
///
/// - `f64` - Estimated value at `rank_idx` (exact at sub-bin endpoints and on constants).
fn eval_sub_bin_rank(bins: &[RadixSubBin], base_cum: u64, rank_idx: u64) -> f64 {
    let mut cum: u64 = base_cum;
    for sb in bins.iter() {
        if sb.count == 0 {
            continue;
        }
        let next_cum: u64 = cum + sb.count;
        if next_cum > rank_idx {
            let lo_f: f64 = f64::from(ordered_u32_to_f32(sb.min_key));
            let hi_f: f64 = f64::from(ordered_u32_to_f32(sb.max_key));
            let frac: f64 = if sb.count <= 1 {
                0.0
            } else {
                ((rank_idx - cum) as f64 / (sb.count - 1) as f64).clamp(0.0, 1.0)
            };
            return lo_f + (hi_f - lo_f) * frac;
        }
        cum = next_cum;
    }
    0.0
}

/// Compute fast parallel quantiles over any finite `f32` dynamic range via 2-pass L1-resident IEEE-754 radix histograms.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane (non-finite samples ignored).
/// - `&[f32]` - Requested quantiles in `[0, 1]`.
///
/// # Returns
///
/// - `Vec<f32>` - Quantile values (`0.0` when `plane` contains no finite samples).
pub(crate) fn quantile_plane_fast_inner(plane: &[f32], quantiles: &[f32]) -> Vec<f32> {
    if quantiles.is_empty() {
        return Vec::new();
    }
    if plane.len() <= QUANTILE_EXACT_THRESHOLD {
        return quantile_plane_exact(plane, quantiles);
    }
    let top_counts: Vec<u64> = plane
        .par_chunks(HIST_PAR_CHUNK)
        .fold(
            || vec![0u64; QUANTILE_RADIX_BINS],
            |mut local: Vec<u64>, chunk: &[f32]| {
                for &v in chunk.iter() {
                    let bits: u32 = v.to_bits();
                    if (bits & 0x7F80_0000) != 0x7F80_0000 {
                        let mask: u32 = ((bits as i32) >> 31) as u32 | 0x8000_0000;
                        let key: u32 = bits ^ mask;
                        local[(key >> 21) as usize] += 1;
                    }
                }
                local
            },
        )
        .reduce(
            || vec![0u64; QUANTILE_RADIX_BINS],
            |mut a: Vec<u64>, b: Vec<u64>| {
                for (da, &sb) in a.iter_mut().zip(b.iter()) {
                    *da += sb;
                }
                a
            },
        );
    let total_finite: u64 = top_counts.iter().sum();
    if total_finite == 0 {
        return vec![0.0; quantiles.len()];
    }
    let mut top_prefix: Vec<u64> = Vec::with_capacity(QUANTILE_RADIX_BINS + 1);
    let mut running: u64 = 0;
    top_prefix.push(0);
    for &c in top_counts.iter() {
        running += c;
        top_prefix.push(running);
    }
    let mut targets: Vec<(f64, u64, u64, usize, usize)> = Vec::with_capacity(quantiles.len());
    let mut unique_tops: Vec<usize> = Vec::new();
    let last_rank: f64 = (total_finite - 1) as f64;
    for &q in quantiles.iter() {
        let safe_q: f64 = if q.is_finite() {
            f64::from(q).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let rank: f64 = safe_q * last_rank;
        let r_lo: u64 = (rank.floor() as u64).min(total_finite - 1);
        let r_hi: u64 = (rank.ceil() as u64).min(total_finite - 1);
        let b_lo: usize = find_top_radix_bucket(&top_prefix, &top_counts, r_lo);
        let b_hi: usize = if r_hi == r_lo {
            b_lo
        } else {
            find_top_radix_bucket(&top_prefix, &top_counts, r_hi)
        };
        if !unique_tops.contains(&b_lo) {
            unique_tops.push(b_lo);
        }
        if !unique_tops.contains(&b_hi) {
            unique_tops.push(b_hi);
        }
        targets.push((rank, r_lo, r_hi, b_lo, b_hi));
    }
    if unique_tops.len() > QUANTILE_MAX_BATCH_SLOTS {
        return quantile_plane_exact(plane, quantiles);
    }
    let sub_hists: Vec<RadixSubBin> = refine_radix_sub_bins(plane, &unique_tops);
    let mut out: Vec<f32> = Vec::with_capacity(quantiles.len());
    for (rank, r_lo, r_hi, b_lo, b_hi) in targets {
        let slot_lo: usize = unique_tops
            .iter()
            .position(|&b: &usize| b == b_lo)
            .unwrap_or(0);
        let bins_lo: &[RadixSubBin] =
            &sub_hists[slot_lo * QUANTILE_SUB_BINS..(slot_lo + 1) * QUANTILE_SUB_BINS];
        let v_lo: f64 = eval_sub_bin_rank(bins_lo, top_prefix[b_lo], r_lo);
        let chosen: f64 = if r_hi == r_lo {
            v_lo
        } else {
            let slot_hi: usize = unique_tops
                .iter()
                .position(|&b: &usize| b == b_hi)
                .unwrap_or(slot_lo);
            let bins_hi: &[RadixSubBin] =
                &sub_hists[slot_hi * QUANTILE_SUB_BINS..(slot_hi + 1) * QUANTILE_SUB_BINS];
            let v_hi: f64 = eval_sub_bin_rank(bins_hi, top_prefix[b_hi], r_hi);
            let frac: f64 = rank - r_lo as f64;
            v_lo + (v_hi - v_lo) * frac
        };
        out.push(chosen as f32);
    }
    out
}

/// Sanitize one scalar value to finite `f32` (`NaN`/`±Inf` -> `0.0`).
///
/// # Arguments
///
/// - `f32` - Raw scalar input.
///
/// # Returns
///
/// - `f32` - Finite scalar sample.
fn sanitize_finite_f32(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

/// Clamp an `f64` sum into the finite `f32` range (`[-f32::MAX, f32::MAX]`, non-finite -> `0.0`).
///
/// # Arguments
///
/// - `f64` - Intermediate `f64` value.
///
/// # Returns
///
/// - `f32` - Saturated finite `f32` result.
fn saturate_f64_to_f32(v: f64) -> f32 {
    if v.is_finite() {
        let lim: f64 = f64::from(f32::MAX);
        v.clamp(-lim, lim) as f32
    } else {
        0.0
    }
}

/// Horizontally decimate one row with the overflow-safe 5-tap Burt-Adelson kernel `[1, 4, 6, 4, 1] / 16`.
///
/// # Arguments
///
/// - `&[f32]` - Source row of length `sw`.
/// - `&mut [f32]` - Decimated row of length `dw = sw.div_ceil(2)`.
fn pyr_down_row_5tap(src: &[f32], dst: &mut [f32]) {
    let sw: usize = src.len();
    let dw: usize = dst.len();
    if sw == 1 {
        dst[0] = src[0];
        return;
    }
    let last: isize = (sw - 1) as isize;
    let c0: f32 = src[0];
    let c1: f32 = src[1.min(sw - 1)];
    let c2: f32 = src[2.min(sw - 1)];
    dst[0] = 0.0625 * c0 + 0.25 * c0 + 0.375 * c0 + 0.25 * c1 + 0.0625 * c2;
    if dw > 2 {
        for (dx, slot) in dst[1..dw - 1].iter_mut().enumerate() {
            let sx: usize = (dx + 1) * 2;
            *slot = 0.0625 * src[sx - 2]
                + 0.25 * src[sx - 1]
                + 0.375 * src[sx]
                + 0.25 * src[sx + 1]
                + 0.0625 * src[sx + 2];
        }
    }
    if dw > 1 {
        let sx: isize = ((dw - 1) * 2) as isize;
        let p0: f32 = src[(sx - 2).clamp(0, last) as usize];
        let p1: f32 = src[(sx - 1).clamp(0, last) as usize];
        let p2: f32 = src[sx.clamp(0, last) as usize];
        let p3: f32 = src[(sx + 1).clamp(0, last) as usize];
        let p4: f32 = src[(sx + 2).clamp(0, last) as usize];
        dst[dw - 1] = 0.0625 * p0 + 0.25 * p1 + 0.375 * p2 + 0.25 * p3 + 0.0625 * p4;
    }
}

/// Fused L2-resident horizontal+vertical Burt-Adelson 2x downsample for one strip of output rows.
///
/// # Arguments
///
/// - `&[f32]` - Full fine-level plane (`sw * sh`).
/// - `&mut [f32]` - Destination coarse strip (`strip_rows * dw`).
/// - `(usize, usize, usize, usize)` - Tuple `(sw, sh, dw, dy0)`.
fn pyr_down_strip(src: &[f32], dst_strip: &mut [f32], meta: (usize, usize, usize, usize)) {
    let (sw, sh, dw, dy0): (usize, usize, usize, usize) = meta;
    let strip_rows: usize = dst_strip.len() / dw;
    let sy0: usize = (dy0 * 2).saturating_sub(2);
    let sy1: usize = ((dy0 + strip_rows - 1) * 2 + 2).min(sh - 1);
    let src_rows: usize = sy1 - sy0 + 1;
    let mut tmp: Vec<f32> = vec![0.0; src_rows * dw];
    for local_sy in 0..src_rows {
        let sy: usize = sy0 + local_sy;
        pyr_down_row_5tap(
            &src[sy * sw..(sy + 1) * sw],
            &mut tmp[local_sy * dw..(local_sy + 1) * dw],
        );
    }
    let sh_last: isize = (sh - 1) as isize;
    for (local_dy, dst_row) in dst_strip.chunks_exact_mut(dw).enumerate() {
        let cy: isize = ((dy0 + local_dy) * 2) as isize;
        let r0_i: usize = (cy - 2).clamp(0, sh_last) as usize - sy0;
        let r1_i: usize = (cy - 1).clamp(0, sh_last) as usize - sy0;
        let r2_i: usize = cy.clamp(0, sh_last) as usize - sy0;
        let r3_i: usize = (cy + 1).clamp(0, sh_last) as usize - sy0;
        let r4_i: usize = (cy + 2).clamp(0, sh_last) as usize - sy0;
        let r0: &[f32] = &tmp[r0_i * dw..(r0_i + 1) * dw];
        let r1: &[f32] = &tmp[r1_i * dw..(r1_i + 1) * dw];
        let r2: &[f32] = &tmp[r2_i * dw..(r2_i + 1) * dw];
        let r3: &[f32] = &tmp[r3_i * dw..(r3_i + 1) * dw];
        let r4: &[f32] = &tmp[r4_i * dw..(r4_i + 1) * dw];
        let (d_chunks, d_rem): (&mut [[f32; 8]], &mut [f32]) = dst_row.as_chunks_mut::<8>();
        for (ci, out8) in d_chunks.iter_mut().enumerate() {
            let base: usize = ci * 8;
            for (lane, slot) in out8.iter_mut().enumerate() {
                let idx: usize = base + lane;
                *slot = 0.0625 * r0[idx]
                    + 0.25 * r1[idx]
                    + 0.375 * r2[idx]
                    + 0.25 * r3[idx]
                    + 0.0625 * r4[idx];
            }
        }
        let rem_base: usize = d_chunks.len() * 8;
        for (off, slot) in d_rem.iter_mut().enumerate() {
            let idx: usize = rem_base + off;
            *slot = 0.0625 * r0[idx]
                + 0.25 * r1[idx]
                + 0.375 * r2[idx]
                + 0.25 * r3[idx]
                + 0.0625 * r4[idx];
        }
    }
}

/// Downsample a sanitized scalar plane by 2x using fused L2-strip 5-tap Burt-Adelson filtering.
///
/// # Arguments
///
/// - `&[f32]` - Input plane (`sw * sh`).
/// - `usize` - Input width.
/// - `usize` - Input height.
///
/// # Returns
///
/// - `(Vec<f32>, usize, usize)` - Downsampled plane and `(dw, dh)` dimensions.
fn pyr_down_plane(src: &[f32], sw: usize, sh: usize) -> (Vec<f32>, usize, usize) {
    let dw: usize = sw.div_ceil(2);
    let dh: usize = sh.div_ceil(2);
    let mut dst: Vec<f32> = vec![0.0; dw * dh];
    let strip_elems: usize = PYR_STRIP_ROWS * dw;
    if sw * sh >= MATH_PAR_THRESHOLD {
        dst.par_chunks_mut(strip_elems)
            .enumerate()
            .for_each(|(si, strip): (usize, &mut [f32])| {
                pyr_down_strip(src, strip, (sw, sh, dw, si * PYR_STRIP_ROWS));
            });
    } else {
        dst.chunks_mut(strip_elems)
            .enumerate()
            .for_each(|(si, strip): (usize, &mut [f32])| {
                pyr_down_strip(src, strip, (sw, sh, dw, si * PYR_STRIP_ROWS));
            });
    }
    (dst, dw, dh)
}

/// Horizontally expand one coarse row into `dw` samples with constant-preserving `[1/8, 6/8, 1/8]` / `[1/2, 1/2]` weights.
///
/// # Arguments
///
/// - `&[f32]` - Coarse row of length `cw`.
/// - `&mut [f32]` - Expanded row of length `dw`.
fn pyr_up_row_5tap(src: &[f32], dst: &mut [f32]) {
    let cw: usize = src.len();
    if cw == 1 {
        dst.fill(src[0]);
        return;
    }
    let last_c: usize = cw - 1;
    for (dx, slot) in dst.iter_mut().enumerate() {
        let cx: usize = (dx / 2).min(last_c);
        if dx.is_multiple_of(2) {
            let lm: f32 = src[cx.saturating_sub(1)];
            let c0: f32 = src[cx];
            let rp: f32 = src[(cx + 1).min(last_c)];
            *slot = 0.125 * lm + 0.75 * c0 + 0.125 * rp;
        } else {
            let c0: f32 = src[cx];
            let rp: f32 = src[(cx + 1).min(last_c)];
            *slot = 0.5 * c0 + 0.5 * rp;
        }
    }
}

/// Fused L2-resident horizontal+vertical 2x upsample for one strip of fine output rows.
///
/// # Arguments
///
/// - `&[f32]` - Coarse plane (`cw * ch`).
/// - `&mut [f32]` - Destination fine strip (`strip_rows * dw`).
/// - `(usize, usize, usize, usize)` - Tuple `(cw, ch, dw, dy0)`.
fn pyr_up_strip(coarse: &[f32], dst_strip: &mut [f32], meta: (usize, usize, usize, usize)) {
    let (cw, ch, dw, dy0): (usize, usize, usize, usize) = meta;
    let strip_rows: usize = dst_strip.len() / dw;
    let cy0: usize = (dy0 / 2).saturating_sub(1);
    let cy1: usize = ((dy0 + strip_rows - 1) / 2 + 1).min(ch - 1);
    let c_rows: usize = cy1 - cy0 + 1;
    let mut tmp: Vec<f32> = vec![0.0; c_rows * dw];
    for local_cy in 0..c_rows {
        let cy: usize = cy0 + local_cy;
        pyr_up_row_5tap(
            &coarse[cy * cw..(cy + 1) * cw],
            &mut tmp[local_cy * dw..(local_cy + 1) * dw],
        );
    }
    let last_c: usize = ch - 1;
    for (local_dy, dst_row) in dst_strip.chunks_exact_mut(dw).enumerate() {
        let dy: usize = dy0 + local_dy;
        let cy: usize = (dy / 2).min(last_c);
        if dy.is_multiple_of(2) {
            let r0_i: usize = cy.saturating_sub(1) - cy0;
            let r1_i: usize = cy - cy0;
            let r2_i: usize = (cy + 1).min(last_c) - cy0;
            let r0: &[f32] = &tmp[r0_i * dw..(r0_i + 1) * dw];
            let r1: &[f32] = &tmp[r1_i * dw..(r1_i + 1) * dw];
            let r2: &[f32] = &tmp[r2_i * dw..(r2_i + 1) * dw];
            let (d_chunks, d_rem): (&mut [[f32; 8]], &mut [f32]) = dst_row.as_chunks_mut::<8>();
            for (ci, out8) in d_chunks.iter_mut().enumerate() {
                let base: usize = ci * 8;
                for (lane, slot) in out8.iter_mut().enumerate() {
                    let idx: usize = base + lane;
                    *slot = 0.125 * r0[idx] + 0.75 * r1[idx] + 0.125 * r2[idx];
                }
            }
            let rem_base: usize = d_chunks.len() * 8;
            for (off, slot) in d_rem.iter_mut().enumerate() {
                let idx: usize = rem_base + off;
                *slot = 0.125 * r0[idx] + 0.75 * r1[idx] + 0.125 * r2[idx];
            }
        } else {
            let r0_i: usize = cy - cy0;
            let r1_i: usize = (cy + 1).min(last_c) - cy0;
            let r0: &[f32] = &tmp[r0_i * dw..(r0_i + 1) * dw];
            let r1: &[f32] = &tmp[r1_i * dw..(r1_i + 1) * dw];
            let (d_chunks, d_rem): (&mut [[f32; 8]], &mut [f32]) = dst_row.as_chunks_mut::<8>();
            for (ci, out8) in d_chunks.iter_mut().enumerate() {
                let base: usize = ci * 8;
                for (lane, slot) in out8.iter_mut().enumerate() {
                    let idx: usize = base + lane;
                    *slot = 0.5 * r0[idx] + 0.5 * r1[idx];
                }
            }
            let rem_base: usize = d_chunks.len() * 8;
            for (off, slot) in d_rem.iter_mut().enumerate() {
                let idx: usize = rem_base + off;
                *slot = 0.5 * r0[idx] + 0.5 * r1[idx];
            }
        }
    }
}

/// Upsample a coarse pyramid level `(cw, ch)` to target fine dimensions `(dw, dh)`.
///
/// # Arguments
///
/// - `&[f32]` - Coarse plane (`cw * ch`).
/// - `usize` - Coarse width.
/// - `usize` - Coarse height.
/// - `usize` - Destination fine width.
/// - `usize` - Destination fine height.
///
/// # Returns
///
/// - `Vec<f32>` - Upsampled fine plane of length `dw * dh`.
fn pyr_up_plane(coarse: &[f32], cw: usize, ch: usize, dw: usize, dh: usize) -> Vec<f32> {
    let mut dst: Vec<f32> = vec![0.0; dw * dh];
    let strip_elems: usize = PYR_STRIP_ROWS * dw;
    if dw * dh >= MATH_PAR_THRESHOLD {
        dst.par_chunks_mut(strip_elems)
            .enumerate()
            .for_each(|(si, strip): (usize, &mut [f32])| {
                pyr_up_strip(coarse, strip, (cw, ch, dw, si * PYR_STRIP_ROWS));
            });
    } else {
        dst.chunks_mut(strip_elems)
            .enumerate()
            .for_each(|(si, strip): (usize, &mut [f32])| {
                pyr_up_strip(coarse, strip, (cw, ch, dw, si * PYR_STRIP_ROWS));
            });
    }
    dst
}

/// Build a multi-scale Gaussian pyramid of up to `levels` planes starting from sanitized level 0.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane (`width * height`).
/// - `usize` - Plane width.
/// - `usize` - Plane height.
/// - `usize` - Maximum number of pyramid levels.
///
/// # Returns
///
/// - `Result<Vec<(Vec<f32>, usize, usize)>, String>` - Gaussian pyramid levels `(plane, w, h)` or error.
pub(crate) fn build_gaussian_pyramid_inner(
    plane: &[f32],
    width: usize,
    height: usize,
    levels: usize,
) -> Result<Vec<(Vec<f32>, usize, usize)>, String> {
    if width.checked_mul(height) != Some(plane.len()) {
        return Err(ERROR_PLANE_MISMATCH.to_owned());
    }
    if width == 0 || height == 0 || levels == 0 {
        return Ok(Vec::new());
    }
    let mut pyr: Vec<(Vec<f32>, usize, usize)> = Vec::with_capacity(levels);
    let level0: Vec<f32> = if plane.len() >= MATH_PAR_THRESHOLD {
        let mut out: Vec<f32> = vec![0.0; plane.len()];
        out.par_chunks_mut(SWIZZLE_PAR_CHUNK)
            .zip(plane.par_chunks(SWIZZLE_PAR_CHUNK))
            .for_each(|(dst, src): (&mut [f32], &[f32])| {
                for (d, &s) in dst.iter_mut().zip(src.iter()) {
                    *d = sanitize_finite_f32(s);
                }
            });
        out
    } else {
        plane
            .iter()
            .map(|&v: &f32| sanitize_finite_f32(v))
            .collect()
    };
    pyr.push((level0, width, height));
    while pyr.len() < levels {
        let (prev_buf, prev_w, prev_h): &(Vec<f32>, usize, usize) = &pyr[pyr.len() - 1];
        if *prev_w <= 1 && *prev_h <= 1 {
            break;
        }
        let next: (Vec<f32>, usize, usize) = pyr_down_plane(prev_buf, *prev_w, *prev_h);
        pyr.push(next);
    }
    Ok(pyr)
}

/// Build an exact-reconstruction Laplacian pyramid (`L_k = G_k - up(G_{k+1})`, `L_{last} = G_{last}`).
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane (`width * height`).
/// - `usize` - Plane width.
/// - `usize` - Plane height.
/// - `usize` - Maximum number of pyramid levels.
///
/// # Returns
///
/// - `Result<Vec<(Vec<f32>, usize, usize)>, String>` - Laplacian pyramid levels or error.
pub(crate) fn build_laplacian_pyramid_inner(
    plane: &[f32],
    width: usize,
    height: usize,
    levels: usize,
) -> Result<Vec<(Vec<f32>, usize, usize)>, String> {
    let mut pyr: Vec<(Vec<f32>, usize, usize)> =
        build_gaussian_pyramid_inner(plane, width, height, levels)?;
    if pyr.len() <= 1 {
        return Ok(pyr);
    }
    for k in 0..(pyr.len() - 1) {
        let (cw, ch): (usize, usize) = (pyr[k + 1].1, pyr[k + 1].2);
        let (fw, fh): (usize, usize) = (pyr[k].1, pyr[k].2);
        let up: Vec<f32> = pyr_up_plane(&pyr[k + 1].0, cw, ch, fw, fh);
        let fine: &mut [f32] = &mut pyr[k].0;
        if fine.len() >= MATH_PAR_THRESHOLD {
            fine.par_chunks_mut(SWIZZLE_PAR_CHUNK)
                .zip(up.par_chunks(SWIZZLE_PAR_CHUNK))
                .for_each(|(fc, uc): (&mut [f32], &[f32])| {
                    for (f, &u) in fc.iter_mut().zip(uc.iter()) {
                        *f = saturate_f64_to_f32(f64::from(*f) - f64::from(u));
                    }
                });
        } else {
            for (f, &u) in fine.iter_mut().zip(up.iter()) {
                *f = saturate_f64_to_f32(f64::from(*f) - f64::from(u));
            }
        }
    }
    Ok(pyr)
}

/// Reconstruct a fine scalar plane from a Laplacian pyramid bottom-up.
///
/// # Arguments
///
/// - `&[(Vec<f32>, usize, usize)]` - Laplacian pyramid levels ordered fine-to-coarse.
///
/// # Returns
///
/// - `Result<(Vec<f32>, usize, usize), String>` - Reconstructed plane `(plane, width, height)` or validation error.
pub(crate) fn reconstruct_laplacian_pyramid_inner(
    pyramid: &[(Vec<f32>, usize, usize)],
) -> Result<(Vec<f32>, usize, usize), String> {
    if pyramid.is_empty() {
        return Ok((Vec::new(), 0, 0));
    }
    for (idx, (buf, w, h)) in pyramid.iter().enumerate() {
        if *w == 0 || *h == 0 || w.checked_mul(*h) != Some(buf.len()) {
            return Err(ERROR_PYRAMID_INVALID.to_owned());
        }
        if idx > 0 {
            let (_, pw, ph): &(Vec<f32>, usize, usize) = &pyramid[idx - 1];
            if *w != pw.div_ceil(2) || *h != ph.div_ceil(2) {
                return Err(ERROR_PYRAMID_INVALID.to_owned());
            }
        }
    }
    let last: &(Vec<f32>, usize, usize) = &pyramid[pyramid.len() - 1];
    let mut cur: Vec<f32> = last
        .0
        .iter()
        .map(|&v: &f32| sanitize_finite_f32(v))
        .collect();
    let mut cw: usize = last.1;
    let mut ch: usize = last.2;
    for k in (0..pyramid.len() - 1).rev() {
        let (lap, fw, fh): &(Vec<f32>, usize, usize) = &pyramid[k];
        let mut up: Vec<f32> = pyr_up_plane(&cur, cw, ch, *fw, *fh);
        if up.len() >= MATH_PAR_THRESHOLD {
            up.par_chunks_mut(SWIZZLE_PAR_CHUNK)
                .zip(lap.par_chunks(SWIZZLE_PAR_CHUNK))
                .for_each(|(uc, lc): (&mut [f32], &[f32])| {
                    for (u, &l) in uc.iter_mut().zip(lc.iter()) {
                        *u = saturate_f64_to_f32(f64::from(*u) + f64::from(sanitize_finite_f32(l)));
                    }
                });
        } else {
            for (u, &l) in up.iter_mut().zip(lap.iter()) {
                *u = saturate_f64_to_f32(f64::from(*u) + f64::from(sanitize_finite_f32(l)));
            }
        }
        cur = up;
        cw = *fw;
        ch = *fh;
    }
    Ok((cur, cw, ch))
}

/// Blend two same-size RGBA32F images seamlessly across `levels` Laplacian pyramid bands with HDR overshoot clamping.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Base image selected where `mask == 0.0`.
/// - `&Rgba32FImage` - Blend image selected where `mask == 1.0`.
/// - `&[f32]` - Row-major blend weight mask in `[0, 1]` (`len == width * height`).
/// - `usize` - Number of pyramid bands (`0` clamped to `1`).
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Seamlessly blended RGBA32F image or dimension error.
pub(crate) fn multiband_blend_rgba_inner(
    img_a: &Rgba32FImage,
    img_b: &Rgba32FImage,
    mask: &[f32],
    levels: usize,
) -> Result<Rgba32FImage, String> {
    let (w_u, h_u): (u32, u32) = img_a.dimensions();
    if w_u == 0 || h_u == 0 || img_b.dimensions() != (w_u, h_u) {
        return Err(ERROR_IMAGE_DIM_MISMATCH.to_owned());
    }
    let width: usize = w_u as usize;
    let height: usize = h_u as usize;
    let n: usize = width * height;
    if mask.len() != n {
        return Err(ERROR_PLANE_MISMATCH.to_owned());
    }
    let eff_levels: usize = levels.max(1);
    let safe_mask: Vec<f32> = mask
        .iter()
        .map(|&m: &f32| {
            if m.is_finite() {
                m.clamp(0.0, 1.0)
            } else {
                0.0
            }
        })
        .collect();
    let mask_pyr: Vec<(Vec<f32>, usize, usize)> =
        build_gaussian_pyramid_inner(&safe_mask, width, height, eff_levels)?;
    let raw_a: &[f32] = img_a.as_raw();
    let raw_b: &[f32] = img_b.as_raw();
    let mut out_raw: Vec<f32> = vec![0.0; n * 4];
    for ch in 0..4 {
        let mut plane_a: Vec<f32> = vec![0.0; n];
        let mut plane_b: Vec<f32> = vec![0.0; n];
        let mut lo_v: f32 = f32::INFINITY;
        let mut hi_v: f32 = f32::NEG_INFINITY;
        for i in 0..n {
            let va: f32 = sanitize_finite_f32(raw_a[i * 4 + ch]);
            let vb: f32 = sanitize_finite_f32(raw_b[i * 4 + ch]);
            let sa: f32 = if ch == 3 { va.clamp(0.0, 1.0) } else { va };
            let sb: f32 = if ch == 3 { vb.clamp(0.0, 1.0) } else { vb };
            plane_a[i] = sa;
            plane_b[i] = sb;
            lo_v = lo_v.min(sa).min(sb);
            hi_v = hi_v.max(sa).max(sb);
        }
        if !lo_v.is_finite() || !hi_v.is_finite() {
            lo_v = 0.0;
            hi_v = 0.0;
        }
        let mut lap_a: Vec<(Vec<f32>, usize, usize)> =
            build_laplacian_pyramid_inner(&plane_a, width, height, eff_levels)?;
        let lap_b: Vec<(Vec<f32>, usize, usize)> =
            build_laplacian_pyramid_inner(&plane_b, width, height, eff_levels)?;
        for ((la, lb), gm) in lap_a.iter_mut().zip(lap_b.iter()).zip(mask_pyr.iter()) {
            for ((a_v, &b_v), &m_v) in la.0.iter_mut().zip(lb.0.iter()).zip(gm.0.iter()) {
                let mw: f64 = f64::from(m_v).clamp(0.0, 1.0);
                *a_v = saturate_f64_to_f32(f64::from(*a_v) * (1.0 - mw) + f64::from(b_v) * mw);
            }
        }
        let (rec, _, _): (Vec<f32>, usize, usize) = reconstruct_laplacian_pyramid_inner(&lap_a)?;
        for (i, &val) in rec.iter().enumerate() {
            let clamped: f32 = if ch == 3 {
                val.clamp(0.0, 1.0)
            } else {
                val.clamp(lo_v, hi_v)
            };
            out_raw[i * 4 + ch] = clamped;
        }
    }
    Rgba32FImage::from_raw(w_u, h_u, out_raw).ok_or_else(|| ERROR_IMAGE_DIM_MISMATCH.to_owned())
}

/// Run one O(1) clamp-to-edge sliding horizontal mean box pass across a single 5-channel `f64` row.
///
/// # Arguments
///
/// - `&[[f64; 5]]` - Input 5-channel row.
/// - `&mut [[f64; 5]]` - Output 5-channel row.
/// - `usize` - Non-negative box half-width.
fn box_row_5ch_f64(src: &[[f64; 5]], dst: &mut [[f64; 5]], radius: usize) {
    let n: usize = src.len();
    if radius == 0 || n <= 1 {
        dst.copy_from_slice(src);
        return;
    }
    let inv_w: f64 = 1.0 / (2.0 * radius as f64 + 1.0);
    let first: [f64; 5] = src[0];
    let last: [f64; 5] = src[n - 1];
    let r_f: f64 = radius as f64 + 1.0;
    let mut acc: [f64; 5] = [
        r_f * first[0],
        r_f * first[1],
        r_f * first[2],
        r_f * first[3],
        r_f * first[4],
    ];
    let direct_end: usize = radius.min(n - 1);
    for v in &src[1..=direct_end] {
        for c in 0..5 {
            acc[c] += v[c];
        }
    }
    if radius > n - 1 {
        let extra: f64 = (radius - (n - 1)) as f64;
        for c in 0..5 {
            acc[c] += extra * last[c];
        }
    }
    if radius < n / 2 && n > 2 * radius + 1 {
        for (x, d) in dst[..radius].iter_mut().enumerate() {
            let add_v: [f64; 5] = src[x + radius + 1];
            for c in 0..5 {
                d[c] = acc[c] * inv_w;
                acc[c] += add_v[c] - first[c];
            }
        }
        let mid_end: usize = n - 1 - radius;
        for (off, d) in dst[radius..mid_end].iter_mut().enumerate() {
            let x: usize = radius + off;
            let add_v: [f64; 5] = src[x + radius + 1];
            let sub_v: [f64; 5] = src[x - radius];
            for c in 0..5 {
                d[c] = acc[c] * inv_w;
                acc[c] += add_v[c] - sub_v[c];
            }
        }
        for (off, d) in dst[mid_end..n].iter_mut().enumerate() {
            let x: usize = mid_end + off;
            for c in 0..5 {
                d[c] = acc[c] * inv_w;
            }
            if x + 1 < n {
                let sub_v: [f64; 5] = src[x - radius];
                for c in 0..5 {
                    acc[c] += last[c] - sub_v[c];
                }
            }
        }
    } else {
        for (x, d) in dst.iter_mut().enumerate().take(n) {
            for c in 0..5 {
                d[c] = acc[c] * inv_w;
            }
            if x + 1 < n {
                let drop_v: [f64; 5] = src[x.saturating_sub(radius)];
                let add_v: [f64; 5] = src[x.saturating_add(radius).saturating_add(1).min(n - 1)];
                for c in 0..5 {
                    acc[c] += add_v[c] - drop_v[c];
                }
            }
        }
    }
}

/// Stream vertical O(1) sliding mean box pass for one 5-channel `f64` plane over one row band.
///
/// # Arguments
///
/// - `&[[f64; 5]]` - Horizontally smoothed 5-channel plane.
/// - `&mut [[f64; 5]]` - Output 5-channel band slice.
/// - `(usize, usize, usize, usize)` - Tuple `(width, height, y0, radius)`.
fn box_vertical_5ch_f64_band(
    horiz: &[[f64; 5]],
    out_band: &mut [[f64; 5]],
    meta: (usize, usize, usize, usize),
) {
    let (width, height, y0, radius): (usize, usize, usize, usize) = meta;
    let band_rows: usize = out_band.len() / width;
    if band_rows == 0 {
        return;
    }
    let inv_w: f64 = 1.0 / (2.0 * radius as f64 + 1.0);
    let mut acc: Vec<[f64; 5]> = vec![[0.0; 5]; width];
    let y0_i: isize = y0 as isize;
    let r_i: isize = radius as isize;
    let h_last: isize = (height - 1) as isize;
    let left_pad: f64 = (r_i - y0_i).max(0) as f64;
    let right_pad: f64 = (y0_i + r_i - h_last).max(0) as f64;
    let lo: usize = (y0_i - r_i).clamp(0, h_last) as usize;
    let hi: usize = (y0_i + r_i).clamp(0, h_last) as usize;
    if left_pad > 0.0 {
        for (a, top) in acc.iter_mut().zip(horiz[..width].iter()) {
            for c in 0..5 {
                a[c] += left_pad * top[c];
            }
        }
    }
    for ry in lo..=hi {
        let off: usize = ry * width;
        for (a, val) in acc.iter_mut().zip(horiz[off..off + width].iter()) {
            for c in 0..5 {
                a[c] += val[c];
            }
        }
    }
    if right_pad > 0.0 {
        let bot_off: usize = (height - 1) * width;
        for (a, bot) in acc.iter_mut().zip(horiz[bot_off..bot_off + width].iter()) {
            for c in 0..5 {
                a[c] += right_pad * bot[c];
            }
        }
    }
    for (local_y, dst_row) in out_band.chunks_exact_mut(width).enumerate() {
        let y: usize = y0 + local_y;
        if local_y + 1 < band_rows {
            let sub_off: usize = y.saturating_sub(radius) * width;
            let add_off: usize = y.saturating_add(radius).saturating_add(1).min(height - 1) * width;
            let sub_r: &[[f64; 5]] = &horiz[sub_off..sub_off + width];
            let add_r: &[[f64; 5]] = &horiz[add_off..add_off + width];
            for (((dst, a), s), ad) in dst_row
                .iter_mut()
                .zip(acc.iter_mut())
                .zip(sub_r.iter())
                .zip(add_r.iter())
            {
                for c in 0..5 {
                    dst[c] = a[c] * inv_w;
                    a[c] += ad[c] - s[c];
                }
            }
        } else {
            for (dst, a) in dst_row.iter_mut().zip(acc.iter()) {
                for c in 0..5 {
                    dst[c] = a[c] * inv_w;
                }
            }
        }
    }
}

/// Apply a fused 5-channel O(1) separable 2D clamp-to-edge box mean filter to `[f64; 5]` data.
///
/// # Arguments
///
/// - `&[[f64; 5]]` - Input 5-channel plane (`width * height`).
/// - `&mut [[f64; 5]]` - Scratch buffer (`width * height`).
/// - `&mut [[f64; 5]]` - Output 5-channel plane (`width * height`).
/// - `(usize, usize, usize)` - Tuple `(width, height, radius)`.
fn box_smooth_5ch_f64(
    src: &[[f64; 5]],
    horiz: &mut [[f64; 5]],
    out: &mut [[f64; 5]],
    meta: (usize, usize, usize),
) {
    let (width, height, radius): (usize, usize, usize) = meta;
    if radius == 0 || width == 0 || height == 0 {
        out.copy_from_slice(src);
        return;
    }
    let n: usize = width * height;
    if n >= MATH_PAR_THRESHOLD {
        horiz
            .par_chunks_mut(width)
            .zip(src.par_chunks(width))
            .for_each(|(d, s): (&mut [[f64; 5]], &[[f64; 5]])| {
                box_row_5ch_f64(s, d, radius);
            });
    } else {
        for (d, s) in horiz.chunks_mut(width).zip(src.chunks(width)) {
            box_row_5ch_f64(s, d, radius);
        }
    }
    if height == 1 {
        out.copy_from_slice(horiz);
        return;
    }
    let band_rows: usize = height
        .div_ceil(16)
        .max(radius.saturating_mul(2))
        .max(1)
        .min(height);
    let band_elems: usize = band_rows * width;
    if n >= MATH_PAR_THRESHOLD && band_rows < height {
        out.par_chunks_mut(band_elems).enumerate().for_each(
            |(bi, ob): (usize, &mut [[f64; 5]])| {
                box_vertical_5ch_f64_band(horiz, ob, (width, height, bi * band_rows, radius));
            },
        );
    } else {
        box_vertical_5ch_f64_band(horiz, out, (width, height, 0, radius));
    }
}

/// Sample a scalar `f32` plane and exact analytical gradient `(val, gx, gy)` via clamp-to-edge Catmull-Rom bicubic interpolation.
///
/// # Arguments
///
/// - `&[f32]` - Row-major scalar plane (`width * height`).
/// - `usize` - Plane width.
/// - `usize` - Plane height.
/// - `f64` - Continuous X coordinate.
/// - `f64` - Continuous Y coordinate.
///
/// # Returns
///
/// - `(f64, f64, f64)` - Tuple `(value, d_dx, d_dy)`.
fn sample_plane_bicubic_val_grad_f64(
    plane: &[f32],
    width: usize,
    height: usize,
    x: f64,
    y: f64,
) -> (f64, f64, f64) {
    let w_last: isize = (width - 1) as isize;
    let h_last: isize = (height - 1) as isize;
    let max_x: f64 = w_last as f64;
    let max_y: f64 = h_last as f64;
    let in_x: bool = (0.0..=max_x).contains(&x);
    let in_y: bool = (0.0..=max_y).contains(&y);
    let cx: f64 = x.clamp(0.0, max_x);
    let cy: f64 = y.clamp(0.0, max_y);
    let ix: isize = cx.floor() as isize;
    let iy: isize = cy.floor() as isize;
    let (wx, dwx): ([f64; 4], [f64; 4]) = catmull_rom_val_deriv(cx - ix as f64);
    let (wy, dwy): ([f64; 4], [f64; 4]) = catmull_rom_val_deriv(cy - iy as f64);
    let c0: usize = (ix - 1).clamp(0, w_last) as usize;
    let c1: usize = ix.clamp(0, w_last) as usize;
    let c2: usize = (ix + 1).clamp(0, w_last) as usize;
    let c3: usize = (ix + 2).clamp(0, w_last) as usize;
    let rows: [usize; 4] = [
        (iy - 1).clamp(0, h_last) as usize * width,
        iy.clamp(0, h_last) as usize * width,
        (iy + 1).clamp(0, h_last) as usize * width,
        (iy + 2).clamp(0, h_last) as usize * width,
    ];
    let mut val: f64 = 0.0;
    let mut gx: f64 = 0.0;
    let mut gy: f64 = 0.0;
    for ((rb, &wy_v), &dwy_v) in rows.iter().zip(wy.iter()).zip(dwy.iter()) {
        let p0: f64 = f64::from(plane[*rb + c0]);
        let p1: f64 = f64::from(plane[*rb + c1]);
        let p2: f64 = f64::from(plane[*rb + c2]);
        let p3: f64 = f64::from(plane[*rb + c3]);
        let row_v: f64 = p0 * wx[0] + p1 * wx[1] + p2 * wx[2] + p3 * wx[3];
        let row_dx: f64 = p0 * dwx[0] + p1 * dwx[1] + p2 * dwx[2] + p3 * dwx[3];
        val += row_v * wy_v;
        gx += row_dx * wy_v;
        gy += row_v * dwy_v;
    }
    (
        val,
        if in_x { gx } else { 0.0 },
        if in_y { gy } else { 0.0 },
    )
}

/// Bilinearly upsample one flow component plane `(cw, ch) -> (fw, fh)` and scale displacements by 2.0.
///
/// # Arguments
///
/// - `&[f32]` - Coarse flow component plane (`cw * ch`).
/// - `usize` - Coarse width.
/// - `usize` - Coarse height.
/// - `usize` - Fine width.
/// - `usize` - Fine height.
///
/// # Returns
///
/// - `Vec<f32>` - Upsampled and 2x-scaled fine flow component plane.
fn upsample_flow_component(coarse: &[f32], cw: usize, ch: usize, fw: usize, fh: usize) -> Vec<f32> {
    let mut out: Vec<f32> = vec![0.0; fw * fh];
    let max_cx: f64 = (cw - 1) as f64;
    let max_cy: f64 = (ch - 1) as f64;
    for (y, dst_row) in out.chunks_exact_mut(fw).enumerate() {
        let cy_f: f64 = (y as f64 * 0.5).clamp(0.0, max_cy);
        let y0: usize = cy_f.floor() as usize;
        let y1: usize = (y0 + 1).min(ch - 1);
        let fy: f64 = cy_f - y0 as f64;
        let row0: &[f32] = &coarse[y0 * cw..(y0 + 1) * cw];
        let row1: &[f32] = &coarse[y1 * cw..(y1 + 1) * cw];
        for (x, slot) in dst_row.iter_mut().enumerate() {
            let cx_f: f64 = (x as f64 * 0.5).clamp(0.0, max_cx);
            let x0: usize = cx_f.floor() as usize;
            let x1: usize = (x0 + 1).min(cw - 1);
            let fx: f64 = cx_f - x0 as f64;
            let top: f64 = f64::from(row0[x0]) * (1.0 - fx) + f64::from(row0[x1]) * fx;
            let bot: f64 = f64::from(row1[x0]) * (1.0 - fx) + f64::from(row1[x1]) * fx;
            *slot = ((top * (1.0 - fy) + bot * fy) * 2.0) as f32;
        }
    }
    out
}

/// Compute central-difference gradients `(Ix, Iy)` and global mean gradient squared energy for one pyramid level.
///
/// # Arguments
///
/// - `&[f32]` - Reference level plane (`w * h`).
/// - `usize` - Level width.
/// - `usize` - Level height.
///
/// # Returns
///
/// - `(Vec<f64>, Vec<f64>, f64)` - Tuple `(ix, iy, mean_grad2)`.
fn compute_level_gradients(plane: &[f32], w: usize, h: usize) -> (Vec<f64>, Vec<f64>, f64) {
    let n: usize = w * h;
    let mut ix: Vec<f64> = vec![0.0; n];
    let mut iy: Vec<f64> = vec![0.0; n];
    let mut sum_g2: f64 = 0.0;
    for y in 0..h {
        let ym: usize = y.saturating_sub(1) * w;
        let y0: usize = y * w;
        let yp: usize = (y + 1).min(h - 1) * w;
        for x in 0..w {
            let xm: usize = x.saturating_sub(1);
            let xp: usize = (x + 1).min(w - 1);
            let gx: f64 = 0.5 * (f64::from(plane[y0 + xp]) - f64::from(plane[y0 + xm]));
            let gy: f64 = 0.5 * (f64::from(plane[yp + x]) - f64::from(plane[ym + x]));
            ix[y0 + x] = gx;
            iy[y0 + x] = gy;
            sum_g2 += gx * gx + gy * gy;
        }
    }
    (ix, iy, sum_g2 / n.max(1) as f64)
}

/// Estimate dense coarse-to-fine pyramidal Lucas-Kanade optical flow from `reference` to `target`.
///
/// # Arguments
///
/// - `&[f32]` - Reference scalar plane (`width * height`).
/// - `&[f32]` - Target scalar plane (`width * height`).
/// - `usize` - Plane width.
/// - `usize` - Plane height.
/// - `usize` - Number of pyramid levels (`>= 1`).
/// - `usize` - Structure-tensor box half-width (clamped to `1..=32`).
///
/// # Returns
///
/// - `Result<FlowField, String>` - Dense optical flow field or dimension mismatch error.
pub(crate) fn optical_flow_pyramidal_inner(
    reference: &[f32],
    target: &[f32],
    width: usize,
    height: usize,
    levels: usize,
    window_radius: usize,
) -> Result<FlowField, String> {
    let mismatch: bool =
        width.checked_mul(height) != Some(reference.len()) || reference.len() != target.len();
    if mismatch {
        return Err(ERROR_PLANE_MISMATCH.to_owned());
    }
    if width == 0 || height == 0 {
        return Ok(FlowField {
            width,
            height,
            dx: Vec::new(),
            dy: Vec::new(),
        });
    }
    if width < 2 || height < 2 {
        let n: usize = width * height;
        return Ok(FlowField {
            width,
            height,
            dx: vec![0.0; n],
            dy: vec![0.0; n],
        });
    }
    let eff_levels: usize = levels.max(1);
    let win_r: usize = window_radius.clamp(1, 32);
    let pyr_ref: Vec<(Vec<f32>, usize, usize)> =
        build_gaussian_pyramid_inner(reference, width, height, eff_levels)?;
    let pyr_tgt: Vec<(Vec<f32>, usize, usize)> =
        build_gaussian_pyramid_inner(target, width, height, eff_levels)?;
    let top: usize = pyr_ref.len() - 1;
    let mut u: Vec<f32> = vec![0.0; pyr_ref[top].1 * pyr_ref[top].2];
    let mut v: Vec<f32> = vec![0.0; pyr_ref[top].1 * pyr_ref[top].2];
    let mut prev_w: usize = pyr_ref[top].1;
    let mut prev_h: usize = pyr_ref[top].2;
    for lvl in (0..=top).rev() {
        let (ref_l, lw, lh): &(Vec<f32>, usize, usize) = &pyr_ref[lvl];
        let tgt_l: &[f32] = &pyr_tgt[lvl].0;
        let w: usize = *lw;
        let h: usize = *lh;
        if lvl < top {
            u = upsample_flow_component(&u, prev_w, prev_h, w, h);
            v = upsample_flow_component(&v, prev_w, prev_h, w, h);
        }
        prev_w = w;
        prev_h = h;
        if w < 2 || h < 2 {
            continue;
        }
        let (ix, iy, mean_g2): (Vec<f64>, Vec<f64>, f64) = compute_level_gradients(ref_l, w, h);
        if !mean_g2.is_finite() || mean_g2 <= 1.0e-60 {
            continue;
        }
        let n: usize = w * h;
        let reg: f64 = 1.0e-4 * mean_g2;
        let det_eps: f64 = 1.0e-30 * mean_g2 * mean_g2;
        let iters: usize = if n >= 65_536 { 3 } else { 5 };
        let max_u: f64 = w as f64;
        let max_v: f64 = h as f64;
        let mut sys_raw: Vec<[f64; 5]> = vec![[0.0; 5]; n];
        let mut sys_tmp: Vec<[f64; 5]> = vec![[0.0; 5]; n];
        let mut sys_sum: Vec<[f64; 5]> = vec![[0.0; 5]; n];
        for _ in 0..iters {
            if n >= MATH_PAR_THRESHOLD {
                sys_raw.par_chunks_mut(w).enumerate().for_each(
                    |(y, sys_row): (usize, &mut [[f64; 5]])| {
                        let off: usize = y * w;
                        for (x, slot) in sys_row.iter_mut().enumerate() {
                            let idx: usize = off + x;
                            let uc: f64 = f64::from(u[idx]);
                            let vc: f64 = f64::from(v[idx]);
                            let (wt, tx, ty): (f64, f64, f64) = sample_plane_bicubic_val_grad_f64(
                                tgt_l,
                                w,
                                h,
                                x as f64 + uc,
                                y as f64 + vc,
                            );
                            let gx: f64 = 0.5 * (ix[idx] + tx);
                            let gy: f64 = 0.5 * (iy[idx] + ty);
                            let r_val: f64 = (f64::from(ref_l[idx]) - wt) + gx * uc + gy * vc;
                            *slot = [gx * gx, gx * gy, gy * gy, gx * r_val, gy * r_val];
                        }
                    },
                );
            } else {
                for y in 0..h {
                    let off: usize = y * w;
                    for x in 0..w {
                        let idx: usize = off + x;
                        let uc: f64 = f64::from(u[idx]);
                        let vc: f64 = f64::from(v[idx]);
                        let (wt, tx, ty): (f64, f64, f64) = sample_plane_bicubic_val_grad_f64(
                            tgt_l,
                            w,
                            h,
                            x as f64 + uc,
                            y as f64 + vc,
                        );
                        let gx: f64 = 0.5 * (ix[idx] + tx);
                        let gy: f64 = 0.5 * (iy[idx] + ty);
                        let r_val: f64 = (f64::from(ref_l[idx]) - wt) + gx * uc + gy * vc;
                        sys_raw[idx] = [gx * gx, gx * gy, gy * gy, gx * r_val, gy * r_val];
                    }
                }
            }
            box_smooth_5ch_f64(&sys_raw, &mut sys_tmp, &mut sys_sum, (w, h, win_r));
            for i in 0..n {
                let s: [f64; 5] = sys_sum[i];
                let uc: f64 = f64::from(u[i]);
                let vc: f64 = f64::from(v[i]);
                let a00: f64 = s[0] + reg;
                let a01: f64 = s[1];
                let a11: f64 = s[2] + reg;
                let det: f64 = a00 * a11 - a01 * a01;
                if det.is_finite() && det.abs() > det_eps {
                    let inv_d: f64 = 1.0 / det;
                    let rhs0: f64 = s[3] + reg * uc;
                    let rhs1: f64 = s[4] + reg * vc;
                    let u_sol: f64 = (a11 * rhs0 - a01 * rhs1) * inv_d;
                    let v_sol: f64 = (a00 * rhs1 - a01 * rhs0) * inv_d;
                    let du: f64 = (u_sol - uc).clamp(-1.5, 1.5);
                    let dv: f64 = (v_sol - vc).clamp(-1.5, 1.5);
                    if du.is_finite() && dv.is_finite() {
                        u[i] = (uc + du).clamp(-max_u, max_u) as f32;
                        v[i] = (vc + dv).clamp(-max_v, max_v) as f32;
                    }
                }
            }
        }
    }
    Ok(FlowField {
        width,
        height,
        dx: u,
        dy: v,
    })
}

/// Sample one premultiplied RGBA32F pixel at continuous `(sx, sy)` via clamp-to-edge Catmull-Rom bicubic interpolation.
///
/// # Arguments
///
/// - `&[f32]` - Flattened source RGBA buffer (`w * h * 4`).
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `f64` - Continuous X coordinate.
/// - `f64` - Continuous Y coordinate.
///
/// # Returns
///
/// - `[f32; 4]` - Finite straight-alpha RGBA pixel with alpha in `[0, 1]`.
fn sample_rgba_bicubic_flow(
    raw: &[f32],
    width: usize,
    height: usize,
    sx: f64,
    sy: f64,
) -> [f32; 4] {
    let w_last: isize = (width - 1) as isize;
    let h_last: isize = (height - 1) as isize;
    let cx: f64 = sx.clamp(0.0, w_last as f64);
    let cy: f64 = sy.clamp(0.0, h_last as f64);
    let ix: isize = cx.floor() as isize;
    let iy: isize = cy.floor() as isize;
    let (wx, _): ([f64; 4], [f64; 4]) = catmull_rom_val_deriv(cx - ix as f64);
    let (wy, _): ([f64; 4], [f64; 4]) = catmull_rom_val_deriv(cy - iy as f64);
    let cols: [usize; 4] = [
        (ix - 1).clamp(0, w_last) as usize,
        ix.clamp(0, w_last) as usize,
        (ix + 1).clamp(0, w_last) as usize,
        (ix + 2).clamp(0, w_last) as usize,
    ];
    let rows: [usize; 4] = [
        (iy - 1).clamp(0, h_last) as usize * width,
        iy.clamp(0, h_last) as usize * width,
        (iy + 1).clamp(0, h_last) as usize * width,
        (iy + 2).clamp(0, h_last) as usize * width,
    ];
    let mut pr: f64 = 0.0;
    let mut pg: f64 = 0.0;
    let mut pb: f64 = 0.0;
    let mut pa: f64 = 0.0;
    for (&rb, &wy_v) in rows.iter().zip(wy.iter()) {
        let mut rr: f64 = 0.0;
        let mut rg: f64 = 0.0;
        let mut rb_c: f64 = 0.0;
        let mut ra: f64 = 0.0;
        for (&col, &wx_v) in cols.iter().zip(wx.iter()) {
            let base: usize = (rb + col) * 4;
            let a_s: f64 = f64::from(sanitize_finite_f32(raw[base + 3]).clamp(0.0, 1.0));
            rr += f64::from(sanitize_finite_f32(raw[base])) * a_s * wx_v;
            rg += f64::from(sanitize_finite_f32(raw[base + 1])) * a_s * wx_v;
            rb_c += f64::from(sanitize_finite_f32(raw[base + 2])) * a_s * wx_v;
            ra += a_s * wx_v;
        }
        pr += rr * wy_v;
        pg += rg * wy_v;
        pb += rb_c * wy_v;
        pa += ra * wy_v;
    }
    let alpha: f64 = pa.clamp(0.0, 1.0);
    if alpha <= 1.0e-6 {
        [0.0, 0.0, 0.0, 0.0]
    } else {
        let inv_a: f64 = 1.0 / alpha;
        [
            saturate_f64_to_f32(pr * inv_a),
            saturate_f64_to_f32(pg * inv_a),
            saturate_f64_to_f32(pb * inv_a),
            alpha as f32,
        ]
    }
}

/// Backward-warp an RGBA32F image by a dense [`FlowField`] (`out(x, y) = image(x + dx, y + dy)`).
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source image to warp.
/// - `&FlowField` - Matching dense displacement field.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Warped RGBA32F image or dimension mismatch error.
pub(crate) fn warp_rgba_by_flow_inner(
    image: &Rgba32FImage,
    flow: &FlowField,
) -> Result<Rgba32FImage, String> {
    let (w_u, h_u): (u32, u32) = image.dimensions();
    if w_u == 0 || h_u == 0 {
        return Err(ERROR_EMPTY_IMAGE.to_owned());
    }
    let width: usize = w_u as usize;
    let height: usize = h_u as usize;
    let n: usize = width * height;
    let bad_dims: bool = flow.get_width() != width || flow.get_height() != height;
    let bad_lens: bool = flow.get_dx().len() != n || flow.get_dy().len() != n;
    if bad_dims || bad_lens {
        return Err(ERROR_FLOW_MISMATCH.to_owned());
    }
    let raw: &[f32] = image.as_raw();
    let dx_s: &[f32] = flow.get_dx();
    let dy_s: &[f32] = flow.get_dy();
    let mut out_raw: Vec<f32> = vec![0.0; n * 4];
    let row_floats: usize = width * 4;
    if n >= MATH_PAR_THRESHOLD {
        out_raw.par_chunks_mut(row_floats).enumerate().for_each(
            |(y, dst_row): (usize, &mut [f32])| {
                let row_off: usize = y * width;
                for (x, dst_px) in dst_row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    let fx: f64 = f64::from(sanitize_finite_f32(dx_s[row_off + x]));
                    let fy: f64 = f64::from(sanitize_finite_f32(dy_s[row_off + x]));
                    *dst_px =
                        sample_rgba_bicubic_flow(raw, width, height, x as f64 + fx, y as f64 + fy);
                }
            },
        );
    } else {
        for (y, dst_row) in out_raw.chunks_exact_mut(row_floats).enumerate() {
            let row_off: usize = y * width;
            for (x, dst_px) in dst_row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let fx: f64 = f64::from(sanitize_finite_f32(dx_s[row_off + x]));
                let fy: f64 = f64::from(sanitize_finite_f32(dy_s[row_off + x]));
                *dst_px =
                    sample_rgba_bicubic_flow(raw, width, height, x as f64 + fx, y as f64 + fy);
            }
        }
    }
    Rgba32FImage::from_raw(w_u, h_u, out_raw).ok_or_else(|| ERROR_FLOW_MISMATCH.to_owned())
}

/// Compute sanitized bounded Rec. 709 linear luminance `Y` in `f32` for branchless SIMD SSIM accumulation.
///
/// # Arguments
///
/// - `&[f32; 4]` - RGBA pixel `[r, g, b, a]`.
///
/// # Returns
///
/// - `f32` - Finite non-negative luminance bounded to `[0, 1e15]`.
fn ssim_pixel_luma_f32(px: &[f32; 4]) -> f32 {
    let r: f32 = if px[0] > 0.0 && px[0] <= f32::MAX {
        px[0].min(1.0e15)
    } else {
        0.0
    };
    let g: f32 = if px[1] > 0.0 && px[1] <= f32::MAX {
        px[1].min(1.0e15)
    } else {
        0.0
    };
    let b: f32 = if px[2] > 0.0 && px[2] <= f32::MAX {
        px[2].min(1.0e15)
    } else {
        0.0
    };
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Evaluate exact Wang et al. SSIM over one 9x9 window's 5 accumulated `f64` moments using sqrt-free AM-GM clamping.
///
/// # Arguments
///
/// - `[f64; 5]` - Window moments `[sa, sb, saa, sbb, sab]` over 81 samples.
///
/// # Returns
///
/// - `f64` - Window SSIM score in `[-1, 1]`.
fn eval_ssim_window_81(m: [f64; 5]) -> f64 {
    let inv_n: f64 = 1.0 / 81.0;
    let ma: f64 = m[0] * inv_n;
    let mb: f64 = m[1] * inv_n;
    let ma2: f64 = ma * ma;
    let mb2: f64 = mb * mb;
    let mab: f64 = ma * mb;
    let va: f64 = (m[2] * inv_n - ma2).max(0.0);
    let vb: f64 = (m[3] * inv_n - mb2).max(0.0);
    let v_sum: f64 = va + vb;
    let cov_lim: f64 = if va > 0.0 && vb > 0.0 {
        0.5 * v_sum
    } else {
        0.0
    };
    let cov: f64 = (m[4] * inv_n - mab).clamp(-cov_lim, cov_lim);
    let num: f64 = (2.0 * mab + SSIM_C1) * (2.0 * cov + SSIM_C2);
    let den: f64 = (ma2 + mb2 + SSIM_C1) * (v_sum + SSIM_C2);
    (num / den).clamp(-1.0, 1.0)
}

/// Evaluate 4 independent 9x9 SSIM windows in registers for auto-vectorized `FDIV.2D` throughput.
///
/// # Arguments
///
/// - `&[[f64; 5]; 4]` - Four adjacent 9x9 window moment tuples.
///
/// # Returns
///
/// - `f64` - Sum of the four window SSIM scores.
fn eval_ssim_window_81_quad(q: &[[f64; 5]; 4]) -> f64 {
    let s0: f64 = eval_ssim_window_81(q[0]);
    let s1: f64 = eval_ssim_window_81(q[1]);
    let s2: f64 = eval_ssim_window_81(q[2]);
    let s3: f64 = eval_ssim_window_81(q[3]);
    (s0 + s1) + (s2 + s3)
}

/// Recompute a 9-column horizontal SSIM moment sum directly around `center_x` to eliminate HDR subtraction drift.
///
/// # Arguments
///
/// - `&[[f64; 5]]` - Packed vertical 9-row moment sums of length `width`.
/// - `usize` - Target horizontal window center index.
///
/// # Returns
///
/// - `[f64; 5]` - Exact 9-column clamped moment sum `[sa, sb, saa, sbb, sab]`.
fn ssim_horiz_recompute(vert: &[[f64; 5]], center_x: usize) -> [f64; 5] {
    let r_i: isize = SSIM_RADIUS as isize;
    let w_last: isize = (vert.len() - 1) as isize;
    let cx: isize = center_x as isize;
    let mut sum: [f64; 5] = [0.0; 5];
    for dx in -r_i..=r_i {
        let col: usize = (cx + dx).clamp(0, w_last) as usize;
        let v: [f64; 5] = vert[col];
        for c in 0..5 {
            sum[c] += v[c];
        }
    }
    sum
}

/// Slide a 9-column horizontal SSIM window across one packed `[f64; 5]` vertical-sum row with 4-wide register blocking.
///
/// # Arguments
///
/// - `&[[f64; 5]]` - Packed vertical 9-row moment sums `[va, vb, vaa, vbb, vab]` of length `width`.
///
/// # Returns
///
/// - `f64` - Sum of SSIM scores across all `width` pixels in this row.
fn ssim_horizontal_row_sum(vert: &[[f64; 5]]) -> f64 {
    let w: usize = vert.len();
    let r: usize = SSIM_RADIUS;
    let first: [f64; 5] = vert[0];
    let last: [f64; 5] = vert[w - 1];
    let r_f: f64 = (r + 1) as f64;
    let mut acc: [f64; 5] = [
        r_f * first[0],
        r_f * first[1],
        r_f * first[2],
        r_f * first[3],
        r_f * first[4],
    ];
    let direct_end: usize = r.min(w - 1);
    for v in &vert[1..=direct_end] {
        for c in 0..5 {
            acc[c] += v[c];
        }
    }
    if r > w - 1 {
        let extra: f64 = (r - (w - 1)) as f64;
        for c in 0..5 {
            acc[c] += extra * last[c];
        }
    }
    let mut row_ssim: f64 = 0.0;
    if w > 2 * r + 1 {
        let first_hdr: bool = first[2] > SSIM_HDR_RECOMPUTE_SQ || first[3] > SSIM_HDR_RECOMPUTE_SQ;
        for x in 0..r {
            row_ssim += eval_ssim_window_81(acc);
            if first_hdr {
                acc = ssim_horiz_recompute(vert, x + 1);
            } else {
                let add_v: [f64; 5] = vert[x + r + 1];
                for c in 0..5 {
                    acc[c] += add_v[c] - first[c];
                }
            }
        }
        let mid_end: usize = w - 1 - r;
        let mut x: usize = r;
        while x + 4 <= mid_end {
            let mut blk: [[f64; 5]; 4] = [[0.0; 5]; 4];
            for (k, slot) in blk.iter_mut().enumerate() {
                *slot = acc;
                let sub_v: [f64; 5] = vert[x + k - r];
                if sub_v[2] > SSIM_HDR_RECOMPUTE_SQ || sub_v[3] > SSIM_HDR_RECOMPUTE_SQ {
                    acc = ssim_horiz_recompute(vert, x + k + 1);
                } else {
                    let add_v: [f64; 5] = vert[x + k + r + 1];
                    for c in 0..5 {
                        acc[c] += add_v[c] - sub_v[c];
                    }
                }
            }
            row_ssim += eval_ssim_window_81_quad(&blk);
            x += 4;
        }
        while x < mid_end {
            row_ssim += eval_ssim_window_81(acc);
            let sub_v: [f64; 5] = vert[x - r];
            if sub_v[2] > SSIM_HDR_RECOMPUTE_SQ || sub_v[3] > SSIM_HDR_RECOMPUTE_SQ {
                acc = ssim_horiz_recompute(vert, x + 1);
            } else {
                let add_v: [f64; 5] = vert[x + r + 1];
                for c in 0..5 {
                    acc[c] += add_v[c] - sub_v[c];
                }
            }
            x += 1;
        }
        for x_tail in mid_end..w {
            row_ssim += eval_ssim_window_81(acc);
            if x_tail + 1 < w {
                let sub_v: [f64; 5] = vert[x_tail - r];
                if sub_v[2] > SSIM_HDR_RECOMPUTE_SQ || sub_v[3] > SSIM_HDR_RECOMPUTE_SQ {
                    acc = ssim_horiz_recompute(vert, x_tail + 1);
                } else {
                    for c in 0..5 {
                        acc[c] += last[c] - sub_v[c];
                    }
                }
            }
        }
    } else {
        for x in 0..w {
            row_ssim += eval_ssim_window_81(acc);
            if x + 1 < w {
                let sub_v: [f64; 5] = vert[x.saturating_sub(r)];
                if sub_v[2] > SSIM_HDR_RECOMPUTE_SQ || sub_v[3] > SSIM_HDR_RECOMPUTE_SQ {
                    acc = ssim_horiz_recompute(vert, x + 1);
                } else {
                    let add_v: [f64; 5] = vert[(x + r + 1).min(w - 1)];
                    for c in 0..5 {
                        acc[c] += add_v[c] - sub_v[c];
                    }
                }
            }
        }
    }
    row_ssim
}

/// Evaluate the summed sliding 9x9 SSIM over output rows `[y0, y1)` using a packed L2-resident ring buffer.
///
/// # Arguments
///
/// - `&[f32]` - Flattened raw RGBA buffer for image A.
/// - `&[f32]` - Flattened raw RGBA buffer for image B.
/// - `(usize, usize, usize, usize)` - Tuple `(width, height, y0, y1)`.
///
/// # Returns
///
/// - `f64` - Sum of SSIM scores across all pixels in rows `[y0, y1)`.
fn ssim_strip_sum(raw_a: &[f32], raw_b: &[f32], meta: (usize, usize, usize, usize)) -> f64 {
    let (width, height, y0, y1): (usize, usize, usize, usize) = meta;
    let r_i: isize = SSIM_RADIUS as isize;
    let win_h: usize = SSIM_RADIUS * 2 + 1;
    let h_last: isize = (height - 1) as isize;
    let mut vert: Vec<[f64; 5]> = vec![[0.0; 5]; width];
    if height == 1 {
        let pa: &[[f32; 4]] = raw_a[..width * 4].as_chunks::<4>().0;
        let pb: &[[f32; 4]] = raw_b[..width * 4].as_chunks::<4>().0;
        let scale: f64 = win_h as f64;
        for ((dst, a), b) in vert.iter_mut().zip(pa.iter()).zip(pb.iter()) {
            let la: f64 = f64::from(ssim_pixel_luma_f32(a));
            let lb: f64 = f64::from(ssim_pixel_luma_f32(b));
            *dst = [
                scale * la,
                scale * lb,
                scale * (la * la),
                scale * (lb * lb),
                scale * (la * lb),
            ];
        }
        return ssim_horizontal_row_sum(&vert);
    }
    let mut ring: Vec<[f32; 2]> = vec![[0.0; 2]; win_h * width];
    for (slot_i, dy) in (-r_i..=r_i).enumerate() {
        let sy: usize = (y0 as isize + dy).clamp(0, h_last) as usize;
        let off: usize = sy * width * 4;
        let pa: &[[f32; 4]] = raw_a[off..off + width * 4].as_chunks::<4>().0;
        let pb: &[[f32; 4]] = raw_b[off..off + width * 4].as_chunks::<4>().0;
        let r_off: usize = slot_i * width;
        let ring_row: &mut [[f32; 2]] = &mut ring[r_off..r_off + width];
        for (((v, r_slot), a), b) in vert
            .iter_mut()
            .zip(ring_row.iter_mut())
            .zip(pa.iter())
            .zip(pb.iter())
        {
            let la_f: f32 = ssim_pixel_luma_f32(a);
            let lb_f: f32 = ssim_pixel_luma_f32(b);
            *r_slot = [la_f, lb_f];
            let la: f64 = f64::from(la_f);
            let lb: f64 = f64::from(lb_f);
            v[0] += la;
            v[1] += lb;
            v[2] += la * la;
            v[3] += lb * lb;
            v[4] += la * lb;
        }
    }
    let mut strip_sum: f64 = 0.0;
    let mut ring_head: usize = 0;
    let mut recompute_cols: Vec<usize> = Vec::new();
    for y in y0..y1 {
        strip_sum += ssim_horizontal_row_sum(&vert);
        if y + 1 < y1 {
            let add_y: usize = (y + SSIM_RADIUS + 1).min(height - 1);
            let a_off: usize = add_y * width * 4;
            let pa: &[[f32; 4]] = raw_a[a_off..a_off + width * 4].as_chunks::<4>().0;
            let pb: &[[f32; 4]] = raw_b[a_off..a_off + width * 4].as_chunks::<4>().0;
            let r_off: usize = ring_head * width;
            let drop_row: &mut [[f32; 2]] = &mut ring[r_off..r_off + width];
            for (x, (((v, r_slot), a), b)) in vert
                .iter_mut()
                .zip(drop_row.iter_mut())
                .zip(pa.iter())
                .zip(pb.iter())
                .enumerate()
            {
                let dla: f64 = f64::from(r_slot[0]);
                let dlb: f64 = f64::from(r_slot[1]);
                let ala_f: f32 = ssim_pixel_luma_f32(a);
                let alb_f: f32 = ssim_pixel_luma_f32(b);
                *r_slot = [ala_f, alb_f];
                if dla > SSIM_HDR_RECOMPUTE_LUMA || dlb > SSIM_HDR_RECOMPUTE_LUMA {
                    recompute_cols.push(x);
                } else {
                    let ala: f64 = f64::from(ala_f);
                    let alb: f64 = f64::from(alb_f);
                    v[0] += ala - dla;
                    v[1] += alb - dlb;
                    v[2] += ala * ala - dla * dla;
                    v[3] += alb * alb - dlb * dlb;
                    v[4] += ala * alb - dla * dlb;
                }
            }
            if !recompute_cols.is_empty() {
                for x in recompute_cols.drain(..) {
                    let mut acc_col: [f64; 5] = [0.0; 5];
                    for slot_i in 0..win_h {
                        let pair: [f32; 2] = ring[slot_i * width + x];
                        let la: f64 = f64::from(pair[0]);
                        let lb: f64 = f64::from(pair[1]);
                        acc_col[0] += la;
                        acc_col[1] += lb;
                        acc_col[2] += la * la;
                        acc_col[3] += lb * lb;
                        acc_col[4] += la * lb;
                    }
                    vert[x] = acc_col;
                }
            }
            ring_head = if ring_head + 1 == win_h {
                0
            } else {
                ring_head + 1
            };
        }
    }
    strip_sum
}

/// Compute O(N) sliding 9x9 luminance SSIM between two matching RGBA32F images with zero full-frame allocations.
///
/// # Arguments
///
/// - `&Rgba32FImage` - First image.
/// - `&Rgba32FImage` - Second image of identical dimensions.
///
/// # Returns
///
/// - `Result<f32, String>` - Mean SSIM score in `[-1, 1]` (`1.0` for identical images) or dimension error.
pub(crate) fn ssim_rgba_inner(img_a: &Rgba32FImage, img_b: &Rgba32FImage) -> Result<f32, String> {
    let (w_u, h_u): (u32, u32) = img_a.dimensions();
    if w_u == 0 || h_u == 0 || img_b.dimensions() != (w_u, h_u) {
        return Err(ERROR_IMAGE_DIM_MISMATCH.to_owned());
    }
    let width: usize = w_u as usize;
    let height: usize = h_u as usize;
    let raw_a: &[f32] = img_a.as_raw();
    let raw_b: &[f32] = img_b.as_raw();
    let total_sum: f64 = if width * height >= MATH_PAR_THRESHOLD && height > SSIM_STRIP_ROWS {
        let strips: usize = height.div_ceil(SSIM_STRIP_ROWS);
        let strip_ids: Vec<usize> = (0..strips).collect();
        strip_ids
            .par_chunks(1)
            .map(|id_slice: &[usize]| {
                let y0: usize = id_slice[0] * SSIM_STRIP_ROWS;
                let y1: usize = (y0 + SSIM_STRIP_ROWS).min(height);
                ssim_strip_sum(raw_a, raw_b, (width, height, y0, y1))
            })
            .sum()
    } else {
        ssim_strip_sum(raw_a, raw_b, (width, height, 0, height))
    };
    Ok((total_sum / (width * height) as f64).clamp(-1.0, 1.0) as f32)
}

/// Accumulate squared RGB channel error over one chunk of flattened RGBA floats in `f64` precision.
///
/// # Arguments
///
/// - `&[f32]` - Flattened RGBA chunk from image A.
/// - `&[f32]` - Flattened RGBA chunk from image B.
///
/// # Returns
///
/// - `f64` - Sum of squared RGB channel differences.
fn psnr_sq_err_chunk(chunk_a: &[f32], chunk_b: &[f32]) -> f64 {
    let mut sum: f64 = 0.0;
    for (pa, pb) in chunk_a
        .as_chunks::<4>()
        .0
        .iter()
        .zip(chunk_b.as_chunks::<4>().0.iter())
    {
        for c in 0..3 {
            let va: f64 = sanitize_mean_var_val(pa[c]);
            let vb: f64 = sanitize_mean_var_val(pb[c]);
            let d: f64 = va - vb;
            sum += d * d;
        }
    }
    sum
}

/// Compute single-pass parallel RGB PSNR in dB (`999.0` dB for identical images) with NaN/Inf sanitization.
///
/// # Arguments
///
/// - `&Rgba32FImage` - First image.
/// - `&Rgba32FImage` - Second image of identical dimensions.
///
/// # Returns
///
/// - `Result<f32, String>` - Finite PSNR in dB or dimension error.
pub(crate) fn psnr_rgba_inner(img_a: &Rgba32FImage, img_b: &Rgba32FImage) -> Result<f32, String> {
    let (w_u, h_u): (u32, u32) = img_a.dimensions();
    if w_u == 0 || h_u == 0 || img_b.dimensions() != (w_u, h_u) {
        return Err(ERROR_IMAGE_DIM_MISMATCH.to_owned());
    }
    let n: usize = w_u as usize * h_u as usize;
    let raw_a: &[f32] = img_a.as_raw();
    let raw_b: &[f32] = img_b.as_raw();
    let sum_sq: f64 = if n >= MATH_PAR_THRESHOLD {
        let chunk_floats: usize = SWIZZLE_PAR_CHUNK * 4;
        raw_a
            .par_chunks(chunk_floats)
            .zip(raw_b.par_chunks(chunk_floats))
            .map(|(ca, cb): (&[f32], &[f32])| psnr_sq_err_chunk(ca, cb))
            .sum()
    } else {
        psnr_sq_err_chunk(raw_a, raw_b)
    };
    let mse: f64 = sum_sq / (3.0 * n as f64);
    if !mse.is_finite() || mse <= 1.0e-100 {
        return Ok(PSNR_IDENTICAL_DB);
    }
    let db: f64 = (-10.0 * mse.log10()).min(f64::from(PSNR_IDENTICAL_DB));
    Ok(db as f32)
}

/// Compute `(mean, p95, max)` CIEDE2000 color difference statistics between two matching RGBA32F images.
///
/// # Arguments
///
/// - `&Rgba32FImage` - First linear RGBA32F image.
/// - `&Rgba32FImage` - Second linear RGBA32F image of identical dimensions.
///
/// # Returns
///
/// - `Result<(f32, f32, f32), String>` - Tuple `(mean_de, p95_de, max_de)` or dimension error.
pub(crate) fn delta_e_2000_stats_inner(
    img_a: &Rgba32FImage,
    img_b: &Rgba32FImage,
) -> Result<(f32, f32, f32), String> {
    let (w_u, h_u): (u32, u32) = img_a.dimensions();
    if w_u == 0 || h_u == 0 || img_b.dimensions() != (w_u, h_u) {
        return Err(ERROR_IMAGE_DIM_MISMATCH.to_owned());
    }
    let n: usize = w_u as usize * h_u as usize;
    let px_a: &[[f32; 4]] = img_a.as_raw().as_chunks::<4>().0;
    let px_b: &[[f32; 4]] = img_b.as_raw().as_chunks::<4>().0;
    let mut de_plane: Vec<f32> = vec![0.0; n];
    let (sum_de, max_de): (f64, f32) = if n >= MATH_PAR_THRESHOLD {
        de_plane
            .par_chunks_mut(SWIZZLE_PAR_CHUNK)
            .enumerate()
            .map(|(ci, out_c): (usize, &mut [f32])| {
                let start: usize = ci * SWIZZLE_PAR_CHUNK;
                let end: usize = start + out_c.len();
                ColorMath::delta_e_2000_rgba_chunk(&px_a[start..end], &px_b[start..end], out_c)
            })
            .reduce(
                || (0.0_f64, 0.0_f32),
                |a: (f64, f32), b: (f64, f32)| (a.0 + b.0, a.1.max(b.1)),
            )
    } else {
        ColorMath::delta_e_2000_rgba_chunk(px_a, px_b, &mut de_plane)
    };
    let mean_de: f32 = (sum_de / n as f64) as f32;
    let p95_de: f32 = if max_de == 0.0 {
        0.0
    } else {
        quantile_plane_fast_inner(&de_plane, &[0.95])[0]
    };
    Ok((mean_de, p95_de, max_de))
}

/// De-interleave one RGBA chunk into three contiguous planar R, G, B chunks in 32-pixel cache-line tiles.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Source interleaved RGBA chunk.
/// - `&mut [f32]` - Output planar R chunk.
/// - `&mut [f32]` - Output planar G chunk.
/// - `&mut [f32]` - Output planar B chunk.
fn rgba_to_planar_rgb_chunk(rgba: &[[f32; 4]], r: &mut [f32], g: &mut [f32], b: &mut [f32]) {
    let (q_in, rem_in): (&[[[f32; 4]; 32]], &[[f32; 4]]) = rgba.as_chunks::<32>();
    let (q_r, rem_r): (&mut [[f32; 32]], &mut [f32]) = r.as_chunks_mut::<32>();
    let (q_g, rem_g): (&mut [[f32; 32]], &mut [f32]) = g.as_chunks_mut::<32>();
    let (q_b, rem_b): (&mut [[f32; 32]], &mut [f32]) = b.as_chunks_mut::<32>();
    for (((src, dr), dg), db) in q_in
        .iter()
        .zip(q_r.iter_mut())
        .zip(q_g.iter_mut())
        .zip(q_b.iter_mut())
    {
        let mut tr: [f32; 32] = [0.0; 32];
        let mut tg: [f32; 32] = [0.0; 32];
        let mut tb: [f32; 32] = [0.0; 32];
        for i in 0..32 {
            tr[i] = src[i][0];
            tg[i] = src[i][1];
            tb[i] = src[i][2];
        }
        *dr = tr;
        *dg = tg;
        *db = tb;
    }
    for (((src, dr), dg), db) in rem_in
        .iter()
        .zip(rem_r.iter_mut())
        .zip(rem_g.iter_mut())
        .zip(rem_b.iter_mut())
    {
        *dr = src[0];
        *dg = src[1];
        *db = src[2];
    }
}

/// De-interleave RGBA pixels into planar R, G, B slices in parallel.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Source RGBA pixel slice.
/// - `&mut [f32]` - Output planar R slice.
/// - `&mut [f32]` - Output planar G slice.
/// - `&mut [f32]` - Output planar B slice.
pub(crate) fn rgba_to_planar_rgb_inner(
    rgba: &[[f32; 4]],
    r: &mut [f32],
    g: &mut [f32],
    b: &mut [f32],
) {
    let len: usize = rgba.len().min(r.len()).min(g.len()).min(b.len());
    if len == 0 {
        return;
    }
    if len >= MATH_PAR_THRESHOLD {
        (
            rgba[..len].par_chunks(SWIZZLE_PAR_CHUNK),
            r[..len].par_chunks_mut(SWIZZLE_PAR_CHUNK),
            g[..len].par_chunks_mut(SWIZZLE_PAR_CHUNK),
            b[..len].par_chunks_mut(SWIZZLE_PAR_CHUNK),
        )
            .into_par_iter()
            .for_each(|(sc, rc, gc, bc): PlanarRgbSwizzleChunk<'_>| {
                rgba_to_planar_rgb_chunk(sc, rc, gc, bc);
            });
    } else {
        rgba_to_planar_rgb_chunk(&rgba[..len], &mut r[..len], &mut g[..len], &mut b[..len]);
    }
}

/// Interleave planar R, G, B (and optional alpha) chunks into RGBA 32-pixel cache-line tiles.
///
/// # Arguments
///
/// - `&[f32]` - Input planar R chunk.
/// - `&[f32]` - Input planar G chunk.
/// - `&[f32]` - Input planar B chunk.
/// - `Option<&[f32]>` - Optional planar alpha chunk (`1.0` when `None`).
/// - `&mut [[f32; 4]]` - Output interleaved RGBA chunk.
fn planar_rgb_to_rgba_chunk(
    r: &[f32],
    g: &[f32],
    b: &[f32],
    alpha: Option<&[f32]>,
    out: &mut [[f32; 4]],
) {
    let (q_r, rem_r): (&[[f32; 32]], &[f32]) = r.as_chunks::<32>();
    let (q_g, rem_g): (&[[f32; 32]], &[f32]) = g.as_chunks::<32>();
    let (q_b, rem_b): (&[[f32; 32]], &[f32]) = b.as_chunks::<32>();
    let (q_o, rem_o): (&mut [[[f32; 4]; 32]], &mut [[f32; 4]]) = out.as_chunks_mut::<32>();
    if let Some(a_slice) = alpha {
        let (q_a, rem_a): (&[[f32; 32]], &[f32]) = a_slice.as_chunks::<32>();
        for ((((sr, sg), sb), sa), dst) in q_r
            .iter()
            .zip(q_g.iter())
            .zip(q_b.iter())
            .zip(q_a.iter())
            .zip(q_o.iter_mut())
        {
            for (i, slot) in dst.iter_mut().enumerate() {
                *slot = [sr[i], sg[i], sb[i], sa[i]];
            }
        }
        for ((((sr, sg), sb), sa), dst) in rem_r
            .iter()
            .zip(rem_g.iter())
            .zip(rem_b.iter())
            .zip(rem_a.iter())
            .zip(rem_o.iter_mut())
        {
            *dst = [*sr, *sg, *sb, *sa];
        }
    } else {
        for (((sr, sg), sb), dst) in q_r
            .iter()
            .zip(q_g.iter())
            .zip(q_b.iter())
            .zip(q_o.iter_mut())
        {
            for (i, slot) in dst.iter_mut().enumerate() {
                *slot = [sr[i], sg[i], sb[i], 1.0];
            }
        }
        for (((sr, sg), sb), dst) in rem_r
            .iter()
            .zip(rem_g.iter())
            .zip(rem_b.iter())
            .zip(rem_o.iter_mut())
        {
            *dst = [*sr, *sg, *sb, 1.0];
        }
    }
}

/// Interleave planar R, G, B (and optional alpha) slices into RGBA pixels in parallel.
///
/// # Arguments
///
/// - `&[f32]` - Input planar R slice.
/// - `&[f32]` - Input planar G slice.
/// - `&[f32]` - Input planar B slice.
/// - `Option<&[f32]>` - Optional planar alpha slice (`1.0` when `None`).
/// - `&mut [[f32; 4]]` - Output interleaved RGBA slice.
pub(crate) fn planar_rgb_to_rgba_inner(
    r: &[f32],
    g: &[f32],
    b: &[f32],
    alpha: Option<&[f32]>,
    out: &mut [[f32; 4]],
) {
    let mut len: usize = r.len().min(g.len()).min(b.len()).min(out.len());
    if let Some(a_s) = alpha {
        len = len.min(a_s.len());
    }
    if len == 0 {
        return;
    }
    if len >= MATH_PAR_THRESHOLD {
        out[..len]
            .par_chunks_mut(SWIZZLE_PAR_CHUNK)
            .enumerate()
            .for_each(|(ci, dst_c): (usize, &mut [[f32; 4]])| {
                let start: usize = ci * SWIZZLE_PAR_CHUNK;
                let end: usize = start + dst_c.len();
                let a_c: Option<&[f32]> = alpha.map(|a: &[f32]| &a[start..end]);
                planar_rgb_to_rgba_chunk(
                    &r[start..end],
                    &g[start..end],
                    &b[start..end],
                    a_c,
                    dst_c,
                );
            });
    } else {
        let a_c: Option<&[f32]> = alpha.map(|a: &[f32]| &a[..len]);
        planar_rgb_to_rgba_chunk(&r[..len], &g[..len], &b[..len], a_c, &mut out[..len]);
    }
}

/// Premultiply one RGBA chunk in place using branchless NaN/Inf-safe arithmetic in 4-pixel quads.
///
/// # Arguments
///
/// - `&mut [[f32; 4]]` - Mutable RGBA pixel chunk.
fn premultiply_rgba_chunk(pixels: &mut [[f32; 4]]) {
    let (quads, rem): (&mut [[[f32; 4]; 4]], &mut [[f32; 4]]) = pixels.as_chunks_mut::<4>();
    for q in quads.iter_mut() {
        for px in q.iter_mut() {
            let a: f32 = if px[3] > 0.0 { px[3].min(1.0) } else { 0.0 };
            let r: f32 = if px[0].abs() <= f32::MAX { px[0] } else { 0.0 };
            let g: f32 = if px[1].abs() <= f32::MAX { px[1] } else { 0.0 };
            let b: f32 = if px[2].abs() <= f32::MAX { px[2] } else { 0.0 };
            px[0] = r * a;
            px[1] = g * a;
            px[2] = b * a;
            px[3] = a;
        }
    }
    for px in rem.iter_mut() {
        let a: f32 = if px[3] > 0.0 { px[3].min(1.0) } else { 0.0 };
        let r: f32 = if px[0].abs() <= f32::MAX { px[0] } else { 0.0 };
        let g: f32 = if px[1].abs() <= f32::MAX { px[1] } else { 0.0 };
        let b: f32 = if px[2].abs() <= f32::MAX { px[2] } else { 0.0 };
        px[0] = r * a;
        px[1] = g * a;
        px[2] = b * a;
        px[3] = a;
    }
}

/// Premultiply an RGBA pixel slice in place in parallel with NaN/Inf/alpha-range safety.
///
/// # Arguments
///
/// - `&mut [[f32; 4]]` - Mutable RGBA pixel slice.
pub(crate) fn premultiply_rgba_in_place_inner(pixels: &mut [[f32; 4]]) {
    if pixels.len() >= MATH_PAR_THRESHOLD {
        pixels
            .par_chunks_mut(SWIZZLE_PAR_CHUNK)
            .for_each(|chunk: &mut [[f32; 4]]| {
                premultiply_rgba_chunk(chunk);
            });
    } else {
        premultiply_rgba_chunk(pixels);
    }
}

/// Unpremultiply one RGBA chunk in place using branchless zero-alpha and HDR saturation safety in 4-pixel quads.
///
/// # Arguments
///
/// - `&mut [[f32; 4]]` - Mutable RGBA pixel chunk.
fn unpremultiply_rgba_chunk(pixels: &mut [[f32; 4]]) {
    let (quads, rem): (&mut [[[f32; 4]; 4]], &mut [[f32; 4]]) = pixels.as_chunks_mut::<4>();
    for q in quads.iter_mut() {
        let a: [f32; 4] = [
            if q[0][3] > 0.0 { q[0][3].min(1.0) } else { 0.0 },
            if q[1][3] > 0.0 { q[1][3].min(1.0) } else { 0.0 },
            if q[2][3] > 0.0 { q[2][3].min(1.0) } else { 0.0 },
            if q[3][3] > 0.0 { q[3][3].min(1.0) } else { 0.0 },
        ];
        let inv: [f32; 4] = [
            if a[0] > 1.0e-6 { 1.0 / a[0] } else { 0.0 },
            if a[1] > 1.0e-6 { 1.0 / a[1] } else { 0.0 },
            if a[2] > 1.0e-6 { 1.0 / a[2] } else { 0.0 },
            if a[3] > 1.0e-6 { 1.0 / a[3] } else { 0.0 },
        ];
        for (px, (&av, &iv)) in q.iter_mut().zip(a.iter().zip(inv.iter())) {
            let r: f32 = if px[0].abs() <= f32::MAX { px[0] } else { 0.0 };
            let g: f32 = if px[1].abs() <= f32::MAX { px[1] } else { 0.0 };
            let b: f32 = if px[2].abs() <= f32::MAX { px[2] } else { 0.0 };
            px[0] = (r * iv).clamp(-f32::MAX, f32::MAX);
            px[1] = (g * iv).clamp(-f32::MAX, f32::MAX);
            px[2] = (b * iv).clamp(-f32::MAX, f32::MAX);
            px[3] = av;
        }
    }
    for px in rem.iter_mut() {
        let a: f32 = if px[3] > 0.0 { px[3].min(1.0) } else { 0.0 };
        let inv_a: f32 = if a > 1.0e-6 { 1.0 / a } else { 0.0 };
        let r: f32 = if px[0].abs() <= f32::MAX { px[0] } else { 0.0 };
        let g: f32 = if px[1].abs() <= f32::MAX { px[1] } else { 0.0 };
        let b: f32 = if px[2].abs() <= f32::MAX { px[2] } else { 0.0 };
        px[0] = (r * inv_a).clamp(-f32::MAX, f32::MAX);
        px[1] = (g * inv_a).clamp(-f32::MAX, f32::MAX);
        px[2] = (b * inv_a).clamp(-f32::MAX, f32::MAX);
        px[3] = a;
    }
}

/// Unpremultiply an RGBA pixel slice in place in parallel with zero-alpha and HDR saturation safety.
///
/// # Arguments
///
/// - `&mut [[f32; 4]]` - Mutable RGBA pixel slice.
pub(crate) fn unpremultiply_rgba_in_place_inner(pixels: &mut [[f32; 4]]) {
    if pixels.len() >= MATH_PAR_THRESHOLD {
        pixels
            .par_chunks_mut(SWIZZLE_PAR_CHUNK)
            .for_each(|chunk: &mut [[f32; 4]]| {
                unpremultiply_rgba_chunk(chunk);
            });
    } else {
        unpremultiply_rgba_chunk(pixels);
    }
}

/// Branchless compare-and-swap ordering two finite `f32` values ascending (`a <= b`).
///
/// # Arguments
///
/// - `&mut f32` - First value (receives minimum).
/// - `&mut f32` - Second value (receives maximum).
fn cas_f32(a: &mut f32, b: &mut f32) {
    let lo: f32 = (*a).min(*b);
    let hi: f32 = (*a).max(*b);
    *a = lo;
    *b = hi;
}

/// Branchless 4-wide SIMD compare-and-swap ordering two `[f32; 4]` vectors lane-wise (`a[i] <= b[i]`).
///
/// # Arguments
///
/// - `&mut [f32; 4]` - First 4-lane vector (receives lane-wise minima).
/// - `&mut [f32; 4]` - Second 4-lane vector (receives lane-wise maxima).
fn cas_f32x4(a: &mut [f32; 4], b: &mut [f32; 4]) {
    let lo: [f32; 4] = [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].min(b[2]),
        a[3].min(b[3]),
    ];
    let hi: [f32; 4] = [
        a[0].max(b[0]),
        a[1].max(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ];
    *a = lo;
    *b = hi;
}

/// Compute the exact median of 9 finite `f32` values via the optimal branchless 19-comparison network.
///
/// # Arguments
///
/// - `[f32; 9]` - Nine sanitized finite samples.
///
/// # Returns
///
/// - `f32` - Exact 5th-smallest (median) value.
fn median_9_f32(mut v: [f32; 9]) -> f32 {
    let (mut v0, mut v1, mut v2): (f32, f32, f32) = (v[0], v[1], v[2]);
    let (mut v3, mut v4, mut v5): (f32, f32, f32) = (v[3], v[4], v[5]);
    let (mut v6, mut v7, mut v8): (f32, f32, f32) = (v[6], v[7], v[8]);
    cas_f32(&mut v1, &mut v2);
    cas_f32(&mut v4, &mut v5);
    cas_f32(&mut v7, &mut v8);
    cas_f32(&mut v0, &mut v1);
    cas_f32(&mut v3, &mut v4);
    cas_f32(&mut v6, &mut v7);
    cas_f32(&mut v1, &mut v2);
    cas_f32(&mut v4, &mut v5);
    cas_f32(&mut v7, &mut v8);
    v6 = v6.max(v0.max(v3));
    v2 = v2.min(v5.min(v8));
    cas_f32(&mut v4, &mut v7);
    cas_f32(&mut v1, &mut v4);
    cas_f32(&mut v4, &mut v7);
    cas_f32(&mut v2, &mut v4);
    cas_f32(&mut v4, &mut v6);
    v[4] = v2.max(v4);
    v[4]
}

/// Compute 4 exact 9-element medians simultaneously using a 4-wide SIMD-friendly branchless sorting network.
///
/// # Arguments
///
/// - `[[f32; 4]; 9]` - Nine 4-lane sample vectors across four adjacent pixels.
///
/// # Returns
///
/// - `[f32; 4]` - Exact median for each of the four lanes.
fn median_9_f32x4(v: [[f32; 4]; 9]) -> [f32; 4] {
    let mut v0: [f32; 4] = v[0];
    let mut v1: [f32; 4] = v[1];
    let mut v2: [f32; 4] = v[2];
    let mut v3: [f32; 4] = v[3];
    let mut v4: [f32; 4] = v[4];
    let mut v5: [f32; 4] = v[5];
    let mut v6: [f32; 4] = v[6];
    let mut v7: [f32; 4] = v[7];
    let mut v8: [f32; 4] = v[8];
    cas_f32x4(&mut v1, &mut v2);
    cas_f32x4(&mut v4, &mut v5);
    cas_f32x4(&mut v7, &mut v8);
    cas_f32x4(&mut v0, &mut v1);
    cas_f32x4(&mut v3, &mut v4);
    cas_f32x4(&mut v6, &mut v7);
    cas_f32x4(&mut v1, &mut v2);
    cas_f32x4(&mut v4, &mut v5);
    cas_f32x4(&mut v7, &mut v8);
    for lane in 0..4 {
        v6[lane] = v6[lane].max(v0[lane].max(v3[lane]));
        v2[lane] = v2[lane].min(v5[lane].min(v8[lane]));
    }
    cas_f32x4(&mut v4, &mut v7);
    cas_f32x4(&mut v1, &mut v4);
    cas_f32x4(&mut v4, &mut v7);
    cas_f32x4(&mut v2, &mut v4);
    cas_f32x4(&mut v4, &mut v6);
    [
        v2[0].max(v4[0]),
        v2[1].max(v4[1]),
        v2[2].max(v4[2]),
        v2[3].max(v4[3]),
    ]
}

/// Sanitize one source row into a padded scratch row (`width + 2 * pad`) with clamp-to-edge borders.
///
/// # Arguments
///
/// - `&[f32]` - Input row of length `width`.
/// - `&mut [f32]` - Destination padded row of length `width + 2 * pad`.
/// - `usize` - Left and right clamp padding width.
fn sanitize_padded_row(src: &[f32], dst: &mut [f32], pad: usize) {
    let w: usize = src.len();
    for (d, &s) in dst[pad..pad + w].iter_mut().zip(src.iter()) {
        *d = if s.abs() <= f32::MAX { s } else { 0.0 };
    }
    let first: f32 = dst[pad];
    let last: f32 = dst[pad + w - 1];
    dst[..pad].fill(first);
    dst[pad + w..].fill(last);
}

/// Evaluate 3x3 sorting-network median over one strip of output rows using a 3-row L1 ring buffer.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane (`width * height`).
/// - `&mut [f32]` - Output destination strip (`strip_rows * width`).
/// - `(usize, usize, usize)` - Tuple `(width, height, y0)`.
fn median_3x3_strip(src: &[f32], dst_strip: &mut [f32], meta: (usize, usize, usize)) {
    let (width, height, y0): (usize, usize, usize) = meta;
    let strip_rows: usize = dst_strip.len() / width;
    let pw: usize = width + 2;
    let h_last: isize = (height - 1) as isize;
    let mut rows: [Vec<f32>; 3] = [vec![0.0; pw], vec![0.0; pw], vec![0.0; pw]];
    let sy0: usize = (y0 as isize - 1).clamp(0, h_last) as usize;
    let sy1: usize = y0.min(height - 1);
    let sy2: usize = (y0 + 1).min(height - 1);
    sanitize_padded_row(&src[sy0 * width..(sy0 + 1) * width], &mut rows[0], 1);
    sanitize_padded_row(&src[sy1 * width..(sy1 + 1) * width], &mut rows[1], 1);
    sanitize_padded_row(&src[sy2 * width..(sy2 + 1) * width], &mut rows[2], 1);
    let mut head: usize = 0;
    for (local_y, out_row) in dst_strip.chunks_exact_mut(width).enumerate() {
        let r0: &[f32] = &rows[head];
        let r1: &[f32] = &rows[(head + 1) % 3];
        let r2: &[f32] = &rows[(head + 2) % 3];
        let (quads, rem): (&mut [[f32; 4]], &mut [f32]) = out_row.as_chunks_mut::<4>();
        for (qi, dst4) in quads.iter_mut().enumerate() {
            let x: usize = qi * 4;
            let p0: usize = x;
            let p1: usize = x + 1;
            let p2: usize = x + 2;
            let win: [[f32; 4]; 9] = [
                [r0[p0], r0[p0 + 1], r0[p0 + 2], r0[p0 + 3]],
                [r0[p1], r0[p1 + 1], r0[p1 + 2], r0[p1 + 3]],
                [r0[p2], r0[p2 + 1], r0[p2 + 2], r0[p2 + 3]],
                [r1[p0], r1[p0 + 1], r1[p0 + 2], r1[p0 + 3]],
                [r1[p1], r1[p1 + 1], r1[p1 + 2], r1[p1 + 3]],
                [r1[p2], r1[p2 + 1], r1[p2 + 2], r1[p2 + 3]],
                [r2[p0], r2[p0 + 1], r2[p0 + 2], r2[p0 + 3]],
                [r2[p1], r2[p1 + 1], r2[p1 + 2], r2[p1 + 3]],
                [r2[p2], r2[p2 + 1], r2[p2 + 2], r2[p2 + 3]],
            ];
            *dst4 = median_9_f32x4(win);
        }
        let rem_base: usize = quads.len() * 4;
        for (off, slot) in rem.iter_mut().enumerate() {
            let x: usize = rem_base + off;
            *slot = median_9_f32([
                r0[x],
                r0[x + 1],
                r0[x + 2],
                r1[x],
                r1[x + 1],
                r1[x + 2],
                r2[x],
                r2[x + 1],
                r2[x + 2],
            ]);
        }
        if local_y + 1 < strip_rows {
            let next_y: usize = (y0 + local_y + 2).min(height - 1);
            sanitize_padded_row(
                &src[next_y * width..(next_y + 1) * width],
                &mut rows[head],
                1,
            );
            head = if head == 2 { 0 } else { head + 1 };
        }
    }
}

/// Filter a scalar plane with the branchless 19-comparison 3x3 sorting-network median in parallel.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane (`width * height`).
/// - `usize` - Plane width.
/// - `usize` - Plane height.
///
/// # Returns
///
/// - `Result<Vec<f32>, String>` - Filtered plane or dimension mismatch error.
pub(crate) fn median_3x3_plane_inner(
    plane: &[f32],
    width: usize,
    height: usize,
) -> Result<Vec<f32>, String> {
    if width.checked_mul(height) != Some(plane.len()) {
        return Err(ERROR_PLANE_MISMATCH.to_owned());
    }
    if width == 0 || height == 0 {
        return Ok(Vec::new());
    }
    let n: usize = width * height;
    let mut out: Vec<f32> = vec![0.0; n];
    let strip_elems: usize = MEDIAN_STRIP_ROWS * width;
    if n >= MATH_PAR_THRESHOLD {
        out.par_chunks_mut(strip_elems)
            .enumerate()
            .for_each(|(si, strip): (usize, &mut [f32])| {
                median_3x3_strip(plane, strip, (width, height, si * MEDIAN_STRIP_ROWS));
            });
    } else {
        median_3x3_strip(plane, &mut out, (width, height, 0));
    }
    Ok(out)
}

/// Sort 5 finite `f32` values ascending using Knuth's optimal 9-comparison branchless sorting network.
///
/// # Arguments
///
/// - `[f32; 5]` - Five sanitized finite samples.
///
/// # Returns
///
/// - `[f32; 5]` - Samples sorted ascending (`out[0] <= ... <= out[4]`).
fn sort_5_f32(v: [f32; 5]) -> [f32; 5] {
    let mut v0: f32 = v[0];
    let mut v1: f32 = v[1];
    let mut v2: f32 = v[2];
    let mut v3: f32 = v[3];
    let mut v4: f32 = v[4];
    cas_f32(&mut v0, &mut v1);
    cas_f32(&mut v3, &mut v4);
    cas_f32(&mut v2, &mut v4);
    cas_f32(&mut v2, &mut v3);
    cas_f32(&mut v1, &mut v4);
    cas_f32(&mut v0, &mut v3);
    cas_f32(&mut v0, &mut v2);
    cas_f32(&mut v1, &mut v3);
    cas_f32(&mut v1, &mut v2);
    [v0, v1, v2, v3, v4]
}

/// Merge two sorted 5-element arrays into a sorted 10-element array via exact bitonic 5/5 split + dual `sort_5_f32`.
///
/// # Arguments
///
/// - `[f32; 5]` - First ascending 5-element array.
/// - `[f32; 5]` - Second ascending 5-element array.
///
/// # Returns
///
/// - `[f32; 10]` - Combined ascending 10-element array.
fn merge_sorted_5_5(a: [f32; 5], b: [f32; 5]) -> [f32; 10] {
    let lo: [f32; 5] = sort_5_f32([
        a[0].min(b[4]),
        a[1].min(b[3]),
        a[2].min(b[2]),
        a[3].min(b[1]),
        a[4].min(b[0]),
    ]);
    let hi: [f32; 5] = sort_5_f32([
        a[0].max(b[4]),
        a[1].max(b[3]),
        a[2].max(b[2]),
        a[3].max(b[1]),
        a[4].max(b[0]),
    ]);
    [
        lo[0], lo[1], lo[2], lo[3], lo[4], hi[0], hi[1], hi[2], hi[3], hi[4],
    ]
}

/// Extract the exact median (rank 12) of two sorted 10-element arrays `ab`, `cd` and one sorted 5-element array `e`.
///
/// # Arguments
///
/// - `[f32; 10]` - First merged sorted pair of 5-element columns.
/// - `[f32; 10]` - Second merged sorted pair of 5-element columns.
/// - `[f32; 5]` - Fifth sorted 5-element column.
///
/// # Returns
///
/// - `f32` - Exact 13th-smallest (median) value across all 25 elements.
fn median_25_from_merged(ab: [f32; 10], cd: [f32; 10], e: [f32; 5]) -> f32 {
    let lo: [f32; 10] = [
        ab[0].min(cd[9]),
        ab[1].min(cd[8]),
        ab[2].min(cd[7]),
        ab[3].min(cd[6]),
        ab[4].min(cd[5]),
        ab[5].min(cd[4]),
        ab[6].min(cd[3]),
        ab[7].min(cd[2]),
        ab[8].min(cd[1]),
        ab[9].min(cd[0]),
    ];
    let hi: [f32; 10] = [
        ab[0].max(cd[9]),
        ab[1].max(cd[8]),
        ab[2].max(cd[7]),
        ab[3].max(cd[6]),
        ab[4].max(cd[5]),
        ab[5].max(cd[4]),
        ab[6].max(cd[3]),
        ab[7].max(cd[2]),
        ab[8].max(cd[1]),
        ab[9].max(cd[0]),
    ];
    let mut t0: f32 = lo[0];
    let mut t1: f32 = lo[1];
    let mut t2: f32 = lo[2];
    cas_f32(&mut t1, &mut t0);
    cas_f32(&mut t2, &mut t1);
    cas_f32(&mut t1, &mut t0);
    for &x in &lo[3..10] {
        let u2: f32 = t2.max(x);
        let u1: f32 = t1.max(u2);
        t2 = t1.min(u2);
        let u0: f32 = t0.max(u1);
        t1 = t0.min(u1);
        t0 = u0;
    }
    let mut b0: f32 = hi[0];
    let mut b1: f32 = hi[1];
    let mut b2: f32 = hi[2];
    cas_f32(&mut b0, &mut b1);
    cas_f32(&mut b1, &mut b2);
    cas_f32(&mut b0, &mut b1);
    for &x in &hi[3..10] {
        let u2: f32 = b2.min(x);
        let u1: f32 = b1.min(u2);
        b2 = b1.max(u2);
        let u0: f32 = b0.min(u1);
        b1 = b0.max(u1);
        b0 = u0;
    }
    t2.max(t1.min(e[4]))
        .max(t0.min(e[3]))
        .max(b0.min(e[2]))
        .max(b1.min(e[1]))
        .max(b2.min(e[0]))
}

/// Evaluate exact 5x5 column-merged median over one strip of output rows using L2-resident scratch buffers.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane (`width * height`).
/// - `&mut [f32]` - Output destination strip (`strip_rows * width`).
/// - `(usize, usize, usize)` - Tuple `(width, height, y0)`.
fn median_5x5_strip(src: &[f32], dst_strip: &mut [f32], meta: (usize, usize, usize)) {
    let (width, height, y0): (usize, usize, usize) = meta;
    let strip_rows: usize = dst_strip.len() / width;
    let h_last: isize = (height - 1) as isize;
    let mut rows: [Vec<f32>; 5] = [
        vec![0.0; width],
        vec![0.0; width],
        vec![0.0; width],
        vec![0.0; width],
        vec![0.0; width],
    ];
    for (slot, dy) in (-2_isize..=2).enumerate() {
        let sy: usize = (y0 as isize + dy).clamp(0, h_last) as usize;
        sanitize_padded_row(&src[sy * width..(sy + 1) * width], &mut rows[slot], 0);
    }
    let mut cols: Vec<[f32; 5]> = vec![[0.0; 5]; width + 4];
    let mut pairs: Vec<[f32; 10]> = vec![[0.0; 10]; width + 3];
    let mut head: usize = 0;
    for (local_y, out_row) in dst_strip.chunks_exact_mut(width).enumerate() {
        let r0: &[f32] = &rows[head];
        let r1: &[f32] = &rows[(head + 1) % 5];
        let r2: &[f32] = &rows[(head + 2) % 5];
        let r3: &[f32] = &rows[(head + 3) % 5];
        let r4: &[f32] = &rows[(head + 4) % 5];
        for x in 0..width {
            cols[x + 2] = sort_5_f32([r0[x], r1[x], r2[x], r3[x], r4[x]]);
        }
        cols[0] = cols[2];
        cols[1] = cols[2];
        cols[width + 2] = cols[width + 1];
        cols[width + 3] = cols[width + 1];
        for (i, slot) in pairs.iter_mut().enumerate() {
            *slot = merge_sorted_5_5(cols[i], cols[i + 1]);
        }
        for (x, slot) in out_row.iter_mut().enumerate() {
            *slot = median_25_from_merged(pairs[x], pairs[x + 2], cols[x + 4]);
        }
        if local_y + 1 < strip_rows {
            let next_y: usize = (y0 + local_y + 3).min(height - 1);
            sanitize_padded_row(
                &src[next_y * width..(next_y + 1) * width],
                &mut rows[head],
                0,
            );
            head = if head == 4 { 0 } else { head + 1 };
        }
    }
}

/// Filter a scalar plane with the branchless exact column-merged 5x5 median network in parallel.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane (`width * height`).
/// - `usize` - Plane width.
/// - `usize` - Plane height.
///
/// # Returns
///
/// - `Result<Vec<f32>, String>` - Filtered plane or dimension mismatch error.
pub(crate) fn median_5x5_plane_inner(
    plane: &[f32],
    width: usize,
    height: usize,
) -> Result<Vec<f32>, String> {
    if width.checked_mul(height) != Some(plane.len()) {
        return Err(ERROR_PLANE_MISMATCH.to_owned());
    }
    if width == 0 || height == 0 {
        return Ok(Vec::new());
    }
    let n: usize = width * height;
    let mut out: Vec<f32> = vec![0.0; n];
    let strip_elems: usize = MEDIAN_STRIP_ROWS * width;
    if n >= MATH_PAR_THRESHOLD {
        out.par_chunks_mut(strip_elems)
            .enumerate()
            .for_each(|(si, strip): (usize, &mut [f32])| {
                median_5x5_strip(plane, strip, (width, height, si * MEDIAN_STRIP_ROWS));
            });
    } else {
        median_5x5_strip(plane, &mut out, (width, height, 0));
    }
    Ok(out)
}

/// Compute finite `(min_v, max_v)` over a single slice chunk (`NaN`/`±Inf` mapped to `0.0`).
///
/// # Arguments
///
/// - `&[f32]` - Input scalar slice chunk.
///
/// # Returns
///
/// - `(f32, f32)` - Finite `(min_v, max_v)` bounds for the chunk.
fn clahe_min_max_chunk(chunk: &[f32]) -> (f32, f32) {
    let mut lo: f32 = f32::INFINITY;
    let mut hi: f32 = f32::NEG_INFINITY;
    for &raw in chunk {
        let v: f32 = if raw.abs() <= f32::MAX { raw } else { 0.0 };
        if v < lo {
            lo = v;
        }
        if v > hi {
            hi = v;
        }
    }
    (lo, hi)
}

/// Compute global finite `(min_v, max_v)` over a scalar plane (`NaN`/`±Inf` mapped to `0.0`).
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane.
///
/// # Returns
///
/// - `(f32, f32)` - Finite `(min_v, max_v)` bounds.
fn clahe_min_max(plane: &[f32]) -> (f32, f32) {
    if plane.len() >= MATH_PAR_THRESHOLD {
        plane
            .par_chunks(SWIZZLE_PAR_CHUNK)
            .map(|chunk: &[f32]| clahe_min_max_chunk(chunk))
            .reduce(
                || (f32::INFINITY, f32::NEG_INFINITY),
                |a: (f32, f32), b: (f32, f32)| (a.0.min(b.0), a.1.max(b.1)),
            )
    } else {
        clahe_min_max_chunk(plane)
    }
}

/// Build one tile's contrast-limited 257-knot piecewise-linear CDF LUT in `[0.0, 1.0]`.
///
/// # Arguments
///
/// - `&[f32]` - Full input plane (`width * height`).
/// - `(usize, usize, usize, usize, usize)` - Tuple `(width, x0, x1, y0, y1)` for this tile.
/// - `(f64, f64, f64)` - Tuple `(min_v, inv_span_bins, clip_limit)`.
///
/// # Returns
///
/// - `[f32; 257]` - Monotone piecewise-linear normalized CDF LUT (`cdf[0] == 0.0`, `cdf[256] == 1.0`).
fn clahe_build_tile_cdf(
    plane: &[f32],
    bounds: (usize, usize, usize, usize, usize),
    range: (f64, f64, f64),
) -> [f32; 257] {
    let (width, x0, x1, y0, y1): (usize, usize, usize, usize, usize) = bounds;
    let (min_v, inv_span_bins, clip_rel): (f64, f64, f64) = range;
    let mut hist: [u32; CLAHE_BINS] = [0; CLAHE_BINS];
    let use_f32: bool = (1.0e-18..=1.0e18).contains(&inv_span_bins) && min_v.abs() <= 1.0e18;
    if use_f32 {
        let lo_f: f32 = min_v as f32;
        let sc_f: f32 = inv_span_bins as f32;
        for y in y0..y1 {
            let row: &[f32] = &plane[y * width + x0..y * width + x1];
            for &raw in row {
                let v: f32 = if raw.abs() <= f32::MAX { raw } else { 0.0 };
                let bin: usize = (((v - lo_f) * sc_f) as i32).clamp(0, 255) as usize;
                hist[bin] += 1;
            }
        }
    } else {
        for y in y0..y1 {
            let row: &[f32] = &plane[y * width + x0..y * width + x1];
            for &raw in row {
                let v: f64 = if raw.abs() <= f32::MAX {
                    f64::from(raw)
                } else {
                    0.0
                };
                let bin: usize =
                    (((v - min_v) * inv_span_bins).floor() as isize).clamp(0, 255) as usize;
                hist[bin] += 1;
            }
        }
    }
    let total: f64 = ((x1 - x0) * (y1 - y0)) as f64;
    let avg: f64 = total / CLAHE_BINS as f64;
    let mut h: [f64; CLAHE_BINS] = [0.0; CLAHE_BINS];
    for (dst, &cnt) in h.iter_mut().zip(hist.iter()) {
        *dst = f64::from(cnt);
    }
    if clip_rel.is_finite() {
        let limit: f64 = (clip_rel * avg).max(avg);
        if clip_rel <= 1.0 {
            h.fill(avg);
        } else {
            for _ in 0..16 {
                let mut excess: f64 = 0.0;
                let mut under: usize = 0;
                for slot in h.iter_mut() {
                    if *slot > limit {
                        excess += *slot - limit;
                        *slot = limit;
                    } else if *slot < limit {
                        under += 1;
                    }
                }
                if excess <= 1.0e-9 || under == 0 {
                    break;
                }
                let add: f64 = excess / under as f64;
                for slot in h.iter_mut() {
                    if *slot < limit {
                        *slot += add;
                    }
                }
            }
        }
    }
    let sum: f64 = h.iter().sum();
    let inv_sum: f64 = if sum > 0.0 { 1.0 / sum } else { 0.0 };
    let mut cdf: [f32; 257] = [0.0; 257];
    let mut acc: f64 = 0.0;
    for b in 0..CLAHE_BINS {
        acc += h[b];
        cdf[b + 1] = (acc * inv_sum).clamp(0.0, 1.0) as f32;
    }
    cdf[CLAHE_BINS] = 1.0;
    cdf
}

/// Evaluate one output row of bilinear-interpolated tiled CLAHE into `dst_row`.
///
/// # Arguments
///
/// - `&[f32]` - Source row of length `width`.
/// - `&mut [f32]` - Destination row of length `width`.
/// - `&[[f32; 257]]` - Flattened grid of per-tile normalized CDF LUTs (`gx * gy`).
/// - `&[(usize, usize, f32)]` - Precomputed per-column tile interpolation weights.
/// - `&[(usize, usize, usize, usize)]` - Contiguous `(xs, xe, tx0, tx1)` column spans.
/// - `(usize, usize, usize, usize, usize)` - Tuple `(y, height, gx, gy, use_f32_flag)`.
/// - `(f32, f32, f64, f64)` - Tuple `(min_v, max_v, span, inv_span_bins)`.
fn clahe_apply_row(
    row_src: &[f32],
    dst_row: &mut [f32],
    luts: &[[f32; 257]],
    x_map: &[(usize, usize, f32)],
    x_spans: &[(usize, usize, usize, usize)],
    grid_meta: (usize, usize, usize, usize, usize),
    range: (f32, f32, f64, f64),
) {
    let (y, height, gx, gy, use_f32_flag): (usize, usize, usize, usize, usize) = grid_meta;
    let (min_v, max_v, span, inv_span_bins): (f32, f32, f64, f64) = range;
    let min_f64: f64 = f64::from(min_v);
    let use_f32_scale: bool = use_f32_flag != 0;
    let ty_f: f64 = (y as f64 + 0.5) * gy as f64 / height as f64 - 0.5;
    let (ty0, ty1, wy): (usize, usize, f32) = if ty_f <= 0.0 || gy == 1 {
        (0, 0, 0.0)
    } else if ty_f >= (gy - 1) as f64 {
        (gy - 1, gy - 1, 0.0)
    } else {
        let t0: usize = ty_f.floor() as usize;
        (t0, t0 + 1, (ty_f - t0 as f64) as f32)
    };
    let mut left_lut: [f32; 257] = [0.0; 257];
    let mut right_lut: [f32; 257] = [0.0; 257];
    let wy0: f32 = 1.0 - wy;
    for &(xs, xe, tx0, tx1) in x_spans {
        let l00: &[f32; 257] = &luts[ty0 * gx + tx0];
        let l10: &[f32; 257] = &luts[ty1 * gx + tx0];
        if ty0 == ty1 {
            left_lut = *l00;
        } else {
            for b in 0..257 {
                left_lut[b] = l00[b] * wy0 + l10[b] * wy;
            }
        }
        if tx0 == tx1 {
            if use_f32_scale {
                let lo_f: f32 = min_v;
                let sc_f: f32 = inv_span_bins as f32;
                let span_f: f32 = span as f32;
                for x in xs..xe {
                    let raw: f32 = row_src[x];
                    let v: f32 = if raw.abs() <= f32::MAX { raw } else { 0.0 };
                    let pos: f32 = ((v - lo_f) * sc_f).clamp(0.0, 256.0);
                    let b: usize = (pos as usize).min(255);
                    let frac: f32 = (pos - b as f32).clamp(0.0, 1.0);
                    let mapped: f32 = left_lut[b] + (left_lut[b + 1] - left_lut[b]) * frac;
                    dst_row[x] = (lo_f + mapped * span_f).clamp(min_v, max_v);
                }
            } else {
                for x in xs..xe {
                    let raw: f32 = row_src[x];
                    let v: f64 = if raw.abs() <= f32::MAX {
                        f64::from(raw)
                    } else {
                        0.0
                    };
                    let pos: f64 = ((v - min_f64) * inv_span_bins).clamp(0.0, 256.0);
                    let b: usize = (pos.floor() as usize).min(255);
                    let frac: f64 = (pos - b as f64).clamp(0.0, 1.0);
                    let mapped: f64 =
                        f64::from(left_lut[b]) * (1.0 - frac) + f64::from(left_lut[b + 1]) * frac;
                    dst_row[x] = saturate_f64_to_f32(min_f64 + mapped * span).clamp(min_v, max_v);
                }
            }
        } else {
            let l01: &[f32; 257] = &luts[ty0 * gx + tx1];
            let l11: &[f32; 257] = &luts[ty1 * gx + tx1];
            if ty0 == ty1 {
                right_lut = *l01;
            } else {
                for b in 0..257 {
                    right_lut[b] = l01[b] * wy0 + l11[b] * wy;
                }
            }
            if use_f32_scale {
                let lo_f: f32 = min_v;
                let sc_f: f32 = inv_span_bins as f32;
                let span_f: f32 = span as f32;
                for x in xs..xe {
                    let raw: f32 = row_src[x];
                    let v: f32 = if raw.abs() <= f32::MAX { raw } else { 0.0 };
                    let pos: f32 = ((v - lo_f) * sc_f).clamp(0.0, 256.0);
                    let b: usize = (pos as usize).min(255);
                    let frac: f32 = (pos - b as f32).clamp(0.0, 1.0);
                    let m0: f32 = left_lut[b] + (left_lut[b + 1] - left_lut[b]) * frac;
                    let m1: f32 = right_lut[b] + (right_lut[b + 1] - right_lut[b]) * frac;
                    let wx: f32 = x_map[x].2;
                    let mapped: f32 = m0 + (m1 - m0) * wx;
                    dst_row[x] = (lo_f + mapped * span_f).clamp(min_v, max_v);
                }
            } else {
                for x in xs..xe {
                    let raw: f32 = row_src[x];
                    let v: f64 = if raw.abs() <= f32::MAX {
                        f64::from(raw)
                    } else {
                        0.0
                    };
                    let pos: f64 = ((v - min_f64) * inv_span_bins).clamp(0.0, 256.0);
                    let b: usize = (pos.floor() as usize).min(255);
                    let frac: f64 = (pos - b as f64).clamp(0.0, 1.0);
                    let m0: f64 =
                        f64::from(left_lut[b]) * (1.0 - frac) + f64::from(left_lut[b + 1]) * frac;
                    let m1: f64 =
                        f64::from(right_lut[b]) * (1.0 - frac) + f64::from(right_lut[b + 1]) * frac;
                    let wx: f64 = f64::from(x_map[x].2);
                    let mapped: f64 = m0 * (1.0 - wx) + m1 * wx;
                    dst_row[x] = saturate_f64_to_f32(min_f64 + mapped * span).clamp(min_v, max_v);
                }
            }
        }
    }
}

/// Apply tiled Contrast Limited Adaptive Histogram Equalization (CLAHE) with bilinear tile interpolation.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane (`width * height`).
/// - `usize` - Plane width.
/// - `usize` - Plane height.
/// - `(usize, usize)` - Tile grid `(tiles_x, tiles_y)`.
/// - `f32` - Normalized relative histogram clip limit.
///
/// # Returns
///
/// - `Result<Vec<f32>, String>` - Contrast-enhanced scalar plane or dimension mismatch error.
pub(crate) fn clahe_plane_inner(
    plane: &[f32],
    width: usize,
    height: usize,
    tile_grid: (usize, usize),
    clip_limit: f32,
) -> Result<Vec<f32>, String> {
    if width.checked_mul(height) != Some(plane.len()) {
        return Err(ERROR_PLANE_MISMATCH.to_owned());
    }
    if width == 0 || height == 0 {
        return Ok(Vec::new());
    }
    let n: usize = width * height;
    let invalid_clip: bool = clip_limit.is_nan() || clip_limit <= 0.0;
    let (min_v, max_v): (f32, f32) = clahe_min_max(plane);
    let span: f64 = f64::from(max_v) - f64::from(min_v);
    let degenerate_span: bool = !span.is_finite() || span <= 0.0;
    if invalid_clip || degenerate_span {
        return Ok(plane
            .iter()
            .map(|&v: &f32| if v.abs() <= f32::MAX { v } else { 0.0 })
            .collect());
    }
    let gx: usize = tile_grid.0.clamp(1, width.min(CLAHE_MAX_TILES));
    let gy: usize = tile_grid.1.clamp(1, height.min(CLAHE_MAX_TILES));
    let min_f64: f64 = f64::from(min_v);
    let inv_span_bins: f64 = CLAHE_BINS as f64 / span;
    let clip_f64: f64 = f64::from(clip_limit);
    let tile_count: usize = gx * gy;
    let mut luts: Vec<[f32; 257]> = vec![[0.0; 257]; tile_count];
    if n >= MATH_PAR_THRESHOLD && tile_count > 1 {
        luts.par_chunks_mut(1)
            .enumerate()
            .for_each(|(ti, chunk): (usize, &mut [[f32; 257]])| {
                let tx: usize = ti % gx;
                let ty: usize = ti / gx;
                let x0: usize = tx * width / gx;
                let x1: usize = ((tx + 1) * width / gx).max(x0 + 1).min(width);
                let y0: usize = ty * height / gy;
                let y1: usize = ((ty + 1) * height / gy).max(y0 + 1).min(height);
                chunk[0] = clahe_build_tile_cdf(
                    plane,
                    (width, x0, x1, y0, y1),
                    (min_f64, inv_span_bins, clip_f64),
                );
            });
    } else {
        for (ti, slot) in luts.iter_mut().enumerate() {
            let tx: usize = ti % gx;
            let ty: usize = ti / gx;
            let x0: usize = tx * width / gx;
            let x1: usize = ((tx + 1) * width / gx).max(x0 + 1).min(width);
            let y0: usize = ty * height / gy;
            let y1: usize = ((ty + 1) * height / gy).max(y0 + 1).min(height);
            *slot = clahe_build_tile_cdf(
                plane,
                (width, x0, x1, y0, y1),
                (min_f64, inv_span_bins, clip_f64),
            );
        }
    }
    let mut x_map: Vec<(usize, usize, f32)> = Vec::with_capacity(width);
    for x in 0..width {
        let t: f64 = (x as f64 + 0.5) * gx as f64 / width as f64 - 0.5;
        if t <= 0.0 || gx == 1 {
            x_map.push((0, 0, 0.0));
        } else if t >= (gx - 1) as f64 {
            x_map.push((gx - 1, gx - 1, 0.0));
        } else {
            let t0: usize = t.floor() as usize;
            x_map.push((t0, t0 + 1, (t - t0 as f64) as f32));
        }
    }
    let mut x_spans: Vec<(usize, usize, usize, usize)> = Vec::with_capacity(gx + 1);
    let mut cur_start: usize = 0;
    while cur_start < width {
        let (tx0, tx1, _): (usize, usize, f32) = x_map[cur_start];
        let mut cur_end: usize = cur_start + 1;
        while cur_end < width && x_map[cur_end].0 == tx0 && x_map[cur_end].1 == tx1 {
            cur_end += 1;
        }
        x_spans.push((cur_start, cur_end, tx0, tx1));
        cur_start = cur_end;
    }
    let use_f32_flag: usize = usize::from(
        (1.0e-18..=1.0e18).contains(&span) && min_v.abs() <= 1.0e18 && max_v.abs() <= 1.0e18,
    );
    let mut out: Vec<f32> = vec![0.0; n];
    if n >= MATH_PAR_THRESHOLD {
        out.par_chunks_mut(width)
            .enumerate()
            .for_each(|(y, dst_row): (usize, &mut [f32])| {
                clahe_apply_row(
                    &plane[y * width..(y + 1) * width],
                    dst_row,
                    &luts,
                    &x_map,
                    &x_spans,
                    (y, height, gx, gy, use_f32_flag),
                    (min_v, max_v, span, inv_span_bins),
                );
            });
    } else {
        for (y, dst_row) in out.chunks_exact_mut(width).enumerate() {
            clahe_apply_row(
                &plane[y * width..(y + 1) * width],
                dst_row,
                &luts,
                &x_map,
                &x_spans,
                (y, height, gx, gy, use_f32_flag),
                (min_v, max_v, span, inv_span_bins),
            );
        }
    }
    Ok(out)
}

/// Copy and sanitize a straight-alpha RGBA32F image in parallel for exact identity warp fast paths.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source RGBA32F image.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Sanitized RGBA32F image of identical dimensions.
fn sanitize_rgba_identity(image: &Rgba32FImage) -> Result<Rgba32FImage, String> {
    let (w, h): (u32, u32) = image.dimensions();
    let src: &[[f32; 4]] = image.as_raw().as_chunks::<4>().0;
    let mut out_raw: Vec<f32> = vec![0.0; src.len() * 4];
    let dst: &mut [[f32; 4]] = out_raw.as_chunks_mut::<4>().0;
    if src.len() >= MATH_PAR_THRESHOLD {
        dst.par_chunks_mut(SWIZZLE_PAR_CHUNK)
            .zip(src.par_chunks(SWIZZLE_PAR_CHUNK))
            .for_each(|(dc, sc): (&mut [[f32; 4]], &[[f32; 4]])| {
                for (d, s) in dc.iter_mut().zip(sc.iter()) {
                    let a: f32 = if s[3] > 0.0 { s[3].min(1.0) } else { 0.0 };
                    let r: f32 = if s[0].abs() <= f32::MAX { s[0] } else { 0.0 };
                    let g: f32 = if s[1].abs() <= f32::MAX { s[1] } else { 0.0 };
                    let b: f32 = if s[2].abs() <= f32::MAX { s[2] } else { 0.0 };
                    *d = [r, g, b, a];
                }
            });
    } else {
        for (d, s) in dst.iter_mut().zip(src.iter()) {
            let a: f32 = if s[3] > 0.0 { s[3].min(1.0) } else { 0.0 };
            let r: f32 = if s[0].abs() <= f32::MAX { s[0] } else { 0.0 };
            let g: f32 = if s[1].abs() <= f32::MAX { s[1] } else { 0.0 };
            let b: f32 = if s[2].abs() <= f32::MAX { s[2] } else { 0.0 };
            *d = [r, g, b, a];
        }
    }
    Rgba32FImage::from_raw(w, h, out_raw).ok_or_else(|| ERROR_EMPTY_IMAGE.to_owned())
}

/// Sanitize and premultiply one straight-alpha RGBA pixel into `f64` precision on the fly.
///
/// # Arguments
///
/// - `[f32; 4]` - Raw straight-alpha RGBA32F source pixel.
///
/// # Returns
///
/// - `[f64; 4]` - Sanitized premultiplied `[r * a, g * a, b * a, a]` with `a in [0, 1]`.
fn premul_pixel_f64(p: [f32; 4]) -> [f64; 4] {
    let a: f64 = f64::from(sanitize_finite_f32(p[3]).clamp(0.0, 1.0));
    if a == 0.0 {
        return [0.0; 4];
    }
    let r: f64 = f64::from(sanitize_finite_f32(p[0]));
    let g: f64 = f64::from(sanitize_finite_f32(p[1]));
    let b: f64 = f64::from(sanitize_finite_f32(p[2]));
    [r * a, g * a, b * a, a]
}

/// Sample one straight-alpha RGBA pixel in exact `f64` premultiplied precision with zero-halo unpremultiplication.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Raw straight-alpha source pixels (`sw * sh`).
/// - `usize` - Source width.
/// - `usize` - Source height.
/// - `f64` - Continuous source X coordinate.
/// - `f64` - Continuous source Y coordinate.
/// - `bool` - When `true`, use Catmull-Rom bicubic weights; otherwise bilinear weights.
///
/// # Returns
///
/// - `[f32; 4]` - Finite straight-alpha RGBA pixel (`[0; 4]` outside `[-0.5, sw-0.5] x [-0.5, sh-0.5]`).
#[cold]
fn sample_direct_warp_f64(
    src: &[[f32; 4]],
    sw: usize,
    sh: usize,
    sx: f64,
    sy: f64,
    bicubic: bool,
) -> [f32; 4] {
    let in_bounds: bool =
        sx >= -0.5 && sx <= sw as f64 - 0.5 && sy >= -0.5 && sy <= sh as f64 - 0.5;
    if !in_bounds {
        return [0.0; 4];
    }
    let w_last: isize = (sw - 1) as isize;
    let h_last: isize = (sh - 1) as isize;
    let cx: f64 = sx.clamp(0.0, w_last as f64);
    let cy: f64 = sy.clamp(0.0, h_last as f64);
    if !bicubic {
        let x0: usize = cx.floor() as usize;
        let y0: usize = cy.floor() as usize;
        let x1: usize = (x0 + 1).min(sw - 1);
        let y1: usize = (y0 + 1).min(sh - 1);
        let fx: f64 = cx - x0 as f64;
        let fy: f64 = cy - y0 as f64;
        let w00: f64 = (1.0 - fx) * (1.0 - fy);
        let w10: f64 = fx * (1.0 - fy);
        let w01: f64 = (1.0 - fx) * fy;
        let w11: f64 = fx * fy;
        let p00: [f64; 4] = premul_pixel_f64(src[y0 * sw + x0]);
        let p10: [f64; 4] = premul_pixel_f64(src[y0 * sw + x1]);
        let p01: [f64; 4] = premul_pixel_f64(src[y1 * sw + x0]);
        let p11: [f64; 4] = premul_pixel_f64(src[y1 * sw + x1]);
        let pa: f64 = p00[3] * w00 + p10[3] * w10 + p01[3] * w01 + p11[3] * w11;
        if pa <= 1.0e-6 {
            return [0.0; 4];
        }
        let pr: f64 = p00[0] * w00 + p10[0] * w10 + p01[0] * w01 + p11[0] * w11;
        let pg: f64 = p00[1] * w00 + p10[1] * w10 + p01[1] * w01 + p11[1] * w11;
        let pb: f64 = p00[2] * w00 + p10[2] * w10 + p01[2] * w01 + p11[2] * w11;
        let inv_a: f64 = 1.0 / pa;
        return [
            saturate_f64_to_f32(pr * inv_a),
            saturate_f64_to_f32(pg * inv_a),
            saturate_f64_to_f32(pb * inv_a),
            pa.clamp(0.0, 1.0) as f32,
        ];
    }
    let ix: isize = cx.floor() as isize;
    let iy: isize = cy.floor() as isize;
    let (wx, _): ([f64; 4], [f64; 4]) = catmull_rom_val_deriv(cx - ix as f64);
    let (wy, _): ([f64; 4], [f64; 4]) = catmull_rom_val_deriv(cy - iy as f64);
    let cols: [usize; 4] = [
        (ix - 1).clamp(0, w_last) as usize,
        ix.clamp(0, w_last) as usize,
        (ix + 1).clamp(0, w_last) as usize,
        (ix + 2).clamp(0, w_last) as usize,
    ];
    let rows: [usize; 4] = [
        (iy - 1).clamp(0, h_last) as usize * sw,
        iy.clamp(0, h_last) as usize * sw,
        (iy + 1).clamp(0, h_last) as usize * sw,
        (iy + 2).clamp(0, h_last) as usize * sw,
    ];
    let mut pr: f64 = 0.0;
    let mut pg: f64 = 0.0;
    let mut pb: f64 = 0.0;
    let mut pa: f64 = 0.0;
    for (&rb, &wy_v) in rows.iter().zip(wy.iter()) {
        let mut rr: f64 = 0.0;
        let mut rg: f64 = 0.0;
        let mut rb_c: f64 = 0.0;
        let mut ra: f64 = 0.0;
        for (&col, &wx_v) in cols.iter().zip(wx.iter()) {
            let p: [f64; 4] = premul_pixel_f64(src[rb + col]);
            rr += p[0] * wx_v;
            rg += p[1] * wx_v;
            rb_c += p[2] * wx_v;
            ra += p[3] * wx_v;
        }
        pr += rr * wy_v;
        pg += rg * wy_v;
        pb += rb_c * wy_v;
        pa += ra * wy_v;
    }
    if pa <= 1.0e-6 {
        return [0.0; 4];
    }
    let inv_a: f64 = 1.0 / pa;
    [
        saturate_f64_to_f32(pr * inv_a),
        saturate_f64_to_f32(pg * inv_a),
        saturate_f64_to_f32(pb * inv_a),
        pa.clamp(0.0, 1.0) as f32,
    ]
}

/// Sample one RGBA pixel directly via single-bounds-checked 4-lane SIMD bilinear interpolation with exact `f64` fallback.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Raw straight-alpha source image (`sw * sh`).
/// - `usize` - Source width.
/// - `usize` - Source height.
/// - `f32` - Continuous source X coordinate.
/// - `f32` - Continuous source Y coordinate.
///
/// # Returns
///
/// - `[f32; 4]` - Interpolated straight-alpha RGBA pixel.
fn sample_direct_bilinear_f32(
    src: &[[f32; 4]],
    sw: usize,
    sh: usize,
    sx: f32,
    sy: f32,
) -> [f32; 4] {
    let last_x: f32 = (sw - 1) as f32;
    let last_y: f32 = (sh - 1) as f32;
    if sx >= 0.0 && sx < last_x && sy >= 0.0 && sy < last_y {
        let x0: usize = sx as usize;
        let y0: usize = sy as usize;
        let off0: usize = y0 * sw + x0;
        if off0 + sw + 1 < src.len() {
            let win: &[[f32; 4]] = &src[off0..off0 + sw + 2];
            let p00: [f32; 4] = win[0];
            let p10: [f32; 4] = win[1];
            let p01: [f32; 4] = win[sw];
            let p11: [f32; 4] = win[sw + 1];
            if p00[3] == 1.0 && p10[3] == 1.0 && p01[3] == 1.0 && p11[3] == 1.0 {
                let fx: f32 = sx - x0 as f32;
                let fy: f32 = sy - y0 as f32;
                let ox: f32 = 1.0 - fx;
                let oy: f32 = 1.0 - fy;
                let w00: f32 = ox * oy;
                let w10: f32 = fx * oy;
                let w01: f32 = ox * fy;
                let w11: f32 = fx * fy;
                let mut out: [f32; 4] = [0.0; 4];
                for c in 0..4 {
                    out[c] = p00[c] * w00 + p10[c] * w10 + p01[c] * w01 + p11[c] * w11;
                }
                if out[0].abs() <= 1.0e30 && out[1].abs() <= 1.0e30 && out[2].abs() <= 1.0e30 {
                    out[3] = 1.0;
                    return out;
                }
            }
        }
    }
    sample_direct_warp_f64(src, sw, sh, f64::from(sx), f64::from(sy), false)
}

/// Sample one RGBA pixel directly via single-bounds-checked 4-lane SIMD Catmull-Rom bicubic interpolation with exact `f64` fallback.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Raw straight-alpha source image (`sw * sh`).
/// - `usize` - Source width.
/// - `usize` - Source height.
/// - `f32` - Continuous source X coordinate.
/// - `f32` - Continuous source Y coordinate.
///
/// # Returns
///
/// - `[f32; 4]` - Interpolated straight-alpha RGBA pixel.
fn sample_direct_bicubic_f32(src: &[[f32; 4]], sw: usize, sh: usize, sx: f32, sy: f32) -> [f32; 4] {
    if sw >= 4 && sh >= 4 {
        let hi_x: f32 = (sw - 2) as f32;
        let hi_y: f32 = (sh - 2) as f32;
        if sx >= 1.0 && sx < hi_x && sy >= 1.0 && sy < hi_y {
            let ix: usize = sx as usize;
            let iy: usize = sy as usize;
            let base: usize = (iy - 1) * sw + (ix - 1);
            if base + 3 * sw + 3 < src.len() {
                let win: &[[f32; 4]] = &src[base..base + 3 * sw + 4];
                let tx: f32 = sx - ix as f32;
                let ty: f32 = sy - iy as f32;
                let tx2: f32 = tx * tx;
                let wx0: f32 = tx * (-0.5 + tx * (1.0 - 0.5 * tx));
                let wx1: f32 = 1.0 + tx2 * (-2.5 + 1.5 * tx);
                let wx2: f32 = tx * (0.5 + tx * (2.0 - 1.5 * tx));
                let wx3: f32 = tx2 * (-0.5 + 0.5 * tx);
                let ty2: f32 = ty * ty;
                let wy: [f32; 4] = [
                    ty * (-0.5 + ty * (1.0 - 0.5 * ty)),
                    1.0 + ty2 * (-2.5 + 1.5 * ty),
                    ty * (0.5 + ty * (2.0 - 1.5 * ty)),
                    ty2 * (-0.5 + 0.5 * ty),
                ];
                let mut acc: [f32; 4] = [0.0; 4];
                let mut all_opaque: bool = true;
                for (r_idx, &wy_v) in wy.iter().enumerate() {
                    let row_off: usize = r_idx * sw;
                    let p0: [f32; 4] = win[row_off];
                    let p1: [f32; 4] = win[row_off + 1];
                    let p2: [f32; 4] = win[row_off + 2];
                    let p3: [f32; 4] = win[row_off + 3];
                    all_opaque &= p0[3] == 1.0 && p1[3] == 1.0 && p2[3] == 1.0 && p3[3] == 1.0;
                    for c in 0..4 {
                        acc[c] += (p0[c] * wx0 + p1[c] * wx1 + p2[c] * wx2 + p3[c] * wx3) * wy_v;
                    }
                }
                if all_opaque
                    && acc[0].abs() <= 1.0e30
                    && acc[1].abs() <= 1.0e30
                    && acc[2].abs() <= 1.0e30
                {
                    acc[3] = 1.0;
                    return acc;
                }
            }
        }
    }
    sample_direct_warp_f64(src, sw, sh, f64::from(sx), f64::from(sy), true)
}

/// Invert a finite 3x3 homography matrix using exact `f64` adjugate cofactors.
///
/// # Arguments
///
/// - `[[f64; 3]; 3]` - Forward 3x3 homography matrix.
///
/// # Returns
///
/// - `Option<[[f64; 3]; 3]>` - Inverse 3x3 matrix or `None` when non-finite or singular.
fn invert_homography_3x3(m: [[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    for row in &m {
        for &v in row {
            if !v.is_finite() {
                return None;
            }
        }
    }
    let c00: f64 = m[1][1] * m[2][2] - m[1][2] * m[2][1];
    let c01: f64 = -(m[1][0] * m[2][2] - m[1][2] * m[2][0]);
    let c02: f64 = m[1][0] * m[2][1] - m[1][1] * m[2][0];
    let det: f64 = m[0][0] * c00 + m[0][1] * c01 + m[0][2] * c02;
    if !det.is_finite() || det.abs() <= 1.0e-12 {
        return None;
    }
    let inv_d: f64 = 1.0 / det;
    let c10: f64 = -(m[0][1] * m[2][2] - m[0][2] * m[2][1]);
    let c11: f64 = m[0][0] * m[2][2] - m[0][2] * m[2][0];
    let c12: f64 = -(m[0][0] * m[2][1] - m[0][1] * m[2][0]);
    let c20: f64 = m[0][1] * m[1][2] - m[0][2] * m[1][1];
    let c21: f64 = -(m[0][0] * m[1][2] - m[0][2] * m[1][0]);
    let c22: f64 = m[0][0] * m[1][1] - m[0][1] * m[1][0];
    let inv: [[f64; 3]; 3] = [
        [c00 * inv_d, c10 * inv_d, c20 * inv_d],
        [c01 * inv_d, c11 * inv_d, c21 * inv_d],
        [c02 * inv_d, c12 * inv_d, c22 * inv_d],
    ];
    for row in &inv {
        for &v in row {
            if !v.is_finite() {
                return None;
            }
        }
    }
    Some(inv)
}

/// Test whether a 3x3 homography is a positive scalar multiple of the identity matrix.
///
/// # Arguments
///
/// - `[[f64; 3]; 3]` - Forward 3x3 homography matrix.
///
/// # Returns
///
/// - `bool` - `true` when `H` maps every pixel identically.
fn is_identity_homography(m: [[f64; 3]; 3]) -> bool {
    let s: f64 = m[2][2];
    if !s.is_finite() || s.abs() <= 1.0e-12 {
        return false;
    }
    let inv_s: f64 = 1.0 / s;
    let diag_ok: bool =
        (m[0][0] * inv_s - 1.0).abs() <= 1.0e-12 && (m[1][1] * inv_s - 1.0).abs() <= 1.0e-12;
    let off_ok: bool = (m[0][1] * inv_s).abs() <= 1.0e-12
        && (m[0][2] * inv_s).abs() <= 1.0e-12
        && (m[1][0] * inv_s).abs() <= 1.0e-12
        && (m[1][2] * inv_s).abs() <= 1.0e-12
        && (m[2][0] * inv_s).abs() <= 1.0e-12
        && (m[2][1] * inv_s).abs() <= 1.0e-12;
    diag_ok && off_ok
}

/// Warp one horizontal tile segment of one output row using 4-wide projective reciprocals.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Raw straight-alpha source image (`sw * sh`).
/// - `&mut [[f32; 4]]` - Destination tile slice on one row (`len <= WARP_TILE_COLS`).
/// - `(f64, f64, f64)` - Initial projective numerator tuple `(nx, ny, nw)` at tile start.
/// - `(f64, f64, f64)` - Horizontal step tuple `(dx_n, dy_n, dw_n)`.
/// - `(usize, usize, bool)` - Tuple `(sw, sh, bicubic)`.
fn warp_perspective_tile_row(
    src: &[[f32; 4]],
    tile: &mut [[f32; 4]],
    start: (f64, f64, f64),
    step: (f64, f64, f64),
    cfg: (usize, usize, bool),
) {
    let (nx0, ny0, nw0): (f64, f64, f64) = start;
    let (dx_n, dy_n, dw_n): (f64, f64, f64) = step;
    let (sw, sh, bicubic): (usize, usize, bool) = cfg;
    let mut nx_f: f32 = nx0 as f32;
    let mut ny_f: f32 = ny0 as f32;
    let mut nw_f: f32 = nw0 as f32;
    let dx_f: f32 = dx_n as f32;
    let dy_f: f32 = dy_n as f32;
    let dw_f: f32 = dw_n as f32;
    let (quads, rem): (&mut [[[f32; 4]; 4]], &mut [[f32; 4]]) = tile.as_chunks_mut::<4>();
    if !bicubic {
        for q in quads.iter_mut() {
            let w4: [f32; 4] = [nw_f, nw_f + dw_f, nw_f + 2.0 * dw_f, nw_f + 3.0 * dw_f];
            let x4: [f32; 4] = [nx_f, nx_f + dx_f, nx_f + 2.0 * dx_f, nx_f + 3.0 * dx_f];
            let y4: [f32; 4] = [ny_f, ny_f + dy_f, ny_f + 2.0 * dy_f, ny_f + 3.0 * dy_f];
            if w4[0] > 1.0e-9 && w4[1] > 1.0e-9 && w4[2] > 1.0e-9 && w4[3] > 1.0e-9 {
                let sx4: [f32; 4] = [x4[0] / w4[0], x4[1] / w4[1], x4[2] / w4[2], x4[3] / w4[3]];
                let sy4: [f32; 4] = [y4[0] / w4[0], y4[1] / w4[1], y4[2] / w4[2], y4[3] / w4[3]];
                q[0] = sample_direct_bilinear_f32(src, sw, sh, sx4[0], sy4[0]);
                q[1] = sample_direct_bilinear_f32(src, sw, sh, sx4[1], sy4[1]);
                q[2] = sample_direct_bilinear_f32(src, sw, sh, sx4[2], sy4[2]);
                q[3] = sample_direct_bilinear_f32(src, sw, sh, sx4[3], sy4[3]);
            } else {
                for k in 0..4 {
                    q[k] = if w4[k] > 1.0e-9 {
                        let inv_w: f32 = 1.0 / w4[k];
                        sample_direct_bilinear_f32(src, sw, sh, x4[k] * inv_w, y4[k] * inv_w)
                    } else {
                        [0.0; 4]
                    };
                }
            }
            nx_f += 4.0 * dx_f;
            ny_f += 4.0 * dy_f;
            nw_f += 4.0 * dw_f;
        }
        for slot in rem.iter_mut() {
            if nw_f > 1.0e-9 {
                let inv_w: f32 = 1.0 / nw_f;
                *slot = sample_direct_bilinear_f32(src, sw, sh, nx_f * inv_w, ny_f * inv_w);
            } else {
                *slot = [0.0; 4];
            }
            nx_f += dx_f;
            ny_f += dy_f;
            nw_f += dw_f;
        }
    } else {
        for q in quads.iter_mut() {
            let w4: [f32; 4] = [nw_f, nw_f + dw_f, nw_f + 2.0 * dw_f, nw_f + 3.0 * dw_f];
            let x4: [f32; 4] = [nx_f, nx_f + dx_f, nx_f + 2.0 * dx_f, nx_f + 3.0 * dx_f];
            let y4: [f32; 4] = [ny_f, ny_f + dy_f, ny_f + 2.0 * dy_f, ny_f + 3.0 * dy_f];
            if w4[0] > 1.0e-9 && w4[1] > 1.0e-9 && w4[2] > 1.0e-9 && w4[3] > 1.0e-9 {
                let sx4: [f32; 4] = [x4[0] / w4[0], x4[1] / w4[1], x4[2] / w4[2], x4[3] / w4[3]];
                let sy4: [f32; 4] = [y4[0] / w4[0], y4[1] / w4[1], y4[2] / w4[2], y4[3] / w4[3]];
                q[0] = sample_direct_bicubic_f32(src, sw, sh, sx4[0], sy4[0]);
                q[1] = sample_direct_bicubic_f32(src, sw, sh, sx4[1], sy4[1]);
                q[2] = sample_direct_bicubic_f32(src, sw, sh, sx4[2], sy4[2]);
                q[3] = sample_direct_bicubic_f32(src, sw, sh, sx4[3], sy4[3]);
            } else {
                for k in 0..4 {
                    q[k] = if w4[k] > 1.0e-9 {
                        let inv_w: f32 = 1.0 / w4[k];
                        sample_direct_bicubic_f32(src, sw, sh, x4[k] * inv_w, y4[k] * inv_w)
                    } else {
                        [0.0; 4]
                    };
                }
            }
            nx_f += 4.0 * dx_f;
            ny_f += 4.0 * dy_f;
            nw_f += 4.0 * dw_f;
        }
        for slot in rem.iter_mut() {
            if nw_f > 1.0e-9 {
                let inv_w: f32 = 1.0 / nw_f;
                *slot = sample_direct_bicubic_f32(src, sw, sh, nx_f * inv_w, ny_f * inv_w);
            } else {
                *slot = [0.0; 4];
            }
            nx_f += dx_f;
            ny_f += dy_f;
            nw_f += dw_f;
        }
    }
}

/// Warp one horizontal strip of output rows through an inverted 3x3 homography with cache-adaptive traversal.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Raw straight-alpha source image (`sw * sh`).
/// - `&mut [[f32; 4]]` - Destination strip (`strip_rows * dw`).
/// - `[[f64; 3]; 3]` - Backward homography mapping `(dst_x, dst_y, 1)` to `(src_x, src_y, w)`.
/// - `(usize, usize, usize, usize)` - Tuple `(sw, sh, dw, y0)`.
/// - `bool` - When `true`, use Catmull-Rom bicubic sampling; otherwise bilinear.
fn warp_perspective_strip(
    src: &[[f32; 4]],
    dst_strip: &mut [[f32; 4]],
    inv: [[f64; 3]; 3],
    dims: (usize, usize, usize, usize),
    bicubic: bool,
) {
    let (sw, sh, dw, y0): (usize, usize, usize, usize) = dims;
    let strip_rows: usize = dst_strip.len() / dw;
    let dx_n: f64 = inv[0][0];
    let dy_n: f64 = inv[1][0];
    let dw_n: f64 = inv[2][0];
    let step: (f64, f64, f64) = (dx_n, dy_n, dw_n);
    if dy_n.abs() < 0.25 {
        for (local_y, dst_row) in dst_strip.chunks_exact_mut(dw).enumerate() {
            let y: f64 = (y0 + local_y) as f64;
            let row_nx: f64 = inv[0][1] * y + inv[0][2];
            let row_ny: f64 = inv[1][1] * y + inv[1][2];
            let row_nw: f64 = inv[2][1] * y + inv[2][2];
            for (tile_idx, tile) in dst_row.chunks_mut(WARP_TILE_COLS).enumerate() {
                let fx0: f64 = (tile_idx * WARP_TILE_COLS) as f64;
                warp_perspective_tile_row(
                    src,
                    tile,
                    (
                        dx_n * fx0 + row_nx,
                        dy_n * fx0 + row_ny,
                        dw_n * fx0 + row_nw,
                    ),
                    step,
                    (sw, sh, bicubic),
                );
            }
        }
    } else {
        let mut tx0: usize = 0;
        while tx0 < dw {
            let tx1: usize = (tx0 + WARP_TILE_COLS).min(dw);
            let fx0: f64 = tx0 as f64;
            for local_y in 0..strip_rows {
                let y: f64 = (y0 + local_y) as f64;
                let tile: &mut [[f32; 4]] = &mut dst_strip[local_y * dw + tx0..local_y * dw + tx1];
                warp_perspective_tile_row(
                    src,
                    tile,
                    (
                        dx_n * fx0 + inv[0][1] * y + inv[0][2],
                        dy_n * fx0 + inv[1][1] * y + inv[1][2],
                        dw_n * fx0 + inv[2][1] * y + inv[2][2],
                    ),
                    step,
                    (sw, sh, bicubic),
                );
            }
            tx0 = tx1;
        }
    }
}

/// Warp an RGBA32F image through a forward 3x3 projective homography (`dst = H * src`) in parallel.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source straight-alpha RGBA32F image.
/// - `[[f64; 3]; 3]` - Forward 3x3 projective homography matrix.
/// - `u32` - Output canvas width.
/// - `u32` - Output canvas height.
/// - `bool` - When `true`, use Catmull-Rom bicubic sampling; otherwise bilinear.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Warped RGBA32F image or error.
pub(crate) fn warp_perspective_rgba_inner(
    image: &Rgba32FImage,
    homography: [[f64; 3]; 3],
    out_width: u32,
    out_height: u32,
    bicubic: bool,
) -> Result<Rgba32FImage, String> {
    let (sw_u, sh_u): (u32, u32) = image.dimensions();
    if sw_u == 0 || sh_u == 0 {
        return Err(ERROR_EMPTY_IMAGE.to_owned());
    }
    if out_width == 0 || out_height == 0 {
        return Err(ERROR_ZERO_OUTPUT_DIM.to_owned());
    }
    let inv: [[f64; 3]; 3] =
        invert_homography_3x3(homography).ok_or_else(|| ERROR_SINGULAR_HOMOGRAPHY.to_owned())?;
    if out_width == sw_u && out_height == sh_u && is_identity_homography(homography) {
        return sanitize_rgba_identity(image);
    }
    let sw: usize = sw_u as usize;
    let sh: usize = sh_u as usize;
    let dw: usize = out_width as usize;
    let dh: usize = out_height as usize;
    let src_direct: &[[f32; 4]] = image.as_raw().as_chunks::<4>().0;
    let mut out_raw: Vec<f32> = vec![0.0; dw * dh * 4];
    let dst_px: &mut [[f32; 4]] = out_raw.as_chunks_mut::<4>().0;
    let strip_elems: usize = WARP_STRIP_ROWS * dw;
    if dw * dh >= MATH_PAR_THRESHOLD {
        dst_px.par_chunks_mut(strip_elems).enumerate().for_each(
            |(si, strip): (usize, &mut [[f32; 4]])| {
                warp_perspective_strip(
                    src_direct,
                    strip,
                    inv,
                    (sw, sh, dw, si * WARP_STRIP_ROWS),
                    bicubic,
                );
            },
        );
    } else {
        warp_perspective_strip(src_direct, dst_px, inv, (sw, sh, dw, 0), bicubic);
    }
    Rgba32FImage::from_raw(out_width, out_height, out_raw)
        .ok_or_else(|| ERROR_ZERO_OUTPUT_DIM.to_owned())
}

/// Warp one horizontal strip of output rows sequentially through the 4-wide vectorized Brown-Conrady model.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Raw straight-alpha source image (`w * h`).
/// - `&mut [[f32; 4]]` - Destination strip (`strip_rows * w`).
/// - `(f64, f64, f64, f64, f64)` - Tuple `(k1, k2, k3, p1, p2)`.
/// - `(usize, usize, usize)` - Tuple `(w, h, y0)`.
/// - `bool` - When `true`, use Catmull-Rom bicubic sampling; otherwise bilinear.
fn warp_lens_strip(
    src: &[[f32; 4]],
    dst_strip: &mut [[f32; 4]],
    params: (f64, f64, f64, f64, f64),
    dims: (usize, usize, usize),
    bicubic: bool,
) {
    let (k1, k2, k3, p1, p2): (f64, f64, f64, f64, f64) = params;
    let (w, h, y0): (usize, usize, usize) = dims;
    let cx: f64 = 0.5 * (w - 1) as f64;
    let cy: f64 = 0.5 * (h - 1) as f64;
    let r_scale: f64 = cx.hypot(cy).max(1.0);
    let inv_r: f64 = 1.0 / r_scale;
    let max_p: f64 = k1
        .abs()
        .max(k2.abs())
        .max(k3.abs())
        .max(p1.abs())
        .max(p2.abs());
    let fast_f32: bool = max_p <= 1.0e4 && w.max(h) <= 16_384;
    let cx_f: f32 = cx as f32;
    let cy_f: f32 = cy as f32;
    let rs_f: f32 = r_scale as f32;
    let ir_f: f32 = inv_r as f32;
    let k1_f: f32 = k1 as f32;
    let k2_f: f32 = k2 as f32;
    let k3_f: f32 = k3 as f32;
    let p1_f: f32 = p1 as f32;
    let p2_f: f32 = p2 as f32;
    for (local_y, dst_row) in dst_strip.chunks_exact_mut(w).enumerate() {
        let y: f64 = (y0 + local_y) as f64;
        if fast_f32 {
            let yn: f32 = (y as f32 - cy_f) * ir_f;
            let yn2: f32 = yn * yn;
            let two_p1_yn: f32 = 2.0 * p1_f * yn;
            let two_p2_yn: f32 = 2.0 * p2_f * yn;
            let p1_2yn2: f32 = p1_f * (2.0 * yn2);
            let mut xn_base: f32 = -cx_f * ir_f;
            let xn_step: f32 = ir_f;
            let (quads, rem): (&mut [[[f32; 4]; 4]], &mut [[f32; 4]]) =
                dst_row.as_chunks_mut::<4>();
            if !bicubic {
                for q in quads.iter_mut() {
                    let xn4: [f32; 4] = [
                        xn_base,
                        xn_base + xn_step,
                        xn_base + 2.0 * xn_step,
                        xn_base + 3.0 * xn_step,
                    ];
                    let mut sx4: [f32; 4] = [0.0; 4];
                    let mut sy4: [f32; 4] = [0.0; 4];
                    for k in 0..4 {
                        let xn: f32 = xn4[k];
                        let xn2: f32 = xn * xn;
                        let r2: f32 = xn2 + yn2;
                        let rad: f32 = 1.0 + r2 * (k1_f + r2 * (k2_f + r2 * k3_f));
                        let xd: f32 = xn * rad + two_p1_yn * xn + p2_f * (r2 + 2.0 * xn2);
                        let yd: f32 = yn * rad + p1_f * r2 + p1_2yn2 + two_p2_yn * xn;
                        sx4[k] = cx_f + xd * rs_f;
                        sy4[k] = cy_f + yd * rs_f;
                    }
                    q[0] = sample_direct_bilinear_f32(src, w, h, sx4[0], sy4[0]);
                    q[1] = sample_direct_bilinear_f32(src, w, h, sx4[1], sy4[1]);
                    q[2] = sample_direct_bilinear_f32(src, w, h, sx4[2], sy4[2]);
                    q[3] = sample_direct_bilinear_f32(src, w, h, sx4[3], sy4[3]);
                    xn_base += 4.0 * xn_step;
                }
                for slot in rem.iter_mut() {
                    let xn: f32 = xn_base;
                    let xn2: f32 = xn * xn;
                    let r2: f32 = xn2 + yn2;
                    let rad: f32 = 1.0 + r2 * (k1_f + r2 * (k2_f + r2 * k3_f));
                    let xd: f32 = xn * rad + two_p1_yn * xn + p2_f * (r2 + 2.0 * xn2);
                    let yd: f32 = yn * rad + p1_f * r2 + p1_2yn2 + two_p2_yn * xn;
                    *slot =
                        sample_direct_bilinear_f32(src, w, h, cx_f + xd * rs_f, cy_f + yd * rs_f);
                    xn_base += xn_step;
                }
            } else {
                for q in quads.iter_mut() {
                    let xn4: [f32; 4] = [
                        xn_base,
                        xn_base + xn_step,
                        xn_base + 2.0 * xn_step,
                        xn_base + 3.0 * xn_step,
                    ];
                    let mut sx4: [f32; 4] = [0.0; 4];
                    let mut sy4: [f32; 4] = [0.0; 4];
                    for k in 0..4 {
                        let xn: f32 = xn4[k];
                        let xn2: f32 = xn * xn;
                        let r2: f32 = xn2 + yn2;
                        let rad: f32 = 1.0 + r2 * (k1_f + r2 * (k2_f + r2 * k3_f));
                        let xd: f32 = xn * rad + two_p1_yn * xn + p2_f * (r2 + 2.0 * xn2);
                        let yd: f32 = yn * rad + p1_f * r2 + p1_2yn2 + two_p2_yn * xn;
                        sx4[k] = cx_f + xd * rs_f;
                        sy4[k] = cy_f + yd * rs_f;
                    }
                    q[0] = sample_direct_bicubic_f32(src, w, h, sx4[0], sy4[0]);
                    q[1] = sample_direct_bicubic_f32(src, w, h, sx4[1], sy4[1]);
                    q[2] = sample_direct_bicubic_f32(src, w, h, sx4[2], sy4[2]);
                    q[3] = sample_direct_bicubic_f32(src, w, h, sx4[3], sy4[3]);
                    xn_base += 4.0 * xn_step;
                }
                for slot in rem.iter_mut() {
                    let xn: f32 = xn_base;
                    let xn2: f32 = xn * xn;
                    let r2: f32 = xn2 + yn2;
                    let rad: f32 = 1.0 + r2 * (k1_f + r2 * (k2_f + r2 * k3_f));
                    let xd: f32 = xn * rad + two_p1_yn * xn + p2_f * (r2 + 2.0 * xn2);
                    let yd: f32 = yn * rad + p1_f * r2 + p1_2yn2 + two_p2_yn * xn;
                    *slot =
                        sample_direct_bicubic_f32(src, w, h, cx_f + xd * rs_f, cy_f + yd * rs_f);
                    xn_base += xn_step;
                }
            }
        } else {
            let yn: f64 = (y - cy) * inv_r;
            let yn2: f64 = yn * yn;
            for (x, slot) in dst_row.iter_mut().enumerate() {
                let xn: f64 = (x as f64 - cx) * inv_r;
                let r2: f64 = xn * xn + yn2;
                let rad: f64 = 1.0 + r2 * (k1 + r2 * (k2 + r2 * k3));
                let xd: f64 = xn * rad + 2.0 * p1 * xn * yn + p2 * (r2 + 2.0 * xn * xn);
                let yd: f64 = yn * rad + p1 * (r2 + 2.0 * yn2) + 2.0 * p2 * xn * yn;
                *slot = sample_direct_warp_f64(
                    src,
                    w,
                    h,
                    cx + xd * r_scale,
                    cy + yd * r_scale,
                    bicubic,
                );
            }
        }
    }
}

/// Apply a Brown-Conrady radial and tangential lens-distortion warp to an RGBA32F image in parallel.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source straight-alpha RGBA32F image.
/// - `(f64, f64, f64, f64, f64)` - Distortion coefficients `(k1, k2, k3, p1, p2)`.
/// - `bool` - When `true`, use Catmull-Rom bicubic sampling; otherwise bilinear.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Warped RGBA32F image or validation error.
pub(crate) fn warp_lens_distortion_rgba_inner(
    image: &Rgba32FImage,
    params: (f64, f64, f64, f64, f64),
    bicubic: bool,
) -> Result<Rgba32FImage, String> {
    let (w_u, h_u): (u32, u32) = image.dimensions();
    if w_u == 0 || h_u == 0 {
        return Err(ERROR_EMPTY_IMAGE.to_owned());
    }
    let (k1, k2, k3, p1, p2): (f64, f64, f64, f64, f64) = params;
    let params_ok: bool =
        k1.is_finite() && k2.is_finite() && k3.is_finite() && p1.is_finite() && p2.is_finite();
    if !params_ok {
        return Err(ERROR_INVALID_LENS_PARAMS.to_owned());
    }
    let all_zero: bool = k1 == 0.0 && k2 == 0.0 && k3 == 0.0 && p1 == 0.0 && p2 == 0.0;
    if all_zero {
        return sanitize_rgba_identity(image);
    }
    let w: usize = w_u as usize;
    let h: usize = h_u as usize;
    let src_direct: &[[f32; 4]] = image.as_raw().as_chunks::<4>().0;
    let mut out_raw: Vec<f32> = vec![0.0; w * h * 4];
    let dst_px: &mut [[f32; 4]] = out_raw.as_chunks_mut::<4>().0;
    let strip_elems: usize = WARP_STRIP_ROWS * w;
    if w * h >= MATH_PAR_THRESHOLD {
        dst_px.par_chunks_mut(strip_elems).enumerate().for_each(
            |(si, strip): (usize, &mut [[f32; 4]])| {
                warp_lens_strip(
                    src_direct,
                    strip,
                    params,
                    (w, h, si * WARP_STRIP_ROWS),
                    bicubic,
                );
            },
        );
    } else {
        warp_lens_strip(src_direct, dst_px, params, (w, h, 0), bicubic);
    }
    Rgba32FImage::from_raw(w_u, h_u, out_raw).ok_or_else(|| ERROR_EMPTY_IMAGE.to_owned())
}

/// Build the exact 2x2 Galerkin aggregation multi-grid hierarchy (`A_c = P^T A_f P`) preserving every Dirichlet anchor and Neumann edge.
///
/// # Arguments
///
/// - `&[bool]` - Full image edit mask (`w * h`).
/// - `(usize, usize, usize, usize, usize, usize)` - Tuple `(w, h, bx0, by0, bw, bh)`.
/// - `bool` - When `true`, populate only `f32` operator arrays; otherwise populate `f64` arrays.
///
/// # Returns
///
/// - `Vec<PoissonLevel>` - Multi-grid levels ordered fine-to-coarse down to `<= 2x2`.
fn build_poisson_hierarchy(
    mask: &[bool],
    bbox: (usize, usize, usize, usize, usize, usize),
    use_f32: bool,
) -> Vec<PoissonLevel> {
    let (w, h, bx0, by0, bw, bh): (usize, usize, usize, usize, usize, usize) = bbox;
    let stride: usize = bw + 2;
    let cells: usize = stride * (bh + 2);
    let mut active: Vec<u8> = vec![0; cells];
    let mut deg: Vec<f64> = if use_f32 {
        Vec::new()
    } else {
        vec![0.0; cells]
    };
    let mut inv_deg: Vec<f64> = if use_f32 {
        Vec::new()
    } else {
        vec![0.0; cells]
    };
    let mut deg_f32: Vec<f32> = if use_f32 {
        vec![0.0; cells]
    } else {
        Vec::new()
    };
    let mut inv_deg_f32: Vec<f32> = if use_f32 {
        vec![0.0; cells]
    } else {
        Vec::new()
    };
    let mut full_interior_row: Vec<bool> = vec![false; bh + 2];
    let mut active_count: usize = 0;
    let mut first_active: usize = 0;
    for (gy, row_flag) in full_interior_row
        .iter_mut()
        .enumerate()
        .take(bh + 1)
        .skip(1)
    {
        let img_y: usize = by0 + gy - 1;
        let mut all_deg4: bool = true;
        for gx in 1..=bw {
            let img_x: usize = bx0 + gx - 1;
            if mask[img_y * w + img_x] {
                let idx: usize = gy * stride + gx;
                if active_count == 0 {
                    first_active = idx;
                }
                active_count += 1;
                active[idx] = 1;
                let mut d: usize = 0;
                if img_x > 0 {
                    d += 1;
                }
                if img_x + 1 < w {
                    d += 1;
                }
                if img_y > 0 {
                    d += 1;
                }
                if img_y + 1 < h {
                    d += 1;
                }
                if d != 4 {
                    all_deg4 = false;
                }
                if d > 0 {
                    if use_f32 {
                        deg_f32[idx] = d as f32;
                        inv_deg_f32[idx] = 1.0 / d as f32;
                    } else {
                        deg[idx] = d as f64;
                        inv_deg[idx] = 1.0 / d as f64;
                    }
                }
            } else {
                all_deg4 = false;
            }
        }
        *row_flag = all_deg4;
    }
    let mut levels: Vec<PoissonLevel> = Vec::new();
    levels.push(PoissonLevel {
        bw,
        bh,
        active_count,
        first_active,
        active,
        deg,
        inv_deg,
        weights: Vec::new(),
        deg_f32,
        inv_deg_f32,
        weights_f32: Vec::new(),
        full_interior_row,
    });
    while levels[levels.len() - 1].bw.max(levels[levels.len() - 1].bh) > 2 {
        let fine: &PoissonLevel = &levels[levels.len() - 1];
        let f_stride: usize = fine.bw + 2;
        let cw: usize = fine.bw.div_ceil(2);
        let ch: usize = fine.bh.div_ceil(2);
        let c_stride: usize = cw + 2;
        let c_cells: usize = c_stride * (ch + 2);
        let mut c_active: Vec<u8> = vec![0; c_cells];
        let mut c_deg: Vec<f64> = if use_f32 {
            Vec::new()
        } else {
            vec![0.0; c_cells]
        };
        let mut c_inv_deg: Vec<f64> = if use_f32 {
            Vec::new()
        } else {
            vec![0.0; c_cells]
        };
        let mut c_weights: Vec<[f64; 4]> = if use_f32 {
            Vec::new()
        } else {
            vec![[0.0; 4]; c_cells]
        };
        let mut c_deg_f32: Vec<f32> = if use_f32 {
            vec![0.0; c_cells]
        } else {
            Vec::new()
        };
        let mut c_inv_deg_f32: Vec<f32> = if use_f32 {
            vec![0.0; c_cells]
        } else {
            Vec::new()
        };
        let mut c_weights_f32: Vec<[f32; 4]> = if use_f32 {
            vec![[0.0; 4]; c_cells]
        } else {
            Vec::new()
        };
        let is_lvl0: bool = levels.len() == 1;
        let mut c_count: usize = 0;
        let mut c_first: usize = 0;
        for cy in 1..=ch {
            let fy0: usize = 2 * cy - 1;
            let c_row: usize = cy * c_stride;
            for cx in 1..=cw {
                let fx0: usize = 2 * cx - 1;
                let mut on: bool = false;
                let mut d_dir_sum: f64 = 0.0;
                let mut wl_sum: f64 = 0.0;
                let mut wr_sum: f64 = 0.0;
                let mut wu_sum: f64 = 0.0;
                let mut wd_sum: f64 = 0.0;
                for dy in 0..2 {
                    let fy: usize = fy0 + dy;
                    if fy > fine.bh {
                        continue;
                    }
                    let f_row: usize = fy * f_stride;
                    for dx in 0..2 {
                        let fx: usize = fx0 + dx;
                        if fx > fine.bw {
                            continue;
                        }
                        let f_idx: usize = f_row + fx;
                        if fine.active[f_idx] == 0 {
                            continue;
                        }
                        on = true;
                        let (f_deg, wl, wr, wu, wd): (f64, f64, f64, f64, f64) = if is_lvl0 {
                            let fd: f64 = if use_f32 {
                                f64::from(fine.deg_f32[f_idx])
                            } else {
                                fine.deg[f_idx]
                            };
                            (
                                fd,
                                if fine.active[f_idx - 1] != 0 {
                                    1.0
                                } else {
                                    0.0
                                },
                                if fine.active[f_idx + 1] != 0 {
                                    1.0
                                } else {
                                    0.0
                                },
                                if fine.active[f_idx - f_stride] != 0 {
                                    1.0
                                } else {
                                    0.0
                                },
                                if fine.active[f_idx + f_stride] != 0 {
                                    1.0
                                } else {
                                    0.0
                                },
                            )
                        } else if use_f32 {
                            let wf: [f32; 4] = fine.weights_f32[f_idx];
                            (
                                f64::from(fine.deg_f32[f_idx]),
                                f64::from(wf[0]),
                                f64::from(wf[1]),
                                f64::from(wf[2]),
                                f64::from(wf[3]),
                            )
                        } else {
                            let wd_v: [f64; 4] = fine.weights[f_idx];
                            (fine.deg[f_idx], wd_v[0], wd_v[1], wd_v[2], wd_v[3])
                        };
                        let d_dir: f64 = (f_deg - (wl + wr + wu + wd)).max(0.0);
                        d_dir_sum += d_dir;
                        if dx == 0 && cx > 1 {
                            wl_sum += wl;
                        }
                        if dx == 1 && cx < cw {
                            wr_sum += wr;
                        }
                        if dy == 0 && cy > 1 {
                            wu_sum += wu;
                        }
                        if dy == 1 && cy < ch {
                            wd_sum += wd;
                        }
                    }
                }
                if on {
                    let c_idx: usize = c_row + cx;
                    if c_count == 0 {
                        c_first = c_idx;
                    }
                    c_count += 1;
                    c_active[c_idx] = 1;
                    let d_tot: f64 = d_dir_sum + wl_sum + wr_sum + wu_sum + wd_sum;
                    if use_f32 {
                        c_weights_f32[c_idx] =
                            [wl_sum as f32, wr_sum as f32, wu_sum as f32, wd_sum as f32];
                        c_deg_f32[c_idx] = d_tot as f32;
                        if d_tot > 0.0 {
                            c_inv_deg_f32[c_idx] = (1.0 / d_tot) as f32;
                        }
                    } else {
                        c_weights[c_idx] = [wl_sum, wr_sum, wu_sum, wd_sum];
                        c_deg[c_idx] = d_tot;
                        if d_tot > 0.0 {
                            c_inv_deg[c_idx] = 1.0 / d_tot;
                        }
                    }
                }
            }
        }
        if c_count == 0 {
            break;
        }
        levels.push(PoissonLevel {
            bw: cw,
            bh: ch,
            active_count: c_count,
            first_active: c_first,
            active: c_active,
            deg: c_deg,
            inv_deg: c_inv_deg,
            weights: c_weights,
            deg_f32: c_deg_f32,
            inv_deg_f32: c_inv_deg_f32,
            weights_f32: c_weights_f32,
            full_interior_row: Vec::new(),
        });
    }
    levels
}

/// Subtract the arithmetic mean over active cells of `v` in `f64` for pure-Neumann subspace projection.
///
/// # Arguments
///
/// - `&PoissonLevel` - Level 0 grid topology and active count.
/// - `&mut [f64]` - Vector projected in place onto the zero-mean subspace.
fn poisson_project_zero_mean_f64(lvl: &PoissonLevel, v: &mut [f64]) {
    if lvl.active_count == 0 {
        return;
    }
    let stride: usize = lvl.bw + 2;
    let mut sum: f64 = 0.0;
    for gy in 1..=lvl.bh {
        let row_off: usize = gy * stride;
        for gx in 1..=lvl.bw {
            let idx: usize = row_off + gx;
            if lvl.active[idx] != 0 {
                sum += v[idx];
            }
        }
    }
    let mean: f64 = sum / lvl.active_count as f64;
    for gy in 1..=lvl.bh {
        let row_off: usize = gy * stride;
        for gx in 1..=lvl.bw {
            let idx: usize = row_off + gx;
            if lvl.active[idx] != 0 {
                v[idx] -= mean;
            }
        }
    }
}

/// Subtract the arithmetic mean over active cells of `v` in `f32` (with `f64` accumulator) for pure-Neumann projection.
///
/// # Arguments
///
/// - `&PoissonLevel` - Level 0 grid topology and active count.
/// - `&mut [f32]` - Vector projected in place onto the zero-mean subspace.
fn poisson_project_zero_mean_f32(lvl: &PoissonLevel, v: &mut [f32]) {
    if lvl.active_count == 0 {
        return;
    }
    let stride: usize = lvl.bw + 2;
    let mut sum: f64 = 0.0;
    for gy in 1..=lvl.bh {
        let row_off: usize = gy * stride;
        for gx in 1..=lvl.bw {
            let idx: usize = row_off + gx;
            if lvl.active[idx] != 0 {
                sum += f64::from(v[idx]);
            }
        }
    }
    let mean: f32 = (sum / lvl.active_count as f64) as f32;
    for gy in 1..=lvl.bh {
        let row_off: usize = gy * stride;
        for gx in 1..=lvl.bw {
            let idx: usize = row_off + gx;
            if lvl.active[idx] != 0 {
                v[idx] -= mean;
            }
        }
    }
}

/// Run Red-Black Gauss-Seidel relaxation sweeps on one `f64` Galerkin Poisson level.
///
/// # Arguments
///
/// - `&PoissonLevel` - Grid topology, diagonal, and coarse Galerkin coupling weights.
/// - `&mut [f64]` - Unknown field `u` (padded with zero sentinel ring).
/// - `&[f64]` - Right-hand side `b` (padded).
/// - `usize` - Number of Red+Black sweeps.
/// - `bool` - When `true`, sweep Black then Red (`[1, 0]`) for exact symmetry.
/// - `bool` - When `true`, add `+1.0` to `first_active`'s diagonal so a pure-Neumann coarsest level is SPD.
fn poisson_smooth_rb(
    lvl: &PoissonLevel,
    u: &mut [f64],
    b: &[f64],
    iters: usize,
    reverse: bool,
    pin_coarsest: bool,
) {
    let bw: usize = lvl.bw;
    let bh: usize = lvl.bh;
    let stride: usize = bw + 2;
    let weighted: bool = !lvl.weights.is_empty();
    let colors: [usize; 2] = if reverse { [1, 0] } else { [0, 1] };
    for _ in 0..iters {
        for color in colors {
            for gy in 1..=bh {
                let row_off: usize = gy * stride;
                let mut gx: usize = 1 + ((gy + color) & 1);
                while gx <= bw {
                    let idx: usize = row_off + gx;
                    if lvl.active[idx] != 0 {
                        let inv_d: f64 = if pin_coarsest && idx == lvl.first_active {
                            1.0 / (lvl.deg[idx] + 1.0)
                        } else {
                            lvl.inv_deg[idx]
                        };
                        if inv_d > 0.0 {
                            let nb: f64 = if weighted {
                                let wv: [f64; 4] = lvl.weights[idx];
                                wv[0] * u[idx - 1]
                                    + wv[1] * u[idx + 1]
                                    + wv[2] * u[idx - stride]
                                    + wv[3] * u[idx + stride]
                            } else {
                                u[idx - 1] + u[idx + 1] + u[idx - stride] + u[idx + stride]
                            };
                            u[idx] = (b[idx] + nb) * inv_d;
                        }
                    }
                    gx += 2;
                }
            }
        }
    }
}

/// Fuse fine `f64` residual computation and exact 2x2 Galerkin restriction (`R = P^T`, sum over each 2x2 block).
///
/// # Arguments
///
/// - `&PoissonLevel` - Fine grid topology.
/// - `&PoissonLevel` - Coarse grid topology.
/// - `&[f64]` - Fine unknown `u`.
/// - `&[f64]` - Fine right-hand side `b`.
/// - `&mut [f64]` - Coarse right-hand side buffer (overwritten).
fn poisson_restrict_residual(
    fine: &PoissonLevel,
    coarse: &PoissonLevel,
    u_fine: &[f64],
    b_fine: &[f64],
    b_coarse: &mut [f64],
) {
    let f_stride: usize = fine.bw + 2;
    let c_stride: usize = coarse.bw + 2;
    let weighted: bool = !fine.weights.is_empty();
    b_coarse.fill(0.0);
    for gy in 1..=fine.bh {
        let row_off: usize = gy * f_stride;
        let cy: usize = gy.div_ceil(2);
        let c_row: usize = cy * c_stride;
        for gx in 1..=fine.bw {
            let idx: usize = row_off + gx;
            if fine.active[idx] == 0 {
                continue;
            }
            let nb: f64 = if weighted {
                let wv: [f64; 4] = fine.weights[idx];
                wv[0] * u_fine[idx - 1]
                    + wv[1] * u_fine[idx + 1]
                    + wv[2] * u_fine[idx - f_stride]
                    + wv[3] * u_fine[idx + f_stride]
            } else {
                u_fine[idx - 1] + u_fine[idx + 1] + u_fine[idx - f_stride] + u_fine[idx + f_stride]
            };
            let res: f64 = b_fine[idx] - (fine.deg[idx] * u_fine[idx] - nb);
            b_coarse[c_row + gx.div_ceil(2)] += res;
        }
    }
}

/// Prolongate coarse `f64` correction via scaled 2x2 piecewise-constant aggregation (`u_fine += scale * P u_coarse`).
///
/// # Arguments
///
/// - `&PoissonLevel` - Fine grid topology.
/// - `&PoissonLevel` - Coarse grid topology.
/// - `&[f64]` - Coarse error grid `e_coarse`.
/// - `&mut [f64]` - Fine solution grid `u_fine` updated in place.
/// - `f64` - Brandt-Braess coarse-grid over-relaxation factor.
fn poisson_prolongate_add(
    fine: &PoissonLevel,
    coarse: &PoissonLevel,
    u_coarse: &[f64],
    u_fine: &mut [f64],
    scale: f64,
) {
    let f_stride: usize = fine.bw + 2;
    let c_stride: usize = coarse.bw + 2;
    for gy in 1..=fine.bh {
        let row_off: usize = gy * f_stride;
        let c_row: usize = gy.div_ceil(2) * c_stride;
        for gx in 1..=fine.bw {
            let idx: usize = row_off + gx;
            if fine.active[idx] != 0 {
                u_fine[idx] += scale * u_coarse[c_row + gx.div_ceil(2)];
            }
        }
    }
}

/// Execute one symmetric SPD 2x2 Galerkin W-cycle on the `f64` Poisson hierarchy starting at `lvl_idx`.
///
/// # Arguments
///
/// - `&[PoissonLevel]` - Full multi-grid hierarchy.
/// - `usize` - Current level index (`0` = finest).
/// - `&mut [Vec<f64>]` - Per-level unknown buffers `u`.
/// - `&mut [Vec<f64>]` - Per-level right-hand side buffers `b`.
/// - `bool` - When `true`, pin the coarsest level's first active cell for pure-Neumann SPD preconditioning.
fn poisson_wcycle(
    levels: &[PoissonLevel],
    lvl_idx: usize,
    u_all: &mut [Vec<f64>],
    b_all: &mut [Vec<f64>],
    pure_neumann: bool,
) {
    let lvl: &PoissonLevel = &levels[lvl_idx];
    if lvl_idx + 1 >= levels.len() {
        let half: usize = (POISSON_COARSE_ITERS / 2).max(1);
        poisson_smooth_rb(
            lvl,
            &mut u_all[lvl_idx],
            &b_all[lvl_idx],
            half,
            false,
            pure_neumann,
        );
        poisson_smooth_rb(
            lvl,
            &mut u_all[lvl_idx],
            &b_all[lvl_idx],
            half,
            true,
            pure_neumann,
        );
        return;
    }
    poisson_smooth_rb(
        lvl,
        &mut u_all[lvl_idx],
        &b_all[lvl_idx],
        POISSON_SMOOTH_ITERS,
        false,
        false,
    );
    let (b_left, b_right): (&mut [Vec<f64>], &mut [Vec<f64>]) = b_all.split_at_mut(lvl_idx + 1);
    poisson_restrict_residual(
        lvl,
        &levels[lvl_idx + 1],
        &u_all[lvl_idx],
        &b_left[lvl_idx],
        &mut b_right[0],
    );
    u_all[lvl_idx + 1].fill(0.0);
    poisson_wcycle(levels, lvl_idx + 1, u_all, b_all, pure_neumann);
    if lvl_idx + 2 < levels.len() {
        poisson_wcycle(levels, lvl_idx + 1, u_all, b_all, pure_neumann);
    }
    let (u_left, u_right): (&mut [Vec<f64>], &mut [Vec<f64>]) = u_all.split_at_mut(lvl_idx + 1);
    poisson_prolongate_add(
        lvl,
        &levels[lvl_idx + 1],
        &u_right[0],
        &mut u_left[lvl_idx],
        POISSON_GALERKIN_SCALE,
    );
    poisson_smooth_rb(
        lvl,
        &mut u_all[lvl_idx],
        &b_all[lvl_idx],
        POISSON_SMOOTH_ITERS,
        true,
        false,
    );
}

/// Compute true fine residual `r = b - A u` in `f64` across active cells on level 0 and return `max |r|`.
///
/// # Arguments
///
/// - `&PoissonLevel` - Finest level topology.
/// - `&[f64]` - Finest unknown `u`.
/// - `&[f64]` - Original right-hand side `b`.
/// - `&mut [f64]` - Output residual buffer `r_out`.
///
/// # Returns
///
/// - `f64` - Maximum absolute residual across all active masked pixels.
fn poisson_compute_residual_f64(
    lvl: &PoissonLevel,
    u: &[f64],
    b: &[f64],
    r_out: &mut [f64],
) -> f64 {
    let stride: usize = lvl.bw + 2;
    let mut max_r: f64 = 0.0;
    for gy in 1..=lvl.bh {
        let row_off: usize = gy * stride;
        for gx in 1..=lvl.bw {
            let idx: usize = row_off + gx;
            if lvl.active[idx] != 0 {
                let nb: f64 = u[idx - 1] + u[idx + 1] + u[idx - stride] + u[idx + stride];
                let rv: f64 = b[idx] - (lvl.deg[idx] * u[idx] - nb);
                r_out[idx] = rv;
                if rv.abs() > max_r {
                    max_r = rv.abs();
                }
            } else {
                r_out[idx] = 0.0;
            }
        }
    }
    max_r
}

/// Apply the discrete Laplacian `ap = A p` in `f64` and return the inner product `p^T A p`.
///
/// # Arguments
///
/// - `&PoissonLevel` - Finest level topology.
/// - `&[f64]` - Search direction `p`.
/// - `&mut [f64]` - Output buffer `ap = A p`.
///
/// # Returns
///
/// - `f64` - Scalar quadratic form `p^T A p`.
fn poisson_apply_a_f64(lvl: &PoissonLevel, p: &[f64], ap: &mut [f64]) -> f64 {
    let stride: usize = lvl.bw + 2;
    let mut pap: f64 = 0.0;
    for gy in 1..=lvl.bh {
        let row_off: usize = gy * stride;
        for gx in 1..=lvl.bw {
            let idx: usize = row_off + gx;
            if lvl.active[idx] != 0 {
                let nb: f64 = p[idx - 1] + p[idx + 1] + p[idx - stride] + p[idx + stride];
                let av: f64 = lvl.deg[idx] * p[idx] - nb;
                ap[idx] = av;
                pap += p[idx] * av;
            } else {
                ap[idx] = 0.0;
            }
        }
    }
    pap
}

/// Solve one RGB channel of the seamless Poisson blend in `f64` precision via Galerkin W-cycle MGCG.
///
/// # Arguments
///
/// - `&[f32]` - Flattened raw target RGBA floats (`w * h * 4`).
/// - `&[f32]` - Flattened raw source RGBA floats (`w * h * 4`).
/// - `&[PoissonLevel]` - Prebuilt 2x2 Galerkin multi-grid hierarchy.
/// - `(usize, usize, usize, usize, usize)` - Tuple `(w, h, bx0, by0, channel)`.
/// - `bool` - When `true`, solve mixed-gradient `u = f - t`; otherwise solve harmonic `v = f - s`.
/// - `bool` - When `true`, domain is pure-Neumann (zero-mean subspace projection active).
///
/// # Returns
///
/// - `Vec<f64>` - Converged field (`v = f - s` when `!mixed_gradients`, `u = f - t` when `mixed_gradients`).
fn solve_poisson_channel(
    raw_t: &[f32],
    raw_s: &[f32],
    levels: &[PoissonLevel],
    meta: (usize, usize, usize, usize, usize),
    mixed_gradients: bool,
    pure_neumann: bool,
) -> Vec<f64> {
    let (w, h, bx0, by0, ch): (usize, usize, usize, usize, usize) = meta;
    let fine: &PoissonLevel = &levels[0];
    let bw: usize = fine.bw;
    let bh: usize = fine.bh;
    let stride: usize = bw + 2;
    let cells: usize = stride * (bh + 2);
    let mut b0: Vec<f64> = vec![0.0; cells];
    let mut max_rhs: f64 = 0.0;
    if !mixed_gradients {
        for gy in 1..=bh {
            let y: usize = by0 + gy - 1;
            let row_off: usize = gy * stride;
            for gx in 1..=bw {
                let idx: usize = row_off + gx;
                if fine.active[idx] == 0 {
                    continue;
                }
                let x: usize = bx0 + gx - 1;
                let mut rhs: f64 = 0.0;
                if x > 0 && fine.active[idx - 1] == 0 {
                    let q_off: usize = (y * w + (x - 1)) * 4 + ch;
                    rhs += f64::from(sanitize_finite_f32(raw_t[q_off]))
                        - f64::from(sanitize_finite_f32(raw_s[q_off]));
                }
                if x + 1 < w && fine.active[idx + 1] == 0 {
                    let q_off: usize = (y * w + (x + 1)) * 4 + ch;
                    rhs += f64::from(sanitize_finite_f32(raw_t[q_off]))
                        - f64::from(sanitize_finite_f32(raw_s[q_off]));
                }
                if y > 0 && fine.active[idx - stride] == 0 {
                    let q_off: usize = ((y - 1) * w + x) * 4 + ch;
                    rhs += f64::from(sanitize_finite_f32(raw_t[q_off]))
                        - f64::from(sanitize_finite_f32(raw_s[q_off]));
                }
                if y + 1 < h && fine.active[idx + stride] == 0 {
                    let q_off: usize = ((y + 1) * w + x) * 4 + ch;
                    rhs += f64::from(sanitize_finite_f32(raw_t[q_off]))
                        - f64::from(sanitize_finite_f32(raw_s[q_off]));
                }
                if rhs != 0.0 {
                    b0[idx] = rhs;
                    if rhs.abs() > max_rhs {
                        max_rhs = rhs.abs();
                    }
                }
            }
        }
    } else {
        for gy in 1..=bh {
            let y: usize = by0 + gy - 1;
            for gx in 1..=bw {
                let idx: usize = gy * stride + gx;
                if fine.active[idx] == 0 {
                    continue;
                }
                let x: usize = bx0 + gx - 1;
                let p_off: usize = (y * w + x) * 4 + ch;
                let t_p: f64 = f64::from(sanitize_finite_f32(raw_t[p_off]));
                let s_p: f64 = f64::from(sanitize_finite_f32(raw_s[p_off]));
                let mut rhs: f64 = 0.0;
                if x > 0 {
                    let q_off: usize = (y * w + (x - 1)) * 4 + ch;
                    let dt: f64 = t_p - f64::from(sanitize_finite_f32(raw_t[q_off]));
                    let ds: f64 = s_p - f64::from(sanitize_finite_f32(raw_s[q_off]));
                    let g_pq: f64 = if dt.abs() > ds.abs() { dt } else { ds };
                    rhs += g_pq - dt;
                }
                if x + 1 < w {
                    let q_off: usize = (y * w + (x + 1)) * 4 + ch;
                    let dt: f64 = t_p - f64::from(sanitize_finite_f32(raw_t[q_off]));
                    let ds: f64 = s_p - f64::from(sanitize_finite_f32(raw_s[q_off]));
                    let g_pq: f64 = if dt.abs() > ds.abs() { dt } else { ds };
                    rhs += g_pq - dt;
                }
                if y > 0 {
                    let q_off: usize = ((y - 1) * w + x) * 4 + ch;
                    let dt: f64 = t_p - f64::from(sanitize_finite_f32(raw_t[q_off]));
                    let ds: f64 = s_p - f64::from(sanitize_finite_f32(raw_s[q_off]));
                    let g_pq: f64 = if dt.abs() > ds.abs() { dt } else { ds };
                    rhs += g_pq - dt;
                }
                if y + 1 < h {
                    let q_off: usize = ((y + 1) * w + x) * 4 + ch;
                    let dt: f64 = t_p - f64::from(sanitize_finite_f32(raw_t[q_off]));
                    let ds: f64 = s_p - f64::from(sanitize_finite_f32(raw_s[q_off]));
                    let g_pq: f64 = if dt.abs() > ds.abs() { dt } else { ds };
                    rhs += g_pq - dt;
                }
                b0[idx] = rhs;
                if rhs.abs() > max_rhs {
                    max_rhs = rhs.abs();
                }
            }
        }
    }
    if pure_neumann {
        poisson_project_zero_mean_f64(fine, &mut b0);
        max_rhs = 0.0;
        for &v in &b0 {
            if v.abs() > max_rhs {
                max_rhs = v.abs();
            }
        }
    }
    let mut sol: Vec<f64> = vec![0.0; cells];
    if max_rhs == 0.0 || !max_rhs.is_finite() {
        return sol;
    }
    let inv_scale: f64 = 1.0 / max_rhs;
    if !inv_scale.is_finite() {
        return sol;
    }
    for v in b0.iter_mut() {
        *v *= inv_scale;
    }
    let tol_norm: f64 = 1.0e-7_f64.min(2.0e-5 / max_rhs).max(1.0e-12);
    let mut u_all: Vec<Vec<f64>> = levels
        .iter()
        .map(|l: &PoissonLevel| vec![0.0; (l.bw + 2) * (l.bh + 2)])
        .collect();
    let mut b_all: Vec<Vec<f64>> = levels
        .iter()
        .map(|l: &PoissonLevel| vec![0.0; (l.bw + 2) * (l.bh + 2)])
        .collect();
    b_all[0].copy_from_slice(&b0);
    poisson_wcycle(levels, 0, &mut u_all, &mut b_all, pure_neumann);
    if pure_neumann {
        poisson_project_zero_mean_f64(fine, &mut u_all[0]);
    }
    let mut p_vec: Vec<f64> = u_all[0].clone();
    let mut ap_vec: Vec<f64> = vec![0.0; cells];
    let mut rz: f64 = b_all[0]
        .iter()
        .zip(u_all[0].iter())
        .map(|(&rv, &zv): (&f64, &f64)| rv * zv)
        .sum();
    for _ in 0..POISSON_MAX_VCYCLES {
        let pap: f64 = poisson_apply_a_f64(fine, &p_vec, &mut ap_vec);
        if pap <= 1.0e-30 {
            break;
        }
        let alpha: f64 = rz / pap;
        let mut max_r: f64 = 0.0;
        for idx in 0..cells {
            sol[idx] += alpha * p_vec[idx];
            let nr: f64 = b_all[0][idx] - alpha * ap_vec[idx];
            b_all[0][idx] = nr;
            if nr.abs() > max_r {
                max_r = nr.abs();
            }
        }
        if max_r <= tol_norm {
            let true_r: f64 = poisson_compute_residual_f64(fine, &sol, &b0, &mut ap_vec);
            if true_r <= tol_norm {
                break;
            }
            b_all[0].copy_from_slice(&ap_vec);
        }
        u_all[0].fill(0.0);
        poisson_wcycle(levels, 0, &mut u_all, &mut b_all, pure_neumann);
        if pure_neumann {
            poisson_project_zero_mean_f64(fine, &mut u_all[0]);
        }
        let rz_new: f64 = b_all[0]
            .iter()
            .zip(u_all[0].iter())
            .map(|(&rv, &zv): (&f64, &f64)| rv * zv)
            .sum();
        if rz_new <= 1.0e-30 || rz <= 1.0e-30 {
            break;
        }
        let beta: f64 = rz_new / rz;
        rz = rz_new;
        for (p_s, &z_s) in p_vec.iter_mut().zip(u_all[0].iter()) {
            *p_s = z_s + beta * *p_s;
        }
    }
    if pure_neumann {
        poisson_project_zero_mean_f64(fine, &mut sol);
    }
    for v in sol.iter_mut() {
        *v *= max_rhs;
    }
    sol
}

/// Run L2-resident `f32` Red-Black Gauss-Seidel sweeps on one Galerkin Poisson level with zero-branch level-0 fast path.
///
/// # Arguments
///
/// - `&PoissonLevel` - Grid topology, diagonal, and coarse Galerkin weights.
/// - `&mut [f32]` - Single-precision unknown field `u`.
/// - `&[f32]` - Single-precision right-hand side `b`.
/// - `usize` - Number of Red+Black sweeps.
/// - `bool` - When `true`, sweep Black then Red (`[1, 0]`) for exact SPD symmetry.
/// - `bool` - When `true`, add `+1.0` to `first_active`'s diagonal on a pure-Neumann coarsest level.
fn poisson_smooth_rb_f32(
    lvl: &PoissonLevel,
    u: &mut [f32],
    b: &[f32],
    iters: usize,
    reverse: bool,
    pin_coarsest: bool,
) {
    let bw: usize = lvl.bw;
    let bh: usize = lvl.bh;
    let stride: usize = bw + 2;
    let weighted: bool = !lvl.weights_f32.is_empty();
    let colors: [usize; 2] = if reverse { [1, 0] } else { [0, 1] };
    for _ in 0..iters {
        for color in colors {
            for gy in 1..=bh {
                let row_off: usize = gy * stride;
                let gx_start: usize = 1 + ((gy + color) & 1);
                if !weighted && !pin_coarsest && lvl.full_interior_row[gy] {
                    let b_row: &[f32] = &b[row_off..row_off + stride];
                    let (u_before, u_rest): (&mut [f32], &mut [f32]) = u.split_at_mut(row_off);
                    let (u_cur, u_after): (&mut [f32], &mut [f32]) = u_rest.split_at_mut(stride);
                    let u_prev: &[f32] = &u_before[row_off - stride..row_off];
                    let u_next: &[f32] = &u_after[..stride];
                    let mut gx: usize = gx_start;
                    while gx + 6 <= bw {
                        u_cur[gx] = 0.25
                            * (b_row[gx] + u_cur[gx - 1] + u_cur[gx + 1] + u_prev[gx] + u_next[gx]);
                        let g2: usize = gx + 2;
                        u_cur[g2] = 0.25
                            * (b_row[g2] + u_cur[g2 - 1] + u_cur[g2 + 1] + u_prev[g2] + u_next[g2]);
                        let g4: usize = gx + 4;
                        u_cur[g4] = 0.25
                            * (b_row[g4] + u_cur[g4 - 1] + u_cur[g4 + 1] + u_prev[g4] + u_next[g4]);
                        let g6: usize = gx + 6;
                        u_cur[g6] = 0.25
                            * (b_row[g6] + u_cur[g6 - 1] + u_cur[g6 + 1] + u_prev[g6] + u_next[g6]);
                        gx += 8;
                    }
                    while gx <= bw {
                        u_cur[gx] = 0.25
                            * (b_row[gx] + u_cur[gx - 1] + u_cur[gx + 1] + u_prev[gx] + u_next[gx]);
                        gx += 2;
                    }
                } else if !weighted {
                    let mut gx: usize = gx_start;
                    while gx <= bw {
                        let idx: usize = row_off + gx;
                        if lvl.active[idx] != 0 {
                            let inv_d: f32 = if pin_coarsest && idx == lvl.first_active {
                                1.0 / (lvl.deg_f32[idx] + 1.0)
                            } else {
                                lvl.inv_deg_f32[idx]
                            };
                            if inv_d > 0.0 {
                                u[idx] = (b[idx]
                                    + u[idx - 1]
                                    + u[idx + 1]
                                    + u[idx - stride]
                                    + u[idx + stride])
                                    * inv_d;
                            }
                        }
                        gx += 2;
                    }
                } else {
                    let mut gx: usize = gx_start;
                    while gx <= bw {
                        let idx: usize = row_off + gx;
                        if lvl.active[idx] != 0 {
                            let inv_d: f32 = if pin_coarsest && idx == lvl.first_active {
                                1.0 / (lvl.deg_f32[idx] + 1.0)
                            } else {
                                lvl.inv_deg_f32[idx]
                            };
                            if inv_d > 0.0 {
                                let wv: [f32; 4] = lvl.weights_f32[idx];
                                let nb: f32 = wv[0] * u[idx - 1]
                                    + wv[1] * u[idx + 1]
                                    + wv[2] * u[idx - stride]
                                    + wv[3] * u[idx + stride];
                                u[idx] = (b[idx] + nb) * inv_d;
                            }
                        }
                        gx += 2;
                    }
                }
            }
        }
    }
}

/// Fuse fine `f32` residual computation and exact 2x2 Galerkin restriction (`R = P^T`, zero scratch buffer).
///
/// # Arguments
///
/// - `&PoissonLevel` - Fine grid topology.
/// - `&PoissonLevel` - Coarse grid topology.
/// - `&[f32]` - Fine unknown `u`.
/// - `&[f32]` - Fine right-hand side `b`.
/// - `&mut [f32]` - Coarse right-hand side buffer (overwritten).
fn poisson_restrict_residual_f32(
    fine: &PoissonLevel,
    coarse: &PoissonLevel,
    u_fine: &[f32],
    b_fine: &[f32],
    b_coarse: &mut [f32],
) {
    let f_stride: usize = fine.bw + 2;
    let c_stride: usize = coarse.bw + 2;
    let weighted: bool = !fine.weights_f32.is_empty();
    b_coarse.fill(0.0);
    for gy in 1..=fine.bh {
        let row_off: usize = gy * f_stride;
        let cy: usize = gy.div_ceil(2);
        let c_off: usize = cy * c_stride;
        let bc_row: &mut [f32] = &mut b_coarse[c_off..c_off + c_stride];
        let u_prev: &[f32] = &u_fine[row_off - f_stride..row_off];
        let u_cur: &[f32] = &u_fine[row_off..row_off + f_stride];
        let u_next: &[f32] = &u_fine[row_off + f_stride..row_off + 2 * f_stride];
        let b_cur: &[f32] = &b_fine[row_off..row_off + f_stride];
        if !weighted && fine.full_interior_row[gy] {
            let mut gx: usize = 1;
            let mut cx: usize = 1;
            while gx < fine.bw {
                let r0: f32 = b_cur[gx]
                    - (4.0 * u_cur[gx] - (u_cur[gx - 1] + u_cur[gx + 1] + u_prev[gx] + u_next[gx]));
                let g1: usize = gx + 1;
                let r1: f32 = b_cur[g1]
                    - (4.0 * u_cur[g1] - (u_cur[g1 - 1] + u_cur[g1 + 1] + u_prev[g1] + u_next[g1]));
                bc_row[cx] += r0 + r1;
                gx += 2;
                cx += 1;
            }
            if gx <= fine.bw {
                let r0: f32 = b_cur[gx]
                    - (4.0 * u_cur[gx] - (u_cur[gx - 1] + u_cur[gx + 1] + u_prev[gx] + u_next[gx]));
                bc_row[cx] += r0;
            }
        } else if !weighted {
            let act_row: &[u8] = &fine.active[row_off..row_off + f_stride];
            let deg_row: &[f32] = &fine.deg_f32[row_off..row_off + f_stride];
            for gx in 1..=fine.bw {
                if act_row[gx] != 0 {
                    let nb: f32 = u_cur[gx - 1] + u_cur[gx + 1] + u_prev[gx] + u_next[gx];
                    bc_row[gx.div_ceil(2)] += b_cur[gx] - (deg_row[gx] * u_cur[gx] - nb);
                }
            }
        } else {
            let act_row: &[u8] = &fine.active[row_off..row_off + f_stride];
            let deg_row: &[f32] = &fine.deg_f32[row_off..row_off + f_stride];
            let w_row: &[[f32; 4]] = &fine.weights_f32[row_off..row_off + f_stride];
            for gx in 1..=fine.bw {
                if act_row[gx] != 0 {
                    let wv: [f32; 4] = w_row[gx];
                    let nb: f32 = wv[0] * u_cur[gx - 1]
                        + wv[1] * u_cur[gx + 1]
                        + wv[2] * u_prev[gx]
                        + wv[3] * u_next[gx];
                    bc_row[gx.div_ceil(2)] += b_cur[gx] - (deg_row[gx] * u_cur[gx] - nb);
                }
            }
        }
    }
}

/// Prolongate coarse `f32` correction via scaled 2x2 piecewise-constant aggregation (`u_fine += scale * P u_coarse`).
///
/// # Arguments
///
/// - `&PoissonLevel` - Fine grid topology.
/// - `&PoissonLevel` - Coarse grid topology.
/// - `&[f32]` - Coarse error grid `e_coarse`.
/// - `&mut [f32]` - Fine solution grid `u_fine` updated in place.
/// - `f32` - Brandt-Braess coarse-grid over-relaxation factor.
fn poisson_prolongate_add_f32(
    fine: &PoissonLevel,
    coarse: &PoissonLevel,
    u_coarse: &[f32],
    u_fine: &mut [f32],
    scale: f32,
) {
    let f_stride: usize = fine.bw + 2;
    let c_stride: usize = coarse.bw + 2;
    let has_full: bool = !fine.full_interior_row.is_empty();
    for gy in 1..=fine.bh {
        let row_off: usize = gy * f_stride;
        let c_off: usize = gy.div_ceil(2) * c_stride;
        let c_row: &[f32] = &u_coarse[c_off..c_off + c_stride];
        let uf_row: &mut [f32] = &mut u_fine[row_off..row_off + f_stride];
        if has_full && fine.full_interior_row[gy] {
            let mut gx: usize = 1;
            let mut cx: usize = 1;
            while gx < fine.bw {
                let add: f32 = scale * c_row[cx];
                uf_row[gx] += add;
                uf_row[gx + 1] += add;
                gx += 2;
                cx += 1;
            }
            if gx <= fine.bw {
                uf_row[gx] += scale * c_row[cx];
            }
        } else {
            let act_row: &[u8] = &fine.active[row_off..row_off + f_stride];
            for gx in 1..=fine.bw {
                if act_row[gx] != 0 {
                    uf_row[gx] += scale * c_row[gx.div_ceil(2)];
                }
            }
        }
    }
}

/// Execute one symmetric SPD 2x2 Galerkin W-cycle on the `f32` Poisson hierarchy starting at `lvl_idx`.
///
/// # Arguments
///
/// - `&[PoissonLevel]` - Full multi-grid hierarchy.
/// - `usize` - Current level index (`0` = finest).
/// - `&mut [Vec<f32>]` - Per-level unknown buffers `u`.
/// - `&mut [Vec<f32>]` - Per-level right-hand side buffers `b`.
/// - `bool` - When `true`, pin the coarsest level's first active cell for pure-Neumann SPD preconditioning.
fn poisson_wcycle_f32(
    levels: &[PoissonLevel],
    lvl_idx: usize,
    u_all: &mut [Vec<f32>],
    b_all: &mut [Vec<f32>],
    pure_neumann: bool,
) {
    let lvl: &PoissonLevel = &levels[lvl_idx];
    if lvl_idx + 1 >= levels.len() {
        let half: usize = (POISSON_COARSE_ITERS / 2).max(1);
        poisson_smooth_rb_f32(
            lvl,
            &mut u_all[lvl_idx],
            &b_all[lvl_idx],
            half,
            false,
            pure_neumann,
        );
        poisson_smooth_rb_f32(
            lvl,
            &mut u_all[lvl_idx],
            &b_all[lvl_idx],
            half,
            true,
            pure_neumann,
        );
        return;
    }
    poisson_smooth_rb_f32(
        lvl,
        &mut u_all[lvl_idx],
        &b_all[lvl_idx],
        POISSON_SMOOTH_ITERS,
        false,
        false,
    );
    let (b_left, b_right): (&mut [Vec<f32>], &mut [Vec<f32>]) = b_all.split_at_mut(lvl_idx + 1);
    poisson_restrict_residual_f32(
        lvl,
        &levels[lvl_idx + 1],
        &u_all[lvl_idx],
        &b_left[lvl_idx],
        &mut b_right[0],
    );
    u_all[lvl_idx + 1].fill(0.0);
    poisson_wcycle_f32(levels, lvl_idx + 1, u_all, b_all, pure_neumann);
    if lvl_idx + 2 < levels.len() {
        poisson_wcycle_f32(levels, lvl_idx + 1, u_all, b_all, pure_neumann);
    }
    let (u_left, u_right): (&mut [Vec<f32>], &mut [Vec<f32>]) = u_all.split_at_mut(lvl_idx + 1);
    poisson_prolongate_add_f32(
        lvl,
        &levels[lvl_idx + 1],
        &u_right[0],
        &mut u_left[lvl_idx],
        POISSON_GALERKIN_SCALE as f32,
    );
    poisson_smooth_rb_f32(
        lvl,
        &mut u_all[lvl_idx],
        &b_all[lvl_idx],
        POISSON_SMOOTH_ITERS,
        true,
        false,
    );
}

/// Compute true fine residual `r = b - A u` in `f32` across active cells on level 0 and return `max |r|`.
///
/// # Arguments
///
/// - `&PoissonLevel` - Finest level topology.
/// - `&[f32]` - Finest unknown `u`.
/// - `&[f32]` - Original right-hand side `b`.
/// - `&mut [f32]` - Output residual buffer `r_out`.
///
/// # Returns
///
/// - `f32` - Maximum absolute residual across all active masked pixels.
fn poisson_compute_residual_f32(
    lvl: &PoissonLevel,
    u: &[f32],
    b: &[f32],
    r_out: &mut [f32],
) -> f32 {
    let stride: usize = lvl.bw + 2;
    let mut max_r: f32 = 0.0;
    for gy in 1..=lvl.bh {
        let row_off: usize = gy * stride;
        let u_prev: &[f32] = &u[row_off - stride..row_off];
        let u_cur: &[f32] = &u[row_off..row_off + stride];
        let u_next: &[f32] = &u[row_off + stride..row_off + 2 * stride];
        let b_cur: &[f32] = &b[row_off..row_off + stride];
        let r_cur: &mut [f32] = &mut r_out[row_off..row_off + stride];
        if lvl.full_interior_row[gy] {
            for gx in 1..=lvl.bw {
                let nb: f32 = u_cur[gx - 1] + u_cur[gx + 1] + u_prev[gx] + u_next[gx];
                let rv: f32 = b_cur[gx] - (4.0 * u_cur[gx] - nb);
                r_cur[gx] = rv;
                if rv.abs() > max_r {
                    max_r = rv.abs();
                }
            }
        } else {
            let act_row: &[u8] = &lvl.active[row_off..row_off + stride];
            let deg_row: &[f32] = &lvl.deg_f32[row_off..row_off + stride];
            for gx in 1..=lvl.bw {
                if act_row[gx] != 0 {
                    let nb: f32 = u_cur[gx - 1] + u_cur[gx + 1] + u_prev[gx] + u_next[gx];
                    let rv: f32 = b_cur[gx] - (deg_row[gx] * u_cur[gx] - nb);
                    r_cur[gx] = rv;
                    if rv.abs() > max_r {
                        max_r = rv.abs();
                    }
                } else {
                    r_cur[gx] = 0.0;
                }
            }
        }
    }
    max_r
}

/// Apply the discrete Laplacian `ap = A p` in `f32` and accumulate `p^T A p` in `f64` precision.
///
/// # Arguments
///
/// - `&PoissonLevel` - Finest level topology.
/// - `&[f32]` - Search direction `p`.
/// - `&mut [f32]` - Output buffer `ap = A p`.
///
/// # Returns
///
/// - `f64` - Scalar quadratic form `p^T A p`.
fn poisson_apply_a_f32(lvl: &PoissonLevel, p: &[f32], ap: &mut [f32]) -> f64 {
    let stride: usize = lvl.bw + 2;
    let mut pap: f64 = 0.0;
    for gy in 1..=lvl.bh {
        let row_off: usize = gy * stride;
        let p_prev: &[f32] = &p[row_off - stride..row_off];
        let p_cur: &[f32] = &p[row_off..row_off + stride];
        let p_next: &[f32] = &p[row_off + stride..row_off + 2 * stride];
        let ap_cur: &mut [f32] = &mut ap[row_off..row_off + stride];
        if lvl.full_interior_row[gy] {
            let mut row_dot: f64 = 0.0;
            for gx in 1..=lvl.bw {
                let nb: f32 = p_cur[gx - 1] + p_cur[gx + 1] + p_prev[gx] + p_next[gx];
                let av: f32 = 4.0 * p_cur[gx] - nb;
                ap_cur[gx] = av;
                row_dot += f64::from(p_cur[gx]) * f64::from(av);
            }
            pap += row_dot;
        } else {
            let act_row: &[u8] = &lvl.active[row_off..row_off + stride];
            let deg_row: &[f32] = &lvl.deg_f32[row_off..row_off + stride];
            let mut row_dot: f64 = 0.0;
            for gx in 1..=lvl.bw {
                if act_row[gx] != 0 {
                    let nb: f32 = p_cur[gx - 1] + p_cur[gx + 1] + p_prev[gx] + p_next[gx];
                    let av: f32 = deg_row[gx] * p_cur[gx] - nb;
                    ap_cur[gx] = av;
                    row_dot += f64::from(p_cur[gx]) * f64::from(av);
                } else {
                    ap_cur[gx] = 0.0;
                }
            }
            pap += row_dot;
        }
    }
    pap
}

/// Solve one RGB channel of the seamless Poisson blend in L2-resident `f32` precision via unit-normalized Galerkin W-cycle MGCG.
///
/// # Arguments
///
/// - `&[f32]` - Flattened raw target RGBA floats (`w * h * 4`).
/// - `&[f32]` - Flattened raw source RGBA floats (`w * h * 4`).
/// - `&[PoissonLevel]` - Prebuilt 2x2 Galerkin multi-grid hierarchy.
/// - `(usize, usize, usize, usize, usize)` - Tuple `(w, h, bx0, by0, channel)`.
/// - `bool` - When `true`, solve mixed-gradient `u = f - t`; otherwise solve harmonic `v = f - s`.
/// - `bool` - When `true`, domain is pure-Neumann (zero-mean subspace projection active).
/// - `f32` - Peak finite signal magnitude across the masked bounding box.
///
/// # Returns
///
/// - `Option<Vec<f32>>` - Converged field or `None` when low-curvature conditioning requires `f64` fallback.
fn solve_poisson_channel_f32(
    raw_t: &[f32],
    raw_s: &[f32],
    levels: &[PoissonLevel],
    meta: (usize, usize, usize, usize, usize),
    mixed_gradients: bool,
    pure_neumann: bool,
    max_abs: f32,
) -> Option<Vec<f32>> {
    let (w, h, bx0, by0, ch): (usize, usize, usize, usize, usize) = meta;
    let fine: &PoissonLevel = &levels[0];
    let bw: usize = fine.bw;
    let bh: usize = fine.bh;
    let stride: usize = bw + 2;
    let cells: usize = stride * (bh + 2);
    let mut b0: Vec<f32> = vec![0.0; cells];
    let mut max_rhs: f32 = 0.0;
    if !mixed_gradients {
        for gy in 1..=bh {
            let y: usize = by0 + gy - 1;
            let row_off: usize = gy * stride;
            for gx in 1..=bw {
                let idx: usize = row_off + gx;
                if fine.active[idx] == 0 {
                    continue;
                }
                let x: usize = bx0 + gx - 1;
                let mut rhs: f32 = 0.0;
                if x > 0 && fine.active[idx - 1] == 0 {
                    let q_off: usize = (y * w + (x - 1)) * 4 + ch;
                    rhs += sanitize_finite_f32(raw_t[q_off]) - sanitize_finite_f32(raw_s[q_off]);
                }
                if x + 1 < w && fine.active[idx + 1] == 0 {
                    let q_off: usize = (y * w + (x + 1)) * 4 + ch;
                    rhs += sanitize_finite_f32(raw_t[q_off]) - sanitize_finite_f32(raw_s[q_off]);
                }
                if y > 0 && fine.active[idx - stride] == 0 {
                    let q_off: usize = ((y - 1) * w + x) * 4 + ch;
                    rhs += sanitize_finite_f32(raw_t[q_off]) - sanitize_finite_f32(raw_s[q_off]);
                }
                if y + 1 < h && fine.active[idx + stride] == 0 {
                    let q_off: usize = ((y + 1) * w + x) * 4 + ch;
                    rhs += sanitize_finite_f32(raw_t[q_off]) - sanitize_finite_f32(raw_s[q_off]);
                }
                if rhs != 0.0 {
                    b0[idx] = rhs;
                    if rhs.abs() > max_rhs {
                        max_rhs = rhs.abs();
                    }
                }
            }
        }
    } else {
        for gy in 1..=bh {
            let y: usize = by0 + gy - 1;
            for gx in 1..=bw {
                let idx: usize = gy * stride + gx;
                if fine.active[idx] == 0 {
                    continue;
                }
                let x: usize = bx0 + gx - 1;
                let p_off: usize = (y * w + x) * 4 + ch;
                let t_p: f32 = sanitize_finite_f32(raw_t[p_off]);
                let s_p: f32 = sanitize_finite_f32(raw_s[p_off]);
                let mut rhs: f32 = 0.0;
                if x > 0 {
                    let q_off: usize = (y * w + (x - 1)) * 4 + ch;
                    let dt: f32 = t_p - sanitize_finite_f32(raw_t[q_off]);
                    let ds: f32 = s_p - sanitize_finite_f32(raw_s[q_off]);
                    let g_pq: f32 = if dt.abs() > ds.abs() { dt } else { ds };
                    rhs += g_pq - dt;
                }
                if x + 1 < w {
                    let q_off: usize = (y * w + (x + 1)) * 4 + ch;
                    let dt: f32 = t_p - sanitize_finite_f32(raw_t[q_off]);
                    let ds: f32 = s_p - sanitize_finite_f32(raw_s[q_off]);
                    let g_pq: f32 = if dt.abs() > ds.abs() { dt } else { ds };
                    rhs += g_pq - dt;
                }
                if y > 0 {
                    let q_off: usize = ((y - 1) * w + x) * 4 + ch;
                    let dt: f32 = t_p - sanitize_finite_f32(raw_t[q_off]);
                    let ds: f32 = s_p - sanitize_finite_f32(raw_s[q_off]);
                    let g_pq: f32 = if dt.abs() > ds.abs() { dt } else { ds };
                    rhs += g_pq - dt;
                }
                if y + 1 < h {
                    let q_off: usize = ((y + 1) * w + x) * 4 + ch;
                    let dt: f32 = t_p - sanitize_finite_f32(raw_t[q_off]);
                    let ds: f32 = s_p - sanitize_finite_f32(raw_s[q_off]);
                    let g_pq: f32 = if dt.abs() > ds.abs() { dt } else { ds };
                    rhs += g_pq - dt;
                }
                b0[idx] = rhs;
                if rhs.abs() > max_rhs {
                    max_rhs = rhs.abs();
                }
            }
        }
    }
    if pure_neumann {
        poisson_project_zero_mean_f32(fine, &mut b0);
        max_rhs = 0.0;
        for &v in &b0 {
            if v.abs() > max_rhs {
                max_rhs = v.abs();
            }
        }
    }
    let mut sol: Vec<f32> = vec![0.0; cells];
    if max_rhs == 0.0 {
        return Some(sol);
    }
    if !max_rhs.is_finite() || max_rhs < 1.0e-3 * max_abs {
        return None;
    }
    let inv_scale: f32 = 1.0 / max_rhs;
    if !inv_scale.is_finite() {
        return None;
    }
    for v in b0.iter_mut() {
        *v *= inv_scale;
    }
    let tol_norm: f32 = 2.0e-5_f32.min(3.0e-5 / max_rhs).max(2.0e-6);
    let mut u_all: Vec<Vec<f32>> = levels
        .iter()
        .map(|l: &PoissonLevel| vec![0.0; (l.bw + 2) * (l.bh + 2)])
        .collect();
    let mut b_all: Vec<Vec<f32>> = levels
        .iter()
        .map(|l: &PoissonLevel| vec![0.0; (l.bw + 2) * (l.bh + 2)])
        .collect();
    b_all[0].copy_from_slice(&b0);
    poisson_wcycle_f32(levels, 0, &mut u_all, &mut b_all, pure_neumann);
    if pure_neumann {
        poisson_project_zero_mean_f32(fine, &mut u_all[0]);
    }
    let mut p_vec: Vec<f32> = u_all[0].clone();
    let mut ap_vec: Vec<f32> = vec![0.0; cells];
    let mut rz: f64 = b_all[0]
        .iter()
        .zip(u_all[0].iter())
        .map(|(&rv, &zv): (&f32, &f32)| f64::from(rv) * f64::from(zv))
        .sum();
    let mut converged: bool = false;
    for _ in 0..POISSON_MAX_VCYCLES {
        let pap: f64 = poisson_apply_a_f32(fine, &p_vec, &mut ap_vec);
        if pap <= 1.0e-30 {
            break;
        }
        let alpha: f32 = (rz / pap) as f32;
        let mut max_r: f32 = 0.0;
        for idx in 0..cells {
            sol[idx] += alpha * p_vec[idx];
            let nr: f32 = b_all[0][idx] - alpha * ap_vec[idx];
            b_all[0][idx] = nr;
            if nr.abs() > max_r {
                max_r = nr.abs();
            }
        }
        if max_r <= tol_norm {
            let true_r: f32 = poisson_compute_residual_f32(fine, &sol, &b0, &mut ap_vec);
            if true_r <= tol_norm {
                converged = true;
                break;
            }
            b_all[0].copy_from_slice(&ap_vec);
        }
        u_all[0].fill(0.0);
        poisson_wcycle_f32(levels, 0, &mut u_all, &mut b_all, pure_neumann);
        if pure_neumann {
            poisson_project_zero_mean_f32(fine, &mut u_all[0]);
        }
        let rz_new: f64 = b_all[0]
            .iter()
            .zip(u_all[0].iter())
            .map(|(&rv, &zv): (&f32, &f32)| f64::from(rv) * f64::from(zv))
            .sum();
        if rz_new <= 1.0e-30 || rz <= 1.0e-30 {
            break;
        }
        let beta: f32 = (rz_new / rz) as f32;
        rz = rz_new;
        for (p_s, &z_s) in p_vec.iter_mut().zip(u_all[0].iter()) {
            *p_s = z_s + beta * *p_s;
        }
    }
    if !converged {
        return None;
    }
    if pure_neumann {
        poisson_project_zero_mean_f32(fine, &mut sol);
    }
    for v in sol.iter_mut() {
        *v *= max_rhs;
    }
    Some(sol)
}

/// Seamlessly blend `source` into `target` inside `mask` using a 2x2 Galerkin W-cycle MGCG Poisson solver.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Destination target image providing Dirichlet boundary values outside `mask`.
/// - `&Rgba32FImage` - Source image providing guidance gradients inside `mask`.
/// - `&[bool]` - Row-major edit domain mask (`len == width * height`).
/// - `bool` - When `true`, preserve larger-magnitude gradients from either `target` or `source`.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Seamlessly blended RGBA32F image or dimension error.
pub(crate) fn solve_poisson_blend_rgba_inner(
    target: &Rgba32FImage,
    source: &Rgba32FImage,
    mask: &[bool],
    mixed_gradients: bool,
) -> Result<Rgba32FImage, String> {
    let (w_u, h_u): (u32, u32) = target.dimensions();
    let empty_dim: bool = w_u == 0 || h_u == 0;
    if empty_dim || source.dimensions() != (w_u, h_u) {
        return Err(ERROR_IMAGE_DIM_MISMATCH.to_owned());
    }
    let w: usize = w_u as usize;
    let h: usize = h_u as usize;
    let n: usize = w * h;
    if mask.len() != n {
        return Err(ERROR_PLANE_MISMATCH.to_owned());
    }
    let mut min_x: usize = w;
    let mut max_x: usize = 0;
    let mut min_y: usize = h;
    let mut max_y: usize = 0;
    let mut any_masked: bool = false;
    let mut any_unmasked: bool = false;
    for y in 0..h {
        let off: usize = y * w;
        for x in 0..w {
            if mask[off + x] {
                any_masked = true;
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            } else {
                any_unmasked = true;
            }
        }
    }
    if !any_masked {
        return sanitize_rgba_identity(target);
    }
    let raw_t: &[f32] = target.as_raw();
    let raw_s: &[f32] = source.as_raw();
    if !any_unmasked && !mixed_gradients {
        let mut out_raw: Vec<f32> = vec![0.0; n * 4];
        for i in 0..n {
            let base: usize = i * 4;
            out_raw[base] = sanitize_finite_f32(raw_s[base]);
            out_raw[base + 1] = sanitize_finite_f32(raw_s[base + 1]);
            out_raw[base + 2] = sanitize_finite_f32(raw_s[base + 2]);
            out_raw[base + 3] = sanitize_finite_f32(raw_t[base + 3]).clamp(0.0, 1.0);
        }
        return Rgba32FImage::from_raw(w_u, h_u, out_raw)
            .ok_or_else(|| ERROR_IMAGE_DIM_MISMATCH.to_owned());
    }
    let pure_neumann: bool = !any_unmasked;
    let bw: usize = max_x - min_x + 1;
    let bh: usize = max_y - min_y + 1;
    let mut max_abs: f32 = 0.0;
    let pad_x0: usize = min_x.saturating_sub(1);
    let pad_x1: usize = (max_x + 1).min(w - 1);
    let pad_y0: usize = min_y.saturating_sub(1);
    let pad_y1: usize = (max_y + 1).min(h - 1);
    for y in pad_y0..=pad_y1 {
        let row_base: usize = (y * w + pad_x0) * 4;
        let row_end: usize = (y * w + pad_x1 + 1) * 4;
        for (&tv, &sv) in raw_t[row_base..row_end]
            .iter()
            .zip(raw_s[row_base..row_end].iter())
        {
            let st: f32 = sanitize_finite_f32(tv).abs();
            let ss: f32 = sanitize_finite_f32(sv).abs();
            let m: f32 = st.max(ss);
            if m > max_abs {
                max_abs = m;
            }
        }
    }
    let use_f32: bool = (1.0e-2..=64.0).contains(&max_abs);
    let levels: Vec<PoissonLevel> =
        build_poisson_hierarchy(mask, (w, h, min_x, min_y, bw, bh), use_f32);
    let mut out_raw: Vec<f32> = vec![0.0; n * 4];
    let dst_px: &mut [[f32; 4]] = out_raw.as_chunks_mut::<4>().0;
    let src_t_px: &[[f32; 4]] = raw_t.as_chunks::<4>().0;
    if n >= MATH_PAR_THRESHOLD {
        dst_px
            .par_chunks_mut(SWIZZLE_PAR_CHUNK)
            .zip(src_t_px.par_chunks(SWIZZLE_PAR_CHUNK))
            .for_each(|(dc, sc): (&mut [[f32; 4]], &[[f32; 4]])| {
                for (d, s) in dc.iter_mut().zip(sc.iter()) {
                    *d = [
                        sanitize_finite_f32(s[0]),
                        sanitize_finite_f32(s[1]),
                        sanitize_finite_f32(s[2]),
                        sanitize_finite_f32(s[3]).clamp(0.0, 1.0),
                    ];
                }
            });
    } else {
        for (d, s) in dst_px.iter_mut().zip(src_t_px.iter()) {
            *d = [
                sanitize_finite_f32(s[0]),
                sanitize_finite_f32(s[1]),
                sanitize_finite_f32(s[2]),
                sanitize_finite_f32(s[3]).clamp(0.0, 1.0),
            ];
        }
    }
    let fine: &PoissonLevel = &levels[0];
    let stride: usize = bw + 2;
    let base_raw: &[f32] = if mixed_gradients { raw_t } else { raw_s };
    let mut need_f64: bool = !use_f32;
    if use_f32 {
        let maybe_f32: Vec<Option<Vec<f32>>> = [0_usize, 1, 2]
            .into_par_iter()
            .map(|ch: usize| {
                solve_poisson_channel_f32(
                    raw_t,
                    raw_s,
                    &levels,
                    (w, h, min_x, min_y, ch),
                    mixed_gradients,
                    pure_neumann,
                    max_abs,
                )
            })
            .collect();
        if maybe_f32.iter().all(|s: &Option<Vec<f32>>| s.is_some()) {
            for gy in 1..=bh {
                let y: usize = min_y + gy - 1;
                let g_row: usize = gy * stride;
                for gx in 1..=bw {
                    let g_idx: usize = g_row + gx;
                    if fine.active[g_idx] == 0 {
                        continue;
                    }
                    let x: usize = min_x + gx - 1;
                    let base: usize = (y * w + x) * 4;
                    for (ch, opt_sol) in maybe_f32.iter().enumerate() {
                        if let Some(sol) = opt_sol {
                            out_raw[base + ch] =
                                sanitize_finite_f32(base_raw[base + ch]) + sol[g_idx];
                        }
                    }
                }
            }
        } else {
            need_f64 = true;
        }
    }
    if need_f64 {
        let owned_f64: Option<Vec<PoissonLevel>> = if use_f32 {
            Some(build_poisson_hierarchy(
                mask,
                (w, h, min_x, min_y, bw, bh),
                false,
            ))
        } else {
            None
        };
        let levels_f64: &[PoissonLevel] = match &owned_f64 {
            Some(v) => v,
            None => &levels,
        };
        let solutions: Vec<Vec<f64>> = [0_usize, 1, 2]
            .into_par_iter()
            .map(|ch: usize| {
                solve_poisson_channel(
                    raw_t,
                    raw_s,
                    levels_f64,
                    (w, h, min_x, min_y, ch),
                    mixed_gradients,
                    pure_neumann,
                )
            })
            .collect();
        for gy in 1..=bh {
            let y: usize = min_y + gy - 1;
            let g_row: usize = gy * stride;
            for gx in 1..=bw {
                let g_idx: usize = g_row + gx;
                if fine.active[g_idx] == 0 {
                    continue;
                }
                let x: usize = min_x + gx - 1;
                let base: usize = (y * w + x) * 4;
                for (ch, sol) in solutions.iter().enumerate() {
                    let b_v: f64 = f64::from(sanitize_finite_f32(base_raw[base + ch]));
                    out_raw[base + ch] = saturate_f64_to_f32(b_v + sol[g_idx]);
                }
            }
        }
    }
    Rgba32FImage::from_raw(w_u, h_u, out_raw).ok_or_else(|| ERROR_IMAGE_DIM_MISMATCH.to_owned())
}
