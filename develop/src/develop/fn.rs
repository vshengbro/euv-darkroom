use super::*;

/// Implements the `is_neutral` operation on [`Develop`].
///
/// # Arguments
///
/// - `&Adjustments` - Shared reference to a `Adjustments`.
///
/// # Returns
///
/// - `bool` - A boolean.
pub(crate) fn is_neutral(settings: &Adjustments) -> bool {
    settings.get_exposure() == 0.0
        && settings.get_contrast() == 0.0
        && settings.get_highlights() == 0.0
        && settings.get_shadows() == 0.0
        && settings.get_whites() == 0.0
        && settings.get_blacks() == 0.0
        && settings.get_temperature() == 0.0
        && settings.get_tint() == 0.0
        && settings.get_saturation() == 0.0
        && settings.get_vibrance() == 0.0
        && settings.get_clarity() == 0.0
        && settings.get_dehaze() == 0.0
        && settings.get_vignette() == 0.0
        && settings.get_sharpen() == 0.0
        && settings.get_denoise() == 0.0
        && settings.get_stretch() == 0.0
        && settings.get_gradient() == 0.0
}

/// Check whether all three channels exceed display white in enough visible samples.
/// Even if all remaining pixels are HDR, too many ordinary samples rule out a stretch.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear sRGB RGBA image.
///
/// # Returns
///
/// - `bool` - Whether to measure robust endpoints for automatic display mapping.
pub(crate) fn detect_display_counts(image: &Rgba32FImage) -> bool {
    let pixel_count: usize = image.width() as usize * image.height() as usize;
    let size: usize = level_block_size(pixel_count);
    let total: usize = pixel_count.div_ceil(size);
    let max_ordinary: usize = total * (100 - DISPLAY_HDR_MIN_PERCENT) / 100;
    let mut visible: usize = 0;
    let mut ordinary: usize = 0;
    for (ordinal, block) in image.as_raw()[..pixel_count * 4]
        .chunks(size * 4)
        .enumerate()
    {
        let pixel: &[f32] = level_pixel(ordinal, block);
        if pixel[3] > 0.0 {
            visible += 1;
            if !(pixel[0] > DISPLAY_HDR_THRESHOLD
                && pixel[1] > DISPLAY_HDR_THRESHOLD
                && pixel[2] > DISPLAY_HDR_THRESHOLD)
            {
                ordinary += 1;
                if ordinary > max_ordinary {
                    return false;
                }
            }
        }
    }
    visible != 0 && (visible - ordinary) * 100 >= visible * DISPLAY_HDR_MIN_PERCENT
}

