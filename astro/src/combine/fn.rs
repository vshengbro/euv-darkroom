use super::*;

/// Average linear RGB by coverage and return unassociated color with mean coverage.
///
/// # Arguments
///
/// - `I` - Straight RGBA samples from the selected frames, in ranked order.
///
/// # Returns
///
/// - `Rgba<f32>` - Mean pixel, transparent when no source covers it.
pub(crate) fn mean<I>(samples: I) -> Rgba<f32>
where
    I: ExactSizeIterator<Item = [f32; 4]>,
{
    let count: usize = samples.len();
    let mut sums: [f64; 4] = [0.0; 4];
    for sample in samples {
        let weight: f64 = f64::from(sample[3].clamp(0.0, 1.0));
        for i in 0..COLOR_CHANNELS {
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
        (sums[3] / count as f64) as f32,
    ])
}

/// Combine visible samples with mode-specific robust rejection and frame weights.
///
/// # Arguments
///
/// - `&mut Vec<[f32; 4]>` - Reusable samples for one output pixel.
/// - `&mut Vec<f64>` - Reusable per-sample frame quality weights matching `samples`.
/// - `&mut Vec<f64>` - Temporary channel storage reused across the row.
/// - `Combine` - Integration rule.
/// - `f64` - Lower kappa clipping multiplier.
/// - `f64` - Upper kappa clipping multiplier.
///
/// # Returns
///
/// - `Rgba<f32>` - Combined straight-alpha pixel.
pub(crate) fn pixel(
    samples: &mut Vec<[f32; 4]>,
    frame_weights: &mut Vec<f64>,
    values: &mut Vec<f64>,
    mode: Combine,
    kappa_low: f64,
    kappa_high: f64,
) -> Rgba<f32> {
    if mode == Combine::Mean {
        return mean(samples.iter().copied());
    }
    let count: usize = samples.len();
    let mut coverage: f64 = 0.0;
    let mut write_idx: usize = 0;
    for read_idx in 0..count {
        let p: [f32; 4] = samples[read_idx];
        if p[3] > 0.0 {
            coverage += f64::from(p[3].min(1.0));
            samples[write_idx] = p;
            if read_idx < frame_weights.len() {
                frame_weights[write_idx] = frame_weights[read_idx];
            }
            write_idx += 1;
        }
    }
    samples.truncate(write_idx);
    if !frame_weights.is_empty() {
        frame_weights.truncate(write_idx);
    }
    if samples.is_empty() {
        return Rgba([0.0; 4]);
    }
    let coverage: f64 = coverage / count as f64;
    if samples.len() >= 3 && mode == Combine::Sigma {
        let mut bounds: [(f64, f64); COLOR_CHANNELS] = [(0.0, 0.0); COLOR_CHANNELS];
        for (channel, bound) in bounds.iter_mut().enumerate() {
            *bound = channel_bounds(samples, channel, values);
        }
        if samples.iter().any(|p: &[f32; 4]| within_bounds(p, &bounds)) {
            samples.retain(|p: &[f32; 4]| within_bounds(p, &bounds));
        }
    }
    let mut rgba: [f32; 4] = [0.0; 4];
    match mode {
        Combine::Sigma | Combine::Mean => rgba = mean(samples.iter().copied()).0,
        Combine::Median | Combine::Maximum => {
            for (channel, output) in rgba.iter_mut().enumerate().take(COLOR_CHANNELS) {
                if samples.len() >= 3 {
                    clip_channel(samples, channel, values);
                } else {
                    fill_channel(samples, channel, values);
                }
                *output = if mode == Combine::Median {
                    median(values)
                } else {
                    values.iter().copied().fold(f64::NEG_INFINITY, f64::max)
                } as f32;
            }
        }
        Combine::Trail => {
            rgba = samples[0];
            for sample in &samples[1..] {
                for channel in 0..COLOR_CHANNELS {
                    rgba[channel] = rgba[channel].max(sample[channel]);
                }
            }
        }
        Combine::Winsorized => {
            for (channel, output) in rgba.iter_mut().enumerate().take(COLOR_CHANNELS) {
                *output = winsorized_channel(samples, channel, values, kappa_low, kappa_high);
            }
        }
        Combine::KappaSigma => {
            for (channel, output) in rgba.iter_mut().enumerate().take(COLOR_CHANNELS) {
                *output = kappa_sigma_channel(samples, channel, values, kappa_low, kappa_high);
            }
        }
        Combine::LinearFit => {
            for (channel, output) in rgba.iter_mut().enumerate().take(COLOR_CHANNELS) {
                *output = linear_fit_channel(samples, channel, values, kappa_low, kappa_high);
            }
        }
        Combine::WeightedMean => {
            for (channel, output) in rgba.iter_mut().enumerate().take(COLOR_CHANNELS) {
                *output = weighted_channel(
                    samples,
                    frame_weights,
                    channel,
                    values,
                    kappa_low,
                    kappa_high,
                );
            }
        }
    }
    rgba[3] = coverage as f32;
    Rgba(rgba)
}

