use super::*;

/// Estimate corrective offsets independently for red and blue against green.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Original linear RGBA layer.
///
/// # Returns
///
/// - `Result<[f32; 4], String>` - Translations to apply, or a reason the measurement is unreliable.
pub(crate) fn measure_rgb(image: &Rgba32FImage) -> Result<[f32; 4], String> {
    if image.width() < MIN_IMAGE_SIDE || image.height() < MIN_IMAGE_SIDE {
        return Err(ERR_SMALL.to_owned());
    }
    let info: GreenInfo = green_info(image);
    let range: f64 = f64::from(info.maximum) - f64::from(info.minimum);
    if info.visible < MIN_VISIBLE_SAMPLES || !range.is_finite() || range <= 0.0 {
        return Err(ERR_FLAT.to_owned());
    }
    let trace: f64 = info.gradient_trace;
    let discriminant: f64 = (trace * trace - 4.0 * info.gradient_determinant)
        .max(0.0)
        .sqrt();
    let gradient_ratio: f64 = (trace - discriminant) / (trace + discriminant);
    if trace <= 0.0
        || gradient_ratio < MIN_GRADIENT_RATIO
        || info.curvature < trace * MIN_CURVATURE_RATIO
    {
        return Err(ERR_LINEAR.to_owned());
    }
    let patches: Vec<Patch> = select_patches(image, &info, range)?;
    let mut offsets: [f32; 4] = [0.0; 4];
    for (index, channel) in [0, 2].into_iter().enumerate() {
        let coords: Vec<[i32; 2]> = (-MAX_SHIFT..=MAX_SHIFT)
            .flat_map(|dy: i32| (-MAX_SHIFT..=MAX_SHIFT).map(move |dx: i32| [dx, dy]))
            .collect();
        let scores: Vec<([i32; 2], f64)> = coords
            .par_iter()
            .map(|offset: &[i32; 2]| {
                (
                    *offset,
                    score_offset(image, &patches, channel, offset[0], offset[1]),
                )
            })
            .collect();
        let mut best_index: usize = 0;
        for index in 1..scores.len() {
            if scores[index].1 > scores[best_index].1 {
                best_index = index;
            }
        }
        let best: [i32; 2] = scores[best_index].0;
        let best_score: f64 = scores[best_index].1;
        let second_score: f64 = scores
            .iter()
            .enumerate()
            .filter(|(index, (offset, _)): &(usize, &([i32; 2], f64))| {
                *index != best_index
                    && ((offset[0] - best[0]).abs() > 1 || (offset[1] - best[1]).abs() > 1)
            })
            .map(|(_, (_, score)): (usize, &([i32; 2], f64))| *score)
            .fold(f64::NEG_INFINITY, f64::max);
        if best_score < MIN_CORRELATION || best_score - second_score < AMBIGUITY_MARGIN {
            return Err(ERR_CHANNEL.to_owned());
        }
        let refined: ([f32; 2], f64) = refine_channel(image, &patches, channel, best);
        if refined.1 < MIN_CORRELATION {
            return Err(ERR_CHANNEL.to_owned());
        }
        if refined.0[0].abs() >= MAX_SHIFT as f32 || refined.0[1].abs() >= MAX_SHIFT as f32 {
            return Err(ERR_BOUNDARY.to_owned());
        }
        offsets[index * 2] = snap(refined.0[0]);
        offsets[index * 2 + 1] = snap(refined.0[1]);
    }
    Ok(offsets)
}

/// Read an unscaled, visible green reference value and its coverage.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear source.
/// - `usize` - Column.
/// - `usize` - Row.
///
/// # Returns
///
/// - `Option<(f32, f32)>` - Finite green sample and alpha above the reliability floor.
fn green_at(image: &Rgba32FImage, x: usize, y: usize) -> Option<(f32, f32)> {
    let pixel: &Rgba<f32> = image.get_pixel(x as u32, y as u32);
    let alpha: f32 = pixel[3];
    if !alpha.is_finite() || alpha < MIN_SAMPLE_ALPHA {
        return None;
    }
    let value: f32 = pixel[1];
    value.is_finite().then_some((value, alpha))
}

