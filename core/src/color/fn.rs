use super::*;

/// Multiply a 3x3 color matrix by a 3-component vector.
///
/// # Arguments
///
/// - `[[f32; 3]; 3]` - Row-major 3x3 transformation matrix.
/// - `[f32; 3]` - Input 3-channel color.
///
/// # Returns
///
/// - `[f32; 3]` - Transformed 3-channel color.
pub(crate) fn mat3_mul(matrix: [[f32; 3]; 3], rgb: [f32; 3]) -> [f32; 3] {
    [
        matrix[0][0] * rgb[0] + matrix[0][1] * rgb[1] + matrix[0][2] * rgb[2],
        matrix[1][0] * rgb[0] + matrix[1][1] * rgb[1] + matrix[1][2] * rgb[2],
        matrix[2][0] * rgb[0] + matrix[2][1] * rgb[1] + matrix[2][2] * rgb[2],
    ]
}

/// Evaluate the CIE Lab nonlinear cube-root transfer function.
///
/// # Arguments
///
/// - `f32` - Normalized tristimulus ratio.
///
/// # Returns
///
/// - `f32` - Nonlinear Lab transfer output.
pub(crate) fn lab_f(value: f32) -> f32 {
    if value > 0.008_856 {
        value.cbrt()
    } else {
        7.787 * value + 16.0 / 116.0
    }
}

/// Evaluate the inverse CIE Lab transfer function.
///
/// # Arguments
///
/// - `f32` - Nonlinear Lab intermediate value.
///
/// # Returns
///
/// - `f32` - Linear tristimulus ratio.
pub(crate) fn lab_f_inv(value: f32) -> f32 {
    let cube: f32 = value * value * value;
    if cube > 0.008_856 {
        cube
    } else {
        (value - 16.0 / 116.0) / 7.787
    }
}

/// Multiply two 3x3 row-major matrices.
///
/// # Arguments
///
/// - `[[f32; 3]; 3]` - Left 3x3 matrix.
/// - `[[f32; 3]; 3]` - Right 3x3 matrix.
///
/// # Returns
///
/// - `[[f32; 3]; 3]` - Product matrix.
pub(crate) fn mat3_mul_mat3(lhs: [[f32; 3]; 3], rhs: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let mut out: [[f32; 3]; 3] = [[0.0; 3]; 3];
    for r in 0..3 {
        for c in 0..3 {
            out[r][c] = lhs[r][0] * rhs[0][c] + lhs[r][1] * rhs[1][c] + lhs[r][2] * rhs[2][c];
        }
    }
    out
}

/// Encode a linear value using a cinema or broadcast transfer curve.
///
/// # Arguments
///
/// - `TransferFunction` - Target transfer function.
/// - `f32` - Linear scene or display light value.
///
/// # Returns
///
/// - `f32` - Transfer-encoded value.
pub(crate) fn transfer_from_linear(tf: TransferFunction, value: f32) -> f32 {
    let v: f64 = f64::from(value);
    let out: f64 = match tf {
        TransferFunction::Srgb => return ColorMath::linear_to_srgb(value),
        TransferFunction::SrgbExtended => return ColorMath::linear_to_srgb_extended(value),
        TransferFunction::PqSt2084 => {
            let y: f64 = v.clamp(0.0, 1.0);
            let ym1: f64 = y.powf(PQ_M1);
            ((PQ_C1 + PQ_C2 * ym1) / (1.0 + PQ_C3 * ym1)).powf(PQ_M2)
        }
        TransferFunction::Hlg => {
            let e: f64 = v.clamp(0.0, 1.0);
            if e <= 1.0 / 12.0 {
                (3.0 * e).sqrt()
            } else {
                HLG_A * (12.0 * e - HLG_B).ln() + HLG_C
            }
        }
        TransferFunction::AdobeRgb22 => v.max(0.0).powf(1.0 / ADOBE_GAMMA),
        TransferFunction::Rec709 => {
            let e: f64 = v.max(0.0);
            if e < REC709_BETA {
                4.5 * e
            } else {
                REC709_ALPHA * e.powf(0.45) - (REC709_ALPHA - 1.0)
            }
        }
        TransferFunction::AcesCct => {
            if v <= ACESCCT_CUT_LIN {
                ACESCCT_SLOPE * v + ACESCCT_OFFSET
            } else {
                (v.log2() + 9.72) / 17.52
            }
        }
        TransferFunction::SonySLog3 => {
            if v >= 0.011_25 {
                (420.0 + ((v + 0.01) / (0.18 + 0.01)).log10() * 261.5) / 1023.0
            } else {
                (v * (171.210_294_692_9 - 95.0) / 0.011_25 + 95.0) / 1023.0
            }
        }
        TransferFunction::ArriLogC3 => {
            if v > LOGC3_CUT {
                LOGC3_C * (LOGC3_A * v + LOGC3_B).log10() + LOGC3_D
            } else {
                LOGC3_E * v + LOGC3_F
            }
        }
        TransferFunction::ArriLogC4 => {
            if v >= LOGC4_T {
                ((LOGC4_A * v + 64.0).log2() - 6.0) / 14.0 * LOGC4_B + LOGC4_C
            } else {
                (v - LOGC4_T) / LOGC4_S
            }
        }
    };
    out as f32
}

/// Decode a cinema or broadcast transfer-encoded value back to linear light.
///
/// # Arguments
///
/// - `TransferFunction` - Source transfer function.
/// - `f32` - Transfer-encoded channel value.
///
/// # Returns
///
/// - `f32` - Linear light value.
pub(crate) fn transfer_to_linear(tf: TransferFunction, value: f32) -> f32 {
    let e: f64 = f64::from(value);
    let out: f64 = match tf {
        TransferFunction::Srgb => return ColorMath::srgb_to_linear(value),
        TransferFunction::SrgbExtended => return ColorMath::srgb_to_linear_extended(value),
        TransferFunction::PqSt2084 => {
            let clamped: f64 = e.clamp(0.0, 1.0);
            let p: f64 = clamped.powf(1.0 / PQ_M2);
            let num: f64 = (p - PQ_C1).max(0.0);
            let den: f64 = (PQ_C2 - PQ_C3 * p).max(1.0e-12);
            (num / den).powf(1.0 / PQ_M1)
        }
        TransferFunction::Hlg => {
            let clamped: f64 = e.clamp(0.0, 1.0);
            if clamped <= 0.5 {
                (clamped * clamped) / 3.0
            } else {
                (((clamped - HLG_C) / HLG_A).exp() + HLG_B) / 12.0
            }
        }
        TransferFunction::AdobeRgb22 => e.max(0.0).powf(ADOBE_GAMMA),
        TransferFunction::Rec709 => {
            let clamped: f64 = e.max(0.0);
            if clamped < 4.5 * REC709_BETA {
                clamped / 4.5
            } else {
                ((clamped + (REC709_ALPHA - 1.0)) / REC709_ALPHA).powf(1.0 / 0.45)
            }
        }
        TransferFunction::AcesCct => {
            if e <= ACESCCT_CUT_LOG {
                (e - ACESCCT_OFFSET) / ACESCCT_SLOPE
            } else {
                (e * 17.52 - 9.72).exp2()
            }
        }
        TransferFunction::SonySLog3 => {
            let code: f64 = e * 1023.0;
            if code >= 171.210_294_692_9 {
                10.0_f64.powf((code - 420.0) / 261.5) * (0.18 + 0.01) - 0.01
            } else {
                (code - 95.0) * 0.011_25 / (171.210_294_692_9 - 95.0)
            }
        }
        TransferFunction::ArriLogC3 => {
            let cut_log: f64 = LOGC3_E * LOGC3_CUT + LOGC3_F;
            if e > cut_log {
                (10.0_f64.powf((e - LOGC3_D) / LOGC3_C) - LOGC3_B) / LOGC3_A
            } else {
                (e - LOGC3_F) / LOGC3_E
            }
        }
        TransferFunction::ArriLogC4 => {
            if e >= 0.0 {
                let p: f64 = (e - LOGC4_C) / LOGC4_B;
                ((p * 14.0 + 6.0).exp2() - 64.0) / LOGC4_A
            } else {
                e * LOGC4_S + LOGC4_T
            }
        }
    };
    out as f32
}

/// Compute Sharma et al. (2005) CIEDE2000 perceptual color difference between two CIE Lab colors.
///
/// # Arguments
///
/// - `[f32; 3]` - First CIE Lab color `[L*, a*, b*]`.
/// - `[f32; 3]` - Second CIE Lab color `[L*, a*, b*]`.
///
/// # Returns
///
/// - `f32` - Non-negative CIEDE2000 perceptual distance.
pub(crate) fn ciede2000_distance(lab1: [f32; 3], lab2: [f32; 3]) -> f32 {
    let l1: f64 = f64::from(lab1[0]);
    let a1: f64 = f64::from(lab1[1]);
    let b1: f64 = f64::from(lab1[2]);
    let l2: f64 = f64::from(lab2[0]);
    let a2: f64 = f64::from(lab2[1]);
    let b2: f64 = f64::from(lab2[2]);
    let c1: f64 = a1.hypot(b1);
    let c2: f64 = a2.hypot(b2);
    let c_bar: f64 = 0.5 * (c1 + c2);
    let c_bar2: f64 = c_bar * c_bar;
    let c_bar7: f64 = c_bar2 * c_bar2 * c_bar2 * c_bar;
    let g: f64 = 0.5 * (1.0 - (c_bar7 / (c_bar7 + CIEDE2000_POW25_7)).sqrt());
    let a1p: f64 = (1.0 + g) * a1;
    let a2p: f64 = (1.0 + g) * a2;
    let c1p: f64 = a1p.hypot(b1);
    let c2p: f64 = a2p.hypot(b2);
    let h1p: f64 = if c1p <= 1.0e-12 {
        0.0
    } else {
        b1.atan2(a1p).to_degrees().rem_euclid(360.0)
    };
    let h2p: f64 = if c2p <= 1.0e-12 {
        0.0
    } else {
        b2.atan2(a2p).to_degrees().rem_euclid(360.0)
    };
    let dl_p: f64 = l2 - l1;
    let dc_p: f64 = c2p - c1p;
    let c_prod: f64 = c1p * c2p;
    let dh_p: f64 = if c_prod <= 1.0e-12 {
        0.0
    } else {
        let diff: f64 = h2p - h1p;
        if diff.abs() <= 180.0 {
            diff
        } else if diff > 180.0 {
            diff - 360.0
        } else {
            diff + 360.0
        }
    };
    let d_big_h_p: f64 = 2.0 * c_prod.sqrt() * (0.5 * dh_p).to_radians().sin();
    let l_bar_p: f64 = 0.5 * (l1 + l2);
    let c_bar_p: f64 = 0.5 * (c1p + c2p);
    let h_bar_p: f64 = if c_prod <= 1.0e-12 {
        h1p + h2p
    } else if (h1p - h2p).abs() <= 180.0 {
        0.5 * (h1p + h2p)
    } else if h1p + h2p < 360.0 {
        0.5 * (h1p + h2p + 360.0)
    } else {
        0.5 * (h1p + h2p - 360.0)
    };
    let t: f64 = 1.0 - 0.17 * (h_bar_p - 30.0).to_radians().cos()
        + 0.24 * (2.0 * h_bar_p).to_radians().cos()
        + 0.32 * (3.0 * h_bar_p + 6.0).to_radians().cos()
        - 0.20 * (4.0 * h_bar_p - 63.0).to_radians().cos();
    let d_theta_term: f64 = (h_bar_p - 275.0) / 25.0;
    let d_theta: f64 = 30.0 * (-d_theta_term * d_theta_term).exp();
    let c_bar_p2: f64 = c_bar_p * c_bar_p;
    let c_bar_p7: f64 = c_bar_p2 * c_bar_p2 * c_bar_p2 * c_bar_p;
    let r_c: f64 = 2.0 * (c_bar_p7 / (c_bar_p7 + CIEDE2000_POW25_7)).sqrt();
    let l_minus_50: f64 = l_bar_p - 50.0;
    let l_minus_50_sq: f64 = l_minus_50 * l_minus_50;
    let s_l: f64 = 1.0 + (0.015 * l_minus_50_sq) / (20.0 + l_minus_50_sq).sqrt();
    let s_c: f64 = 1.0 + 0.045 * c_bar_p;
    let s_h: f64 = 1.0 + 0.015 * c_bar_p * t;
    let r_t: f64 = -(2.0 * d_theta).to_radians().sin() * r_c;
    let term_l: f64 = dl_p / s_l;
    let term_c: f64 = dc_p / s_c;
    let term_h: f64 = d_big_h_p / s_h;
    (term_l * term_l + term_c * term_c + term_h * term_h + r_t * term_c * term_h)
        .max(0.0)
        .sqrt() as f32
}

/// Evaluate exact scalar IEC 61966-2-1 linear-to-sRGB transfer in `f32`.
///
/// # Arguments
///
/// - `f32` - Linear channel value.
///
/// # Returns
///
/// - `f32` - Display sRGB value in `[0, 1]`.
fn exact_linear_to_srgb_scalar(value: f32) -> f32 {
    let clamped: f32 = value.clamp(0.0, 1.0);
    if clamped <= 0.003_130_8 {
        clamped * 12.92
    } else {
        1.055 * clamped.powf(1.0 / 2.4) - 0.055
    }
}

/// Evaluate exact scalar linear-to-sRGB 8-bit quantization for LUT calibration.
///
/// # Arguments
///
/// - `f32` - Linear channel value.
///
/// # Returns
///
/// - `u8` - Exact rounded 8-bit sRGB code.
fn exact_linear_to_srgb_u8_scalar(value: f32) -> u8 {
    (exact_linear_to_srgb_scalar(value) * 255.0)
        .round()
        .clamp(0.0, 255.0) as u8
}

