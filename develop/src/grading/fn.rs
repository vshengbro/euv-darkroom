use super::*;

/// Multiply a 3x3 row-major matrix by a 3-element RGB vector.
///
/// # Arguments
///
/// - `[[f32; 3]; 3]` - Row-major 3x3 transform matrix.
/// - `[f32; 3]` - Input RGB vector.
///
/// # Returns
///
/// - `[f32; 3]` - Transformed RGB vector.
fn mat3_mul_rgb(m: [[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

/// Evaluate Troy Sobotka's 6th-order polynomial AgX default contrast sigmoid on `[0, 1]`.
///
/// # Arguments
///
/// - `f32` - Normalized log2 domain input in `[0, 1]`.
///
/// # Returns
///
/// - `f32` - Display-referred contrast-mapped output in `[0, 1]`.
fn agx_default_contrast_sigmoid(x: f32) -> f32 {
    let v: f32 =
        (((((15.5 * x - 40.14) * x + 31.96) * x - 6.868) * x + 0.4298) * x + 0.1191) * x - 0.00232;
    v.clamp(0.0, 1.0)
}

/// Hash one integer 2D lattice point into a zero-mean deterministic scalar in `[-1, 1]`.
///
/// # Arguments
///
/// - `i64` - Lattice X coordinate.
/// - `i64` - Lattice Y coordinate.
/// - `u64` - Noise seed.
///
/// # Returns
///
/// - `f32` - Uniform deterministic value in `[-1, 1]`.
fn grain_lattice_hash(ix: i64, iy: i64, seed: u64) -> f32 {
    let key: u64 = (ix as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (iy as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9)
        ^ seed;
    let mixed: u64 = ImageMath::mix64(key);
    ((mixed >> 40) as f32) * (2.0 / 16_777_216.0) - 1.0
}

/// Evaluate C2-continuous quintic-interpolated 2D value noise in `[-1, 1]`.
///
/// # Arguments
///
/// - `f32` - Continuous X coordinate.
/// - `f32` - Continuous Y coordinate.
/// - `u64` - Noise seed.
///
/// # Returns
///
/// - `f32` - Smooth continuous noise sample in `[-1, 1]`.
fn value_noise_2d(fx: f32, fy: f32, seed: u64) -> f32 {
    let x0_f: f32 = fx.floor();
    let y0_f: f32 = fy.floor();
    let ix: i64 = x0_f as i64;
    let iy: i64 = y0_f as i64;
    let ux: f32 = fx - x0_f;
    let uy: f32 = fy - y0_f;
    let sx: f32 = ux * ux * ux * (ux * (ux * 6.0 - 15.0) + 10.0);
    let sy: f32 = uy * uy * uy * (uy * (uy * 6.0 - 15.0) + 10.0);
    let n00: f32 = grain_lattice_hash(ix, iy, seed);
    let n10: f32 = grain_lattice_hash(ix + 1, iy, seed);
    let n01: f32 = grain_lattice_hash(ix, iy + 1, seed);
    let n11: f32 = grain_lattice_hash(ix + 1, iy + 1, seed);
    let nx0: f32 = n00 + (n10 - n00) * sx;
    let nx1: f32 = n01 + (n11 - n01) * sx;
    nx0 + (nx1 - nx0) * sy
}

/// Evaluate smooth organic band-limited multi-scale photographic film grain at `(x, y)`.
///
/// # Arguments
///
/// - `f32` - Pixel X coordinate.
/// - `f32` - Pixel Y coordinate.
/// - `f32` - Grain particle scale (`1..=8`).
/// - `f32` - Grain roughness (`0..=1`) controlling high-frequency micro-granularity.
/// - `u64` - Deterministic seed.
///
/// # Returns
///
/// - `f32` - Zero-mean band-limited organic grain sample.
pub(crate) fn organic_film_grain(x: f32, y: f32, size: f32, roughness: f32, seed: u64) -> f32 {
    let f0: f32 = 1.0 / size.clamp(1.0, 8.0);
    let primary: f32 = value_noise_2d(x * f0 + 0.37, y * f0 + 0.71, seed);
    let low_freq: f32 = value_noise_2d(
        x * (f0 * 0.38) + 1.13,
        y * (f0 * 0.38) + 2.41,
        seed ^ 0x9e37_79b9_7f4a_7c15,
    );
    let band_limited: f32 = primary - 0.45 * low_freq;
    let rough_c: f32 = roughness.clamp(0.0, 1.0);
    if rough_c <= 1.0e-5 {
        return band_limited;
    }
    let rx: f32 = x * 0.73 + y * 0.31;
    let ry: f32 = y * 0.73 - x * 0.31;
    let fine: f32 = value_noise_2d(rx, ry, seed ^ 0x517c_c1b7_2722_0a95);
    let micro: f32 = grain_lattice_hash(x as i64, y as i64, seed ^ 0xd1b5_4a32_d192_ed03);
    band_limited * (1.0 - 0.2 * rough_c) + rough_c * (0.55 * fine + 0.35 * micro)
}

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
        s + s * (1.0 - s) * ds_c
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

/// Apply a film/HDR tone mapping curve (AP1 ACES RRT/ODT, Troy Sobotka AgX, Hable Filmic, or Reinhard) to linear RGB.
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
            let pos: [f32; 3] = [
                sanitize_finite(rgb[0]).clamp(0.0, 1.0e6),
                sanitize_finite(rgb[1]).clamp(0.0, 1.0e6),
                sanitize_finite(rgb[2]).clamp(0.0, 1.0e6),
            ];
            let ap1: [f32; 3] = mat3_mul_rgb(ACES_INPUT_MATRIX, pos);
            let mut fit: [f32; 3] = [0.0; 3];
            for c in 0..3 {
                let v: f32 = ap1[c];
                let num: f32 = v * (v + 0.024_578_6) - 0.000_090_537;
                let den: f32 = v * (0.983_729 * v + 0.432_951) + 0.238_081;
                fit[c] = num / den;
            }
            let out: [f32; 3] = mat3_mul_rgb(ACES_OUTPUT_MATRIX, fit);
            [
                out[0].clamp(0.0, 1.0),
                out[1].clamp(0.0, 1.0),
                out[2].clamp(0.0, 1.0),
            ]
        }
        ToneMapOperator::AgX => {
            let pos: [f32; 3] = [
                sanitize_finite(rgb[0]).clamp(0.0, 1.0e12),
                sanitize_finite(rgb[1]).clamp(0.0, 1.0e12),
                sanitize_finite(rgb[2]).clamp(0.0, 1.0e12),
            ];
            let inset: [f32; 3] = mat3_mul_rgb(AGX_INSET_MATRIX, pos);
            let inv_span: f32 = 1.0 / (AGX_MAX_EV - AGX_MIN_EV);
            let mut sig: [f32; 3] = [0.0; 3];
            for c in 0..3 {
                let v: f32 = inset[c];
                if v <= 1.0e-10 {
                    sig[c] = 0.0;
                } else {
                    let norm_log: f32 = ((v.log2() - AGX_MIN_EV) * inv_span).clamp(0.0, 1.0);
                    sig[c] = agx_default_contrast_sigmoid(norm_log);
                }
            }
            let outset: [f32; 3] = mat3_mul_rgb(AGX_OUTSET_MATRIX, sig);
            [
                outset[0].clamp(0.0, 1.0).powf(AGX_EOTF_GAMMA),
                outset[1].clamp(0.0, 1.0).powf(AGX_EOTF_GAMMA),
                outset[2].clamp(0.0, 1.0).powf(AGX_EOTF_GAMMA),
            ]
        }
        ToneMapOperator::Filmic => {
            let curve: fn(f32) -> f32 = |x: f32| {
                ((x * (0.15 * x + 0.05) + 0.004) / (x * (0.15 * x + 0.5) + 0.06)) - 0.02 / 0.30
            };
            let white_scale: f32 = 1.0 / curve(11.2).max(1.0e-5);
            [
                (curve(sanitize_finite(rgb[0]).clamp(0.0, 1.0e6) * 2.0) * white_scale)
                    .clamp(0.0, 1.0),
                (curve(sanitize_finite(rgb[1]).clamp(0.0, 1.0e6) * 2.0) * white_scale)
                    .clamp(0.0, 1.0),
                (curve(sanitize_finite(rgb[2]).clamp(0.0, 1.0e6) * 2.0) * white_scale)
                    .clamp(0.0, 1.0),
            ]
        }
        ToneMapOperator::Reinhard => {
            let clean: [f32; 3] = [
                sanitize_finite(rgb[0]),
                sanitize_finite(rgb[1]),
                sanitize_finite(rgb[2]),
            ];
            let luma: f32 = ColorMath::luminance(clean);
            if luma <= 1.0e-6 {
                return clean;
            }
            let mapped: f32 = luma / (1.0 + luma);
            let ratio: f32 = mapped / luma;
            [clean[0] * ratio, clean[1] * ratio, clean[2] * ratio]
        }
    }
}
