use super::*;

/// Streams six coverage-aware luminance wavelet bands into one correction plane.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear straight-alpha source image.
/// - `[f32; 6]` - Additive detail gains per scale.
/// - `[f32; 6]` - Robust noise multipliers per scale.
/// - `f32` - Local-range guard blend.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Filtered image or a validation/allocation error.
pub(crate) fn apply_luma_wavelets(
    image: &Rgba32FImage,
    gains: [f32; 6],
    noise: [f32; 6],
    guard: f32,
) -> Result<Rgba32FImage, String> {
    apply_luma_wavelets_mode(image, gains, noise, guard, false)
}

/// Filters six coverage-aware luminance wavelet bands while preserving OKLab hue.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear straight-alpha source image.
/// - `[f32; 6]` - Additive detail gains per scale.
/// - `[f32; 6]` - Robust noise multipliers per scale.
/// - `f32` - Local-range guard blend.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Filtered image or a validation/allocation error.
pub(crate) fn apply_luma_wavelets_oklab(
    image: &Rgba32FImage,
    gains: [f32; 6],
    noise: [f32; 6],
    guard: f32,
) -> Result<Rgba32FImage, String> {
    apply_luma_wavelets_mode(image, gains, noise, guard, true)
}

/// Executes luminance wavelet filtering with either additive or OKLab reconstruction.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear straight-alpha source image.
/// - `[f32; 6]` - Additive detail gains per scale.
/// - `[f32; 6]` - Robust noise multipliers per scale.
/// - `f32` - Local-range guard blend.
/// - `bool` - Use OKLab chroma-preserving reconstruction when true.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Filtered image or an error.
fn apply_luma_wavelets_mode(
    image: &Rgba32FImage,
    gains: [f32; 6],
    noise: [f32; 6],
    guard: f32,
    oklab_chroma: bool,
) -> Result<Rgba32FImage, String> {
    validate(image, gains, noise, guard)?;
    let last: usize = (0..LEVELS)
        .rev()
        .find(|index: &usize| gains[*index] != 0.0 || noise[*index] != 0.0)
        .map_or(0, |index: usize| index + 1);
    if last == 0 {
        return try_clone_image(image);
    }
    let (width, height): (u32, u32) = image.dimensions();
    let width_usize: usize = width as usize;
    let height_usize: usize = height as usize;
    let height_i64: i64 = i64::from(height);
    let width_i64: i64 = i64::from(width);
    let count: usize = width_usize * height_usize;
    let src_pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..count];
    let visible: usize = count_visible(src_pixels);
    if visible == 0 {
        return try_clone_image(image);
    }
    let mut states: Vec<[f64; 3]> = initial_state(src_pixels, count)?;
    let indices: Vec<usize> = if noise == [0.0; LEVELS] {
        Vec::new()
    } else {
        sample_indices(src_pixels, visible)?
    };
    let mut samples: Vec<f64> = Vec::new();
    if samples.try_reserve_exact(indices.len()).is_err() {
        return Err(ERROR_BUFFER.to_owned());
    }
    samples.resize(indices.len(), 0.0);
    let mut horizontal: Vec<[f64; 2]> = scratch_plane(count)?;
    let k0: f64 = KERNEL[0];
    let k1: f64 = KERNEL[1];
    let k2: f64 = KERNEL[2];
    for level in 0..last {
        let dilation: usize = 1 << level;
        let dilation_i64: i64 = dilation as i64;
        let d2: usize = dilation * 2;
        let left_end: usize = d2.min(width_usize);
        let right_start: usize = width_usize.saturating_sub(d2).max(left_end);
        parallel_rows(
            &mut horizontal,
            width_usize,
            |y: usize, row: &mut [[f64; 2]]| {
                let src_row: &[[f64; 3]] = &states[y * width_usize..(y + 1) * width_usize];
                for (x, slot) in row.iter_mut().enumerate().take(left_end) {
                    let xi: i64 = x as i64;
                    let s_m2: &[f64; 3] =
                        &src_row[(xi - 2 * dilation_i64).clamp(0, width_i64 - 1) as usize];
                    let s_m1: &[f64; 3] =
                        &src_row[(xi - dilation_i64).clamp(0, width_i64 - 1) as usize];
                    let s_0: &[f64; 3] = &src_row[x];
                    let s_p1: &[f64; 3] =
                        &src_row[(xi + dilation_i64).clamp(0, width_i64 - 1) as usize];
                    let s_p2: &[f64; 3] =
                        &src_row[(xi + 2 * dilation_i64).clamp(0, width_i64 - 1) as usize];
                    *slot = [
                        k0 * (s_m2[0] + s_p2[0]) + k1 * (s_m1[0] + s_p1[0]) + k2 * s_0[0],
                        k0 * (s_m2[1] + s_p2[1]) + k1 * (s_m1[1] + s_p1[1]) + k2 * s_0[1],
                    ];
                }
                for x in left_end..right_start {
                    let s_m2: &[f64; 3] = &src_row[x - d2];
                    let s_m1: &[f64; 3] = &src_row[x - dilation];
                    let s_0: &[f64; 3] = &src_row[x];
                    let s_p1: &[f64; 3] = &src_row[x + dilation];
                    let s_p2: &[f64; 3] = &src_row[x + d2];
                    row[x] = [
                        k0 * (s_m2[0] + s_p2[0]) + k1 * (s_m1[0] + s_p1[0]) + k2 * s_0[0],
                        k0 * (s_m2[1] + s_p2[1]) + k1 * (s_m1[1] + s_p1[1]) + k2 * s_0[1],
                    ];
                }
                for (x, slot) in row.iter_mut().enumerate().skip(right_start) {
                    let xi: i64 = x as i64;
                    let s_m2: &[f64; 3] =
                        &src_row[(xi - 2 * dilation_i64).clamp(0, width_i64 - 1) as usize];
                    let s_m1: &[f64; 3] =
                        &src_row[(xi - dilation_i64).clamp(0, width_i64 - 1) as usize];
                    let s_0: &[f64; 3] = &src_row[x];
                    let s_p1: &[f64; 3] =
                        &src_row[(xi + dilation_i64).clamp(0, width_i64 - 1) as usize];
                    let s_p2: &[f64; 3] =
                        &src_row[(xi + 2 * dilation_i64).clamp(0, width_i64 - 1) as usize];
                    *slot = [
                        k0 * (s_m2[0] + s_p2[0]) + k1 * (s_m1[0] + s_p1[0]) + k2 * s_0[0],
                        k0 * (s_m2[1] + s_p2[1]) + k1 * (s_m1[1] + s_p1[1]) + k2 * s_0[1],
                    ];
                }
            },
        );
        let threshold: f64 = if noise[level] == 0.0 {
            0.0
        } else {
            parallel_for(&mut samples, |i: usize, sample: &mut f64| {
                let index: usize = indices[i];
                *sample = band_detail(
                    &states[index],
                    vertical(&horizontal, width_usize, height_i64, dilation_i64, index),
                );
            });
            threshold_value(&mut samples, f64::from(noise[level]))
        };
        let gain: f64 = f64::from(gains[level]);
        let active: bool = gain != 0.0 || threshold != 0.0;
        parallel_rows(
            &mut states,
            width_usize,
            |y: usize, row: &mut [[f64; 3]]| {
                let yi: i64 = y as i64;
                let ym2: usize =
                    (yi - 2 * dilation_i64).clamp(0, height_i64 - 1) as usize * width_usize;
                let ym1: usize =
                    (yi - dilation_i64).clamp(0, height_i64 - 1) as usize * width_usize;
                let y0: usize = y * width_usize;
                let yp1: usize =
                    (yi + dilation_i64).clamp(0, height_i64 - 1) as usize * width_usize;
                let yp2: usize =
                    (yi + 2 * dilation_i64).clamp(0, height_i64 - 1) as usize * width_usize;
                let h_m2: &[[f64; 2]] = &horizontal[ym2..ym2 + width_usize];
                let h_m1: &[[f64; 2]] = &horizontal[ym1..ym1 + width_usize];
                let h_0: &[[f64; 2]] = &horizontal[y0..y0 + width_usize];
                let h_p1: &[[f64; 2]] = &horizontal[yp1..yp1 + width_usize];
                let h_p2: &[[f64; 2]] = &horizontal[yp2..yp2 + width_usize];
                for (x, state) in row.iter_mut().enumerate() {
                    let coarse: [f64; 2] = [
                        k0 * (h_m2[x][0] + h_p2[x][0])
                            + k1 * (h_m1[x][0] + h_p1[x][0])
                            + k2 * h_0[x][0],
                        k0 * (h_m2[x][1] + h_p2[x][1])
                            + k1 * (h_m1[x][1] + h_p1[x][1])
                            + k2 * h_0[x][1],
                    ];
                    if active {
                        let value: f64 = band_detail(state, coarse);
                        let shrunk: f64 = value.signum() * (value.abs() - threshold).max(0.0);
                        state[2] += (1.0 + gain) * shrunk - value;
                    }
                    state[0] = coarse[0];
                    state[1] = coarse[1];
                }
            },
        );
    }
    drop(horizontal);
    let mut output: Rgba32FImage = try_clone_image(image)?;
    let dst_pixels: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count];
    parallel_rows(
        dst_pixels,
        width_usize,
        |y: usize, out_row: &mut [[f32; 4]]| {
            let base: usize = y * width_usize;
            for (x, slot) in out_row.iter_mut().enumerate() {
                let index: usize = base + x;
                let source: [f32; 4] = src_pixels[index];
                if !visible_raw(source) {
                    continue;
                }
                let original: f64 = luminance_raw(source);
                let mut filtered: f64 = original + states[index][2];
                if guard > 0.0 {
                    let (minimum, maximum): (f64, f64) =
                        local_range_raw(src_pixels, width_usize, height_usize, x, y);
                    let clamped: f64 = filtered.clamp(minimum, maximum);
                    filtered = (1.0 - f64::from(guard)) * filtered + f64::from(guard) * clamped;
                }
                let delta: f64 = filtered - original;
                if delta != 0.0 {
                    if oklab_chroma && original > 0.0 && filtered >= 0.0 {
                        let src_rgb: [f32; 3] =
                            [source[0].max(0.0), source[1].max(0.0), source[2].max(0.0)];
                        let lab: [f32; 3] = ColorMath::linear_to_oklab(src_rgb);
                        let ratio: f32 = ((filtered / original).clamp(0.0, 16.0) as f32).cbrt();
                        let new_l: f32 = (lab[0] * ratio).max(0.0);
                        let chroma_scale: f32 = ratio.min(1.0);
                        let rgb: [f32; 3] = ColorMath::oklab_to_linear([
                            new_l,
                            lab[1] * chroma_scale,
                            lab[2] * chroma_scale,
                        ]);
                        slot[0] = finite_f32(f64::from(rgb[0].max(0.0)));
                        slot[1] = finite_f32(f64::from(rgb[1].max(0.0)));
                        slot[2] = finite_f32(f64::from(rgb[2].max(0.0)));
                    } else {
                        slot[0] = finite_f32(f64::from(source[0]) + delta);
                        slot[1] = finite_f32(f64::from(source[1]) + delta);
                        slot[2] = finite_f32(f64::from(source[2]) + delta);
                    }
                }
            }
        },
    );
    Ok(output)
}

