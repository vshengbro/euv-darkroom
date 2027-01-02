use super::*;

/// Measure compact point sources and merge their radial footprints.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Straight-alpha linear input.
/// - `f32` - Minimum local signal in units of sky noise.
/// - `f32` - Fully selected radius in pixels.
/// - `f32` - Additional feather width in pixels.
///
/// # Returns
///
/// - `Result<(Vec<f32>, usize), String>` - Selection and number of centers or an invalid parameter error.
pub(crate) fn star_mask(
    image: &Rgba32FImage,
    sigma: f32,
    radius: f32,
    feather: f32,
) -> Result<(Vec<f32>, usize), String> {
    if !sigma.is_finite() || !(2.0..=12.0).contains(&sigma) {
        return Err(String::from(SIGMA_ERROR));
    }
    if !radius.is_finite() || !(1.0..=12.0).contains(&radius) {
        return Err(String::from(RADIUS_ERROR));
    }
    if !feather.is_finite() || !(0.0..=12.0).contains(&feather) {
        return Err(String::from(FEATHER_ERROR));
    }
    let (width, height): (u32, u32) = image.dimensions();
    if width == 0 || height == 0 {
        return Err(String::from(STAR_MASK_DIMENSION_ERROR));
    }
    let pixels: u64 = u64::from(width) * u64::from(height);
    if pixels > MAX_PIXELS {
        return Err(String::from(STAR_MASK_SIZE_ERROR));
    }
    let luma: Vec<f32> = luminance(image);
    star_mask_from_luma(&luma, width, height, sigma, radius, feather)
}

/// Measures compact point sources from a precomputed luminance plane (NaN for invalid pixels).
///
/// # Arguments
///
/// - `&[f32]` - Dense row-major linear luminance plane using `f32::NAN` for missing pixels.
/// - `u32` - Image width.
/// - `u32` - Image height.
/// - `f32` - Minimum local signal in units of sky noise.
/// - `f32` - Fully selected radius in pixels.
/// - `f32` - Additional feather width in pixels.
///
/// # Returns
///
/// - `Result<(Vec<f32>, usize), String>` - Selection and number of centers or an invalid parameter error.
pub(crate) fn star_mask_from_luma(
    luma: &[f32],
    width: u32,
    height: u32,
    sigma: f32,
    radius: f32,
    feather: f32,
) -> Result<(Vec<f32>, usize), String> {
    let (weights, peaks): (Vec<f32>, Vec<(f32, f32)>) =
        star_mask_and_peaks_from_luma(luma, width, height, sigma, radius, feather)?;
    Ok((weights, peaks.len()))
}