/// Implements the `develop_global_pixel` operation on [`Develop`].
///
/// # Arguments
///
/// - `&mut [f32]` - Mutable reference to a `[f32]` (mutated in place).
/// - `&Adjustments` - Shared reference to a `Adjustments`.
/// - `f32` - A 32-bit float (`f32`).
pub(crate) fn develop_global_pixel(pixel: &mut [f32], settings: &Adjustments, exposure_gain: f32) {
    let mut rgb: [f32; 3] = [0.0; 3];
    for channel in 0..3 {
        rgb[channel] = finite_nonnegative(pixel[channel]) * exposure_gain;
    }
    let temperature: f32 = bounded(settings.get_temperature(), MIN_SIGNED, MAX_SIGNED);
    let tint: f32 = bounded(settings.get_tint(), MIN_SIGNED, MAX_SIGNED);
    if temperature != 0.0 || tint != 0.0 {
        let warm: f32 = (temperature * TEMPERATURE_GAIN).exp2();
        let cool: f32 = (-temperature * TEMPERATURE_GAIN).exp2();
        let magenta: f32 = (tint * TINT_GAIN).exp2();
        rgb[0] = finite_nonnegative(rgb[0] * warm * magenta);
        rgb[1] = finite_nonnegative(rgb[1] / magenta);
        rgb[2] = finite_nonnegative(rgb[2] * cool * magenta);
    }
    let contrast: f32 = bounded(settings.get_contrast(), MIN_SIGNED, MAX_SIGNED);
    if contrast != 0.0 {
        let exponent: f32 = contrast.exp2();
        for value in &mut rgb {
            if *value > 0.0 {
                let logarithm: f32 = SCENE_GRAY.ln() + (value.ln() - SCENE_GRAY.ln()) * exponent;
                *value = finite_nonnegative(logarithm.exp());
            }
        }
    }
    let luma: f32 = luminance(rgb);
    let highlight_mask: f32 = smoothstep(HIGHLIGHT_START, HIGHLIGHT_END, luma);
    let shadow_mask: f32 = 1.0 - smoothstep(0.0, SHADOW_END, luma);
    let white_mask: f32 = smoothstep(WHITE_START, WHITE_END, luma);
    let highlights: f32 = bounded(settings.get_highlights(), MIN_SIGNED, MAX_SIGNED);
    let shadows: f32 = bounded(settings.get_shadows(), MIN_SIGNED, MAX_SIGNED);
    let whites: f32 = bounded(settings.get_whites(), MIN_SIGNED, MAX_SIGNED);
    let blacks: f32 = bounded(settings.get_blacks(), MIN_SIGNED, MAX_SIGNED);
    let tonal_gain: f32 =
        ((highlights * highlight_mask + shadows * shadow_mask + whites * white_mask) * TONAL_GAIN)
            .exp2();
    let black_offset: f32 = blacks * BLACK_LIFT * (1.0 - smoothstep(0.0, SHADOW_END, luma));
    for value in &mut rgb {
        *value = finite_nonnegative(*value * tonal_gain + black_offset);
    }
    let adjusted_luma: f32 = luminance(rgb);
    let saturation: f32 = bounded(settings.get_saturation(), MIN_SIGNED, MAX_SIGNED);
    let vibrance: f32 = bounded(settings.get_vibrance(), MIN_SIGNED, MAX_SIGNED);
    if saturation != 0.0 || vibrance != 0.0 {
        let maximum: f32 = rgb[0].max(rgb[1]).max(rgb[2]);
        let minimum: f32 = rgb[0].min(rgb[1]).min(rgb[2]);
        let chroma: f32 = (maximum - minimum) / (maximum + EPSILON);
        let color_factor: f32 = (1.0 + saturation) * (1.0 + vibrance * (1.0 - clamp01(chroma)));
        for value in &mut rgb {
            *value = finite_nonnegative(adjusted_luma + (*value - adjusted_luma) * color_factor);
        }
    }
    let stretch: f32 = bounded(settings.get_stretch(), 0.0, UNIT_MAX);
    if stretch != 0.0 {
        let softness: f32 = 1.0 + stretch * (STRETCH_SOFTNESS - 1.0);
        let normalization: f32 = softness.asinh();
        for value in &mut rgb {
            let mapped: f32 = (softness * *value).asinh() / normalization;
            *value = finite_nonnegative(*value * (1.0 - stretch) + mapped * stretch);
        }
    }
    pixel[..3].copy_from_slice(&rgb);
}

/// Implements the `apply_clarity` operation on [`Develop`].
///
/// # Arguments
///
/// - `&Rgba32FImage` - Shared reference to a `Rgba32FImage`.
/// - `f32` - A 32-bit float (`f32`).
///
/// # Returns
///
/// - `Rgba32FImage` - A `Rgba32FImage` value.
pub(crate) fn apply_clarity(image: &Rgba32FImage, amount: f32) -> Rgba32FImage {
    let width: u32 = image.width();
    let height: u32 = image.height();
    let plane: Vec<f32> = luma_plane(image);
    let blurred: Vec<f32> = box_blur_plane(&plane, width, height, local_radius(width, height));
    let mut output: Rgba32FImage = image.clone();
    output
        .as_mut()
        .par_chunks_exact_mut(4)
        .enumerate()
        .for_each(|(index, pixel): (usize, &mut [f32])| {
            let luma: f32 = plane[index];
            let midtone_mask: f32 = smoothstep(0.0, CLARITY_LOW_END, luma)
                * (1.0 - smoothstep(CLARITY_HIGH_START, CLARITY_HIGH_END, luma));
            let target: f32 = finite_nonnegative(
                luma + amount * CLARITY_GAIN * (luma - blurred[index]) * midtone_mask,
            );
            if luma > EPSILON {
                scale_rgb(pixel, target / luma);
            } else {
                scale_rgb(pixel, 0.0);
            }
        });
    output
}