/// Evaluate exact `f64` IEC 61966-2-1 sRGB-to-linear decode for LUT initialization.
///
/// # Arguments
///
/// - `f64` - Normalized display sRGB value in `[0, 1]`.
///
/// # Returns
///
/// - `f32` - Scene-referred linear value.
fn exact_srgb_to_linear_f64(value: f64) -> f32 {
    let clamped: f64 = value.clamp(0.0, 1.0);
    let lin: f64 = if clamped <= 0.04045 {
        clamped / 12.92
    } else {
        ((clamped + 0.055) / 1.055).powf(2.4)
    };
    lin as f32
}

/// Return the cached 256-entry 8-bit sRGB to linear lookup table.
///
/// # Returns
///
/// - `&'static [f32; 256]` - Static lookup table mapping `0..=255` to linear light.
pub(crate) fn srgb_u8_to_linear_lut() -> &'static [f32; 256] {
    SRGB_U8_TO_LINEAR_LUT.get_or_init(|| {
        let mut table: [f32; 256] = [0.0; 256];
        for (i, slot) in table.iter_mut().enumerate() {
            *slot = exact_srgb_to_linear_f64(i as f64 / 255.0);
        }
        table[0] = 0.0;
        table[255] = 1.0;
        table
    })
}

/// Return the cached 65536-entry 16-bit sRGB to linear lookup table.
///
/// # Returns
///
/// - `&'static [f32; 65536]` - Static lookup table mapping `0..=65535` to linear light.
pub(crate) fn srgb_u16_to_linear_lut() -> &'static [f32; 65536] {
    SRGB_U16_TO_LINEAR_LUT.get_or_init(|| {
        let mut vec_table: Vec<f32> = vec![0.0; 65536];
        for (i, slot) in vec_table.iter_mut().enumerate() {
            *slot = exact_srgb_to_linear_f64(i as f64 / 65535.0);
        }
        vec_table[0] = 0.0;
        vec_table[65535] = 1.0;
        match vec_table.into_boxed_slice().try_into() {
            Ok(arr) => arr,
            Err(_) => unreachable!(),
        }
    })
}

/// Return the cached exact 0-ULP bucket-and-threshold LUT for linear-to-sRGB8 encoding.
///
/// # Returns
///
/// - `&'static SrgbU8Lut` - Static exact lookup table.
pub(crate) fn linear_to_srgb_u8_lut() -> &'static SrgbU8Lut {
    LINEAR_TO_SRGB_U8_LUT.get_or_init(|| {
        let zero_bits: u32 = 0.0_f32.to_bits();
        let one_bits: u32 = 1.0_f32.to_bits();
        let mut code_thresh: [f32; 256] = [f32::INFINITY; 256];
        code_thresh[0] = 0.0;
        for target in 1..=255u8 {
            let mut lo: u32 = zero_bits;
            let mut hi: u32 = one_bits;
            while lo < hi {
                let mid: u32 = lo + (hi - lo) / 2;
                let v: f32 = f32::from_bits(mid);
                if exact_linear_to_srgb_u8_scalar(v) >= target {
                    hi = mid;
                } else {
                    lo = mid + 1;
                }
            }
            code_thresh[usize::from(target)] = f32::from_bits(lo);
        }
        let mut entries_vec: Vec<(f32, u8)> = vec![(f32::INFINITY, 0); SRGB_U8_LUT_LEN];
        for (i, slot) in entries_vec.iter_mut().enumerate().take(SRGB_U8_LUT_BUCKETS) {
            let left: f32 = i as f32 / SRGB_U8_LUT_BUCKETS as f32;
            let code: u8 = exact_linear_to_srgb_u8_scalar(left);
            let thresh: f32 = if code < 255 {
                code_thresh[usize::from(code) + 1]
            } else {
                f32::INFINITY
            };
            *slot = (thresh, code);
        }
        entries_vec[SRGB_U8_LUT_BUCKETS] = (f32::INFINITY, 255);
        let entries: Box<[(f32, u8); SRGB_U8_LUT_LEN]> =
            match entries_vec.into_boxed_slice().try_into() {
                Ok(arr) => arr,
                Err(_) => unreachable!(),
            };
        SrgbU8Lut { entries }
    })
}

/// Return the cached IEEE-754 float-bit lookup table for linear-to-sRGB encoding.
///
/// # Returns
///
/// - `&'static [f32; SRGB_F32_LUT_LEN]` - Static float-bit indexed sRGB curve table.
pub(crate) fn linear_to_srgb_f32_lut() -> &'static [f32; SRGB_F32_LUT_LEN] {
    LINEAR_TO_SRGB_F32_LUT.get_or_init(|| {
        let mut vec_table: Vec<f32> = vec![0.0; SRGB_F32_LUT_LEN];
        for (i, slot) in vec_table.iter_mut().enumerate() {
            let bits: u32 = SRGB_F32_LUT_MIN_BITS + ((i as u32) << SRGB_F32_LUT_SHIFT);
            let x: f64 = f64::from(f32::from_bits(bits));
            *slot = (1.055 * x.powf(1.0 / 2.4) - 0.055) as f32;
        }
        vec_table[SRGB_F32_LUT_LEN - 1] = 1.0;
        match vec_table.into_boxed_slice().try_into() {
            Ok(arr) => arr,
            Err(_) => unreachable!(),
        }
    })
}

/// Return the cached uniform lookup table for sRGB-to-linear power-segment decoding.
///
/// # Returns
///
/// - `&'static [f32; SRGB_DEC_LUT_LEN]` - Static uniform sRGB decode table.
pub(crate) fn srgb_to_linear_f32_lut() -> &'static [f32; SRGB_DEC_LUT_LEN] {
    SRGB_TO_LINEAR_F32_LUT.get_or_init(|| {
        let mut vec_table: Vec<f32> = vec![0.0; SRGB_DEC_LUT_LEN];
        for (i, slot) in vec_table.iter_mut().enumerate() {
            let x: f64 = i as f64 / SRGB_DEC_LUT_BUCKETS as f64;
            *slot = ((x + 0.055) / 1.055).powf(2.4) as f32;
        }
        vec_table[SRGB_DEC_LUT_BUCKETS] = 1.0;
        match vec_table.into_boxed_slice().try_into() {
            Ok(arr) => arr,
            Err(_) => unreachable!(),
        }
    })
}

/// Quantize a linear channel to 8-bit sRGB with 0-ULP accuracy using a pre-fetched LUT.
///
/// # Arguments
///
/// - `&SrgbU8Lut` - Pre-fetched exact 8-bit sRGB LUT.
/// - `f32` - Linear channel value.
///
/// # Returns
///
/// - `u8` - Exact 8-bit display sRGB byte.
pub(crate) fn linear_to_srgb_u8_with_lut(lut: &SrgbU8Lut, value: f32) -> u8 {
    let clamped: f32 = value.clamp(0.0, 1.0);
    let idx: usize = ((clamped * SRGB_U8_LUT_BUCKETS as f32) as usize).min(SRGB_U8_LUT_BUCKETS);
    let (thresh, base): (f32, u8) = lut.entries[idx];
    base + u8::from(clamped >= thresh)
}

/// Encode a linear channel to display sRGB `[0, 1]` using a pre-fetched float-bit LUT.
///
/// # Arguments
///
/// - `&[f32; SRGB_F32_LUT_LEN]` - Pre-fetched linear-to-sRGB float-bit LUT.
/// - `f32` - Linear channel value.
///
/// # Returns
///
/// - `f32` - Display sRGB channel in `[0, 1]`.
pub(crate) fn linear_to_srgb_f32_with_lut(lut: &[f32; SRGB_F32_LUT_LEN], value: f32) -> f32 {
    if value <= 0.0 || value.is_nan() {
        return 0.0;
    }
    if value >= 1.0 {
        return 1.0;
    }
    if value <= 0.003_130_8 {
        return value * 12.92;
    }
    let offset: u32 = value.to_bits() - SRGB_F32_LUT_MIN_BITS;
    let idx: usize = ((offset >> SRGB_F32_LUT_SHIFT) as usize).min(SRGB_F32_LUT_LEN - 2);
    let frac: f32 = (offset & SRGB_F32_LUT_MASK) as f32 * SRGB_F32_LUT_FRAC_SCALE;
    lut[idx] + (lut[idx + 1] - lut[idx]) * frac
}

/// Quantize a linear channel to 16-bit sRGB (`<= 1` ULP) using a pre-fetched float-bit LUT.
///
/// # Arguments
///
/// - `&[f32; SRGB_F32_LUT_LEN]` - Pre-fetched linear-to-sRGB float-bit LUT.
/// - `f32` - Linear channel value.
///
/// # Returns
///
/// - `u16` - Display 16-bit sRGB code.
pub(crate) fn linear_to_srgb_u16_with_lut(lut: &[f32; SRGB_F32_LUT_LEN], value: f32) -> u16 {
    (linear_to_srgb_f32_with_lut(lut, value) * 65535.0).round() as u16
}

/// Decode a display sRGB `[0, 1]` sample to linear light using a pre-fetched uniform LUT.
///
/// # Arguments
///
/// - `&[f32; SRGB_DEC_LUT_LEN]` - Pre-fetched sRGB decode LUT.
/// - `f32` - Display sRGB channel value.
///
/// # Returns
///
/// - `f32` - Linear light channel in `[0, 1]`.
pub(crate) fn srgb_to_linear_f32_with_lut(lut: &[f32; SRGB_DEC_LUT_LEN], value: f32) -> f32 {
    if value <= 0.0 || value.is_nan() {
        return 0.0;
    }
    if value >= 1.0 {
        return 1.0;
    }
    if value <= 0.04045 {
        return value / 12.92;
    }
    let scaled: f32 = value * SRGB_DEC_LUT_BUCKETS as f32;
    let idx: usize = (scaled as usize).min(SRGB_DEC_LUT_BUCKETS - 1);
    let frac: f32 = scaled - idx as f32;
    lut[idx] + (lut[idx + 1] - lut[idx]) * frac
}

/// Compute a branchless, auto-vectorizable cube root accurate to `f32` precision via Halley iteration.
///
/// # Arguments
///
/// - `f32` - Input value (positive, negative, zero, extreme finite, or non-finite).
///
/// # Returns
///
/// - `f32` - Real cube root matching `f32::cbrt` across the full IEEE-754 range.
pub(crate) fn fast_cbrt(value: f32) -> f32 {
    let bits: u32 = value.to_bits();
    let sign: u32 = bits & 0x8000_0000;
    let abs_bits: u32 = bits & 0x7fff_ffff;
    if abs_bits >= 0x7d00_0000 {
        return value.cbrt();
    }
    let is_normal: bool = abs_bits >= 0x0080_0000;
    let safe_bits: u32 = if is_normal { abs_bits } else { 0x3f80_0000 };
    let ax: f32 = f32::from_bits(safe_bits);
    let q0: u32 = (safe_bits >> 2) + (safe_bits >> 4);
    let q1: u32 = q0 + (q0 >> 4);
    let q2: u32 = q1 + (q1 >> 8);
    let div3: u32 = q2 + (q2 >> 16);
    let y0: f32 = f32::from_bits(div3 + 0x2a51_7d47);
    let y0_3: f32 = y0 * y0 * y0;
    let y1: f32 = y0 * ((y0_3 + 2.0 * ax) / (2.0 * y0_3 + ax));
    let y1_3: f32 = y1 * y1 * y1;
    let y2: f32 = y1 * ((y1_3 + 2.0 * ax) / (2.0 * y1_3 + ax));
    if is_normal {
        f32::from_bits(y2.to_bits() | sign)
    } else {
        0.0
    }
}

/// Evaluate four cube roots simultaneously in 32-bit planar form for auto-vectorized SIMD execution.
///
/// # Arguments
///
/// - `[f32; 4]` - Four input values.
///
/// # Returns
///
/// - `[f32; 4]` - Four cube roots accurate to `f32` precision with exact extreme/non-finite fallback.
fn fast_cbrt_quad(vals: [f32; 4]) -> [f32; 4] {
    let b0: u32 = vals[0].to_bits() & 0x7fff_ffff;
    let b1: u32 = vals[1].to_bits() & 0x7fff_ffff;
    let b2: u32 = vals[2].to_bits() & 0x7fff_ffff;
    let b3: u32 = vals[3].to_bits() & 0x7fff_ffff;
    if b0.max(b1).max(b2).max(b3) >= 0x7d00_0000 {
        return [
            vals[0].cbrt(),
            vals[1].cbrt(),
            vals[2].cbrt(),
            vals[3].cbrt(),
        ];
    }
    let mut out: [f32; 4] = [0.0; 4];
    for i in 0..4 {
        let bits: u32 = vals[i].to_bits();
        let sign: u32 = bits & 0x8000_0000;
        let abs_bits: u32 = bits & 0x7fff_ffff;
        let is_normal: bool = abs_bits >= 0x0080_0000;
        let safe_bits: u32 = if is_normal { abs_bits } else { 0x3f80_0000 };
        let ax: f32 = f32::from_bits(safe_bits);
        let q0: u32 = (safe_bits >> 2) + (safe_bits >> 4);
        let q1: u32 = q0 + (q0 >> 4);
        let q2: u32 = q1 + (q1 >> 8);
        let div3: u32 = q2 + (q2 >> 16);
        let y0: f32 = f32::from_bits(div3 + 0x2a51_7d47);
        let y0_3: f32 = y0 * y0 * y0;
        let y1: f32 = y0 * ((y0_3 + 2.0 * ax) / (2.0 * y0_3 + ax));
        let y1_3: f32 = y1 * y1 * y1;
        let y2: f32 = y1 * ((y1_3 + 2.0 * ax) / (2.0 * y1_3 + ax));
        out[i] = if is_normal {
            f32::from_bits(y2.to_bits() | sign)
        } else {
            0.0
        };
    }
    out
}

