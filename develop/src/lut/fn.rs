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

/// Return the cached 4097-entry linear-to-sRGB fixed array pre-scaled by `32.0` for zero-bounds-check 33^3 LUT indexing.
///
/// # Returns
///
/// - `&'static [f32; SRGB_LUT_SEGMENTS + 1]` - Fixed-size pre-scaled linear-to-sRGB LUT array.
pub(crate) fn lin_to_srgb_32_arr() -> &'static [f32; SRGB_LUT_SEGMENTS + 1] {
    LIN_TO_SRGB_4K_32.get_or_init(|| {
        let mut arr: [f32; SRGB_LUT_SEGMENTS + 1] = [0.0; SRGB_LUT_SEGMENTS + 1];
        let inv: f32 = 1.0 / SRGB_LUT_SEGMENTS as f32;
        for (i, slot) in arr.iter_mut().enumerate() {
            *slot = ColorMath::linear_to_srgb(i as f32 * inv) * FAST_LUT_N33_LAST_F;
        }
        arr
    })
}

/// Evaluate zero-bounds-check branchless interpolation on a fixed 4097-entry `[0, 1]` LUT array.
///
/// # Arguments
///
/// - `f32` - Finite input channel value in `[0, 1]`.
/// - `&[f32; SRGB_LUT_SEGMENTS + 1]` - Fixed-size 4097-entry interpolation table.
///
/// # Returns
///
/// - `f32` - Linearly interpolated lookup result.
pub(crate) fn branchless_lut_4k_arr(v: f32, lut: &[f32; SRGB_LUT_SEGMENTS + 1]) -> f32 {
    let p: f32 = v * SRGB_LUT_SEGMENTS as f32;
    let i: usize = (p as usize).min(SRGB_LUT_SEGMENTS - 1);
    let lo: f32 = lut[i];
    lo + (lut[i + 1] - lo) * (p - i as f32)
}

/// Evaluate zero-bounds-check branchless tetrahedral interpolation on a compile-time-sized 33^3 aligned table with pre-scaled `[0, 32]` coordinates.
///
/// # Arguments
///
/// - `&[[f32; 4]; FAST_LUT_N33_LEN]` - Fixed-size 33^3 16-byte-aligned LUT array.
/// - `[f32; 3]` - Finite lattice coordinates already scaled into `[0.0, 32.0]`.
///
/// # Returns
///
/// - `[f32; 3]` - Tetrahedrally interpolated RGB triplet.
pub(crate) fn sample_tet_aligned_33_arr(
    table: &[[f32; 4]; FAST_LUT_N33_LEN],
    coord: [f32; 3],
) -> [f32; 3] {
    let rx: f32 = coord[0];
    let gx: f32 = coord[1];
    let bx: f32 = coord[2];
    let r0: usize = (rx as usize).min(FAST_LUT_N33_LAST);
    let g0: usize = (gx as usize).min(FAST_LUT_N33_LAST);
    let b0: usize = (bx as usize).min(FAST_LUT_N33_LAST);
    let fr: f32 = rx - r0 as f32;
    let fg: f32 = gx - g0 as f32;
    let fb: f32 = bx - b0 as f32;
    let dr: usize = usize::from(r0 < FAST_LUT_N33_LAST);
    let dg: usize = if g0 < FAST_LUT_N33_LAST {
        FAST_LUT_N33
    } else {
        0
    };
    let db: usize = if b0 < FAST_LUT_N33_LAST {
        FAST_LUT_N33_SQ
    } else {
        0
    };
    let rg: bool = fr >= fg;
    let gb: bool = fg >= fb;
    let rb: bool = fr >= fb;
    let s0: f32 = fr.max(fg).max(fb);
    let s2: f32 = fr.min(fg).min(fb);
    let s1: f32 = fr + fg + fb - s0 - s2;
    let w0: f32 = 1.0 - s0;
    let w1: f32 = s0 - s1;
    let w2: f32 = s1 - s2;
    let w3: f32 = s2;
    let max_step: usize = if rg && rb {
        dr
    } else if gb {
        dg
    } else {
        db
    };
    let min_step: usize = if !rg && !rb {
        dr
    } else if !gb {
        dg
    } else {
        db
    };
    let base: usize = b0 * FAST_LUT_N33_SQ + g0 * FAST_LUT_N33 + r0;
    let sum_step: usize = dr + dg + db;
    let c000: [f32; 4] = table[base];
    let v1: [f32; 4] = table[base + max_step];
    let v2: [f32; 4] = table[base + sum_step - min_step];
    let c111: [f32; 4] = table[base + sum_step];
    [
        c000[0] * w0 + v1[0] * w1 + v2[0] * w2 + c111[0] * w3,
        c000[1] * w0 + v1[1] * w1 + v2[1] * w2 + c111[1] * w3,
        c000[2] * w0 + v1[2] * w1 + v2[2] * w2 + c111[2] * w3,
    ]
}

