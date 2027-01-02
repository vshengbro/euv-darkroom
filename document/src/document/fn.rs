use super::*;

/// Add area and first moments with compensation so faint tails survive a solid core.
///
/// # Arguments
///
/// - `&mut [f64; 3]` - Running totals in area, horizontal and vertical order.
/// - `&mut [f64; 3]` - Rounding residuals in the same order.
/// - `[f64; 3]` - Next pixel or block's contributions.
fn add_moments(total: &mut [f64; 3], error: &mut [f64; 3], terms: [f64; 3]) {
    for i in 0..3 {
        let value: f64 = terms[i] - error[i];
        let sum: f64 = total[i] + value;
        error[i] = (sum - total[i]) - value;
        total[i] = sum;
    }
}

/// Measure one scalar plane in fixed linear blocks. Merge in image order so
/// scheduling cannot change the exported coordinates or area.
///
/// # Arguments
///
/// - `u32` - Source row stride.
/// - `usize` - Total number of source pixels.
/// - `F` - Read one validated coverage weight by index.
///
/// # Returns
///
/// - `CoverageStats` - Positive support and double-precision weighted geometry.
pub(super) fn coverage_plane<F>(width: u32, count: usize, read: F) -> CoverageStats
where
    F: Fn(usize) -> f32 + Sync,
{
    let blocks: Vec<CoveragePart> = (0..count.div_ceil(METER_BLOCK))
        .into_par_iter()
        .map(|block: usize| {
            let start: usize = block * METER_BLOCK;
            let mut counts: [u64; 2] = [0; 2];
            let mut sums: [f64; 3] = [0.0; 3];
            let mut error: [f64; 3] = [0.0; 3];
            let mut edges: [u32; 4] = [width, u32::MAX, 0, 0];
            for i in start..count.min(start + METER_BLOCK) {
                let value: f32 = read(i);
                if value == 0.0 {
                    continue;
                }
                let x: u32 = i as u32 % width;
                let y: u32 = i as u32 / width;
                let w: f64 = f64::from(value);
                counts[0] += 1;
                counts[1] += u64::from(value == 1.0);
                add_moments(
                    &mut sums,
                    &mut error,
                    [w, w * f64::from(x), w * f64::from(y)],
                );
                edges[0] = edges[0].min(x);
                edges[1] = edges[1].min(y);
                edges[2] = edges[2].max(x);
                edges[3] = y;
            }
            (counts, sums, edges)
        })
        .collect();
    let mut positive: u64 = 0;
    let mut full: u64 = 0;
    let mut total: [f64; 3] = [0.0; 3];
    let mut error: [f64; 3] = [0.0; 3];
    let mut left: u32 = width;
    let mut top: u32 = u32::MAX;
    let mut right: u32 = 0;
    let mut bottom: u32 = 0;
    for ([pixels, solid], terms, [x, y, last_x, last_y]) in blocks {
        if pixels == 0 {
            continue;
        }
        positive += pixels;
        full += solid;
        add_moments(&mut total, &mut error, terms);
        left = left.min(x);
        top = top.min(y);
        right = right.max(last_x);
        bottom = last_y;
    }
    let [area, mx, my]: [f64; 3] = total;
    let bounds: Option<[u32; 4]> =
        (positive > 0).then(|| [left, top, right - left + 1, bottom - top + 1]);
    let center: Option<[f64; 2]> = (positive > 0).then(|| [mx / area, my / area]);
    CoverageStats {
        positive,
        full,
        area,
        bounds,
        center,
    }
}

/// Compares two shared RGBA32F images quickly via pointer identity or parallel chunk equality.
///
/// # Arguments
///
/// - `&Arc<Rgba32FImage>` - First image handle.
/// - `&Arc<Rgba32FImage>` - Second image handle.
///
/// # Returns
///
/// - `bool` - `true` when dimensions and raw samples match.
pub(crate) fn images_equal(a: &Arc<Rgba32FImage>, b: &Arc<Rgba32FImage>) -> bool {
    if Arc::ptr_eq(a, b) {
        return true;
    }
    if a.dimensions() != b.dimensions() {
        return false;
    }
    let ra: &[f32] = a.as_raw();
    let rb: &[f32] = b.as_raw();
    if ra.len() < 262_144 {
        return ra == rb;
    }
    ra.par_chunks(32_768)
        .zip(rb.par_chunks(32_768))
        .all(|(ca, cb): (&[f32], &[f32])| ca == cb)
}

/// Validates image dimensions, finite samples, and alpha range.
///
/// # Arguments
///
/// - `&Rgba32FImage` - The image to validate.
///
/// # Returns
///
/// - `Result<(), String>` - Success or a validation error.
pub(crate) fn validate_image(image: &Rgba32FImage) -> Result<(), String> {
    let (width, height): (u32, u32) = image.dimensions();
    if width == 0 || height == 0 {
        return Err(ERROR_IMAGE_ZERO_DIMS.into());
    }
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(ERROR_IMAGE_LIMIT.into());
    }
    let pixels: &[[f32; 4]] = image.as_raw().as_chunks::<4>().0;
    let (bad_finite, bad_alpha): (bool, bool) = if pixels.len() >= 65_536 {
        pixels
            .par_chunks(8192)
            .map(|chunk: &[[f32; 4]]| {
                let mut nf: bool = false;
                let mut ba: bool = false;
                for p in chunk {
                    if !p[0].is_finite()
                        || !p[1].is_finite()
                        || !p[2].is_finite()
                        || !p[3].is_finite()
                    {
                        nf = true;
                        break;
                    }
                    if !(0.0..=1.0).contains(&p[3]) {
                        ba = true;
                    }
                }
                (nf, ba)
            })
            .reduce(
                || (false, false),
                |a: (bool, bool), b: (bool, bool)| {
                    let nf: bool = a.0 || b.0;
                    let ba: bool = a.1 || b.1;
                    (nf, ba)
                },
            )
    } else {
        let mut nf: bool = false;
        let mut ba: bool = false;
        for p in pixels {
            if !p[0].is_finite() || !p[1].is_finite() || !p[2].is_finite() || !p[3].is_finite() {
                nf = true;
                break;
            }
            if !(0.0..=1.0).contains(&p[3]) {
                ba = true;
            }
        }
        (nf, ba)
    };
    if bad_finite {
        return Err(ERROR_IMAGE_NONFINITE.into());
    }
    if bad_alpha {
        return Err(ERROR_IMAGE_ALPHA.into());
    }
    Ok(())
}

/// Validates finite color samples and the alpha range.
///
/// # Arguments
///
/// - `[f32; 4]` - The straight-alpha color to validate.
///
/// # Returns
///
/// - `Result<(), String>` - Success or a validation error.
pub(crate) fn validate_color(color: [f32; 4]) -> Result<(), String> {
    if color.iter().any(|value: &f32| !value.is_finite()) {
        return Err("color contains non-finite samples".into());
    }
    if !(0.0..=1.0).contains(&color[3]) {
        return Err("color alpha must be in 0..=1".into());
    }
    Ok(())
}

/// Validates the supported UTF-8 layer-name length.
///
/// # Arguments
///
/// - `&str` - The layer name to validate.
///
/// # Returns
///
/// - `Result<(), String>` - Success or a name validation error.
pub(crate) fn validate_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() > MAX_NAME_BYTES {
        return Err("layer name must contain 1..=1024 UTF-8 bytes".into());
    }
    Ok(())
}

/// Computes linear luminance without changing achromatic samples.
///
/// # Arguments
///
/// - `&[f32]` - One straight-alpha RGBA pixel.
///
/// # Returns
///
/// - `Option<f64>` - Visible finite luminance, or `None` for an ineligible pixel.
pub(crate) fn linear_luminance(pixel: &[f32]) -> Option<f64> {
    if !visible_color(pixel) {
        return None;
    }
    let green: f64 = f64::from(pixel[1]);
    Some(green + 0.2126 * (f64::from(pixel[0]) - green) + 0.0722 * (f64::from(pixel[2]) - green))
}

/// Test a straight RGBA pixel before sampling color or brightness.
///
/// # Arguments
///
/// - `&[f32]` - Four channels from the original linear data.
///
/// # Returns
///
/// - `bool` - All channels are finite and alpha is positive.
pub(super) fn visible_color(pixel: &[f32]) -> bool {
    pixel[3] > 0.0 && pixel[..4].iter().all(|v: &f32| v.is_finite())
}

/// Computes inclusive luminosity coverage with a smoothstep transition.
///
/// # Arguments
///
/// - `f32` - Normalized luminance rounded to `f32`.
/// - `f32` - Inclusive lower threshold.
/// - `f32` - Inclusive upper threshold.
/// - `f32` - Transition width in normalized luminance.
///
/// # Returns
///
/// - `f32` - Selection coverage in `0..=1`.
pub(crate) fn luminosity_coverage(normalized: f32, low: f32, high: f32, transition: f32) -> f32 {
    if (low..=high).contains(&normalized) {
        return 1.0;
    }
    if transition <= 0.0 {
        return 0.0;
    }
    let distance: f32 = if normalized < low {
        low - normalized
    } else {
        normalized - high
    };
    let edge: f32 = (1.0 - distance / transition).clamp(0.0, 1.0);
    edge * edge * (3.0 - 2.0 * edge)
}

/// Hashes a zero-based visible-sample ordinal with SplitMix64.
///
/// # Arguments
///
/// - `u64` - The visible-sample ordinal.
///
/// # Returns
///
/// - `u64` - A deterministic non-periodic 64-bit hash.
pub(crate) fn luminosity_sample_hash(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9e37_79b9_7f4a_7c15);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

/// Builds a luminosity selection from the active layer's raw linear pixels.
///
/// Visible samples use all pixels up to 131072. Larger images reserve the final
/// visible pixel and fill 131071 reservoir slots from preceding visible samples:
/// zero-based visible ordinal `i` replaces slot `splitmix64(i) % (i + 1)` when that
/// slot exists. SplitMix64 adds `0x9e3779b97f4a7c15`, then applies
/// `x = (x ^ (x >> 30)) * 0xbf58476d1ce4e5b9`,
/// `x = (x ^ (x >> 27)) * 0x94d049bb133111eb`, and `x ^ (x >> 31)` with wrapping
/// arithmetic. The hash avoids periodic stride aliasing and the reserved final
/// sample covers the end of the image.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Raw active-layer pixels.
/// - `f32` - Inclusive lower normalized luminance.
/// - `f32` - Inclusive upper normalized luminance.
/// - `f32` - Soft transition width in normalized luminance.
/// - `Option<&[f32]>` - Prior coverage for intersection.
///
/// # Returns
///
/// - `Result<Vec<f32>, String>` - Row-major selection coverage or no visible samples.
pub(crate) fn luminosity_selection(
    image: &Rgba32FImage,
    low: f32,
    high: f32,
    transition: f32,
    previous: Option<&[f32]>,
) -> Result<Vec<f32>, String> {
    let pixels: &[f32] = image.as_raw();
    let empty: (usize, f64, f64, usize) = (0, f64::INFINITY, f64::NEG_INFINITY, usize::MAX);
    let (visible_count, full_black, full_white, last_index): (usize, f64, f64, usize) = pixels
        .par_chunks_exact(4)
        .enumerate()
        .fold(
            || empty,
            |stats: (usize, f64, f64, usize), (index, pixel): (usize, &[f32])| {
                let Some(value) = linear_luminance(pixel) else {
                    return stats;
                };
                (stats.0 + 1, stats.1.min(value), stats.2.max(value), index)
            },
        )
        .reduce(
            || empty,
            |left: (usize, f64, f64, usize), right: (usize, f64, f64, usize)| {
                if left.0 == 0 {
                    right
                } else if right.0 == 0 {
                    left
                } else {
                    (
                        left.0 + right.0,
                        left.1.min(right.1),
                        left.2.max(right.2),
                        left.3.max(right.3),
                    )
                }
            },
        );
    if visible_count == 0 {
        return Err(NO_VISIBLE_LUMINANCE.into());
    }
    let capacity: usize = MAX_LUMINOSITY_SAMPLES - 1;
    let mut samples: Vec<f64> = Vec::with_capacity(MAX_LUMINOSITY_SAMPLES);
    let mut ordinal: usize = 0;
    let chunks: &[[f32; 4]] = pixels.as_chunks::<4>().0;
    for (index, pixel) in chunks.iter().enumerate() {
        if index == last_index {
            continue;
        }
        let Some(value) = linear_luminance(pixel) else {
            continue;
        };
        if samples.len() < capacity {
            samples.push(value);
        } else {
            let slot: u64 = luminosity_sample_hash(ordinal as u64) % (ordinal as u64 + 1);
            if slot < capacity as u64 {
                samples[slot as usize] = value;
            }
        }
        ordinal += 1;
    }
    let final_pixel: &[f32] = &pixels[last_index * 4..last_index * 4 + 4];
    let Some(final_value) = linear_luminance(final_pixel) else {
        return Err(NO_VISIBLE_LUMINANCE.into());
    };
    samples.push(final_value);
    let count: usize = samples.len();
    let rank: usize = (count - 1) / 1_000;
    let high_rank: usize = count - 1 - rank;
    samples.select_nth_unstable_by(rank, |a: &f64, b: &f64| a.total_cmp(b));
    let mut black: f64 = samples[rank];
    samples.select_nth_unstable_by(high_rank, |a: &f64, b: &f64| a.total_cmp(b));
    let mut white: f64 = samples[high_rank];
    let flat: bool = if black == white {
        if full_black == full_white {
            true
        } else {
            black = full_black;
            white = full_white;
            false
        }
    } else {
        false
    };
    let selection: Vec<f32> = image
        .as_raw()
        .par_chunks_exact(4)
        .enumerate()
        .map(|(index, pixel): (usize, &[f32])| {
            let Some(value) = linear_luminance(pixel) else {
                return 0.0;
            };
            let value: f64 = value;
            let normalized: f32 = if flat {
                0.5
            } else {
                (((value - black) / (white - black)) as f32).clamp(0.0, 1.0)
            };
            let prior: f32 = previous.map_or(1.0, |values: &[f32]| values[index]);
            luminosity_coverage(normalized, low, high, transition) * prior
        })
        .collect();
    Ok(selection)
}