/// Convert a contiguous slice of linear sRGB triplets to OKLab in 4-pixel planar SIMD quads.
///
/// # Arguments
///
/// - `&[[f32; 3]]` - Source linear sRGB slice.
/// - `&mut [[f32; 3]]` - Destination OKLab slice.
pub(crate) fn linear_to_oklab_chunk(src: &[[f32; 3]], dst: &mut [[f32; 3]]) {
    let (src_q, src_rem): (&[[[f32; 3]; 4]], &[[f32; 3]]) = src.as_chunks::<4>();
    let (dst_q, dst_rem): (&mut [[[f32; 3]; 4]], &mut [[f32; 3]]) = dst.as_chunks_mut::<4>();
    for (s_q, d_q) in src_q.iter().zip(dst_q.iter_mut()) {
        let r: [f32; 4] = [s_q[0][0], s_q[1][0], s_q[2][0], s_q[3][0]];
        let g: [f32; 4] = [s_q[0][1], s_q[1][1], s_q[2][1], s_q[3][1]];
        let b: [f32; 4] = [s_q[0][2], s_q[1][2], s_q[2][2], s_q[3][2]];
        let mut l: [f32; 4] = [0.0; 4];
        let mut m: [f32; 4] = [0.0; 4];
        let mut s: [f32; 4] = [0.0; 4];
        for i in 0..4 {
            l[i] = 0.412_221_46 * r[i] + 0.536_332_55 * g[i] + 0.051_445_995 * b[i];
            m[i] = 0.211_903_5 * r[i] + 0.680_699_5 * g[i] + 0.107_396_96 * b[i];
            s[i] = 0.088_302_46 * r[i] + 0.281_718_84 * g[i] + 0.629_978_7 * b[i];
        }
        let l_: [f32; 4] = fast_cbrt_quad(l);
        let m_: [f32; 4] = fast_cbrt_quad(m);
        let s_: [f32; 4] = fast_cbrt_quad(s);
        let mut out_l: [f32; 4] = [0.0; 4];
        let mut out_a: [f32; 4] = [0.0; 4];
        let mut out_b: [f32; 4] = [0.0; 4];
        for i in 0..4 {
            out_l[i] = 0.210_454_26 * l_[i] + 0.793_617_8 * m_[i] - 0.004_072_047 * s_[i];
            out_a[i] = 1.977_998_5 * l_[i] - 2.428_592_2 * m_[i] + 0.450_593_7 * s_[i];
            out_b[i] = 0.025_904_037 * l_[i] + 0.782_771_77 * m_[i] - 0.808_675_77 * s_[i];
        }
        d_q[0] = [out_l[0], out_a[0], out_b[0]];
        d_q[1] = [out_l[1], out_a[1], out_b[1]];
        d_q[2] = [out_l[2], out_a[2], out_b[2]];
        d_q[3] = [out_l[3], out_a[3], out_b[3]];
    }
    for (s, d) in src_rem.iter().zip(dst_rem.iter_mut()) {
        *d = linear_to_oklab_fast(*s);
    }
}

/// Convert a contiguous slice of OKLab triplets back to linear sRGB in 4-pixel planar SIMD quads.
///
/// # Arguments
///
/// - `&[[f32; 3]]` - Source OKLab slice.
/// - `&mut [[f32; 3]]` - Destination linear sRGB slice.
pub(crate) fn oklab_to_linear_chunk(src: &[[f32; 3]], dst: &mut [[f32; 3]]) {
    let (src_q, src_rem): (&[[[f32; 3]; 4]], &[[f32; 3]]) = src.as_chunks::<4>();
    let (dst_q, dst_rem): (&mut [[[f32; 3]; 4]], &mut [[f32; 3]]) = dst.as_chunks_mut::<4>();
    for (s_q, d_q) in src_q.iter().zip(dst_q.iter_mut()) {
        let ll: [f32; 4] = [s_q[0][0], s_q[1][0], s_q[2][0], s_q[3][0]];
        let aa: [f32; 4] = [s_q[0][1], s_q[1][1], s_q[2][1], s_q[3][1]];
        let bb: [f32; 4] = [s_q[0][2], s_q[1][2], s_q[2][2], s_q[3][2]];
        let mut out_r: [f32; 4] = [0.0; 4];
        let mut out_g: [f32; 4] = [0.0; 4];
        let mut out_b: [f32; 4] = [0.0; 4];
        for i in 0..4 {
            let l_: f32 = ll[i] + 0.396_337_78 * aa[i] + 0.215_803_76 * bb[i];
            let m_: f32 = ll[i] - 0.105_561_346 * aa[i] - 0.063_854_17 * bb[i];
            let s_: f32 = ll[i] - 0.089_484_18 * aa[i] - 1.291_485_5 * bb[i];
            let l: f32 = l_ * l_ * l_;
            let m: f32 = m_ * m_ * m_;
            let s: f32 = s_ * s_ * s_;
            out_r[i] = 4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s;
            out_g[i] = -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s;
            out_b[i] = -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s;
        }
        d_q[0] = [out_r[0], out_g[0], out_b[0]];
        d_q[1] = [out_r[1], out_g[1], out_b[1]];
        d_q[2] = [out_r[2], out_g[2], out_b[2]];
        d_q[3] = [out_r[3], out_g[3], out_b[3]];
    }
    for (s, d) in src_rem.iter().zip(dst_rem.iter_mut()) {
        *d = oklab_to_linear_fast(*s);
    }
}

/// Convert one linear sRGB triplet to OKLab using branchless Halley cube roots.
///
/// # Arguments
///
/// - `[f32; 3]` - Linear sRGB triplet.
///
/// # Returns
///
/// - `[f32; 3]` - Perceptual OKLab triplet `[L, a, b]`.
pub(crate) fn linear_to_oklab_fast(rgb: [f32; 3]) -> [f32; 3] {
    let l: f32 = 0.412_221_46 * rgb[0] + 0.536_332_55 * rgb[1] + 0.051_445_995 * rgb[2];
    let m: f32 = 0.211_903_5 * rgb[0] + 0.680_699_5 * rgb[1] + 0.107_396_96 * rgb[2];
    let s: f32 = 0.088_302_46 * rgb[0] + 0.281_718_84 * rgb[1] + 0.629_978_7 * rgb[2];
    let l_: f32 = fast_cbrt(l);
    let m_: f32 = fast_cbrt(m);
    let s_: f32 = fast_cbrt(s);
    [
        0.210_454_26 * l_ + 0.793_617_8 * m_ - 0.004_072_047 * s_,
        1.977_998_5 * l_ - 2.428_592_2 * m_ + 0.450_593_7 * s_,
        0.025_904_037 * l_ + 0.782_771_77 * m_ - 0.808_675_77 * s_,
    ]
}

/// Convert one OKLab triplet back to linear sRGB.
///
/// # Arguments
///
/// - `[f32; 3]` - Perceptual OKLab triplet `[L, a, b]`.
///
/// # Returns
///
/// - `[f32; 3]` - Linear sRGB triplet.
pub(crate) fn oklab_to_linear_fast(lab: [f32; 3]) -> [f32; 3] {
    let l_: f32 = lab[0] + 0.396_337_78 * lab[1] + 0.215_803_76 * lab[2];
    let m_: f32 = lab[0] - 0.105_561_346 * lab[1] - 0.063_854_17 * lab[2];
    let s_: f32 = lab[0] - 0.089_484_18 * lab[1] - 1.291_485_5 * lab[2];
    let l: f32 = l_ * l_ * l_;
    let m: f32 = m_ * m_ * m_;
    let s: f32 = s_ * s_ * s_;
    [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
}

/// Convert a contiguous slice of packed RGBA8 pixels into linear RGBA32F pixels.
///
/// # Arguments
///
/// - `&[f32; 256]` - Pre-fetched sRGB8-to-linear LUT.
/// - `&[u8]` - Packed RGBA8 input slice.
/// - `&mut [f32]` - Packed linear RGBA32F output slice.
pub(crate) fn srgb8_to_linear_rgba_chunk(lut: &[f32; 256], src: &[u8], dst: &mut [f32]) {
    let inv_255: f32 = 1.0 / 255.0;
    for (s, d) in src
        .as_chunks::<4>()
        .0
        .iter()
        .zip(dst.as_chunks_mut::<4>().0.iter_mut())
    {
        d[0] = lut[usize::from(s[0])];
        d[1] = lut[usize::from(s[1])];
        d[2] = lut[usize::from(s[2])];
        d[3] = f32::from(s[3]) * inv_255;
    }
}

/// Convert a contiguous slice of packed linear RGBA32F pixels into packed RGBA8 sRGB pixels.
///
/// # Arguments
///
/// - `&SrgbU8Lut` - Pre-fetched exact 0-ULP linear-to-sRGB8 LUT.
/// - `&[f32]` - Packed linear RGBA32F input slice.
/// - `&mut [u8]` - Packed RGBA8 output slice.
pub(crate) fn linear_rgba_to_srgb8_chunk(lut: &SrgbU8Lut, src: &[f32], dst: &mut [u8]) {
    for (s, d) in src
        .as_chunks::<4>()
        .0
        .iter()
        .zip(dst.as_chunks_mut::<4>().0.iter_mut())
    {
        d[0] = linear_to_srgb_u8_with_lut(lut, s[0]);
        d[1] = linear_to_srgb_u8_with_lut(lut, s[1]);
        d[2] = linear_to_srgb_u8_with_lut(lut, s[2]);
        d[3] = (s[3].clamp(0.0, 1.0) * 255.0).round() as u8;
    }
}

/// Convert a contiguous slice of packed linear RGBA32F pixels into packed RGBA16 sRGB pixels.
///
/// # Arguments
///
/// - `&[f32; SRGB_F32_LUT_LEN]` - Pre-fetched float-bit linear-to-sRGB LUT.
/// - `&[f32]` - Packed linear RGBA32F input slice.
/// - `&mut [u16]` - Packed RGBA16 output slice.
pub(crate) fn linear_rgba_to_srgb16_chunk(
    lut: &[f32; SRGB_F32_LUT_LEN],
    src: &[f32],
    dst: &mut [u16],
) {
    for (s, d) in src
        .as_chunks::<4>()
        .0
        .iter()
        .zip(dst.as_chunks_mut::<4>().0.iter_mut())
    {
        d[0] = linear_to_srgb_u16_with_lut(lut, s[0]);
        d[1] = linear_to_srgb_u16_with_lut(lut, s[1]);
        d[2] = linear_to_srgb_u16_with_lut(lut, s[2]);
        d[3] = (s[3].clamp(0.0, 1.0) * 65535.0).round() as u16;
    }
}

/// Apply a 3x3 row-major matrix in place to RGB channels of RGBA pixels, preserving alpha.
///
/// # Arguments
///
/// - `&mut [[f32; 4]]` - Mutable RGBA pixel chunk.
/// - `[[f32; 3]; 3]` - Row-major 3x3 color matrix.
pub(crate) fn apply_matrix3_chunk(pixels: &mut [[f32; 4]], matrix: [[f32; 3]; 3]) {
    let m00: f32 = matrix[0][0];
    let m01: f32 = matrix[0][1];
    let m02: f32 = matrix[0][2];
    let m10: f32 = matrix[1][0];
    let m11: f32 = matrix[1][1];
    let m12: f32 = matrix[1][2];
    let m20: f32 = matrix[2][0];
    let m21: f32 = matrix[2][1];
    let m22: f32 = matrix[2][2];
    for px in pixels.iter_mut() {
        let r: f32 = px[0];
        let g: f32 = px[1];
        let b: f32 = px[2];
        px[0] = m00 * r + m01 * g + m02 * b;
        px[1] = m10 * r + m11 * g + m12 * b;
        px[2] = m20 * r + m21 * g + m22 * b;
    }
}

/// Build an IEEE-754 float-bit log-spaced 1D lookup table over `[min_bits, max_bits]`.
///
/// # Arguments
///
/// - `u32` - Minimum positive IEEE-754 bit pattern (aligned to `1 << FLOAT_LUT_SHIFT`).
/// - `u32` - Maximum positive IEEE-754 bit pattern (aligned to `1 << FLOAT_LUT_SHIFT`).
/// - `F` - Exact reference scalar curve evaluated at each lattice knot.
///
/// # Returns
///
/// - `FloatBitLut` - Populated lookup table.
fn build_float_bit_lut<F>(min_bits: u32, max_bits: u32, eval: F) -> FloatBitLut
where
    F: Fn(f32) -> f32,
{
    let count: usize = ((max_bits - min_bits) >> FLOAT_LUT_SHIFT) as usize + 1;
    let mut table: Vec<f32> = Vec::with_capacity(count);
    for i in 0..count {
        let bits: u32 = min_bits + ((i as u32) << FLOAT_LUT_SHIFT);
        table.push(eval(f32::from_bits(bits)));
    }
    FloatBitLut {
        min_bits,
        max_bits,
        table: table.into_boxed_slice(),
    }
}

/// Build a uniformly spaced 1D lookup table over `[min, max]`.
///
/// # Arguments
///
/// - `f32` - Lower interval endpoint.
/// - `f32` - Upper interval endpoint.
/// - `usize` - Number of uniform intervals (`table.len() == buckets + 1`).
/// - `F` - Exact reference scalar curve evaluated at each lattice knot.
///
/// # Returns
///
/// - `UniformLut` - Populated uniform lookup table.
fn build_uniform_lut<F>(min: f32, max: f32, buckets: usize, eval: F) -> UniformLut
where
    F: Fn(f32) -> f32,
{
    let mut table: Vec<f32> = Vec::with_capacity(buckets + 1);
    let span: f64 = f64::from(max) - f64::from(min);
    let inv_n: f64 = 1.0 / buckets as f64;
    for i in 0..=buckets {
        let x: f32 = (f64::from(min) + span * (i as f64 * inv_n)) as f32;
        table.push(eval(x));
    }
    UniformLut {
        min,
        scale: buckets as f32 / (max - min),
        max_idx: buckets - 1,
        table: table.into_boxed_slice(),
    }
}

/// Sample a [`FloatBitLut`] when `x` lies strictly inside `[min_bits, max_bits)`.
///
/// # Arguments
///
/// - `&FloatBitLut` - Precomputed float-bit lookup table.
/// - `f32` - Positive input value.
///
/// # Returns
///
/// - `Option<f32>` - Linearly interpolated value when inside table bounds, or `None` for fallback.
fn sample_float_bit_lut(lut: &FloatBitLut, x: f32) -> Option<f32> {
    let bits: u32 = x.to_bits();
    if bits >= lut.min_bits && bits < lut.max_bits {
        let offset: u32 = bits - lut.min_bits;
        let idx: usize = (offset >> FLOAT_LUT_SHIFT) as usize;
        let frac: f32 = (offset & FLOAT_LUT_MASK) as f32 * FLOAT_LUT_INV_FRAC;
        let lo: f32 = lut.table[idx];
        Some(lo + (lut.table[idx + 1] - lo) * frac)
    } else if bits == lut.max_bits {
        Some(lut.table[lut.table.len() - 1])
    } else {
        None
    }
}

/// Sample a [`UniformLut`] for an input guaranteed to lie in `[lut.min, lut.max]`.
///
/// # Arguments
///
/// - `&UniformLut` - Precomputed uniform lookup table.
/// - `f32` - Input value in `[lut.min, lut.max]`.
///
/// # Returns
///
/// - `f32` - Linearly interpolated curve output.
fn sample_uniform_lut(lut: &UniformLut, x: f32) -> f32 {
    let scaled: f32 = (x - lut.min) * lut.scale;
    let idx: usize = (scaled as usize).min(lut.max_idx);
    let frac: f32 = scaled - idx as f32;
    let lo: f32 = lut.table[idx];
    lo + (lut.table[idx + 1] - lo) * frac
}

/// Return the cached hue-dependent `(T, -sin(2 * d_theta))` LUT for batch CIEDE2000.
///
/// # Returns
///
/// - `&'static [(f32, f32); CIEDE2000_HUE_LEN]` - Cached 2049-entry CIEDE2000 hue table.
fn ciede2000_hue_lut() -> &'static [(f32, f32); CIEDE2000_HUE_LEN] {
    CIEDE2000_HUE_LUT
        .get_or_init(|| {
            let mut entries: Box<[(f32, f32); CIEDE2000_HUE_LEN]> =
                Box::new([(0.0, 0.0); CIEDE2000_HUE_LEN]);
            for i in 0..CIEDE2000_HUE_LEN {
                let h: f64 = i as f64 * (360.0 / CIEDE2000_HUE_BUCKETS as f64);
                let t: f64 = 1.0 - 0.17 * (h - 30.0).to_radians().cos()
                    + 0.24 * (2.0 * h).to_radians().cos()
                    + 0.32 * (3.0 * h + 6.0).to_radians().cos()
                    - 0.20 * (4.0 * h - 63.0).to_radians().cos();
                let d_theta_term: f64 = (h - 275.0) / 25.0;
                let d_theta: f64 = 30.0 * (-d_theta_term * d_theta_term).exp();
                let rot_sin: f64 = -(2.0 * d_theta).to_radians().sin();
                entries[i] = (t as f32, rot_sin as f32);
            }
            entries
        })
        .as_ref()
}

