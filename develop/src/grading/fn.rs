use super::*;

/// Interpolate across the 8-band HSL hue circle with exact partition-of-unity weights at every band center.
///
/// # Arguments
///
/// - `f32` - Input hue in `[0, 360)`.
///
/// # Returns
///
/// - `(usize, usize, f32)` - Adjacent band indices `(lo, hi)` and smooth blend fraction `t` in `[0, 1]`.
fn hue_band_blend(hue_deg: f32) -> (usize, usize, f32) {
    let h: f32 = hue_deg.rem_euclid(360.0);
    for (i, &c0) in HSL_BAND_CENTERS.iter().enumerate() {
        let next_idx: usize = (i + 1) % 8;
        let c1: f32 = if next_idx == 0 {
            360.0
        } else {
            HSL_BAND_CENTERS[next_idx]
        };
        if h >= c0 && h <= c1 {
            let linear: f32 = ((h - c0) / (c1 - c0).max(1.0e-5)).clamp(0.0, 1.0);
            let smooth: f32 = linear * linear * (3.0 - 2.0 * linear);
            return (i, next_idx, smooth);
        }
    }
    (7, 0, 0.0)
}

/// Apply the 8-band HSL Color Mixer to a linear RGB triplet.
///
/// # Arguments
///
/// - `[f32; 3]` - Input linear RGB.
/// - `&HslMixer` - Eight-band HSL configuration.
///
/// # Returns
///
/// - `[f32; 3]` - Color-graded linear RGB.
pub(crate) fn apply_hsl_pixel(rgb: [f32; 3], hsl: &HslMixer) -> [f32; 3] {
    let hues: [f32; 8] = hsl.get_hue();
    let sats: [f32; 8] = hsl.get_saturation();
    let lums: [f32; 8] = hsl.get_luminance();
    let has_hue: bool = hues.iter().any(|&v: &f32| v.abs() > 1.0e-5);
    let has_sat: bool = sats.iter().any(|&v: &f32| v.abs() > 1.0e-5);
    let has_lum: bool = lums.iter().any(|&v: &f32| v.abs() > 1.0e-5);
    if !has_hue && !has_sat && !has_lum {
        return rgb;
    }
    let scale: f32 = rgb[0].max(rgb[1]).max(rgb[2]).max(1.0);
    let srgb: [f32; 3] = [
        ColorMath::linear_to_srgb(rgb[0] / scale),
        ColorMath::linear_to_srgb(rgb[1] / scale),
        ColorMath::linear_to_srgb(rgb[2] / scale),
    ];
    let [h, s, l]: [f32; 3] = ColorMath::rgb_to_hsl(srgb);
    if s <= 1.0e-4 {
        return rgb;
    }
    let (i0, i1, t): (usize, usize, f32) = hue_band_blend(h);
    let w0: f32 = 1.0 - t;
    let dh: f32 = hues[i0] * w0 + hues[i1] * t;
    let ds: f32 = sats[i0] * w0 + sats[i1] * t;
    let dl: f32 = lums[i0] * w0 + lums[i1] * t;
    let nh: f32 = (h + dh.clamp(-60.0, 60.0)).rem_euclid(360.0);
    let ds_c: f32 = ds.clamp(-1.0, 1.0);
    let ns: f32 = if ds_c >= 0.0 {
        s + (1.0 - s) * ds_c
    } else {
        s * (1.0 + ds_c)
    }
    .clamp(0.0, 1.0);
    let dl_c: f32 = dl.clamp(-1.0, 1.0);
    let nl: f32 = (l + dl_c * 0.35 * s).clamp(0.0, 1.0);
    let out_srgb: [f32; 3] = ColorMath::hsl_to_rgb([nh, ns, nl]);
    [
        ColorMath::srgb_to_linear(out_srgb[0]) * scale,
        ColorMath::srgb_to_linear(out_srgb[1]) * scale,
        ColorMath::srgb_to_linear(out_srgb[2]) * scale,
    ]
}

