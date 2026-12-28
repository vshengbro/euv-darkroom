use super::*;

/// Translates red and blue while preserving green and destination alpha.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear straight-alpha source image.
/// - `[f32; 4]` - Red X/Y followed by blue X/Y in source pixels.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Shifted image or an invalid-input error.
pub(crate) fn shift_rgb(image: &Rgba32FImage, offsets: [f32; 4]) -> Result<Rgba32FImage, String> {
    validate(image, offsets)?;
    if offsets == [0.0; 4] {
        return Ok(image.clone());
    }
    let (width, height): (u32, u32) = image.dimensions();
    let width_usize: usize = width as usize;
    let dimensions: (i64, i64) = (i64::from(width), i64::from(height));
    let count: usize = width_usize * height as usize;
    let red: BilinearShift = prepare_shift(offsets[0], offsets[1]);
    let blue: BilinearShift = prepare_shift(offsets[2], offsets[3]);
    let source: &[f32] = image.as_raw();
    let mut output: Rgba32FImage = image.clone();
    let stride: usize = width_usize * CHANNELS;
    parallel_rows(
        &mut output.as_mut()[..count * CHANNELS],
        stride,
        |y: usize, row: &mut [f32]| {
            for (x, slot) in row.as_chunks_mut::<CHANNELS>().0.iter_mut().enumerate() {
                if slot[ALPHA] == 0.0 {
                    continue;
                }
                let x: i64 = x as i64;
                let y: i64 = y as i64;
                for (channel, shift) in [(RED, &red), (BLUE, &blue)] {
                    let fallback: f32 = slot[channel];
                    slot[channel] =
                        sample_channel(source, dimensions, x, y, shift, channel, fallback);
                }
            }
        },
    );
    Ok(output)
}

/// Validates image samples and channel offsets before allocation.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source image.
/// - `[f32; 4]` - Red X/Y followed by blue X/Y.
///
/// # Returns
///
/// - `Result<(), String>` - Success or an invalid-input error.
fn validate(image: &Rgba32FImage, offsets: [f32; 4]) -> Result<(), String> {
    let (width, height): (u32, u32) = image.dimensions();
    if width == 0 || height == 0 {
        return Err(ERROR_EMPTY.to_owned());
    }
    if offsets
        .iter()
        .any(|value: &f32| !value.is_finite() || value.abs() > MAX_SHIFT)
    {
        return Err(ERROR_OFFSETS.to_owned());
    }
    if image.pixels().any(|pixel: &Rgba<f32>| {
        !pixel.0.iter().all(|value: &f32| value.is_finite())
            || !(0.0..=1.0).contains(&pixel.0[ALPHA])
    }) {
        return Err(ERROR_PIXELS.to_owned());
    }
    Ok(())
}

/// Precomputes the integer offset and separable bilinear weights for one channel.
///
/// # Arguments
///
/// - `f32` - Horizontal source-to-destination offset.
/// - `f32` - Vertical source-to-destination offset.
///
/// # Returns
///
/// - `BilinearShift` - Fractional sample position and four neighbor weights.
fn prepare_shift(dx: f32, dy: f32) -> BilinearShift {
    let sample_x: f64 = -f64::from(dx);
    let sample_y: f64 = -f64::from(dy);
    let x_offset: i32 = sample_x.floor() as i32;
    let y_offset: i32 = sample_y.floor() as i32;
    let x_fraction: f64 = sample_x - f64::from(x_offset);
    let y_fraction: f64 = sample_y - f64::from(y_offset);
    BilinearShift {
        x_offset,
        y_offset,
        x_fraction,
        y_fraction,
        weights: [
            (1.0 - x_fraction) * (1.0 - y_fraction),
            x_fraction * (1.0 - y_fraction),
            (1.0 - x_fraction) * y_fraction,
            x_fraction * y_fraction,
        ],
    }
}

/// Samples one channel with alpha-normalized bilinear interpolation.
///
/// # Arguments
///
/// - `&[f32]` - Flat source RGBA values.
/// - `(i64, i64)` - Source width and height.
/// - `i64` - Destination X coordinate.
/// - `i64` - Destination Y coordinate.
/// - `&BilinearShift` - Precomputed channel displacement.
/// - `usize` - Color channel index.
/// - `f32` - Destination value retained for unsupported samples.
///
/// # Returns
///
/// - `f32` - Interpolated channel or the exact fallback value.
fn sample_channel(
    source: &[f32],
    dimensions: (i64, i64),
    x: i64,
    y: i64,
    shift: &BilinearShift,
    channel: usize,
    fallback: f32,
) -> f32 {
    let (width, height): (i64, i64) = dimensions;
    let sx: i64 = x + i64::from(shift.x_offset);
    let sy: i64 = y + i64::from(shift.y_offset);
    if !(0..width).contains(&sx) || !(0..height).contains(&sy) {
        return fallback;
    }
    if (sx == width - 1 && shift.x_fraction > 0.0) || (sy == height - 1 && shift.y_fraction > 0.0) {
        return fallback;
    }
    let width_usize: usize = width as usize;
    if shift.x_fraction == 0.0 && shift.y_fraction == 0.0 {
        let source_index: usize = sy as usize * width_usize * CHANNELS + sx as usize * CHANNELS;
        if source[source_index + ALPHA] > 0.0 {
            return source[source_index + channel];
        }
        return fallback;
    }
    let mut weighted: f64 = 0.0;
    let mut alpha_sum: f64 = 0.0;
    for (index, (ox, oy)) in NEIGHBORS.into_iter().enumerate() {
        let weight: f64 = shift.weights[index];
        if weight == 0.0 {
            continue;
        }
        let nx: i64 = sx + i64::from(ox);
        let ny: i64 = sy + i64::from(oy);
        if !(0..width).contains(&nx) || !(0..height).contains(&ny) {
            continue;
        }
        let source_index: usize = ny as usize * width_usize * CHANNELS + nx as usize * CHANNELS;
        let alpha: f64 = f64::from(source[source_index + ALPHA]);
        if alpha > 0.0 {
            let weighted_alpha: f64 = weight * alpha;
            weighted += f64::from(source[source_index + channel]) * weighted_alpha;
            alpha_sum += weighted_alpha;
        }
    }
    if alpha_sum > 0.0 {
        (weighted / alpha_sum) as f32
    } else {
        fallback
    }
}

/// Runs a row operation with Rayon on native targets.
///
/// # Arguments
///
/// - `&mut [f32]` - Flat RGBA output.
/// - `usize` - Row stride in scalar values.
/// - `F` - Per-row operation.
fn parallel_rows<F>(values: &mut [f32], stride: usize, operation: F)
where
    F: Fn(usize, &mut [f32]) + Send + Sync,
{
    #[cfg(not(target_arch = "wasm32"))]
    rayon::prelude::ParallelIterator::for_each(
        values.par_chunks_mut(stride).enumerate(),
        |(index, value): (usize, &mut [f32])| operation(index, value),
    );
    #[cfg(target_arch = "wasm32")]
    for (index, value) in values.chunks_mut(stride).enumerate() {
        operation(index, value);
    }
}
