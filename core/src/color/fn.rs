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
    let c_bar7: f64 = c_bar.powi(7);
    let pow25_7: f64 = 25.0_f64.powi(7);
    let g: f64 = 0.5 * (1.0 - (c_bar7 / (c_bar7 + pow25_7)).sqrt());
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
    let d_theta: f64 = 30.0 * (-((h_bar_p - 275.0) / 25.0).powi(2)).exp();
    let c_bar_p7: f64 = c_bar_p.powi(7);
    let r_c: f64 = 2.0 * (c_bar_p7 / (c_bar_p7 + pow25_7)).sqrt();
    let l_minus_50_sq: f64 = (l_bar_p - 50.0).powi(2);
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
