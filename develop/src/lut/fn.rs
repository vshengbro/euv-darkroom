use super::*;

/// Return the cached 4097-entry linear-to-sRGB interpolation table.
///
/// # Returns
///
/// - `&'static [f32]` - Monotonic linear-to-sRGB LUT slice.
pub(crate) fn lin_to_srgb_lut() -> &'static [f32] {
    LIN_TO_SRGB_4K
        .get_or_init(|| {
            let mut lut: Vec<f32> = Vec::with_capacity(SRGB_LUT_SEGMENTS + 1);
            let inv: f32 = 1.0 / SRGB_LUT_SEGMENTS as f32;
            for i in 0..=SRGB_LUT_SEGMENTS {
                lut.push(ColorMath::linear_to_srgb(i as f32 * inv));
            }
            lut
        })
        .as_slice()
}

/// Return the cached 4097-entry sRGB-to-linear interpolation table.
///
/// # Returns
///
/// - `&'static [f32]` - Monotonic sRGB-to-linear LUT slice.
pub(crate) fn srgb_to_lin_lut() -> &'static [f32] {
    SRGB_TO_LIN_4K
        .get_or_init(|| {
            let mut lut: Vec<f32> = Vec::with_capacity(SRGB_LUT_SEGMENTS + 1);
            let inv: f32 = 1.0 / SRGB_LUT_SEGMENTS as f32;
            for i in 0..=SRGB_LUT_SEGMENTS {
                lut.push(ColorMath::srgb_to_linear(i as f32 * inv));
            }
            lut
        })
        .as_slice()
}

/// Fast interpolated linear-to-sRGB transfer using the L1-resident 4097-entry LUT.
///
/// # Arguments
///
/// - `f32` - Linear channel value.
/// - `&[f32]` - Pre-fetched `lin_to_srgb_lut()` slice.
///
/// # Returns
///
/// - `f32` - Display sRGB value in `[0, 1]`.
pub(crate) fn fast_lin_to_srgb(v: f32, lut: &[f32]) -> f32 {
    if !v.is_finite() || v <= 0.0 {
        return 0.0;
    }
    if v >= 1.0 {
        return 1.0;
    }
    if v <= SRGB_LINEAR_CUTOFF {
        return v * SRGB_ENCODE_SCALE;
    }
    let pos: f32 = v * SRGB_LUT_SEGMENTS as f32;
    let idx: usize = (pos as usize).min(SRGB_LUT_SEGMENTS - 1);
    let frac: f32 = pos - idx as f32;
    let lo: f32 = lut[idx];
    lo + (lut[idx + 1] - lo) * frac
}

/// Fast interpolated sRGB-to-linear transfer using the L1-resident 4097-entry LUT.
///
/// # Arguments
///
/// - `f32` - Display sRGB value.
/// - `&[f32]` - Pre-fetched `srgb_to_lin_lut()` slice.
///
/// # Returns
///
/// - `f32` - Linear channel value in `[0, 1]`.
pub(crate) fn fast_srgb_to_lin(s: f32, lut: &[f32]) -> f32 {
    if !s.is_finite() || s <= 0.0 {
        return 0.0;
    }
    if s >= 1.0 {
        return 1.0;
    }
    if s <= 0.04045 {
        return s * (1.0 / SRGB_ENCODE_SCALE);
    }
    let pos: f32 = s * SRGB_LUT_SEGMENTS as f32;
    let idx: usize = (pos as usize).min(SRGB_LUT_SEGMENTS - 1);
    let frac: f32 = pos - idx as f32;
    let lo: f32 = lut[idx];
    lo + (lut[idx + 1] - lo) * frac
}

