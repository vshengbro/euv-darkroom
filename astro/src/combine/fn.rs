use super::*;

/// Average linear RGB by coverage and return unassociated color with mean coverage.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Straight RGBA samples from the selected frames.
///
/// # Returns
///
/// - `Rgba<f32>` - Mean pixel, transparent when no source covers it.
fn mean(samples: &[[f32; 4]]) -> Rgba<f32> {
    let mut sums: [f64; 4] = [0.0; 4];
    for sample in samples {
        let weight: f64 = f64::from(sample[3].clamp(0.0, 1.0));
        for i in 0..3 {
            sums[i] += f64::from(sample[i]) * weight;
        }
        sums[3] += weight;
    }
    if sums[3] == 0.0 {
        return Rgba([0.0; 4]);
    }
    Rgba([
        (sums[0] / sums[3]) as f32,
        (sums[1] / sums[3]) as f32,
        (sums[2] / sums[3]) as f32,
        (sums[3] / samples.len() as f64) as f32,
    ])
}

/// Combine visible samples, sharing rejection decisions across color channels.
///
/// # Arguments
///
/// - `&mut Vec<[f32; 4]>` - Reusable samples for one output pixel.
/// - `&mut Vec<f32>` - Temporary channel storage reused across the row.
/// - `Combine` - Integration rule.
///
/// # Returns
///
/// - `Rgba<f32>` - Combined straight-alpha pixel.
pub(crate) fn pixel(
    samples: &mut Vec<[f32; 4]>,
    values: &mut Vec<f32>,
    mode: Combine,
) -> Rgba<f32> {
    if mode == Combine::Mean {
        return mean(samples);
    }
    let count: usize = samples.len();
    samples.retain(|p: &[f32; 4]| p[3] > 0.0);
    if samples.is_empty() {
        return Rgba([0.0; 4]);
    }
    let coverage: f64 = samples
        .iter()
        .map(|p: &[f32; 4]| f64::from(p[3].min(1.0)))
        .sum::<f64>()
        / count as f64;
    if samples.len() >= 3 {
        let mut bounds: [(f32, f32); CHANNELS] = [(0.0, f32::INFINITY); CHANNELS];
        for (channel, bound) in bounds.iter_mut().enumerate() {
            values.clear();
            values.extend(samples.iter().map(|p: &[f32; 4]| p[channel]));
            let center: f32 = median(values);
            for value in values.iter_mut() {
                *value = (*value - center).abs();
            }
            let scale: f32 = median(values) * 1.4826;
            if scale > EPSILON {
                *bound = (center, SIGMA * scale);
            }
        }
        let accepted: &dyn Fn(&[f32; 4]) -> bool =
            &|p: &[f32; 4]| (0..CHANNELS).all(|c: usize| (p[c] - bounds[c].0).abs() <= bounds[c].1);
        if samples.iter().any(accepted) {
            samples.retain(accepted);
        }
    }
    let mut rgba: [f32; 4] = [0.0; 4];
    match mode {
        Combine::Sigma | Combine::Mean => rgba = mean(samples).0,
        Combine::Median => {
            for channel in 0..3 {
                values.clear();
                values.extend(samples.iter().map(|p: &[f32; 4]| p[channel]));
                rgba[channel] = median(values);
            }
        }
        Combine::Maximum => {
            rgba = samples[0];
            for p in &samples[1..] {
                for c in 0..3 {
                    rgba[c] = rgba[c].max(p[c]);
                }
            }
        }
    }
    rgba[3] = coverage as f32;
    Rgba(rgba)
}

/// Select the middle order statistic, averaging the central pair for even lengths.
///
/// # Arguments
///
/// - `&mut [f32]` - Nonempty channel values.
///
/// # Returns
///
/// - `f32` - Median without a full sort or a second allocation.
fn median(values: &mut [f32]) -> f32 {
    let n: usize = values.len();
    let (lower, middle, _): (&mut [f32], &mut f32, &mut [f32]) =
        values.select_nth_unstable_by(n / 2, f32::total_cmp);
    if n.is_multiple_of(2) {
        lower
            .iter()
            .copied()
            .fold(f32::NEG_INFINITY, f32::max)
            .midpoint(*middle)
    } else {
        *middle
    }
}
