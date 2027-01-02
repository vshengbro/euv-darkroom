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

/// Return `result` when finite, otherwise fall back to `source`.
///
/// # Arguments
///
/// - `f32` - Computed channel value.
/// - `f32` - Source channel fallback.
///
/// # Returns
///
/// - `f32` - Finite channel value.
fn finite_or(result: f32, source: f32) -> f32 {
    if result.abs() <= f32::MAX {
        result
    } else {
        source
    }
}

/// Blend one HDR-safe overlay channel.
///
/// # Arguments
///
/// - `f32` - Backdrop channel value.
/// - `f32` - Source channel value.
///
/// # Returns
///
/// - `f32` - Overlay channel value.
fn overlay_channel(backdrop: f32, source: f32) -> f32 {
    let result: f32 = if backdrop <= 0.5 {
        2.0 * backdrop * source
    } else {
        let base: f32 =
            1.0 - 2.0 * (1.0 - backdrop.clamp(0.0, 1.0)) * (1.0 - source.clamp(0.0, 1.0));
        base + (backdrop - 1.0).max(0.0) + (source - 1.0).max(0.0)
    };
    finite_or(result, source)
}

/// Blend one HDR-safe hard-light channel.
///
/// # Arguments
///
/// - `f32` - Backdrop channel value.
/// - `f32` - Source channel value.
///
/// # Returns
///
/// - `f32` - Hard-light channel value.
fn hard_light_channel(backdrop: f32, source: f32) -> f32 {
    let result: f32 = if source <= 0.5 {
        2.0 * backdrop * source
    } else {
        let base: f32 =
            1.0 - 2.0 * (1.0 - backdrop.clamp(0.0, 1.0)) * (1.0 - source.clamp(0.0, 1.0));
        base + (backdrop - 1.0).max(0.0) + (source - 1.0).max(0.0)
    };
    finite_or(result, source)
}

/// Blend one HDR-safe vivid-light channel.
///
/// # Arguments
///
/// - `f32` - Backdrop channel value.
/// - `f32` - Source channel value.
///
/// # Returns
///
/// - `f32` - Vivid-light channel value.
fn vivid_light_channel(backdrop: f32, source: f32) -> f32 {
    let result: f32 = if source <= 0.5 {
        color_burn_channel(backdrop, (2.0 * source).max(0.0))
    } else {
        color_dodge_channel(backdrop, 2.0 * (source - 0.5))
    };
    finite_or(result, source)
}

/// Blend one HDR-safe pin-light channel.
///
/// # Arguments
///
/// - `f32` - Backdrop channel value.
/// - `f32` - Source channel value.
///
/// # Returns
///
/// - `f32` - Pin-light channel value.
fn pin_light_channel(backdrop: f32, source: f32) -> f32 {
    let result: f32 = if source <= 0.5 {
        backdrop.min(2.0 * source)
    } else {
        backdrop.max(2.0 * (source - 0.5))
    };
    finite_or(result, source)
}

/// Blend one HDR-safe hard-mix channel.
///
/// # Arguments
///
/// - `f32` - Backdrop channel value.
/// - `f32` - Source channel value.
///
/// # Returns
///
/// - `f32` - Hard-mix channel value.
fn hard_mix_channel(backdrop: f32, source: f32) -> f32 {
    if backdrop + source >= 1.0 { 1.0 } else { 0.0 }
}

/// Blend one HDR-safe divide channel.
///
/// # Arguments
///
/// - `f32` - Backdrop channel value.
/// - `f32` - Source channel value.
///
/// # Returns
///
/// - `f32` - Bounded divide channel value.
fn divide_channel(backdrop: f32, source: f32) -> f32 {
    let result: f32 = if source.abs() <= BLEND_EPSILON {
        if backdrop <= 0.0 {
            0.0
        } else {
            BLEND_DIVIDE_CAP
        }
    } else {
        (backdrop / source).clamp(-BLEND_DIVIDE_CAP, BLEND_DIVIDE_CAP)
    };
    finite_or(result, source)
}

/// Blend one Normal channel.
///
/// # Arguments
///
/// - `f32` - Backdrop channel value.
/// - `f32` - Source channel value.
///
/// # Returns
///
/// - `f32` - Finite source channel value.
fn normal_channel(_backdrop: f32, source: f32) -> f32 {
    finite_or(source, source)
}

/// Blend one Darken channel.
///
/// # Arguments
///
/// - `f32` - Backdrop channel value.
/// - `f32` - Source channel value.
///
/// # Returns
///
/// - `f32` - Minimum channel value.
fn darken_channel(backdrop: f32, source: f32) -> f32 {
    finite_or(backdrop.min(source), source)
}

/// Blend one Multiply channel.
///
/// # Arguments
///
/// - `f32` - Backdrop channel value.
/// - `f32` - Source channel value.
///
/// # Returns
///
/// - `f32` - Product channel value.
fn multiply_channel(backdrop: f32, source: f32) -> f32 {
    finite_or(backdrop * source, source)
}

/// Blend one ColorBurn channel with finiteness guard.
///
/// # Arguments
///
/// - `f32` - Backdrop channel value.
/// - `f32` - Source channel value.
///
/// # Returns
///
/// - `f32` - Finite color-burn channel value.
fn color_burn_safe_channel(backdrop: f32, source: f32) -> f32 {
    finite_or(color_burn_channel(backdrop, source), source)
}

/// Blend one LinearBurn channel.
///
/// # Arguments
///
/// - `f32` - Backdrop channel value.
/// - `f32` - Source channel value.
///
/// # Returns
///
/// - `f32` - Linear-burn channel value.
fn linear_burn_channel(backdrop: f32, source: f32) -> f32 {
    finite_or((backdrop + source - 1.0).max(0.0), source)
}