/// Normalize one channel value against `[dmin, dmax]` while sanitizing `NaN` and `±Inf` into `[0, 1]`.
///
/// # Arguments
///
/// - `f32` - Raw input channel value.
/// - `f32` - Domain minimum for this channel.
/// - `f32` - Precomputed `1.0 / (dmax - dmin)`.
///
/// # Returns
///
/// - `f32` - Strictly finite normalized coordinate in `[0, 1]`.
pub(crate) fn sanitize_lut_coord(v: f32, dmin: f32, inv_span: f32) -> f32 {
    if !v.is_finite() {
        return if v == f32::INFINITY { 1.0 } else { 0.0 };
    }
    ((v - dmin) * inv_span).clamp(0.0, 1.0)
}

/// Sample a 1D per-channel lookup table using linear interpolation on `[0, 1]` coordinates.
///
/// # Arguments
///
/// - `&[[f32; 3]]` - 1D RGB table of length `>= 2`.
/// - `[f32; 3]` - Normalized RGB triplet in `[0, 1]`.
///
/// # Returns
///
/// - `[f32; 3]` - Linearly interpolated RGB output.
pub(crate) fn sample_1d_table(table: &[[f32; 3]], norm: [f32; 3]) -> [f32; 3] {
    let last_idx: usize = table.len() - 1;
    let last_f: f32 = last_idx as f32;
    let mut out: [f32; 3] = [0.0; 3];
    for c in 0..3 {
        let clamped: f32 = if norm[c].is_finite() {
            norm[c].clamp(0.0, 1.0)
        } else {
            0.0
        };
        let pos: f32 = clamped * last_f;
        let i0: usize = (pos as usize).min(last_idx);
        let i1: usize = (i0 + 1).min(last_idx);
        let f: f32 = pos - i0 as f32;
        let v0: f32 = table[i0][c];
        out[c] = v0 + (table[i1][c] - v0) * f;
    }
    out
}

/// Sample a 3D LUT lattice using branchless-indexed cinema tetrahedral interpolation on normalized `[0, 1]` coordinates.
///
/// # Arguments
///
/// - `&[[f32; 3]]` - Flattened `N x N x N` table ordered red fastest, green, blue slowest.
/// - `usize` - Lattice edge dimension `N`.
/// - `[f32; 3]` - Normalized RGB coordinates in `[0, 1]`.
///
/// # Returns
///
/// - `[f32; 3]` - Tetrahedrally interpolated RGB output.
pub(crate) fn sample_tetrahedral_norm(table: &[[f32; 3]], n: usize, norm: [f32; 3]) -> [f32; 3] {
    let last: f32 = (n - 1) as f32;
    let n2: usize = n * n;
    let rx: f32 = if norm[0].is_finite() {
        norm[0].clamp(0.0, 1.0) * last
    } else {
        0.0
    };
    let gx: f32 = if norm[1].is_finite() {
        norm[1].clamp(0.0, 1.0) * last
    } else {
        0.0
    };
    let bx: f32 = if norm[2].is_finite() {
        norm[2].clamp(0.0, 1.0) * last
    } else {
        0.0
    };
    let r0: usize = (rx as usize).min(n - 1);
    let g0: usize = (gx as usize).min(n - 1);
    let b0: usize = (bx as usize).min(n - 1);
    let r1: usize = (r0 + 1).min(n - 1);
    let g1: usize = (g0 + 1).min(n - 1);
    let b1: usize = (b0 + 1).min(n - 1);
    let fr: f32 = rx - r0 as f32;
    let fg: f32 = gx - g0 as f32;
    let fb: f32 = bx - b0 as f32;
    let b0_off: usize = b0 * n2;
    let b1_off: usize = b1 * n2;
    let g0_off: usize = g0 * n;
    let g1_off: usize = g1 * n;
    let c000: [f32; 3] = table[b0_off + g0_off + r0];
    let c111: [f32; 3] = table[b1_off + g1_off + r1];
    let (v1, v2, w1, w2, w3): ([f32; 3], [f32; 3], f32, f32, f32) = if fr >= fg {
        if fg >= fb {
            (
                table[b0_off + g0_off + r1],
                table[b0_off + g1_off + r1],
                fr - fg,
                fg - fb,
                fb,
            )
        } else if fr >= fb {
            (
                table[b0_off + g0_off + r1],
                table[b1_off + g0_off + r1],
                fr - fb,
                fb - fg,
                fg,
            )
        } else {
            (
                table[b1_off + g0_off + r0],
                table[b1_off + g0_off + r1],
                fb - fr,
                fr - fg,
                fg,
            )
        }
    } else if fb > fg {
        (
            table[b1_off + g0_off + r0],
            table[b1_off + g1_off + r0],
            fb - fg,
            fg - fr,
            fr,
        )
    } else if fb > fr {
        (
            table[b0_off + g1_off + r0],
            table[b1_off + g1_off + r0],
            fg - fb,
            fb - fr,
            fr,
        )
    } else {
        (
            table[b0_off + g1_off + r0],
            table[b0_off + g1_off + r1],
            fg - fr,
            fr - fb,
            fb,
        )
    };
    let w0: f32 = 1.0 - (w1 + w2 + w3);
    [
        c000[0] * w0 + v1[0] * w1 + v2[0] * w2 + c111[0] * w3,
        c000[1] * w0 + v1[1] * w1 + v2[1] * w2 + c111[1] * w3,
        c000[2] * w0 + v1[2] * w1 + v2[2] * w2 + c111[2] * w3,
    ]
}

