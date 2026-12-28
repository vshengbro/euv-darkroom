use super::*;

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
        return Err("image dimensions must be nonzero".into());
    }
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err("image exceeds the pixel limit".into());
    }
    if image
        .pixels()
        .any(|pixel: &Rgba<f32>| pixel.0.iter().any(|value: &f32| !value.is_finite()))
    {
        return Err("image contains non-finite samples".into());
    }
    if image
        .pixels()
        .any(|pixel: &Rgba<f32>| !(0.0..=1.0).contains(&pixel.0[3]))
    {
        return Err("image alpha must be in 0..=1".into());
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
    if !pixel[3].is_finite()
        || pixel[3] <= 0.0
        || !pixel[0].is_finite()
        || !pixel[1].is_finite()
        || !pixel[2].is_finite()
    {
        return None;
    }
    let green: f64 = f64::from(pixel[1]);
    Some(green + 0.2126 * (f64::from(pixel[0]) - green) + 0.0722 * (f64::from(pixel[2]) - green))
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
fn gradient_weight(distance: f64) -> f32 {
    let t: f64 = distance.clamp(0.0, 1.0);
    ((1.0 - t) * (1.0 - t) * (1.0 + 2.0 * t)) as f32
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
                for (value, &original) in target.iter_mut().zip(source) {
                    *value = match operation {
                        SelectionOp::Replace => *value,
                        SelectionOp::Add => original.max(*value),
                        SelectionOp::Intersect => original * *value,
                        SelectionOp::Subtract => original * (1.0 - *value),
                    };
                }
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

/// Computes the selected blend mode for straight-alpha source and destination colors.
///
/// # Arguments
///
/// - `[f32; 4]` - The source color.
/// - `[f32; 4]` - The destination color.
/// - `Blend` - The blend mode to apply.
///
/// # Returns
///
/// - `[f32; 4]` - The blended color before alpha compositing.
pub(crate) fn blend_color(src: [f32; 4], dst: [f32; 4], blend: Blend) -> [f32; 4] {
    let mut out: [f32; 4] = src;
    for channel in 0..3 {
        let s: f32 = src[channel];
        let d: f32 = dst[channel];
        out[channel] = match blend {
            Blend::Normal => s,
            Blend::Multiply => s * d,
            Blend::Screen => s + d - s * d,
            Blend::Overlay if d <= 0.5 => 2.0 * s * d,
            Blend::Overlay => 1.0 - 2.0 * (1.0 - s) * (1.0 - d),
            Blend::Lighten => s.max(d),
            Blend::Darken => s.min(d),
            Blend::Difference => (s - d).abs(),
            Blend::ColorDodge if d <= 0.0 => 0.0,
            Blend::ColorDodge => (d / (1.0 - s)).min(f32::MAX),
            Blend::ColorBurn if d >= 1.0 => 1.0,
            Blend::ColorBurn => 1.0 - ((1.0 - d) / s.max(f32::EPSILON)).min(1.0),
            Blend::SoftLight if s <= 0.5 => d - (1.0 - 2.0 * s) * d * (1.0 - d),
            Blend::SoftLight => {
                d + (2.0 * s - 1.0)
                    * ((if d <= 0.25 {
                        ((16.0 * d - 12.0) * d + 4.0) * d
                    } else {
                        d.sqrt()
                    }) - d)
            }
            Blend::HardLight if s <= 0.5 => 2.0 * s * d,
            Blend::HardLight => 1.0 - 2.0 * (1.0 - s) * (1.0 - d),
            Blend::Exclusion => s + d - 2.0 * s * d,
        };
    }
    out
}

/// Composites one straight-alpha pixel, blending only the overlapping coverage.
///
/// # Arguments
///
/// - `&mut [f32]` - Four destination samples.
/// - `[f32; 4]` - Source color with effective alpha.
/// - `Blend` - Mode for the intersection.
pub(crate) fn composite(out: &mut [f32], src: [f32; 4], mode: Blend) {
    let sa: f32 = src[3];
    if sa <= 0.0 {
        return;
    }
    let da: f32 = out[3];
    if da == 0.0 || (sa == 1.0 && mode == Blend::Normal) {
        out.copy_from_slice(&src);
        return;
    }
    let retained: f32 = da * (1.0 - sa);
    let alpha: f32 = sa + retained;
    let mixed: [f32; 4] = if mode == Blend::Normal {
        src
    } else {
        let mut overlap: [f32; 4] = blend_color(src, [out[0], out[1], out[2], da], mode);
        for c in 0..3 {
            overlap[c] = src[c] * (1.0 - da) + overlap[c] * da;
        }
        overlap
    };
    for c in 0..3 {
        out[c] = mixed[c] * (sa / alpha) + out[c] * (retained / alpha);
    }
    out[3] = alpha;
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