/// Blend one Lighten channel.
///
/// # Arguments
///
/// - `f32` - Backdrop channel value.
/// - `f32` - Source channel value.
///
/// # Returns
///
/// - `f32` - Maximum channel value.
fn lighten_channel(backdrop: f32, source: f32) -> f32 {
    finite_or(backdrop.max(source), source)
}

/// Blend one Screen channel with finiteness guard.
///
/// # Arguments
///
/// - `f32` - Backdrop channel value.
/// - `f32` - Source channel value.
///
/// # Returns
///
/// - `f32` - Finite screen channel value.
fn screen_safe_channel(backdrop: f32, source: f32) -> f32 {
    finite_or(screen_channel(backdrop, source), source)
}

/// Blend one ColorDodge channel with finiteness guard.
///
/// # Arguments
///
/// - `f32` - Backdrop channel value.
/// - `f32` - Source channel value.
///
/// # Returns
///
/// - `f32` - Finite color-dodge channel value.
fn color_dodge_safe_channel(backdrop: f32, source: f32) -> f32 {
    finite_or(color_dodge_channel(backdrop, source), source)
}

/// Blend one LinearDodge channel.
///
/// # Arguments
///
/// - `f32` - Backdrop channel value.
/// - `f32` - Source channel value.
///
/// # Returns
///
/// - `f32` - Additive channel value.
fn linear_dodge_channel(backdrop: f32, source: f32) -> f32 {
    finite_or(backdrop + source, source)
}

/// Blend one SoftLight channel with finiteness guard.
///
/// # Arguments
///
/// - `f32` - Backdrop channel value.
/// - `f32` - Source channel value.
///
/// # Returns
///
/// - `f32` - Finite soft-light channel value.
fn soft_light_safe_channel(backdrop: f32, source: f32) -> f32 {
    finite_or(soft_light_channel(backdrop, source), source)
}

/// Blend one LinearLight channel.
///
/// # Arguments
///
/// - `f32` - Backdrop channel value.
/// - `f32` - Source channel value.
///
/// # Returns
///
/// - `f32` - Linear-light channel value.
fn linear_light_channel(backdrop: f32, source: f32) -> f32 {
    finite_or((backdrop + 2.0 * source - 1.0).max(0.0), source)
}

/// Blend one Difference channel.
///
/// # Arguments
///
/// - `f32` - Backdrop channel value.
/// - `f32` - Source channel value.
///
/// # Returns
///
/// - `f32` - Absolute difference channel value.
fn difference_channel(backdrop: f32, source: f32) -> f32 {
    finite_or((backdrop - source).abs(), source)
}

/// Blend one Exclusion channel.
///
/// # Arguments
///
/// - `f32` - Backdrop channel value.
/// - `f32` - Source channel value.
///
/// # Returns
///
/// - `f32` - Exclusion channel value.
fn exclusion_channel(backdrop: f32, source: f32) -> f32 {
    finite_or(
        backdrop + source - 2.0 * backdrop.clamp(0.0, 1.0) * source.clamp(0.0, 1.0),
        source,
    )
}

/// Blend one Subtract channel.
///
/// # Arguments
///
/// - `f32` - Backdrop channel value.
/// - `f32` - Source channel value.
///
/// # Returns
///
/// - `f32` - Subtracted channel value.
fn subtract_channel(backdrop: f32, source: f32) -> f32 {
    finite_or(backdrop - source, source)
}

/// Evaluate DarkerColor RGB blend.
///
/// # Arguments
///
/// - `[f32; 3]` - Backdrop RGB.
/// - `[f32; 3]` - Source RGB.
///
/// # Returns
///
/// - `[f32; 3]` - Blended RGB.
fn blend_darker_color_rgb(d: [f32; 3], s: [f32; 3]) -> [f32; 3] {
    if ColorMath::luminance(s) < ColorMath::luminance(d) {
        s
    } else {
        d
    }
}

/// Evaluate LighterColor RGB blend.
///
/// # Arguments
///
/// - `[f32; 3]` - Backdrop RGB.
/// - `[f32; 3]` - Source RGB.
///
/// # Returns
///
/// - `[f32; 3]` - Blended RGB.
fn blend_lighter_color_rgb(d: [f32; 3], s: [f32; 3]) -> [f32; 3] {
    if ColorMath::luminance(s) > ColorMath::luminance(d) {
        s
    } else {
        d
    }
}

/// Evaluate Hue non-separable RGB blend.
///
/// # Arguments
///
/// - `[f32; 3]` - Backdrop RGB.
/// - `[f32; 3]` - Source RGB.
///
/// # Returns
///
/// - `[f32; 3]` - Blended RGB.
fn blend_hue_rgb(d: [f32; 3], s: [f32; 3]) -> [f32; 3] {
    let safe_d: [f32; 3] = [d[0].max(0.0), d[1].max(0.0), d[2].max(0.0)];
    let safe_s: [f32; 3] = [s[0].max(0.0), s[1].max(0.0), s[2].max(0.0)];
    let peak: f32 = safe_d[0]
        .max(safe_d[1])
        .max(safe_d[2])
        .max(safe_s[0].max(safe_s[1]).max(safe_s[2]))
        .max(1.0);
    set_lum(set_sat(safe_s, pdf_sat(safe_d)), pdf_luma(safe_d), peak)
}

