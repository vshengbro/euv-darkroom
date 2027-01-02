use super::*;

/// Creates an empty compact `u16` horizontal-stripe accumulator for `sh_pad == 128, vs == 128` scopes.
///
/// # Arguments
///
/// - `usize` - Horizontal scope width `sw`.
///
/// # Returns
///
/// - `Fast128Accum` - Zero-initialized compact accumulator.
pub(crate) fn new_fast128_accum(sw: usize) -> Fast128Accum {
    Fast128Accum {
        histograms: [[0; 256]; 4],
        grid: vec![[[0; 128]; 4]; sw],
        vec_raw: vec![0; 16_384],
        luma_samples: Vec::new(),
        visible_count: 0,
        below: [0; 3],
        above: [0; 3],
        shadows: 0,
        highlights: 0,
    }
}

/// Merges two compact `Fast128Accum` horizontal-stripe accumulators with auto-vectorizable `u16` lane sums.
///
/// # Arguments
///
/// - `Fast128Accum` - Left-hand accumulator.
/// - `Fast128Accum` - Right-hand accumulator to fold into the left-hand accumulator.
///
/// # Returns
///
/// - `Fast128Accum` - Combined accumulator.
pub(crate) fn merge_fast128_accum(mut acc: Fast128Accum, other: Fast128Accum) -> Fast128Accum {
    for ch in 0..4 {
        for bin in 0..256 {
            acc.histograms[ch][bin] += other.histograms[ch][bin];
        }
    }
    for (dst_col, src_col) in acc.grid.iter_mut().zip(other.grid.iter()) {
        for (dst_arr, src_arr) in dst_col.iter_mut().zip(src_col.iter()) {
            for (d, s) in dst_arr.iter_mut().zip(src_arr.iter()) {
                *d += *s;
            }
        }
    }
    for (dst, src) in acc.vec_raw.iter_mut().zip(other.vec_raw.iter()) {
        *dst += *src;
    }
    for ch in 0..3 {
        acc.below[ch] += other.below[ch];
        acc.above[ch] += other.above[ch];
    }
    acc.luma_samples.extend_from_slice(&other.luma_samples);
    acc.visible_count += other.visible_count;
    acc.shadows += other.shadows;
    acc.highlights += other.highlights;
    acc
}

/// Derive `mean_chroma` and `dominant_hue_deg` directly from the accumulated `vs x vs` vectorscope grid.
///
/// # Arguments
///
/// - `&[u32]` - Row-major `vs * vs` raw vectorscope density counts.
/// - `usize` - Vectorscope side length `vs`.
/// - `u64` - Total visible pixel count.
/// - `usize` - Neutral center X bin index.
/// - `usize` - Neutral center Y bin index.
///
/// # Returns
///
/// - `(f32, f32)` - `(mean_chroma, dominant_hue_deg)`.
pub(crate) fn chroma_and_hue_from_vectorscope(
    vec_raw: &[u32],
    vs: usize,
    visible_count: u64,
    mid_vx: usize,
    mid_vy: usize,
) -> (f32, f32) {
    if visible_count == 0 || vs < 2 {
        return (0.0, 0.0);
    }
    let inv_span: f64 = 1.0 / (vs - 1) as f64;
    let mid_x: f64 = mid_vx as f64;
    let mid_y: f64 = mid_vy as f64;
    let mut chroma_sum: f64 = 0.0;
    let mut hue_cos: f64 = 0.0;
    let mut hue_sin: f64 = 0.0;
    let min_mag2: f64 = 6.0 / (255.0 * 255.0);
    for vy in 0..vs {
        let cr: f64 = (mid_y - vy as f64) * inv_span;
        let row_off: usize = vy * vs;
        for vx in 0..vs {
            let cnt: u32 = vec_raw[row_off + vx];
            if cnt == 0 || (vx == mid_vx && vy == mid_vy) {
                continue;
            }
            let cb: f64 = (vx as f64 - mid_x) * inv_span;
            let mag2: f64 = cb * cb + cr * cr;
            let w: f64 = f64::from(cnt);
            chroma_sum += (mag2.sqrt() * 2.0).min(1.0) * w;
            if mag2 > min_mag2 {
                let u: f64 = 0.187_129 * cb + 2.042_89 * cr;
                let v: f64 = 2.042_89 * cb + 0.468_230 * cr;
                hue_cos += (2.0 * u - v) * 0.5 * w;
                hue_sin += -v * 0.866_025_4 * w;
            }
        }
    }
    let mean_chroma: f32 = (chroma_sum / visible_count as f64) as f32;
    let dominant_hue_deg: f32 = if hue_cos.hypot(hue_sin) > 1.0e-6 {
        hue_sin.atan2(hue_cos).to_degrees().rem_euclid(360.0) as f32
    } else {
        0.0
    };
    (mean_chroma, dominant_hue_deg)
}

