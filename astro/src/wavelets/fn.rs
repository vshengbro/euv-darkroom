use super::*;

/// Applies six-scale B3 wavelet filtering to linear RGB channels.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source linear straight-alpha image.
/// - `[f32; 6]` - Additive detail gain for each scale.
/// - `f32` - Nonnegative detail threshold multiplier.
///
/// # Returns
///
/// - `Rgba32FImage` - Filtered RGB image with bit-preserved source alpha.
pub(crate) fn apply_wavelets(image: &Rgba32FImage, gains: [f32; 6], denoise: f32) -> Rgba32FImage {
    let (width, height): (u32, u32) = image.dimensions();
    let mut current: Rgb32FImage = Rgb32FImage::new(width, height);
    for (output, source) in current.pixels_mut().zip(image.pixels()) {
        *output = Rgb([source.0[0], source.0[1], source.0[2]]);
    }
    if denoise > 0.0 {
        reject_impulses(&mut current);
    }
    let mut details: Vec<Vec<[f32; 3]>> = Vec::with_capacity(LEVELS);
    let mut dilation: usize = 1;
    for _level in 0..LEVELS {
        let smooth: Rgb32FImage = atrous(&current, dilation);
        let mut detail: Vec<[f32; 3]> = vec![[0.0; 3]; width as usize * height as usize];
        if width > 0 && height > 0 {
            let threshold: f32 = denoise.max(0.0) * THRESHOLD;
            detail.par_chunks_mut(width as usize).enumerate().for_each(
                |(y, output_row): (usize, &mut [[f32; 3]])| {
                    for (x, output) in output_row.iter_mut().enumerate() {
                        let fine: Rgb<f32> = *current.get_pixel(x as u32, y as u32);
                        let coarse: Rgb<f32> = *smooth.get_pixel(x as u32, y as u32);
                        let mut values: [f32; 3] = [0.0; 3];
                        for channel in 0..3 {
                            let coefficient: f32 = fine.0[channel] - coarse.0[channel];
                            values[channel] = if coefficient.abs() > threshold {
                                coefficient.signum() * (coefficient.abs() - threshold)
                            } else {
                                0.0
                            };
                        }
                        *output = values;
                    }
                },
            );
        }
        if denoise > 0.0 {
            reject_isolated(&mut detail, width as usize, height as usize, dilation);
        }
        details.push(detail);
        current = smooth;
        dilation *= 2;
    }
    let mut output: Rgba32FImage = Rgba32FImage::new(width, height);
    for (pixel, (filtered, source)) in output
        .pixels_mut()
        .zip(current.pixels().zip(image.pixels()))
    {
        *pixel = Rgba([filtered.0[0], filtered.0[1], filtered.0[2], source.0[3]]);
    }
    while let Some(detail) = details.pop() {
        let level: usize = details.len();
        let gain: f32 = 1.0 + gains[level].clamp(-1.0, 32.0);
        for (pixel, coefficients) in output.pixels_mut().zip(detail.iter()) {
            for channel in 0..3 {
                pixel.0[channel] += gain * coefficients[channel];
            }
        }
    }
    output
}

/// Replaces isolated RGB impulses with their local median.
///
/// # Arguments
///
/// - `&mut Rgb32FImage` - Linear RGB image modified in place.
fn reject_impulses(image: &mut Rgb32FImage) {
    let source: Rgb32FImage = image.clone();
    let (width, height): (u32, u32) = source.dimensions();
    if width == 0 || height == 0 {
        return;
    }
    let width_usize: usize = width as usize;
    let height_i64: i64 = height as i64;
    let width_i64: i64 = width as i64;
    let stride: usize = width_usize * 3;
    let source_raw: &[f32] = source.as_raw();
    image.as_mut().par_chunks_mut(stride).enumerate().for_each(
        |(y, output_row): (usize, &mut [f32])| {
            for x in 0..width_usize {
                for channel in 0..3 {
                    let value: f32 = source_raw[(y * width_usize + x) * 3 + channel];
                    let mut neighbors: [f32; 9] = [0.0; 9];
                    let mut count: usize = 0;
                    for oy in -1_i32..=1 {
                        for ox in -1_i32..=1 {
                            let sx: u32 = (x as i64 + ox as i64).clamp(0, width_i64 - 1) as u32;
                            let sy: usize =
                                (y as i64 + oy as i64).clamp(0, height_i64 - 1) as usize;
                            neighbors[count] =
                                source_raw[(sy * width_usize + sx as usize) * 3 + channel];
                            count += 1;
                        }
                    }
                    neighbors.sort_by(f32::total_cmp);
                    let median: f32 = neighbors[4];
                    let mut deviation: f32 = neighbors
                        .iter()
                        .map(|sample: &f32| (*sample - median).abs())
                        .sum::<f32>()
                        / 9.0;
                    deviation = deviation.max(THRESHOLD);
                    if (value - median).abs() > 4.0 * deviation {
                        output_row[x * 3 + channel] = median;
                    }
                }
            }
        },
    );
}

