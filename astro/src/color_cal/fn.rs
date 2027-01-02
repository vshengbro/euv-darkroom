use super::*;

/// Neutralizes sky background color cast using visible pixels below an upper brightness limit.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear straight-alpha input image.
/// - `f32` - Inclusive upper brightness ceiling selecting sky background pixels.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Background-neutralized image or validation error.
pub(crate) fn neutralize_background(
    image: &Rgba32FImage,
    upper_limit: f32,
) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = image.dimensions();
    if width == 0 || height == 0 {
        return Err(String::from(EMPTY_IMAGE_ERROR));
    }
    if !upper_limit.is_finite() || upper_limit <= 0.0 {
        return Err(String::from(UPPER_LIMIT_ERROR));
    }
    let count: usize = width as usize * height as usize;
    let src_px: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..count];
    let step: usize = (count / SAMPLE_CAP).max(1);
    let n_chunks: usize = if count >= 65_536 { 16 } else { 1 };
    let chunk_len: usize = count.div_ceil(n_chunks);
    let parts: Vec<[Vec<f32>; 3]> = (0..n_chunks)
        .into_par_iter()
        .map(|ci: usize| {
            let start: usize = ci * chunk_len;
            let end: usize = (start + chunk_len).min(count);
            let est: usize = (end.saturating_sub(start)) / step + 1;
            let mut local: [Vec<f32>; 3] = [
                Vec::with_capacity(est),
                Vec::with_capacity(est),
                Vec::with_capacity(est),
            ];
            let rem: usize = start % step;
            let mut idx: usize = if rem == 0 {
                start
            } else {
                start + (step - rem)
            };
            while idx < end {
                let p: [f32; 4] = src_px[idx];
                if p[3] > 0.0
                    && p[0].is_finite()
                    && p[1].is_finite()
                    && p[2].is_finite()
                    && p[0] <= upper_limit
                    && p[1] <= upper_limit
                    && p[2] <= upper_limit
                {
                    local[0].push(p[0]);
                    local[1].push(p[1]);
                    local[2].push(p[2]);
                }
                idx += step;
            }
            local
        })
        .collect();
    let total_bg: usize = parts.iter().map(|p: &[Vec<f32>; 3]| p[0].len()).sum();
    if total_bg == 0 {
        return Err(String::from(NO_BG_PIXELS_ERROR));
    }
    let mut bg_samples: [Vec<f32>; 3] = [
        Vec::with_capacity(total_bg),
        Vec::with_capacity(total_bg),
        Vec::with_capacity(total_bg),
    ];
    for part in parts {
        bg_samples[0].extend_from_slice(&part[0]);
        bg_samples[1].extend_from_slice(&part[1]);
        bg_samples[2].extend_from_slice(&part[2]);
    }
    let mut medians: [f64; 3] = [0.0; 3];
    for ch in 0..3 {
        medians[ch] = sigma_clipped_median_fast(&mut bg_samples[ch], 2.5);
    }
    let target: f64 = (medians[0] + medians[1] + medians[2]) / 3.0;
    let delta: [f32; 3] = [
        (target - medians[0]) as f32,
        (target - medians[1]) as f32,
        (target - medians[2]) as f32,
    ];
    let mut output: Rgba32FImage = Rgba32FImage::new(width, height);
    let dst_px: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count];
    let par_chunk: usize = (count / 32).clamp(2048, 32_768);
    dst_px.par_chunks_mut(par_chunk).enumerate().for_each(
        |(ci, dst_blk): (usize, &mut [[f32; 4]])| {
            let start: usize = ci * par_chunk;
            let src_blk: &[[f32; 4]] = &src_px[start..start + dst_blk.len()];
            for i in 0..dst_blk.len() {
                let src: [f32; 4] = src_blk[i];
                let finite_all: bool = src[0].is_finite()
                    && src[1].is_finite()
                    && src[2].is_finite()
                    && src[3].is_finite();
                if !finite_all {
                    dst_blk[i] = [0.0; 4];
                    continue;
                }
                if src[3] <= 0.0 {
                    dst_blk[i] = src;
                    continue;
                }
                dst_blk[i] = [
                    (src[0] + delta[0]).max(0.0),
                    (src[1] + delta[1]).max(0.0),
                    (src[2] + delta[2]).max(0.0),
                    src[3],
                ];
            }
        },
    );
    Ok(output)
}

