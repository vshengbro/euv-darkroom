use super::*;

/// Compute a single HDR-safe screen channel blend.
///
/// # Arguments
///
/// - `f32` - Backdrop channel value.
/// - `f32` - Source channel value.
///
/// # Returns
///
/// - `f32` - Blended channel value without negative HDR inversion.
pub(crate) fn screen_channel(backdrop: f32, source: f32) -> f32 {
    backdrop + source - backdrop.clamp(0.0, 1.0) * source.clamp(0.0, 1.0)
}

/// Compute a single HDR-safe color-dodge channel blend.
///
/// # Arguments
///
/// - `f32` - Backdrop channel value.
/// - `f32` - Source channel value.
///
/// # Returns
///
/// - `f32` - Blended channel value bounded against overflow and sign flip.
pub(crate) fn color_dodge_channel(backdrop: f32, source: f32) -> f32 {
    if backdrop <= 0.0 {
        return backdrop.min(0.0);
    }
    if source >= 1.0 - BLEND_EPSILON {
        return backdrop.max(1.0);
    }
    let denom: f32 = (1.0 - source).max(BLEND_EPSILON);
    (backdrop / denom).clamp(-BLEND_DIVIDE_CAP, BLEND_DIVIDE_CAP)
}

/// Compute a single HDR-safe color-burn channel blend.
///
/// # Arguments
///
/// - `f32` - Backdrop channel value.
/// - `f32` - Source channel value.
///
/// # Returns
///
/// - `f32` - Blended channel value bounded against division by zero.
pub(crate) fn color_burn_channel(backdrop: f32, source: f32) -> f32 {
    if backdrop >= 1.0 {
        return backdrop;
    }
    if source <= BLEND_EPSILON {
        return 0.0;
    }
    (1.0 - (1.0 - backdrop) / source).max(0.0)
}

/// Compute a single HDR-safe W3C soft-light channel blend.
///
/// # Arguments
///
/// - `f32` - Backdrop channel value.
/// - `f32` - Source channel value.
///
/// # Returns
///
/// - `f32` - Blended channel value free of NaN on negative linear inputs.
pub(crate) fn soft_light_channel(backdrop: f32, source: f32) -> f32 {
    let clamped_d: f32 = backdrop.max(0.0);
    let clamped_s: f32 = source.clamp(0.0, 1.0);
    if clamped_s <= 0.5 {
        clamped_d - (1.0 - 2.0 * clamped_s) * clamped_d * (1.0 - clamped_d.min(1.0))
    } else {
        let curve: f32 = if clamped_d <= 0.25 {
            ((16.0 * clamped_d - 12.0) * clamped_d + 4.0) * clamped_d
        } else {
            clamped_d.sqrt()
        };
        clamped_d + (2.0 * clamped_s - 1.0) * (curve - clamped_d)
    }
}

