use super::*;

/// Replace a non-finite scalar (`NaN` or `±Inf`) with `0.0` while leaving finite values bit-identical.
///
/// # Arguments
///
/// - `f32` - Input scalar value.
///
/// # Returns
///
/// - `f32` - Original value if finite, otherwise `0.0`.
pub(crate) fn sanitize_finite(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

/// Replace any non-finite RGB channel in a 4-element RGBA slice with `0.0` while keeping finite values bit-identical.
///
/// # Arguments
///
/// - `&mut [f32]` - Mutable RGBA pixel slice of length at least 3.
pub(crate) fn sanitize_rgb_nonfinite(pixel: &mut [f32]) {
    for value in pixel.iter_mut().take(3) {
        if !value.is_finite() {
            *value = 0.0;
        }
    }
}

/// Sanitize any non-finite RGB channels across an image in place while leaving all finite pixels bit-identical.
///
/// # Arguments
///
/// - `&mut Rgba32FImage` - Linear RGBA32F image to sanitize in place.
pub(crate) fn sanitize_image_rgb_nonfinite(image: &mut Rgba32FImage) {
    image
        .as_mut()
        .par_chunks_mut(4096 * 4)
        .for_each(|chunk: &mut [f32]| {
            for px in chunk.as_chunks_mut::<4>().0 {
                sanitize_rgb_nonfinite(px);
            }
        });
}

/// Sanitize any non-finite RGBA channels across an image in place while leaving all finite channels bit-identical.
///
/// # Arguments
///
/// - `&mut Rgba32FImage` - Linear RGBA32F image to sanitize in place.
pub(crate) fn sanitize_image_all_nonfinite(image: &mut Rgba32FImage) {
    image
        .as_mut()
        .par_chunks_mut(4096 * 4)
        .for_each(|chunk: &mut [f32]| {
            for value in chunk.iter_mut() {
                if !value.is_finite() {
                    *value = 0.0;
                }
            }
        });
}

/// Body of the `finite_nonnegative` free function.
///
/// # Arguments
///
/// - `f32` - A 32-bit float (`f32`).
///
/// # Returns
///
/// - `f32` - A 32-bit float.
pub(crate) fn finite_nonnegative(value: f32) -> f32 {
    if value.is_nan() || value == f32::NEG_INFINITY {
        0.0
    } else if value == f32::INFINITY {
        f32::MAX
    } else {
        value.max(0.0)
    }
}

/// Body of the `bounded` free function.
///
/// # Arguments
///
/// - `f32` - A 32-bit float (`f32`).
/// - `f32` - A 32-bit float (`f32`).
/// - `f32` - A 32-bit float (`f32`).
///
/// # Returns
///
/// - `f32` - A 32-bit float.
pub(crate) fn bounded(value: f32, minimum: f32, maximum: f32) -> f32 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(minimum, maximum)
    }
}

/// Body of the `scale_rgb` free function.
///
/// # Arguments
///
/// - `&mut [f32]` - Mutable reference to a `[f32]` (mutated in place).
/// - `f32` - A 32-bit float (`f32`).
pub(crate) fn scale_rgb(pixel: &mut [f32], scale: f32) {
    for value in pixel.iter_mut().take(3) {
        *value = finite_nonnegative(*value * scale);
    }
}

/// Body of the `luminance` free function.
///
/// # Arguments
///
/// - `[f32; 3]` - A `[f32; 3]` parameter.
///
/// # Returns
///
/// - `f32` - A 32-bit float.
pub(crate) fn luminance(rgb: [f32; 3]) -> f32 {
    rgb[0] * REC709_RED + rgb[1] * REC709_GREEN + rgb[2] * REC709_BLUE
}

/// Body of the `clamp01` free function.
///
/// # Arguments
///
/// - `f32` - A 32-bit float (`f32`).
///
/// # Returns
///
/// - `f32` - A 32-bit float.
pub(crate) fn clamp01(value: f32) -> f32 {
    value.clamp(0.0, 1.0)
}

/// Body of the `smoothstep` free function.
///
/// # Arguments
///
/// - `f32` - A 32-bit float (`f32`).
/// - `f32` - A 32-bit float (`f32`).
/// - `f32` - A 32-bit float (`f32`).
///
/// # Returns
///
/// - `f32` - A 32-bit float.
pub(crate) fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let span: f32 = edge1 - edge0;
    if span <= 0.0 {
        return if value < edge0 { 0.0 } else { 1.0 };
    }
    let t: f32 = clamp01((value - edge0) / span);
    t * t * (3.0 - 2.0 * t)
}

/// Body of the `srgb_encode` free function.
///
/// # Arguments
///
/// - `f32` - A 32-bit float (`f32`).
///
/// # Returns
///
/// - `f32` - A 32-bit float.
pub(crate) fn srgb_encode(value: f32) -> f32 {
    let linear: f32 = clamp01(finite_nonnegative(value));
    if linear <= SRGB_LINEAR_CUTOFF {
        linear * SRGB_ENCODE_SCALE
    } else {
        SRGB_ENCODE_GAIN * linear.powf(SRGB_ENCODE_EXPONENT) - SRGB_ENCODE_OFFSET
    }
}

/// Body of the `display_bin` free function.
///
/// # Arguments
///
/// - `f32` - A 32-bit float (`f32`).
///
/// # Returns
///
/// - `usize` - A non-negative integer.
pub(crate) fn display_bin(value: f32) -> usize {
    ((srgb_encode(value) * DISPLAY_MAX).round() as usize).min(DISPLAY_MAX as usize)
}