/// Computes iterative Winsorized sigma-clipped mean for one RGB channel.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Visible straight RGBA samples.
/// - `usize` - Channel index.
/// - `&mut Vec<f64>` - Reusable scratch buffer.
/// - `f64` - Lower rejection factor.
/// - `f64` - Upper rejection factor.
///
/// # Returns
///
/// - `f32` - Robust channel estimate.
fn winsorized_channel(
    samples: &[[f32; 4]],
    channel: usize,
    values: &mut Vec<f64>,
    kappa_low: f64,
    kappa_high: f64,
) -> f32 {
    if samples.len() < 3 {
        return weighted_mean_channel(samples, &[], channel, None);
    }
    fill_channel(samples, channel, values);
    let mut center: f64 = median(values);
    let mut sigma: f64 = mad_sigma_scratch(values, center);
    for _ in 0..MAX_CLIP_ITERS {
        if sigma <= EPSILON {
            break;
        }
        let low: f64 = center - 1.5 * sigma;
        let high: f64 = center + 1.5 * sigma;
        fill_channel(samples, channel, values);
        for v in values.iter_mut() {
            *v = v.clamp(low, high);
        }
        let new_center: f64 = median(values);
        let mean_v: f64 = values.iter().sum::<f64>() / values.len() as f64;
        let var: f64 = values
            .iter()
            .map(|v: &f64| {
                let d: f64 = *v - mean_v;
                d * d
            })
            .sum::<f64>()
            / values.len() as f64;
        let new_sigma: f64 = var.sqrt() * WINSOR_SIGMA_SCALE;
        let converged: bool = (new_sigma - sigma).abs() <= sigma * WINSOR_TOLERANCE;
        center = new_center;
        sigma = new_sigma;
        if converged {
            break;
        }
    }
    let lo: f64 = center - kappa_low * sigma.max(EPSILON);
    let hi: f64 = center + kappa_high * sigma.max(EPSILON);
    weighted_mean_channel(samples, &[], channel, Some((lo, hi)))
}

/// Computes iterative asymmetric kappa-sigma clipped mean for one RGB channel.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Visible straight RGBA samples.
/// - `usize` - Channel index.
/// - `&mut Vec<f64>` - Reusable scratch buffer.
/// - `f64` - Lower rejection factor.
/// - `f64` - Upper rejection factor.
///
/// # Returns
///
/// - `f32` - Clipped channel mean.
fn kappa_sigma_channel(
    samples: &[[f32; 4]],
    channel: usize,
    values: &mut Vec<f64>,
    kappa_low: f64,
    kappa_high: f64,
) -> f32 {
    if samples.len() < 3 {
        return weighted_mean_channel(samples, &[], channel, None);
    }
    fill_channel(samples, channel, values);
    let mut lo: f64 = f64::NEG_INFINITY;
    let mut hi: f64 = f64::INFINITY;
    for _ in 0..MAX_CLIP_ITERS {
        if values.len() < 3 {
            break;
        }
        let center: f64 = median(values);
        let sigma: f64 = mad_sigma_scratch(values, center);
        let radius_lo: f64 = if sigma > EPSILON {
            kappa_low * sigma
        } else {
            EPSILON
        };
        let radius_hi: f64 = if sigma > EPSILON {
            kappa_high * sigma
        } else {
            EPSILON
        };
        lo = center - radius_lo;
        hi = center + radius_hi;
        let before: usize = values.len();
        values.retain(|v: &f64| *v >= lo && *v <= hi);
        if values.len() == before || values.is_empty() {
            break;
        }
    }
    weighted_mean_channel(samples, &[], channel, Some((lo, hi)))
}