/// Evaluate a smooth falloff without cancellation near the zero-coverage endpoint.
///
/// # Arguments
///
/// - `f64` - Normalized projected or radial distance.
///
/// # Returns
///
/// - `f32` - Selection weight from one to zero.
pub(super) fn gradient_weight(distance: f64) -> f32 {
    let t: f64 = distance.clamp(0.0, 1.0);
    ((1.0 - t) * (1.0 - t) * (1.0 + 2.0 * t)) as f32
}

/// Keep only the seed component using `ImageMath::flood_fill_mask`.
///
/// # Arguments
///
/// - `&mut [f32]` - Nonnegative color weights; the seed has full coverage.
/// - `usize` - Source row stride in pixels.
/// - `usize` - Row-major index of the sampled pixel.
pub(super) fn retain_connected(values: &mut [f32], width: usize, seed: usize) {
    if width == 0 || values.is_empty() || seed >= values.len() {
        return;
    }
    let height: usize = values.len() / width;
    let mask: Vec<bool> = values.par_iter().map(|&v: &f32| v > 0.0).collect();
    let Ok(filled) =
        ImageMath::flood_fill_mask(&mask, width, height, seed % width, seed / width, false)
    else {
        return;
    };
    values
        .par_iter_mut()
        .zip(filled.par_iter())
        .for_each(|(val, &keep): (&mut f32, &bool)| {
            if !keep {
                *val = 0.0;
            }
        });
}

/// Merge one mutable span of fresh coverage with matching original values.
///
/// # Arguments
///
/// - `&mut [f32]` - Fresh weights in row-major order.
/// - `&[f32]` - Original weights at the same indices.
/// - `SelectionOp` - Combination requested by the caller.
pub(super) fn combine_weights(target: &mut [f32], source: &[f32], operation: SelectionOp) {
    for (value, &original) in target.iter_mut().zip(source) {
        *value = match operation {
            SelectionOp::Replace => *value,
            SelectionOp::Add => original.max(*value),
            SelectionOp::Intersect => original * *value,
            SelectionOp::Subtract => original * (1.0 - *value),
        };
    }
}

/// Builds soft gradient coverage in row-major integer pixel coordinates.
///
/// # Arguments
///
/// - `u32` - Document width in pixels.
/// - `u32` - Document height in pixels.
/// - `(u32, u32)` - Inclusive gradient start pixel.
/// - `(u32, u32)` - Inclusive gradient end pixel.
/// - `GradientShape` - Linear projection or circular radial geometry.
/// - `SelectionOp` - Coverage combination with the optional prior selection.
/// - `Option<&[f32]>` - Prior row-major coverage for non-replacement operations.
///
/// # Returns
///
/// - `Result<Arc<[f32]>, String>` - Soft coverage or a validation error.
pub(crate) fn gradient_selection_coverage(
    width: u32,
    height: u32,
    start: (u32, u32),
    end: (u32, u32),
    shape: GradientShape,
    operation: SelectionOp,
    previous: Option<&[f32]>,
) -> Result<Arc<[f32]>, String> {
    if start.0 >= width || start.1 >= height || end.0 >= width || end.1 >= height {
        return Err(ERROR_GRADIENT_BOUNDS.into());
    }
    if start == end {
        return Err(ERROR_GRADIENT_IDENTICAL.into());
    }
    if operation != SelectionOp::Replace && previous.is_none() {
        return Err(ERROR_GRADIENT_SELECTION_MISSING.into());
    }
    let pixel_count: usize = width as usize * height as usize;
    let mut coverage: Arc<[f32]> = (0..pixel_count).map(|_: usize| 0.0).collect();
    let values: &mut [f32] = Arc::make_mut(&mut coverage);
    let ax: f64 = f64::from(start.0);
    let ay: f64 = f64::from(start.1);
    let vx: f64 = f64::from(end.0) - ax;
    let vy: f64 = f64::from(end.1) - ay;
    let length_squared: f64 = vx * vx + vy * vy;
    let divisor: f64 = match shape {
        GradientShape::Linear => length_squared,
        GradientShape::Radial => length_squared.sqrt(),
    };
    let stride: usize = width as usize;
    let center: usize = start.0 as usize;
    values
        .par_chunks_mut(stride)
        .enumerate()
        .with_min_len(8192_usize.div_ceil(stride))
        .for_each(|(row, target): (usize, &mut [f32])| {
            let py: f64 = row as f64 - ay;
            let start_index: usize = row * stride;
            let prior: Option<&[f32]> =
                previous.map(|all: &[f32]| &all[start_index..start_index + stride]);
            match shape {
                GradientShape::Linear if vx == 0.0 => {
                    target.fill(gradient_weight(py * vy / divisor));
                }
                GradientShape::Linear => {
                    let offset: f64 = py * vy;
                    for (x, value) in target.iter_mut().enumerate() {
                        *value = gradient_weight(((x as f64 - ax) * vx + offset) / divisor);
                    }
                }
                GradientShape::Radial => {
                    let dy_squared: f64 = py * py;
                    if dy_squared >= length_squared {
                        if matches!(operation, SelectionOp::Add | SelectionOp::Subtract)
                            && let Some(source) = prior
                        {
                            target.copy_from_slice(source);
                        }
                        return;
                    }
                    let span: usize = (length_squared - dy_squared).sqrt() as usize;
                    let left: usize = center.saturating_sub(span);
                    let right: usize = (center + span + 1).min(stride);
                    for (column, value) in target[left..right].iter_mut().enumerate() {
                        let px: f64 = (left + column) as f64 - ax;
                        *value = gradient_weight((px * px + dy_squared).sqrt() / divisor);
                    }
                }
            }
            if let Some(source) = prior {
                combine_weights(target, source, operation);
            }
        });
    if matches!(operation, SelectionOp::Intersect | SelectionOp::Subtract)
        && coverage
            .par_chunks(16_384)
            .all(|chunk: &[f32]| chunk.iter().all(|value: &f32| *value == 0.0))
    {
        return Err(ERROR_GRADIENT_EMPTY.into());
    }
    Ok(coverage)
}

/// Validate one four-stop Blend-If ramp `[black_lo, black_hi, white_lo, white_hi]`.
///
/// # Arguments
///
/// - `[f32; 4]` - Four ordered ramp thresholds.
///
/// # Returns
///
/// - `bool` - `true` when finite, within `0..=1`, and non-decreasing.
pub(crate) fn validate_blend_if_ramp(ramp: [f32; 4]) -> bool {
    let [b0, b1, w0, w1]: [f32; 4] = ramp;
    ramp.iter()
        .all(|v: &f32| v.is_finite() && (0.0..=1.0).contains(v))
        && b0 <= b1
        && b1 <= w0
        && w0 <= w1
}

/// Evaluate one scalar value against a Blend-If knockout ramp `[b0, b1, w0, w1]`.
///
/// # Arguments
///
/// - `[f32; 4]` - Ramp thresholds in `0..=1`.
/// - `f32` - Normalized sRGB sample value.
///
/// # Returns
///
/// - `f32` - Smooth transparency multiplier in `[0, 1]`.
pub(crate) fn blend_if_ramp_weight(ramp: [f32; 4], val: f32) -> f32 {
    let [b0, b1, w0, w1]: [f32; 4] = ramp;
    let low_w: f32 = if val <= b0 {
        if b0 <= 0.0 { 1.0 } else { 0.0 }
    } else if val < b1 {
        (val - b0) / (b1 - b0).max(1.0e-6)
    } else {
        1.0
    };
    let high_w: f32 = if val >= w1 {
        if w1 >= 1.0 { 1.0 } else { 0.0 }
    } else if val > w0 {
        (w1 - val) / (w1 - w0).max(1.0e-6)
    } else {
        1.0
    };
    (low_w * high_w).clamp(0.0, 1.0)
}

/// Evaluate complete Source + Underlying Gray/R/G/B Blend-If coverage weight in `[0, 1]`.
///
/// # Arguments
///
/// - `Option<BlendIfConfig>` - Optional full Blend-If configuration.
/// - `[f32; 3]` - Source layer linear RGB.
/// - `[f32; 3]` - Underlying composite linear RGB.
///
/// # Returns
///
/// - `f32` - Combined transparency multiplier in `[0, 1]`.
pub(crate) fn blend_if_config_weight(
    config: Option<BlendIfConfig>,
    src_rgb: [f32; 3],
    dst_rgb: [f32; 3],
) -> f32 {
    let Some(cfg) = config else {
        return 1.0;
    };
    let identity: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
    let mut weight: f32 = 1.0;
    let gray: BlendIfChannel = cfg.get_gray();
    if gray.get_this_layer() != identity {
        let luma: f32 = ColorMath::linear_to_srgb(ColorMath::luminance(src_rgb));
        weight *= blend_if_ramp_weight(gray.get_this_layer(), luma);
    }
    if gray.get_underlying_layer() != identity {
        let luma: f32 = ColorMath::linear_to_srgb(ColorMath::luminance(dst_rgb));
        weight *= blend_if_ramp_weight(gray.get_underlying_layer(), luma);
    }
    let channels: [BlendIfChannel; 3] = [cfg.get_red(), cfg.get_green(), cfg.get_blue()];
    for (c, ch) in channels.iter().enumerate() {
        if ch.get_this_layer() != identity {
            let s: f32 = ColorMath::linear_to_srgb(src_rgb[c]);
            weight *= blend_if_ramp_weight(ch.get_this_layer(), s);
        }
        if ch.get_underlying_layer() != identity {
            let d: f32 = ColorMath::linear_to_srgb(dst_rgb[c]);
            weight *= blend_if_ramp_weight(ch.get_underlying_layer(), d);
        }
    }
    weight.clamp(0.0, 1.0)
}

/// Apply non-destructive mask density to a raw or feathered mask weight.
///
/// # Arguments
///
/// - `f32` - Input mask weight in `0..=1`.
/// - `f32` - Mask density in `0..=1` (`0` = transparent mask, `1` = full mask).
///
/// # Returns
///
/// - `f32` - Effective mask weight in `0..=1`.
pub(crate) fn apply_mask_density(mask_val: f32, density: f32) -> f32 {
    (1.0 - density * (1.0 - mask_val)).clamp(0.0, 1.0)
}

/// Validate that group IDs are unique, parent references exist, and no ancestry cycle exists.
///
/// # Arguments
///
/// - `&[LayerGroup]` - All layer groups in a snapshot.
///
/// # Returns
///
/// - `Result<(), String>` - `Ok(())` when the hierarchy is a valid forest.
pub(crate) fn validate_group_hierarchy(groups: &[LayerGroup]) -> Result<(), String> {
    if groups.len() > MAX_LAYERS {
        return Err(ERROR_LAYER_LIMIT.into());
    }
    for (i, group) in groups.iter().enumerate() {
        if group.get_id() == 0 {
            return Err(ERROR_GROUP_MISSING.into());
        }
        validate_name(group.get_name_ref())?;
        let opacity: f32 = group.get_opacity();
        if !opacity.is_finite() || !(0.0..=1.0).contains(&opacity) {
            return Err(ERROR_OPACITY_RANGE.into());
        }
        if groups[..i]
            .iter()
            .any(|other: &LayerGroup| other.get_id() == group.get_id())
        {
            return Err(ERROR_GROUP_CYCLE.into());
        }
    }
    for group in groups {
        let mut cursor: Option<u32> = group.get_parent_group_id();
        let mut depth: usize = 0;
        while let Some(pid) = cursor {
            if pid == group.get_id() || depth > groups.len() {
                return Err(ERROR_GROUP_CYCLE.into());
            }
            let Some(parent) = groups.iter().find(|g: &&LayerGroup| g.get_id() == pid) else {
                return Err(ERROR_GROUP_MISSING.into());
            };
            cursor = parent.get_parent_group_id();
            depth += 1;
        }
    }
    Ok(())
}

/// Resolve the ordered ancestor group index chain `[outermost, ..., innermost]` for a layer.
///
/// # Arguments
///
/// - `Option<u32>` - Layer's direct `group_id`.
/// - `&[LayerGroup]` - All groups in the document.
///
/// # Returns
///
/// - `Vec<usize>` - Indices into `groups` from outermost ancestor to innermost parent.
fn layer_group_chain(group_id: Option<u32>, groups: &[LayerGroup]) -> Vec<usize> {
    let mut chain: Vec<usize> = Vec::new();
    let mut cursor: Option<u32> = group_id;
    let mut guard: usize = 0;
    while let Some(gid) = cursor {
        if guard > groups.len() {
            break;
        }
        let Some(pos) = groups.iter().position(|g: &LayerGroup| g.get_id() == gid) else {
            break;
        };
        if chain.contains(&pos) {
            break;
        }
        chain.push(pos);
        cursor = groups[pos].get_parent_group_id();
        guard += 1;
    }
    chain.reverse();
    chain
}

/// Build an ordered bottom-to-top hierarchical render tree from flat layers and groups.
///
/// # Arguments
///
/// - `&[Layer]` - Bottom-to-top layers.
/// - `&[LayerGroup]` - Layer group definitions.
///
/// # Returns
///
/// - `Vec<RenderNode>` - Root-level render nodes preserving exact stacking order.
pub(crate) fn build_render_tree(layers: &[Layer], groups: &[LayerGroup]) -> Vec<RenderNode> {
    if groups.is_empty() {
        return (0..layers.len()).map(RenderNode::Layer).collect();
    }
    let chains: Vec<Vec<usize>> = layers
        .iter()
        .map(|layer: &Layer| layer_group_chain(layer.get_group_id(), groups))
        .collect();
    build_render_subtree(0, layers.len(), 0, &chains)
}