/// Evaluate range-reduced polynomial approximation of `atan(z)` for `z in [0, 1]` accurate to `< 2e-8` rad.
///
/// # Arguments
///
/// - `f64` - Ratio in `[0, 1]`.
///
/// # Returns
///
/// - `f64` - Approximated `atan(z)` in radians.
fn fast_atan_unit(z: f64) -> f64 {
    let high: bool = z > 0.414_213_562_373_095_05;
    let t: f64 = if high { (z - 1.0) / (z + 1.0) } else { z };
    let t2: f64 = t * t;
    let poly: f64 =
        ((((((1.0 / 15.0) * t2 - (1.0 / 13.0)) * t2 + (1.0 / 11.0)) * t2 - (1.0 / 9.0)) * t2
            + (1.0 / 7.0))
            * t2
            - 0.2)
            * t2
            + (1.0 / 3.0);
    let base: f64 = if high { consts::FRAC_PI_4 } else { 0.0 };
    base + t - t * t2 * poly
}

/// Evaluate branchless `atan2(y, x)` wrapped to `[0, 360)` degrees for CIEDE2000 hue angles.
///
/// # Arguments
///
/// - `f64` - Vertical coordinate (`b*`).
/// - `f64` - Horizontal coordinate (`a'`).
///
/// # Returns
///
/// - `f64` - Hue angle in `[0, 360)` degrees.
fn fast_atan2_deg_pos(y: f64, x: f64) -> f64 {
    let ax: f64 = x.abs();
    let ay: f64 = y.abs();
    let swap: bool = ay > ax;
    let hi: f64 = ax.max(ay);
    let lo: f64 = ax.min(ay);
    let safe_hi: f64 = if hi > 0.0 { hi } else { 1.0 };
    let a: f64 = fast_atan_unit(lo / safe_hi);
    let mut rad: f64 = if swap { consts::FRAC_PI_2 - a } else { a };
    if x < 0.0 {
        rad = consts::PI - rad;
    }
    let signed_rad: f64 = if y < 0.0 { -rad } else { rad };
    let deg: f64 = signed_rad * (180.0 / consts::PI);
    if deg < 0.0 { deg + 360.0 } else { deg }
}

/// Evaluate `sin((0.5 * dh_deg).to_radians())` for `dh_deg in [-180, 180]` via 13th-order polynomial.
///
/// # Arguments
///
/// - `f64` - Signed hue difference in degrees within `[-180, 180]`.
///
/// # Returns
///
/// - `f64` - Sine of half the hue difference accurate to `< 1e-9`.
fn fast_sin_half_deg(dh_deg: f64) -> f64 {
    let x: f64 = dh_deg * (0.5 * consts::PI / 180.0);
    let x2: f64 = x * x;
    let poly: f64 = (((((1.605_904_383_682_161_3e-10 * x2 - 2.505_210_838_544_172e-8) * x2
        + 2.755_731_922_398_589_3e-6)
        * x2
        - 1.984_126_984_126_984e-4)
        * x2
        + 8.333_333_333_333_333e-3)
        * x2
        - (1.0 / 6.0))
        * x2
        + 1.0;
    x * poly
}

/// Compute fast L1 hue-LUT CIEDE2000 for one CIE Lab pair with exact fallback on extreme/non-finite inputs.
///
/// # Arguments
///
/// - `[f32; 3]` - First CIE Lab color `[L*, a*, b*]`.
/// - `[f32; 3]` - Second CIE Lab color `[L*, a*, b*]`.
/// - `&[(f32, f32); CIEDE2000_HUE_LEN]` - Precomputed hue-dependent `(T, rot_sin)` table.
///
/// # Returns
///
/// - `f32` - Non-negative CIEDE2000 color difference.
fn ciede2000_fast_pair(
    lab1: [f32; 3],
    lab2: [f32; 3],
    hue_lut: &[(f32, f32); CIEDE2000_HUE_LEN],
) -> f32 {
    let l1: f64 = f64::from(lab1[0]);
    let a1: f64 = f64::from(lab1[1]);
    let b1: f64 = f64::from(lab1[2]);
    let l2: f64 = f64::from(lab2[0]);
    let a2: f64 = f64::from(lab2[1]);
    let b2: f64 = f64::from(lab2[2]);
    let max_ab: f64 = a1.abs().max(b1.abs()).max(a2.abs()).max(b2.abs());
    let finite_ok: bool = l1.is_finite() && l2.is_finite() && max_ab.is_finite() && max_ab < 1.0e5;
    if !finite_ok {
        return ciede2000_distance(lab1, lab2);
    }
    let c1: f64 = (a1 * a1 + b1 * b1).sqrt();
    let c2: f64 = (a2 * a2 + b2 * b2).sqrt();
    let c_bar: f64 = 0.5 * (c1 + c2);
    let u: f64 = c_bar * 0.04;
    let u2: f64 = u * u;
    let u7: f64 = u2 * u2 * u2 * u;
    let g: f64 = 0.5 * (1.0 - (u7 / (u7 + 1.0)).sqrt());
    let a1p: f64 = (1.0 + g) * a1;
    let a2p: f64 = (1.0 + g) * a2;
    let c1p: f64 = (a1p * a1p + b1 * b1).sqrt();
    let c2p: f64 = (a2p * a2p + b2 * b2).sqrt();
    let h1p: f64 = if c1p <= 1.0e-12 {
        0.0
    } else {
        fast_atan2_deg_pos(b1, a1p)
    };
    let h2p: f64 = if c2p <= 1.0e-12 {
        0.0
    } else {
        fast_atan2_deg_pos(b2, a2p)
    };
    let dl_p: f64 = l2 - l1;
    let dc_p: f64 = c2p - c1p;
    let c_prod: f64 = c1p * c2p;
    let h_diff: f64 = (h1p - h2p).abs();
    if (h_diff - 180.0).abs() < 1.0e-4 {
        return ciede2000_distance(lab1, lab2);
    }
    let dh_raw: f64 = h2p - h1p;
    let dh_p: f64 = if c_prod <= 1.0e-12 {
        0.0
    } else if dh_raw > 180.0 {
        dh_raw - 360.0
    } else if dh_raw < -180.0 {
        dh_raw + 360.0
    } else {
        dh_raw
    };
    let d_big_h_p: f64 = 2.0 * c_prod.sqrt() * fast_sin_half_deg(dh_p);
    let l_bar_p: f64 = 0.5 * (l1 + l2);
    let c_bar_p: f64 = 0.5 * (c1p + c2p);
    let h_sum: f64 = h1p + h2p;
    let h_bar_p: f64 = if c_prod <= 1.0e-12 {
        h_sum
    } else if h_diff <= 180.0 {
        0.5 * h_sum
    } else if h_sum < 360.0 {
        0.5 * (h_sum + 360.0)
    } else {
        0.5 * (h_sum - 360.0)
    };
    let h_wrapped: f64 = if h_bar_p >= 360.0 {
        h_bar_p - 360.0
    } else {
        h_bar_p
    };
    let scaled: f64 = h_wrapped.clamp(0.0, 360.0) * f64::from(CIEDE2000_HUE_SCALE);
    let idx: usize = (scaled as usize).min(CIEDE2000_HUE_BUCKETS - 1);
    let frac: f64 = scaled - idx as f64;
    let (t0, r0): (f32, f32) = hue_lut[idx];
    let (t1, r1): (f32, f32) = hue_lut[idx + 1];
    let t: f64 = f64::from(t0) + (f64::from(t1) - f64::from(t0)) * frac;
    let rot_sin: f64 = f64::from(r0) + (f64::from(r1) - f64::from(r0)) * frac;
    let up: f64 = c_bar_p * 0.04;
    let up2: f64 = up * up;
    let up7: f64 = up2 * up2 * up2 * up;
    let r_c: f64 = 2.0 * (up7 / (up7 + 1.0)).sqrt();
    let r_t: f64 = rot_sin * r_c;
    let l_m50: f64 = l_bar_p - 50.0;
    let l_m50_sq: f64 = l_m50 * l_m50;
    let s_l: f64 = 1.0 + (0.015 * l_m50_sq) / (20.0 + l_m50_sq).sqrt();
    let s_c: f64 = 1.0 + 0.045 * c_bar_p;
    let s_h: f64 = 1.0 + 0.015 * c_bar_p * t;
    let term_l: f64 = dl_p / s_l;
    let term_c: f64 = dc_p / s_c;
    let term_h: f64 = d_big_h_p / s_h;
    (term_l * term_l + term_c * term_c + term_h * term_h + r_t * term_c * term_h)
        .max(0.0)
        .sqrt() as f32
}

/// Evaluate fast CIEDE2000 across a contiguous slice chunk of Lab pairs.
///
/// # Arguments
///
/// - `&[[f32; 3]]` - First Lab chunk.
/// - `&[[f32; 3]]` - Second Lab chunk.
/// - `&mut [f32]` - Output distance chunk.
pub(crate) fn ciede2000_chunk(lab_a: &[[f32; 3]], lab_b: &[[f32; 3]], out: &mut [f32]) {
    let hue_lut: &'static [(f32, f32); CIEDE2000_HUE_LEN] = ciede2000_hue_lut();
    for ((a, b), dst) in lab_a.iter().zip(lab_b.iter()).zip(out.iter_mut()) {
        *dst = ciede2000_fast_pair(*a, *b, hue_lut);
    }
}