/// Normalize and transpose one plane (`0 = wave`, `1 = R`, `2 = G`, `3 = B`) from an interleaved `u16` `[sx][plane][wy]` grid into row-major `[wy * sw + sx]` `[0, 1]` intensities.
///
/// # Arguments
///
/// - `&[[[u16; 128]; 4]]` - Interleaved column-major 16-bit raw hit counts of length `sw`.
/// - `usize` - Horizontal scope width `sw`.
/// - `usize` - Vertical scope height `sh` (`<= 128`).
/// - `usize` - Plane index (`0` waveform, `1` red, `2` green, `3` blue).
///
/// # Returns
///
/// - `Vec<f32>` - Row-major normalized scope intensities in `[0, 1]`.
pub(crate) fn normalize_interleaved_u16_128(
    counts: &[[[u16; 128]; 4]],
    sw: usize,
    sh: usize,
    plane_idx: usize,
) -> Vec<f32> {
    let mut peak: u16 = 0;
    for col_planes in counts.iter().take(sw) {
        let col: &[u16] = &col_planes[plane_idx][..sh];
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
    for (sx, col_planes) in counts.iter().take(sw).enumerate() {
        let col: &[u16] = &col_planes[plane_idx][..sh];
        for (wy, &c) in col.iter().enumerate() {
            if c != 0 {
                let cu: usize = c as usize;
                let lv: f32 = if cu < LOG1P_LUT_LEN {
                    log_lut[cu]
                } else {
                    (cu as f32).ln_1p()
                };
                out[wy * sw + sx] = (lv * inv_denom).clamp(0.0, 1.0);
            }
        }
    }
    out
}

/// Creates an empty thread-local scope accumulator sized for the vectorscope grid.
///
/// # Arguments
///
/// - `usize` - Power-of-two padded vectorscope cell count (`>= vs * vs`).
///
/// # Returns
///
/// - `ScopeAccum` - Zero-initialized accumulator.
pub(crate) fn new_scope_accum(vec_pad: usize) -> ScopeAccum {
    ScopeAccum {
        histograms: [[0; 256]; 4],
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

/// Merges two thread-local column-band scope accumulators together.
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
    for ch in 0..3 {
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

/// Build an 8 KB fixed-size linear-to-sRGB-byte and vertical-row-bin lookup array packing `sr` in the low byte and `y_lut[sr]` in the high byte.
///
/// # Arguments
///
/// - `&[u8; SRGB_LUT_LEN]` - Precomputed linear-to-sRGB 8-bit table.
/// - `&[u16; 256]` - Precomputed sRGB byte to scope vertical bin table (`0..sh`).
///
/// # Returns
///
/// - `[u16; SRGB_LUT_LEN]` - Combined fixed-size 4096-entry lookup array eliminating slice bounds checks and parade indirections.
pub(crate) fn build_srgb_wy_arr(
    srgb_lut: &[u8; SRGB_LUT_LEN],
    y_lut: &[u16; 256],
) -> [u16; SRGB_LUT_LEN] {
    let mut combined: [u16; SRGB_LUT_LEN] = [0; SRGB_LUT_LEN];
    for (dst, &sr) in combined.iter_mut().zip(srgb_lut.iter()) {
        let wy: u16 = y_lut[sr as usize];
        *dst = (wy << 8) | u16::from(sr);
    }
    combined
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

/// Normalize and transpose one plane (`0 = wave`, `1 = R`, `2 = G`, `3 = B`) from an interleaved column-major `[sx * 4 * sh_pad + plane * sh_pad + wy]` scope grid into row-major `[wy * sw + sx]` `[0, 1]` intensities.
///
/// # Arguments
///
/// - `&[u32]` - Interleaved column-major raw hit counts of length `sw * 4 * sh_pad`.
/// - `usize` - Horizontal scope width `sw`.
/// - `usize` - Vertical scope height `sh`.
/// - `usize` - Power-of-two padded vertical stride `sh_pad`.
/// - `usize` - Plane index (`0` waveform, `1` red, `2` green, `3` blue).
///
/// # Returns
///
/// - `Vec<f32>` - Row-major normalized scope intensities in `[0, 1]`.
pub(crate) fn normalize_interleaved_column_grid(
    counts: &[u32],
    sw: usize,
    sh: usize,
    sh_pad: usize,
    plane_idx: usize,
) -> Vec<f32> {
    let col_stride: usize = 4 * sh_pad;
    let plane_off: usize = plane_idx * sh_pad;
    let mut peak: u32 = 0;
    for sx in 0..sw {
        let start: usize = sx * col_stride + plane_off;
        let col: &[u32] = &counts[start..start + sh];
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
        let start: usize = sx * col_stride + plane_off;
        let col: &[u32] = &counts[start..start + sh];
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