/// Performs Photometric Color Calibration (PCC) via robust blackbody star color fitting.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear straight-alpha input image.
/// - `&PccOptions` - Blackbody reference temperature, detection and outlier rejection settings.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Color-calibrated linear image or validation error.
pub(crate) fn photometric_color_calibrate(
    image: &Rgba32FImage,
    options: &PccOptions,
) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = image.dimensions();
    if width == 0 || height == 0 {
        return Err(String::from(EMPTY_IMAGE_ERROR));
    }
    let kelvin: f32 = options.get_white_reference_kelvin();
    if !kelvin.is_finite() || !(2500.0..=15000.0).contains(&kelvin) {
        return Err(String::from(KELVIN_ERROR));
    }
    let star_sigma: f32 = options.get_star_sigma();
    if !star_sigma.is_finite() || !(2.0..=12.0).contains(&star_sigma) {
        return Err(String::from(SIGMA_ERROR));
    }
    let sat_limit: f32 = options.get_saturation_limit();
    if !sat_limit.is_finite() || !(0.05..=1.0e6).contains(&sat_limit) {
        return Err(String::from(SATURATION_ERROR));
    }
    let outlier_sigma: f32 = options.get_outlier_sigma();
    if !outlier_sigma.is_finite() || !(1.0..=5.0).contains(&outlier_sigma) {
        return Err(String::from(OUTLIER_ERROR));
    }
    let w: usize = width as usize;
    let h: usize = height as usize;
    let count: usize = w * h;
    let src_px: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..count];
    let (sky_rgb, sky_noise): ([f64; 3], f64) = estimate_sky_stats(src_px);
    let candidates: Vec<registration::Star> = registration::detect_stars_limit(image, PCC_STAR_CAP);
    let min_peak: f64 = (f64::from(star_sigma) * sky_noise).max(1.0e-5);
    let mut color_logs: Vec<(f64, f64, f64)> = Vec::new();
    for star in &candidates {
        if let Some((fr, fg, fb)) =
            measure_star_aperture(src_px, w, h, star.x, star.y, sat_limit, min_peak)
        {
            let ln_rg: f64 = (fr / fg).ln();
            let ln_bg: f64 = (fb / fg).ln();
            if ln_rg.is_finite() && ln_bg.is_finite() {
                color_logs.push((ln_rg, ln_bg, fg));
            }
        }
    }
    if color_logs.len() < 3 {
        return Err(String::from(FEW_STARS_ERROR));
    }
    let (obs_rg, obs_bg): (f64, f64) =
        robust_star_color_fit(&color_logs, f64::from(outlier_sigma))?;
    let (target_rg, target_bg): (f64, f64) = blackbody_rgb_ratios(f64::from(kelvin));
    let raw_r: f64 = (target_rg / obs_rg).clamp(0.1, 10.0);
    let raw_g: f64 = 1.0;
    let raw_b: f64 = (target_bg / obs_bg).clamp(0.1, 10.0);
    let luma_norm: f64 = 0.2126 * raw_r + 0.7152 * raw_g + 0.0722 * raw_b;
    let gains: [f32; 3] = [
        (raw_r / luma_norm) as f32,
        (raw_g / luma_norm) as f32,
        (raw_b / luma_norm) as f32,
    ];
    let bg_neutral: f32 = ((sky_rgb[0] + sky_rgb[1] + sky_rgb[2]) / 3.0) as f32;
    let bg_f32: [f32; 3] = [sky_rgb[0] as f32, sky_rgb[1] as f32, sky_rgb[2] as f32];
    let neutralize: bool = options.get_neutralize_background();
    let mut output: Rgba32FImage = image.clone();
    let dst_px: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count];
    dst_px.par_iter_mut().zip(src_px.par_iter()).for_each(
        |(dst, src): (&mut [f32; 4], &[f32; 4])| {
            let finite_all: bool = src[0].is_finite()
                && src[1].is_finite()
                && src[2].is_finite()
                && src[3].is_finite();
            if !finite_all {
                *dst = [0.0; 4];
                return;
            }
            if src[3] <= 0.0 {
                return;
            }
            for ch in 0..3 {
                let val: f32 = if neutralize {
                    (src[ch] - bg_f32[ch]) * gains[ch] + bg_neutral
                } else {
                    src[ch] * gains[ch]
                };
                dst[ch] = val.max(0.0);
            }
        },
    );
    Ok(output)
}

