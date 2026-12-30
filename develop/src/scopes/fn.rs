use super::*;

/// Creates an empty thread-local scope accumulator sized for the target scope grids.
///
/// # Arguments
///
/// - `usize` - Horizontal scope width.
/// - `usize` - Vertical scope height.
/// - `usize` - Vectorscope side length.
///
/// # Returns
///
/// - `ScopeAccum` - Zero-initialized accumulator.
pub(crate) fn new_scope_accum(sw: usize, sh: usize, vs: usize) -> ScopeAccum {
    let grid_len: usize = sw * sh;
    ScopeAccum {
        histograms: [[0; 256]; 4],
        zones_raw: [0; 11],
        wave_raw: vec![0; grid_len],
        parade_raw: [vec![0; grid_len], vec![0; grid_len], vec![0; grid_len]],
        vec_raw: vec![0; vs * vs],
        luma_samples: Vec::new(),
        visible_count: 0,
        chroma_sum: 0.0,
        hue_cos: 0.0,
        hue_sin: 0.0,
        below: [0; 3],
        above: [0; 3],
        shadows: 0,
        highlights: 0,
    }
}

/// Merges two thread-local scope accumulators together.
///
/// # Arguments
///
/// - `ScopeAccum` - Left-hand accumulator.
/// - `ScopeAccum` - Right-hand accumulator to fold into the left-hand accumulator.
///
/// # Returns
///
/// - `ScopeAccum` - Combined accumulator.
pub(crate) fn merge_scope_accum(mut acc: ScopeAccum, other: ScopeAccum) -> ScopeAccum {
    for ch in 0..4 {
        for bin in 0..256 {
            acc.histograms[ch][bin] += other.histograms[ch][bin];
        }
    }
    for z in 0..11 {
        acc.zones_raw[z] += other.zones_raw[z];
    }
    for (dst, src) in acc.wave_raw.iter_mut().zip(other.wave_raw.iter()) {
        *dst += *src;
    }
    for ch in 0..3 {
        for (dst, src) in acc.parade_raw[ch]
            .iter_mut()
            .zip(other.parade_raw[ch].iter())
        {
            *dst += *src;
        }
        acc.below[ch] += other.below[ch];
        acc.above[ch] += other.above[ch];
    }
    for (dst, src) in acc.vec_raw.iter_mut().zip(other.vec_raw.iter()) {
        *dst += *src;
    }
    acc.luma_samples.extend_from_slice(&other.luma_samples);
    acc.visible_count += other.visible_count;
    acc.chroma_sum += other.chroma_sum;
    acc.hue_cos += other.hue_cos;
    acc.hue_sin += other.hue_sin;
    acc.shadows += other.shadows;
    acc.highlights += other.highlights;
    acc
}

/// Build a 4096-entry linear-to-sRGB lookup table for branchless scope rasterization.
///
/// # Returns
///
/// - `Vec<f32>` - 4096 display sRGB samples covering `[0.0, 1.0]`.
pub(crate) fn build_srgb_lut() -> Vec<f32> {
    (0..4096_usize)
        .map(|i: usize| ColorMath::linear_to_srgb(i as f32 / 4095.0))
        .collect()
}

/// Normalize a raw density accumulator grid into `[0, 1]` using perceptual gamma compression.
///
/// # Arguments
///
/// - `&[u32]` - Raw hit counts per cell.
///
/// # Returns
///
/// - `Vec<f32>` - Normalized visual scope intensities in `[0, 1]`.
pub(crate) fn normalize_scope_grid(counts: &[u32]) -> Vec<f32> {
    let peak: u32 = counts.iter().copied().max().unwrap_or(0);
    if peak == 0 {
        return vec![0.0; counts.len()];
    }
    let denom: f32 = (peak as f32).ln_1p();
    counts
        .iter()
        .map(|&c: &u32| {
            if c == 0 {
                0.0
            } else {
                ((c as f32).ln_1p() / denom).clamp(0.0, 1.0)
            }
        })
        .collect()
}

/// Read quantile fractions from a 256-bin histogram.
///
/// # Arguments
///
/// - `&[u32; 256]` - 256-bin frequency histogram.
///
/// # Returns
///
/// - `[f32; 7]` - Normalized `[P01, P05, P25, P50, P75, P95, P99]` positions in `0..=1`.
pub(crate) fn histogram_percentiles(bins: &[u32; 256]) -> [f32; 7] {
    let total: u64 = bins.iter().map(|&c: &u32| u64::from(c)).sum();
    if total == 0 {
        return [0.0; 7];
    }
    let mut out: [f32; 7] = [0.0; 7];
    for (p_idx, &frac) in PERCENTILE_POINTS.iter().enumerate() {
        let target: u64 = ((total as f64 - 1.0) * frac).round().max(0.0) as u64;
        let mut acc: u64 = 0;
        for (bin, &count) in bins.iter().enumerate() {
            acc += u64::from(count);
            if acc > target {
                out[p_idx] = bin as f32 / 255.0;
                break;
            }
        }
    }
    out
}