/// Evaluate Saturation non-separable RGB blend.
///
/// # Arguments
///
/// - `[f32; 3]` - Backdrop RGB.
/// - `[f32; 3]` - Source RGB.
///
/// # Returns
///
/// - `[f32; 3]` - Blended RGB.
fn blend_saturation_rgb(d: [f32; 3], s: [f32; 3]) -> [f32; 3] {
    let safe_d: [f32; 3] = [d[0].max(0.0), d[1].max(0.0), d[2].max(0.0)];
    let safe_s: [f32; 3] = [s[0].max(0.0), s[1].max(0.0), s[2].max(0.0)];
    let peak: f32 = safe_d[0]
        .max(safe_d[1])
        .max(safe_d[2])
        .max(safe_s[0].max(safe_s[1]).max(safe_s[2]))
        .max(1.0);
    set_lum(set_sat(safe_d, pdf_sat(safe_s)), pdf_luma(safe_d), peak)
}

/// Evaluate Color non-separable RGB blend.
///
/// # Arguments
///
/// - `[f32; 3]` - Backdrop RGB.
/// - `[f32; 3]` - Source RGB.
///
/// # Returns
///
/// - `[f32; 3]` - Blended RGB.
fn blend_color_rgb(d: [f32; 3], s: [f32; 3]) -> [f32; 3] {
    let safe_d: [f32; 3] = [d[0].max(0.0), d[1].max(0.0), d[2].max(0.0)];
    let safe_s: [f32; 3] = [s[0].max(0.0), s[1].max(0.0), s[2].max(0.0)];
    let peak: f32 = safe_d[0]
        .max(safe_d[1])
        .max(safe_d[2])
        .max(safe_s[0].max(safe_s[1]).max(safe_s[2]))
        .max(1.0);
    set_lum(safe_s, pdf_luma(safe_d), peak)
}

/// Evaluate Luminosity non-separable RGB blend.
///
/// # Arguments
///
/// - `[f32; 3]` - Backdrop RGB.
/// - `[f32; 3]` - Source RGB.
///
/// # Returns
///
/// - `[f32; 3]` - Blended RGB.
fn blend_luminosity_rgb(d: [f32; 3], s: [f32; 3]) -> [f32; 3] {
    let safe_d: [f32; 3] = [d[0].max(0.0), d[1].max(0.0), d[2].max(0.0)];
    let safe_s: [f32; 3] = [s[0].max(0.0), s[1].max(0.0), s[2].max(0.0)];
    let peak: f32 = safe_d[0]
        .max(safe_d[1])
        .max(safe_d[2])
        .max(safe_s[0].max(safe_s[1]).max(safe_s[2]))
        .max(1.0);
    set_lum(safe_d, pdf_luma(safe_s), peak)
}

/// Sanitize an alpha, opacity, or mask scalar into `[0.0, 1.0]`, mapping NaN and negatives to `0.0`.
///
/// # Arguments
///
/// - `f32` - Raw alpha, opacity, or mask value.
///
/// # Returns
///
/// - `f32` - Finite value clamped to `[0.0, 1.0]`.
pub(crate) fn sanitize_unit_alpha(value: f32) -> f32 {
    if value > 0.0 { value.min(1.0) } else { 0.0 }
}

/// Composite four pixels in pure 4-lane planar form using a separable per-channel blend kernel.
///
/// # Arguments
///
/// - `&mut [[f32; 4]; 4]` - Four mutable destination RGBA pixels.
/// - `&[[f32; 4]; 4]` - Four source RGBA pixels.
/// - `[f32; 4]` - Effective source alpha per pixel in `[0, 1]`.
/// - `&F` - Monomorphized per-channel blend function.
fn composite_quad_separable<F>(
    dst: &mut [[f32; 4]; 4],
    src: &[[f32; 4]; 4],
    sa: [f32; 4],
    channel_fn: &F,
) where
    F: Fn(f32, f32) -> f32,
{
    let dr: [f32; 4] = [dst[0][0], dst[1][0], dst[2][0], dst[3][0]];
    let dg: [f32; 4] = [dst[0][1], dst[1][1], dst[2][1], dst[3][1]];
    let db: [f32; 4] = [dst[0][2], dst[1][2], dst[2][2], dst[3][2]];
    let da_raw: [f32; 4] = [dst[0][3], dst[1][3], dst[2][3], dst[3][3]];
    let sr: [f32; 4] = [src[0][0], src[1][0], src[2][0], src[3][0]];
    let sg: [f32; 4] = [src[0][1], src[1][1], src[2][1], src[3][1]];
    let sb: [f32; 4] = [src[0][2], src[1][2], src[2][2], src[3][2]];
    let mut out_r: [f32; 4] = [0.0; 4];
    let mut out_g: [f32; 4] = [0.0; 4];
    let mut out_b: [f32; 4] = [0.0; 4];
    let mut out_a_arr: [f32; 4] = [0.0; 4];
    for i in 0..4 {
        let s_a: f32 = sa[i];
        let d_a: f32 = sanitize_unit_alpha(da_raw[i]);
        let one_minus_sa: f32 = 1.0 - s_a;
        let out_a: f32 = s_a + d_a * one_minus_sa;
        let valid_out: bool = out_a > 0.0;
        let safe_a: f32 = if valid_out { out_a } else { 1.0 };
        let inv_da: f32 = 1.0 - d_a;
        let da_rem: f32 = d_a * one_minus_sa;
        let br: f32 = channel_fn(dr[i], sr[i]);
        let bg: f32 = channel_fn(dg[i], sg[i]);
        let bb: f32 = channel_fn(db[i], sb[i]);
        let r: f32 = (s_a * (inv_da * sr[i] + d_a * br) + da_rem * dr[i]) / safe_a;
        let g: f32 = (s_a * (inv_da * sg[i] + d_a * bg) + da_rem * dg[i]) / safe_a;
        let b: f32 = (s_a * (inv_da * sb[i] + d_a * bb) + da_rem * db[i]) / safe_a;
        let valid_sa: bool = s_a > 0.0;
        let keep: bool = !valid_sa;
        let clear: bool = !keep && !valid_out;
        out_r[i] = if keep {
            dr[i]
        } else if clear {
            0.0
        } else {
            r
        };
        out_g[i] = if keep {
            dg[i]
        } else if clear {
            0.0
        } else {
            g
        };
        out_b[i] = if keep {
            db[i]
        } else if clear {
            0.0
        } else {
            b
        };
        out_a_arr[i] = if keep {
            da_raw[i]
        } else if clear {
            0.0
        } else {
            out_a
        };
    }
    dst[0] = [out_r[0], out_g[0], out_b[0], out_a_arr[0]];
    dst[1] = [out_r[1], out_g[1], out_b[1], out_a_arr[1]];
    dst[2] = [out_r[2], out_g[2], out_b[2], out_a_arr[2]];
    dst[3] = [out_r[3], out_g[3], out_b[3], out_a_arr[3]];
}