/// Computes quality-weighted mean with optional asymmetric kappa-sigma rejection.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Visible straight RGBA samples.
/// - `&[f64]` - Per-sample frame weights.
/// - `usize` - Channel index.
/// - `&mut Vec<f64>` - Reusable scratch buffer.
/// - `f64` - Lower rejection factor.
/// - `f64` - Upper rejection factor.
///
/// # Returns
///
/// - `f32` - Quality-weighted channel estimate.
fn weighted_channel(
    samples: &[[f32; 4]],
    frame_weights: &[f64],
    channel: usize,
    values: &mut Vec<f64>,
    kappa_low: f64,
    kappa_high: f64,
) -> f32 {
    if samples.len() < 3 {
        return weighted_mean_channel(samples, frame_weights, channel, None);
    }
    fill_channel(samples, channel, values);
    let center: f64 = median(values);
    let sigma: f64 = mad_sigma_scratch(values, center);
    let lo: f64 = center - kappa_low * sigma.max(EPSILON);
    let hi: f64 = center + kappa_high * sigma.max(EPSILON);
    weighted_mean_channel(samples, frame_weights, channel, Some((lo, hi)))
}

/// Averages one channel weighted by pixel coverage and optional per-frame quality weights.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Visible straight RGBA samples.
/// - `&[f64]` - Optional per-sample quality weights.
/// - `usize` - Channel index.
/// - `Option<(f64, f64)>` - Optional inclusive rejection interval.
///
/// # Returns
///
/// - `f32` - Weighted channel mean, falling back to unclipped mean if all rejected.
fn weighted_mean_channel(
    samples: &[[f32; 4]],
    frame_weights: &[f64],
    channel: usize,
    bounds: Option<(f64, f64)>,
) -> f32 {
    let mut sum: f64 = 0.0;
    let mut weight_sum: f64 = 0.0;
    for (idx, sample) in samples.iter().enumerate() {
        let val: f64 = f64::from(sample[channel]);
        if let Some((lo, hi)) = bounds
            && (val < lo || val > hi)
        {
            continue;
        }
        let q: f64 = frame_weights.get(idx).copied().unwrap_or(1.0).max(0.05);
        let w: f64 = f64::from(sample[3].clamp(0.0, 1.0)) * q;
        sum += val * w;
        weight_sum += w;
    }
    if weight_sum > 0.0 {
        return (sum / weight_sum) as f32;
    }
    if bounds.is_some() {
        return weighted_mean_channel(samples, frame_weights, channel, None);
    }
    0.0
}