/// Computes an iterative sigma-clipped median via `ImageMath::quantile_plane_fast`.
///
/// # Arguments
///
/// - `&mut Vec<f32>` - Sample buffer filtered in place.
/// - `f64` - Rejection multiplier in MAD sigmas.
///
/// # Returns
///
/// - `f64` - Robust clipped median.
fn sigma_clipped_median_fast(values: &mut Vec<f32>, sigma: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let max_f32: f64 = f64::from(f32::MAX);
    let mut med: f64 = f64::from(ImageMath::quantile_plane_fast(values, &[0.5])[0]);
    let mut devs: Vec<f32> = Vec::with_capacity(values.len());
    for _ in 0..2 {
        devs.clear();
        for &v in values.iter() {
            devs.push((f64::from(v) - med).abs().min(max_f32) as f32);
        }
        let mad_sigma: f64 =
            f64::from(ImageMath::quantile_plane_fast(&devs, &[0.5])[0]) * MAD_TO_SIGMA;
        if mad_sigma <= EPSILON {
            break;
        }
        let lo: f64 = med - sigma * mad_sigma;
        let hi: f64 = med + sigma * mad_sigma;
        let prev_len: usize = values.len();
        values.retain(|v: &f32| {
            let vf: f64 = f64::from(*v);
            vf >= lo && vf <= hi
        });
        if values.is_empty() || values.len() == prev_len {
            break;
        }
        med = f64::from(ImageMath::quantile_plane_fast(values, &[0.5])[0]);
    }
    med
}