/// Apply a transfer function across a contiguous `f32` chunk with LUT acceleration for all 10 curves.
///
/// # Arguments
///
/// - `&mut [f32]` - Mutable channel sample chunk.
/// - `TransferFunction` - Transfer curve to apply.
/// - `bool` - Decode to linear when `true`, encode from linear when `false`.
pub(crate) fn apply_transfer_chunk(values: &mut [f32], tf: TransferFunction, to_linear: bool) {
    match (tf, to_linear) {
        (TransferFunction::Srgb, true) => {
            let lut: &'static [f32; SRGB_DEC_LUT_LEN] = srgb_to_linear_f32_lut();
            for v in values.iter_mut() {
                *v = srgb_to_linear_f32_with_lut(lut, *v);
            }
        }
        (TransferFunction::Srgb, false) => {
            let lut: &'static [f32; SRGB_F32_LUT_LEN] = linear_to_srgb_f32_lut();
            for v in values.iter_mut() {
                *v = linear_to_srgb_f32_with_lut(lut, *v);
            }
        }
        (TransferFunction::SrgbExtended, true) => {
            let lut: &'static FloatBitLut = SRGB_EXT_DEC_LUT.get_or_init(|| {
                build_float_bit_lut(SRGB_EXT_DEC_MIN_BITS, SRGB_EXT_DEC_MAX_BITS, |x: f32| {
                    ColorMath::srgb_to_linear_extended(x)
                })
            });
            for v in values.iter_mut() {
                let x: f32 = *v;
                let ax: f32 = x.abs();
                *v = if ax <= 0.040_45 {
                    x / 12.92
                } else if let Some(y) = sample_float_bit_lut(lut, ax) {
                    if x < 0.0 { -y } else { y }
                } else {
                    ColorMath::srgb_to_linear_extended(x)
                };
            }
        }
        (TransferFunction::SrgbExtended, false) => {
            let lut: &'static FloatBitLut = SRGB_EXT_ENC_LUT.get_or_init(|| {
                build_float_bit_lut(SRGB_EXT_ENC_MIN_BITS, SRGB_EXT_ENC_MAX_BITS, |x: f32| {
                    ColorMath::linear_to_srgb_extended(x)
                })
            });
            for v in values.iter_mut() {
                let x: f32 = *v;
                let ax: f32 = x.abs();
                *v = if ax <= 0.003_130_8 {
                    x * 12.92
                } else if let Some(y) = sample_float_bit_lut(lut, ax) {
                    if x < 0.0 { -y } else { y }
                } else {
                    ColorMath::linear_to_srgb_extended(x)
                };
            }
        }
        (TransferFunction::PqSt2084, true) => {
            let lut: &'static UniformLut = PQ_DEC_LUT.get_or_init(|| {
                build_uniform_lut(0.0, 1.0, PQ_DEC_BUCKETS, |x: f32| {
                    transfer_to_linear(TransferFunction::PqSt2084, x)
                })
            });
            for v in values.iter_mut() {
                let x: f32 = *v;
                *v = if x <= 0.0 {
                    0.0
                } else if x >= 1.0 {
                    1.0
                } else if x.is_finite() {
                    sample_uniform_lut(lut, x)
                } else {
                    transfer_to_linear(TransferFunction::PqSt2084, x)
                };
            }
        }
        (TransferFunction::PqSt2084, false) => {
            let lut: &'static FloatBitLut = PQ_ENC_LUT.get_or_init(|| {
                build_float_bit_lut(PQ_ENC_MIN_BITS, PQ_ENC_MAX_BITS, |x: f32| {
                    transfer_from_linear(TransferFunction::PqSt2084, x)
                })
            });
            for v in values.iter_mut() {
                let x: f32 = *v;
                *v = if x <= 0.0 {
                    0.0
                } else if x >= 1.0 {
                    1.0
                } else if let Some(y) = sample_float_bit_lut(lut, x) {
                    y
                } else {
                    transfer_from_linear(TransferFunction::PqSt2084, x)
                };
            }
        }
        (TransferFunction::Hlg, true) => {
            let lut: &'static UniformLut = HLG_DEC_LUT.get_or_init(|| {
                build_uniform_lut(0.5, 1.0, TRANSFER_UNIFORM_BUCKETS, |x: f32| {
                    transfer_to_linear(TransferFunction::Hlg, x)
                })
            });
            for v in values.iter_mut() {
                let x: f32 = *v;
                *v = if x <= 0.0 {
                    0.0
                } else if x <= 0.5 {
                    x * x * (1.0 / 3.0)
                } else if x >= 1.0 {
                    1.0
                } else if x.is_finite() {
                    sample_uniform_lut(lut, x)
                } else {
                    transfer_to_linear(TransferFunction::Hlg, x)
                };
            }
        }
        (TransferFunction::Hlg, false) => {
            let lut: &'static UniformLut = HLG_ENC_LUT.get_or_init(|| {
                build_uniform_lut(HLG_ENC_CUT, 1.0, TRANSFER_UNIFORM_BUCKETS, |x: f32| {
                    transfer_from_linear(TransferFunction::Hlg, x)
                })
            });
            for v in values.iter_mut() {
                let x: f32 = *v;
                *v = if x <= 0.0 {
                    0.0
                } else if x <= HLG_ENC_CUT {
                    (3.0 * x).sqrt()
                } else if x >= 1.0 {
                    1.0
                } else if x.is_finite() {
                    sample_uniform_lut(lut, x)
                } else {
                    transfer_from_linear(TransferFunction::Hlg, x)
                };
            }
        }
        (TransferFunction::AdobeRgb22, true) => {
            let lut: &'static FloatBitLut = ADOBE_DEC_LUT.get_or_init(|| {
                build_float_bit_lut(ADOBE_DEC_MIN_BITS, ADOBE_DEC_MAX_BITS, |x: f32| {
                    transfer_to_linear(TransferFunction::AdobeRgb22, x)
                })
            });
            for v in values.iter_mut() {
                let x: f32 = *v;
                *v = if x <= 0.0 {
                    0.0
                } else if let Some(y) = sample_float_bit_lut(lut, x) {
                    y
                } else {
                    transfer_to_linear(TransferFunction::AdobeRgb22, x)
                };
            }
        }
        (TransferFunction::AdobeRgb22, false) => {
            let lut: &'static FloatBitLut = ADOBE_ENC_LUT.get_or_init(|| {
                build_float_bit_lut(ADOBE_ENC_MIN_BITS, ADOBE_ENC_MAX_BITS, |x: f32| {
                    transfer_from_linear(TransferFunction::AdobeRgb22, x)
                })
            });
            for v in values.iter_mut() {
                let x: f32 = *v;
                *v = if x <= 0.0 {
                    0.0
                } else if let Some(y) = sample_float_bit_lut(lut, x) {
                    y
                } else {
                    transfer_from_linear(TransferFunction::AdobeRgb22, x)
                };
            }
        }
        (TransferFunction::Rec709, true) => {
            let lut: &'static FloatBitLut = REC709_DEC_LUT.get_or_init(|| {
                build_float_bit_lut(REC709_DEC_MIN_BITS, REC709_DEC_MAX_BITS, |x: f32| {
                    transfer_to_linear(TransferFunction::Rec709, x)
                })
            });
            let cut: f32 = (4.5 * REC709_BETA) as f32;
            for v in values.iter_mut() {
                let x: f32 = *v;
                *v = if x <= 0.0 {
                    0.0
                } else if x < cut {
                    x * (1.0 / 4.5)
                } else if let Some(y) = sample_float_bit_lut(lut, x) {
                    y
                } else {
                    transfer_to_linear(TransferFunction::Rec709, x)
                };
            }
        }
        (TransferFunction::Rec709, false) => {
            let lut: &'static FloatBitLut = REC709_ENC_LUT.get_or_init(|| {
                build_float_bit_lut(REC709_ENC_MIN_BITS, REC709_ENC_MAX_BITS, |x: f32| {
                    transfer_from_linear(TransferFunction::Rec709, x)
                })
            });
            let cut: f32 = REC709_BETA as f32;
            for v in values.iter_mut() {
                let x: f32 = *v;
                *v = if x <= 0.0 {
                    0.0
                } else if x < cut {
                    4.5 * x
                } else if let Some(y) = sample_float_bit_lut(lut, x) {
                    y
                } else {
                    transfer_from_linear(TransferFunction::Rec709, x)
                };
            }
        }
        (TransferFunction::AcesCct, true) => {
            let lut: &'static UniformLut = ACESCCT_DEC_LUT.get_or_init(|| {
                build_uniform_lut(
                    ACESCCT_CUT_LOG as f32,
                    ACESCCT_DEC_MAX,
                    TRANSFER_UNIFORM_BUCKETS,
                    |x: f32| transfer_to_linear(TransferFunction::AcesCct, x),
                )
            });
            let cut: f32 = ACESCCT_CUT_LOG as f32;
            let inv_slope: f32 = (1.0 / ACESCCT_SLOPE) as f32;
            let offset: f32 = ACESCCT_OFFSET as f32;
            for v in values.iter_mut() {
                let x: f32 = *v;
                *v = if x <= cut {
                    (x - offset) * inv_slope
                } else if x <= ACESCCT_DEC_MAX {
                    sample_uniform_lut(lut, x)
                } else {
                    transfer_to_linear(TransferFunction::AcesCct, x)
                };
            }
        }
        (TransferFunction::AcesCct, false) => {
            let lut: &'static FloatBitLut = ACESCCT_ENC_LUT.get_or_init(|| {
                build_float_bit_lut(ACESCCT_ENC_MIN_BITS, ACESCCT_ENC_MAX_BITS, |x: f32| {
                    transfer_from_linear(TransferFunction::AcesCct, x)
                })
            });
            let cut: f32 = ACESCCT_CUT_LIN as f32;
            let slope: f32 = ACESCCT_SLOPE as f32;
            let offset: f32 = ACESCCT_OFFSET as f32;
            for v in values.iter_mut() {
                let x: f32 = *v;
                *v = if x <= cut {
                    slope * x + offset
                } else if let Some(y) = sample_float_bit_lut(lut, x) {
                    y
                } else {
                    transfer_from_linear(TransferFunction::AcesCct, x)
                };
            }
        }
        (TransferFunction::SonySLog3, true) => {
            let lut: &'static UniformLut = SLOG3_DEC_LUT.get_or_init(|| {
                build_uniform_lut(
                    SLOG3_CUT_LOG,
                    SLOG3_DEC_MAX,
                    TRANSFER_UNIFORM_BUCKETS,
                    |x: f32| transfer_to_linear(TransferFunction::SonySLog3, x),
                )
            });
            let lin_scale: f32 = (0.011_25 / (171.210_294_692_9 - 95.0)) as f32;
            for v in values.iter_mut() {
                let x: f32 = *v;
                *v = if x < SLOG3_CUT_LOG {
                    (x * 1023.0 - 95.0) * lin_scale
                } else if x <= SLOG3_DEC_MAX {
                    sample_uniform_lut(lut, x)
                } else {
                    transfer_to_linear(TransferFunction::SonySLog3, x)
                };
            }
        }
        (TransferFunction::SonySLog3, false) => {
            let lut: &'static FloatBitLut = SLOG3_ENC_LUT.get_or_init(|| {
                build_float_bit_lut(SLOG3_ENC_MIN_BITS, SLOG3_ENC_MAX_BITS, |x: f32| {
                    transfer_from_linear(TransferFunction::SonySLog3, x)
                })
            });
            let lin_slope: f32 = ((171.210_294_692_9 - 95.0) / 0.011_25 / 1023.0) as f32;
            let lin_off: f32 = (95.0 / 1023.0) as f32;
            for v in values.iter_mut() {
                let x: f32 = *v;
                *v = if x < 0.011_25 {
                    x * lin_slope + lin_off
                } else if let Some(y) = sample_float_bit_lut(lut, x) {
                    y
                } else {
                    transfer_from_linear(TransferFunction::SonySLog3, x)
                };
            }
        }
        (TransferFunction::ArriLogC3, true) => {
            let lut: &'static UniformLut = LOGC3_DEC_LUT.get_or_init(|| {
                build_uniform_lut(
                    LOGC3_CUT_LOG,
                    LOGC3_DEC_MAX,
                    TRANSFER_UNIFORM_BUCKETS,
                    |x: f32| transfer_to_linear(TransferFunction::ArriLogC3, x),
                )
            });
            let f_off: f32 = LOGC3_F as f32;
            let inv_e: f32 = (1.0 / LOGC3_E) as f32;
            for v in values.iter_mut() {
                let x: f32 = *v;
                *v = if x <= LOGC3_CUT_LOG {
                    (x - f_off) * inv_e
                } else if x <= LOGC3_DEC_MAX {
                    sample_uniform_lut(lut, x)
                } else {
                    transfer_to_linear(TransferFunction::ArriLogC3, x)
                };
            }
        }
        (TransferFunction::ArriLogC3, false) => {
            let lut: &'static FloatBitLut = LOGC3_ENC_LUT.get_or_init(|| {
                build_float_bit_lut(LOGC3_ENC_MIN_BITS, LOGC3_ENC_MAX_BITS, |x: f32| {
                    transfer_from_linear(TransferFunction::ArriLogC3, x)
                })
            });
            let cut: f32 = LOGC3_CUT as f32;
            let e_slope: f32 = LOGC3_E as f32;
            let f_off: f32 = LOGC3_F as f32;
            for v in values.iter_mut() {
                let x: f32 = *v;
                *v = if x <= cut {
                    e_slope * x + f_off
                } else if let Some(y) = sample_float_bit_lut(lut, x) {
                    y
                } else {
                    transfer_from_linear(TransferFunction::ArriLogC3, x)
                };
            }
        }
        (TransferFunction::ArriLogC4, true) => {
            let lut: &'static UniformLut = LOGC4_DEC_LUT.get_or_init(|| {
                build_uniform_lut(0.0, LOGC4_DEC_MAX, TRANSFER_UNIFORM_BUCKETS, |x: f32| {
                    transfer_to_linear(TransferFunction::ArriLogC4, x)
                })
            });
            let s_mul: f32 = LOGC4_S as f32;
            let t_off: f32 = LOGC4_T as f32;
            for v in values.iter_mut() {
                let x: f32 = *v;
                *v = if x < 0.0 {
                    x * s_mul + t_off
                } else if x <= LOGC4_DEC_MAX {
                    sample_uniform_lut(lut, x)
                } else {
                    transfer_to_linear(TransferFunction::ArriLogC4, x)
                };
            }
        }
        (TransferFunction::ArriLogC4, false) => {
            let lut: &'static FloatBitLut = LOGC4_ENC_LUT.get_or_init(|| {
                build_float_bit_lut(LOGC4_U_MIN_BITS, LOGC4_U_MAX_BITS, |u: f32| {
                    (((f64::from(u).log2() - 6.0) / 14.0) * LOGC4_B + LOGC4_C) as f32
                })
            });
            let cut: f32 = LOGC4_T as f32;
            let inv_s: f32 = (1.0 / LOGC4_S) as f32;
            let a_mul: f32 = LOGC4_A as f32;
            for v in values.iter_mut() {
                let x: f32 = *v;
                *v = if x < cut {
                    (x - cut) * inv_s
                } else {
                    let u: f32 = a_mul * x + 64.0;
                    if let Some(y) = sample_float_bit_lut(lut, u) {
                        y
                    } else {
                        transfer_from_linear(TransferFunction::ArriLogC4, x)
                    }
                };
            }
        }
    }
}

