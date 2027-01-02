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
    let (combined, _, _): (Rgba<f32>, [f32; 4], [f32; 4]) =
        pixel_with_rejections(samples, frame_weights, values, mode, kappa_low, kappa_high);
    combined
}

/// Combines visible samples and reports per-channel low and high rejection fractions.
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
/// - `(Rgba<f32>, [f32; 4], [f32; 4])` - Combined pixel, low rejection fraction RGBA and high rejection fraction RGBA.
pub(crate) fn pixel_with_rejections(
    samples: &mut Vec<[f32; 4]>,
    frame_weights: &mut Vec<f64>,
    values: &mut Vec<f64>,
    mode: Combine,
    kappa_low: f64,
    kappa_high: f64,
) -> (Rgba<f32>, [f32; 4], [f32; 4]) {
    if mode == Combine::Mean {
        let out: Rgba<f32> = mean(samples.iter().copied());
        let alpha: f32 = out.0[3];
        return (out, [0.0, 0.0, 0.0, alpha], [0.0, 0.0, 0.0, alpha]);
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
        return (Rgba([0.0; 4]), [0.0; 4], [0.0; 4]);
    }
    let coverage: f64 = coverage / count as f64;
    let valid_f: f32 = samples.len() as f32;
    let mut low_rej: [f32; 4] = [0.0, 0.0, 0.0, coverage as f32];
    let mut high_rej: [f32; 4] = [0.0, 0.0, 0.0, coverage as f32];
    if samples.len() >= 3 && mode == Combine::Sigma {
        let mut bounds: [(f64, f64); COLOR_CHANNELS] = [(0.0, 0.0); COLOR_CHANNELS];
        for (channel, bound) in bounds.iter_mut().enumerate() {
            *bound = channel_bounds(samples, channel, values);
        }
        if samples.iter().any(|p: &[f32; 4]| within_bounds(p, &bounds)) {
            let mut lo_cnt: [u32; COLOR_CHANNELS] = [0; COLOR_CHANNELS];
            let mut hi_cnt: [u32; COLOR_CHANNELS] = [0; COLOR_CHANNELS];
            for p in samples.iter() {
                for ch in 0..COLOR_CHANNELS {
                    let v: f64 = f64::from(p[ch]);
                    if v < bounds[ch].0 - bounds[ch].1 {
                        lo_cnt[ch] += 1;
                    } else if v > bounds[ch].0 + bounds[ch].1 {
                        hi_cnt[ch] += 1;
                    }
                }
            }
            for ch in 0..COLOR_CHANNELS {
                low_rej[ch] = lo_cnt[ch] as f32 / valid_f;
                high_rej[ch] = hi_cnt[ch] as f32 / valid_f;
            }
            samples.retain(|p: &[f32; 4]| within_bounds(p, &bounds));
        }
    }
    let mut rgba: [f32; 4] = [0.0; 4];
    match mode {
        Combine::Sigma | Combine::Mean => rgba = mean(samples.iter().copied()).0,
        Combine::Median | Combine::Maximum => {
            for (channel, output) in rgba.iter_mut().enumerate().take(COLOR_CHANNELS) {
                if samples.len() >= 3 {
                    let (lo_c, hi_c): (u32, u32) = clip_channel_rej(samples, channel, values);
                    low_rej[channel] = lo_c as f32 / valid_f;
                    high_rej[channel] = hi_c as f32 / valid_f;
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
                let (val, lo_c, hi_c): (f32, u32, u32) =
                    winsorized_channel(samples, channel, values, kappa_low, kappa_high);
                *output = val;
                low_rej[channel] = lo_c as f32 / valid_f;
                high_rej[channel] = hi_c as f32 / valid_f;
            }
        }
        Combine::KappaSigma => {
            for (channel, output) in rgba.iter_mut().enumerate().take(COLOR_CHANNELS) {
                let (val, lo_c, hi_c): (f32, u32, u32) =
                    kappa_sigma_channel(samples, channel, values, kappa_low, kappa_high);
                *output = val;
                low_rej[channel] = lo_c as f32 / valid_f;
                high_rej[channel] = hi_c as f32 / valid_f;
            }
        }
        Combine::LinearFit => {
            for (channel, output) in rgba.iter_mut().enumerate().take(COLOR_CHANNELS) {
                let (val, lo_c, hi_c): (f32, u32, u32) =
                    linear_fit_channel(samples, channel, values, kappa_low, kappa_high);
                *output = val;
                low_rej[channel] = lo_c as f32 / valid_f;
                high_rej[channel] = hi_c as f32 / valid_f;
            }
        }
        Combine::WeightedMean => {
            for (channel, output) in rgba.iter_mut().enumerate().take(COLOR_CHANNELS) {
                let (val, lo_c, hi_c): (f32, u32, u32) = weighted_channel(
                    samples,
                    frame_weights,
                    channel,
                    values,
                    kappa_low,
                    kappa_high,
                );
                *output = val;
                low_rej[channel] = lo_c as f32 / valid_f;
                high_rej[channel] = hi_c as f32 / valid_f;
            }
        }
    }
    rgba[3] = coverage as f32;
    (Rgba(rgba), low_rej, high_rej)
}

/// Computes iterative Winsorized sigma-clipped mean and rejection counts for one RGB channel.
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
/// - `(f32, u32, u32)` - Robust channel estimate, low rejected count and high rejected count.
fn winsorized_channel(
    samples: &[[f32; 4]],
    channel: usize,
    values: &mut Vec<f64>,
    kappa_low: f64,
    kappa_high: f64,
) -> (f32, u32, u32) {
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

/// Computes iterative asymmetric kappa-sigma clipped mean and rejection counts for one RGB channel.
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
/// - `(f32, u32, u32)` - Clipped channel mean, low rejected count and high rejected count.
fn kappa_sigma_channel(
    samples: &[[f32; 4]],
    channel: usize,
    values: &mut Vec<f64>,
    kappa_low: f64,
    kappa_high: f64,
) -> (f32, u32, u32) {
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

/// Computes quality-weighted mean with optional asymmetric kappa-sigma rejection and counts.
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
/// - `(f32, u32, u32)` - Quality-weighted channel estimate, low rejected count and high rejected count.
fn weighted_channel(
    samples: &[[f32; 4]],
    frame_weights: &[f64],
    channel: usize,
    values: &mut Vec<f64>,
    kappa_low: f64,
    kappa_high: f64,
) -> (f32, u32, u32) {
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
/// - `(f32, u32, u32)` - Weighted channel mean, low rejected count and high rejected count.
fn weighted_mean_channel(
    samples: &[[f32; 4]],
    frame_weights: &[f64],
    channel: usize,
    bounds: Option<(f64, f64)>,
) -> (f32, u32, u32) {
    let mut sum: f64 = 0.0;
    let mut weight_sum: f64 = 0.0;
    let mut lo_rej: u32 = 0;
    let mut hi_rej: u32 = 0;
    for (idx, sample) in samples.iter().enumerate() {
        let val: f64 = f64::from(sample[channel]);
        if let Some((lo, hi)) = bounds {
            if val < lo {
                lo_rej += 1;
                continue;
            }
            if val > hi {
                hi_rej += 1;
                continue;
            }
        }
        let q: f64 = frame_weights.get(idx).copied().unwrap_or(1.0).max(0.05);
        let w: f64 = f64::from(sample[3].clamp(0.0, 1.0)) * q;
        sum += val * w;
        weight_sum += w;
    }
    if weight_sum > 0.0 {
        return ((sum / weight_sum) as f32, lo_rej, hi_rej);
    }
    if bounds.is_some() {
        return weighted_mean_channel(samples, frame_weights, channel, None);
    }
    (0.0, 0, 0)
}

/// Computes per-pixel iterative linear-fit residual clipped mean and rejection counts for one channel.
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
/// - `(f32, u32, u32)` - Robust residual-clipped channel mean, low rejected count and high rejected count.
fn linear_fit_channel(
    samples: &[[f32; 4]],
    channel: usize,
    values: &mut Vec<f64>,
    kappa_low: f64,
    kappa_high: f64,
) -> (f32, u32, u32) {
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

/// Retains one channel's values inside its robust rejection radius and counts clipped samples.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Straight RGBA samples from the selected frames.
/// - `usize` - Color channel index.
/// - `&mut Vec<f64>` - Temporary channel storage reused across the row.
///
/// # Returns
///
/// - `(u32, u32)` - Count of samples rejected low and rejected high.
fn clip_channel_rej(samples: &[[f32; 4]], channel: usize, values: &mut Vec<f64>) -> (u32, u32) {
    let (center, radius): (f64, f64) = channel_bounds(samples, channel, values);
    let lo: f64 = center - radius;
    let hi: f64 = center + radius;
    values.clear();
    let mut lo_c: u32 = 0;
    let mut hi_c: u32 = 0;
    for p in samples {
        let v: f64 = f64::from(p[channel]);
        if v < lo {
            lo_c += 1;
        } else if v > hi {
            hi_c += 1;
        } else {
            values.push(v);
        }
    }
    if values.is_empty() {
        fill_channel(samples, channel, values);
        return (0, 0);
    }
    (lo_c, hi_c)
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
    if n <= 12 {
        let mut buf: [f64; 12] = [0.0; 12];
        buf[..n].copy_from_slice(values);
        for i in 1..n {
            let key: f64 = buf[i];
            let mut j: usize = i;
            while j > 0 && buf[j - 1] > key {
                buf[j] = buf[j - 1];
                j -= 1;
            }
            buf[j] = key;
        }
        return if n.is_multiple_of(2) {
            buf[n / 2 - 1].midpoint(buf[n / 2])
        } else {
            buf[n / 2]
        };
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