/// Read one finite visible sample and its coverage for correlation.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear source.
/// - `usize` - Column.
/// - `usize` - Row.
/// - `usize` - Target channel.
///
/// # Returns
///
/// - `Option<(f64, f32)>` - Intensity and alpha independent of opacity scaling.
fn channel_at(image: &Rgba32FImage, x: usize, y: usize, channel: usize) -> Option<(f64, f32)> {
    let pixel: &Rgba<f32> = image.get_pixel(x as u32, y as u32);
    let alpha: f32 = pixel[3];
    if !alpha.is_finite() || alpha < MIN_SAMPLE_ALPHA {
        return None;
    }
    let value: f32 = pixel[channel];
    value.is_finite().then_some((f64::from(value), alpha))
}

/// Read an unscaled, visible green reference value from raw interleaved RGBA floats.
///
/// # Arguments
///
/// - `&[f32]` - Interleaved RGBA32F slice.
/// - `usize` - Image width in pixels.
/// - `usize` - Column.
/// - `usize` - Row.
///
/// # Returns
///
/// - `Option<(f32, f32)>` - Finite green sample and alpha above the reliability floor.
fn green_at_raw(raw: &[f32], stride: usize, x: usize, y: usize) -> Option<(f32, f32)> {
    let base: usize = (y * stride + x) * 4;
    let alpha: f32 = raw[base + 3];
    if !alpha.is_finite() || alpha < MIN_SAMPLE_ALPHA {
        return None;
    }
    let value: f32 = raw[base + 1];
    value.is_finite().then_some((value, alpha))
}

/// Use the second extrema to keep an isolated hot or dead pixel from setting the contrast scale.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear image.
///
/// # Returns
///
/// - `GreenInfo` - Green range, texture tensor and curvature across visible pixels.
fn green_info(image: &Rgba32FImage) -> GreenInfo {
    let width: usize = image.width() as usize;
    let height: usize = image.height() as usize;
    let raw: &[f32] = image.as_raw();
    let rows: Vec<GreenRowAccum> = (1..height - 1)
        .into_par_iter()
        .map(|y: usize| -> GreenRowAccum {
            let mut minimum: f32 = f32::INFINITY;
            let mut maximum: f32 = f32::NEG_INFINITY;
            let mut second_low: f32 = f32::INFINITY;
            let mut second_high: f32 = f32::NEG_INFINITY;
            let mut visible: usize = 0;
            let mut gradient_x_square: f64 = 0.0;
            let mut gradient_y_square: f64 = 0.0;
            let mut gradient_product: f64 = 0.0;
            let mut curvature: f64 = 0.0;
            for x in 1..width - 1 {
                let Some((center, alpha)): Option<(f32, f32)> = green_at_raw(raw, width, x, y)
                else {
                    continue;
                };
                second_low = second_low.min(minimum.max(center));
                second_high = second_high.max(maximum.min(center));
                minimum = minimum.min(center);
                maximum = maximum.max(center);
                visible += 1;
                let Some((left, _)): Option<(f32, f32)> = green_at_raw(raw, width, x - 1, y) else {
                    continue;
                };
                let Some((right, _)): Option<(f32, f32)> = green_at_raw(raw, width, x + 1, y)
                else {
                    continue;
                };
                let Some((up, _)): Option<(f32, f32)> = green_at_raw(raw, width, x, y - 1) else {
                    continue;
                };
                let Some((down, _)): Option<(f32, f32)> = green_at_raw(raw, width, x, y + 1) else {
                    continue;
                };
                let gradient_x: f64 = 0.5 * (f64::from(right) - f64::from(left));
                let gradient_y: f64 = 0.5 * (f64::from(down) - f64::from(up));
                let laplacian: f64 =
                    f64::from(left) + f64::from(right) + f64::from(up) + f64::from(down)
                        - 4.0 * f64::from(center);
                let weight: f64 = f64::from(alpha);
                gradient_x_square += weight * gradient_x * gradient_x;
                gradient_y_square += weight * gradient_y * gradient_y;
                gradient_product += weight * gradient_x * gradient_y;
                curvature += weight * laplacian * laplacian;
            }
            GreenRowAccum {
                minimum,
                maximum,
                second_low,
                second_high,
                visible,
                gradient_x_square,
                gradient_y_square,
                gradient_product,
                curvature,
            }
        })
        .collect();
    let mut minimum: f32 = f32::INFINITY;
    let mut maximum: f32 = f32::NEG_INFINITY;
    let mut second_low: f32 = f32::INFINITY;
    let mut second_high: f32 = f32::NEG_INFINITY;
    let mut visible: usize = 0;
    let mut gradient_x_square: f64 = 0.0;
    let mut gradient_y_square: f64 = 0.0;
    let mut gradient_product: f64 = 0.0;
    let mut curvature: f64 = 0.0;
    for row in rows {
        if row.visible == 0 {
            continue;
        }
        let next_second_low: f32 = if minimum <= row.minimum {
            second_low.min(row.minimum)
        } else {
            row.second_low.min(minimum)
        };
        let next_second_high: f32 = if maximum >= row.maximum {
            second_high.max(row.maximum)
        } else {
            row.second_high.max(maximum)
        };
        minimum = minimum.min(row.minimum);
        maximum = maximum.max(row.maximum);
        second_low = next_second_low;
        second_high = next_second_high;
        visible += row.visible;
        gradient_x_square += row.gradient_x_square;
        gradient_y_square += row.gradient_y_square;
        gradient_product += row.gradient_product;
        curvature += row.curvature;
    }
    let gradient_determinant: f64 =
        (gradient_x_square * gradient_y_square - gradient_product * gradient_product).max(0.0);
    GreenInfo {
        minimum: second_low,
        maximum: second_high,
        visible,
        gradient_trace: gradient_x_square + gradient_y_square,
        gradient_determinant,
        curvature,
    }
}