/// Composite one straight-alpha pixel pair with a monomorphized separable channel kernel branchlessly.
///
/// # Arguments
///
/// - `&mut [f32; 4]` - Mutable backdrop straight RGBA pixel.
/// - `[f32; 4]` - Source straight RGBA pixel.
/// - `f32` - Effective source alpha in `[0, 1]`.
/// - `&F` - Monomorphized per-channel blend function.
fn composite_pixel_separable<F>(dst: &mut [f32; 4], src: [f32; 4], sa: f32, channel_fn: &F)
where
    F: Fn(f32, f32) -> f32,
{
    let da: f32 = sanitize_unit_alpha(dst[3]);
    let out_a: f32 = sa + da * (1.0 - sa);
    let valid_out: bool = out_a > 0.0;
    let safe_out_a: f32 = if valid_out { out_a } else { 1.0 };
    let br: f32 = channel_fn(dst[0], src[0]);
    let bg: f32 = channel_fn(dst[1], src[1]);
    let bb: f32 = channel_fn(dst[2], src[2]);
    let inv_da: f32 = 1.0 - da;
    let da_rem: f32 = da * (1.0 - sa);
    let r: f32 = (sa * (inv_da * src[0] + da * br) + da_rem * dst[0]) / safe_out_a;
    let g: f32 = (sa * (inv_da * src[1] + da * bg) + da_rem * dst[1]) / safe_out_a;
    let b: f32 = (sa * (inv_da * src[2] + da * bb) + da_rem * dst[2]) / safe_out_a;
    let valid_sa: bool = sa > 0.0;
    let keep: bool = !valid_sa;
    let clear: bool = !keep && !valid_out;
    dst[0] = if keep {
        dst[0]
    } else if clear {
        0.0
    } else {
        r
    };
    dst[1] = if keep {
        dst[1]
    } else if clear {
        0.0
    } else {
        g
    };
    dst[2] = if keep {
        dst[2]
    } else if clear {
        0.0
    } else {
        b
    };
    dst[3] = if keep {
        dst[3]
    } else if clear {
        0.0
    } else {
        out_a
    };
}

/// Composite a contiguous row using a monomorphized separable per-channel blend kernel in 4-wide SIMD quads.
///
/// # Arguments
///
/// - `&mut [[f32; 4]]` - Mutable destination row.
/// - `&[[f32; 4]]` - Source row.
/// - `Option<&[f32]>` - Optional per-pixel mask in `[0, 1]`.
/// - `f32` - Clamped layer opacity in `[0, 1]`.
/// - `F` - Monomorphized per-channel blend function.
fn composite_row_separable<F>(
    dst: &mut [[f32; 4]],
    src: &[[f32; 4]],
    mask: Option<&[f32]>,
    opacity: f32,
    channel_fn: F,
) where
    F: Fn(f32, f32) -> f32,
{
    match mask {
        Some(mask_row) => {
            let len: usize = dst.len().min(src.len()).min(mask_row.len());
            let (dst_q, dst_rem): (&mut [[[f32; 4]; 4]], &mut [[f32; 4]]) =
                dst[..len].as_chunks_mut::<4>();
            let (src_q, src_rem): (&[[[f32; 4]; 4]], &[[f32; 4]]) = src[..len].as_chunks::<4>();
            let (mask_q, mask_rem): (&[[f32; 4]], &[f32]) = mask_row[..len].as_chunks::<4>();
            for ((d_q, s_q), m_q) in dst_q.iter_mut().zip(src_q.iter()).zip(mask_q.iter()) {
                let sa: [f32; 4] = [
                    sanitize_unit_alpha(
                        sanitize_unit_alpha(s_q[0][3]) * opacity * sanitize_unit_alpha(m_q[0]),
                    ),
                    sanitize_unit_alpha(
                        sanitize_unit_alpha(s_q[1][3]) * opacity * sanitize_unit_alpha(m_q[1]),
                    ),
                    sanitize_unit_alpha(
                        sanitize_unit_alpha(s_q[2][3]) * opacity * sanitize_unit_alpha(m_q[2]),
                    ),
                    sanitize_unit_alpha(
                        sanitize_unit_alpha(s_q[3][3]) * opacity * sanitize_unit_alpha(m_q[3]),
                    ),
                ];
                composite_quad_separable(d_q, s_q, sa, &channel_fn);
            }
            for ((d, s), &m) in dst_rem.iter_mut().zip(src_rem.iter()).zip(mask_rem.iter()) {
                let sa: f32 = sanitize_unit_alpha(
                    sanitize_unit_alpha(s[3]) * opacity * sanitize_unit_alpha(m),
                );
                composite_pixel_separable(d, *s, sa, &channel_fn);
            }
        }
        None => {
            let len: usize = dst.len().min(src.len());
            let (dst_q, dst_rem): (&mut [[[f32; 4]; 4]], &mut [[f32; 4]]) =
                dst[..len].as_chunks_mut::<4>();
            let (src_q, src_rem): (&[[[f32; 4]; 4]], &[[f32; 4]]) = src[..len].as_chunks::<4>();
            for (d_q, s_q) in dst_q.iter_mut().zip(src_q.iter()) {
                let sa: [f32; 4] = [
                    sanitize_unit_alpha(sanitize_unit_alpha(s_q[0][3]) * opacity),
                    sanitize_unit_alpha(sanitize_unit_alpha(s_q[1][3]) * opacity),
                    sanitize_unit_alpha(sanitize_unit_alpha(s_q[2][3]) * opacity),
                    sanitize_unit_alpha(sanitize_unit_alpha(s_q[3][3]) * opacity),
                ];
                composite_quad_separable(d_q, s_q, sa, &channel_fn);
            }
            for (d, s) in dst_rem.iter_mut().zip(src_rem.iter()) {
                let sa: f32 = sanitize_unit_alpha(sanitize_unit_alpha(s[3]) * opacity);
                composite_pixel_separable(d, *s, sa, &channel_fn);
            }
        }
    }
}