/// Return the 3x3 matrix converting a working color space into linear sRGB.
///
/// # Arguments
///
/// - `WorkingColorSpace` - Source working color space.
///
/// # Returns
///
/// - `[[f32; 3]; 3]` - Row-major conversion matrix.
pub(crate) fn working_space_to_srgb_matrix(space: WorkingColorSpace) -> [[f32; 3]; 3] {
    match space {
        WorkingColorSpace::LinearSrgb => IDENTITY_MAT3,
        WorkingColorSpace::DisplayP3 => DISPLAY_P3_TO_SRGB,
        WorkingColorSpace::AdobeRgb => ADOBE_RGB_TO_SRGB,
        WorkingColorSpace::AcesCg => ACESCG_TO_SRGB,
        WorkingColorSpace::Rec2020 => REC2020_TO_SRGB,
    }
}

/// Return the 3x3 matrix converting linear sRGB into a working color space.
///
/// # Arguments
///
/// - `WorkingColorSpace` - Target working color space.
///
/// # Returns
///
/// - `[[f32; 3]; 3]` - Row-major conversion matrix.
pub(crate) fn working_space_from_srgb_matrix(space: WorkingColorSpace) -> [[f32; 3]; 3] {
    match space {
        WorkingColorSpace::LinearSrgb => IDENTITY_MAT3,
        WorkingColorSpace::DisplayP3 => SRGB_TO_DISPLAY_P3,
        WorkingColorSpace::AdobeRgb => SRGB_TO_ADOBE_RGB,
        WorkingColorSpace::AcesCg => SRGB_TO_ACESCG,
        WorkingColorSpace::Rec2020 => SRGB_TO_REC2020,
    }
}

/// Evaluate Stephen Hill's ACES RRT+ODT rational polynomial curve on one AP1 channel.
///
/// # Arguments
///
/// - `f32` - Non-negative AP1 linear channel value.
///
/// # Returns
///
/// - `f32` - Tone-mapped AP1 channel value.
pub(crate) fn aces_rrt_odt_channel(value: f32) -> f32 {
    if value.is_nan() || value <= 0.0 {
        return 0.0;
    }
    if value >= 1.0e18 {
        return 1.0 / 0.983_729;
    }
    let a: f32 = value * (value + 0.024_578_6) - 0.000_090_537;
    let b: f32 = value * (0.983_729 * value + 0.432_951) + 0.238_081;
    a / b
}

/// Evaluate Benjamin Wrensch's 6th-order polynomial AgX default contrast sigmoid on `[0, 1]`.
///
/// # Arguments
///
/// - `f32` - Normalized log2 AgX channel value in `[0, 1]`.
///
/// # Returns
///
/// - `f32` - Sigmoid-mapped display-encoded value.
pub(crate) fn agx_contrast_channel(x: f32) -> f32 {
    let p: f32 =
        (((((15.5 * x - 40.14) * x + 31.96) * x - 6.868) * x + 0.4298) * x + 0.1191) * x - 0.00232;
    p.clamp(0.0, 1.0)
}

/// Evaluate McCamy's cubic approximation for correlated color temperature from CIE 1931 `xy`.
///
/// # Arguments
///
/// - `f64` - CIE 1931 `x` chromaticity coordinate.
/// - `f64` - CIE 1931 `y` chromaticity coordinate.
///
/// # Returns
///
/// - `f64` - Estimated correlated color temperature in Kelvin.
pub(crate) fn cct_mccamy(x: f64, y: f64) -> f64 {
    let denom: f64 = 0.1858 - y;
    if denom.abs() <= 1.0e-9 {
        return 6504.0;
    }
    let n: f64 = (x - 0.3320) / denom;
    ((449.0 * n + 3525.0) * n + 6823.3) * n + 5520.33
}

/// Evaluate Hernandez-Andres et al. (1999) exponential CCT approximation for high color temperatures.
///
/// # Arguments
///
/// - `f64` - CIE 1931 `x` chromaticity coordinate.
/// - `f64` - CIE 1931 `y` chromaticity coordinate.
///
/// # Returns
///
/// - `f64` - Estimated correlated color temperature in Kelvin.
pub(crate) fn cct_hernandez(x: f64, y: f64) -> f64 {
    let denom: f64 = y - 0.1735;
    if denom.abs() <= 1.0e-9 {
        return 6504.0;
    }
    let n: f64 = (x - 0.3366) / denom;
    let t: f64 = -949.863_15
        + 6_253.803_38 * (-n / 0.921_59).exp()
        + 28.705_99 * (-n / 0.200_39).exp()
        + 0.000_04 * (-n / 0.071_25).exp();
    if t > 50_000.0 {
        let denom2: f64 = y - 0.1691;
        if denom2.abs() <= 1.0e-9 {
            return 50_000.0;
        }
        let n2: f64 = (x - 0.3356) / denom2;
        36_284.489_53 + 0.002_28 * (-n2 / 0.078_61).exp() + 5.4535e-36 * (-n2 / 0.015_43).exp()
    } else {
        t
    }
}

/// Check whether an RGB triplet lies within `[0, 1]^3` up to tolerance `eps`.
///
/// # Arguments
///
/// - `[f32; 3]` - RGB triplet to test.
/// - `f32` - Non-negative boundary tolerance.
///
/// # Returns
///
/// - `bool` - `true` when all three channels are in `[-eps, 1 + eps]`.
pub(crate) fn rgb_in_unit_cube(rgb: [f32; 3], eps: f32) -> bool {
    let lo: f32 = -eps;
    let hi: f32 = 1.0 + eps;
    (lo..=hi).contains(&rgb[0]) && (lo..=hi).contains(&rgb[1]) && (lo..=hi).contains(&rgb[2])
}

/// Evaluate exact 6-simplex tetrahedral interpolation inside a `.cube`-ordered 3D LUT (`R` fastest).
///
/// # Arguments
///
/// - `&[[f32; 3]]` - Flattened 3D LUT lattice entries (`size^3` elements, `idx = (b * size + g) * size + r`).
/// - `usize` - Lattice edge dimension (`>= 2`).
/// - `[f32; 3]` - Normalized RGB coordinates in `[0, 1]`.
///
/// # Returns
///
/// - `[f32; 3]` - Tetrahedrally interpolated RGB output.
pub(crate) fn sample_lut_3d_tetrahedral_inner(
    lut: &[[f32; 3]],
    size: usize,
    rgb: [f32; 3],
) -> [f32; 3] {
    let needed: usize = size.saturating_mul(size).saturating_mul(size);
    if size < 2 || lut.len() < needed {
        return rgb;
    }
    let max_cell: usize = size - 2;
    let scale: f32 = (size - 1) as f32;
    let r_in: f32 = if rgb[0] > 0.0 { rgb[0].min(1.0) } else { 0.0 };
    let g_in: f32 = if rgb[1] > 0.0 { rgb[1].min(1.0) } else { 0.0 };
    let b_in: f32 = if rgb[2] > 0.0 { rgb[2].min(1.0) } else { 0.0 };
    let rf: f32 = r_in * scale;
    let gf: f32 = g_in * scale;
    let bf: f32 = b_in * scale;
    let r0: usize = (rf as usize).min(max_cell);
    let g0: usize = (gf as usize).min(max_cell);
    let b0: usize = (bf as usize).min(max_cell);
    let dr: f32 = rf - r0 as f32;
    let dg: f32 = gf - g0 as f32;
    let db: f32 = bf - b0 as f32;
    let stride_g: usize = size;
    let stride_b: usize = size * size;
    let base: usize = b0 * stride_b + g0 * stride_g + r0;
    let c000: [f32; 3] = lut[base];
    let c111: [f32; 3] = lut[base + stride_b + stride_g + 1];
    let (v1, v2, w1, w2, w3): ([f32; 3], [f32; 3], f32, f32, f32) = if dr >= dg {
        if dg >= db {
            (lut[base + 1], lut[base + stride_g + 1], dr, dg, db)
        } else if dr >= db {
            (lut[base + 1], lut[base + stride_b + 1], dr, db, dg)
        } else {
            (lut[base + stride_b], lut[base + stride_b + 1], db, dr, dg)
        }
    } else if db > dg {
        (
            lut[base + stride_b],
            lut[base + stride_b + stride_g],
            db,
            dg,
            dr,
        )
    } else if db > dr {
        (
            lut[base + stride_g],
            lut[base + stride_b + stride_g],
            dg,
            db,
            dr,
        )
    } else {
        (lut[base + stride_g], lut[base + stride_g + 1], dg, dr, db)
    };
    [
        c000[0] + w1 * (v1[0] - c000[0]) + w2 * (v2[0] - v1[0]) + w3 * (c111[0] - v2[0]),
        c000[1] + w1 * (v1[1] - c000[1]) + w2 * (v2[1] - v1[1]) + w3 * (c111[1] - v2[1]),
        c000[2] + w1 * (v1[2] - c000[2]) + w2 * (v2[2] - v1[2]) + w3 * (c111[2] - v2[2]),
    ]
}

/// Apply a `.cube`-ordered 3D LUT across an RGBA pixel chunk using single-bounds-check tetrahedral lookup.
///
/// # Arguments
///
/// - `&[[f32; 3]]` - Pre-validated 3D LUT lattice (`len == size^3`).
/// - `usize` - Lattice edge dimension (`>= 2`).
/// - `&mut [[f32; 4]]` - Mutable RGBA pixel chunk (alpha preserved).
pub(crate) fn sample_lut_3d_tetrahedral_chunk(
    lut: &[[f32; 3]],
    size: usize,
    pixels: &mut [[f32; 4]],
) {
    let max_cell: usize = size - 2;
    let scale: f32 = (size - 1) as f32;
    let stride_g: usize = size;
    let stride_b: usize = size * size;
    let diag: usize = stride_b + stride_g + 1;
    let span: usize = diag + 1;
    for px in pixels.iter_mut() {
        let r_in: f32 = if px[0] > 0.0 { px[0].min(1.0) } else { 0.0 };
        let g_in: f32 = if px[1] > 0.0 { px[1].min(1.0) } else { 0.0 };
        let b_in: f32 = if px[2] > 0.0 { px[2].min(1.0) } else { 0.0 };
        let rf: f32 = r_in * scale;
        let gf: f32 = g_in * scale;
        let bf: f32 = b_in * scale;
        let r0: usize = (rf as usize).min(max_cell);
        let g0: usize = (gf as usize).min(max_cell);
        let b0: usize = (bf as usize).min(max_cell);
        let dr: f32 = rf - r0 as f32;
        let dg: f32 = gf - g0 as f32;
        let db: f32 = bf - b0 as f32;
        let base: usize = b0 * stride_b + g0 * stride_g + r0;
        let cell: &[[f32; 3]] = &lut[base..base + span];
        let c000: [f32; 3] = cell[0];
        let c111: [f32; 3] = cell[diag];
        let (v1, v2, w1, w2, w3): ([f32; 3], [f32; 3], f32, f32, f32) = if dr >= dg {
            if dg >= db {
                (cell[1], cell[stride_g + 1], dr, dg, db)
            } else if dr >= db {
                (cell[1], cell[stride_b + 1], dr, db, dg)
            } else {
                (cell[stride_b], cell[stride_b + 1], db, dr, dg)
            }
        } else if db > dg {
            (cell[stride_b], cell[stride_b + stride_g], db, dg, dr)
        } else if db > dr {
            (cell[stride_g], cell[stride_b + stride_g], dg, db, dr)
        } else {
            (cell[stride_g], cell[stride_g + 1], dg, dr, db)
        };
        px[0] = c000[0] + w1 * (v1[0] - c000[0]) + w2 * (v2[0] - v1[0]) + w3 * (c111[0] - v2[0]);
        px[1] = c000[1] + w1 * (v1[1] - c000[1]) + w2 * (v2[1] - v1[1]) + w3 * (c111[1] - v2[1]);
        px[2] = c000[2] + w1 * (v1[2] - c000[2]) + w2 * (v2[2] - v1[2]) + w3 * (c111[2] - v2[2]);
    }
}

/// Return the cached 4097-entry `(cos, sin)` lookup table over `[0, 360]` degrees for batch OKLCh decode.
///
/// # Returns
///
/// - `&'static [(f32, f32); OKLCH_TRIG_LEN]` - Precomputed `(cos_h, sin_h)` entries.
fn oklch_trig_lut() -> &'static [(f32, f32); OKLCH_TRIG_LEN] {
    OKLCH_TRIG_LUT
        .get_or_init(|| {
            let mut entries: Box<[(f32, f32); OKLCH_TRIG_LEN]> =
                Box::new([(0.0, 0.0); OKLCH_TRIG_LEN]);
            let step: f64 = 2.0 * consts::PI / OKLCH_TRIG_BUCKETS as f64;
            for (i, slot) in entries.iter_mut().enumerate() {
                let (s, c): (f64, f64) = (step * i as f64).sin_cos();
                *slot = (c as f32, s as f32);
            }
            entries[OKLCH_TRIG_BUCKETS] = (1.0, 0.0);
            entries
        })
        .as_ref()
}

