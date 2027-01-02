use super::*;

/// Normalize a 3-channel illuminant estimate to unit channel mean.
///
/// # Arguments
///
/// - `[f64; 3]` - Raw RGB channel statistics.
///
/// # Returns
///
/// - `Option<[f64; 3]>` - Unit-mean RGB illuminant estimate if positive and finite.
pub(crate) fn normalize_illuminant(rgb: [f64; 3]) -> Option<[f64; 3]> {
    let min_val: f64 = f64::from(EPSILON) * 1.0e-6;
    if !rgb.iter().all(|v: &f64| v.is_finite() && *v > min_val) {
        return None;
    }
    let mean: f64 = (rgb[0] + rgb[1] + rgb[2]) / 3.0;
    if mean <= min_val || !mean.is_finite() {
        return None;
    }
    Some([rgb[0] / mean, rgb[1] / mean, rgb[2] / mean])
}

/// Compute a quantile from a sorted non-empty slice of finite values.
///
/// # Arguments
///
/// - `&[f32]` - Ascending sorted finite luminance samples.
/// - `f32` - Quantile fraction in `0..=1`.
///
/// # Returns
///
/// - `f32` - Linearly interpolated quantile value.
pub(crate) fn sorted_quantile(sorted: &[f32], q: f32) -> f32 {
    if sorted.is_empty() {
        return 0.0;
    }
    let pos: f32 = q.clamp(0.0, 1.0) * (sorted.len() - 1) as f32;
    let lo: usize = pos.floor() as usize;
    let hi: usize = (lo + 1).min(sorted.len() - 1);
    let frac: f32 = pos - lo as f32;
    sorted[lo] + (sorted[hi] - sorted[lo]) * frac
}
