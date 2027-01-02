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