/// Computes per-pixel iterative linear-fit residual clipped mean for one RGB channel.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Visible straight RGBA samples.
/// - `usize` - Channel index.
/// - `&mut Vec<f64>` - Reusable scratch buffer.
/// - `f64` - Lower residual rejection multiplier.
/// - `f64` - Upper residual rejection multiplier.
///
/// # Returns
///
/// - `f32` - Robust residual-clipped channel mean.
fn linear_fit_channel(
    samples: &[[f32; 4]],
    channel: usize,
    values: &mut Vec<f64>,
    kappa_low: f64,
    kappa_high: f64,
) -> f32 {
    if samples.len() < 4 {
        return kappa_sigma_channel(samples, channel, values, kappa_low, kappa_high);
    }
    fill_channel(samples, channel, values);
    let mut lo: f64 = f64::NEG_INFINITY;
    let mut hi: f64 = f64::INFINITY;
    for _ in 0..MAX_CLIP_ITERS {
        let n: usize = values.len();
        if n < 4 {
            break;
        }
        values.sort_by(f64::total_cmp);
        let med: f64 = if n.is_multiple_of(2) {
            values[n / 2 - 1].midpoint(values[n / 2])
        } else {
            values[n / 2]
        };
        let init_sigma: f64 = mad_sigma_scratch(values, med);
        let trim_rad: f64 = (2.5 * init_sigma).max(EPSILON);
        let mut sx: f64 = 0.0;
        let mut sy: f64 = 0.0;
        let mut sxx: f64 = 0.0;
        let mut sxy: f64 = 0.0;
        let mut cnt: f64 = 0.0;
        for (i, &y) in values.iter().enumerate() {
            if (y - med).abs() > trim_rad {
                continue;
            }
            let x: f64 = (i as f64 + 0.5) / n as f64 - 0.5;
            sx += x;
            sy += y;
            sxx += x * x;
            sxy += x * y;
            cnt += 1.0;
        }
        let denom: f64 = cnt * sxx - sx * sx;
        let (slope, intercept): (f64, f64) = if cnt >= 2.0 && denom.abs() > 1.0e-12 {
            let m: f64 = (cnt * sxy - sx * sy) / denom;
            (m, (sy - m * sx) / cnt)
        } else {
            (0.0, med)
        };
        values.resize(n * 2, 0.0);
        for i in 0..n {
            let x: f64 = (i as f64 + 0.5) / n as f64 - 0.5;
            values[n + i] = (values[i] - (intercept + slope * x)).abs();
        }
        let res_sigma: f64 = median(&mut values[n..n * 2]) * MAD_TO_SIGMA;
        values.truncate(n);
        let rad_lo: f64 = (kappa_low * res_sigma).max(EPSILON);
        let rad_hi: f64 = (kappa_high * res_sigma).max(EPSILON);
        let before: usize = values.len();
        let mut keep_lo: f64 = f64::INFINITY;
        let mut keep_hi: f64 = f64::NEG_INFINITY;
        let mut write: usize = 0;
        for i in 0..n {
            let x: f64 = (i as f64 + 0.5) / n as f64 - 0.5;
            let pred: f64 = intercept + slope * x;
            let v: f64 = values[i];
            if v >= pred - rad_lo && v <= pred + rad_hi {
                keep_lo = keep_lo.min(v);
                keep_hi = keep_hi.max(v);
                values[write] = v;
                write += 1;
            }
        }
        values.truncate(write);
        if write > 0 {
            lo = keep_lo;
            hi = keep_hi;
        }
        if write == before || write == 0 {
            break;
        }
    }
    weighted_mean_channel(samples, &[], channel, Some((lo, hi)))
}

/// Computes MAD-derived standard deviation around `center` reusing the tail of `values` without allocating.
///
/// # Arguments
///
/// - `&mut Vec<f64>` - Sample values buffer whose tail is reused as scratch.
/// - `f64` - Precomputed median value.
///
/// # Returns
///
/// - `f64` - Robust scale estimate.
fn mad_sigma_scratch(values: &mut Vec<f64>, center: f64) -> f64 {
    let n: usize = values.len();
    values.resize(n * 2, 0.0);
    for i in 0..n {
        values[n + i] = (values[i] - center).abs();
    }
    let sigma: f64 = median(&mut values[n..n * 2]) * MAD_TO_SIGMA;
    values.truncate(n);
    sigma
}

/// Copies one RGB channel into reusable double-precision storage.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Straight RGBA samples from the selected frames.
/// - `usize` - Color channel index.
/// - `&mut Vec<f64>` - Temporary channel storage reused across the row.
///
/// # Returns
///
/// - `()` - The buffer contains the requested channel values.
fn fill_channel(samples: &[[f32; 4]], channel: usize, values: &mut Vec<f64>) {
    values.clear();
    values.extend(samples.iter().map(|p: &[f32; 4]| f64::from(p[channel])));
}