/// Implements the `apply_dehaze` operation on [`Develop`].
///
/// # Arguments
///
/// - `&Rgba32FImage` - Shared reference to a `Rgba32FImage`.
/// - `f32` - A 32-bit float (`f32`).
///
/// # Returns
///
/// - `Rgba32FImage` - A `Rgba32FImage` value.
pub(crate) fn apply_dehaze(image: &Rgba32FImage, amount: f32) -> Rgba32FImage {
    let width: u32 = image.width();
    let height: u32 = image.height();
    let maxima: Vec<f32> = image
        .as_raw()
        .par_chunks_exact(4)
        .map(|pixel: &[f32]| pixel[0].max(pixel[1]).max(pixel[2]))
        .collect();
    let minima: Vec<f32> = image
        .as_raw()
        .par_chunks_exact(4)
        .map(|pixel: &[f32]| pixel[0].min(pixel[1]).min(pixel[2]))
        .collect();
    let radius: u32 = local_radius(width, height);
    let dark: Vec<f32> = extreme_filter_plane(&minima, width, height, radius, false);
    let air: Vec<f32> = box_blur_plane(&maxima, width, height, radius.saturating_mul(3));
    let mut output: Rgba32FImage = image.clone();
    output
        .as_mut()
        .par_chunks_exact_mut(4)
        .enumerate()
        .for_each(|(index, pixel): (usize, &mut [f32])| {
            let atmospheric: f32 = air[index].max(EPSILON);
            let transmission: f32 = (1.0 - DEHAZE_OMEGA * clamp01(dark[index] / atmospheric))
                .max(DEHAZE_MIN_TRANSMISSION);
            for value in pixel.iter_mut().take(3) {
                let restored: f32 =
                    finite_nonnegative((*value - atmospheric) / transmission + atmospheric);
                *value = finite_nonnegative(*value * (1.0 - amount) + restored * amount);
            }
        });
    output
}

/// Implements the `apply_denoise` operation on [`Develop`].
///
/// # Arguments
///
/// - `&Rgba32FImage` - Shared reference to a `Rgba32FImage`.
/// - `f32` - A 32-bit float (`f32`).
///
/// # Returns
///
/// - `Rgba32FImage` - A `Rgba32FImage` value.
pub(crate) fn apply_denoise(image: &Rgba32FImage, amount: f32) -> Rgba32FImage {
    let width: u32 = image.width();
    let height: u32 = image.height();
    let plane: Vec<f32> = luma_plane(image);
    let minima: Vec<f32> = extreme_filter_plane(&plane, width, height, 1, false);
    let maxima: Vec<f32> = extreme_filter_plane(&plane, width, height, 1, true);
    let mut output: Rgba32FImage = image.clone();
    output
        .as_mut()
        .par_chunks_exact_mut(4)
        .enumerate()
        .for_each(|(index, pixel): (usize, &mut [f32])| {
            let column: usize = index % width as usize;
            let row: usize = index / width as usize;
            let luma: f32 = plane[index];
            let sigma: f32 =
                ((maxima[index] - minima[index]) * DENOISE_RANGE_GAIN).max(DENOISE_MIN_SIGMA);
            let mut sums: [f32; 3] = [0.0; 3];
            let mut weight_sum: f32 = 0.0;
            for delta_y in -1_i32..=1_i32 {
                for delta_x in -1_i32..=1_i32 {
                    let neighbor_x: i32 = column as i32 + delta_x;
                    let neighbor_y: i32 = row as i32 + delta_y;
                    if neighbor_x < 0
                        || neighbor_y < 0
                        || neighbor_x >= width as i32
                        || neighbor_y >= height as i32
                    {
                        continue;
                    }
                    let neighbor: usize =
                        neighbor_y as usize * width as usize + neighbor_x as usize;
                    let distance: f32 = (plane[neighbor] - luma) / sigma;
                    let weight: f32 = if distance.abs() > 8.0 {
                        0.0
                    } else {
                        (-0.5 * distance * distance).exp()
                    };
                    weight_sum += weight;
                    for (channel, sum) in sums.iter_mut().enumerate() {
                        *sum += image.as_raw()[neighbor * 4 + channel] * weight;
                    }
                }
            }
            if weight_sum > EPSILON {
                for channel in 0..3 {
                    let averaged: f32 = sums[channel] / weight_sum;
                    pixel[channel] =
                        finite_nonnegative(pixel[channel] * (1.0 - amount) + averaged * amount);
                }
            }
        });
    output
}