/// Composite one straight-alpha pixel pair with a monomorphized RGB blend kernel branchlessly.
///
/// # Arguments
///
/// - `&mut [f32; 4]` - Mutable backdrop straight RGBA pixel.
/// - `[f32; 4]` - Source straight RGBA pixel.
/// - `f32` - Effective source alpha in `[0, 1]`.
/// - `&F` - Monomorphized RGB blend function.
fn composite_pixel_branchless<F>(dst: &mut [f32; 4], src: [f32; 4], sa: f32, blend_fn: &F)
where
    F: Fn([f32; 3], [f32; 3]) -> [f32; 3],
{
    let da: f32 = sanitize_unit_alpha(dst[3]);
    let out_a: f32 = sa + da * (1.0 - sa);
    let valid_out: bool = out_a > 0.0;
    let safe_out_a: f32 = if valid_out { out_a } else { 1.0 };
    let blended: [f32; 3] = blend_fn([dst[0], dst[1], dst[2]], [src[0], src[1], src[2]]);
    let inv_da: f32 = 1.0 - da;
    let da_rem: f32 = da * (1.0 - sa);
    let r: f32 = (sa * (inv_da * src[0] + da * blended[0]) + da_rem * dst[0]) / safe_out_a;
    let g: f32 = (sa * (inv_da * src[1] + da * blended[1]) + da_rem * dst[1]) / safe_out_a;
    let b: f32 = (sa * (inv_da * src[2] + da * blended[2]) + da_rem * dst[2]) / safe_out_a;
    let valid_sa: bool = sa > 0.0;
    let keep: bool = !valid_sa;
    let clear: bool = !keep && !valid_out;
    dst[0] = if keep {
        dst[0]
    } else if clear {
        0.0
    } else {
        r
    };
    dst[1] = if keep {
        dst[1]
    } else if clear {
        0.0
    } else {
        g
    };
    dst[2] = if keep {
        dst[2]
    } else if clear {
        0.0
    } else {
        b
    };
    dst[3] = if keep {
        dst[3]
    } else if clear {
        0.0
    } else {
        out_a
    };
}

