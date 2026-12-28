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
    if value <= 0.003_130_8 {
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

/// Convert a linear-light sample to a 16-bit sRGB word.
///
/// # Arguments
/// - `f32` - Linear-light sample.
///
/// # Returns
/// `u16` - Encoded sRGB word.
pub(crate) fn linear_to_srgb_u16(value: f32) -> u16 {
    (linear_to_srgb(value) * 65_535.0).round() as u16
}