/// Implements the `apply_sharpen` operation on [`Develop`].
///
/// # Arguments
///
/// - `&Rgba32FImage` - Shared reference to a `Rgba32FImage`.
/// - `f32` - A 32-bit float (`f32`).
///
/// # Returns
///
/// - `Rgba32FImage` - A `Rgba32FImage` value.
pub(crate) fn apply_sharpen(image: &Rgba32FImage, amount: f32) -> Rgba32FImage {
    let width: u32 = image.width();
    let height: u32 = image.height();
    let plane: Vec<f32> = luma_plane(image);
    let radius: u32 = (width.min(height) / 256).clamp(1, 4);
    let blurred: Vec<f32> = box_blur_plane(&plane, width, height, radius);
    let mut output: Rgba32FImage = image.clone();
    output
        .as_mut()
        .par_chunks_exact_mut(4)
        .enumerate()
        .for_each(|(index, pixel): (usize, &mut [f32])| {
            let luma: f32 = plane[index];
            let target: f32 =
                finite_nonnegative(luma + amount * SHARPEN_GAIN * (luma - blurred[index]));
            if luma > EPSILON {
                scale_rgb(pixel, target / luma);
            } else {
                scale_rgb(pixel, 0.0);
            }
        });
    output
}

/// Implements the `apply_optics` operation on [`Develop`].
///
/// # Arguments
///
/// - `&Rgba32FImage` - Shared reference to a `Rgba32FImage`.
/// - `f32` - A 32-bit float (`f32`).
/// - `f32` - A 32-bit float (`f32`).
///
/// # Returns
///
/// - `Rgba32FImage` - A `Rgba32FImage` value.
pub(crate) fn apply_optics(image: &Rgba32FImage, vignette: f32, gradient: f32) -> Rgba32FImage {
    let width: f32 = image.width() as f32;
    let height: f32 = image.height() as f32;
    let mut output: Rgba32FImage = image.clone();
    output
        .as_mut()
        .par_chunks_exact_mut(4)
        .enumerate()
        .for_each(|(index, pixel): (usize, &mut [f32])| {
            let column: f32 = (index % image.width() as usize) as f32;
            let row: f32 = (index / image.width() as usize) as f32;
            let normalized_x: f32 = (column + 0.5) / width * 2.0 - 1.0;
            let normalized_y: f32 = (row + 0.5) / height * 2.0 - 1.0;
            let radius_squared: f32 = normalized_x * normalized_x + normalized_y * normalized_y;
            let vignette_gain: f32 = (1.0 - vignette * VIGNETTE_STRENGTH * radius_squared).max(0.0);
            let sky_position: f32 = (1.0 - (row + 0.5) / height).max(0.0);
            let gradient_gain: f32 =
                (-gradient * GRADIENT_STRENGTH * sky_position * sky_position).exp();
            scale_rgb(pixel, vignette_gain * gradient_gain);
        });
    output
}
