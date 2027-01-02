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

/// Apply a transfer function across a contiguous `f32` chunk with hoisted mode dispatch.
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
            for v in values.iter_mut() {
                *v = ColorMath::srgb_to_linear_extended(*v);
            }
        }
        (TransferFunction::SrgbExtended, false) => {
            for v in values.iter_mut() {
                *v = ColorMath::linear_to_srgb_extended(*v);
            }
        }
        (_, true) => {
            for v in values.iter_mut() {
                *v = transfer_to_linear(tf, *v);
            }
        }
        (_, false) => {
            for v in values.iter_mut() {
                *v = transfer_from_linear(tf, *v);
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
    let v: f32 = value.max(0.0);
    let a: f32 = v * (v + 0.024_578_6) - 0.000_090_537;
    let b: f32 = v * (0.983_729 * v + 0.432_951) + 0.238_081;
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
    let rf: f32 = rgb[0].clamp(0.0, 1.0) * scale;
    let gf: f32 = rgb[1].clamp(0.0, 1.0) * scale;
    let bf: f32 = rgb[2].clamp(0.0, 1.0) * scale;
    let r0: usize = (rf.floor() as usize).min(max_cell);
    let g0: usize = (gf.floor() as usize).min(max_cell);
    let b0: usize = (bf.floor() as usize).min(max_cell);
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