/// Evaluate branchless linear-to-sRGB interpolation from the L1-resident 4097-entry LUT on a finite `[0, 1]` scalar.
///
/// # Arguments
///
/// - `f32` - Finite linear channel value in `[0, 1]`.
/// - `&[f32]` - Pre-fetched 4097-entry linear-to-sRGB LUT slice.
/// - `f32` - Maximum LUT index as float (`4096.0`).
/// - `usize` - Second-to-last LUT index (`4095`).
///
/// # Returns
///
/// - `f32` - Display sRGB value in `[0, 1]`.
pub(crate) fn branchless_lin_to_srgb_unit(v: f32, l2s: &[f32], max_f: f32, last_idx: usize) -> f32 {
    let p: f32 = v * max_f;
    let i: usize = (p as usize).min(last_idx);
    let lo: f32 = l2s[i];
    lo + (l2s[i + 1] - lo) * (p - i as f32)
}

/// Evaluate branchless sRGB-to-linear interpolation from the L1-resident 4097-entry LUT on a finite `[0, 1]` scalar.
///
/// # Arguments
///
/// - `f32` - Finite display sRGB value in `[0, 1]`.
/// - `&[f32]` - Pre-fetched 4097-entry sRGB-to-linear LUT slice.
/// - `f32` - Maximum LUT index as float (`4096.0`).
/// - `usize` - Second-to-last LUT index (`4095`).
///
/// # Returns
///
/// - `f32` - Linear channel value in `[0, 1]`.
pub(crate) fn branchless_srgb_to_lin_unit(s: f32, s2l: &[f32], max_f: f32, last_idx: usize) -> f32 {
    let p: f32 = s * max_f;
    let i: usize = (p as usize).min(last_idx);
    let lo: f32 = s2l[i];
    lo + (s2l[i + 1] - lo) * (p - i as f32)
}

/// Pack a 3D LUT table into 16-byte-aligned `[f32; 4]` entries pre-converted from display sRGB to linear light.
///
/// # Arguments
///
/// - `&[[f32; 3]]` - Source sRGB-output 3D LUT table.
/// - `&[f32]` - Pre-fetched 4097-entry sRGB-to-linear LUT slice.
///
/// # Returns
///
/// - `Vec<[f32; 4]>` - 16-byte-aligned linear-output LUT entries for branchless SIMD tetrahedral interpolation.
pub(crate) fn pack_lut_aligned_linear(table: &[[f32; 3]], s2l: &[f32]) -> Vec<[f32; 4]> {
    let mut packed: Vec<[f32; 4]> = Vec::with_capacity(table.len());
    for src in table {
        packed.push([
            fast_srgb_to_lin(src[0], s2l),
            fast_srgb_to_lin(src[1], s2l),
            fast_srgb_to_lin(src[2], s2l),
            0.0,
        ]);
    }
    packed
}

/// Pack a 3D LUT table into 16-byte-aligned `[f32; 4]` entries preserving original sRGB node values.
///
/// # Arguments
///
/// - `&[[f32; 3]]` - Source 3D LUT table.
///
/// # Returns
///
/// - `Vec<[f32; 4]>` - 16-byte-aligned LUT entries for branchless SIMD tetrahedral interpolation.
pub(crate) fn pack_lut_aligned_srgb(table: &[[f32; 3]]) -> Vec<[f32; 4]> {
    let mut packed: Vec<[f32; 4]> = Vec::with_capacity(table.len());
    for src in table {
        packed.push([
            sanitize_finite(src[0]),
            sanitize_finite(src[1]),
            sanitize_finite(src[2]),
            0.0,
        ]);
    }
    packed
}