/// Recursively partition contiguous layer ranges sharing an ancestor group at depth `level`.
///
/// # Arguments
///
/// - `usize` - Inclusive start layer index.
/// - `usize` - Exclusive end layer index.
/// - `usize` - Current ancestor depth.
/// - `&[Vec<usize>]` - Precomputed ancestor chains per layer.
///
/// # Returns
///
/// - `Vec<RenderNode>` - Ordered nodes for this range and depth.
fn build_render_subtree(
    start: usize,
    end: usize,
    level: usize,
    chains: &[Vec<usize>],
) -> Vec<RenderNode> {
    let mut nodes: Vec<RenderNode> = Vec::new();
    let mut idx: usize = start;
    while idx < end {
        if level >= chains[idx].len() {
            nodes.push(RenderNode::Layer(idx));
            idx += 1;
        } else {
            let gid: usize = chains[idx][level];
            let mut run_end: usize = idx + 1;
            while run_end < end && level < chains[run_end].len() && chains[run_end][level] == gid {
                run_end += 1;
            }
            let children: Vec<RenderNode> = build_render_subtree(idx, run_end, level + 1, chains);
            nodes.push(RenderNode::Group {
                group_idx: gid,
                children,
            });
            idx = run_end;
        }
    }
    nodes
}

/// Compute maximum spatial halo radius required around a dirty rect, tracking clipping feather chains.
///
/// # Arguments
///
/// - `&[RenderNode]` - Hierarchical render tree.
/// - `&State` - Document state.
/// - `&mut u32` - Running feathered-mask halo inherited from the clipping base.
///
/// # Returns
///
/// - `u32` - Pixel padding radius needed around a dirty region.
fn max_render_halo_with_clip(
    nodes: &[RenderNode],
    state: &State,
    clip_base_feather: &mut u32,
) -> u32 {
    let mut pad: u32 = 0;
    for node in nodes {
        match node {
            RenderNode::Layer(li) => {
                let layer: &Layer = &state.get_layers()[*li];
                if !layer.get_visible() {
                    *clip_base_feather = 0;
                    continue;
                }
                let is_tone_adj: bool = layer
                    .get_adjustment()
                    .is_some_and(|adj: &LayerAdjustment| !adj.is_fill_layer());
                if layer.get_opacity() == 0.0 {
                    if !is_tone_adj || !layer.get_clipped() {
                        *clip_base_feather = 0;
                    }
                    continue;
                }
                let raster_feather: u32 = if layer.mask().is_some()
                    && layer.get_mask_enabled()
                    && layer.get_mask_feather() > 0.0
                {
                    (layer.get_mask_feather() * 2.0).ceil() as u32 + 2
                } else {
                    0
                };
                let vector_feather: u32 = layer
                    .get_vector_mask()
                    .filter(|vm: &&VectorMask| vm.get_enabled() && vm.get_feather() > 0.0)
                    .map_or(0, |vm: &VectorMask| {
                        (vm.get_feather() * 2.0).ceil() as u32 + 2
                    });
                let feather_pad: u32 = raster_feather.max(vector_feather);
                let style_pad: u32 = if layer.get_style_visible()
                    && let Some(style) = layer.get_style()
                    && style.is_active()
                {
                    style.max_halo_radius().saturating_add(2)
                } else {
                    0
                };
                let alpha_halo: u32 = if layer.get_clipped() {
                    feather_pad.max(*clip_base_feather)
                } else {
                    feather_pad
                };
                pad = pad.max(alpha_halo.saturating_add(style_pad));
                if !is_tone_adj {
                    *clip_base_feather = alpha_halo;
                } else if !layer.get_clipped() {
                    *clip_base_feather = 0;
                }
            }
            RenderNode::Group {
                group_idx,
                children,
            } => {
                let group: &LayerGroup = &state.get_groups()[*group_idx];
                if !group.get_visible() || group.get_opacity() == 0.0 {
                    *clip_base_feather = 0;
                    continue;
                }
                let mut child_clip: u32 = if group.get_blend() == Blend::PassThrough
                    && group.get_opacity() == 1.0
                    && !group.get_clipped()
                    && group
                        .mask()
                        .filter(|_: &&[f32]| group.get_mask_enabled())
                        .is_none()
                {
                    *clip_base_feather
                } else {
                    0
                };
                let child_halo: u32 = max_render_halo_with_clip(children, state, &mut child_clip);
                let eff_group_halo: u32 = if group.get_clipped() {
                    child_halo.max(*clip_base_feather)
                } else {
                    child_halo
                };
                pad = pad.max(eff_group_halo);
                *clip_base_feather = eff_group_halo;
            }
        }
    }
    pad
}

/// Compute maximum spatial halo radius required around a dirty rect for visible styles and feathered masks.
///
/// # Arguments
///
/// - `&[RenderNode]` - Hierarchical render tree.
/// - `&State` - Document state.
///
/// # Returns
///
/// - `u32` - Pixel padding radius needed around a dirty region.
pub(crate) fn max_render_halo(nodes: &[RenderNode], state: &State) -> u32 {
    let mut clip_base_feather: u32 = 0;
    max_render_halo_with_clip(nodes, state, &mut clip_base_feather)
}

/// Check whether any visible layer in the render tree has an active layer style.
///
/// # Arguments
///
/// - `&[RenderNode]` - Hierarchical render tree.
/// - `&State` - Document state.
///
/// # Returns
///
/// - `bool` - `true` when at least one visible layer requires style rendering.
pub(crate) fn tree_has_active_styles(nodes: &[RenderNode], state: &State) -> bool {
    for node in nodes {
        match node {
            RenderNode::Layer(li) => {
                let layer: &Layer = &state.get_layers()[*li];
                if layer.get_visible()
                    && layer.get_opacity() > 0.0
                    && layer.get_style_visible()
                    && layer
                        .get_style()
                        .is_some_and(|st: &LayerStyle| st.is_active())
                {
                    return true;
                }
            }
            RenderNode::Group {
                group_idx,
                children,
            } => {
                let group: &LayerGroup = &state.get_groups()[*group_idx];
                if group.get_visible()
                    && group.get_opacity() > 0.0
                    && tree_has_active_styles(children, state)
                {
                    return true;
                }
            }
        }
    }
    false
}

/// Check whether any visible layer in the render tree has a non-destructive feathered mask.
///
/// # Arguments
///
/// - `&[RenderNode]` - Hierarchical render tree.
/// - `&State` - Document state.
///
/// # Returns
///
/// - `bool` - `true` when any visible masked layer has `mask_feather > 0`.
pub(crate) fn tree_has_feathered_masks(nodes: &[RenderNode], state: &State) -> bool {
    for node in nodes {
        match node {
            RenderNode::Layer(li) => {
                let layer: &Layer = &state.get_layers()[*li];
                if layer.get_visible()
                    && layer.get_opacity() > 0.0
                    && ((layer.mask().is_some()
                        && layer.get_mask_enabled()
                        && layer.get_mask_feather() > 0.0)
                        || layer
                            .get_vector_mask()
                            .is_some_and(|vm: &VectorMask| vm.get_enabled()))
                {
                    return true;
                }
            }
            RenderNode::Group {
                group_idx,
                children,
            } => {
                let group: &LayerGroup = &state.get_groups()[*group_idx];
                if group.get_visible()
                    && group.get_opacity() > 0.0
                    && tree_has_feathered_masks(children, state)
                {
                    return true;
                }
            }
        }
    }
    false
}

/// Hoist per-layer tone curves, feathered masks, and Blend-If configs once for a working rect starting at `start_layer`.
///
/// # Arguments
///
/// - `u64` - Owning document identifier for sharded cache lookups.
/// - `&State` - Document state.
/// - `RenderRect` - Working rectangle in global coordinates.
/// - `(u32, u32)` - Full document dimensions.
/// - `usize` - First layer index that will actually be rendered (`0` for full tree).
///
/// # Returns
///
/// - `Vec<PreparedLayer>` - Precomputed per-layer caches indexed by layer index.
pub(crate) fn prepare_layers_for_rect_from(
    doc_id: u64,
    state: &State,
    work: RenderRect,
    doc_dims: (u32, u32),
    start_layer: usize,
) -> Vec<PreparedLayer> {
    let doc_w: usize = doc_dims.0 as usize;
    let ww: usize = work.get_w() as usize;
    let wh: usize = work.get_h() as usize;
    let wx: usize = work.get_x() as usize;
    let wy: usize = work.get_y() as usize;
    let full_frame: bool = work.get_x() == 0
        && work.get_y() == 0
        && work.get_w() == doc_dims.0
        && work.get_h() == doc_dims.1;
    state
        .get_layers()
        .iter()
        .enumerate()
        .map(|(idx, layer): (usize, &Layer)| {
            if idx < start_layer {
                return PreparedLayer {
                    curves: None,
                    feathered_mask_full: None,
                    feathered_mask_local: None,
                    vector_mask_full: None,
                    vector_mask_local: None,
                    blend_if: None,
                    has_style: false,
                };
            }
            let curves: Option<[Tone; 4]> = layer.tone_table();
            let (feathered_mask_full, feathered_mask_local): (
                Option<Arc<[f32]>>,
                Option<Vec<f32>>,
            ) = if layer.get_visible()
                && layer.get_mask_enabled()
                && layer.get_mask_feather() > 0.0
                && let Some(raw_arc) = layer.mask.as_ref()
            {
                let feather: f32 = layer.get_mask_feather();
                if full_frame {
                    (
                        Some(cached_feathered_mask(doc_id, raw_arc, doc_dims, feather)),
                        None,
                    )
                } else if let Some(hit) =
                    lookup_feathered_mask_cached(doc_id, raw_arc, doc_dims, feather)
                {
                    (Some(hit), None)
                } else {
                    let mut cropped: Vec<f32> = vec![0.0; ww * wh];
                    for ly in 0..wh {
                        let src_off: usize = (wy + ly) * doc_w + wx;
                        cropped[ly * ww..(ly + 1) * ww]
                            .copy_from_slice(&raw_arc[src_off..src_off + ww]);
                    }
                    (
                        None,
                        Some(fast_blur_plane(
                            &cropped,
                            (work.get_w(), work.get_h()),
                            feather,
                        )),
                    )
                }
            } else {
                (None, None)
            };
            let (vector_mask_full, vector_mask_local): (Option<Arc<[f32]>>, Option<Vec<f32>>) =
                if layer.get_visible()
                    && let Some(vm) = layer
                        .get_vector_mask()
                        .filter(|vm: &&VectorMask| vm.get_enabled())
                {
                    if full_frame {
                        (Some(cached_vector_mask(doc_id, vm, doc_dims)), None)
                    } else if let Some(hit) = lookup_vector_mask_cached(doc_id, vm, doc_dims) {
                        (Some(hit), None)
                    } else {
                        (
                            None,
                            Some(rasterize_vector_mask_rect(
                                vm,
                                (work.get_x(), work.get_y()),
                                (work.get_w(), work.get_h()),
                            )),
                        )
                    }
                } else {
                    (None, None)
                };
            let blend_if: Option<BlendIfConfig> = layer
                .resolved_blend_if()
                .filter(|cfg: &BlendIfConfig| !cfg.is_identity());
            let has_style: bool = layer.get_style_visible()
                && layer
                    .get_style()
                    .is_some_and(|st: &LayerStyle| st.is_active());
            PreparedLayer {
                curves,
                feathered_mask_full,
                feathered_mask_local,
                vector_mask_full,
                vector_mask_local,
                blend_if,
                has_style,
            }
        })
        .collect()
}

/// Evaluate one layer's effective mask sample at global index `doc_idx` and local region index `local_idx`.
///
/// # Arguments
///
/// - `&Layer` - Layer owning the mask.
/// - `&PreparedLayer` - Precomputed feathered mask cache.
/// - `usize` - Row-major index in the full document.
/// - `usize` - Row-major index in the working rect.
///
/// # Returns
///
/// - `f32` - Effective mask weight in `0..=1` incorporating mask density and feather.
fn effective_mask_sample(
    layer: &Layer,
    prep: &PreparedLayer,
    doc_idx: usize,
    local_idx: usize,
) -> f32 {
    let raster_w: f32 = if !layer.get_mask_enabled() {
        1.0
    } else if let Some(feathered) = prep.feathered_mask_full.as_deref() {
        let density: f32 = layer.get_mask_density();
        if density == 1.0 {
            feathered[doc_idx]
        } else {
            apply_mask_density(feathered[doc_idx], density)
        }
    } else if let Some(feathered) = prep.feathered_mask_local.as_ref() {
        let density: f32 = layer.get_mask_density();
        if density == 1.0 {
            feathered[local_idx]
        } else {
            apply_mask_density(feathered[local_idx], density)
        }
    } else if let Some(mask) = layer.mask() {
        let density: f32 = layer.get_mask_density();
        if density == 1.0 {
            mask[doc_idx]
        } else {
            apply_mask_density(mask[doc_idx], density)
        }
    } else {
        1.0
    };
    let vec_w: f32 = if let Some(vm) = prep.vector_mask_full.as_deref() {
        vm[doc_idx]
    } else if let Some(vm) = prep.vector_mask_local.as_ref() {
        vm[local_idx]
    } else {
        1.0
    };
    raster_w * vec_w
}