/// Validates dimensions and wavelet parameters before allocation.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source image.
/// - `[f32; 6]` - Additive detail gains.
/// - `[f32; 6]` - Noise multipliers.
/// - `f32` - Guard blend.
///
/// # Returns
///
/// - `Result<(), String>` - Success or a validation error.
fn validate(
    image: &Rgba32FImage,
    gains: [f32; 6],
    noise: [f32; 6],
    guard: f32,
) -> Result<(), String> {
    let (width, height): (u32, u32) = image.dimensions();
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(ERROR_PIXELS.to_string());
    }
    if gains
        .iter()
        .any(|value: &f32| !value.is_finite() || !(-1.0..=5.0).contains(value))
    {
        return Err(ERROR_GAINS.to_string());
    }
    if noise
        .iter()
        .any(|value: &f32| !value.is_finite() || !(0.0..=5.0).contains(value))
    {
        return Err(ERROR_NOISE.to_string());
    }
    if !guard.is_finite() || !(0.0..=1.0).contains(&guard) {
        return Err(ERROR_GUARD.to_string());
    }
    Ok(())
}

/// Clones all backing storage while returning allocation failures as errors.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source image including any trailing storage.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Pixel-preserving clone or an allocation error.
fn try_clone_image(image: &Rgba32FImage) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = image.dimensions();
    let mut data: Vec<f32> = Vec::new();
    if data.try_reserve_exact(image.as_raw().len()).is_err() {
        return Err(ERROR_BUFFER.to_owned());
    }
    data.extend_from_slice(image.as_raw());
    match Rgba32FImage::from_raw(width, height, data) {
        Some(mut cloned) => {
            if cloned.set_color_space(image.color_space()).is_err() {
                return Err(ERROR_BUFFER.to_owned());
            }
            Ok(cloned)
        }
        None => Err(ERROR_BUFFER.to_owned()),
    }
}