/// Compute one separable Photoshop blend channel safely for HDR linear floats.
///
/// # Arguments
///
/// - `BlendMode` - Separable blend mode.
/// - `f32` - Backdrop channel value.
/// - `f32` - Source channel value.
///
/// # Returns
///
/// - `f32` - Finite blended channel value.
pub(crate) fn blend_separable_channel(mode: BlendMode, backdrop: f32, source: f32) -> f32 {
    let result: f32 = match mode {
        BlendMode::Normal | BlendMode::Dissolve => source,
        BlendMode::Darken => backdrop.min(source),
        BlendMode::Multiply => backdrop * source,
        BlendMode::ColorBurn => color_burn_channel(backdrop, source),
        BlendMode::LinearBurn => (backdrop + source - 1.0).max(0.0),
        BlendMode::Lighten => backdrop.max(source),
        BlendMode::Screen => screen_channel(backdrop, source),
        BlendMode::ColorDodge => color_dodge_channel(backdrop, source),
        BlendMode::LinearDodge => backdrop + source,
        BlendMode::Overlay => {
            if backdrop <= 0.5 {
                2.0 * backdrop * source
            } else {
                let base: f32 =
                    1.0 - 2.0 * (1.0 - backdrop.clamp(0.0, 1.0)) * (1.0 - source.clamp(0.0, 1.0));
                base + (backdrop - 1.0).max(0.0) + (source - 1.0).max(0.0)
            }
        }
        BlendMode::SoftLight => soft_light_channel(backdrop, source),
        BlendMode::HardLight => {
            if source <= 0.5 {
                2.0 * backdrop * source
            } else {
                let base: f32 =
                    1.0 - 2.0 * (1.0 - backdrop.clamp(0.0, 1.0)) * (1.0 - source.clamp(0.0, 1.0));
                base + (backdrop - 1.0).max(0.0) + (source - 1.0).max(0.0)
            }
        }
        BlendMode::VividLight => {
            if source <= 0.5 {
                color_burn_channel(backdrop, (2.0 * source).max(0.0))
            } else {
                color_dodge_channel(backdrop, 2.0 * (source - 0.5))
            }
        }
        BlendMode::LinearLight => (backdrop + 2.0 * source - 1.0).max(0.0),
        BlendMode::PinLight => {
            if source <= 0.5 {
                backdrop.min(2.0 * source)
            } else {
                backdrop.max(2.0 * (source - 0.5))
            }
        }
        BlendMode::HardMix => {
            if backdrop + source >= 1.0 {
                1.0
            } else {
                0.0
            }
        }
        BlendMode::Difference => (backdrop - source).abs(),
        BlendMode::Exclusion => {
            backdrop + source - 2.0 * backdrop.clamp(0.0, 1.0) * source.clamp(0.0, 1.0)
        }
        BlendMode::Subtract => backdrop - source,
        BlendMode::Divide => {
            if source.abs() <= BLEND_EPSILON {
                if backdrop <= 0.0 {
                    0.0
                } else {
                    BLEND_DIVIDE_CAP
                }
            } else {
                (backdrop / source).clamp(-BLEND_DIVIDE_CAP, BLEND_DIVIDE_CAP)
            }
        }
        _ => source,
    };
    if result.is_finite() { result } else { source }
}

/// Compute W3C/PDF non-separable color luminance (`0.3R + 0.59G + 0.11B`).
///
/// # Arguments
///
/// - `[f32; 3]` - RGB triplet.
///
/// # Returns
///
/// - `f32` - Component luminance.
fn pdf_luma(rgb: [f32; 3]) -> f32 {
    0.3 * rgb[0] + 0.59 * rgb[1] + 0.11 * rgb[2]
}

/// Compute channel spread (`max - min`) used by non-separable HSL blend modes.
///
/// # Arguments
///
/// - `[f32; 3]` - RGB triplet.
///
/// # Returns
///
/// - `f32` - Channel saturation span.
fn pdf_sat(rgb: [f32; 3]) -> f32 {
    rgb[0].max(rgb[1]).max(rgb[2]) - rgb[0].min(rgb[1]).min(rgb[2])
}

/// Clip an out-of-gamut RGB triplet back into `[0, peak]` while preserving luminance.
///
/// # Arguments
///
/// - `[f32; 3]` - Input RGB triplet.
/// - `f32` - Upper gamut bound (at least `1.0` to retain HDR highlights).
///
/// # Returns
///
/// - `[f32; 3]` - Gamut-adjusted RGB triplet.
fn clip_color(mut rgb: [f32; 3], peak: f32) -> [f32; 3] {
    let luma: f32 = pdf_luma(rgb);
    let min_c: f32 = rgb[0].min(rgb[1]).min(rgb[2]);
    let max_c: f32 = rgb[0].max(rgb[1]).max(rgb[2]);
    if min_c < 0.0 {
        let denom: f32 = (luma - min_c).max(BLEND_EPSILON);
        for channel in &mut rgb {
            *channel = luma + ((*channel - luma) * luma) / denom;
        }
    }
    if max_c > peak {
        let denom: f32 = (max_c - luma).max(BLEND_EPSILON);
        for channel in &mut rgb {
            *channel = luma + ((*channel - luma) * (peak - luma)) / denom;
        }
    }
    rgb
}