/// Cross-fade two straight-alpha RGBA pixels in premultiplied space by weight `eff` in `0..=1`.
///
/// # Arguments
///
/// - `[f32; 4]` - Base straight-alpha RGBA pixel.
/// - `[f32; 4]` - Target straight-alpha RGBA pixel.
/// - `f32` - Cross-fade weight in `0..=1`.
///
/// # Returns
///
/// - `[f32; 4]` - Cross-faded straight-alpha RGBA pixel.
pub(crate) fn crossfade_straight_rgba(base: [f32; 4], target: [f32; 4], eff: f32) -> [f32; 4] {
    if eff <= 0.0 {
        return base;
    }
    if eff >= 1.0 {
        return target;
    }
    let inv: f32 = 1.0 - eff;
    let ba: f32 = base[3].clamp(0.0, 1.0);
    let ta: f32 = target[3].clamp(0.0, 1.0);
    let out_a: f32 = ba * inv + ta * eff;
    if out_a <= 1.0e-7 {
        return [0.0; 4];
    }
    let mut out: [f32; 4] = [0.0, 0.0, 0.0, out_a];
    for c in 0..3 {
        out[c] = (base[c] * ba * inv + target[c] * ta * eff) / out_a;
    }
    out
}

/// Composite a render tree into a working rectangle using the L1-cached strip fast-path when no styles are active.
///
/// # Arguments
///
/// - `u64` - Owning document identifier for sharded cache lookups.
/// - `&[RenderNode]` - Hierarchical render tree.
/// - `&State` - Document snapshot.
/// - `&[PreparedLayer]` - Precomputed per-layer caches.
/// - `RenderRect` - Working rectangle in global coordinates.
/// - `(u32, u32)` - Full document dimensions.
///
/// # Returns
///
/// - `Rgba32FImage` - Rendered straight-alpha linear HDR pixels for `work`.
pub(crate) fn render_tree_for_rect(
    doc_id: u64,
    nodes: &[RenderNode],
    state: &State,
    prepared: &[PreparedLayer],
    work: RenderRect,
    doc_dims: (u32, u32),
) -> Rgba32FImage {
    let ctx: RenderContext<'_> = RenderContext {
        doc_id,
        state,
        prepared,
        work,
        doc_dims,
    };
    if !tree_has_active_styles(nodes, state) {
        return render_tree_fast_strips(nodes, &ctx);
    }
    let ww: usize = work.get_w() as usize;
    let wh: usize = work.get_h() as usize;
    let mut output: Rgba32FImage = Rgba32FImage::new(work.get_w(), work.get_h());
    let mut clip: Vec<f32> = vec![1.0; ww * wh];
    let mut prev_valid: bool = false;
    render_nodes_styled(nodes, &ctx, output.as_mut(), &mut clip, &mut prev_valid);
    output
}

/// Composites a suffix of top-level render nodes from a read-only full-frame prefix canvas into a new output image.
///
/// # Arguments
///
/// - `u64` - Owning document identifier for sharded cache lookups.
/// - `&[RenderNode]` - Suffix render nodes ordered bottom-to-top.
/// - `&State` - Document snapshot.
/// - `&[PreparedLayer]` - Precomputed per-layer caches.
/// - `RenderRect` - Working rectangle in global coordinates.
/// - `(u32, u32)` - Full document dimensions.
/// - `&Rgba32FImage` - Full-frame cached prefix canvas.
///
/// # Returns
///
/// - `Rgba32FImage` - Rendered pixels for `work`.
pub(crate) fn render_tree_from_prefix(
    doc_id: u64,
    nodes: &[RenderNode],
    state: &State,
    prepared: &[PreparedLayer],
    work: RenderRect,
    doc_dims: (u32, u32),
    prefix: &Rgba32FImage,
) -> Rgba32FImage {
    let mut output: Rgba32FImage = if work.get_x() == 0
        && work.get_y() == 0
        && work.get_w() == doc_dims.0
        && work.get_h() == doc_dims.1
    {
        prefix.clone()
    } else {
        crop_imm(
            prefix,
            work.get_x(),
            work.get_y(),
            work.get_w(),
            work.get_h(),
        )
        .to_image()
    };
    render_tree_onto_canvas(doc_id, nodes, state, prepared, work, doc_dims, &mut output);
    output
}

/// Composites a suffix of top-level render nodes directly onto a pre-rendered prefix canvas.
///
/// # Arguments
///
/// - `u64` - Owning document identifier for sharded cache lookups.
/// - `&[RenderNode]` - Suffix render nodes ordered bottom-to-top.
/// - `&State` - Document snapshot.
/// - `&[PreparedLayer]` - Precomputed per-layer caches.
/// - `RenderRect` - Working rectangle in global coordinates.
/// - `(u32, u32)` - Full document dimensions.
/// - `&mut Rgba32FImage` - Pre-rendered prefix canvas updated in place.
pub(crate) fn render_tree_onto_canvas(
    doc_id: u64,
    nodes: &[RenderNode],
    state: &State,
    prepared: &[PreparedLayer],
    work: RenderRect,
    doc_dims: (u32, u32),
    output: &mut Rgba32FImage,
) {
    let ctx: RenderContext<'_> = RenderContext {
        doc_id,
        state,
        prepared,
        work,
        doc_dims,
    };
    if !tree_has_active_styles(nodes, state) {
        let ww: usize = ctx.work.get_w() as usize;
        output
            .as_mut()
            .par_chunks_exact_mut(ww * 4)
            .enumerate()
            .with_min_len(COMPOSITOR_MIN_ROWS)
            .for_each(|(ly, out_row): (usize, &mut [f32])| {
                let mut sx: usize = 0;
                while sx < ww {
                    let len: usize = (ww - sx).min(COMPOSITOR_STRIP_LEN);
                    let mut acc: [[f32; 4]; COMPOSITOR_STRIP_LEN] =
                        [[0.0; 4]; COMPOSITOR_STRIP_LEN];
                    let dst_slice: &mut [f32] = &mut out_row[sx * 4..(sx + len) * 4];
                    for (k, px) in acc[..len].iter_mut().enumerate() {
                        let off: usize = k * 4;
                        *px = [
                            dst_slice[off],
                            dst_slice[off + 1],
                            dst_slice[off + 2],
                            dst_slice[off + 3],
                        ];
                    }
                    let mut clip: [f32; COMPOSITOR_STRIP_LEN] = [1.0; COMPOSITOR_STRIP_LEN];
                    let mut prev_valid: bool = false;
                    eval_nodes_strip(
                        nodes,
                        &ctx,
                        (ly, sx, len),
                        &mut acc,
                        &mut clip,
                        &mut prev_valid,
                    );
                    for (k, px) in acc[..len].iter().enumerate() {
                        let off: usize = k * 4;
                        dst_slice[off] = px[0];
                        dst_slice[off + 1] = px[1];
                        dst_slice[off + 2] = px[2];
                        dst_slice[off + 3] = px[3];
                    }
                    sx += len;
                }
            });
        return;
    }
    let ww: usize = work.get_w() as usize;
    let wh: usize = work.get_h() as usize;
    let mut clip: Vec<f32> = vec![1.0; ww * wh];
    let mut prev_valid: bool = false;
    render_nodes_styled(nodes, &ctx, output.as_mut(), &mut clip, &mut prev_valid);
}

/// Ultra-fast single-pass row-strip parallel compositor keeping all intermediate state in L1 cache.
///
/// # Arguments
///
/// - `&[RenderNode]` - Hierarchical render tree (without active layer styles).
/// - `&RenderContext<'_>` - Immutable render context.
///
/// # Returns
///
/// - `Rgba32FImage` - Rendered straight-alpha linear HDR pixels for `work`.
fn render_tree_fast_strips(nodes: &[RenderNode], ctx: &RenderContext<'_>) -> Rgba32FImage {
    let ww: usize = ctx.work.get_w() as usize;
    let mut output: Rgba32FImage = Rgba32FImage::new(ctx.work.get_w(), ctx.work.get_h());
    output
        .as_mut()
        .par_chunks_exact_mut(ww * 4)
        .enumerate()
        .with_min_len(COMPOSITOR_MIN_ROWS)
        .for_each(|(ly, out_row): (usize, &mut [f32])| {
            let mut sx: usize = 0;
            while sx < ww {
                let len: usize = (ww - sx).min(COMPOSITOR_STRIP_LEN);
                let mut acc: [[f32; 4]; COMPOSITOR_STRIP_LEN] = [[0.0; 4]; COMPOSITOR_STRIP_LEN];
                let mut clip: [f32; COMPOSITOR_STRIP_LEN] = [1.0; COMPOSITOR_STRIP_LEN];
                let mut prev_valid: bool = false;
                eval_nodes_strip(
                    nodes,
                    ctx,
                    (ly, sx, len),
                    &mut acc,
                    &mut clip,
                    &mut prev_valid,
                );
                let dst_slice: &mut [f32] = &mut out_row[sx * 4..(sx + len) * 4];
                for (k, px) in acc[..len].iter().enumerate() {
                    let off: usize = k * 4;
                    dst_slice[off] = px[0];
                    dst_slice[off + 1] = px[1];
                    dst_slice[off + 2] = px[2];
                    dst_slice[off + 3] = px[3];
                }
                sx += len;
            }
        });
    output
}

