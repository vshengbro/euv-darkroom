use super::*;

/// Builds a Master Bias, Master Dark or unit-normalized Master Flat frame.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Calibration input frames of matching dimensions.
/// - `MasterKind` - Calibration master type.
/// - `Combine` - Robust pixel combiner.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Master calibration image.
pub(crate) fn build_master(
    frames: &[&Rgba32FImage],
    kind: MasterKind,
    combine_mode: Combine,
) -> Result<Rgba32FImage, String> {
    if kind == MasterKind::Flat {
        return build_master_flat_calibrated(frames, None, None, combine_mode);
    }
    let _dims: (u32, u32) = registration::validate_frames(frames)?;
    let mut opts: StackOptions = StackOptions::default();
    opts.set_registration(Registration::None)
        .set_combine(combine_mode)
        .set_keep(1.0)
        .set_local(false);
    Ok(registration::stack_frames(frames, &opts, None, None)?.into_image())
}

/// Builds a bias/flat-dark calibrated unit-normalized Master Flat frame.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Raw flat calibration frames of matching dimensions.
/// - `Option<&Rgba32FImage>` - Optional Master Bias subtracted when no Master Flat-Dark is provided.
/// - `Option<&Rgba32FImage>` - Optional Master Flat-Dark subtracted from each flat before normalization.
/// - `Combine` - Robust pixel combiner.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Calibrated unit-normalized Master Flat image.
pub(crate) fn build_master_flat_calibrated(
    frames: &[&Rgba32FImage],
    master_bias: Option<&Rgba32FImage>,
    master_flat_dark: Option<&Rgba32FImage>,
    combine_mode: Combine,
) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = registration::validate_frames(frames)?;
    let subtrahend: Option<&Rgba32FImage> = master_flat_dark.or(master_bias);
    if let Some(cal) = subtrahend
        && cal.dimensions() != (width, height)
    {
        return Err(String::from(FLAT_CAL_DIM_ERROR));
    }
    let mut opts: StackOptions = StackOptions::default();
    opts.set_registration(Registration::None)
        .set_combine(combine_mode)
        .set_keep(1.0)
        .set_local(false);
    let count: usize = width as usize * height as usize;
    let cal_pixels: Option<&[[f32; 4]]> =
        subtrahend.map(|img: &Rgba32FImage| &img.as_raw().as_chunks::<4>().0[..count]);
    let normalized: Vec<Rgba32FImage> = frames
        .par_iter()
        .map(|frame: &&Rgba32FImage| {
            let mut copy: Rgba32FImage = (*frame).clone();
            if let Some(cal) = cal_pixels {
                let dst: &mut [[f32; 4]] = &mut copy.as_mut().as_chunks_mut::<4>().0[..count];
                for (px, sub) in dst.iter_mut().zip(cal.iter()) {
                    if px[3] > 0.0 {
                        px[0] = (px[0] - sub[0]).max(0.0);
                        px[1] = (px[1] - sub[1]).max(0.0);
                        px[2] = (px[2] - sub[2]).max(0.0);
                    }
                }
            }
            let medians: [f64; 3] = channel_medians(&copy);
            if medians.iter().any(|m: &f64| *m <= MIN_FLAT_MEDIAN) {
                return Err(String::from(FLAT_ZERO_ERROR));
            }
            let inv: [f32; 3] = [
                (1.0 / medians[0]) as f32,
                (1.0 / medians[1]) as f32,
                (1.0 / medians[2]) as f32,
            ];
            let pixels: &mut [[f32; 4]] = &mut copy.as_mut().as_chunks_mut::<4>().0[..count];
            for px in pixels {
                if px[3] > 0.0 {
                    px[0] *= inv[0];
                    px[1] *= inv[1];
                    px[2] *= inv[2];
                }
            }
            Ok(copy)
        })
        .collect::<Result<Vec<Rgba32FImage>, String>>()?;
    let refs: Vec<&Rgba32FImage> = normalized.iter().collect();
    let mut master: Rgba32FImage =
        registration::stack_frames(&refs, &opts, None, None)?.into_image();
    let final_medians: [f64; 3] = channel_medians(&master);
    let inv: [f32; 3] = [
        if final_medians[0] > MIN_FLAT_MEDIAN {
            (1.0 / final_medians[0]) as f32
        } else {
            1.0
        },
        if final_medians[1] > MIN_FLAT_MEDIAN {
            (1.0 / final_medians[1]) as f32
        } else {
            1.0
        },
        if final_medians[2] > MIN_FLAT_MEDIAN {
            (1.0 / final_medians[2]) as f32
        } else {
            1.0
        },
    ];
    let pixels: &mut [[f32; 4]] = &mut master.as_mut().as_chunks_mut::<4>().0[..count];
    pixels.par_iter_mut().for_each(|px: &mut [f32; 4]| {
        if px[3] > 0.0 {
            px[0] *= inv[0];
            px[1] *= inv[1];
            px[2] *= inv[2];
        }
    });
    Ok(master)
}