/// Composite four straight-alpha pixels in SIMD-friendly planar form with a monomorphized RGB blend kernel.
///
/// # Arguments
///
/// - `&mut [[f32; 4]; 4]` - Four mutable destination RGBA pixels.
/// - `&[[f32; 4]; 4]` - Four source RGBA pixels.
/// - `[f32; 4]` - Effective source alpha per pixel in `[0, 1]`.
/// - `&F` - Monomorphized RGB blend function.
fn composite_quad_branchless<F>(
    dst: &mut [[f32; 4]; 4],
    src: &[[f32; 4]; 4],
    sa: [f32; 4],
    blend_fn: &F,
) where
    F: Fn([f32; 3], [f32; 3]) -> [f32; 3],
{
    let b0: [f32; 3] = blend_fn(
        [dst[0][0], dst[0][1], dst[0][2]],
        [src[0][0], src[0][1], src[0][2]],
    );
    let b1: [f32; 3] = blend_fn(
        [dst[1][0], dst[1][1], dst[1][2]],
        [src[1][0], src[1][1], src[1][2]],
    );
    let b2: [f32; 3] = blend_fn(
        [dst[2][0], dst[2][1], dst[2][2]],
        [src[2][0], src[2][1], src[2][2]],
    );
    let b3: [f32; 3] = blend_fn(
        [dst[3][0], dst[3][1], dst[3][2]],
        [src[3][0], src[3][1], src[3][2]],
    );
    let br: [f32; 4] = [b0[0], b1[0], b2[0], b3[0]];
    let bg: [f32; 4] = [b0[1], b1[1], b2[1], b3[1]];
    let bb: [f32; 4] = [b0[2], b1[2], b2[2], b3[2]];
    let dr: [f32; 4] = [dst[0][0], dst[1][0], dst[2][0], dst[3][0]];
    let dg: [f32; 4] = [dst[0][1], dst[1][1], dst[2][1], dst[3][1]];
    let db: [f32; 4] = [dst[0][2], dst[1][2], dst[2][2], dst[3][2]];
    let da_raw: [f32; 4] = [dst[0][3], dst[1][3], dst[2][3], dst[3][3]];
    let sr: [f32; 4] = [src[0][0], src[1][0], src[2][0], src[3][0]];
    let sg: [f32; 4] = [src[0][1], src[1][1], src[2][1], src[3][1]];
    let sb: [f32; 4] = [src[0][2], src[1][2], src[2][2], src[3][2]];
    let mut out_r: [f32; 4] = [0.0; 4];
    let mut out_g: [f32; 4] = [0.0; 4];
    let mut out_b: [f32; 4] = [0.0; 4];
    let mut out_a_arr: [f32; 4] = [0.0; 4];
    for i in 0..4 {
        let s_a: f32 = sa[i];
        let d_a: f32 = sanitize_unit_alpha(da_raw[i]);
        let one_minus_sa: f32 = 1.0 - s_a;
        let out_a: f32 = s_a + d_a * one_minus_sa;
        let valid_out: bool = out_a > 0.0;
        let safe_a: f32 = if valid_out { out_a } else { 1.0 };
        let inv_da: f32 = 1.0 - d_a;
        let da_rem: f32 = d_a * one_minus_sa;
        let r: f32 = (s_a * (inv_da * sr[i] + d_a * br[i]) + da_rem * dr[i]) / safe_a;
        let g: f32 = (s_a * (inv_da * sg[i] + d_a * bg[i]) + da_rem * dg[i]) / safe_a;
        let b: f32 = (s_a * (inv_da * sb[i] + d_a * bb[i]) + da_rem * db[i]) / safe_a;
        let valid_sa: bool = s_a > 0.0;
        let keep: bool = !valid_sa;
        let clear: bool = !keep && !valid_out;
        out_r[i] = if keep {
            dr[i]
        } else if clear {
            0.0
        } else {
            r
        };
        out_g[i] = if keep {
            dg[i]
        } else if clear {
            0.0
        } else {
            g
        };
        out_b[i] = if keep {
            db[i]
        } else if clear {
            0.0
        } else {
            b
        };
        out_a_arr[i] = if keep {
            da_raw[i]
        } else if clear {
            0.0
        } else {
            out_a
        };
    }
    dst[0] = [out_r[0], out_g[0], out_b[0], out_a_arr[0]];
    dst[1] = [out_r[1], out_g[1], out_b[1], out_a_arr[1]];
    dst[2] = [out_r[2], out_g[2], out_b[2], out_a_arr[2]];
    dst[3] = [out_r[3], out_g[3], out_b[3], out_a_arr[3]];
}

/// Composite a contiguous row using a monomorphized branchless blend kernel and hoisted mask dispatch.
///
/// # Arguments
///
/// - `&mut [[f32; 4]]` - Mutable destination row.
/// - `&[[f32; 4]]` - Source row.
/// - `Option<&[f32]>` - Optional per-pixel mask in `[0, 1]`.
/// - `f32` - Clamped layer opacity in `[0, 1]`.
/// - `F` - Monomorphized RGB blend function.
fn composite_row_branchless<F>(
    dst: &mut [[f32; 4]],
    src: &[[f32; 4]],
    mask: Option<&[f32]>,
    opacity: f32,
    blend_fn: F,
) where
    F: Fn([f32; 3], [f32; 3]) -> [f32; 3],
{
    match mask {
        Some(mask_row) => {
            let len: usize = dst.len().min(src.len()).min(mask_row.len());
            let (dst_q, dst_rem): (&mut [[[f32; 4]; 4]], &mut [[f32; 4]]) =
                dst[..len].as_chunks_mut::<4>();
            let (src_q, src_rem): (&[[[f32; 4]; 4]], &[[f32; 4]]) = src[..len].as_chunks::<4>();
            let (mask_q, mask_rem): (&[[f32; 4]], &[f32]) = mask_row[..len].as_chunks::<4>();
            for ((d_q, s_q), m_q) in dst_q.iter_mut().zip(src_q.iter()).zip(mask_q.iter()) {
                let sa: [f32; 4] = [
                    sanitize_unit_alpha(
                        sanitize_unit_alpha(s_q[0][3]) * opacity * sanitize_unit_alpha(m_q[0]),
                    ),
                    sanitize_unit_alpha(
                        sanitize_unit_alpha(s_q[1][3]) * opacity * sanitize_unit_alpha(m_q[1]),
                    ),
                    sanitize_unit_alpha(
                        sanitize_unit_alpha(s_q[2][3]) * opacity * sanitize_unit_alpha(m_q[2]),
                    ),
                    sanitize_unit_alpha(
                        sanitize_unit_alpha(s_q[3][3]) * opacity * sanitize_unit_alpha(m_q[3]),
                    ),
                ];
                composite_quad_branchless(d_q, s_q, sa, &blend_fn);
            }
            for ((d, s), &m) in dst_rem.iter_mut().zip(src_rem.iter()).zip(mask_rem.iter()) {
                let sa: f32 = sanitize_unit_alpha(
                    sanitize_unit_alpha(s[3]) * opacity * sanitize_unit_alpha(m),
                );
                composite_pixel_branchless(d, *s, sa, &blend_fn);
            }
        }
        None => {
            let len: usize = dst.len().min(src.len());
            let (dst_q, dst_rem): (&mut [[[f32; 4]; 4]], &mut [[f32; 4]]) =
                dst[..len].as_chunks_mut::<4>();
            let (src_q, src_rem): (&[[[f32; 4]; 4]], &[[f32; 4]]) = src[..len].as_chunks::<4>();
            for (d_q, s_q) in dst_q.iter_mut().zip(src_q.iter()) {
                let sa: [f32; 4] = [
                    sanitize_unit_alpha(sanitize_unit_alpha(s_q[0][3]) * opacity),
                    sanitize_unit_alpha(sanitize_unit_alpha(s_q[1][3]) * opacity),
                    sanitize_unit_alpha(sanitize_unit_alpha(s_q[2][3]) * opacity),
                    sanitize_unit_alpha(sanitize_unit_alpha(s_q[3][3]) * opacity),
                ];
                composite_quad_branchless(d_q, s_q, sa, &blend_fn);
            }
            for (d, s) in dst_rem.iter_mut().zip(src_rem.iter()) {
                let sa: f32 = sanitize_unit_alpha(sanitize_unit_alpha(s[3]) * opacity);
                composite_pixel_branchless(d, *s, sa, &blend_fn);
            }
        }
    }
}