/// Evaluate a slice of render nodes across a horizontal L1-resident strip of up to 256 pixels.
///
/// # Arguments
///
/// - `&[RenderNode]` - Nodes ordered bottom-to-top.
/// - `&RenderContext<'_>` - Immutable render context.
/// - `(usize, usize, usize)` - Strip location `(local_y, start_x, length)`.
/// - `&mut [[f32; 4]; COMPOSITOR_STRIP_LEN]` - Running straight-alpha strip buffer.
/// - `&mut [f32; COMPOSITOR_STRIP_LEN]` - Running immediate-base clipping alpha buffer.
/// - `&mut bool` - Whether the previous sibling established a valid clipping base.
fn eval_nodes_strip(
    nodes: &[RenderNode],
    ctx: &RenderContext<'_>,
    strip: (usize, usize, usize),
    acc: &mut [[f32; 4]; COMPOSITOR_STRIP_LEN],
    clip: &mut [f32; COMPOSITOR_STRIP_LEN],
    prev_valid: &mut bool,
) {
    let state: &State = ctx.state;
    let prepared: &[PreparedLayer] = ctx.prepared;
    let work: RenderRect = ctx.work;
    let doc_dims: (u32, u32) = ctx.doc_dims;
    let (ly, sx, len): (usize, usize, usize) = strip;
    let doc_w: usize = doc_dims.0 as usize;
    let ww: usize = work.get_w() as usize;
    let gx0: u32 = work.get_x() + sx as u32;
    let gy: u32 = work.get_y() + ly as u32;
    let doc_row_base: usize = gy as usize * doc_w + gx0 as usize;
    let local_row_base: usize = ly * ww + sx;
    for (node_idx, node) in nodes.iter().enumerate() {
        let next_may_clip: bool =
            nodes
                .get(node_idx + 1)
                .is_some_and(|next: &RenderNode| match next {
                    RenderNode::Layer(li) => state.get_layers()[*li].get_clipped(),
                    RenderNode::Group { group_idx, .. } => {
                        state.get_groups()[*group_idx].get_clipped()
                    }
                });
        match node {
            RenderNode::Layer(li) => {
                let layer: &Layer = &state.get_layers()[*li];
                if !layer.get_visible() {
                    *prev_valid = false;
                    continue;
                }
                let clipped: bool = layer.get_clipped() && *prev_valid;
                let opacity: f32 = layer.get_opacity();
                let adj_opt: Option<&LayerAdjustment> = layer.get_adjustment();
                let is_tone_adj: bool =
                    adj_opt.is_some_and(|adj: &LayerAdjustment| !adj.is_fill_layer());
                if opacity == 0.0 {
                    if !is_tone_adj {
                        clip[..len].fill(0.0);
                        *prev_valid = true;
                    } else if !clipped {
                        *prev_valid = false;
                    }
                    continue;
                }
                let prep: &PreparedLayer = &prepared[*li];
                let fill_opacity: f32 = layer.get_fill_opacity();
                let blend: Blend = layer.get_blend();
                let core_mode: BlendMode = blend.to_core_mode();
                let has_vm: bool =
                    prep.vector_mask_full.is_some() || prep.vector_mask_local.is_some();
                let has_mask: bool = (layer.get_mask_enabled() && layer.mask().is_some()) || has_vm;
                if let Some(adj) = adj_opt {
                    if !adj.is_fill_layer() {
                        for k in 0..len {
                            let dst: &mut [f32; 4] = &mut acc[k];
                            if dst[3] <= 0.0 {
                                continue;
                            }
                            let c_w: f32 = if clipped { clip[k] } else { 1.0 };
                            let m_w: f32 = if has_mask {
                                effective_mask_sample(
                                    layer,
                                    prep,
                                    doc_row_base + k,
                                    local_row_base + k,
                                )
                            } else {
                                1.0
                            };
                            let eff: f32 = opacity * fill_opacity * m_w * c_w;
                            if eff <= 0.0 {
                                continue;
                            }
                            let orig: [f32; 3] = [dst[0], dst[1], dst[2]];
                            let bif: f32 = blend_if_config_weight(prep.blend_if, orig, orig);
                            let w: f32 = (eff * bif).clamp(0.0, 1.0);
                            if w <= 0.0 {
                                continue;
                            }
                            let adjusted: [f32; 3] = apply_adjustment_rgb(adj, orig);
                            let blended: [f32; 3] = core_mode.blend_rgb(orig, adjusted);
                            dst[0] = orig[0] + (blended[0] - orig[0]) * w;
                            dst[1] = orig[1] + (blended[1] - orig[1]) * w;
                            dst[2] = orig[2] + (blended[2] - orig[2]) * w;
                        }
                        *prev_valid = clipped;
                        continue;
                    }
                    for k in 0..len {
                        let gx: u32 = gx0 + k as u32;
                        let fill_px: [f32; 4] = sample_fill_layer(adj, gx, gy, doc_dims);
                        let c_w: f32 = if clipped { clip[k] } else { 1.0 };
                        let m_w: f32 = if has_mask {
                            effective_mask_sample(layer, prep, doc_row_base + k, local_row_base + k)
                        } else {
                            1.0
                        };
                        let own_alpha: f32 = fill_px[3] * m_w * opacity * c_w;
                        clip[k] = own_alpha;
                        let dst: [f32; 4] = acc[k];
                        let bif: f32 = blend_if_config_weight(
                            prep.blend_if,
                            [fill_px[0], fill_px[1], fill_px[2]],
                            [dst[0], dst[1], dst[2]],
                        );
                        let eff: f32 = own_alpha * fill_opacity * bif;
                        if eff > 0.0 {
                            acc[k] = core_mode.composite_pixel(
                                dst,
                                [fill_px[0], fill_px[1], fill_px[2], eff],
                                gx,
                                gy,
                            );
                        }
                    }
                    *prev_valid = true;
                    continue;
                }
                let raw_strip: &[f32] =
                    &layer.get_image().as_raw()[doc_row_base * 4..(doc_row_base + len) * 4];
                let fast_normal: bool = !clipped
                    && !next_may_clip
                    && blend == Blend::Normal
                    && prep.curves.is_none()
                    && prep.blend_if.is_none()
                    && !has_mask;
                if fast_normal {
                    let eff_op: f32 = opacity * fill_opacity;
                    for (k, slot) in acc.iter_mut().enumerate().take(len) {
                        let off: usize = k * 4;
                        let sa: f32 = (raw_strip[off + 3] * eff_op).clamp(0.0, 1.0);
                        if sa <= 0.0 {
                            continue;
                        }
                        let sr: f32 = raw_strip[off];
                        let sg: f32 = raw_strip[off + 1];
                        let sb: f32 = raw_strip[off + 2];
                        let dst: [f32; 4] = *slot;
                        let da: f32 = dst[3].clamp(0.0, 1.0);
                        if sa >= 1.0 || da <= 0.0 {
                            *slot = [sr, sg, sb, sa];
                        } else {
                            let inv: f32 = 1.0 - sa;
                            let out_a: f32 = sa + da * inv;
                            let inv_out: f32 = 1.0 / out_a;
                            let da_inv: f32 = da * inv;
                            *slot = [
                                (sr * sa + dst[0] * da_inv) * inv_out,
                                (sg * sa + dst[1] * da_inv) * inv_out,
                                (sb * sa + dst[2] * da_inv) * inv_out,
                                out_a,
                            ];
                        }
                    }
                    *prev_valid = true;
                    continue;
                }
                let curves_ref: Option<&[Tone; 4]> = prep.curves.as_ref();
                let eff_op: f32 = opacity * fill_opacity;
                for k in 0..len {
                    let off: usize = k * 4;
                    let src_px: &[f32] = &raw_strip[off..off + 4];
                    let c_w: f32 = if clipped { clip[k] } else { 1.0 };
                    let m_w: f32 = if has_mask {
                        effective_mask_sample(layer, prep, doc_row_base + k, local_row_base + k)
                    } else {
                        1.0
                    };
                    let own_alpha: f32 = src_px[3] * m_w * opacity * c_w;
                    if next_may_clip || clipped {
                        clip[k] = own_alpha;
                    }
                    if own_alpha <= 0.0 {
                        continue;
                    }
                    let [r, g, b]: [f32; 3] = if curves_ref.is_some() {
                        Tone::rgb(curves_ref, src_px)
                    } else {
                        [src_px[0], src_px[1], src_px[2]]
                    };
                    let dst: [f32; 4] = acc[k];
                    let bif: f32 = if prep.blend_if.is_some() {
                        blend_if_config_weight(prep.blend_if, [r, g, b], [dst[0], dst[1], dst[2]])
                    } else {
                        1.0
                    };
                    let sa: f32 = if next_may_clip || clipped {
                        own_alpha * fill_opacity * bif
                    } else {
                        src_px[3] * m_w * eff_op * bif
                    };
                    if sa > 0.0 {
                        acc[k] = core_mode.composite_pixel(dst, [r, g, b, sa], gx0 + k as u32, gy);
                    }
                }
                *prev_valid = true;
            }
            RenderNode::Group {
                group_idx,
                children,
            } => {
                let group: &LayerGroup = &state.get_groups()[*group_idx];
                if !group.get_visible() {
                    *prev_valid = false;
                    continue;
                }
                let g_clipped: bool = group.get_clipped() && *prev_valid;
                let g_op: f32 = group.get_opacity();
                if g_op == 0.0 {
                    clip[..len].fill(0.0);
                    *prev_valid = true;
                    continue;
                }
                let g_mask: Option<&[f32]> =
                    group.mask().filter(|_: &&[f32]| group.get_mask_enabled());
                if group.get_blend() == Blend::PassThrough {
                    if g_op == 1.0 && g_mask.is_none() && !g_clipped {
                        eval_nodes_strip(children, ctx, strip, acc, clip, prev_valid);
                    } else {
                        let mut pt_acc: [[f32; 4]; COMPOSITOR_STRIP_LEN] = *acc;
                        let mut pt_clip: [f32; COMPOSITOR_STRIP_LEN] = [1.0; COMPOSITOR_STRIP_LEN];
                        let mut pt_valid: bool = false;
                        eval_nodes_strip(
                            children,
                            ctx,
                            strip,
                            &mut pt_acc,
                            &mut pt_clip,
                            &mut pt_valid,
                        );
                        for k in 0..len {
                            let c_w: f32 = if g_clipped { clip[k] } else { 1.0 };
                            let m_w: f32 = g_mask.map_or(1.0, |m: &[f32]| m[doc_row_base + k]);
                            let eff: f32 = (g_op * m_w * c_w).clamp(0.0, 1.0);
                            acc[k] = crossfade_straight_rgba(acc[k], pt_acc[k], eff);
                            clip[k] = pt_acc[k][3] * eff;
                        }
                        *prev_valid = true;
                    }
                } else {
                    let mut grp_acc: [[f32; 4]; COMPOSITOR_STRIP_LEN] =
                        [[0.0; 4]; COMPOSITOR_STRIP_LEN];
                    let mut grp_clip: [f32; COMPOSITOR_STRIP_LEN] = [1.0; COMPOSITOR_STRIP_LEN];
                    let mut grp_valid: bool = false;
                    eval_nodes_strip(
                        children,
                        ctx,
                        strip,
                        &mut grp_acc,
                        &mut grp_clip,
                        &mut grp_valid,
                    );
                    let mode: BlendMode = group.get_blend().to_core_mode();
                    for k in 0..len {
                        let c_w: f32 = if g_clipped { clip[k] } else { 1.0 };
                        let m_w: f32 = g_mask.map_or(1.0, |m: &[f32]| m[doc_row_base + k]);
                        let sa: f32 = grp_acc[k][3] * g_op * m_w * c_w;
                        clip[k] = sa;
                        if sa > 0.0 {
                            acc[k] = mode.composite_pixel(
                                acc[k],
                                [grp_acc[k][0], grp_acc[k][1], grp_acc[k][2], sa],
                                gx0 + k as u32,
                                gy,
                            );
                        }
                    }
                    *prev_valid = true;
                }
            }
        }
    }
}