/// Measures compact point sources from precomputed luminance and returns both the mask and peak centers.
///
/// # Arguments
///
/// - `&[f32]` - Dense row-major linear luminance plane using `f32::NAN` for missing pixels.
/// - `u32` - Image width.
/// - `u32` - Image height.
/// - `f32` - Minimum local signal in units of sky noise.
/// - `f32` - Fully selected radius in pixels.
/// - `f32` - Additional feather width in pixels.
///
/// # Returns
///
/// - `Result<StarMaskPeaks, String>` - Selection mask and detected `(x, y)` star centers.
pub(crate) fn star_mask_and_peaks_from_luma(
    luma: &[f32],
    width: u32,
    height: u32,
    sigma: f32,
    radius: f32,
    feather: f32,
) -> Result<StarMaskPeaks, String> {
    if !sigma.is_finite() || !(2.0..=12.0).contains(&sigma) {
        return Err(String::from(SIGMA_ERROR));
    }
    if !radius.is_finite() || !(1.0..=12.0).contains(&radius) {
        return Err(String::from(RADIUS_ERROR));
    }
    if !feather.is_finite() || !(0.0..=12.0).contains(&feather) {
        return Err(String::from(FEATHER_ERROR));
    }
    if width == 0 || height == 0 {
        return Err(String::from(STAR_MASK_DIMENSION_ERROR));
    }
    let pixels: u64 = u64::from(width) * u64::from(height);
    if pixels > MAX_PIXELS {
        return Err(String::from(STAR_MASK_SIZE_ERROR));
    }
    let threshold: f64 = f64::from(sigma) * noise_level(luma, width);
    let mut weights: Vec<f32> = vec![0.0; pixels as usize];
    if width < 13 || height < 13 {
        return Ok((weights, Vec::new()));
    }
    let w_usize: usize = width as usize;
    let y_start: u32 = 6;
    let y_end: u32 = height - 6;
    let total_rows: u32 = y_end - y_start;
    let strip: u32 = (total_rows / 16).clamp(8, 64);
    let strip_count: u32 = total_rows.div_ceil(strip);
    let peaks: Vec<Peak> = (0..strip_count)
        .into_par_iter()
        .map(|si: u32| {
            let mut local_peaks: Vec<Peak> = Vec::new();
            let r0: u32 = y_start + si * strip;
            let r1: u32 = (r0 + strip).min(y_end);
            for y in r0..r1 {
                let row: usize = y as usize * w_usize;
                for x in 6..(width - 6) {
                    let i: usize = row + x as usize;
                    let value: f32 = luma[i];
                    let horiz_fail: bool =
                        !value.is_finite() || value <= luma[i - 1] || value < luma[i + 1];
                    if horiz_fail {
                        continue;
                    }
                    let vert_fail: bool = value <= luma[i - w_usize] || value < luma[i + w_usize];
                    if vert_fail {
                        continue;
                    }
                    if let Some(peak) = candidate(luma, width, height, x, y, threshold) {
                        local_peaks.push(peak);
                    }
                }
            }
            local_peaks
        })
        .reduce(Vec::new, |mut acc: Vec<Peak>, mut part: Vec<Peak>| {
            acc.append(&mut part);
            acc
        });
    let mut centers: Vec<(f32, f32)> = Vec::with_capacity(peaks.len());
    for peak in peaks {
        centers.push((peak.x, peak.y));
        rasterize(luma, width, height, &mut weights, peak, radius, feather);
    }
    Ok((weights, centers))
}

/// Convert visible samples to linear luminance and mark invalid pixels.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Input layer with unassociated RGB.
///
/// # Returns
///
/// - `Vec<f32>` - Dense row-major luminance, using NaN for missing pixels.
fn luminance(image: &Rgba32FImage) -> Vec<f32> {
    let samples: &[f32] = image.as_raw();
    samples
        .par_chunks_exact(4)
        .with_min_len(16384)
        .map(|p: &[f32]| {
            if p[3] > 0.0 && p[3].is_finite() {
                let g: f64 = f64::from(p[1]);
                (g + 0.2126 * (f64::from(p[0]) - g) + 0.0722 * (f64::from(p[2]) - g)) as f32
            } else {
                f32::NAN
            }
        })
        .collect()
}

/// Estimate noise from the median absolute deviation of neighboring differences.
///
/// # Arguments
///
/// - `&[f32]` - Linear brightness values.
/// - `u32` - Row width used to exclude cross-row differences.
///
/// # Returns
///
/// - `f64` - Estimated single-pixel noise from stratified samples.
fn noise_level(luma: &[f32], width: u32) -> f64 {
    let count: usize = luma.len().min(NOISE_SAMPLES);
    let mut differences: Vec<f64> = Vec::with_capacity(count);
    let mut state: u32 = 0x63a9_6d25;
    for cell in 0..count {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let start: usize = (cell as u64 * luma.len() as u64 / count as u64) as usize;
        let end: usize = ((cell + 1) as u64 * luma.len() as u64 / count as u64) as usize;
        let i: usize = start + state as usize % (end - start);
        if i % width as usize + 1 < width as usize && luma[i].is_finite() && luma[i + 1].is_finite()
        {
            differences.push(f64::from(luma[i + 1]) - f64::from(luma[i]));
        }
    }
    if differences.is_empty() {
        return 0.0;
    }
    let center: f64 = median(&mut differences);
    for d in &mut differences {
        *d = (*d - center).abs();
    }
    median(&mut differences) * 1.4826 / 2.0_f64.sqrt()
}