/// Tests whether a raw RGBA sample is finite and has positive alpha.
///
/// # Arguments
///
/// - `[f32; 4]` - Sample to test.
///
/// # Returns
///
/// - `bool` - Whether the sample participates in filtering.
fn visible_raw(pixel: [f32; 4]) -> bool {
    pixel[3] > 0.0
        && pixel[0].is_finite()
        && pixel[1].is_finite()
        && pixel[2].is_finite()
        && pixel[3].is_finite()
}

/// Finds the original visible luminance range in a clamped 3x3 neighborhood.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Source pixels slice.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `usize` - Column coordinate.
/// - `usize` - Row coordinate.
///
/// # Returns
///
/// - `(f64, f64)` - Inclusive minimum and maximum luminance.
fn local_range_raw(
    src_pixels: &[[f32; 4]],
    width: usize,
    height: usize,
    x: usize,
    y: usize,
) -> (f64, f64) {
    let mut minimum: f64 = f64::INFINITY;
    let mut maximum: f64 = f64::NEG_INFINITY;
    let y0: usize = y.saturating_sub(1);
    let y1: usize = (y + 1).min(height - 1);
    let x0: usize = x.saturating_sub(1);
    let x1: usize = (x + 1).min(width - 1);
    for sy in y0..=y1 {
        let base: usize = sy * width;
        for sx in x0..=x1 {
            let pixel: [f32; 4] = src_pixels[base + sx];
            if visible_raw(pixel) {
                let value: f64 = luminance_raw(pixel);
                minimum = minimum.min(value);
                maximum = maximum.max(value);
            }
        }
    }
    (minimum, maximum)
}