/// Shift an RGB triplet to a target luminance while preserving chromatic ratios.
///
/// # Arguments
///
/// - `[f32; 3]` - Base RGB color.
/// - `f32` - Target luminance.
/// - `f32` - Upper gamut bound.
///
/// # Returns
///
/// - `[f32; 3]` - Luminance-adjusted RGB color.
fn set_lum(rgb: [f32; 3], target_luma: f32, peak: f32) -> [f32; 3] {
    let delta: f32 = target_luma - pdf_luma(rgb);
    clip_color([rgb[0] + delta, rgb[1] + delta, rgb[2] + delta], peak)
}

/// Rescale channel spread of an RGB triplet to a target saturation span.
///
/// # Arguments
///
/// - `[f32; 3]` - Input RGB color.
/// - `f32` - Target saturation span.
///
/// # Returns
///
/// - `[f32; 3]` - Saturation-adjusted RGB color.
fn set_sat(rgb: [f32; 3], target_sat: f32) -> [f32; 3] {
    let mut order: [usize; 3] = [0, 1, 2];
    order.sort_by(|a: &usize, b: &usize| rgb[*a].total_cmp(&rgb[*b]));
    let lo: usize = order[0];
    let mid: usize = order[1];
    let hi: usize = order[2];
    let mut out: [f32; 3] = [0.0; 3];
    let span: f32 = rgb[hi] - rgb[lo];
    if span > BLEND_EPSILON {
        out[mid] = ((rgb[mid] - rgb[lo]) * target_sat) / span;
        out[hi] = target_sat;
    }
    out
}

/// Evaluate all 27 Photoshop blend modes on linear RGB triplets.
///
/// # Arguments
///
/// - `BlendMode` - Blend mode to apply.
/// - `[f32; 3]` - Backdrop linear RGB.
/// - `[f32; 3]` - Source linear RGB.
///
/// # Returns
///
/// - `[f32; 3]` - Blended linear RGB triplet.
pub(crate) fn blend_rgb_values(mode: BlendMode, backdrop: [f32; 3], source: [f32; 3]) -> [f32; 3] {
    match mode {
        BlendMode::DarkerColor => {
            if ColorMath::luminance(source) < ColorMath::luminance(backdrop) {
                source
            } else {
                backdrop
            }
        }
        BlendMode::LighterColor => {
            if ColorMath::luminance(source) > ColorMath::luminance(backdrop) {
                source
            } else {
                backdrop
            }
        }
        BlendMode::Hue | BlendMode::Saturation | BlendMode::Color | BlendMode::Luminosity => {
            let safe_d: [f32; 3] = [
                backdrop[0].max(0.0),
                backdrop[1].max(0.0),
                backdrop[2].max(0.0),
            ];
            let safe_s: [f32; 3] = [source[0].max(0.0), source[1].max(0.0), source[2].max(0.0)];
            let peak: f32 = safe_d[0]
                .max(safe_d[1])
                .max(safe_d[2])
                .max(safe_s[0].max(safe_s[1]).max(safe_s[2]))
                .max(1.0);
            match mode {
                BlendMode::Hue => set_lum(set_sat(safe_s, pdf_sat(safe_d)), pdf_luma(safe_d), peak),
                BlendMode::Saturation => {
                    set_lum(set_sat(safe_d, pdf_sat(safe_s)), pdf_luma(safe_d), peak)
                }
                BlendMode::Color => set_lum(safe_s, pdf_luma(safe_d), peak),
                _ => set_lum(safe_d, pdf_luma(safe_s), peak),
            }
        }
        _ => [
            blend_separable_channel(mode, backdrop[0], source[0]),
            blend_separable_channel(mode, backdrop[1], source[1]),
            blend_separable_channel(mode, backdrop[2], source[2]),
        ],
    }
}

/// Evaluate deterministic spatial noise in `[0, 1)` for Dissolve compositing.
///
/// # Arguments
///
/// - `u32` - Pixel column.
/// - `u32` - Pixel row.
///
/// # Returns
///
/// - `f32` - Deterministic threshold value in `[0, 1)`.
pub(crate) fn dissolve_threshold(x: u32, y: u32) -> f32 {
    let seed: u64 = (u64::from(x) << 32) ^ u64::from(y) ^ 0x9e37_79b9_7f4a_7c15;
    let mixed: u64 = ImageMath::mix64(seed);
    ((mixed >> 40) as f32) / 16_777_216.0
}