/// Retain the strongest local maxima in a bounded min-heap; reject weaker peaks in constant time.
///
/// # Arguments
///
/// - `&mut Vec<Candidate>` - Min-heap ordered by green intensity.
/// - `Candidate` - Newly located peak.
fn push_candidate(candidates: &mut Vec<Candidate>, candidate: Candidate) {
    let mut i: usize = candidates.len();
    if i == CANDIDATE_LIMIT {
        if candidate.value <= candidates[0].value {
            return;
        }
        i = 0;
        while i * 2 + 1 < candidates.len() {
            let mut child: usize = 2 * i + 1;
            if child + 1 < candidates.len() && candidates[child + 1].value < candidates[child].value
            {
                child += 1;
            }
            if candidates[child].value >= candidate.value {
                break;
            }
            candidates.swap(i, child);
            i = child;
        }
        candidates[i] = candidate;
    } else {
        candidates.push(candidate);
        while i > 0 {
            let parent: usize = (i - 1) / 2;
            if candidates[parent].value <= candidates[i].value {
                break;
            }
            candidates.swap(i, parent);
            i = parent;
        }
    }
}

/// Collect bright four-neighbor peaks plus regular fallback sites for resolved subjects.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear source.
/// - `f32` - Lowest visible green.
/// - `f64` - Visible green span.
///
/// # Returns
///
/// - `Vec<Candidate>` - Bounded candidates in descending intensity and stable spatial order.
fn candidates(image: &Rgba32FImage, minimum: f32, range: f64) -> Vec<Candidate> {
    let width: usize = image.width() as usize;
    let height: usize = image.height() as usize;
    let raw: &[f32] = image.as_raw();
    let per_row: Vec<Vec<Candidate>> = (EDGE_MARGIN..height - EDGE_MARGIN)
        .into_par_iter()
        .map(|y: usize| -> Vec<Candidate> {
            let mut local: Vec<Candidate> = Vec::new();
            for x in EDGE_MARGIN..width - EDGE_MARGIN {
                let Some((center, alpha)): Option<(f32, f32)> = green_at_raw(raw, width, x, y)
                else {
                    continue;
                };
                let Some((left, _)): Option<(f32, f32)> = green_at_raw(raw, width, x - 1, y) else {
                    continue;
                };
                let Some((right, _)): Option<(f32, f32)> = green_at_raw(raw, width, x + 1, y)
                else {
                    continue;
                };
                let Some((up, _)): Option<(f32, f32)> = green_at_raw(raw, width, x, y - 1) else {
                    continue;
                };
                let Some((down, _)): Option<(f32, f32)> = green_at_raw(raw, width, x, y + 1) else {
                    continue;
                };
                if center > left && center > right && center > up && center > down {
                    push_candidate(
                        &mut local,
                        Candidate {
                            x,
                            y,
                            value: (((f64::from(center) - f64::from(minimum)) / range)
                                * f64::from(alpha)) as f32,
                        },
                    );
                }
            }
            local
        })
        .collect();
    let mut candidates: Vec<Candidate> = Vec::with_capacity(CANDIDATE_LIMIT);
    for row in per_row {
        for item in row {
            push_candidate(&mut candidates, item);
        }
    }
    let mut y: usize = EDGE_MARGIN;
    while y < height - EDGE_MARGIN {
        let mut x: usize = EDGE_MARGIN;
        while x < width - EDGE_MARGIN {
            if let Some((value, alpha)) = green_at_raw(raw, width, x, y) {
                push_candidate(
                    &mut candidates,
                    Candidate {
                        x,
                        y,
                        value: (((f64::from(value) - f64::from(minimum)) / range)
                            * f64::from(alpha)) as f32,
                    },
                );
            }
            x += GRID_SPACING;
        }
        y += GRID_SPACING;
    }
    candidates.sort_by(|left: &Candidate, right: &Candidate| {
        right
            .value
            .total_cmp(&left.value)
            .then(left.y.cmp(&right.y))
            .then(left.x.cmp(&right.x))
    });
    candidates
}