/// Measures detected stars' centroids, FWHM, HFR, eccentricity, flux and SNR.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear straight-alpha input image.
/// - `f32` - Detection threshold in sky noise standard deviations, in `2..=12`.
///
/// # Returns
///
/// - `Result<StarFieldReport, String>` - Aggregate and per-star quality diagnostics.
pub(crate) fn measure_stars(image: &Rgba32FImage, sigma: f32) -> Result<StarFieldReport, String> {
    if !sigma.is_finite() || !(2.0..=12.0).contains(&sigma) {
        return Err(String::from(STAR_SIGMA_ERROR));
    }
    let (width, height): (u32, u32) = image.dimensions();
    if width == 0 || height == 0 {
        return Err(String::from(STAR_IMAGE_ERROR));
    }
    let w: usize = width as usize;
    let h: usize = height as usize;
    let total: usize = w * h;
    let src: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..total];
    let strip: usize = (h / 16).clamp(8, 64);
    let chunk: usize = w * strip;
    let mut luma: Vec<f64> = vec![f64::NAN; total];
    luma.par_chunks_mut(chunk)
        .enumerate()
        .for_each(|(si, blk): (usize, &mut [f64])| {
            let start: usize = si * chunk;
            let src_blk: &[[f32; 4]] = &src[start..start + blk.len()];
            for i in 0..blk.len() {
                let p: [f32; 4] = src_blk[i];
                let rgb_ok: bool = p[0].is_finite() && p[1].is_finite() && p[2].is_finite();
                if p[3] > 0.0 && p[3].is_finite() && rgb_ok {
                    blk[i] = f64::from(p[0]) * 0.2126
                        + f64::from(p[1]) * 0.7152
                        + f64::from(p[2]) * 0.0722;
                }
            }
        });
    let (sky_bg, sky_noise): (f64, f64) = estimate_sky_stats(&luma);
    if w < 15 || h < 15 {
        return Ok(StarFieldReport {
            count: 0,
            median_fwhm: 0.0,
            median_hfr: 0.0,
            median_eccentricity: 0.0,
            sky_background: sky_bg as f32,
            sky_noise: sky_noise as f32,
            stars: Vec::new(),
        });
    }
    let threshold: f64 = (f64::from(sigma) * sky_noise).max(1.0e-5);
    let y_start: usize = 7;
    let y_end: usize = h - 7;
    let scan_rows: usize = y_end - y_start;
    let row_strip: usize = (scan_rows / 16).clamp(8, 64);
    let strip_count: usize = scan_rows.div_ceil(row_strip);
    let mut stars: Vec<StarMetric> = (0..strip_count)
        .into_par_iter()
        .map(|si: usize| {
            let mut found: Vec<StarMetric> = Vec::new();
            let r0: usize = y_start + si * row_strip;
            let r1: usize = (r0 + row_strip).min(y_end);
            for y in r0..r1 {
                let row: usize = y * w;
                for x in 7..(w - 7) {
                    let c: usize = row + x;
                    let v: f64 = luma[c];
                    let horiz_fail: bool = !v.is_finite() || v <= luma[c - 1] || v < luma[c + 1];
                    if horiz_fail {
                        continue;
                    }
                    let vert_fail: bool = v <= luma[c - w] || v < luma[c + w];
                    if vert_fail {
                        continue;
                    }
                    if let Some(metric) = inspect_star(&luma, w, x, y, threshold, sky_noise) {
                        found.push(metric);
                    }
                }
            }
            found
        })
        .reduce(
            Vec::new,
            |mut acc: Vec<StarMetric>, mut part: Vec<StarMetric>| {
                acc.append(&mut part);
                acc
            },
        );
    stars.sort_by(|a: &StarMetric, b: &StarMetric| {
        b.get_flux()
            .total_cmp(&a.get_flux())
            .then_with(|| a.get_y().total_cmp(&b.get_y()))
            .then_with(|| a.get_x().total_cmp(&b.get_x()))
    });
    stars.truncate(MAX_REPORTED_STARS);
    let count: usize = stars.len();
    let (median_fwhm, median_hfr, median_ecc): (f32, f32, f32) = if count == 0 {
        (0.0, 0.0, 0.0)
    } else {
        let mut fwhms: Vec<f64> = stars
            .iter()
            .map(|s: &StarMetric| f64::from(s.get_fwhm()))
            .collect();
        let mut hfrs: Vec<f64> = stars
            .iter()
            .map(|s: &StarMetric| f64::from(s.get_hfr()))
            .collect();
        let mut eccs: Vec<f64> = stars
            .iter()
            .map(|s: &StarMetric| f64::from(s.get_eccentricity()))
            .collect();
        (
            combine::median(&mut fwhms) as f32,
            combine::median(&mut hfrs) as f32,
            combine::median(&mut eccs) as f32,
        )
    };
    Ok(StarFieldReport {
        count,
        median_fwhm,
        median_hfr,
        median_eccentricity: median_ecc,
        sky_background: sky_bg as f32,
        sky_noise: sky_noise as f32,
        stars,
    })
}