/// Sample a compile-time-sized 16-byte-aligned 33^3 3D LUT using branchless tetrahedral interpolation.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Flat 33^3 16-byte-aligned table ordered red fastest, green, blue slowest.
/// - `[f32; 3]` - Finite normalized coordinates in `[0, 1]`.
///
/// # Returns
///
/// - `[f32; 3]` - Tetrahedrally interpolated RGB triplet.
pub(crate) fn sample_tet_aligned_33(table: &[[f32; 4]], norm: [f32; 3]) -> [f32; 3] {
    let rx: f32 = norm[0] * FAST_LUT_N33_LAST_F;
    let gx: f32 = norm[1] * FAST_LUT_N33_LAST_F;
    let bx: f32 = norm[2] * FAST_LUT_N33_LAST_F;
    let r0: usize = (rx as usize).min(FAST_LUT_N33_LAST);
    let g0: usize = (gx as usize).min(FAST_LUT_N33_LAST);
    let b0: usize = (bx as usize).min(FAST_LUT_N33_LAST);
    let fr: f32 = rx - r0 as f32;
    let fg: f32 = gx - g0 as f32;
    let fb: f32 = bx - b0 as f32;
    let dr: usize = usize::from(r0 < FAST_LUT_N33_LAST);
    let dg: usize = if g0 < FAST_LUT_N33_LAST {
        FAST_LUT_N33
    } else {
        0
    };
    let db: usize = if b0 < FAST_LUT_N33_LAST {
        FAST_LUT_N33_SQ
    } else {
        0
    };
    let rg: bool = fr >= fg;
    let gb: bool = fg >= fb;
    let rb: bool = fr >= fb;
    let s0: f32 = fr.max(fg).max(fb);
    let s2: f32 = fr.min(fg).min(fb);
    let s1: f32 = fr + fg + fb - s0 - s2;
    let w0: f32 = 1.0 - s0;
    let w1: f32 = s0 - s1;
    let w2: f32 = s1 - s2;
    let w3: f32 = s2;
    let max_step: usize = if rg && rb {
        dr
    } else if gb {
        dg
    } else {
        db
    };
    let min_step: usize = if !rg && !rb {
        dr
    } else if !gb {
        dg
    } else {
        db
    };
    let base: usize = b0 * FAST_LUT_N33_SQ + g0 * FAST_LUT_N33 + r0;
    let sum_step: usize = dr + dg + db;
    let c000: [f32; 4] = table[base];
    let v1: [f32; 4] = table[base + max_step];
    let v2: [f32; 4] = table[base + sum_step - min_step];
    let c111: [f32; 4] = table[base + sum_step];
    [
        c000[0] * w0 + v1[0] * w1 + v2[0] * w2 + c111[0] * w3,
        c000[1] * w0 + v1[1] * w1 + v2[1] * w2 + c111[1] * w3,
        c000[2] * w0 + v1[2] * w1 + v2[2] * w2 + c111[2] * w3,
    ]
}