/// Computes linear Rec.709 luminance from a raw RGBA pixel.
///
/// # Arguments
///
/// - `[f32; 4]` - Linear RGBA sample.
///
/// # Returns
///
/// - `f64` - Rec.709 luminance.
fn luminance_raw(pixel: [f32; 4]) -> f64 {
    f64::from(pixel[0]) * RED_WEIGHT
        + f64::from(pixel[1]) * GREEN_WEIGHT
        + f64::from(pixel[2]) * BLUE_WEIGHT
}

/// Builds premultiplied luminance and alpha planes.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Source pixels slice.
/// - `usize` - Pixel count.
///
/// # Returns
///
/// - `Result<Vec<[f64; 3]>, String>` - Premultiplied light, coverage and correction or an allocation error.
fn initial_state(src_pixels: &[[f32; 4]], count: usize) -> Result<Vec<[f64; 3]>, String> {
    let mut state: Vec<[f64; 3]> = scratch_plane(count)?;
    parallel_for(&mut state, |index: usize, slot: &mut [f64; 3]| {
        let pixel: [f32; 4] = src_pixels[index];
        if visible_raw(pixel) {
            let alpha: f64 = f64::from(pixel[3]);
            *slot = [luminance_raw(pixel) * alpha, alpha, 0.0];
        }
    });
    Ok(state)
}