/// Evaluate a slice of render nodes across a working rectangle when layer styles are present.
///
/// # Arguments
///
/// - `&[RenderNode]` - Nodes ordered bottom-to-top.
/// - `&RenderContext<'_>` - Immutable render context.
/// - `&mut [f32]` - Destination straight-alpha RGBA canvas slice for `work`.
/// - `&mut [f32]` - Running clipping coverage plane for `work`.
/// - `&mut bool` - Whether the previous sibling established a valid clipping base.
fn render_nodes_styled(
    nodes: &[RenderNode],
    ctx: &RenderContext<'_>,
    canvas: &mut [f32],
    clip_buf: &mut [f32],
    prev_valid: &mut bool,
) {
    let state: &State = ctx.state;
    let prepared: &[PreparedLayer] = ctx.prepared;
    let work: RenderRect = ctx.work;
    let doc_dims: (u32, u32) = ctx.doc_dims;
    let ww: usize = work.get_w() as usize;
    let wh: usize = work.get_h() as usize;
    let wx: usize = work.get_x() as usize;
    let wy: usize = work.get_y() as usize;
    let doc_w: usize = doc_dims.0 as usize;
    let region_pixels: usize = ww * wh;
    for node in nodes {
        match node {
            RenderNode::Layer(li) => {
                let layer: &Layer = &state.get_layers()[*li];
                if !layer.get_visible() {
                    *prev_valid = false;
                    continue;
                }
                let clipped: bool = layer.get_clipped() && *prev_valid;
                let opacity: f32 = layer.get_opacity();
                let adj_opt: Option<&LayerAdjustment> = layer.get_adjustment();
                let is_tone_adj: bool =
                    adj_opt.is_some_and(|adj: &LayerAdjustment| !adj.is_fill_layer());
                if opacity == 0.0 {
                    if !is_tone_adj {
                        clip_buf.fill(0.0);
                        *prev_valid = true;
                    } else if !clipped {
                        *prev_valid = false;
                    }
                    continue;
                }
                let prep: &PreparedLayer = &prepared[*li];
                let blend: Blend = layer.get_blend();
                let core_mode: BlendMode = blend.to_core_mode();
                let fill_opacity: f32 = layer.get_fill_opacity();
                if let Some(adj) = adj_opt
                    && !adj.is_fill_layer()
                {
                    let clip_slice: &[f32] = clip_buf;
                    canvas.par_chunks_exact_mut(ww * 4).enumerate().for_each(
                        |(ly, row): (usize, &mut [f32])| {
                            let gy: usize = wy + ly;
                            let doc_row: usize = gy * doc_w + wx;
                            let loc_row: usize = ly * ww;
                            for lx in 0..ww {
                                let px: &mut [f32] = &mut row[lx * 4..lx * 4 + 4];
                                if px[3] <= 0.0 {
                                    continue;
                                }
                                let c_w: f32 = if clipped {
                                    clip_slice[loc_row + lx]
                                } else {
                                    1.0
                                };
                                let m_w: f32 =
                                    effective_mask_sample(layer, prep, doc_row + lx, loc_row + lx);
                                let eff: f32 = opacity * fill_opacity * m_w * c_w;
                                if eff <= 0.0 {
                                    continue;
                                }
                                let orig: [f32; 3] = [px[0], px[1], px[2]];
                                let bif: f32 = blend_if_config_weight(prep.blend_if, orig, orig);
                                let w: f32 = (eff * bif).clamp(0.0, 1.0);
                                if w <= 0.0 {
                                    continue;
                                }
                                let adjusted: [f32; 3] = apply_adjustment_rgb(adj, orig);
                                let blended: [f32; 3] = core_mode.blend_rgb(orig, adjusted);
                                px[0] = orig[0] + (blended[0] - orig[0]) * w;
                                px[1] = orig[1] + (blended[1] - orig[1]) * w;
                                px[2] = orig[2] + (blended[2] - orig[2]) * w;
                            }
                        },
                    );
                    *prev_valid = clipped;
                    continue;
                }
                let style_opt: Option<&LayerStyle> = layer
                    .style
                    .as_ref()
                    .filter(|_: &&LayerStyle| prep.has_style);
                let full_frame: bool = work.get_x() == 0
                    && work.get_y() == 0
                    && work.get_w() == doc_dims.0
                    && work.get_h() == doc_dims.1;
                let style_halos: Option<ResolvedStyleHalos> = if let Some(style) = style_opt {
                    if !clipped {
                        let halo_key: StyleHalosKey = build_style_halos_key(layer, style, doc_dims);
                        if let Some(hit) = lookup_style_halos_full(ctx.doc_id, &halo_key) {
                            Some(ResolvedStyleHalos {
                                halos: hit,
                                halo_dims: doc_dims,
                                halo_off: (work.get_x(), work.get_y()),
                            })
                        } else {
                            let raw: &[f32] = layer.get_image().as_raw();
                            let eff_alpha: Vec<f32> = (0..region_pixels)
                                .into_par_iter()
                                .map(|loc: usize| {
                                    let ly: usize = loc / ww;
                                    let lx: usize = loc % ww;
                                    let doc_idx: usize = (wy + ly) * doc_w + (wx + lx);
                                    let src_a: f32 = if let Some(adj) = adj_opt {
                                        sample_fill_layer(
                                            adj,
                                            (wx + lx) as u32,
                                            (wy + ly) as u32,
                                            doc_dims,
                                        )[3]
                                    } else {
                                        raw[doc_idx * 4 + 3]
                                    };
                                    let m_w: f32 = effective_mask_sample(layer, prep, doc_idx, loc);
                                    src_a * m_w * opacity
                                })
                                .collect();
                            let computed: Arc<CachedStyleHalos> =
                                Arc::new(compute_layer_style_halos(
                                    &eff_alpha,
                                    (work.get_w(), work.get_h()),
                                    style,
                                ));
                            if full_frame {
                                store_style_halos_full(ctx.doc_id, halo_key, Arc::clone(&computed));
                            }
                            Some(ResolvedStyleHalos {
                                halos: computed,
                                halo_dims: (work.get_w(), work.get_h()),
                                halo_off: (0, 0),
                            })
                        }
                    } else {
                        let clip_slice: &[f32] = clip_buf;
                        let raw: &[f32] = layer.get_image().as_raw();
                        let eff_alpha: Vec<f32> = (0..region_pixels)
                            .into_par_iter()
                            .map(|loc: usize| {
                                let ly: usize = loc / ww;
                                let lx: usize = loc % ww;
                                let doc_idx: usize = (wy + ly) * doc_w + (wx + lx);
                                let src_a: f32 = if let Some(adj) = adj_opt {
                                    sample_fill_layer(
                                        adj,
                                        (wx + lx) as u32,
                                        (wy + ly) as u32,
                                        doc_dims,
                                    )[3]
                                } else {
                                    raw[doc_idx * 4 + 3]
                                };
                                let m_w: f32 = effective_mask_sample(layer, prep, doc_idx, loc);
                                src_a * m_w * opacity * clip_slice[loc]
                            })
                            .collect();
                        let computed: Arc<CachedStyleHalos> = Arc::new(compute_layer_style_halos(
                            &eff_alpha,
                            (work.get_w(), work.get_h()),
                            style,
                        ));
                        Some(ResolvedStyleHalos {
                            halos: computed,
                            halo_dims: (work.get_w(), work.get_h()),
                            halo_off: (0, 0),
                        })
                    }
                } else {
                    None
                };
                if let (Some(style), Some(resolved)) = (style_opt, style_halos.as_ref())
                    && style.has_behind_effects()
                {
                    render_layer_style_behind_halos(
                        canvas,
                        &resolved.halos,
                        (
                            resolved.halo_dims,
                            (work.get_w(), work.get_h()),
                            resolved.halo_off,
                        ),
                        (work.get_x(), work.get_y()),
                        style,
                    );
                }
                let raw: &[f32] = layer.get_image().as_raw();
                let curves_ref: Option<&[Tone; 4]> = prep.curves.as_ref();
                canvas
                    .par_chunks_exact_mut(ww * 4)
                    .zip(clip_buf.par_chunks_exact_mut(ww))
                    .enumerate()
                    .for_each(|(ly, (row, clip_row)): (usize, (&mut [f32], &mut [f32]))| {
                        let gy: u32 = (wy + ly) as u32;
                        let doc_row: usize = (wy + ly) * doc_w + wx;
                        let loc_row: usize = ly * ww;
                        for lx in 0..ww {
                            let gx: u32 = (wx + lx) as u32;
                            let doc_idx: usize = doc_row + lx;
                            let loc_idx: usize = loc_row + lx;
                            let (rgb, src_a): ([f32; 3], f32) = if let Some(adj) = adj_opt {
                                let p: [f32; 4] = sample_fill_layer(adj, gx, gy, doc_dims);
                                ([p[0], p[1], p[2]], p[3])
                            } else {
                                let sp: &[f32] = &raw[doc_idx * 4..doc_idx * 4 + 4];
                                (Tone::rgb(curves_ref, sp), sp[3])
                            };
                            let c_w: f32 = if clipped { clip_row[lx] } else { 1.0 };
                            let m_w: f32 = effective_mask_sample(layer, prep, doc_idx, loc_idx);
                            let own_alpha: f32 = src_a * m_w * opacity * c_w;
                            clip_row[lx] = own_alpha;
                            if own_alpha <= 0.0 {
                                continue;
                            }
                            let px: &mut [f32] = &mut row[lx * 4..lx * 4 + 4];
                            let dst: [f32; 4] = [px[0], px[1], px[2], px[3]];
                            let bif: f32 = blend_if_config_weight(
                                prep.blend_if,
                                rgb,
                                [dst[0], dst[1], dst[2]],
                            );
                            let sa: f32 = own_alpha * fill_opacity * bif;
                            if sa > 0.0 {
                                let out: [f32; 4] = core_mode.composite_pixel(
                                    dst,
                                    [rgb[0], rgb[1], rgb[2], sa],
                                    gx,
                                    gy,
                                );
                                px.copy_from_slice(&out);
                            }
                        }
                    });
                if let (Some(style), Some(resolved)) = (style_opt, style_halos.as_ref())
                    && style.has_interior_effects()
                {
                    render_layer_style_interior_halos(
                        canvas,
                        &resolved.halos,
                        (
                            resolved.halo_dims,
                            (work.get_w(), work.get_h()),
                            resolved.halo_off,
                        ),
                        (work.get_x(), work.get_y()),
                        doc_dims,
                        style,
                    );
                }
                *prev_valid = true;
            }
            RenderNode::Group {
                group_idx,
                children,
            } => {
                let group: &LayerGroup = &state.get_groups()[*group_idx];
                if !group.get_visible() {
                    *prev_valid = false;
                    continue;
                }
                let g_clipped: bool = group.get_clipped() && *prev_valid;
                let g_op: f32 = group.get_opacity();
                if g_op == 0.0 {
                    clip_buf.fill(0.0);
                    *prev_valid = true;
                    continue;
                }
                let g_mask: Option<&[f32]> =
                    group.mask().filter(|_: &&[f32]| group.get_mask_enabled());
                if group.get_blend() == Blend::PassThrough {
                    if g_op == 1.0 && g_mask.is_none() && !g_clipped {
                        render_nodes_styled(children, ctx, canvas, clip_buf, prev_valid);
                    } else {
                        let mut pt_canvas: Vec<f32> = canvas.to_vec();
                        let mut pt_clip: Vec<f32> = vec![1.0; region_pixels];
                        let mut pt_valid: bool = false;
                        render_nodes_styled(
                            children,
                            ctx,
                            &mut pt_canvas,
                            &mut pt_clip,
                            &mut pt_valid,
                        );
                        canvas
                            .par_chunks_exact_mut(ww * 4)
                            .zip(clip_buf.par_chunks_exact_mut(ww))
                            .enumerate()
                            .for_each(
                                |(ly, (row, clip_row)): (usize, (&mut [f32], &mut [f32]))| {
                                    let doc_row: usize = (wy + ly) * doc_w + wx;
                                    let pt_row: &[f32] = &pt_canvas[ly * ww * 4..(ly + 1) * ww * 4];
                                    for lx in 0..ww {
                                        let c_w: f32 = if g_clipped { clip_row[lx] } else { 1.0 };
                                        let m_w: f32 =
                                            g_mask.map_or(1.0, |m: &[f32]| m[doc_row + lx]);
                                        let eff: f32 = (g_op * m_w * c_w).clamp(0.0, 1.0);
                                        let off: usize = lx * 4;
                                        let base_px: [f32; 4] =
                                            [row[off], row[off + 1], row[off + 2], row[off + 3]];
                                        let pt_px: [f32; 4] = [
                                            pt_row[off],
                                            pt_row[off + 1],
                                            pt_row[off + 2],
                                            pt_row[off + 3],
                                        ];
                                        let out: [f32; 4] =
                                            crossfade_straight_rgba(base_px, pt_px, eff);
                                        row[off..off + 4].copy_from_slice(&out);
                                        clip_row[lx] = pt_px[3] * eff;
                                    }
                                },
                            );
                        *prev_valid = true;
                    }
                } else {
                    let mut grp_canvas: Vec<f32> = vec![0.0; region_pixels * 4];
                    let mut grp_clip: Vec<f32> = vec![1.0; region_pixels];
                    let mut grp_valid: bool = false;
                    render_nodes_styled(
                        children,
                        ctx,
                        &mut grp_canvas,
                        &mut grp_clip,
                        &mut grp_valid,
                    );
                    let mode: BlendMode = group.get_blend().to_core_mode();
                    canvas
                        .par_chunks_exact_mut(ww * 4)
                        .zip(clip_buf.par_chunks_exact_mut(ww))
                        .enumerate()
                        .for_each(|(ly, (row, clip_row)): (usize, (&mut [f32], &mut [f32]))| {
                            let gy: u32 = (wy + ly) as u32;
                            let doc_row: usize = (wy + ly) * doc_w + wx;
                            let g_row: &[f32] = &grp_canvas[ly * ww * 4..(ly + 1) * ww * 4];
                            for lx in 0..ww {
                                let off: usize = lx * 4;
                                let c_w: f32 = if g_clipped { clip_row[lx] } else { 1.0 };
                                let m_w: f32 = g_mask.map_or(1.0, |m: &[f32]| m[doc_row + lx]);
                                let sa: f32 = g_row[off + 3] * g_op * m_w * c_w;
                                clip_row[lx] = sa;
                                if sa > 0.0 {
                                    let dst: [f32; 4] =
                                        [row[off], row[off + 1], row[off + 2], row[off + 3]];
                                    let out: [f32; 4] = mode.composite_pixel(
                                        dst,
                                        [g_row[off], g_row[off + 1], g_row[off + 2], sa],
                                        (wx + lx) as u32,
                                        gy,
                                    );
                                    row[off..off + 4].copy_from_slice(&out);
                                }
                            }
                        });
                    *prev_valid = true;
                }
            }
        }
    }
}

/// Evaluate a hierarchical render tree at one pixel index for `sample_composite`, `meter`, and `color_range`.
///
/// # Arguments
///
/// - `&[RenderNode]` - Hierarchical render tree.
/// - `&PixelContext<'_>` - Pixel location and precomputed state references.
/// - `&mut [f32; 4]` - Running straight-alpha pixel accumulator.
/// - `&mut f32` - Running clipping coverage.
/// - `&mut bool` - Whether the previous sibling established a valid clipping base.
pub(crate) fn composite_nodes_at_pixel(
    nodes: &[RenderNode],
    ctx: &PixelContext<'_>,
    result: &mut [f32; 4],
    previous: &mut f32,
    prev_valid: &mut bool,
) {
    let state: &State = ctx.state;
    let tables: &[Option<[Tone; 4]>] = ctx.tables;
    let index: usize = ctx.index;
    let x: u32 = ctx.x;
    let y: u32 = ctx.y;
    let doc_dims: (u32, u32) = ctx.doc_dims;
    for node in nodes {
        match node {
            RenderNode::Layer(li) => {
                let layer: &Layer = &state.get_layers()[*li];
                if !layer.get_visible() {
                    *previous = 1.0;
                    *prev_valid = false;
                    continue;
                }
                let clipped: bool = layer.get_clipped() && *prev_valid;
                let opacity: f32 = layer.get_opacity();
                let adj_opt: Option<&LayerAdjustment> = layer.get_adjustment();
                let is_tone_adj: bool =
                    adj_opt.is_some_and(|adj: &LayerAdjustment| !adj.is_fill_layer());
                if opacity == 0.0 {
                    if !is_tone_adj {
                        *previous = 0.0;
                        *prev_valid = true;
                    } else if !clipped {
                        *prev_valid = false;
                    }
                    continue;
                }
                let mask_val: f32 = layer
                    .mask()
                    .filter(|_: &&[f32]| layer.get_mask_enabled())
                    .map_or(1.0, |v: &[f32]| {
                        apply_mask_density(v[index], layer.get_mask_density())
                    });
                let clip: f32 = if clipped { *previous } else { 1.0 };
                let bif_cfg: Option<BlendIfConfig> = layer.resolved_blend_if();
                if let Some(adjustment) = adj_opt {
                    if adjustment.is_fill_layer() {
                        let fill_px: [f32; 4] = sample_fill_layer(adjustment, x, y, doc_dims);
                        let bif: f32 = blend_if_config_weight(
                            bif_cfg,
                            [fill_px[0], fill_px[1], fill_px[2]],
                            [result[0], result[1], result[2]],
                        );
                        *previous = fill_px[3] * mask_val * opacity * clip;
                        *prev_valid = true;
                        let eff: f32 = *previous * layer.get_fill_opacity() * bif;
                        if eff > 0.0 {
                            composite_xy(
                                result,
                                [fill_px[0], fill_px[1], fill_px[2], eff],
                                layer.get_blend(),
                                x,
                                y,
                            );
                        }
                        continue;
                    }
                    let eff: f32 = opacity * layer.get_fill_opacity() * mask_val * clip;
                    if eff > 0.0 && result[3] > 0.0 {
                        let orig: [f32; 3] = [result[0], result[1], result[2]];
                        let adj: [f32; 3] = apply_adjustment_rgb(adjustment, orig);
                        let blended: [f32; 3] =
                            layer.get_blend().to_core_mode().blend_rgb(orig, adj);
                        let bif: f32 = blend_if_config_weight(bif_cfg, orig, orig);
                        let w: f32 = (eff * bif).clamp(0.0, 1.0);
                        for c in 0..3 {
                            result[c] = orig[c] + (blended[c] - orig[c]) * w;
                        }
                    }
                    *previous = clip;
                    *prev_valid = clipped;
                    continue;
                }
                let pixel: &[f32] = &layer.get_image().as_raw()[index * 4..index * 4 + 4];
                let [r, g, b]: [f32; 3] = Tone::rgb(tables[*li].as_ref(), pixel);
                let bif: f32 =
                    blend_if_config_weight(bif_cfg, [r, g, b], [result[0], result[1], result[2]]);
                *previous = pixel[3] * mask_val * opacity * clip;
                *prev_valid = true;
                let eff: f32 = *previous * layer.get_fill_opacity() * bif;
                if eff > 0.0 {
                    composite_xy(result, [r, g, b, eff], layer.get_blend(), x, y);
                }
            }
            RenderNode::Group {
                group_idx,
                children,
            } => {
                let group: &LayerGroup = &state.get_groups()[*group_idx];
                if !group.get_visible() {
                    *previous = 1.0;
                    *prev_valid = false;
                    continue;
                }
                let g_clipped: bool = group.get_clipped() && *prev_valid;
                let g_op: f32 = group.get_opacity();
                if g_op == 0.0 {
                    *previous = 0.0;
                    *prev_valid = true;
                    continue;
                }
                let g_mask: f32 = group
                    .mask()
                    .filter(|_: &&[f32]| group.get_mask_enabled())
                    .map_or(1.0, |m: &[f32]| m[index]);
                let g_clip: f32 = if g_clipped { *previous } else { 1.0 };
                if group.get_blend() == Blend::PassThrough {
                    if g_op == 1.0 && g_mask == 1.0 && !g_clipped {
                        composite_nodes_at_pixel(children, ctx, result, previous, prev_valid);
                    } else {
                        let mut pt_res: [f32; 4] = *result;
                        let mut pt_prev: f32 = 1.0;
                        let mut pt_valid: bool = false;
                        composite_nodes_at_pixel(
                            children,
                            ctx,
                            &mut pt_res,
                            &mut pt_prev,
                            &mut pt_valid,
                        );
                        let eff: f32 = (g_op * g_mask * g_clip).clamp(0.0, 1.0);
                        *result = crossfade_straight_rgba(*result, pt_res, eff);
                        *previous = pt_res[3] * eff;
                        *prev_valid = true;
                    }
                } else {
                    let mut grp_res: [f32; 4] = [0.0; 4];
                    let mut grp_prev: f32 = 1.0;
                    let mut grp_valid: bool = false;
                    composite_nodes_at_pixel(
                        children,
                        ctx,
                        &mut grp_res,
                        &mut grp_prev,
                        &mut grp_valid,
                    );
                    let sa: f32 = grp_res[3] * g_op * g_mask * g_clip;
                    *previous = sa;
                    *prev_valid = true;
                    if sa > 0.0 {
                        composite_xy(
                            result,
                            [grp_res[0], grp_res[1], grp_res[2], sa],
                            group.get_blend(),
                            x,
                            y,
                        );
                    }
                }
            }
        }
    }
}