/// Convert a chunk of linear sRGB triplets to CIE 1931 `[x, y]` chromaticity coordinates in 4-wide planar SIMD.
///
/// # Arguments
///
/// - `&[[f32; 3]]` - Input linear sRGB slice.
/// - `&mut [[f32; 2]]` - Output CIE 1931 `[x, y]` slice.
pub(crate) fn cie_1931_xy_chunk(rgb: &[[f32; 3]], out: &mut [[f32; 2]]) {
    let m00: f32 = SRGB_TO_XYZ[0][0];
    let m01: f32 = SRGB_TO_XYZ[0][1];
    let m02: f32 = SRGB_TO_XYZ[0][2];
    let m10: f32 = SRGB_TO_XYZ[1][0];
    let m11: f32 = SRGB_TO_XYZ[1][1];
    let m12: f32 = SRGB_TO_XYZ[1][2];
    let m20: f32 = SRGB_TO_XYZ[2][0];
    let m21: f32 = SRGB_TO_XYZ[2][1];
    let m22: f32 = SRGB_TO_XYZ[2][2];
    let (src_q, src_rem): (&[[[f32; 3]; 4]], &[[f32; 3]]) = rgb.as_chunks::<4>();
    let (dst_q, dst_rem): (&mut [[[f32; 2]; 4]], &mut [[f32; 2]]) = out.as_chunks_mut::<4>();
    for (s_q, d_q) in src_q.iter().zip(dst_q.iter_mut()) {
        let r: [f32; 4] = [s_q[0][0], s_q[1][0], s_q[2][0], s_q[3][0]];
        let g: [f32; 4] = [s_q[0][1], s_q[1][1], s_q[2][1], s_q[3][1]];
        let b: [f32; 4] = [s_q[0][2], s_q[1][2], s_q[2][2], s_q[3][2]];
        let mut ox: [f32; 4] = [0.0; 4];
        let mut oy: [f32; 4] = [0.0; 4];
        for i in 0..4 {
            let x: f32 = m00 * r[i] + m01 * g[i] + m02 * b[i];
            let y: f32 = m10 * r[i] + m11 * g[i] + m12 * b[i];
            let z: f32 = m20 * r[i] + m21 * g[i] + m22 * b[i];
            let sum: f32 = x + y + z;
            let ok: bool = sum.abs() <= f32::MAX && sum > 1.0e-7;
            let inv: f32 = if ok { 1.0 / sum } else { 0.0 };
            let cx: f32 = x * inv;
            let cy: f32 = y * inv;
            let valid: bool = ok && cx.abs() <= f32::MAX && cy.abs() <= f32::MAX;
            ox[i] = if valid { cx } else { D65_XY[0] };
            oy[i] = if valid { cy } else { D65_XY[1] };
        }
        d_q[0] = [ox[0], oy[0]];
        d_q[1] = [ox[1], oy[1]];
        d_q[2] = [ox[2], oy[2]];
        d_q[3] = [ox[3], oy[3]];
    }
    for (s, d) in src_rem.iter().zip(dst_rem.iter_mut()) {
        *d = ColorMath::cie_1931_xy(*s);
    }
}

/// Convert one OKLab triplet to polar OKLCh `[L, C, H_deg(0..360)]` using range-reduced `atan2`.
///
/// # Arguments
///
/// - `[f32; 3]` - OKLab triplet `[L, a, b]`.
///
/// # Returns
///
/// - `[f32; 3]` - Polar OKLCh triplet `[L, C, H_deg]`.
fn oklab_to_oklch_fast(lab: [f32; 3]) -> [f32; 3] {
    let a: f32 = lab[1];
    let b: f32 = lab[2];
    let peak: f32 = a.abs().max(b.abs());
    let c: f32 = if peak.is_finite() && peak < 1.0e18 {
        (a * a + b * b).sqrt()
    } else {
        a.hypot(b)
    };
    let h: f32 = if !c.is_finite() || c <= 1.0e-7 {
        0.0
    } else {
        fast_atan2_deg_pos(f64::from(b), f64::from(a)) as f32
    };
    [lab[0], c, h]
}

/// Convert a contiguous slice of linear sRGB triplets to polar OKLCh `[L, C, H_deg]` in 4-pixel quads.
///
/// # Arguments
///
/// - `&[[f32; 3]]` - Source linear sRGB slice.
/// - `&mut [[f32; 3]]` - Destination OKLCh slice.
pub(crate) fn linear_to_oklch_chunk(src: &[[f32; 3]], dst: &mut [[f32; 3]]) {
    let (src_q, src_rem): (&[[[f32; 3]; 4]], &[[f32; 3]]) = src.as_chunks::<4>();
    let (dst_q, dst_rem): (&mut [[[f32; 3]; 4]], &mut [[f32; 3]]) = dst.as_chunks_mut::<4>();
    for (s_q, d_q) in src_q.iter().zip(dst_q.iter_mut()) {
        let r: [f32; 4] = [s_q[0][0], s_q[1][0], s_q[2][0], s_q[3][0]];
        let g: [f32; 4] = [s_q[0][1], s_q[1][1], s_q[2][1], s_q[3][1]];
        let b: [f32; 4] = [s_q[0][2], s_q[1][2], s_q[2][2], s_q[3][2]];
        let mut l: [f32; 4] = [0.0; 4];
        let mut m: [f32; 4] = [0.0; 4];
        let mut s: [f32; 4] = [0.0; 4];
        for i in 0..4 {
            l[i] = 0.412_221_46 * r[i] + 0.536_332_55 * g[i] + 0.051_445_995 * b[i];
            m[i] = 0.211_903_5 * r[i] + 0.680_699_5 * g[i] + 0.107_396_96 * b[i];
            s[i] = 0.088_302_46 * r[i] + 0.281_718_84 * g[i] + 0.629_978_7 * b[i];
        }
        let l_: [f32; 4] = fast_cbrt_quad(l);
        let m_: [f32; 4] = fast_cbrt_quad(m);
        let s_: [f32; 4] = fast_cbrt_quad(s);
        for i in 0..4 {
            let out_l: f32 = 0.210_454_26 * l_[i] + 0.793_617_8 * m_[i] - 0.004_072_047 * s_[i];
            let out_a: f32 = 1.977_998_5 * l_[i] - 2.428_592_2 * m_[i] + 0.450_593_7 * s_[i];
            let out_b: f32 = 0.025_904_037 * l_[i] + 0.782_771_77 * m_[i] - 0.808_675_77 * s_[i];
            d_q[i] = oklab_to_oklch_fast([out_l, out_a, out_b]);
        }
    }
    for (s, d) in src_rem.iter().zip(dst_rem.iter_mut()) {
        *d = oklab_to_oklch_fast(linear_to_oklab_fast(*s));
    }
}

/// Evaluate `(cos(h_deg), sin(h_deg))` via the cached 4097-entry L1 LUT with exact fallback on non-finite angles.
///
/// # Arguments
///
/// - `&[(f32, f32); OKLCH_TRIG_LEN]` - Precomputed `(cos, sin)` lookup table.
/// - `f32` - Hue angle in degrees.
///
/// # Returns
///
/// - `(f32, f32)` - Pair `(cos_h, sin_h)`.
fn sample_oklch_cos_sin(lut: &[(f32, f32); OKLCH_TRIG_LEN], h_deg: f32) -> (f32, f32) {
    let wrapped: f32 = if (0.0..360.0).contains(&h_deg) {
        h_deg
    } else if h_deg.is_finite() {
        h_deg.rem_euclid(360.0)
    } else {
        let (s, c): (f32, f32) = h_deg.to_radians().sin_cos();
        return (c, s);
    };
    let scaled: f32 = wrapped * OKLCH_TRIG_SCALE;
    let idx: usize = (scaled as usize).min(OKLCH_TRIG_BUCKETS - 1);
    let frac: f32 = scaled - idx as f32;
    let (c0, s0): (f32, f32) = lut[idx];
    let (c1, s1): (f32, f32) = lut[idx + 1];
    (c0 + (c1 - c0) * frac, s0 + (s1 - s0) * frac)
}

/// Convert a contiguous slice of polar OKLCh `[L, C, H_deg]` triplets back to linear sRGB in 4-pixel quads.
///
/// # Arguments
///
/// - `&[[f32; 3]]` - Source polar OKLCh slice.
/// - `&mut [[f32; 3]]` - Destination linear sRGB slice.
pub(crate) fn oklch_to_linear_chunk(src: &[[f32; 3]], dst: &mut [[f32; 3]]) {
    let lut: &'static [(f32, f32); OKLCH_TRIG_LEN] = oklch_trig_lut();
    let (src_q, src_rem): (&[[[f32; 3]; 4]], &[[f32; 3]]) = src.as_chunks::<4>();
    let (dst_q, dst_rem): (&mut [[[f32; 3]; 4]], &mut [[f32; 3]]) = dst.as_chunks_mut::<4>();
    for (s_q, d_q) in src_q.iter().zip(dst_q.iter_mut()) {
        let mut ll: [f32; 4] = [0.0; 4];
        let mut aa: [f32; 4] = [0.0; 4];
        let mut bb: [f32; 4] = [0.0; 4];
        for i in 0..4 {
            let (cos_h, sin_h): (f32, f32) = sample_oklch_cos_sin(lut, s_q[i][2]);
            ll[i] = s_q[i][0];
            aa[i] = s_q[i][1] * cos_h;
            bb[i] = s_q[i][1] * sin_h;
        }
        let mut out_r: [f32; 4] = [0.0; 4];
        let mut out_g: [f32; 4] = [0.0; 4];
        let mut out_b: [f32; 4] = [0.0; 4];
        for i in 0..4 {
            let l_: f32 = ll[i] + 0.396_337_78 * aa[i] + 0.215_803_76 * bb[i];
            let m_: f32 = ll[i] - 0.105_561_346 * aa[i] - 0.063_854_17 * bb[i];
            let s_: f32 = ll[i] - 0.089_484_18 * aa[i] - 1.291_485_5 * bb[i];
            let l: f32 = l_ * l_ * l_;
            let m: f32 = m_ * m_ * m_;
            let s: f32 = s_ * s_ * s_;
            out_r[i] = 4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s;
            out_g[i] = -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s;
            out_b[i] = -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s;
        }
        d_q[0] = [out_r[0], out_g[0], out_b[0]];
        d_q[1] = [out_r[1], out_g[1], out_b[1]];
        d_q[2] = [out_r[2], out_g[2], out_b[2]];
        d_q[3] = [out_r[3], out_g[3], out_b[3]];
    }
    for (s, d) in src_rem.iter().zip(dst_rem.iter_mut()) {
        let (cos_h, sin_h): (f32, f32) = sample_oklch_cos_sin(lut, s[2]);
        *d = oklab_to_linear_fast([s[0], s[1] * cos_h, s[1] * sin_h]);
    }
}

/// Apply a row-major 3x3 linear color matrix across an RGBA chunk in 4-pixel planar quads, preserving alpha.
///
/// # Arguments
///
/// - `&mut [[f32; 4]]` - Mutable RGBA pixel chunk.
/// - `[[f32; 3]; 3]` - Row-major 3x3 color transform matrix.
pub(crate) fn apply_matrix_3x3_rgba_chunk(pixels: &mut [[f32; 4]], matrix: [[f32; 3]; 3]) {
    let m00: f32 = matrix[0][0];
    let m01: f32 = matrix[0][1];
    let m02: f32 = matrix[0][2];
    let m10: f32 = matrix[1][0];
    let m11: f32 = matrix[1][1];
    let m12: f32 = matrix[1][2];
    let m20: f32 = matrix[2][0];
    let m21: f32 = matrix[2][1];
    let m22: f32 = matrix[2][2];
    let (quads, rem): (&mut [[[f32; 4]; 4]], &mut [[f32; 4]]) = pixels.as_chunks_mut::<4>();
    for q in quads.iter_mut() {
        let r: [f32; 4] = [q[0][0], q[1][0], q[2][0], q[3][0]];
        let g: [f32; 4] = [q[0][1], q[1][1], q[2][1], q[3][1]];
        let b: [f32; 4] = [q[0][2], q[1][2], q[2][2], q[3][2]];
        let mut nr: [f32; 4] = [0.0; 4];
        let mut ng: [f32; 4] = [0.0; 4];
        let mut nb: [f32; 4] = [0.0; 4];
        for i in 0..4 {
            nr[i] = m00 * r[i] + m01 * g[i] + m02 * b[i];
            ng[i] = m10 * r[i] + m11 * g[i] + m12 * b[i];
            nb[i] = m20 * r[i] + m21 * g[i] + m22 * b[i];
        }
        q[0][0] = nr[0];
        q[0][1] = ng[0];
        q[0][2] = nb[0];
        q[1][0] = nr[1];
        q[1][1] = ng[1];
        q[1][2] = nb[1];
        q[2][0] = nr[2];
        q[2][1] = ng[2];
        q[2][2] = nb[2];
        q[3][0] = nr[3];
        q[3][1] = ng[3];
        q[3][2] = nb[3];
    }
    for px in rem.iter_mut() {
        let r: f32 = px[0];
        let g: f32 = px[1];
        let b: f32 = px[2];
        px[0] = m00 * r + m01 * g + m02 * b;
        px[1] = m10 * r + m11 * g + m12 * b;
        px[2] = m20 * r + m21 * g + m22 * b;
    }
}

/// Evaluate one linearly interpolated 1D shaper LUT sample over `[domain_min, domain_max]` with NaN/Inf clamping.
///
/// # Arguments
///
/// - `&[f32]` - 1D lookup table slice (`len >= 2`).
/// - `f32` - Input scalar channel value.
/// - `f64` - Finite lower domain bound.
/// - `f64` - Finite upper domain bound (`domain_max > domain_min`).
/// - `f64` - Precomputed `(lut.len() - 1) / (domain_max - domain_min)`.
///
/// # Returns
///
/// - `f32` - Linearly interpolated LUT output clamped to endpoint entries.
fn sample_tone_lut_1d_val(lut: &[f32], v: f32, d_min: f64, d_max: f64, scale: f64) -> f32 {
    let v_d: f64 = f64::from(v);
    if v_d.is_nan() || v_d <= d_min {
        return lut[0];
    }
    if v_d >= d_max {
        return lut[lut.len() - 1];
    }
    let pos: f64 = (v_d - d_min) * scale;
    let idx: usize = (pos as usize).min(lut.len() - 2);
    let frac: f64 = (pos - idx as f64).clamp(0.0, 1.0);
    let y0: f64 = f64::from(lut[idx]);
    let y1: f64 = f64::from(lut[idx + 1]);
    (y0 + (y1 - y0) * frac) as f32
}