/// Sample an arbitrarily sized 16-byte-aligned `N^3` 3D LUT using branchless tetrahedral interpolation.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Flat `N^3` 16-byte-aligned table ordered red fastest, green, blue slowest.
/// - `usize` - Lattice edge dimension `N >= 2`.
/// - `[f32; 3]` - Finite normalized coordinates in `[0, 1]`.
///
/// # Returns
///
/// - `[f32; 3]` - Tetrahedrally interpolated RGB triplet.
pub(crate) fn sample_tet_aligned_n(table: &[[f32; 4]], n: usize, norm: [f32; 3]) -> [f32; 3] {
    let n_m1: usize = n - 1;
    let last: f32 = n_m1 as f32;
    let n2: usize = n * n;
    let rx: f32 = norm[0] * last;
    let gx: f32 = norm[1] * last;
    let bx: f32 = norm[2] * last;
    let r0: usize = (rx as usize).min(n_m1);
    let g0: usize = (gx as usize).min(n_m1);
    let b0: usize = (bx as usize).min(n_m1);
    let fr: f32 = rx - r0 as f32;
    let fg: f32 = gx - g0 as f32;
    let fb: f32 = bx - b0 as f32;
    let dr: usize = usize::from(r0 < n_m1);
    let dg: usize = if g0 < n_m1 { n } else { 0 };
    let db: usize = if b0 < n_m1 { n2 } else { 0 };
    let rg: bool = fr >= fg;
    let gb: bool = fg >= fb;
    let rb: bool = fr >= fb;
    let s0: f32 = fr.max(fg).max(fb);
    let s2: f32 = fr.min(fg).min(fb);
    let s1: f32 = fr + fg + fb - s0 - s2;
    let w0: f32 = 1.0 - s0;
    let w1: f32 = s0 - s1;
    let w2: f32 = s1 - s2;
    let w3: f32 = s2;
    let max_step: usize = if rg && rb {
        dr
    } else if gb {
        dg
    } else {
        db
    };
    let min_step: usize = if !rg && !rb {
        dr
    } else if !gb {
        dg
    } else {
        db
    };
    let base: usize = b0 * n2 + g0 * n + r0;
    let sum_step: usize = dr + dg + db;
    let c000: [f32; 4] = table[base];
    let v1: [f32; 4] = table[base + max_step];
    let v2: [f32; 4] = table[base + sum_step - min_step];
    let c111: [f32; 4] = table[base + sum_step];
    [
        c000[0] * w0 + v1[0] * w1 + v2[0] * w2 + c111[0] * w3,
        c000[1] * w0 + v1[1] * w1 + v2[1] * w2 + c111[1] * w3,
        c000[2] * w0 + v1[2] * w1 + v2[2] * w2 + c111[2] * w3,
    ]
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
    let n_m1: usize = n - 1;
    let last: f32 = n_m1 as f32;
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
    let r0: usize = (rx as usize).min(n_m1);
    let g0: usize = (gx as usize).min(n_m1);
    let b0: usize = (bx as usize).min(n_m1);
    let fr: f32 = rx - r0 as f32;
    let fg: f32 = gx - g0 as f32;
    let fb: f32 = bx - b0 as f32;
    let dr: usize = usize::from(r0 < n_m1);
    let dg: usize = if g0 < n_m1 { n } else { 0 };
    let db: usize = if b0 < n_m1 { n2 } else { 0 };
    let rg: bool = fr >= fg;
    let gb: bool = fg >= fb;
    let rb: bool = fr >= fb;
    let s0: f32 = fr.max(fg).max(fb);
    let s2: f32 = fr.min(fg).min(fb);
    let s1: f32 = fr + fg + fb - s0 - s2;
    let w0: f32 = 1.0 - s0;
    let w1: f32 = s0 - s1;
    let w2: f32 = s1 - s2;
    let w3: f32 = s2;
    let max_step: usize = if rg && rb {
        dr
    } else if gb {
        dg
    } else {
        db
    };
    let min_step: usize = if !rg && !rb {
        dr
    } else if !gb {
        dg
    } else {
        db
    };
    let base: usize = b0 * n2 + g0 * n + r0;
    let sum_step: usize = dr + dg + db;
    let c000: [f32; 3] = table[base];
    let v1: [f32; 3] = table[base + max_step];
    let v2: [f32; 3] = table[base + sum_step - min_step];
    let c111: [f32; 3] = table[base + sum_step];
    [
        c000[0] * w0 + v1[0] * w1 + v2[0] * w2 + c111[0] * w3,
        c000[1] * w0 + v1[1] * w1 + v2[1] * w2 + c111[1] * w3,
        c000[2] * w0 + v1[2] * w1 + v2[2] * w2 + c111[2] * w3,
    ]
}

/// Sanitize a human title string for safe single-line quoted Adobe `.cube` `TITLE` headers.
///
/// # Arguments
///
/// - `&str` - Raw requested title string.
///
/// # Returns
///
/// - `String` - Single-line sanitized title with double quotes removed and control/whitespace collapsed.
pub(crate) fn sanitize_cube_title(title: &str) -> String {
    let mut cleaned: String = String::with_capacity(title.len());
    let mut prev_space: bool = true;
    for ch in title.chars() {
        if ch == '"' {
            continue;
        }
        if ch.is_control() || ch.is_whitespace() {
            if !prev_space {
                cleaned.push(' ');
                prev_space = true;
            }
        } else {
            cleaned.push(ch);
            prev_space = false;
        }
    }
    if cleaned.ends_with(' ') {
        cleaned.pop();
    }
    cleaned
}