/// Estimates stratified per-channel medians for flat normalization.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear source frame.
///
/// # Returns
///
/// - `[f64; 3]` - Per-channel medians.
fn channel_medians(image: &Rgba32FImage) -> [f64; 3] {
    let total: usize = image.width() as usize * image.height() as usize;
    let pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..total];
    let step: usize = (total / SAMPLE_CAP).max(1);
    let mut vals: [Vec<f64>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut idx: usize = 0;
    while idx < total {
        let p: [f32; 4] = pixels[idx];
        if p[3] > 0.5 && p[0].is_finite() && p[1].is_finite() && p[2].is_finite() {
            vals[0].push(f64::from(p[0]));
            vals[1].push(f64::from(p[1]));
            vals[2].push(f64::from(p[2]));
        }
        idx += step;
    }
    let mut out: [f64; 3] = [0.0; 3];
    for ch in 0..3 {
        if !vals[ch].is_empty() {
            out[ch] = combine::median(&mut vals[ch]);
        }
    }
    out
}

/// Estimates global sky median and MAD noise standard deviation from a luminance plane.
///
/// # Arguments
///
/// - `&[f64]` - Luminance plane with NaN for transparent pixels.
///
/// # Returns
///
/// - `(f64, f64)` - Sky background median and robust noise sigma.
fn estimate_sky_stats(luma: &[f64]) -> (f64, f64) {
    let total: usize = luma.len();
    let step: usize = (total / SAMPLE_CAP).max(1);
    let mut samples: Vec<f32> = Vec::with_capacity(SAMPLE_CAP);
    let mut i: usize = 0;
    let max_f32: f64 = f64::from(f32::MAX);
    while i < total {
        let v: f64 = luma[i];
        if v.is_finite() {
            samples.push(v.clamp(-max_f32, max_f32) as f32);
        }
        i += step;
    }
    if samples.is_empty() {
        return (0.0, 0.0);
    }
    let bg: f64 = f64::from(ImageMath::quantile_plane_fast(&samples, &[0.5])[0]);
    for v in &mut samples {
        *v = (f64::from(*v) - bg).abs().min(max_f32) as f32;
    }
    let noise: f64 = f64::from(ImageMath::quantile_plane_fast(&samples, &[0.5])[0]) * MAD_TO_SIGMA;
    (bg, noise)
}