/// Counts original finite positive-alpha samples.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Source pixels slice.
///
/// # Returns
///
/// - `usize` - Visible sample count.
fn count_visible(src_pixels: &[[f32; 4]]) -> usize {
    #[cfg(not(target_arch = "wasm32"))]
    return src_pixels
        .par_iter()
        .map(|p: &[f32; 4]| usize::from(visible_raw(*p)))
        .sum();
    #[cfg(target_arch = "wasm32")]
    return src_pixels
        .iter()
        .map(|p: &[f32; 4]| usize::from(visible_raw(*p)))
        .sum();
}

/// Reserve the indicated working plane before writing any values.
///
/// # Arguments
///
/// - `usize` - Pixel count.
///
/// # Returns
///
/// - `Result<Vec<[f64; N]>, String>` - Zeroed buffer or an allocation error.
fn scratch_plane<const N: usize>(count: usize) -> Result<Vec<[f64; N]>, String> {
    let mut data: Vec<[f64; N]> = Vec::new();
    if data.try_reserve_exact(count).is_err() {
        return Err(ERROR_BUFFER.to_owned());
    }
    data.resize(count, [0.0; N]);
    Ok(data)
}

/// Derive straight luminance differences while keeping both states premultiplied.
///
/// # Arguments
///
/// - `&[f64; 3]` - Fine luminance times alpha, alpha, and running correction.
/// - `[f64; 2]` - Coarse luminance times alpha and alpha.
///
/// # Returns
///
/// - `f64` - Signed detail, or zero when either state has no coverage.
fn band_detail(fine: &[f64; 3], coarse: [f64; 2]) -> f64 {
    if fine[1] > 0.0 && coarse[1] > 0.0 {
        fine[0] / fine[1] - coarse[0] / coarse[1]
    } else {
        0.0
    }
}

/// Select one jittered ordinal per stratum of the visible population.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Original linear pixel slice.
/// - `usize` - Number of finite positive-alpha pixels.
///
/// # Returns
///
/// - `Result<Vec<usize>, String>` - Original pixel indices or an allocation error.
fn sample_indices(src_pixels: &[[f32; 4]], visible: usize) -> Result<Vec<usize>, String> {
    let size: usize = visible.min(FULL_SAMPLE);
    let mut indices: Vec<usize> = Vec::new();
    if indices.try_reserve_exact(size).is_err() {
        return Err(ERROR_BUFFER.to_owned());
    }
    indices.extend((0..size).map(|bin: usize| {
        if size == visible {
            return bin;
        }
        let start: u64 = bin as u64 * visible as u64 / size as u64;
        let end: u64 = (bin + 1) as u64 * visible as u64 / size as u64;
        (start + mix64(bin as u64) % (end - start)) as usize
    }));
    if visible < src_pixels.len() {
        let mut selected: usize = 0;
        let mut ordinal: usize = 0;
        for (index, pixel) in src_pixels.iter().enumerate() {
            if !visible_raw(*pixel) {
                continue;
            }
            if ordinal == indices[selected] {
                indices[selected] = index;
                selected += 1;
                if selected == size {
                    break;
                }
            }
            ordinal += 1;
        }
    }
    Ok(indices)
}

/// Selects the deterministic lower median in place.
///
/// # Arguments
///
/// - `&mut [f64]` - Values to partition.
///
/// # Returns
///
/// - `f64` - Lower median, or zero for an empty slice.
fn lower_median(values: &mut [f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let middle: usize = (values.len() - 1) / 2;
    values.select_nth_unstable_by(middle, f64::total_cmp);
    values[middle]
}

/// Computes a scaled median absolute deviation threshold.
///
/// # Arguments
///
/// - `&mut [f64]` - Reusable detail samples.
/// - `f64` - Noise multiplier.
///
/// # Returns
///
/// - `f64` - Threshold, with exact zero for zero MAD.
fn threshold_value(samples: &mut [f64], noise: f64) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let median: f64 = lower_median(samples);
    for value in samples.iter_mut() {
        *value = (*value - median).abs();
    }
    let mad: f64 = lower_median(samples);
    if mad == 0.0 {
        0.0
    } else {
        noise * MAD_SCALE * mad
    }
}