/// Estimates per-channel sky background medians and global luminance noise sigma.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Source RGBA pixels.
///
/// # Returns
///
/// - `([f64; 3], f64)` - Sky background RGB medians and luminance MAD noise sigma.
fn estimate_sky_stats(src_px: &[[f32; 4]]) -> ([f64; 3], f64) {
    let count: usize = src_px.len();
    let step: usize = (count / SAMPLE_CAP).max(1);
    let mut ch_vals: [Vec<f32>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut luma_vals: Vec<f32> = Vec::new();
    let mut idx: usize = 0;
    let max_f32: f64 = f64::from(f32::MAX);
    while idx < count {
        let p: [f32; 4] = src_px[idx];
        if p[3] > 0.0 && p[0].is_finite() && p[1].is_finite() && p[2].is_finite() {
            let r: f64 = f64::from(p[0]);
            let g: f64 = f64::from(p[1]);
            let b: f64 = f64::from(p[2]);
            ch_vals[0].push(p[0]);
            ch_vals[1].push(p[1]);
            ch_vals[2].push(p[2]);
            luma_vals.push((0.2126 * r + 0.7152 * g + 0.0722 * b).clamp(-max_f32, max_f32) as f32);
        }
        idx += step;
    }
    let sky_rgb: [f64; 3] = [
        sigma_clipped_median_fast(&mut ch_vals[0], 2.5),
        sigma_clipped_median_fast(&mut ch_vals[1], 2.5),
        sigma_clipped_median_fast(&mut ch_vals[2], 2.5),
    ];
    let sky_noise: f64 = if luma_vals.is_empty() {
        0.0
    } else {
        let med: f64 = f64::from(ImageMath::quantile_plane_fast(&luma_vals, &[0.5])[0]);
        for v in &mut luma_vals {
            *v = (f64::from(*v) - med).abs().min(max_f32) as f32;
        }
        f64::from(ImageMath::quantile_plane_fast(&luma_vals, &[0.5])[0]) * MAD_TO_SIGMA
    };
    (sky_rgb, sky_noise)
}

/// Measures unsaturated sky-subtracted RGB aperture flux for a single detected star.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Source RGBA pixels.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `f32` - Star centroid column.
/// - `f32` - Star centroid row.
/// - `f32` - Upper saturation ceiling per channel.
/// - `f64` - Minimum sky-subtracted luminance peak.
///
/// # Returns
///
/// - `Option<(f64, f64, f64)>` - Sky-subtracted `(flux_r, flux_g, flux_b)` or `None` if saturated/invalid.
fn measure_star_aperture(
    src_px: &[[f32; 4]],
    width: usize,
    height: usize,
    cx: f32,
    cy: f32,
    sat_limit: f32,
    min_peak: f64,
) -> Option<(f64, f64, f64)> {
    let ix: i32 = cx.floor() as i32;
    let iy: i32 = cy.floor() as i32;
    let ann_outer: i32 = 8;
    let ann_inner: i32 = 5;
    let ap_r: i32 = 4;
    if ix < ann_outer
        || iy < ann_outer
        || ix + ann_outer >= width as i32
        || iy + ann_outer >= height as i32
    {
        return None;
    }
    let mut ring: [Vec<f64>; 3] = [
        Vec::with_capacity(140),
        Vec::with_capacity(140),
        Vec::with_capacity(140),
    ];
    for dy in -ann_outer..=ann_outer {
        let row: usize = (iy + dy) as usize * width;
        for dx in -ann_outer..=ann_outer {
            let r2: i32 = dx * dx + dy * dy;
            if r2 >= ann_inner * ann_inner && r2 <= ann_outer * ann_outer {
                let p: [f32; 4] = src_px[row + (ix + dx) as usize];
                if p[3] <= 0.5 || !p[0].is_finite() || !p[1].is_finite() || !p[2].is_finite() {
                    return None;
                }
                ring[0].push(f64::from(p[0]));
                ring[1].push(f64::from(p[1]));
                ring[2].push(f64::from(p[2]));
            }
        }
    }
    if ring[0].len() < 16 {
        return None;
    }
    let local_sky: [f64; 3] = [
        combine::median(&mut ring[0]),
        combine::median(&mut ring[1]),
        combine::median(&mut ring[2]),
    ];
    let mut flux: [f64; 3] = [0.0; 3];
    let mut peak_luma: f64 = 0.0;
    for dy in -ap_r..=ap_r {
        let row: usize = (iy + dy) as usize * width;
        for dx in -ap_r..=ap_r {
            if dx * dx + dy * dy > ap_r * ap_r {
                continue;
            }
            let p: [f32; 4] = src_px[row + (ix + dx) as usize];
            if p[3] <= 0.5 || !p[0].is_finite() || !p[1].is_finite() || !p[2].is_finite() {
                return None;
            }
            if p[0].max(p[1]).max(p[2]) > sat_limit {
                return None;
            }
            let dr: f64 = f64::from(p[0]) - local_sky[0];
            let dg: f64 = f64::from(p[1]) - local_sky[1];
            let db: f64 = f64::from(p[2]) - local_sky[2];
            let dl: f64 = 0.2126 * dr + 0.7152 * dg + 0.0722 * db;
            peak_luma = peak_luma.max(dl);
            if dl > 0.0 {
                flux[0] += dr.max(0.0);
                flux[1] += dg.max(0.0);
                flux[2] += db.max(0.0);
            }
        }
    }
    if peak_luma < min_peak || flux[0] <= EPSILON || flux[1] <= EPSILON || flux[2] <= EPSILON {
        return None;
    }
    Some((flux[0], flux[1], flux[2]))
}

/// Fits robust starfield `(R/G, B/G)` color ratios with iterative sigma outlier rejection.
///
/// # Arguments
///
/// - `&[(f64, f64, f64)]` - Measured `(ln(R/G), ln(B/G), flux_g)` star tuples.
/// - `f64` - Outlier rejection threshold in robust sigmas.
///
/// # Returns
///
/// - `Result<(f64, f64), String>` - Robust linear `(obs_r_over_g, obs_b_over_g)` ratios.
fn robust_star_color_fit(
    samples: &[(f64, f64, f64)],
    outlier_sigma: f64,
) -> Result<(f64, f64), String> {
    let mut active: Vec<(f64, f64, f64)> = samples.to_vec();
    for _ in 0..3 {
        if active.len() < 3 {
            break;
        }
        let mut rgs: Vec<f64> = active.iter().map(|s: &(f64, f64, f64)| s.0).collect();
        let mut bgs: Vec<f64> = active.iter().map(|s: &(f64, f64, f64)| s.1).collect();
        let med_rg: f64 = combine::median(&mut rgs);
        let med_bg: f64 = combine::median(&mut bgs);
        let mut dists: Vec<f64> = active
            .iter()
            .map(|s: &(f64, f64, f64)| (s.0 - med_rg).hypot(s.1 - med_bg))
            .collect();
        let sig: f64 = (combine::median(&mut dists) * MAD_TO_SIGMA).max(0.025);
        let limit: f64 = outlier_sigma * sig;
        let kept: Vec<(f64, f64, f64)> = active
            .iter()
            .copied()
            .filter(|s: &(f64, f64, f64)| (s.0 - med_rg).hypot(s.1 - med_bg) <= limit)
            .collect();
        if kept.len() < 3 || kept.len() == active.len() {
            break;
        }
        active = kept;
    }
    if active.len() < 3 {
        return Err(String::from(FEW_STARS_ERROR));
    }
    let mut w_sum: f64 = 0.0;
    let mut rg_sum: f64 = 0.0;
    let mut bg_sum: f64 = 0.0;
    for &(ln_rg, ln_bg, flux_g) in &active {
        let w: f64 = flux_g.max(EPSILON).sqrt();
        rg_sum += w * ln_rg;
        bg_sum += w * ln_bg;
        w_sum += w;
    }
    Ok(((rg_sum / w_sum).exp(), (bg_sum / w_sum).exp()))
}

/// Computes linear Rec.709 `(R/G, B/G)` target white-reference ratios for a Kelvin temperature.
///
/// # Arguments
///
/// - `f64` - Effective blackbody temperature in Kelvin, in `2500..=15000`.
///
/// # Returns
///
/// - `(f64, f64)` - Linear Rec.709 `(R/G, B/G)` ratios normalized to unit green.
fn blackbody_rgb_ratios(kelvin: f64) -> (f64, f64) {
    let t: f64 = kelvin.clamp(2500.0, 15000.0);
    let x: f64 = if t <= 4000.0 {
        -0.266_123_9e9 / (t * t * t) - 0.234_358_9e6 / (t * t) + 0.877_695_6e3 / t + 0.179_910
    } else {
        -3.025_846_9e9 / (t * t * t) + 2.107_037_9e6 / (t * t) + 0.222_634_7e3 / t + 0.240_390
    };
    let y: f64 = if t <= 4000.0 {
        -0.954_947_6 * x * x * x - 1.374_185_93 * x * x + 2.091_370_15 * x - 0.167_488_67
    } else {
        3.081_758_0 * x * x * x - 5.873_386_7 * x * x + 3.751_129_97 * x - 0.370_014_83
    };
    let big_x: f64 = x / y;
    let big_y: f64 = 1.0;
    let big_z: f64 = (1.0 - x - y) / y;
    let r: f64 = (3.240_454_2 * big_x - 1.537_138_5 * big_y - 0.498_531_4 * big_z).max(EPSILON);
    let g: f64 = (-0.969_266_0 * big_x + 1.876_010_8 * big_y + 0.041_556_0 * big_z).max(EPSILON);
    let b: f64 = (0.055_643_4 * big_x - 0.204_025_9 * big_y + 1.057_225_2 * big_z).max(EPSILON);
    (r / g, b / g)
}