/// Zeros detail coefficients whose magnitude exceeds the local median limit.
///
/// # Arguments
///
/// - `&mut [[f32; 3]]` - Flat RGB detail image modified in place.
/// - `usize` - Image width in pixels.
/// - `usize` - Image height in pixels.
/// - `usize` - Current wavelet dilation.
fn reject_isolated(detail: &mut [[f32; 3]], width: usize, height: usize, dilation: usize) {
    if width == 0 || height == 0 {
        return;
    }
    let source: Vec<[f32; 3]> = detail.to_vec();
    let height_i64: i64 = height as i64;
    let width_i64: i64 = width as i64;
    detail.par_chunks_mut(width).enumerate().for_each(
        |(y, output_row): (usize, &mut [[f32; 3]])| {
            let mut source_rows: [usize; 5] = [0; 5];
            for (index, source_row) in source_rows.iter_mut().enumerate() {
                let sy: i64 = (y as i64 + (index as i32 - 2) as i64 * dilation as i64)
                    .clamp(0, height_i64 - 1);
                *source_row = sy as usize * width;
            }
            for x in 0..width {
                let mut source_columns: [usize; 5] = [0; 5];
                for (index, source_column) in source_columns.iter_mut().enumerate() {
                    let sx: i64 = (x as i64 + (index as i32 - 2) as i64 * dilation as i64)
                        .clamp(0, width_i64 - 1);
                    *source_column = sx as usize;
                }
                for channel in 0..3 {
                    let coefficient: f32 = source[y * width + x][channel];
                    let magnitude: f32 = coefficient.abs();
                    if magnitude <= THRESHOLD {
                        continue;
                    }
                    let mut below_limit: usize = 0;
                    let mut at_or_above_limit: usize = 0;
                    'neighbors: for source_row in source_rows {
                        for source_column in source_columns {
                            let neighbor: f32 = source[source_row + source_column][channel].abs();
                            if neighbor < magnitude && neighbor * 8.0 + THRESHOLD < magnitude {
                                below_limit += 1;
                                if below_limit == 13 {
                                    output_row[x][channel] = 0.0;
                                    break 'neighbors;
                                }
                            } else {
                                at_or_above_limit += 1;
                                if at_or_above_limit == 13 {
                                    break 'neighbors;
                                }
                            }
                        }
                    }
                }
            }
        },
    );
}

/// Computes one separable five-tap B3 a-trous scale for RGB channels.
///
/// # Arguments
///
/// - `&Rgb32FImage` - Source linear RGB image.
/// - `usize` - Dilation between adjacent kernel taps.
///
/// # Returns
///
/// - `Rgb32FImage` - Filtered RGB image at the requested scale.
fn atrous(image: &Rgb32FImage, dilation: usize) -> Rgb32FImage {
    let (width, height): (u32, u32) = image.dimensions();
    if width == 0 || height == 0 {
        return Rgb32FImage::new(width, height);
    }
    let width_usize: usize = width as usize;
    let height_i64: i64 = height as i64;
    let width_i64: i64 = width as i64;
    let stride: usize = width_usize * 3;
    let source_raw: &[f32] = image.as_raw();
    let mut horizontal: Rgb32FImage = Rgb32FImage::new(width, height);
    horizontal
        .as_mut()
        .par_chunks_mut(stride)
        .enumerate()
        .for_each(|(y, output_row): (usize, &mut [f32])| {
            for x in 0..width_usize {
                let mut values: [f32; 3] = [0.0; 3];
                for (tap, kernel) in KERNEL.iter().enumerate() {
                    let offset: i32 = (tap as i32 - 2) * dilation as i32;
                    let sx: u32 = (x as i64 + offset as i64).clamp(0, width_i64 - 1) as u32;
                    let source_index: usize = (y * width_usize + sx as usize) * 3;
                    for channel in 0..3 {
                        values[channel] += *kernel * source_raw[source_index + channel];
                    }
                }
                for channel in 0..3 {
                    output_row[x * 3 + channel] = values[channel];
                }
            }
        });
    let horizontal_raw: &[f32] = horizontal.as_raw();
    let mut output: Rgb32FImage = Rgb32FImage::new(width, height);
    output.as_mut().par_chunks_mut(stride).enumerate().for_each(
        |(y, output_row): (usize, &mut [f32])| {
            for x in 0..width_usize {
                let mut values: [f32; 3] = [0.0; 3];
                for (tap, kernel) in KERNEL.iter().enumerate() {
                    let offset: i32 = (tap as i32 - 2) * dilation as i32;
                    let sy: u32 = (y as i64 + offset as i64).clamp(0, height_i64 - 1) as u32;
                    let source_index: usize = (sy as usize * width_usize + x) * 3;
                    for channel in 0..3 {
                        values[channel] += *kernel * horizontal_raw[source_index + channel];
                    }
                }
                for channel in 0..3 {
                    output_row[x * 3 + channel] = values[channel];
                }
            }
        },
    );
    output
}
