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
    let height_i64: i64 = i64::from(height);
    let width_i64: i64 = i64::from(width);
    let count: usize = width_usize * height as usize;
    let visible: usize = count_visible(image, count);
    if visible == 0 {
        return try_clone_image(image);
    }
    let mut states: Vec<[f64; 3]> = initial_state(image, count)?;
    let indices: Vec<usize> = if noise == [0.0; LEVELS] {
        Vec::new()
    } else {
        sample_indices(image, visible)?
    };
    let mut samples: Vec<f64> = Vec::new();
    if samples.try_reserve_exact(indices.len()).is_err() {
        return Err(ERROR_BUFFER.to_owned());
    }
    samples.resize(indices.len(), 0.0);
    let mut horizontal: Vec<[f64; 2]> = scratch_plane(count)?;
    for level in 0..last {
        let dilation: i64 = 1 << level;
        parallel_for(&mut horizontal, |index: usize, slot: &mut [f64; 2]| {
            let x: usize = index % width_usize;
            let row: usize = index - x;
            let mut sum: [f64; 2] = [0.0; 2];
            for (tap, weight) in KERNEL.iter().enumerate() {
                let sx: i64 = (x as i64 + (tap as i64 - 2) * dilation).clamp(0, width_i64 - 1);
                let state: &[f64; 3] = &states[row + sx as usize];
                sum[0] += weight * state[0];
                sum[1] += weight * state[1];
            }
            *slot = sum;
        });
        let threshold: f64 = if noise[level] == 0.0 {
            0.0
        } else {
            parallel_for(&mut samples, |i: usize, sample: &mut f64| {
                let index: usize = indices[i];
                *sample = band_detail(
                    &states[index],
                    vertical(&horizontal, width_usize, height_i64, dilation, index),
                );
            });
            threshold_value(&mut samples, f64::from(noise[level]))
        };
        let gain: f64 = f64::from(gains[level]);
        parallel_for(&mut states, |index: usize, state: &mut [f64; 3]| {
            let coarse: [f64; 2] = vertical(&horizontal, width_usize, height_i64, dilation, index);
            if gain != 0.0 || threshold != 0.0 {
                let value: f64 = band_detail(state, coarse);
                let shrunk: f64 = value.signum() * (value.abs() - threshold).max(0.0);
                state[2] += (1.0 + gain) * shrunk - value;
            }
            state[0] = coarse[0];
            state[1] = coarse[1];
        });
    }
    drop(horizontal);
    let mut output: Rgba32FImage = try_clone_image(image)?;
    parallel_rgba(
        &mut output.as_mut()[..count * 4],
        |index: usize, slot: &mut [f32]| {
            let source: &Rgba<f32> = pixel_at(image, index);
            if !visible_pixel(source) {
                return;
            }
            let original: f64 = luminance(source);
            let mut filtered: f64 = original + states[index][2];
            if guard > 0.0 {
                let (minimum, maximum): (f64, f64) = local_range(image, index);
                let clamped: f64 = filtered.clamp(minimum, maximum);
                filtered = (1.0 - f64::from(guard)) * filtered + f64::from(guard) * clamped;
            }
            let delta: f64 = filtered - original;
            if delta != 0.0 {
                if oklab_chroma && original > 0.0 && filtered >= 0.0 {
                    let src_rgb: [f32; 3] = [
                        source.0[0].max(0.0),
                        source.0[1].max(0.0),
                        source.0[2].max(0.0),
                    ];
                    let lab: [f32; 3] = ColorMath::linear_to_oklab(src_rgb);
                    let ratio: f32 = ((filtered / original).clamp(0.0, 16.0) as f32).cbrt();
                    let new_l: f32 = (lab[0] * ratio).max(0.0);
                    let chroma_scale: f32 = ratio.min(1.0);
                    let rgb: [f32; 3] = ColorMath::oklab_to_linear([
                        new_l,
                        lab[1] * chroma_scale,
                        lab[2] * chroma_scale,
                    ]);
                    for channel in 0..3 {
                        slot[channel] = finite_f32(f64::from(rgb[channel].max(0.0)));
                    }
                } else {
                    for channel in 0..3 {
                        slot[channel] = finite_f32(f64::from(source.0[channel]) + delta);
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

/// Resolves a row-major pixel index.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Nonempty source image.
/// - `usize` - Row-major pixel index.
///
/// # Returns
///
/// - `&Rgba<f32>` - Pixel at the index.
fn pixel_at(image: &Rgba32FImage, index: usize) -> &Rgba<f32> {
    let (width, _): (u32, u32) = image.dimensions();
    image.get_pixel(
        (index % width as usize) as u32,
        (index / width as usize) as u32,
    )
}

/// Tests whether a sample is finite and has positive alpha.
///
/// # Arguments
///
/// - `&Rgba<f32>` - Sample to test.
///
/// # Returns
///
/// - `bool` - Whether the sample participates in filtering.
fn visible_pixel(pixel: &Rgba<f32>) -> bool {
    pixel.0[3] > 0.0 && pixel.0.iter().all(|value: &f32| value.is_finite())
}

/// Finds the original visible luminance range in a clamped 3x3 neighborhood.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source image.
/// - `usize` - Row-major center index.
///
/// # Returns
///
/// - `(f64, f64)` - Inclusive minimum and maximum luminance.
fn local_range(image: &Rgba32FImage, index: usize) -> (f64, f64) {
    let (width, height): (u32, u32) = image.dimensions();
    let x: usize = index % width as usize;
    let y: usize = index / width as usize;
    let mut minimum: f64 = f64::INFINITY;
    let mut maximum: f64 = f64::NEG_INFINITY;
    for sy in y.saturating_sub(1)..=(y + 1).min(height as usize - 1) {
        for sx in x.saturating_sub(1)..=(x + 1).min(width as usize - 1) {
            let pixel: &Rgba<f32> = image.get_pixel(sx as u32, sy as u32);
            if visible_pixel(pixel) {
                let value: f64 = luminance(pixel);
                minimum = minimum.min(value);
                maximum = maximum.max(value);
            }
        }
    }
    (minimum, maximum)
}

/// Computes linear Rec.709 luminance.
///
/// # Arguments
///
/// - `&Rgba<f32>` - Linear RGB sample.
///
/// # Returns
///
/// - `f64` - Rec.709 luminance.
fn luminance(pixel: &Rgba<f32>) -> f64 {
    f64::from(pixel.0[0]) * RED_WEIGHT
        + f64::from(pixel.0[1]) * GREEN_WEIGHT
        + f64::from(pixel.0[2]) * BLUE_WEIGHT
}

/// Builds premultiplied luminance and alpha planes.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source image.
/// - `usize` - Pixel count.
///
/// # Returns
///
/// - `Result<Vec<[f64; 3]>, String>` - Premultiplied light, coverage and correction or an allocation error.
fn initial_state(image: &Rgba32FImage, count: usize) -> Result<Vec<[f64; 3]>, String> {
    let mut state: Vec<[f64; 3]> = scratch_plane(count)?;
    parallel_for(&mut state, |index: usize, slot: &mut [f64; 3]| {
        let pixel: &Rgba<f32> = pixel_at(image, index);
        if visible_pixel(pixel) {
            let alpha: f64 = f64::from(pixel.0[3]);
            *slot = [luminance(pixel) * alpha, alpha, 0.0];
        }
    });
    Ok(state)
}

/// Counts original finite positive-alpha samples.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source image.
/// - `usize` - Pixel count.
///
/// # Returns
///
/// - `usize` - Visible sample count.
fn count_visible(image: &Rgba32FImage, count: usize) -> usize {
    parallel_sum(count, |index: usize| {
        usize::from(visible_pixel(pixel_at(image, index)))
    })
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
/// - `&Rgba32FImage` - Original linear image.
/// - `usize` - Number of finite positive-alpha pixels.
///
/// # Returns
///
/// - `Result<Vec<usize>, String>` - Original pixel indices or an allocation error.
fn sample_indices(image: &Rgba32FImage, visible: usize) -> Result<Vec<usize>, String> {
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
    if visible < image.width() as usize * image.height() as usize {
        let mut selected: usize = 0;
        let mut ordinal: usize = 0;
        for (index, pixel) in image.pixels().enumerate() {
            if !visible_pixel(pixel) {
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
    let mut sum: [f64; 2] = [0.0; 2];
    for (tap, weight) in KERNEL.iter().enumerate() {
        let sy: i64 = (y + (tap as i64 - 2) * dilation).clamp(0, height_i64 - 1);
        let state: &[f64; 2] = &horizontal[sy as usize * width_usize + x];
        sum[0] += weight * state[0];
        sum[1] += weight * state[1];
    }
    sum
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

/// Runs a pixel operation with Rayon on native targets.
///
/// # Arguments
///
/// - `&mut [f32]` - Flat RGBA output.
/// - `F` - Per-pixel operation.
fn parallel_rgba<F>(values: &mut [f32], operation: F)
where
    F: Fn(usize, &mut [f32]) + Send + Sync,
{
    #[cfg(not(target_arch = "wasm32"))]
    rayon::prelude::ParallelIterator::for_each(
        values.par_chunks_mut(4).enumerate(),
        |(index, value): (usize, &mut [f32])| operation(index, value),
    );
    #[cfg(target_arch = "wasm32")]
    for (index, value) in values.chunks_mut(4).enumerate() {
        operation(index, value);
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
    rayon::prelude::ParallelIterator::for_each(
        values.par_iter_mut().enumerate(),
        |(index, value): (usize, &mut T)| operation(index, value),
    );
    #[cfg(target_arch = "wasm32")]
    for (index, value) in values.iter_mut().enumerate() {
        operation(index, value);
    }
}

/// Sums indexed results with Rayon on native targets.
///
/// # Arguments
///
/// - `usize` - Index count.
/// - `F` - Indexed result operation.
///
/// # Returns
///
/// - `usize` - Sum of results.
fn parallel_sum<F>(count: usize, operation: F) -> usize
where
    F: Fn(usize) -> usize + Send + Sync,
{
    #[cfg(not(target_arch = "wasm32"))]
    return rayon::prelude::ParallelIterator::sum(
        (0..count)
            .into_par_iter()
            .map(|index: usize| operation(index)),
    );
    #[cfg(target_arch = "wasm32")]
    return (0..count).map(|index: usize| operation(index)).sum();
}