/// Collect textured reference samples inside the robust range, ignoring isolated extreme values.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source layer.
/// - `&Candidate` - Candidate center.
/// - `f32` - Green floor.
/// - `f64` - Green span.
///
/// # Returns
///
/// - `Option<Patch>` - Local reference data with usable contrast.
fn build_patch(
    image: &Rgba32FImage,
    candidate: &Candidate,
    minimum: f32,
    range: f64,
) -> Option<Patch> {
    let mut samples: Vec<(usize, usize, f64, f32)> =
        Vec::with_capacity((2 * PATCH_RADIUS + 1) * (2 * PATCH_RADIUS + 1));
    let mut sum: f64 = 0.0;
    let mut weight_sum: f64 = 0.0;
    for dy in -(PATCH_RADIUS as i32)..=PATCH_RADIUS as i32 {
        for dx in -(PATCH_RADIUS as i32)..=PATCH_RADIUS as i32 {
            let x: usize = (candidate.x as i32 + dx) as usize;
            let y: usize = (candidate.y as i32 + dy) as usize;
            let Some((value, alpha)): Option<(f32, f32)> = green_at(image, x, y) else {
                continue;
            };
            let normalized: f64 = (f64::from(value) - f64::from(minimum)) / range;
            if !(0.0..=1.0).contains(&normalized) {
                continue;
            }
            let weight: f64 = f64::from(alpha);
            samples.push((x, y, normalized, alpha));
            sum += normalized * weight;
            weight_sum += weight;
        }
    }
    if samples.len() < MIN_PATCH_SAMPLES || weight_sum <= 0.0 {
        return None;
    }
    let mean: f64 = sum / weight_sum;
    let variance: f64 = samples
        .iter()
        .map(|(_, _, value, alpha): &(usize, usize, f64, f32)| {
            let delta: f64 = *value - mean;
            f64::from(*alpha) * delta * delta
        })
        .sum::<f64>()
        / weight_sum;
    (variance >= MIN_PATCH_VARIANCE).then_some(Patch {
        x: candidate.x,
        y: candidate.y,
        samples,
    })
}

/// Choose spatially separated reference sites with sufficient visible texture.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear layer.
/// - `&GreenInfo` - Green statistics.
/// - `f64` - Green span.
///
/// # Returns
///
/// - `Result<Vec<Patch>, String>` - Independent neighborhoods or insufficient texture.
fn select_patches(
    image: &Rgba32FImage,
    info: &GreenInfo,
    range: f64,
) -> Result<Vec<Patch>, String> {
    let mut patches: Vec<Patch> = Vec::with_capacity(PATCH_LIMIT);
    for candidate in candidates(image, info.minimum, range) {
        let separated: bool = patches.iter().all(|patch: &Patch| {
            let dx: usize = patch.x.abs_diff(candidate.x).min(PATCH_SEPARATION);
            let dy: usize = patch.y.abs_diff(candidate.y).min(PATCH_SEPARATION);
            dx * dx + dy * dy >= PATCH_SEPARATION * PATCH_SEPARATION
        });
        if !separated {
            continue;
        }
        if let Some(patch) = build_patch(image, &candidate, info.minimum, range) {
            patches.push(patch);
            if patches.len() == PATCH_LIMIT {
                break;
            }
        }
    }
    (patches.len() >= 2)
        .then_some(patches)
        .ok_or_else(|| ERR_PATCHES.to_owned())
}