/// Construct a validated unit-domain 3D [`CubeLut`] from a pre-baked lattice table.
///
/// # Arguments
///
/// - `usize` - Lattice edge dimension `N` (`2..=65`).
/// - `Vec<[f32; 3]>` - Flat `N^3` sRGB output table ordered red fastest, green, blue slowest.
///
/// # Returns
///
/// - `Result<CubeLut, String>` - Validated 3D lookup table or dimension error.
pub(crate) fn build_baked_3d_lut(size: usize, table: Vec<[f32; 3]>) -> Result<CubeLut, String> {
    if !(MIN_LUT_SIZE..=MAX_LUT_SIZE).contains(&size) || table.len() != size * size * size {
        return Err(ERROR_INVALID_CUBE.to_owned());
    }
    Ok(CubeLut {
        title: String::new(),
        size,
        is_1d: false,
        domain_min: [0.0; 3],
        domain_max: [1.0; 3],
        table,
        shaper_1d: Vec::new(),
    })
}

/// Serialize a 1D, 3D, shaper+3D, or HDR-domain [`CubeLut`] into standard Adobe/DaVinci `.cube` text.
///
/// # Arguments
///
/// - `&CubeLut` - Lookup table to export.
/// - `&str` - Human title written into the sanitized `TITLE` header.
///
/// # Returns
///
/// - `String` - Valid `.cube` file text guaranteed to round-trip through [`CubeLut::parse_cube`].
pub(crate) fn format_cube_lut(lut: &CubeLut, title: &str) -> String {
    let shaper: &[[f32; 3]] = lut.get_shaper_1d();
    let table: &[[f32; 3]] = lut.get_table();
    let total_rows: usize = shaper.len() + table.len();
    let mut out: String = String::with_capacity(total_rows * 30 + 160);
    let clean_title: String = sanitize_cube_title(title);
    if !clean_title.is_empty() {
        let _ok: bool = writeln!(out, "{CUBE_KEY_TITLE} \"{clean_title}\"").is_ok();
    }
    let dmin: [f32; 3] = lut.get_domain_min();
    let dmax: [f32; 3] = lut.get_domain_max();
    let mut min_out: [f32; 3] = [0.0; 3];
    let mut max_out: [f32; 3] = [1.0; 3];
    for c in 0..3 {
        let lo: f32 = sanitize_finite(dmin[c]);
        let hi_raw: f32 = sanitize_finite(dmax[c]);
        min_out[c] = lo;
        max_out[c] = if hi_raw > lo { hi_raw } else { lo + 1.0 };
    }
    let _ok_min: bool = writeln!(
        out,
        "{CUBE_KEY_MIN} {:.6} {:.6} {:.6}",
        min_out[0], min_out[1], min_out[2]
    )
    .is_ok();
    let _ok_max: bool = writeln!(
        out,
        "{CUBE_KEY_MAX} {:.6} {:.6} {:.6}",
        max_out[0], max_out[1], max_out[2]
    )
    .is_ok();
    if lut.get_is_1d() {
        let _ok_sz: bool = writeln!(out, "{CUBE_KEY_1D_SIZE} {}", lut.get_size()).is_ok();
    } else {
        if shaper.len() >= MIN_LUT_SIZE {
            let _ok_sh: bool = writeln!(out, "{CUBE_KEY_1D_SIZE} {}", shaper.len()).is_ok();
        }
        let _ok_sz: bool = writeln!(out, "{CUBE_KEY_SIZE} {}", lut.get_size()).is_ok();
        if shaper.len() >= MIN_LUT_SIZE {
            for entry in shaper {
                let _ok_r: bool = writeln!(
                    out,
                    "{:.6} {:.6} {:.6}",
                    sanitize_finite(entry[0]),
                    sanitize_finite(entry[1]),
                    sanitize_finite(entry[2])
                )
                .is_ok();
            }
        }
    }
    for entry in table {
        let _ok_r: bool = writeln!(
            out,
            "{:.6} {:.6} {:.6}",
            sanitize_finite(entry[0]),
            sanitize_finite(entry[1]),
            sanitize_finite(entry[2])
        )
        .is_ok();
    }
    out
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