/// Composite a contiguous row using an HSL blend kernel, skipping zero-alpha pixels.
///
/// # Arguments
///
/// - `&mut [[f32; 4]]` - Mutable destination row.
/// - `&[[f32; 4]]` - Source row.
/// - `Option<&[f32]>` - Optional per-pixel mask in `[0, 1]`.
/// - `f32` - Clamped layer opacity in `[0, 1]`.
/// - `F` - Monomorphized non-separable RGB blend function.
fn composite_row_nonseparable<F>(
    dst: &mut [[f32; 4]],
    src: &[[f32; 4]],
    mask: Option<&[f32]>,
    opacity: f32,
    blend_fn: F,
) where
    F: Fn([f32; 3], [f32; 3]) -> [f32; 3],
{
    match mask {
        Some(mask_row) => {
            let len: usize = dst.len().min(src.len()).min(mask_row.len());
            for ((d, s), &m) in dst[..len]
                .iter_mut()
                .zip(src[..len].iter())
                .zip(mask_row[..len].iter())
            {
                let sa: f32 = sanitize_unit_alpha(
                    sanitize_unit_alpha(s[3]) * opacity * sanitize_unit_alpha(m),
                );
                let active: bool = sa > 0.0;
                if !active {
                    continue;
                }
                let da: f32 = sanitize_unit_alpha(d[3]);
                let out_a: f32 = sa + da * (1.0 - sa);
                let valid_out: bool = out_a > 0.0;
                if !valid_out {
                    *d = [0.0; 4];
                    continue;
                }
                let blended: [f32; 3] = blend_fn([d[0], d[1], d[2]], [s[0], s[1], s[2]]);
                let inv_da: f32 = 1.0 - da;
                let da_rem: f32 = da * (1.0 - sa);
                d[0] = (sa * (inv_da * s[0] + da * blended[0]) + da_rem * d[0]) / out_a;
                d[1] = (sa * (inv_da * s[1] + da * blended[1]) + da_rem * d[1]) / out_a;
                d[2] = (sa * (inv_da * s[2] + da * blended[2]) + da_rem * d[2]) / out_a;
                d[3] = out_a;
            }
        }
        None => {
            let len: usize = dst.len().min(src.len());
            for (d, s) in dst[..len].iter_mut().zip(src[..len].iter()) {
                let sa: f32 = sanitize_unit_alpha(sanitize_unit_alpha(s[3]) * opacity);
                let active: bool = sa > 0.0;
                if !active {
                    continue;
                }
                let da: f32 = sanitize_unit_alpha(d[3]);
                let out_a: f32 = sa + da * (1.0 - sa);
                let valid_out: bool = out_a > 0.0;
                if !valid_out {
                    *d = [0.0; 4];
                    continue;
                }
                let blended: [f32; 3] = blend_fn([d[0], d[1], d[2]], [s[0], s[1], s[2]]);
                let inv_da: f32 = 1.0 - da;
                let da_rem: f32 = da * (1.0 - sa);
                d[0] = (sa * (inv_da * s[0] + da * blended[0]) + da_rem * d[0]) / out_a;
                d[1] = (sa * (inv_da * s[1] + da * blended[1]) + da_rem * d[1]) / out_a;
                d[2] = (sa * (inv_da * s[2] + da * blended[2]) + da_rem * d[2]) / out_a;
                d[3] = out_a;
            }
        }
    }
}

/// Composite a contiguous row with Dissolve stochastic dithering and hoisted mask dispatch.
///
/// # Arguments
///
/// - `&mut [[f32; 4]]` - Mutable destination row.
/// - `&[[f32; 4]]` - Source row.
/// - `Option<&[f32]>` - Optional per-pixel mask in `[0, 1]`.
/// - `f32` - Clamped layer opacity in `[0, 1]`.
/// - `u32` - Row index for deterministic spatial dithering.
fn composite_row_dissolve(
    dst: &mut [[f32; 4]],
    src: &[[f32; 4]],
    mask: Option<&[f32]>,
    opacity: f32,
    y: u32,
) {
    match mask {
        Some(mask_row) => {
            let len: usize = dst.len().min(src.len()).min(mask_row.len());
            for (x, ((d, s), &m)) in dst[..len]
                .iter_mut()
                .zip(src[..len].iter())
                .zip(mask_row[..len].iter())
                .enumerate()
            {
                let eff_a: f32 = sanitize_unit_alpha(s[3]) * opacity * sanitize_unit_alpha(m);
                let active: bool = eff_a > 0.0;
                if !active || dissolve_threshold(x as u32, y) >= eff_a {
                    continue;
                }
                let da: f32 = sanitize_unit_alpha(d[3]);
                let inv_da: f32 = 1.0 - da;
                let s0: f32 = finite_or(s[0], s[0]);
                let s1: f32 = finite_or(s[1], s[1]);
                let s2: f32 = finite_or(s[2], s[2]);
                d[0] = inv_da * s[0] + da * s0;
                d[1] = inv_da * s[1] + da * s1;
                d[2] = inv_da * s[2] + da * s2;
                d[3] = 1.0;
            }
        }
        None => {
            let len: usize = dst.len().min(src.len());
            for (x, (d, s)) in dst[..len].iter_mut().zip(src[..len].iter()).enumerate() {
                let eff_a: f32 = sanitize_unit_alpha(s[3]) * opacity;
                let active: bool = eff_a > 0.0;
                if !active || dissolve_threshold(x as u32, y) >= eff_a {
                    continue;
                }
                let da: f32 = sanitize_unit_alpha(d[3]);
                let inv_da: f32 = 1.0 - da;
                let s0: f32 = finite_or(s[0], s[0]);
                let s1: f32 = finite_or(s[1], s[1]);
                let s2: f32 = finite_or(s[2], s[2]);
                d[0] = inv_da * s[0] + da * s0;
                d[1] = inv_da * s[1] + da * s1;
                d[2] = inv_da * s[2] + da * s2;
                d[3] = 1.0;
            }
        }
    }
}