/// Evaluate a [`CubeLut`] (optional 1D shaper plus 1D or 3D table) on one RGB triplet in the LUT's domain.
///
/// # Arguments
///
/// - `&CubeLut` - Parsed lookup table.
/// - `[f32; 3]` - Input RGB triplet in the LUT's input domain.
///
/// # Returns
///
/// - `[f32; 3]` - Evaluated RGB output triplet.
pub(crate) fn evaluate_lut_pixel(lut: &CubeLut, rgb: [f32; 3]) -> [f32; 3] {
    let dmin: [f32; 3] = lut.get_domain_min();
    let dmax: [f32; 3] = lut.get_domain_max();
    let mut norm: [f32; 3] = [
        sanitize_lut_coord(rgb[0], dmin[0], 1.0 / (dmax[0] - dmin[0]).max(1.0e-6)),
        sanitize_lut_coord(rgb[1], dmin[1], 1.0 / (dmax[1] - dmin[1]).max(1.0e-6)),
        sanitize_lut_coord(rgb[2], dmin[2], 1.0 / (dmax[2] - dmin[2]).max(1.0e-6)),
    ];
    let shaper: &[[f32; 3]] = lut.get_shaper_1d();
    if shaper.len() >= MIN_LUT_SIZE {
        norm = sample_1d_table(shaper, norm);
    }
    if lut.get_is_1d() {
        sample_1d_table(lut.get_table(), norm)
    } else {
        sample_tetrahedral_norm(lut.get_table(), lut.get_size(), norm)
    }
}

/// Parse three whitespace-separated finite floats from a LUT data line.
///
/// # Arguments
///
/// - `&str` - Whitespace-delimited float triple.
///
/// # Returns
///
/// - `Result<[f32; 3], String>` - Parsed finite triple or parse error.
pub(crate) fn parse_triple(text: &str) -> Result<[f32; 3], String> {
    let mut iter: SplitWhitespace<'_> = text.split_whitespace();
    let mut out: [f32; 3] = [0.0; 3];
    for slot in &mut out {
        let token: &str = iter.next().ok_or_else(|| ERROR_INVALID_CUBE.to_owned())?;
        let val: f32 = token
            .parse::<f32>()
            .map_err(|_| ERROR_INVALID_CUBE.to_owned())?;
        if !val.is_finite() {
            return Err(ERROR_INVALID_CUBE.to_owned());
        }
        *slot = val;
    }
    if iter.next().is_some() {
        return Err(ERROR_INVALID_CUBE.to_owned());
    }
    Ok(out)
}