/// Apply a single optional 1D shaper LUT channel across an RGBA chunk handling empty and 1-entry tables.
///
/// # Arguments
///
/// - `&mut [[f32; 4]]` - Mutable RGBA pixel chunk.
/// - `usize` - Channel index (`0..3`).
/// - `&[f32]` - Channel lookup table slice.
/// - `f64` - Lower domain bound.
/// - `f64` - Upper domain bound.
fn apply_tone_lut_1d_channel(
    pixels: &mut [[f32; 4]],
    ch: usize,
    lut: &[f32],
    d_min: f64,
    d_max: f64,
) {
    if lut.is_empty() {
        return;
    }
    if lut.len() == 1 {
        let constant: f32 = lut[0];
        for px in pixels.iter_mut() {
            px[ch] = constant;
        }
        return;
    }
    let scale: f64 = (lut.len() - 1) as f64 / (d_max - d_min);
    for px in pixels.iter_mut() {
        px[ch] = sample_tone_lut_1d_val(lut, px[ch], d_min, d_max, scale);
    }
}

/// Apply per-channel 1D interpolated shaper LUTs across an RGBA chunk, preserving alpha bit-for-bit.
///
/// # Arguments
///
/// - `&mut [[f32; 4]]` - Mutable RGBA pixel chunk.
/// - `&[f32]` - Red channel 1D LUT.
/// - `&[f32]` - Green channel 1D LUT.
/// - `&[f32]` - Blue channel 1D LUT.
/// - `(f64, f64)` - Validated `(domain_min, domain_max)` bounds.
pub(crate) fn apply_tone_lut_1d_rgba_chunk(
    pixels: &mut [[f32; 4]],
    lut_r: &[f32],
    lut_g: &[f32],
    lut_b: &[f32],
    domain: (f64, f64),
) {
    let (d_min, d_max): (f64, f64) = domain;
    if lut_r.len() >= 2 && lut_g.len() >= 2 && lut_b.len() >= 2 {
        let span: f64 = d_max - d_min;
        let inv_span: f64 = 1.0 / span;
        let scale_r: f64 = (lut_r.len() - 1) as f64 * inv_span;
        let scale_g: f64 = (lut_g.len() - 1) as f64 * inv_span;
        let scale_b: f64 = (lut_b.len() - 1) as f64 * inv_span;
        let domain_ok: bool = (1.0e-18..=1.0e18).contains(&span) && d_min.abs() <= 1.0e18;
        let scales_ok: bool = scale_r <= 1.0e18 && scale_g <= 1.0e18 && scale_b <= 1.0e18;
        let use_f32: bool = domain_ok && scales_ok;
        if use_f32 {
            let dmin_f: f32 = d_min as f32;
            let dmax_f: f32 = d_max as f32;
            let sr: f32 = scale_r as f32;
            let sg: f32 = scale_g as f32;
            let sb: f32 = scale_b as f32;
            let max_r: usize = lut_r.len() - 2;
            let max_g: usize = lut_g.len() - 2;
            let max_b: usize = lut_b.len() - 2;
            let last_r: f32 = lut_r[lut_r.len() - 1];
            let last_g: f32 = lut_g[lut_g.len() - 1];
            let last_b: f32 = lut_b[lut_b.len() - 1];
            let first_r: f32 = lut_r[0];
            let first_g: f32 = lut_g[0];
            let first_b: f32 = lut_b[0];
            let (quads, rem): (&mut [[[f32; 4]; 4]], &mut [[f32; 4]]) = pixels.as_chunks_mut::<4>();
            for q in quads.iter_mut() {
                for px in q.iter_mut() {
                    let vr: f32 = px[0];
                    px[0] = if vr >= dmax_f {
                        last_r
                    } else if vr > dmin_f {
                        let pos: f32 = (vr - dmin_f) * sr;
                        let idx: usize = (pos as usize).min(max_r);
                        let frac: f32 = (pos - idx as f32).clamp(0.0, 1.0);
                        lut_r[idx] + (lut_r[idx + 1] - lut_r[idx]) * frac
                    } else {
                        first_r
                    };
                    let vg: f32 = px[1];
                    px[1] = if vg >= dmax_f {
                        last_g
                    } else if vg > dmin_f {
                        let pos: f32 = (vg - dmin_f) * sg;
                        let idx: usize = (pos as usize).min(max_g);
                        let frac: f32 = (pos - idx as f32).clamp(0.0, 1.0);
                        lut_g[idx] + (lut_g[idx + 1] - lut_g[idx]) * frac
                    } else {
                        first_g
                    };
                    let vb: f32 = px[2];
                    px[2] = if vb >= dmax_f {
                        last_b
                    } else if vb > dmin_f {
                        let pos: f32 = (vb - dmin_f) * sb;
                        let idx: usize = (pos as usize).min(max_b);
                        let frac: f32 = (pos - idx as f32).clamp(0.0, 1.0);
                        lut_b[idx] + (lut_b[idx + 1] - lut_b[idx]) * frac
                    } else {
                        first_b
                    };
                }
            }
            for px in rem.iter_mut() {
                px[0] = sample_tone_lut_1d_val(lut_r, px[0], d_min, d_max, scale_r);
                px[1] = sample_tone_lut_1d_val(lut_g, px[1], d_min, d_max, scale_g);
                px[2] = sample_tone_lut_1d_val(lut_b, px[2], d_min, d_max, scale_b);
            }
        } else {
            for px in pixels.iter_mut() {
                px[0] = sample_tone_lut_1d_val(lut_r, px[0], d_min, d_max, scale_r);
                px[1] = sample_tone_lut_1d_val(lut_g, px[1], d_min, d_max, scale_g);
                px[2] = sample_tone_lut_1d_val(lut_b, px[2], d_min, d_max, scale_b);
            }
        }
        return;
    }
    apply_tone_lut_1d_channel(pixels, 0, lut_r, d_min, d_max);
    apply_tone_lut_1d_channel(pixels, 1, lut_g, d_min, d_max);
    apply_tone_lut_1d_channel(pixels, 2, lut_b, d_min, d_max);
}

/// Sanitize a linear RGB channel for Lab/CIEDE2000 QA metrics (`NaN`/`±Inf` -> `0.0`, clamped to `[0, 1e15]`).
///
/// # Arguments
///
/// - `f32` - Raw linear channel sample.
///
/// # Returns
///
/// - `f32` - Finite non-negative bounded linear sample.
fn sanitize_qa_rgb(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0e15)
    } else {
        0.0
    }
}

/// Convert 4 linear RGB pixels to CIE Lab `[L*, a*, b*]` in parallel using 4-wide `fast_cbrt_quad`.
///
/// # Arguments
///
/// - `[f32; 4]` - Sanitized red channel quad.
/// - `[f32; 4]` - Sanitized green channel quad.
/// - `[f32; 4]` - Sanitized blue channel quad.
///
/// # Returns
///
/// - `[[f32; 3]; 4]` - Four CIE Lab triplets under D65.
fn linear_rgb_quad_to_lab(r: [f32; 4], g: [f32; 4], b: [f32; 4]) -> [[f32; 3]; 4] {
    let inv_xn: f32 = 1.0 / D65_X;
    let inv_yn: f32 = 1.0 / D65_Y;
    let inv_zn: f32 = 1.0 / D65_Z;
    let mut xn: [f32; 4] = [0.0; 4];
    let mut yn: [f32; 4] = [0.0; 4];
    let mut zn: [f32; 4] = [0.0; 4];
    for i in 0..4 {
        xn[i] = (SRGB_TO_XYZ[0][0] * r[i] + SRGB_TO_XYZ[0][1] * g[i] + SRGB_TO_XYZ[0][2] * b[i])
            * inv_xn;
        yn[i] = (SRGB_TO_XYZ[1][0] * r[i] + SRGB_TO_XYZ[1][1] * g[i] + SRGB_TO_XYZ[1][2] * b[i])
            * inv_yn;
        zn[i] = (SRGB_TO_XYZ[2][0] * r[i] + SRGB_TO_XYZ[2][1] * g[i] + SRGB_TO_XYZ[2][2] * b[i])
            * inv_zn;
    }
    let cx: [f32; 4] = fast_cbrt_quad(xn);
    let cy: [f32; 4] = fast_cbrt_quad(yn);
    let cz: [f32; 4] = fast_cbrt_quad(zn);
    let eps: f32 = 216.0 / 24_389.0;
    let slope: f32 = 24_389.0 / (27.0 * 116.0);
    let offset: f32 = 16.0 / 116.0;
    let mut out: [[f32; 3]; 4] = [[0.0; 3]; 4];
    for i in 0..4 {
        let fx: f32 = if xn[i] > eps {
            cx[i]
        } else {
            slope * xn[i] + offset
        };
        let fy: f32 = if yn[i] > eps {
            cy[i]
        } else {
            slope * yn[i] + offset
        };
        let fz: f32 = if zn[i] > eps {
            cz[i]
        } else {
            slope * zn[i] + offset
        };
        out[i] = [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)];
    }
    out
}

/// Evaluate per-pixel CIEDE2000 from two linear RGBA slices into `out` and return `(sum_de, max_de)`.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - First linear RGBA slice chunk.
/// - `&[[f32; 4]]` - Second linear RGBA slice chunk.
/// - `&mut [f32]` - Output per-pixel CIEDE2000 distance chunk.
///
/// # Returns
///
/// - `(f64, f32)` - Tuple `(sum_de, max_de)` accumulated over the chunk.
pub(crate) fn linear_rgba_delta_e_2000_chunk(
    px_a: &[[f32; 4]],
    px_b: &[[f32; 4]],
    out: &mut [f32],
) -> (f64, f32) {
    let hue_lut: &'static [(f32, f32); CIEDE2000_HUE_LEN] = ciede2000_hue_lut();
    let mut sum: f64 = 0.0;
    let mut max_de: f32 = 0.0;
    let (qa, ra): (&[[[f32; 4]; 4]], &[[f32; 4]]) = px_a.as_chunks::<4>();
    let (qb, rb): (&[[[f32; 4]; 4]], &[[f32; 4]]) = px_b.as_chunks::<4>();
    let (qo, ro): (&mut [[f32; 4]], &mut [f32]) = out.as_chunks_mut::<4>();
    for ((a4, b4), o4) in qa.iter().zip(qb.iter()).zip(qo.iter_mut()) {
        let mut ar: [f32; 4] = [0.0; 4];
        let mut ag: [f32; 4] = [0.0; 4];
        let mut ab: [f32; 4] = [0.0; 4];
        let mut br: [f32; 4] = [0.0; 4];
        let mut bg: [f32; 4] = [0.0; 4];
        let mut bb: [f32; 4] = [0.0; 4];
        let mut all_same: bool = true;
        for i in 0..4 {
            ar[i] = sanitize_qa_rgb(a4[i][0]);
            ag[i] = sanitize_qa_rgb(a4[i][1]);
            ab[i] = sanitize_qa_rgb(a4[i][2]);
            br[i] = sanitize_qa_rgb(b4[i][0]);
            bg[i] = sanitize_qa_rgb(b4[i][1]);
            bb[i] = sanitize_qa_rgb(b4[i][2]);
            let same_px: bool = (ar[i] - br[i]).abs() <= 1.0e-7
                && (ag[i] - bg[i]).abs() <= 1.0e-7
                && (ab[i] - bb[i]).abs() <= 1.0e-7;
            all_same &= same_px;
        }
        if all_same {
            *o4 = [0.0; 4];
            continue;
        }
        let lab_a: [[f32; 3]; 4] = linear_rgb_quad_to_lab(ar, ag, ab);
        let lab_b: [[f32; 3]; 4] = linear_rgb_quad_to_lab(br, bg, bb);
        for i in 0..4 {
            let d: f32 = ciede2000_fast_pair(lab_a[i], lab_b[i], hue_lut);
            let safe_d: f32 = if d.is_finite() { d.max(0.0) } else { 0.0 };
            o4[i] = safe_d;
            sum += f64::from(safe_d);
            if safe_d > max_de {
                max_de = safe_d;
            }
        }
    }
    for ((pa, pb), dst) in ra.iter().zip(rb.iter()).zip(ro.iter_mut()) {
        let sa: [f32; 3] = [
            sanitize_qa_rgb(pa[0]),
            sanitize_qa_rgb(pa[1]),
            sanitize_qa_rgb(pa[2]),
        ];
        let sb: [f32; 3] = [
            sanitize_qa_rgb(pb[0]),
            sanitize_qa_rgb(pb[1]),
            sanitize_qa_rgb(pb[2]),
        ];
        let same_px: bool = (sa[0] - sb[0]).abs() <= 1.0e-7
            && (sa[1] - sb[1]).abs() <= 1.0e-7
            && (sa[2] - sb[2]).abs() <= 1.0e-7;
        let safe_d: f32 = if same_px {
            0.0
        } else {
            let d: f32 = ciede2000_fast_pair(
                ColorMath::linear_to_lab(sa),
                ColorMath::linear_to_lab(sb),
                hue_lut,
            );
            if d.is_finite() { d.max(0.0) } else { 0.0 }
        };
        *dst = safe_d;
        sum += f64::from(safe_d);
        if safe_d > max_de {
            max_de = safe_d;
        }
    }
    (sum, max_de)
}
