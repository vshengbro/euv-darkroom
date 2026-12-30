use super::*;

/// Convert an sRGB transfer value to linear light.
///
/// # Arguments
/// - `f32` - Encoded sRGB value.
///
/// # Returns
/// `f32` - Linear-light value.
pub(crate) fn srgb_to_linear(value: f32) -> f32 {
    if value <= SRGB_LINEAR_THRESHOLD {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

/// Convert a linear-light value to clamped sRGB.
///
/// # Arguments
/// - `f32` - Linear-light value.
///
/// # Returns
/// `f32` - Encoded sRGB value.
pub(crate) fn linear_to_srgb(value: f32) -> f32 {
    let value: f32 = value.clamp(0.0, 1.0);
    if value <= SRGB_KNEE {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    }
}

/// Convert an 8-bit sRGB sample to linear light.
///
/// # Arguments
/// - `u8` - Encoded sRGB byte.
///
/// # Returns
/// `f32` - Linear-light sample.
pub(crate) fn srgb_u8_to_linear(value: u8) -> f32 {
    srgb_to_linear(f32::from(value) / 255.0)
}

/// Convert a linear-light sample to an 8-bit sRGB byte.
///
/// # Arguments
/// - `f32` - Linear-light sample.
///
/// # Returns
/// `u8` - Encoded sRGB byte.
pub(crate) fn linear_to_srgb_u8(value: f32) -> u8 {
    (linear_to_srgb(value) * 255.0).round() as u8
}

/// Compute the nonlinear sRGB branch in unrounded output codes.
///
/// # Arguments
/// - `f32` - Positive linear sample.
///
/// # Returns
/// `f64` - Encoded value before quantization.
fn srgb_code(value: f32) -> f64 {
    (1.055 * f64::from(value).powf(1.0 / 2.4) - 0.055) * f64::from(u16::MAX)
}

/// Sample the power curve at 512 equal intervals per binary exponent.
///
/// # Arguments
/// - `usize` - Pixel count; small exports skip the table.
///
/// # Returns
/// `Vec<f64>` - Shared endpoints, including the final endpoint at one.
pub(crate) fn srgb_table(pixels: usize) -> Vec<f64> {
    if pixels < (SRGB_END - SRGB_START) as usize {
        return Vec::new();
    }
    (SRGB_START..=SRGB_END)
        .map(|i: u32| srgb_code(f32::from_bits(i << SRGB_SHIFT)))
        .collect()
}

/// Encode one linear channel without double rounding at a half-code boundary.
/// For p = 1/2.4 the chord error is at most 65535 × 1.055 × p(1−p) / (8 × 512²),
/// below 0.009 codes. Recompute within 0.01 of either rounding edge in f64.
///
/// # Arguments
/// - `f32` - Linear-light sample.
/// - `&[f64]` - Power curve from `srgb_table` or an empty slice.
///
/// # Returns
/// `u16` - Rounded sRGB word.
pub(crate) fn linear_to_srgb_u16(value: f32, table: &[f64]) -> u16 {
    if value <= SRGB_KNEE {
        return quantize_u16(f64::from(value) * 12.92);
    }
    if value >= 1.0 {
        return u16::MAX;
    }
    if !table.is_empty() && value.is_finite() {
        let bits: u32 = value.to_bits();
        let index: usize = ((bits >> SRGB_SHIFT) - SRGB_START) as usize;
        let t: f64 = f64::from(bits & (SRGB_STEP - 1)) / f64::from(SRGB_STEP);
        let code: f64 = table[index] + (table[index + 1] - table[index]) * t + 0.5;
        let rounded: u16 = code as u16;
        if (0.01..0.99).contains(&(code - f64::from(rounded))) {
            return rounded;
        }
    }
    srgb_code(value).round() as u16
}

/// Round one normalized channel only after computing the full 16-bit code.
///
/// # Arguments
/// - `f64` - Normalized encoded color or straight linear alpha.
///
/// # Returns
/// `u16` - Nearest representable code with ties rounded upward.
pub(crate) fn quantize_u16(value: f64) -> u16 {
    (value.clamp(0.0, 1.0) * f64::from(u16::MAX)).round() as u16
}