/// Compute the median of a nonempty finite sample using partial ordering.
///
/// # Arguments
///
/// - `&mut [f64]` - Scratch values to partition in place.
///
/// # Returns
///
/// - `f64` - Middle value or the mean of the two middle values.
fn median(values: &mut [f64]) -> f64 {
    let mid: usize = values.len() / 2;
    let even: bool = values.len().is_multiple_of(2);
    let (left, value, _) = values.select_nth_unstable_by(mid, f64::total_cmp);
    if even {
        (*value + left.iter().copied().fold(f64::NEG_INFINITY, f64::max)) * 0.5
    } else {
        *value
    }
}

/// Test a local maximum against the surrounding sky and its spatial profile.
///
/// # Arguments
///
/// - `&[f32]` - Image luminance including invalid-pixel markers.
/// - `u32` - Width of the source plane.
/// - `u32` - Height of the source plane.
/// - `u32` - Candidate column.
/// - `u32` - Candidate row.
/// - `f64` - Required contrast in source units.
///
/// # Returns
///
/// - `Option<Peak>` - Refined center of an accepted point source.
fn candidate(
    luma: &[f32],
    width: u32,
    height: u32,
    x: u32,
    y: u32,
    threshold: f64,
) -> Option<Peak> {
    let i: usize = (y * width + x) as usize;
    let value: f64 = f64::from(luma[i]);
    let mut ties: u32 = 0;
    let mut delta_x: i32 = 0;
    let mut delta_y: i32 = 0;
    let mut adjacent: [f64; 9] = [0.0; 9];
    for oy in -1_i32..=1 {
        for ox in -1_i32..=1 {
            let j: usize = (i as i32 + oy * width as i32 + ox) as usize;
            let other: f64 = f64::from(luma[j]);
            if !other.is_finite() {
                return None;
            }
            if other > value || (other == value && j < i) {
                return None;
            }
            adjacent[((oy + 1) * 3 + ox + 1) as usize] = other;
            if other == value {
                ties += 1;
                delta_x += ox;
                delta_y += oy;
            }
        }
    }
    let start_x: f64 = f64::from(x) + 0.5 + f64::from(delta_x) / f64::from(ties);
    let start_y: f64 = f64::from(y) + 0.5 + f64::from(delta_y) / f64::from(ties);
    let bx: i32 = start_x.floor() as i32;
    let by: i32 = start_y.floor() as i32;
    if bx.min(by) < 6 {
        return None;
    }
    if bx + 6 >= width as i32 || by + 6 >= height as i32 {
        return None;
    }
    let position: usize = (by * width as i32 + bx) as usize;
    let mut ring: [f64; 48] = [0.0; 48];
    let mut n: usize = 0;
    for dy in -6_i32..=6 {
        let row: i32 = position as i32 + dy * width as i32;
        for dx in -6_i32..=6 {
            if dy.abs() == 6 || dx.abs() == 6 {
                let sample: f64 = f64::from(luma[(row + dx) as usize]);
                if !sample.is_finite() {
                    return None;
                }
                ring[n] = sample;
                n += 1;
            }
        }
    }
    let sky: f64 = median(&mut ring);
    let contrast: f64 = value - sky;
    if contrast <= threshold || contrast <= value.abs() * 1.0e-6 {
        return None;
    }
    let local_signal: f64 = adjacent.iter().sum::<f64>() / 9.0 - sky;
    if local_signal <= threshold {
        return None;
    }
    let shoulder: f64 = median(&mut adjacent) - sky;
    if shoulder < 0.17 * contrast
        || shoulder < threshold * 0.33
        || contrast - shoulder < threshold * 0.25
    {
        return None;
    }
    let mut sx: f64 = 0.0;
    let mut sy: f64 = 0.0;
    let mut xx: f64 = 0.0;
    let mut yy: f64 = 0.0;
    let mut xy: f64 = 0.0;
    let mut sum: f64 = 0.0;
    let mut core: f64 = 0.0;
    let mut outer: f64 = 0.0;
    let mut area: u32 = 0;
    let mut active: u32 = 0;
    for dy in -4_i32..=4 {
        for dx in -4_i32..=4 {
            let sample: f64 = f64::from(luma[(position as i32 + dy * width as i32 + dx) as usize]);
            if !sample.is_finite() {
                return None;
            }
            let rx: f64 = f64::from(bx + dx) + 0.5 - start_x;
            let ry: f64 = f64::from(by + dy) + 0.5 - start_y;
            let distance: f64 = rx * rx + ry * ry;
            let weight: f64 = ((sample - sky) / contrast).clamp(0.0, 1.0);
            if (9.0..=16.0).contains(&distance) {
                outer += weight;
                area += 1;
            }
            if distance > 9.0 {
                continue;
            }
            if weight > 0.02 {
                active += 1;
            }
            sx += rx * weight;
            sy += ry * weight;
            xx += rx * rx * weight;
            yy += ry * ry * weight;
            xy += rx * ry * weight;
            if distance <= 4.0 {
                core += weight;
            }
            sum += weight;
        }
    }
    if active < 10 || sum <= 0.0 || core < sum * 0.45 || outer > 0.52 * f64::from(area) {
        return None;
    }
    let mx: f64 = sx / sum;
    let my: f64 = sy / sum;
    let vx: f64 = xx / sum - mx * mx;
    let vy: f64 = yy / sum - my * my;
    let cov: f64 = xy / sum - mx * my;
    let trace: f64 = vx + vy;
    let spread: f64 = ((vx - vy) * (vx - vy) + 4.0 * cov * cov).sqrt();
    if trace <= 0.0 || spread > 0.81 * trace || mx * mx + my * my > 0.64 {
        return None;
    }
    Some(Peak {
        x: (start_x + mx) as f32,
        y: (start_y + my) as f32,
    })
}