/// Computes the robust center and inclusive rejection radius for one RGB channel.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Straight RGBA samples from the selected frames.
/// - `usize` - Color channel index.
/// - `&mut Vec<f64>` - Temporary channel storage reused across the row.
///
/// # Returns
///
/// - `(f64, f64)` - Median center and MAD-derived rejection radius.
fn channel_bounds(samples: &[[f32; 4]], channel: usize, values: &mut Vec<f64>) -> (f64, f64) {
    fill_channel(samples, channel, values);
    let center: f64 = median(values);
    for value in values.iter_mut() {
        *value = (*value - center).abs();
    }
    let scale: f64 = median(values) * MAD_TO_SIGMA;
    let radius: f64 = if scale > EPSILON {
        SIGMA * scale
    } else {
        EPSILON
    };
    (center, radius)
}

/// Retains one channel's values inside its robust rejection radius.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Straight RGBA samples from the selected frames.
/// - `usize` - Color channel index.
/// - `&mut Vec<f64>` - Temporary channel storage reused across the row.
///
/// # Returns
///
/// - `()` - The buffer contains only accepted values for the requested channel.
fn clip_channel(samples: &[[f32; 4]], channel: usize, values: &mut Vec<f64>) {
    let (center, radius): (f64, f64) = channel_bounds(samples, channel, values);
    values.clear();
    values.extend(
        samples
            .iter()
            .map(|p: &[f32; 4]| f64::from(p[channel]))
            .filter(|value: &f64| (*value - center).abs() <= radius),
    );
}

/// Reports whether a sample lies inside every RGB rejection bound.
///
/// # Arguments
///
/// - `&[f32; 4]` - One straight RGBA sample.
/// - `&[(f64, f64); COLOR_CHANNELS]` - Per-channel centers and rejection radii.
///
/// # Returns
///
/// - `bool` - Whether all RGB channels are within their inclusive bounds.
fn within_bounds(sample: &[f32; 4], bounds: &[(f64, f64); COLOR_CHANNELS]) -> bool {
    (0..COLOR_CHANNELS).all(|channel: usize| {
        (f64::from(sample[channel]) - bounds[channel].0).abs() <= bounds[channel].1
    })
}

/// Select the middle order statistic, averaging the central pair for even lengths.
///
/// # Arguments
///
/// - `&mut [f64]` - Nonempty channel values.
///
/// # Returns
///
/// - `f64` - Median without a full sort or a second allocation.
pub(crate) fn median(values: &mut [f64]) -> f64 {
    let n: usize = values.len();
    if n == 1 {
        return values[0];
    }
    if n == 2 {
        return values[0].midpoint(values[1]);
    }
    if n == 3 {
        let mut a: f64 = values[0];
        let mut b: f64 = values[1];
        let mut c: f64 = values[2];
        if a > b {
            swap(&mut a, &mut b);
        }
        if b > c {
            swap(&mut b, &mut c);
        }
        if a > b {
            swap(&mut a, &mut b);
        }
        return b;
    }
    if n == 4 {
        let mut a: f64 = values[0];
        let mut b: f64 = values[1];
        let mut c: f64 = values[2];
        let mut d: f64 = values[3];
        if a > b {
            swap(&mut a, &mut b);
        }
        if c > d {
            swap(&mut c, &mut d);
        }
        if a > c {
            swap(&mut a, &mut c);
        }
        if b > d {
            swap(&mut b, &mut d);
        }
        return b.midpoint(c);
    }
    if n == 5 {
        let mut v: [f64; 5] = [values[0], values[1], values[2], values[3], values[4]];
        if v[0] > v[1] {
            v.swap(0, 1);
        }
        if v[3] > v[4] {
            v.swap(3, 4);
        }
        if v[0] > v[3] {
            v.swap(0, 3);
            v.swap(1, 4);
        }
        if v[2] > v[1] {
            if v[1] < v[3] {
                return v[2].min(v[3]);
            }
            return v[1].min(v[4]);
        }
        if v[2] < v[3] {
            return v[1].min(v[3]);
        }
        return v[2].min(v[4]);
    }
    let (lower, middle, _): (&mut [f64], &mut f64, &mut [f64]) =
        values.select_nth_unstable_by(n / 2, f64::total_cmp);
    if n.is_multiple_of(2) {
        lower
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max)
            .midpoint(*middle)
    } else {
        *middle
    }
}