/// Return a concise English history label describing an [`Edit`] operation.
///
/// # Arguments
///
/// - `&Edit` - Document edit variant.
///
/// # Returns
///
/// - `String` - Descriptive snapshot title.
pub(crate) fn describe_edit(edit: &Edit) -> String {
    match edit {
        Edit::Add(name, _) => format!("Add Layer: {name}"),
        Edit::AddMany(list) => format!("Import {} Layers", list.len()),
        Edit::Stack(name, _) => format!("Stack: {name}"),
        Edit::Align(_) => HISTORY_ALIGN.to_owned(),
        Edit::Replace(_) => HISTORY_REPLACE.to_owned(),
        Edit::Filter(_) => HISTORY_FILTER.to_owned(),
        Edit::Select(index) => format!("Select Layer {}", index + 1),
        Edit::Duplicate => HISTORY_DUPLICATE.to_owned(),
        Edit::Delete => HISTORY_DELETE.to_owned(),
        Edit::Up => HISTORY_UP.to_owned(),
        Edit::Down => HISTORY_DOWN.to_owned(),
        Edit::Toggle => HISTORY_TOGGLE.to_owned(),
        Edit::ToggleClipping => HISTORY_CLIPPING.to_owned(),
        Edit::Solo => HISTORY_SOLO.to_owned(),
        Edit::Others => HISTORY_OTHERS.to_owned(),
        Edit::Opacity(v) => format!("Opacity {:.0}%", v * 100.0),
        Edit::Blend(b) => format!("Blend: {}", b.key()),
        Edit::Rename(name) => format!("Rename: {name}"),
        Edit::Flatten => HISTORY_FLATTEN.to_owned(),
        Edit::MergeDown => HISTORY_MERGE_DOWN.to_owned(),
        Edit::Rotate => HISTORY_ROTATE.to_owned(),
        Edit::FlipX => HISTORY_FLIP_X.to_owned(),
        Edit::FlipY => HISTORY_FLIP_Y.to_owned(),
        Edit::Resize(w, h) | Edit::ResizeFiltered(w, h, _) => format!("Resize {w}x{h}"),
        Edit::Crop(_, _, w, h) => format!("Crop {w}x{h}"),
        Edit::TrimOpaque => HISTORY_TRIM.to_owned(),
        Edit::Rect(_, _, _, _) => HISTORY_RECT.to_owned(),
        Edit::Ellipse(_, _, _, _) => HISTORY_ELLIPSE.to_owned(),
        Edit::GradientSelection(_, _, _, _) => HISTORY_GRADIENT_SEL.to_owned(),
        Edit::ColorRange(_, _, _, _, _) => HISTORY_COLOR_RANGE.to_owned(),
        Edit::Deselect => HISTORY_DESELECT.to_owned(),
        Edit::InvertSelection => HISTORY_INVERT_SEL.to_owned(),
        Edit::ExpandSelection(r) => format!("Expand Selection {r}px"),
        Edit::ContractSelection(r) => format!("Contract Selection {r}px"),
        Edit::SelectionRim(r) => format!("Selection Rim {r}px"),
        Edit::Coverage(_, _) => HISTORY_COVERAGE.to_owned(),
        Edit::Luminosity(_, _, _, _) => HISTORY_LUMINOSITY.to_owned(),
        Edit::RevealSelection => HISTORY_REVEAL_SEL.to_owned(),
        Edit::LoadMask => HISTORY_LOAD_MASK.to_owned(),
        Edit::LayerSelection(_, _) => HISTORY_LAYER_SEL.to_owned(),
        Edit::Mask | Edit::ClearMask | Edit::InvertMask => HISTORY_ALPHA_MASK.to_owned(),
        Edit::LayerMask
        | Edit::ToggleMask
        | Edit::ReverseMask
        | Edit::RemoveMask
        | Edit::ApplyMask => HISTORY_LAYER_MASK.to_owned(),
        Edit::Curves(_) => HISTORY_CURVES.to_owned(),
        Edit::Move(dx, dy) => format!("Move Layer ({dx}, {dy})"),
        Edit::Stroke(_, _, _, _) => HISTORY_STROKE.to_owned(),
        Edit::CloneStamp(_, _, _, _, _) | Edit::CloneStampAll(_, _, _, _, _) => {
            HISTORY_STAMP.to_owned()
        }
        Edit::Fill(_) => HISTORY_FILL.to_owned(),
        Edit::Feather(r) => format!("Feather {r:.1}px"),
        Edit::Wand(_, _) | Edit::MagicWand(_, _, _, _, _) => HISTORY_WAND.to_owned(),
        Edit::LinearGradient(_, _)
        | Edit::RadialGradient(_, _)
        | Edit::GradientFill(_, _, _, _, _, _) => HISTORY_GRADIENT.to_owned(),
        Edit::AddAdjustment(name, _) => format!("Adjustment Layer: {name}"),
        Edit::SetAdjustment(_) => HISTORY_ADJUST.to_owned(),
        Edit::SetLayerStyle(_) => HISTORY_STYLE.to_owned(),
        Edit::SetLockAlpha(_) => HISTORY_LOCK_ALPHA.to_owned(),
        Edit::SetLockPixels(_) => HISTORY_LOCK_PIXELS.to_owned(),
        Edit::SetFillOpacity(v) => format!("Fill Opacity {:.0}%", v * 100.0),
        Edit::SetBlendIf(_) => HISTORY_BLEND_IF.to_owned(),
        Edit::SetGroup(_) => HISTORY_GROUP.to_owned(),
        Edit::SpotHeal(_, _, _) => HISTORY_SPOT_HEAL.to_owned(),
        Edit::HealBrush(_, _, _, _, _, _) => HISTORY_HEAL.to_owned(),
        Edit::RetouchStroke(_, _, _, _, _, _) => HISTORY_RETOUCH.to_owned(),
        Edit::FreeTransform(_, _, _, _, _) => HISTORY_TRANSFORM.to_owned(),
        Edit::PerspectiveTransform(_, _) => HISTORY_PERSPECTIVE.to_owned(),
        Edit::Liquify(_, _, _, _) => HISTORY_LIQUIFY.to_owned(),
        Edit::CanvasSize(w, h, _, _) => format!("Canvas Size {w}x{h}"),
        Edit::Lasso(_, _) => HISTORY_LASSO.to_owned(),
        Edit::SmoothSelection(r) => format!("Smooth Selection {r}px"),
        Edit::BorderSelection(r) => format!("Border Selection {r}px"),
        Edit::SaveChannel(name) => format!("Save Channel: {name}"),
        Edit::LoadChannel(name, _) => format!("Load Channel: {name}"),
        Edit::DeleteChannel(name) => format!("Delete Channel: {name}"),
        Edit::FrequencySeparation(r) => format!("Frequency Separation {r}px"),
        Edit::EdgeRefineSelection(r, _) => format!("Edge Refine Selection {r}px"),
        Edit::CreateGroup(name, _, _) => format!("Create Group: {name}"),
        Edit::Ungroup(_) => HISTORY_UNGROUP.to_owned(),
        Edit::SetGroupProps(_, _) => HISTORY_GROUP_PROPS.to_owned(),
        Edit::ToggleGroupExpanded(_) => HISTORY_GROUP_EXPAND.to_owned(),
        Edit::GroupMaskAction(_, _) => HISTORY_GROUP_MASK.to_owned(),
        Edit::SetMaskDensity(_) => HISTORY_MASK_DENSITY.to_owned(),
        Edit::SetMaskFeather(_) => HISTORY_MASK_FEATHER.to_owned(),
        Edit::SetMaskLinked(_) => HISTORY_MASK_LINKED.to_owned(),
        Edit::SetBlendIfConfig(_) => HISTORY_BLEND_IF.to_owned(),
        Edit::ContentAwareFill => HISTORY_CONTENT_AWARE_FILL.to_owned(),
        Edit::AddShapeLayer(name, _) => format!("Shape Layer: {name}"),
        Edit::SetVectorMask(_) => HISTORY_VECTOR_MASK.to_owned(),
        Edit::StrokePath(_, _, _) => HISTORY_STROKE_PATH.to_owned(),
        Edit::PathToSelection(_, _) => HISTORY_PATH_SEL.to_owned(),
        Edit::AddTextLayer(name, _) => format!("Text Layer: {name}"),
        Edit::UpdateTextLayer(_) => HISTORY_TEXT_UPDATE.to_owned(),
        Edit::RasterizeTextLayer => HISTORY_TEXT_RASTERIZE.to_owned(),
        Edit::ConvertToSmartObject => HISTORY_SMART_CONVERT.to_owned(),
        Edit::AddSmartFilter(_) => HISTORY_SMART_FILTER_ADD.to_owned(),
        Edit::UpdateSmartFilter(_, _) => HISTORY_SMART_FILTER_UPDATE.to_owned(),
        Edit::RemoveSmartFilter(_) => HISTORY_SMART_FILTER_REMOVE.to_owned(),
        Edit::RasterizeSmartObject => HISTORY_SMART_RASTERIZE.to_owned(),
        Edit::BrushStroke(_, _, _, _) => HISTORY_BRUSH_PRESET.to_owned(),
        Edit::FloodFill(_, _, _, _, _, _) => HISTORY_FLOOD_FILL.to_owned(),
        Edit::MixerBrush(_, _) => HISTORY_MIXER_BRUSH.to_owned(),
        Edit::PatternStamp(_, _, _, _, _, _, _) => HISTORY_PATTERN_STAMP.to_owned(),
        Edit::EdgeDecontaminate(_) => HISTORY_DECONTAMINATE.to_owned(),
        Edit::QuickSelect(_, _, _) => HISTORY_QUICK_SELECT.to_owned(),
        Edit::SelectSubject => HISTORY_SELECT_SUBJECT.to_owned(),
        Edit::MeshWarp(_, _, _, _) => HISTORY_MESH_WARP.to_owned(),
        Edit::PuppetWarp(_, _, _) => HISTORY_PUPPET_WARP.to_owned(),
        Edit::AddGuide(_) | Edit::RemoveGuide(_) | Edit::ClearGuides => HISTORY_GUIDE.to_owned(),
        Edit::SetGridConfig(_) => HISTORY_GRID.to_owned(),
        Edit::AddArtboard(_) | Edit::RemoveArtboard(_) => HISTORY_ARTBOARD.to_owned(),
        Edit::AddSlice(_) | Edit::RemoveSlice(_) => HISTORY_SLICE.to_owned(),
        Edit::SetLayerStyleVisible(_) => HISTORY_STYLE_VISIBLE.to_owned(),
        Edit::SaveLayerComp(_, _, _, _, _) => HISTORY_LAYER_COMP_SAVE.to_owned(),
        Edit::ApplyLayerComp(_) => HISTORY_LAYER_COMP_APPLY.to_owned(),
        Edit::RemoveLayerComp(_) => HISTORY_LAYER_COMP_REMOVE.to_owned(),
        Edit::SelectColorRange(_, _, _) => HISTORY_SELECT_COLOR_RANGE.to_owned(),
        Edit::SelectLuminosityRange(_, _, _, _, _) => HISTORY_SELECT_LUMINOSITY_RANGE.to_owned(),
        Edit::SelectFocusArea(_, _, _) => HISTORY_SELECT_FOCUS_AREA.to_owned(),
        Edit::HighPass(_) => HISTORY_HIGH_PASS.to_owned(),
        Edit::MotionBlur(_, _) => HISTORY_MOTION_BLUR.to_owned(),
        Edit::RadialBlur(_, _, _) => HISTORY_RADIAL_BLUR.to_owned(),
        Edit::DisplacementMap(_, _, _, _, _, _) => HISTORY_DISPLACEMENT_MAP.to_owned(),
        Edit::ApplyLiquify(_, _) => HISTORY_LIQUIFY.to_owned(),
        Edit::CloneStampStroke(_, _) => HISTORY_STAMP.to_owned(),
        Edit::HealingBrushStroke(_, _) => HISTORY_HEAL.to_owned(),
        Edit::GradientFillPro(_) => HISTORY_GRADIENT.to_owned(),
        Edit::LensBlur(_, _, _, _, _) => HISTORY_LENS_BLUR.to_owned(),
        Edit::MinimumFilter(_) => HISTORY_MINIMUM_FILTER.to_owned(),
        Edit::MaximumFilter(_) => HISTORY_MAXIMUM_FILTER.to_owned(),
        Edit::PerspectiveWarp { .. } => HISTORY_PERSPECTIVE_WARP.to_owned(),
        Edit::MatchColor { .. } => HISTORY_MATCH_COLOR.to_owned(),
    }
}

/// Composites one straight-alpha pixel at `(x, y)` using HDR-safe Photoshop blend math.
///
/// # Arguments
///
/// - `&mut [f32]` - Four destination samples.
/// - `[f32; 4]` - Source color with effective alpha.
/// - `Blend` - Mode for the intersection.
/// - `u32` - Pixel column (used for Dissolve).
/// - `u32` - Pixel row (used for Dissolve).
pub(crate) fn composite_xy(out: &mut [f32], src: [f32; 4], mode: Blend, x: u32, y: u32) {
    let dst: [f32; 4] = [out[0], out[1], out[2], out[3]];
    let res: [f32; 4] = mode.to_core_mode().composite_pixel(dst, src, x, y);
    out.copy_from_slice(&res);
}