/// Read a vertical B3 convolution from the frozen horizontal plane.
///
/// # Arguments
///
/// - `&[[f64; 2]]` - Horizontally filtered premultiplied luminance and coverage.
/// - `usize` - Row width in pixels.
/// - `i64` - Image height for signed boundary clamping.
/// - `i64` - Current spacing between filter taps.
/// - `usize` - Row-major pixel index.
///
/// # Returns
///
/// - `[f64; 2]` - New premultiplied luminance and coverage.
fn vertical(
    horizontal: &[[f64; 2]],
    width_usize: usize,
    height_i64: i64,
    dilation: i64,
    index: usize,
) -> [f64; 2] {
    let x: usize = index % width_usize;
    let y: i64 = (index / width_usize) as i64;
    let s_m2: [f64; 2] =
        horizontal[(y - 2 * dilation).clamp(0, height_i64 - 1) as usize * width_usize + x];
    let s_m1: [f64; 2] =
        horizontal[(y - dilation).clamp(0, height_i64 - 1) as usize * width_usize + x];
    let s_0: [f64; 2] = horizontal[y as usize * width_usize + x];
    let s_p1: [f64; 2] =
        horizontal[(y + dilation).clamp(0, height_i64 - 1) as usize * width_usize + x];
    let s_p2: [f64; 2] =
        horizontal[(y + 2 * dilation).clamp(0, height_i64 - 1) as usize * width_usize + x];
    [
        KERNEL[0] * (s_m2[0] + s_p2[0]) + KERNEL[1] * (s_m1[0] + s_p1[0]) + KERNEL[2] * s_0[0],
        KERNEL[0] * (s_m2[1] + s_p2[1]) + KERNEL[1] * (s_m1[1] + s_p1[1]) + KERNEL[2] * s_0[1],
    ]
}

/// Converts to finite f32, saturating overflow and mapping NaN to zero.
///
/// # Arguments
///
/// - `f64` - Value to convert.
///
/// # Returns
///
/// - `f32` - Finite converted value.
fn finite_f32(value: f64) -> f32 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(f64::from(f32::MIN), f64::from(f32::MAX)) as f32
    }
}

/// Runs a row-chunked slice operation with coarse strips on native targets.
///
/// # Arguments
///
/// - `&mut [T]` - Flat slice of rows.
/// - `usize` - Elements per row.
/// - `F` - Per-row operation receiving `(y, row)`.
fn parallel_rows<T, F>(values: &mut [T], row_len: usize, operation: F)
where
    T: Send + Sync,
    F: Fn(usize, &mut [T]) + Send + Sync,
{
    if row_len == 0 {
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let total_rows: usize = values.len() / row_len;
        let strip: usize = (total_rows / 16).clamp(8, 64);
        values.par_chunks_mut(row_len * strip).enumerate().for_each(
            |(si, block): (usize, &mut [T])| {
                let y0: usize = si * strip;
                for (ry, row) in block.chunks_exact_mut(row_len).enumerate() {
                    operation(y0 + ry, row);
                }
            },
        );
    }
    #[cfg(target_arch = "wasm32")]
    for (y, row) in values.chunks_mut(row_len).enumerate() {
        operation(y, row);
    }
}

/// Runs an indexed slice operation with Rayon on native targets.
///
/// # Arguments
///
/// - `&mut [T]` - Slice to process.
/// - `F` - Indexed operation.
fn parallel_for<T, F>(values: &mut [T], operation: F)
where
    T: Send + Sync,
    F: Fn(usize, &mut T) + Send + Sync,
{
    #[cfg(not(target_arch = "wasm32"))]
    values
        .par_iter_mut()
        .enumerate()
        .for_each(|(index, value): (usize, &mut T)| operation(index, value));
    #[cfg(target_arch = "wasm32")]
    for (index, value) in values.iter_mut().enumerate() {
        operation(index, value);
    }
}