/// Score a whole-pixel displacement on jointly visible samples.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source image.
/// - `&Patch` - Reference patch.
/// - `usize` - Moving channel.
/// - `i32` - Horizontal correction.
/// - `i32` - Vertical correction.
///
/// # Returns
///
/// - `f64` - Normalized correlation, or minus one for insufficient variation.
fn patch_score(image: &Rgba32FImage, patch: &Patch, channel: usize, dx: i32, dy: i32) -> f64 {
    let mut visible: usize = 0;
    let mut weight_sum: f64 = 0.0;
    let mut green_sum: f64 = 0.0;
    let mut target_sum: f64 = 0.0;
    let mut green_square: f64 = 0.0;
    let mut target_square: f64 = 0.0;
    let mut product: f64 = 0.0;
    let mut target_base: Option<f64> = None;
    for (x, y, green, green_alpha) in &patch.samples {
        let Some((target, target_alpha)): Option<(f64, f32)> = channel_at(
            image,
            (*x as i32 - dx) as usize,
            (*y as i32 - dy) as usize,
            channel,
        ) else {
            continue;
        };
        let base: f64 = *target_base.get_or_insert(target);
        let target: f64 = target - base;
        let weight: f64 = f64::from(*green_alpha) * f64::from(target_alpha);
        visible += 1;
        weight_sum += weight;
        green_sum += *green * weight;
        target_sum += target * weight;
        green_square += *green * *green * weight;
        target_square += target * target * weight;
        product += *green * target * weight;
    }
    if visible < MIN_PATCH_SAMPLES || weight_sum <= 0.0 {
        return -1.0;
    }
    let green_variance: f64 = green_square - green_sum * green_sum / weight_sum;
    let target_variance: f64 = target_square - target_sum * target_sum / weight_sum;
    let covariance: f64 = product - green_sum * target_sum / weight_sum;
    if green_variance <= f64::EPSILON * green_square
        || target_variance <= f64::EPSILON * target_square
    {
        return -1.0;
    }
    covariance / (green_variance * target_variance).sqrt()
}

/// Average the strongest three quarters of the usable patch scores.
///
/// # Arguments
///
/// - `Vec<f64>` - Valid correlations.
///
/// # Returns
///
/// - `f64` - Robust score requiring support from at least two sites.
fn aggregate_scores(mut scores: Vec<f64>) -> f64 {
    if scores.len() < 2 {
        return -1.0;
    }
    scores.sort_by(|left: &f64, right: &f64| right.total_cmp(left));
    let keep: usize = (scores.len() * 3).div_ceil(4);
    let sum: f64 = scores[..keep].iter().sum();
    sum / keep as f64
}

/// Evaluate an integer translation over all reference sites.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source image.
/// - `&[Patch]` - Reference patches.
/// - `usize` - Channel index.
/// - `i32` - Horizontal translation.
/// - `i32` - Vertical translation.
///
/// # Returns
///
/// - `f64` - Aggregate whole-pixel agreement.
fn score_offset(image: &Rgba32FImage, patches: &[Patch], channel: usize, dx: i32, dy: i32) -> f64 {
    let scores: Vec<f64> = patches
        .iter()
        .map(|patch: &Patch| patch_score(image, patch, channel, dx, dy))
        .filter(|score: &f64| *score >= MIN_PATCH_CORRELATION)
        .collect();
    aggregate_scores(scores)
}

/// Compute the four interpolation coefficients around a fractional coordinate.
///
/// # Arguments
///
/// - `f32` - Fraction after the lower integer coordinate.
///
/// # Returns
///
/// - `[f64; 4]` - Cubic weights ordered from left to right.
fn cubic_weights(value: f32) -> [f64; 4] {
    let value: f64 = f64::from(value);
    let square: f64 = value * value;
    let cube: f64 = square * value;
    [
        -0.5 * value + square - 0.5 * cube,
        1.0 - 2.5 * square + 1.5 * cube,
        0.5 * value + 2.0 * square - 1.5 * cube,
        -0.5 * square + 0.5 * cube,
    ]
}