/// Tests a pixel as a local stellar maximum and computes its optical quality metrics.
///
/// # Arguments
///
/// - `&[f64]` - Luminance plane.
/// - `usize` - Image width.
/// - `usize` - Candidate column.
/// - `usize` - Candidate row.
/// - `f64` - Minimum peak contrast above local sky.
/// - `f64` - Global sky noise standard deviation.
///
/// # Returns
///
/// - `Option<StarMetric>` - Measured star metrics when the candidate is a valid point source.
fn inspect_star(
    luma: &[f64],
    width: usize,
    x: usize,
    y: usize,
    threshold: f64,
    sky_noise: f64,
) -> Option<StarMetric> {
    let center_idx: usize = y * width + x;
    let value: f64 = luma[center_idx];
    if !value.is_finite() {
        return None;
    }
    let left: f64 = luma[center_idx - 1];
    let right: f64 = luma[center_idx + 1];
    let up: f64 = luma[center_idx - width];
    let down: f64 = luma[center_idx + width];
    let fail_h: bool = value <= left || value < right;
    let fail_v: bool = value <= up || value < down;
    if fail_h || fail_v {
        return None;
    }
    for oy in -2_i32..=2 {
        let row_base: usize = ((y as i32 + oy) as usize) * width;
        for ox in -2_i32..=2 {
            if ox == 0 && oy == 0 {
                continue;
            }
            let idx: usize = row_base + ((x as i32 + ox) as usize);
            let other: f64 = luma[idx];
            if !other.is_finite() {
                return None;
            }
            let earlier_tie: bool = other == value && idx < center_idx;
            if other > value || earlier_tie {
                return None;
            }
        }
    }
    let mut ring: [f64; 64] = [0.0; 64];
    let mut ring_len: usize = 0;
    for dy in -7_i32..=7 {
        let dy2: i32 = dy * dy;
        let row_base: usize = ((y as i32 + dy) as usize) * width;
        for dx in -7_i32..=7 {
            let r2: i32 = dx * dx + dy2;
            if (36..=49).contains(&r2) {
                let sample: f64 = luma[row_base + ((x as i32 + dx) as usize)];
                if !sample.is_finite() {
                    return None;
                }
                ring[ring_len] = sample;
                ring_len += 1;
            }
        }
    }
    let local_sky: f64 = combine::median(&mut ring[..ring_len]);
    let peak: f64 = value - local_sky;
    if peak <= threshold {
        return None;
    }
    let mut neighbor_excess: f64 = 0.0;
    for oy in -1_i32..=1 {
        for ox in -1_i32..=1 {
            if ox == 0 && oy == 0 {
                continue;
            }
            let sample: f64 = luma[((y as i32 + oy) as usize) * width + ((x as i32 + ox) as usize)];
            neighbor_excess += (sample - local_sky).max(0.0);
        }
    }
    if neighbor_excess <= peak * 0.2 {
        return None;
    }
    let mut flux: f64 = 0.0;
    let mut mx: f64 = 0.0;
    let mut my: f64 = 0.0;
    for dy in -5_i32..=5 {
        for dx in -5_i32..=5 {
            if dx * dx + dy * dy > 25 {
                continue;
            }
            let sample: f64 = luma[((y as i32 + dy) as usize) * width + ((x as i32 + dx) as usize)];
            let w: f64 = (sample - local_sky).max(0.0);
            flux += w;
            mx += w * (x as f64 + f64::from(dx) + 0.5);
            my += w * (y as f64 + f64::from(dy) + 0.5);
        }
    }
    if flux <= 1.0e-12 {
        return None;
    }
    let cx: f64 = mx / flux;
    let cy: f64 = my / flux;
    let mut xx: f64 = 0.0;
    let mut yy: f64 = 0.0;
    let mut xy: f64 = 0.0;
    let mut wr: f64 = 0.0;
    for dy in -5_i32..=5 {
        for dx in -5_i32..=5 {
            if dx * dx + dy * dy > 25 {
                continue;
            }
            let sample: f64 = luma[((y as i32 + dy) as usize) * width + ((x as i32 + dx) as usize)];
            let w: f64 = (sample - local_sky).max(0.0);
            let rx: f64 = x as f64 + f64::from(dx) + 0.5 - cx;
            let ry: f64 = y as f64 + f64::from(dy) + 0.5 - cy;
            xx += w * rx * rx;
            yy += w * ry * ry;
            xy += w * rx * ry;
            wr += w * rx.hypot(ry);
        }
    }
    let vx: f64 = xx / flux;
    let vy: f64 = yy / flux;
    let vxy: f64 = xy / flux;
    let trace: f64 = vx + vy;
    let disc: f64 = ((vx - vy) * (vx - vy) + 4.0 * vxy * vxy).max(0.0).sqrt();
    let lam1: f64 = (trace + disc) * 0.5;
    let lam2: f64 = ((trace - disc) * 0.5).max(0.0);
    let fwhm: f64 = FWHM_FACTOR * ((lam1 + lam2) * 0.5).max(0.0).sqrt();
    let hfr: f64 = wr / flux;
    let eccentricity: f64 = if lam1 > 1.0e-12 {
        (1.0 - (lam2 / lam1).clamp(0.0, 1.0)).sqrt()
    } else {
        0.0
    };
    let snr: f64 = if sky_noise > 1.0e-9 {
        peak / sky_noise
    } else {
        peak * 1.0e6
    };
    Some(StarMetric {
        x: cx as f32,
        y: cy as f32,
        flux: flux as f32,
        peak: peak as f32,
        fwhm: fwhm as f32,
        hfr: hfr as f32,
        eccentricity: eccentricity as f32,
        snr: snr as f32,
    })
}
