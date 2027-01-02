use super::*;

/// Creates an empty thread-local scope accumulator sized for power-of-two padded grids.
///
/// # Arguments
///
/// - `usize` - Horizontal scope width.
/// - `usize` - Power-of-two padded vertical scope stride (`>= sh`).
/// - `usize` - Power-of-two padded vectorscope cell count (`>= vs * vs`).
///
/// # Returns
///
/// - `ScopeAccum` - Zero-initialized accumulator.
pub(crate) fn new_scope_accum(sw: usize, sh_pad: usize, vec_pad: usize) -> ScopeAccum {
    let grid_len: usize = sw * sh_pad;
    ScopeAccum {
        histograms: [[0; 256]; 4],
        wave_raw: vec![0; grid_len],
        parade_raw: [vec![0; grid_len], vec![0; grid_len], vec![0; grid_len]],
        vec_raw: vec![0; vec_pad],
        luma_samples: Vec::new(),
        visible_count: 0,
        chroma_sum_u64: 0,
        hue_cos_i: 0,
        hue_sin_i: 0,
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
    acc.chroma_sum_u64 += other.chroma_sum_u64;
    acc.hue_cos_i += other.hue_cos_i;
    acc.hue_sin_i += other.hue_sin_i;
    acc.shadows += other.shadows;
    acc.highlights += other.highlights;
    acc
}

/// Return the cached 4096-entry linear-to-sRGB 8-bit lookup table.
///
/// # Returns
///
/// - `&'static [u8; SRGB_LUT_LEN]` - Precomputed display sRGB byte values covering `[0.0, 1.0]`.
pub(crate) fn srgb_u8_lut() -> &'static [u8; SRGB_LUT_LEN] {
    SRGB_U8_LUT.get_or_init(|| {
        let mut table: [u8; SRGB_LUT_LEN] = [0; SRGB_LUT_LEN];
        for (i, slot) in table.iter_mut().enumerate() {
            let srgb: f32 = ColorMath::linear_to_srgb(i as f32 / (SRGB_LUT_LEN - 1) as f32);
            *slot = (srgb * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
        }
        table
    })
}

/// Return the cached 4097-entry fixed-point `u16` chrominance lookup table.
///
/// # Returns
///
/// - `&'static [u16; CHROMA_LUT_LEN]` - Normalized chroma magnitude scaled to `0..=65535`.
pub(crate) fn chroma_u16_lut() -> &'static [u16; CHROMA_LUT_LEN] {
    CHROMA_U16_LUT.get_or_init(|| {
        let mut table: [u16; CHROMA_LUT_LEN] = [0; CHROMA_LUT_LEN];
        for (i, slot) in table.iter_mut().enumerate() {
            let mag2: f32 = (i * 8) as f32;
            let norm: f32 = ((mag2.sqrt() / 255.0) * 2.0).min(1.0);
            *slot = (norm * 65_535.0 + 0.5).clamp(0.0, 65_535.0) as u16;
        }
        table
    })
}

/// Return the cached 256-entry sRGB-byte to Ansel Adams zone lookup table.
///
/// # Returns
///
/// - `&'static [u8; 256]` - Zone indices in `0..=10`.
pub(crate) fn zone_lut() -> &'static [u8; 256] {
    ZONE_LUT.get_or_init(|| {
        let mut table: [u8; 256] = [0; 256];
        for (i, slot) in table.iter_mut().enumerate() {
            let sy: f32 = i as f32 / 255.0;
            *slot = ((sy * 10.0 + 0.5) as usize).min(10) as u8;
        }
        table
    })
}

/// Return the cached 4096-entry `ln_1p` lookup table for scope density normalization.
///
/// # Returns
///
/// - `&'static [f32; LOG1P_LUT_LEN]` - Precomputed `ln(1 + c)` values.
pub(crate) fn log1p_lut() -> &'static [f32; LOG1P_LUT_LEN] {
    LOG1P_LUT.get_or_init(|| {
        let mut table: [f32; LOG1P_LUT_LEN] = [0.0; LOG1P_LUT_LEN];
        for (i, slot) in table.iter_mut().enumerate() {
            *slot = (i as f32).ln_1p();
        }
        table
    })
}

/// Normalize a raw row-major density accumulator grid into `[0, 1]` using cached log LUT compression.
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
    let inv_denom: f32 = 1.0 / (peak as f32).ln_1p();
    let log_lut: &[f32; LOG1P_LUT_LEN] = log1p_lut();
    counts
        .iter()
        .map(|&c: &u32| {
            if c == 0 {
                0.0
            } else if (c as usize) < LOG1P_LUT_LEN {
                (log_lut[c as usize] * inv_denom).clamp(0.0, 1.0)
            } else {
                ((c as f32).ln_1p() * inv_denom).clamp(0.0, 1.0)
            }
        })
        .collect()
}

/// Normalize and transpose a column-major `[sx * sh_pad + wy]` scope grid into row-major `[wy * sw + sx]` `[0, 1]` intensities.
///
/// # Arguments
///
/// - `&[u32]` - Column-major raw hit counts of length `sw * sh_pad`.
/// - `usize` - Horizontal scope width `sw`.
/// - `usize` - Vertical scope height `sh`.
/// - `usize` - Power-of-two padded column stride `sh_pad`.
///
/// # Returns
///
/// - `Vec<f32>` - Row-major normalized scope intensities in `[0, 1]`.
pub(crate) fn normalize_column_major_grid(
    counts: &[u32],
    sw: usize,
    sh: usize,
    sh_pad: usize,
) -> Vec<f32> {
    let mut peak: u32 = 0;
    for sx in 0..sw {
        let col: &[u32] = &counts[sx * sh_pad..sx * sh_pad + sh];
        for &c in col {
            if c > peak {
                peak = c;
            }
        }
    }
    let mut out: Vec<f32> = vec![0.0; sw * sh];
    if peak == 0 {
        return out;
    }
    let inv_denom: f32 = 1.0 / (peak as f32).ln_1p();
    let log_lut: &[f32; LOG1P_LUT_LEN] = log1p_lut();
    for sx in 0..sw {
        let col: &[u32] = &counts[sx * sh_pad..sx * sh_pad + sh];
        for (wy, &c) in col.iter().enumerate() {
            if c != 0 {
                let lv: f32 = if (c as usize) < LOG1P_LUT_LEN {
                    log_lut[c as usize]
                } else {
                    (c as f32).ln_1p()
                };
                out[wy * sw + sx] = (lv * inv_denom).clamp(0.0, 1.0);
            }
        }
    }
    out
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