/// Merge one disk and smooth outer transition into the selection by maximum.
///
/// # Arguments
///
/// - `&[f32]` - Luminance plane used to skip invalid input pixels.
/// - `u32` - Plane width.
/// - `u32` - Plane height.
/// - `&mut [f32]` - Accumulated selection.
/// - `Peak` - Refined center in canvas coordinates.
/// - `f32` - Solid radius.
/// - `f32` - Extra width of the outer transition.
fn rasterize(
    luma: &[f32],
    width: u32,
    height: u32,
    weights: &mut [f32],
    peak: Peak,
    radius: f32,
    feather: f32,
) {
    let extent: i32 = (radius + feather).ceil() as i32 + 1;
    let min_x: i32 = (peak.x.floor() as i32 - extent).max(0);
    let max_x: i32 = (peak.x.ceil() as i32 + extent).min(width as i32 - 1);
    let min_y: i32 = (peak.y.floor() as i32 - extent).max(0);
    let max_y: i32 = (peak.y.ceil() as i32 + extent).min(height as i32 - 1);
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let index: usize = (y * width as i32 + x) as usize;
            if !luma[index].is_finite() {
                continue;
            }
            let dx: f32 = x as f32 + 0.5 - peak.x;
            let dy: f32 = y as f32 + 0.5 - peak.y;
            let distance: f32 = (dx * dx + dy * dy).sqrt();
            let weight: f32 = if distance <= radius {
                1.0
            } else if feather > 0.0 && distance < radius + feather {
                let t: f32 = (distance - radius) / feather;
                1.0 - t * t * (3.0 - 2.0 * t)
            } else {
                0.0
            };
            if weight > 0.0 {
                let output: &mut f32 = &mut weights[index];
                *output = output.max(weight);
            }
        }
    }
}