/// Compares shared coverage, taking the constant-time path for snapshots.
///
/// # Arguments
///
/// - `&Option<Arc<[f32]>>` - Candidate plane.
/// - `&Option<Arc<[f32]>>` - Previous plane.
///
/// # Returns
///
/// - `bool` - Whether coverage is identical.
pub(crate) fn coverage_eq(a: &Option<Arc<[f32]>>, b: &Option<Arc<[f32]>>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => Arc::ptr_eq(x, y) || x == y,
        (None, None) => true,
        _ => false,
    }
}
/// Find the largest rectangle of fully covered pixels with a monotonic histogram.
/// Equal areas prefer the topmost, then leftmost, then widest rectangle.
/// Transposing very wide scans bounds scratch space without copying image data.
///
/// # Arguments
///
/// - `&Layer` - Input pixels and optional enabled coverage mask.
///
/// # Returns
///
/// - `Result<(u32, u32, u32, u32), String>` - Left, top, width and height, or no coverage.
pub(crate) fn opaque_bounds(layer: &Layer) -> Result<(u32, u32, u32, u32), String> {
    let image: &Rgba32FImage = layer.get_image();
    let mask: Option<&[f32]> = layer.mask().filter(|_: &&[f32]| layer.get_mask_enabled());
    let (width, height): (u32, u32) = image.dimensions();
    let transposed: bool = width > height.saturating_mul(4);
    let (columns, rows): (u32, u32) = if transposed {
        (height, width)
    } else {
        (width, height)
    };
    let mut heights: Vec<u32> = vec![0; columns as usize + 1];
    let mut spans: Vec<(u32, u32)> = Vec::with_capacity(columns as usize);
    let mut best: (u32, u32, u32, u32) = (0, 0, 0, 0);
    let mut largest: u64 = 0;
    for row in 0..rows {
        for (column, run) in heights[..columns as usize].iter_mut().enumerate() {
            let index: usize = if transposed {
                column * width as usize + row as usize
            } else {
                row as usize * width as usize + column
            };
            let covered: bool = image.as_raw()[4 * index + 3] == 1.0
                && mask.is_none_or(|m: &[f32]| m[index] == 1.0);
            *run = if covered { *run + 1 } else { 0 };
        }
        for (right, &level) in heights.iter().enumerate() {
            let mut left: u32 = right as u32;
            while let Some(&(start, high)) = spans.last() {
                if high <= level {
                    break;
                }
                spans.pop();
                left = start;
                let wide: u32 = right as u32 - start;
                let area: u64 = u64::from(wide) * u64::from(high);
                let top: u32 = row + 1 - high;
                let (x, y, w, h): (u32, u32, u32, u32) = if transposed {
                    (top, start, high, wide)
                } else {
                    (start, top, wide, high)
                };
                if area > largest
                    || area == largest
                        && ((y, x) < (best.1, best.0) || (y, x) == (best.1, best.0) && w > best.2)
                {
                    largest = area;
                    best = (x, y, w, h);
                }
            }
            if level > 0
                && spans
                    .last()
                    .is_none_or(|&(_, previous): &(u32, u32)| previous < level)
            {
                spans.push((left, level));
            }
        }
    }
    if largest == 0 {
        return Err(NO_OPAQUE_PIXELS.into());
    }
    Ok(best)
}

/// Tests whether pixel `(x, y)` on a masked or fill layer has positive effective alpha.
///
/// # Arguments
///
/// - `usize` - Column index `x`.
/// - `usize` - Row index `y`.
/// - `&LayerAlphaScan<'_>` - Immutable layer alpha scan context.
///
/// # Returns
///
/// - `bool` - `true` when finite effective alpha exceeds `0.0`.
fn pixel_has_positive_alpha(x: usize, y: usize, scan: &LayerAlphaScan<'_>) -> bool {
    let idx: usize = y * scan.dims.0 as usize + x;
    let src_a: f32 = if let Some(adj) = scan.fill_adj {
        sample_fill_layer(adj, x as u32, y as u32, scan.dims)[3]
    } else {
        scan.px_all[idx][3]
    };
    if !src_a.is_finite() || src_a <= 0.0 {
        return false;
    }
    let mut m: f32 = 1.0;
    if let Some(rm) = scan.raster_mask {
        m *= apply_mask_density(rm[idx], scan.mask_density);
    }
    if let Some(vm) = scan.vector_mask {
        m *= vm[idx];
    }
    m.is_finite() && (src_a * m) > 0.0
}

/// Scans one row from both left and right ends to find the leftmost and rightmost visible pixels.
///
/// # Arguments
///
/// - `usize` - Row index `y`.
/// - `&LayerAlphaScan<'_>` - Immutable layer alpha scan context.
///
/// # Returns
///
/// - `Option<(usize, usize)>` - Inclusive `(first_x, last_x)` span or `None` when the row is transparent.
fn scan_nontransparent_row(y: usize, scan: &LayerAlphaScan<'_>) -> Option<(usize, usize)> {
    let w: usize = scan.dims.0 as usize;
    if scan.simple_raster {
        let row_off: usize = y * w;
        let row: &[[f32; 4]] = &scan.px_all[row_off..row_off + w];
        let first: usize = row
            .iter()
            .position(|p: &[f32; 4]| p[3].is_finite() && p[3] > 0.0)?;
        let last: usize = row
            .iter()
            .rposition(|p: &[f32; 4]| p[3].is_finite() && p[3] > 0.0)?;
        return Some((first, last));
    }
    let first: usize = (0..w).find(|&x: &usize| pixel_has_positive_alpha(x, y, scan))?;
    let last: usize = (first..w)
        .rev()
        .find(|&x: &usize| pixel_has_positive_alpha(x, y, scan))?;
    Some((first, last))
}

/// Computes the tight axis-aligned bounding box `(x, y, width, height)` of all pixels with positive effective alpha.
///
/// Scans each row from both left and right ends to skip opaque interiors in O(perimeter) time,
/// parallelizing row chunks on large canvases and honoring enabled raster masks, feathering, density,
/// vector masks, and fill adjustment layers.
///
/// # Arguments
///
/// - `&Layer` - Layer to inspect.
/// - `u64` - Owning document identifier for sharded cache lookups.
///
/// # Returns
///
/// - `Option<(u32, u32, u32, u32)>` - Tight `(min_x, min_y, width, height)` or `None` when fully transparent.
pub(crate) fn layer_nontransparent_bounds(
    layer: &Layer,
    doc_id: u64,
) -> Option<(u32, u32, u32, u32)> {
    let image: &Rgba32FImage = layer.get_image();
    let dims: (u32, u32) = image.dimensions();
    let w: usize = dims.0 as usize;
    let h: usize = dims.1 as usize;
    if w == 0 || h == 0 {
        return None;
    }
    let fill_adj: Option<&LayerAdjustment> = layer
        .adjustment
        .as_ref()
        .filter(|adj: &&LayerAdjustment| adj.is_fill_layer());
    let has_raster_mask: bool = layer.get_mask_enabled() && layer.mask.is_some();
    let feathered_mask: Option<Arc<[f32]>> = if has_raster_mask && layer.get_mask_feather() > 0.0 {
        layer.mask.as_ref().map(|arc: &Arc<[f32]>| {
            cached_feathered_mask(doc_id, arc, dims, layer.get_mask_feather())
        })
    } else {
        None
    };
    let raster_mask: Option<&[f32]> = if let Some(fm) = feathered_mask.as_deref() {
        Some(fm)
    } else if has_raster_mask {
        layer.mask()
    } else {
        None
    };
    let vector_mask_arc: Option<Arc<[f32]>> = layer
        .vector_mask
        .as_ref()
        .filter(|vm: &&VectorMask| vm.get_enabled())
        .map(|vm: &VectorMask| cached_vector_mask(doc_id, vm, dims));
    let vector_mask: Option<&[f32]> = vector_mask_arc.as_deref();
    let scan: LayerAlphaScan<'_> = LayerAlphaScan {
        dims,
        px_all: image.as_raw().as_chunks::<4>().0,
        simple_raster: fill_adj.is_none() && raster_mask.is_none() && vector_mask.is_none(),
        fill_adj,
        raster_mask,
        mask_density: layer.get_mask_density(),
        vector_mask,
    };
    let empty: (usize, usize, usize, usize) = (usize::MAX, usize::MAX, 0, 0);
    let (min_x, min_y, max_x, max_y): (usize, usize, usize, usize) = if w * h >= 65_536 {
        (0..h)
            .into_par_iter()
            .fold(
                || empty,
                |acc: (usize, usize, usize, usize), y: usize| {
                    if let Some((lx, rx)) = scan_nontransparent_row(y, &scan) {
                        (acc.0.min(lx), acc.1.min(y), acc.2.max(rx), acc.3.max(y))
                    } else {
                        acc
                    }
                },
            )
            .reduce(
                || empty,
                |a: (usize, usize, usize, usize), b: (usize, usize, usize, usize)| {
                    (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))
                },
            )
    } else {
        let mut acc: (usize, usize, usize, usize) = empty;
        for y in 0..h {
            if let Some((lx, rx)) = scan_nontransparent_row(y, &scan) {
                acc = (acc.0.min(lx), acc.1.min(y), acc.2.max(rx), acc.3.max(y));
            }
        }
        acc
    };
    if min_x == usize::MAX || min_y == usize::MAX {
        return None;
    }
    Some((
        min_x as u32,
        min_y as u32,
        (max_x - min_x + 1) as u32,
        (max_y - min_y + 1) as u32,
    ))
}

/// Accumulates deduplicated heap and structural memory bytes owned by one [`State`] snapshot.
///
/// # Arguments
///
/// - `&State` - Document snapshot to account for.
/// - `&mut HashSet<usize>` - Already-counted state pointer addresses.
/// - `&mut HashSet<usize>` - Already-counted `Arc<Rgba32FImage>` pointer addresses.
/// - `&mut HashSet<usize>` - Already-counted `Arc<[f32]>` plane pointer addresses.
///
/// # Returns
///
/// - `usize` - Newly counted bytes not shared with previously visited snapshots.
fn accumulate_state_memory_bytes(
    state: &State,
    seen_states: &mut HashSet<usize>,
    seen_images: &mut HashSet<usize>,
    seen_planes: &mut HashSet<usize>,
) -> usize {
    let state_ptr: usize = (state as *const State) as usize;
    if !seen_states.insert(state_ptr) {
        return 0;
    }
    let mut total: usize = size_of::<State>()
        + state.get_layers().len() * size_of::<Layer>()
        + state.get_groups().len() * size_of::<LayerGroup>();
    for layer in state.get_layers() {
        let img_arc: &Arc<Rgba32FImage> = layer.get_image();
        let img_ptr: usize = Arc::as_ptr(img_arc) as usize;
        if seen_images.insert(img_ptr) {
            total = total.saturating_add(img_arc.as_raw().len() * size_of::<f32>());
        }
        if let Some(mask_arc) = layer.mask.as_ref() {
            let ptr: usize = Arc::as_ptr(mask_arc) as *const f32 as usize;
            if seen_planes.insert(ptr) {
                total = total.saturating_add(mask_arc.len() * size_of::<f32>());
            }
        }
        if let Some(smart) = layer.get_smart_object() {
            let src_arc: &Arc<Rgba32FImage> = smart.get_source();
            let src_ptr: usize = Arc::as_ptr(src_arc) as usize;
            if seen_images.insert(src_ptr) {
                total = total.saturating_add(src_arc.as_raw().len() * size_of::<f32>());
            }
            for filter in smart.get_filters() {
                if let SmartFilterKind::DisplacementMap { map_rg, .. } = filter.get_kind() {
                    total = total.saturating_add(map_rg.len() * size_of::<[f32; 2]>());
                }
            }
        }
    }
    if let Some(sel_arc) = state.selection.as_ref() {
        let ptr: usize = Arc::as_ptr(sel_arc) as *const f32 as usize;
        if seen_planes.insert(ptr) {
            total = total.saturating_add(sel_arc.len() * size_of::<f32>());
        }
    }
    for chan_arc in state.get_channels().values() {
        let ptr: usize = Arc::as_ptr(chan_arc) as *const f32 as usize;
        if seen_planes.insert(ptr) {
            total = total.saturating_add(chan_arc.len() * size_of::<f32>());
        }
    }
    for group in state.get_groups() {
        if let Some(gmask_arc) = group.mask.as_ref() {
            let ptr: usize = Arc::as_ptr(gmask_arc) as *const f32 as usize;
            if seen_planes.insert(ptr) {
                total = total.saturating_add(gmask_arc.len() * size_of::<f32>());
            }
        }
    }
    total
}

/// Computes deduplicated live RAM footprint in bytes across the active state and retained history snapshots.
///
/// # Arguments
///
/// - `&State` - Active document snapshot.
/// - `&History` - Retained undo and redo snapshot history.
///
/// # Returns
///
/// - `usize` - Approximate deduplicated memory footprint in bytes.
pub(crate) fn document_memory_footprint_bytes(state: &State, history: &History) -> usize {
    let mut seen_states: HashSet<usize> = HashSet::new();
    let mut seen_images: HashSet<usize> = HashSet::new();
    let mut seen_planes: HashSet<usize> = HashSet::new();
    let mut total: usize = size_of::<Document>()
        + size_of::<History>()
        + history.get_states().len() * size_of::<Arc<State>>()
        + history
            .get_labels()
            .iter()
            .map(|label: &String| size_of::<String>() + label.capacity())
            .sum::<usize>();
    total = total.saturating_add(accumulate_state_memory_bytes(
        state,
        &mut seen_states,
        &mut seen_images,
        &mut seen_planes,
    ));
    for snap in history.get_states() {
        total = total.saturating_add(accumulate_state_memory_bytes(
            snap.as_ref(),
            &mut seen_states,
            &mut seen_images,
            &mut seen_planes,
        ));
    }
    total
}