/// Dispatch hoisted-mode row compositing bit-accurately across all 28 blend modes.
///
/// # Arguments
///
/// - `BlendMode` - Blend mode to apply across the row.
/// - `&mut [[f32; 4]]` - Mutable backdrop row.
/// - `&[[f32; 4]]` - Source row.
/// - `Option<&[f32]>` - Optional per-pixel mask in `[0, 1]`.
/// - `f32` - Layer opacity in `[0, 1]`.
/// - `u32` - Pixel row index (used for Dissolve).
pub(crate) fn composite_row_dispatch(
    mode: BlendMode,
    dst: &mut [[f32; 4]],
    src: &[[f32; 4]],
    mask: Option<&[f32]>,
    opacity: f32,
    y: u32,
) {
    if !opacity.is_finite() || opacity <= 0.0 {
        return;
    }
    let clamped_opacity: f32 = opacity.min(1.0);
    match mode {
        BlendMode::Normal | BlendMode::PassThrough => {
            composite_row_separable(dst, src, mask, clamped_opacity, normal_channel);
        }
        BlendMode::Dissolve => {
            composite_row_dissolve(dst, src, mask, clamped_opacity, y);
        }
        BlendMode::Darken => {
            composite_row_separable(dst, src, mask, clamped_opacity, darken_channel);
        }
        BlendMode::Multiply => {
            composite_row_separable(dst, src, mask, clamped_opacity, multiply_channel);
        }
        BlendMode::ColorBurn => {
            composite_row_separable(dst, src, mask, clamped_opacity, color_burn_safe_channel);
        }
        BlendMode::LinearBurn => {
            composite_row_separable(dst, src, mask, clamped_opacity, linear_burn_channel);
        }
        BlendMode::DarkerColor => {
            composite_row_branchless(dst, src, mask, clamped_opacity, blend_darker_color_rgb);
        }
        BlendMode::Lighten => {
            composite_row_separable(dst, src, mask, clamped_opacity, lighten_channel);
        }
        BlendMode::Screen => {
            composite_row_separable(dst, src, mask, clamped_opacity, screen_safe_channel);
        }
        BlendMode::ColorDodge => {
            composite_row_separable(dst, src, mask, clamped_opacity, color_dodge_safe_channel);
        }
        BlendMode::LinearDodge => {
            composite_row_separable(dst, src, mask, clamped_opacity, linear_dodge_channel);
        }
        BlendMode::LighterColor => {
            composite_row_branchless(dst, src, mask, clamped_opacity, blend_lighter_color_rgb);
        }
        BlendMode::Overlay => {
            composite_row_separable(dst, src, mask, clamped_opacity, overlay_channel);
        }
        BlendMode::SoftLight => {
            composite_row_separable(dst, src, mask, clamped_opacity, soft_light_safe_channel);
        }
        BlendMode::HardLight => {
            composite_row_separable(dst, src, mask, clamped_opacity, hard_light_channel);
        }
        BlendMode::VividLight => {
            composite_row_separable(dst, src, mask, clamped_opacity, vivid_light_channel);
        }
        BlendMode::LinearLight => {
            composite_row_separable(dst, src, mask, clamped_opacity, linear_light_channel);
        }
        BlendMode::PinLight => {
            composite_row_separable(dst, src, mask, clamped_opacity, pin_light_channel);
        }
        BlendMode::HardMix => {
            composite_row_separable(dst, src, mask, clamped_opacity, hard_mix_channel);
        }
        BlendMode::Difference => {
            composite_row_separable(dst, src, mask, clamped_opacity, difference_channel);
        }
        BlendMode::Exclusion => {
            composite_row_separable(dst, src, mask, clamped_opacity, exclusion_channel);
        }
        BlendMode::Subtract => {
            composite_row_separable(dst, src, mask, clamped_opacity, subtract_channel);
        }
        BlendMode::Divide => {
            composite_row_separable(dst, src, mask, clamped_opacity, divide_channel);
        }
        BlendMode::Hue => {
            composite_row_nonseparable(dst, src, mask, clamped_opacity, blend_hue_rgb);
        }
        BlendMode::Saturation => {
            composite_row_nonseparable(dst, src, mask, clamped_opacity, blend_saturation_rgb);
        }
        BlendMode::Color => {
            composite_row_nonseparable(dst, src, mask, clamped_opacity, blend_color_rgb);
        }
        BlendMode::Luminosity => {
            composite_row_nonseparable(dst, src, mask, clamped_opacity, blend_luminosity_rgb);
        }
    }
}