/// Reconstruct a channel value only when every contributing tap is covered.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source layer.
/// - `f32` - Fractional column.
/// - `f32` - Fractional row.
/// - `usize` - Channel index.
///
/// # Returns
///
/// - `Option<(f64, f32)>` - Alpha-normalized intensity and effective coverage.
fn bicubic_at(image: &Rgba32FImage, x: f32, y: f32, channel: usize) -> Option<(f64, f32)> {
    if !(0.0..image.width() as f32).contains(&x) || !(0.0..image.height() as f32).contains(&y) {
        return None;
    }
    let base_x: i32 = x.floor() as i32;
    let base_y: i32 = y.floor() as i32;
    let weights_x: [f64; 4] = cubic_weights(x - base_x as f32);
    let weights_y: [f64; 4] = cubic_weights(y - base_y as f32);
    let mut value: f64 = 0.0;
    let mut alpha_sum: f64 = 0.0;
    for (row, weight_y) in weights_y.iter().enumerate() {
        for (column, weight_x) in weights_x.iter().enumerate() {
            let weight: f64 = *weight_x * *weight_y;
            if weight == 0.0 {
                continue;
            }
            let sample_x: i32 = base_x + column as i32 - 1;
            let sample_y: i32 = base_y + row as i32 - 1;
            if sample_x < 0
                || sample_y < 0
                || sample_x >= image.width() as i32
                || sample_y >= image.height() as i32
            {
                return None;
            }
            let (sample, alpha): (f64, f32) =
                channel_at(image, sample_x as usize, sample_y as usize, channel)?;
            let weighted_alpha: f64 = weight * f64::from(alpha);
            value += sample * weighted_alpha;
            alpha_sum += weighted_alpha;
        }
    }
    if alpha_sum <= 0.0 {
        return None;
    }
    Some((value / alpha_sum, alpha_sum.clamp(0.0, 1.0) as f32))
}

/// Score a fractional translation using cubic samples for subpixel estimation.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear source.
/// - `&Patch` - Reference neighborhood.
/// - `usize` - Moving channel.
/// - `f32` - Horizontal correction.
/// - `f32` - Vertical correction.
///
/// # Returns
///
/// - `f64` - Normalized correlation on the overlap.
fn patch_score_interpolated(
    image: &Rgba32FImage,
    patch: &Patch,
    channel: usize,
    dx: f32,
    dy: f32,
) -> f64 {
    let mut visible: usize = 0;
    let mut weight_sum: f64 = 0.0;
    let mut green_sum: f64 = 0.0;
    let mut target_sum: f64 = 0.0;
    let mut green_square: f64 = 0.0;
    let mut target_square: f64 = 0.0;
    let mut product: f64 = 0.0;
    let mut target_base: Option<f64> = None;
    for (x, y, green, green_alpha) in &patch.samples {
        let Some((target, target_alpha)): Option<(f64, f32)> =
            bicubic_at(image, *x as f32 - dx, *y as f32 - dy, channel)
        else {
            continue;
        };
        let base: f64 = *target_base.get_or_insert(target);
        let target: f64 = target - base;
        let weight: f64 = f64::from(*green_alpha) * f64::from(target_alpha);
        visible += 1;
        weight_sum += weight;
        green_sum += *green * weight;
        target_sum += target * weight;
        green_square += *green * *green * weight;
        target_square += target * target * weight;
        product += *green * target * weight;
    }
    if visible < MIN_PATCH_SAMPLES || weight_sum <= 0.0 {
        return -1.0;
    }
    let green_variance: f64 = green_square - green_sum * green_sum / weight_sum;
    let target_variance: f64 = target_square - target_sum * target_sum / weight_sum;
    let covariance: f64 = product - green_sum * target_sum / weight_sum;
    if green_variance <= f64::EPSILON * green_square
        || target_variance <= f64::EPSILON * target_square
    {
        return -1.0;
    }
    covariance / (green_variance * target_variance).sqrt()
}