/// Apply 3-way split-toning color wheels to a linear RGB triplet.
///
/// # Arguments
///
/// - `[f32; 3]` - Input linear RGB.
/// - `&ColorWheels` - Three-way grading wheels.
///
/// # Returns
///
/// - `[f32; 3]` - Graded linear RGB.
pub(crate) fn apply_wheels_pixel(rgb: [f32; 3], wheels: &ColorWheels) -> [f32; 3] {
    let sh: ColorWheel = wheels.get_shadows();
    let mid: ColorWheel = wheels.get_midtones();
    let hi: ColorWheel = wheels.get_highlights();
    let active: bool = sh.get_saturation() > 0.0
        || sh.get_luminance().abs() > 1.0e-5
        || mid.get_saturation() > 0.0
        || mid.get_luminance().abs() > 1.0e-5
        || hi.get_saturation() > 0.0
        || hi.get_luminance().abs() > 1.0e-5;
    if !active {
        return rgb;
    }
    let luma_srgb: f32 = ColorMath::linear_to_srgb(ColorMath::luminance(rgb));
    let pivot: f32 = (0.5 - wheels.get_balance().clamp(-1.0, 1.0) * 0.35).clamp(0.1, 0.9);
    let blend_exp: f32 = 1.0 + (1.0 - wheels.get_blending().clamp(0.0, 1.0)) * 2.0;
    let w_sh: f32 = (1.0 - (luma_srgb / pivot).clamp(0.0, 1.0)).powf(blend_exp);
    let w_hi: f32 = ((luma_srgb - pivot) / (1.0 - pivot))
        .clamp(0.0, 1.0)
        .powf(blend_exp);
    let w_mid: f32 = (1.0 - w_sh - w_hi).max(0.0);
    let mut out: [f32; 3] = rgb;
    for (wheel, weight) in [(sh, w_sh), (mid, w_mid), (hi, w_hi)] {
        if weight <= 1.0e-5 {
            continue;
        }
        let sat: f32 = wheel.get_saturation().clamp(0.0, 1.0);
        if sat > 0.0 {
            let tint_srgb: [f32; 3] = ColorMath::hsl_to_rgb([wheel.get_hue_deg(), 1.0, 0.5]);
            for c in 0..3 {
                let offset: f32 = (tint_srgb[c] - 0.5) * sat * weight * 0.45;
                out[c] *= 2.0_f32.powf(offset);
            }
        }
        let lum: f32 = wheel.get_luminance().clamp(-1.0, 1.0);
        if lum.abs() > 1.0e-5 {
            let gain: f32 = 2.0_f32.powf(lum * weight * 0.6);
            for channel in &mut out {
                *channel *= gain;
            }
        }
    }
    out
}

/// Apply a film/HDR tone mapping curve to linear RGB.
///
/// # Arguments
///
/// - `[f32; 3]` - Input scene-referred linear RGB.
/// - `ToneMapOperator` - Tone mapping operator.
///
/// # Returns
///
/// - `[f32; 3]` - Tone-mapped linear RGB.
pub(crate) fn apply_tone_map_pixel(rgb: [f32; 3], op: ToneMapOperator) -> [f32; 3] {
    match op {
        ToneMapOperator::None => rgb,
        ToneMapOperator::Aces => {
            let mut out: [f32; 3] = [0.0; 3];
            for c in 0..3 {
                let x: f32 = rgb[c].max(0.0);
                out[c] = ((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14)).clamp(0.0, 1.0);
            }
            out
        }
        ToneMapOperator::AgX => {
            let mut out: [f32; 3] = [0.0; 3];
            let luma: f32 = ColorMath::luminance(rgb).max(0.0);
            let desat: f32 = (luma / (luma + 1.5)).clamp(0.0, 0.75);
            for c in 0..3 {
                let x: f32 = (rgb[c].max(0.0) * (1.0 - desat) + luma * desat).max(0.0);
                let log_v: f32 = ((x + 1.0e-5).log2() + 10.0) / 14.0;
                let t: f32 = log_v.clamp(0.0, 1.0);
                out[c] = t * t * (3.0 - 2.0 * t);
            }
            out
        }
        ToneMapOperator::Filmic => {
            let curve: fn(f32) -> f32 = |x: f32| {
                ((x * (0.15 * x + 0.05) + 0.004) / (x * (0.15 * x + 0.5) + 0.06)) - 0.02 / 0.30
            };
            let white_scale: f32 = 1.0 / curve(11.2).max(1.0e-5);
            [
                (curve(rgb[0].max(0.0) * 2.0) * white_scale).clamp(0.0, 1.0),
                (curve(rgb[1].max(0.0) * 2.0) * white_scale).clamp(0.0, 1.0),
                (curve(rgb[2].max(0.0) * 2.0) * white_scale).clamp(0.0, 1.0),
            ]
        }
        ToneMapOperator::Reinhard => {
            let luma: f32 = ColorMath::luminance(rgb);
            if luma <= 1.0e-6 {
                return rgb;
            }
            let mapped: f32 = luma / (1.0 + luma);
            let ratio: f32 = mapped / luma;
            [rgb[0] * ratio, rgb[1] * ratio, rgb[2] * ratio]
        }
    }
}