/// Combine independently validated correlations for a subpixel trial.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear source.
/// - `&[Patch]` - Reference neighborhoods.
/// - `usize` - Channel index.
/// - `[f32; 2]` - Trial translation.
///
/// # Returns
///
/// - `f64` - Robust agreement.
fn score_fractional(
    image: &Rgba32FImage,
    patches: &[Patch],
    channel: usize,
    offset: [f32; 2],
) -> f64 {
    let scores: Vec<f64> = patches
        .iter()
        .map(|patch: &Patch| patch_score_interpolated(image, patch, channel, offset[0], offset[1]))
        .filter(|score: &f64| *score >= MIN_PATCH_CORRELATION)
        .collect();
    aggregate_scores(scores)
}

/// Search a bounded neighborhood on a finer displacement grid.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear source.
/// - `&[Patch]` - Reference neighborhoods.
/// - `usize` - Channel index.
/// - `[f32; 2]` - Prior best translation.
/// - `f32` - Grid step in pixels.
///
/// # Returns
///
/// - `([f32; 2], f64)` - Best trial and its aggregate score.
fn refine_grid(
    image: &Rgba32FImage,
    patches: &[Patch],
    channel: usize,
    center: [f32; 2],
    step: f32,
) -> ([f32; 2], f64) {
    let mut best: [f32; 2] = center;
    let mut best_score: f64 = f64::NEG_INFINITY;
    for dy in -REFINE_RADIUS..=REFINE_RADIUS {
        for dx in -REFINE_RADIUS..=REFINE_RADIUS {
            let offset: [f32; 2] = [center[0] + dx as f32 * step, center[1] + dy as f32 * step];
            let score: f64 = score_fractional(image, patches, channel, offset);
            if score > best_score {
                best_score = score;
                best = offset;
            }
        }
    }
    (best, best_score)
}

/// Estimate the local maximum of three equally spaced correlation samples.
///
/// # Arguments
///
/// - `f64` - Negative neighbor.
/// - `f64` - Middle score.
/// - `f64` - Positive neighbor.
/// - `f32` - Sample spacing.
///
/// # Returns
///
/// - `f32` - Correction bounded by the spacing.
fn parabolic_delta(left: f64, center: f64, right: f64, step: f32) -> f32 {
    let denominator: f64 = left - 2.0 * center + right;
    if denominator >= -1e-12 {
        return 0.0;
    }
    (0.5 * (left - right) / denominator * f64::from(step)).clamp(-f64::from(step), f64::from(step))
        as f32
}

/// Refine the integer match in two passes and estimate its residual peak position.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear source.
/// - `&[Patch]` - Reference neighborhoods.
/// - `usize` - Channel index.
/// - `[i32; 2]` - Coarse translation.
///
/// # Returns
///
/// - `([f32; 2], f64)` - Refined correction and supporting correlation.
fn refine_channel(
    image: &Rgba32FImage,
    patches: &[Patch],
    channel: usize,
    coarse: [i32; 2],
) -> ([f32; 2], f64) {
    let mut refined: ([f32; 2], f64) = refine_grid(
        image,
        patches,
        channel,
        [coarse[0] as f32, coarse[1] as f32],
        FINE_STEP,
    );
    refined = refine_grid(image, patches, channel, refined.0, REFINE_STEP);
    let center: [f32; 2] = refined.0;
    let center_score: f64 = refined.1;
    let left: f64 = score_fractional(
        image,
        patches,
        channel,
        [center[0] - REFINE_STEP, center[1]],
    );
    let right: f64 = score_fractional(
        image,
        patches,
        channel,
        [center[0] + REFINE_STEP, center[1]],
    );
    let up: f64 = score_fractional(
        image,
        patches,
        channel,
        [center[0], center[1] - REFINE_STEP],
    );
    let down: f64 = score_fractional(
        image,
        patches,
        channel,
        [center[0], center[1] + REFINE_STEP],
    );
    let offset: [f32; 2] = [
        center[0] + parabolic_delta(left, center_score, right, REFINE_STEP),
        center[1] + parabolic_delta(up, center_score, down, REFINE_STEP),
    ];
    (offset, score_fractional(image, patches, channel, offset))
}

/// Avoid blurring a channel when the estimate is effectively integral.
///
/// # Arguments
///
/// - `f32` - Estimated displacement.
///
/// # Returns
///
/// - `f32` - Translation with insignificant fractions removed.
fn snap(value: f32) -> f32 {
    let rounded: f32 = value.round();
    if (value - rounded).abs() <= SNAP_EPSILON {
        if rounded == 0.0 { 0.0 } else { rounded }
    } else {
        value
    }
}
