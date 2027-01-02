use super::*;

/// Estimates an empirical elliptical Moffat PSF from isolated field stars.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear straight-alpha input starfield image.
/// - `f32` - Star detection threshold in sky noise sigmas, in `2.0..=12.0`.
///
/// # Returns
///
/// - `Result<MoffatPsf, String>` - Fitted elliptical Moffat parameters and unit-sum 2D kernel.
pub(crate) fn estimate_moffat_psf(image: &Rgba32FImage, sigma: f32) -> Result<MoffatPsf, String> {
    if !sigma.is_finite() || !(2.0..=12.0).contains(&sigma) {
        return Err(String::from(PSF_SIGMA_ERROR));
    }
    let (width, height): (u32, u32) = image.dimensions();
    if width < 15 || height < 15 {
        return Err(String::from(PSF_SMALL_ERROR));
    }
    let report: StarFieldReport = masters::measure_stars(image, sigma)?;
    let detected: &[StarMetric] = report.get_stars();
    if detected.is_empty() {
        return Err(String::from(PSF_NO_STARS_ERROR));
    }
    let w: usize = width as usize;
    let h: usize = height as usize;
    let count: usize = w * h;
    let src: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..count];
    let luma: Vec<f64> = src
        .par_iter()
        .map(|p: &[f32; 4]| {
            if p[3] > 0.0 && p[0].is_finite() && p[1].is_finite() && p[2].is_finite() {
                (f64::from(p[0]) * 0.2126 + f64::from(p[1]) * 0.7152 + f64::from(p[2]) * 0.0722)
                    .max(0.0)
            } else {
                f64::NAN
            }
        })
        .collect();
    let margin: f32 = STAMP_RAD as f32 + 2.0;
    let max_x: f32 = width as f32 - margin;
    let max_y: f32 = height as f32 - margin;
    let mut in_bounds: Vec<&StarMetric> = Vec::new();
    for star in detected {
        let sx: f32 = star.get_x();
        let sy: f32 = star.get_y();
        let valid_x: bool = sx >= margin && sx <= max_x;
        let valid_y: bool = sy >= margin && sy <= max_y;
        if valid_x && valid_y {
            in_bounds.push(star);
        }
    }
    if in_bounds.is_empty() {
        return Err(String::from(PSF_NO_STARS_ERROR));
    }
    let mut selected: Vec<&StarMetric> = Vec::with_capacity(MAX_PSF_STARS);
    for &cand in &in_bounds {
        let too_close: bool = selected.iter().any(|other: &&StarMetric| {
            (cand.get_x() - other.get_x()).hypot(cand.get_y() - other.get_y()) < ISOLATION_DIST
        });
        if !too_close {
            selected.push(cand);
            if selected.len() >= MAX_PSF_STARS {
                break;
            }
        }
    }
    if selected.is_empty() {
        selected.extend(in_bounds.into_iter().take(MAX_PSF_STARS));
    }
    let mut stamps: Vec<[f64; STAMP_LEN]> = Vec::with_capacity(selected.len());
    for star in &selected {
        if let Some(stamp) = extract_star_stamp(&luma, (w, h), star.get_x(), star.get_y()) {
            stamps.push(stamp);
        }
    }
    if stamps.is_empty() {
        return Err(String::from(PSF_NO_STARS_ERROR));
    }
    let stars_used: usize = stamps.len();
    let mut emp: [f64; STAMP_LEN] = [0.0; STAMP_LEN];
    let mut scratch: Vec<f64> = Vec::with_capacity(stars_used);
    for i in 0..STAMP_LEN {
        scratch.clear();
        for s in &stamps {
            scratch.push(s[i]);
        }
        emp[i] = combine::median(&mut scratch);
    }
    let (axis_ratio, position_angle): (f64, f64) = estimate_ellipse(&emp);
    let (alpha, beta): (f64, f64) = fit_moffat_params(&emp, axis_ratio, position_angle);
    let fwhm: f64 = 2.0 * alpha * (2.0_f64.powf(1.0 / beta) - 1.0).sqrt();
    let rad: usize = (fwhm * 2.2).ceil().clamp(3.0, 9.0) as usize;
    let kernel_size: usize = rad * 2 + 1;
    let kernel: Vec<f32> = build_moffat_kernel(
        kernel_size,
        alpha as f32,
        beta as f32,
        axis_ratio as f32,
        position_angle as f32,
    );
    Ok(MoffatPsf {
        alpha: alpha as f32,
        beta: beta as f32,
        fwhm: fwhm as f32,
        axis_ratio: axis_ratio as f32,
        position_angle: position_angle as f32,
        stars_used,
        kernel_size,
        kernel,
    })
}

/// Sharpens optical blur via TV or wavelet-regularized Richardson-Lucy deconvolution with deringing.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear straight-alpha input image.
/// - `&DeconvolveRegularizedOptions` - PSF, regularization penalty, iterations and deringing settings.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Regularized deconvolved image or validation error.
pub(crate) fn deconvolve_rl_regularized(
    image: &Rgba32FImage,
    options: &DeconvolveRegularizedOptions,
) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = image.dimensions();
    if width == 0 || height == 0 {
        return Err(String::from(PSF_EMPTY_ERROR));
    }
    let sigma: f32 = options.get_psf_sigma();
    if !sigma.is_finite() || !(0.4..=6.0).contains(&sigma) {
        return Err(String::from(DECONV_SIGMA_ERROR));
    }
    let iterations: u32 = options.get_iterations();
    if !(1..=50).contains(&iterations) {
        return Err(String::from(DECONV_ITERS_ERROR));
    }
    let reg_weight: f32 = options.get_regularization_weight();
    if !reg_weight.is_finite() || !(0.0..=1.0).contains(&reg_weight) {
        return Err(String::from(DECONV_REG_ERROR));
    }
    let dering_dark: f32 = options.get_deringing_dark();
    let dering_bright: f32 = options.get_deringing_bright();
    let dark_bad: bool = !dering_dark.is_finite() || !(0.0..=1.0).contains(&dering_dark);
    let bright_bad: bool = !dering_bright.is_finite() || !(0.0..=1.0).contains(&dering_bright);
    if dark_bad || bright_bad {
        return Err(String::from(DECONV_DERING_ERROR));
    }
    let (kernel, ksize): (Vec<f32>, usize) = resolve_kernel(image, options)?;
    let sep_psf: Option<SepPsf> = decompose_separable_psf(&kernel, ksize);
    let mut kernel_t: Vec<f32> = if sep_psf.is_some() {
        Vec::new()
    } else {
        vec![0.0; ksize * ksize]
    };
    if sep_psf.is_none() {
        for ky in 0..ksize {
            for kx in 0..ksize {
                kernel_t[(ksize - 1 - ky) * ksize + (ksize - 1 - kx)] = kernel[ky * ksize + kx];
            }
        }
    }
    let w: usize = width as usize;
    let h: usize = height as usize;
    let count: usize = w * h;
    let src_pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..count];
    let mut output: Rgba32FImage = Rgba32FImage::new(width, height);
    let dst_pixels: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count];
    let strip: usize = (h / 16).clamp(8, 64);
    let chunk: usize = w * strip;
    if options.get_luma_only() {
        let mut obs: Vec<f32> = vec![0.0; count];
        obs.par_chunks_mut(chunk)
            .enumerate()
            .for_each(|(si, blk): (usize, &mut [f32])| {
                let start: usize = si * chunk;
                let s_blk: &[[f32; 4]] = &src_pixels[start..start + blk.len()];
                for i in 0..blk.len() {
                    let p: [f32; 4] = s_blk[i];
                    let rgb_ok: bool = p[0].is_finite() && p[1].is_finite() && p[2].is_finite();
                    if p[3] > 0.0 && p[3].is_finite() && rgb_ok {
                        blk[i] = (p[0].max(0.0) * 0.2126
                            + p[1].max(0.0) * 0.7152
                            + p[2].max(0.0) * 0.0722)
                            .max(0.0);
                    }
                }
            });
        let est: Vec<f32> = run_regularized_rl_plane(
            &obs,
            (w, h),
            (&kernel, &kernel_t, ksize),
            sep_psf.as_ref(),
            options,
        );
        dst_pixels.par_chunks_mut(chunk).enumerate().for_each(
            |(ci, dst_chunk): (usize, &mut [[f32; 4]])| {
                let start: usize = ci * chunk;
                let len: usize = dst_chunk.len();
                let src_slice: &[[f32; 4]] = &src_pixels[start..start + len];
                let obs_slice: &[f32] = &obs[start..start + len];
                let est_slice: &[f32] = &est[start..start + len];
                for i in 0..len {
                    let src: [f32; 4] = src_slice[i];
                    let finite_src: bool = src[0].is_finite()
                        && src[1].is_finite()
                        && src[2].is_finite()
                        && src[3].is_finite();
                    if !finite_src {
                        dst_chunk[i] = [0.0; 4];
                        continue;
                    }
                    let orig_y: f32 = obs_slice[i];
                    if src[3] <= 0.0 || orig_y <= FLOOR_EPSILON {
                        dst_chunk[i] = src;
                        continue;
                    }
                    let new_y: f32 = est_slice[i].max(0.0);
                    let linear_ratio: f32 = (new_y / orig_y).clamp(0.0, 16.0);
                    let r0: f32 = src[0].max(0.0);
                    let g0: f32 = src[1].max(0.0);
                    let b0: f32 = src[2].max(0.0);
                    let max_c: f32 = r0.max(g0).max(b0);
                    let min_c: f32 = r0.min(g0).min(b0);
                    if (linear_ratio - 1.0).abs() <= 1.0e-5 {
                        dst_chunk[i] = [r0, g0, b0, src[3]];
                        continue;
                    }
                    if max_c - min_c <= max_c * 1.0e-5 {
                        dst_chunk[i] = [
                            r0 * linear_ratio,
                            g0 * linear_ratio,
                            b0 * linear_ratio,
                            src[3],
                        ];
                        continue;
                    }
                    let lab: [f32; 3] = ColorMath::linear_to_oklab([r0, g0, b0]);
                    let ratio: f32 = linear_ratio.cbrt();
                    let chroma_scale: f32 = ratio.min(1.0);
                    let rgb: [f32; 3] = ColorMath::oklab_to_linear([
                        (lab[0] * ratio).max(0.0),
                        lab[1] * chroma_scale,
                        lab[2] * chroma_scale,
                    ]);
                    dst_chunk[i] = [rgb[0].max(0.0), rgb[1].max(0.0), rgb[2].max(0.0), src[3]];
                }
            },
        );
    } else {
        let channels: Vec<Vec<f32>> = (0..3_usize)
            .into_par_iter()
            .map(|ch: usize| {
                let obs: Vec<f32> = src_pixels
                    .iter()
                    .map(|p: &[f32; 4]| {
                        if p[3] > 0.0 && p[ch].is_finite() {
                            p[ch].max(0.0)
                        } else {
                            0.0
                        }
                    })
                    .collect();
                run_regularized_rl_plane(
                    &obs,
                    (w, h),
                    (&kernel, &kernel_t, ksize),
                    sep_psf.as_ref(),
                    options,
                )
            })
            .collect();
        dst_pixels.par_chunks_mut(chunk).enumerate().for_each(
            |(ci, dst_chunk): (usize, &mut [[f32; 4]])| {
                let start: usize = ci * chunk;
                let len: usize = dst_chunk.len();
                let src_slice: &[[f32; 4]] = &src_pixels[start..start + len];
                let r_slice: &[f32] = &channels[0][start..start + len];
                let g_slice: &[f32] = &channels[1][start..start + len];
                let b_slice: &[f32] = &channels[2][start..start + len];
                for i in 0..len {
                    let src: [f32; 4] = src_slice[i];
                    let rgb_bad: bool =
                        !(src[0].is_finite() && src[1].is_finite() && src[2].is_finite());
                    if !src[3].is_finite() {
                        dst_chunk[i] = [0.0; 4];
                    } else if src[3] > 0.0 {
                        dst_chunk[i] = [
                            r_slice[i].max(0.0),
                            g_slice[i].max(0.0),
                            b_slice[i].max(0.0),
                            src[3],
                        ];
                    } else if rgb_bad {
                        dst_chunk[i] = [0.0, 0.0, 0.0, src[3]];
                    } else {
                        dst_chunk[i] = src;
                    }
                }
            },
        );
    }
    Ok(output)
}

/// Deconvolves optical blur in O(N log N) time using frequency-domain FFT Wiener filtering.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear straight-alpha input image.
/// - `&WienerDeconvolveOptions` - PSF kernel, regularization ratio, chroma and clamping settings.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Wiener-deconvolved image or validation error.
pub(crate) fn deconvolve_wiener_psf(
    image: &Rgba32FImage,
    options: &WienerDeconvolveOptions,
) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = image.dimensions();
    if width == 0 || height == 0 {
        return Err(String::from(PSF_EMPTY_ERROR));
    }
    let sigma: f32 = options.get_psf_sigma();
    if !sigma.is_finite() || !(0.4..=12.0).contains(&sigma) {
        return Err(String::from(WIENER_SIGMA_ERROR));
    }
    let nsr: f32 = options.get_noise_to_signal();
    if !nsr.is_finite() || !(0.0..=10.0).contains(&nsr) {
        return Err(String::from(WIENER_NSR_ERROR));
    }
    let (kernel, ksize): (Vec<f32>, usize) =
        resolve_psf_kernel(image, options.try_get_psf().as_ref(), sigma)?;
    let w: usize = width as usize;
    let h: usize = height as usize;
    let count: usize = w * h;
    let src_pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..count];
    let mut output: Rgba32FImage = Rgba32FImage::new(width, height);
    let dst_pixels: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count];
    let strip: usize = (h / 16).clamp(8, 64);
    let chunk: usize = w * strip;
    let clamp_non_neg: bool = options.get_clamp_non_negative();
    let max_f32: f64 = f64::from(f32::MAX);
    if options.get_luma_only() {
        let mut obs: Vec<f32> = vec![0.0; count];
        obs.par_chunks_mut(chunk)
            .enumerate()
            .for_each(|(si, blk): (usize, &mut [f32])| {
                let start: usize = si * chunk;
                let s_blk: &[[f32; 4]] = &src_pixels[start..start + blk.len()];
                for i in 0..blk.len() {
                    let p: [f32; 4] = s_blk[i];
                    let rgb_ok: bool = p[0].is_finite() && p[1].is_finite() && p[2].is_finite();
                    if p[3] > 0.0 && p[3].is_finite() && rgb_ok {
                        let y: f64 = (f64::from(p[0]).max(0.0) * 0.2126
                            + f64::from(p[1]).max(0.0) * 0.7152
                            + f64::from(p[2]).max(0.0) * 0.0722)
                            .clamp(0.0, max_f32);
                        blk[i] = y as f32;
                    }
                }
            });
        let est: Vec<f32> =
            wiener_deconvolve_plane_safe(&obs, (w, h), &kernel, ksize, nsr, clamp_non_neg)?;
        dst_pixels.par_chunks_mut(chunk).enumerate().for_each(
            |(ci, dst_chunk): (usize, &mut [[f32; 4]])| {
                let start: usize = ci * chunk;
                let len: usize = dst_chunk.len();
                let src_slice: &[[f32; 4]] = &src_pixels[start..start + len];
                let obs_slice: &[f32] = &obs[start..start + len];
                let est_slice: &[f32] = &est[start..start + len];
                for i in 0..len {
                    let src: [f32; 4] = src_slice[i];
                    let finite_src: bool = src[0].is_finite()
                        && src[1].is_finite()
                        && src[2].is_finite()
                        && src[3].is_finite();
                    if !finite_src {
                        dst_chunk[i] = [0.0; 4];
                        continue;
                    }
                    let orig_y: f64 = f64::from(obs_slice[i]);
                    if src[3] <= 0.0 || orig_y <= f64::from(FLOOR_EPSILON) {
                        dst_chunk[i] = src;
                        continue;
                    }
                    let new_y: f64 = if clamp_non_neg {
                        f64::from(est_slice[i]).max(0.0)
                    } else {
                        f64::from(est_slice[i])
                    };
                    let linear_ratio: f64 = (new_y / orig_y).clamp(0.0, 16.0);
                    let r0: f64 = f64::from(src[0]).max(0.0);
                    let g0: f64 = f64::from(src[1]).max(0.0);
                    let b0: f64 = f64::from(src[2]).max(0.0);
                    let max_c: f64 = r0.max(g0).max(b0);
                    let min_c: f64 = r0.min(g0).min(b0);
                    if (linear_ratio - 1.0).abs() <= 1.0e-5 {
                        dst_chunk[i] = [r0 as f32, g0 as f32, b0 as f32, src[3]];
                        continue;
                    }
                    if max_c > 1.0e6 || max_c - min_c <= max_c * 1.0e-5 {
                        dst_chunk[i] = [
                            (r0 * linear_ratio).clamp(0.0, max_f32) as f32,
                            (g0 * linear_ratio).clamp(0.0, max_f32) as f32,
                            (b0 * linear_ratio).clamp(0.0, max_f32) as f32,
                            src[3],
                        ];
                        continue;
                    }
                    let lab: [f32; 3] =
                        ColorMath::linear_to_oklab([r0 as f32, g0 as f32, b0 as f32]);
                    let ratio_f32: f32 = linear_ratio.cbrt() as f32;
                    let chroma_scale: f32 = ratio_f32.min(1.0);
                    let rgb: [f32; 3] = ColorMath::oklab_to_linear([
                        (lab[0] * ratio_f32).max(0.0),
                        lab[1] * chroma_scale,
                        lab[2] * chroma_scale,
                    ]);
                    dst_chunk[i] = [
                        rgb[0].clamp(0.0, f32::MAX),
                        rgb[1].clamp(0.0, f32::MAX),
                        rgb[2].clamp(0.0, f32::MAX),
                        src[3],
                    ];
                }
            },
        );
    } else {
        let mut channels: Vec<Vec<f32>> = Vec::with_capacity(3);
        let results: Vec<Result<Vec<f32>, String>> = (0..3_usize)
            .into_par_iter()
            .map(|ch: usize| {
                let obs: Vec<f32> = src_pixels
                    .iter()
                    .map(|p: &[f32; 4]| {
                        if p[3] > 0.0 && p[3].is_finite() && p[ch].is_finite() {
                            p[ch]
                        } else {
                            0.0
                        }
                    })
                    .collect();
                wiener_deconvolve_plane_safe(&obs, (w, h), &kernel, ksize, nsr, clamp_non_neg)
            })
            .collect();
        for res in results {
            channels.push(res?);
        }
        dst_pixels.par_chunks_mut(chunk).enumerate().for_each(
            |(ci, dst_chunk): (usize, &mut [[f32; 4]])| {
                let start: usize = ci * chunk;
                let len: usize = dst_chunk.len();
                let src_slice: &[[f32; 4]] = &src_pixels[start..start + len];
                let r_slice: &[f32] = &channels[0][start..start + len];
                let g_slice: &[f32] = &channels[1][start..start + len];
                let b_slice: &[f32] = &channels[2][start..start + len];
                for i in 0..len {
                    let src: [f32; 4] = src_slice[i];
                    let rgb_bad: bool =
                        !(src[0].is_finite() && src[1].is_finite() && src[2].is_finite());
                    if !src[3].is_finite() {
                        dst_chunk[i] = [0.0; 4];
                    } else if src[3] > 0.0 {
                        dst_chunk[i] = [r_slice[i], g_slice[i], b_slice[i], src[3]];
                    } else if rgb_bad {
                        dst_chunk[i] = [0.0, 0.0, 0.0, src[3]];
                    } else {
                        dst_chunk[i] = src;
                    }
                }
            },
        );
    }
    Ok(output)
}

/// Resolves the active 2D unit-sum PSF kernel from options, auto-estimation or Gaussian fallback.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Input image for automatic PSF estimation when needed.
/// - `&DeconvolveRegularizedOptions` - Regularized deconvolution configuration.
///
/// # Returns
///
/// - `Result<(Vec<f32>, usize), String>` - Normalized 2D kernel and odd side length.
fn resolve_kernel(
    image: &Rgba32FImage,
    options: &DeconvolveRegularizedOptions,
) -> Result<(Vec<f32>, usize), String> {
    resolve_psf_kernel(
        image,
        options.try_get_psf().as_ref(),
        options.get_psf_sigma(),
    )
}

/// Resolves and normalizes a 2D PSF kernel from an optional [`MoffatPsf`], auto-fit or Gaussian sigma.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Input image for automatic Moffat PSF estimation when `custom` is `None`.
/// - `Option<&MoffatPsf>` - Optional caller-provided empirical PSF.
/// - `f32` - Fallback Gaussian PSF sigma in pixels.
///
/// # Returns
///
/// - `Result<(Vec<f32>, usize), String>` - Unit-sum 2D kernel and odd side length.
fn resolve_psf_kernel(
    image: &Rgba32FImage,
    custom: Option<&MoffatPsf>,
    psf_sigma: f32,
) -> Result<(Vec<f32>, usize), String> {
    if let Some(psf) = custom {
        let ksize: usize = psf.get_kernel_size();
        let raw: &[f32] = psf.get_kernel();
        let size_bad: bool = ksize < 3 || ksize.is_multiple_of(2) || raw.len() != ksize * ksize;
        if size_bad {
            return Err(String::from(DECONV_KERNEL_ERROR));
        }
        let mut sum: f64 = 0.0;
        for &v in raw {
            if !v.is_finite() || v < 0.0 {
                return Err(String::from(DECONV_KERNEL_ERROR));
            }
            sum += f64::from(v);
        }
        if sum <= 1.0e-12 {
            return Err(String::from(DECONV_KERNEL_ERROR));
        }
        let inv: f64 = 1.0 / sum;
        let normalized: Vec<f32> = raw
            .iter()
            .map(|&v: &f32| (f64::from(v) * inv) as f32)
            .collect();
        return Ok((normalized, ksize));
    }
    if let Ok(auto_psf) = estimate_moffat_psf(image, 4.0) {
        let ksize: usize = auto_psf.get_kernel_size();
        return Ok((auto_psf.get_kernel().to_vec(), ksize));
    }
    let half: Vec<f32> = deconvolution::gaussian_half_kernel(psf_sigma);
    let rad: usize = half.len().saturating_sub(1);
    let ksize: usize = rad * 2 + 1;
    let mut k1d: Vec<f32> = vec![0.0; ksize];
    k1d[rad] = half[0];
    for i in 1..=rad {
        k1d[rad - i] = half[i];
        k1d[rad + i] = half[i];
    }
    let mut k2d: Vec<f32> = vec![0.0; ksize * ksize];
    let mut sum: f64 = 0.0;
    for ky in 0..ksize {
        for kx in 0..ksize {
            let v: f32 = k1d[ky] * k1d[kx];
            k2d[ky * ksize + kx] = v;
            sum += f64::from(v);
        }
    }
    let inv: f64 = 1.0 / sum.max(1.0e-12);
    for v in &mut k2d {
        *v = (f64::from(*v) * inv) as f32;
    }
    Ok((k2d, ksize))
}

/// Executes HDR-safe FFT Wiener deconvolution on one scalar plane via `ImageMath::fft_wiener_deconvolve_2d`.
///
/// # Arguments
///
/// - `&[f32]` - Observed blurred scalar plane.
/// - `(usize, usize)` - Plane `(width, height)`.
/// - `&[f32]` - Unit-sum 2D PSF kernel.
/// - `usize` - Odd PSF side length.
/// - `f32` - Noise-to-signal regularization ratio.
/// - `bool` - Clamp negative undershoot to zero when `true`.
///
/// # Returns
///
/// - `Result<Vec<f32>, String>` - Finite deconvolved scalar plane or error.
fn wiener_deconvolve_plane_safe(
    obs: &[f32],
    dims: (usize, usize),
    kernel: &[f32],
    ksize: usize,
    nsr: f32,
    clamp_non_neg: bool,
) -> Result<Vec<f32>, String> {
    let (w, h): (usize, usize) = dims;
    let peak: f64 = obs.iter().copied().fold(0.0_f64, |acc: f64, v: f32| {
        if v.is_finite() {
            acc.max(f64::from(v).abs())
        } else {
            acc
        }
    });
    let max_f32: f64 = f64::from(f32::MAX);
    let mut out: Vec<f32> = if peak > FFT_HDR_SCALE_THRESHOLD {
        let inv_peak: f64 = 1.0 / peak;
        let scaled: Vec<f32> = obs
            .iter()
            .map(|&v: &f32| {
                if v.is_finite() {
                    (f64::from(v) * inv_peak) as f32
                } else {
                    0.0
                }
            })
            .collect();
        let mut res: Vec<f32> =
            ImageMath::fft_wiener_deconvolve_2d(&scaled, w, h, kernel, ksize, ksize, nsr)?;
        for v in &mut res {
            let unscaled: f64 = if v.is_finite() {
                f64::from(*v) * peak
            } else {
                0.0
            };
            let lo: f64 = if clamp_non_neg { 0.0 } else { -max_f32 };
            *v = unscaled.clamp(lo, max_f32) as f32;
        }
        res
    } else {
        let mut res: Vec<f32> =
            ImageMath::fft_wiener_deconvolve_2d(obs, w, h, kernel, ksize, ksize, nsr)?;
        for v in &mut res {
            if !v.is_finite() || (clamp_non_neg && *v < 0.0) {
                *v = 0.0;
            }
        }
        res
    };
    if out.len() != w * h {
        out.resize(w * h, 0.0);
    }
    Ok(out)
}

/// Executes HDR-safe 2D linear convolution via `ImageMath::fft_convolve_2d` for large non-separable PSFs.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane.
/// - `&mut [f32]` - Destination convolved scalar plane.
/// - `(usize, usize)` - Plane `(width, height)`.
/// - `&[f32]` - 2D convolution kernel.
/// - `usize` - Odd kernel side length.
fn convolve_2d_fft_safe(
    src: &[f32],
    dst: &mut [f32],
    dims: (usize, usize),
    kernel: &[f32],
    ksize: usize,
) {
    let (w, h): (usize, usize) = dims;
    let peak: f64 = src.iter().copied().fold(0.0_f64, |acc: f64, v: f32| {
        if v.is_finite() {
            acc.max(f64::from(v).abs())
        } else {
            acc
        }
    });
    let max_f32: f64 = f64::from(f32::MAX);
    if peak > FFT_HDR_SCALE_THRESHOLD {
        let inv_peak: f64 = 1.0 / peak;
        let scaled: Vec<f32> = src
            .iter()
            .map(|&v: &f32| {
                if v.is_finite() {
                    (f64::from(v) * inv_peak) as f32
                } else {
                    0.0
                }
            })
            .collect();
        if let Ok(conv) = ImageMath::fft_convolve_2d(&scaled, w, h, kernel, ksize, ksize) {
            for (d, &c) in dst.iter_mut().zip(conv.iter()) {
                let v: f64 = if c.is_finite() {
                    f64::from(c) * peak
                } else {
                    0.0
                };
                *d = v.clamp(0.0, max_f32) as f32;
            }
            return;
        }
    } else if let Ok(conv) = ImageMath::fft_convolve_2d(src, w, h, kernel, ksize, ksize) {
        dst.copy_from_slice(&conv);
        return;
    }
    convolve_2d(src, dst, dims, kernel, ksize);
}

/// Precomputes forward and adjoint PSF 2D FFT spectra for multi-iteration non-separable RL.
///
/// # Arguments
///
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `&[f32]` - Forward 2D PSF kernel.
/// - `&[f32]` - 180-degree rotated adjoint 2D PSF kernel.
/// - `usize` - Odd kernel side length.
/// - `u32` - Total RL iteration count.
///
/// # Returns
///
/// - `Option<FftRlPlan>` - Precomputed spectra when `iterations > 1`, else `None`.
fn build_fft_rl_plan(
    w: usize,
    h: usize,
    kernel: &[f32],
    kernel_t: &[f32],
    ksize: usize,
    iterations: u32,
) -> Option<FftRlPlan> {
    if iterations <= 1 {
        return None;
    }
    let rad: usize = ksize / 2;
    let padded_w: usize = w.checked_add(ksize - 1)?;
    let padded_h: usize = h.checked_add(ksize - 1)?;
    let fft_w: usize = padded_w.checked_next_power_of_two()?;
    let fft_h: usize = padded_h.checked_next_power_of_two()?;
    let total: usize = fft_w.checked_mul(fft_h)?;
    let mut k_fwd_buf: Vec<f32> = vec![0.0; total];
    let mut k_adj_buf: Vec<f32> = vec![0.0; total];
    let r_i: isize = rad as isize;
    for ky in 0..ksize {
        let sy: usize = (ky as isize - r_i).rem_euclid(fft_h as isize) as usize;
        for kx in 0..ksize {
            let sx: usize = (kx as isize - r_i).rem_euclid(fft_w as isize) as usize;
            k_fwd_buf[sy * fft_w + sx] += kernel[ky * ksize + kx];
            k_adj_buf[sy * fft_w + sx] += kernel_t[ky * ksize + kx];
        }
    }
    let (fwd_spec, fw1, fh1): (Vec<[f32; 2]>, usize, usize) =
        ImageMath::fft_2d_real(&k_fwd_buf, fft_w, fft_h).ok()?;
    let (adj_spec, fw2, fh2): (Vec<[f32; 2]>, usize, usize) =
        ImageMath::fft_2d_real(&k_adj_buf, fft_w, fft_h).ok()?;
    if fw1 != fft_w || fh1 != fft_h || fw2 != fft_w || fh2 != fft_h {
        return None;
    }
    Some(FftRlPlan {
        fft_w,
        fft_h,
        padded_w,
        padded_h,
        pad_l: rad,
        pad_t: rad,
        fwd_spec,
        adj_spec,
    })
}

/// Convolves a scalar plane with a cached PSF FFT spectrum reusing the clamp-to-edge scratch buffer.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane.
/// - `&mut [f32]` - Output convolved plane.
/// - `&mut [f32]` - Reusable real scratch buffer of size `fft_w * fft_h`.
/// - `(usize, usize)` - Plane `(width, height)`.
/// - `&FftRlPlan` - Precomputed forward/adjoint PSF spectra and padding geometry.
/// - `bool` - Use adjoint PSF spectrum when `true`, forward PSF spectrum when `false`.
fn convolve_fft_cached(
    src: &[f32],
    dst: &mut [f32],
    pad_buf: &mut [f32],
    dims: (usize, usize),
    plan: &FftRlPlan,
    adjoint: bool,
) {
    let (w, h): (usize, usize) = dims;
    let peak: f64 = src.iter().copied().fold(0.0_f64, |acc: f64, v: f32| {
        if v.is_finite() {
            acc.max(f64::from(v).abs())
        } else {
            acc
        }
    });
    let scale_down: bool = peak > FFT_HDR_SCALE_THRESHOLD;
    let inv_peak: f64 = if scale_down { 1.0 / peak } else { 1.0 };
    let fft_w: usize = plan.fft_w;
    let fft_h: usize = plan.fft_h;
    let pad_l: usize = plan.pad_l;
    let pad_t: usize = plan.pad_t;
    let padded_w: usize = plan.padded_w;
    let padded_h: usize = plan.padded_h;
    let w_last: isize = (w - 1) as isize;
    let h_last: isize = (h - 1) as isize;
    pad_buf.fill(0.0);
    pad_buf[..padded_h * fft_w]
        .par_chunks_mut(fft_w)
        .enumerate()
        .for_each(|(py, dst_row): (usize, &mut [f32])| {
            let sy: usize = (py as isize - pad_t as isize).clamp(0, h_last) as usize;
            let src_row: &[f32] = &src[sy * w..(sy + 1) * w];
            for (px, slot) in dst_row.iter_mut().enumerate().take(padded_w) {
                let sx: usize = (px as isize - pad_l as isize).clamp(0, w_last) as usize;
                let v: f32 = src_row[sx];
                *slot = if v.is_finite() {
                    if scale_down {
                        (f64::from(v) * inv_peak) as f32
                    } else {
                        v
                    }
                } else {
                    0.0
                };
            }
        });
    let Ok((mut img_spec, _, _)) = ImageMath::fft_2d_real(pad_buf, fft_w, fft_h) else {
        dst.copy_from_slice(src);
        return;
    };
    let ker_spec: &[[f32; 2]] = if adjoint {
        &plan.adj_spec
    } else {
        &plan.fwd_spec
    };
    let lim: f64 = 1.0e30;
    img_spec
        .par_chunks_mut(4096)
        .zip(ker_spec.par_chunks(4096))
        .for_each(|(ic, kc): (&mut [[f32; 2]], &[[f32; 2]])| {
            for (a, b) in ic.iter_mut().zip(kc.iter()) {
                let ar: f64 = f64::from(a[0]);
                let ai: f64 = f64::from(a[1]);
                let br: f64 = f64::from(b[0]);
                let bi: f64 = f64::from(b[1]);
                let re: f64 = ar * br - ai * bi;
                let im: f64 = ar * bi + ai * br;
                *a = [
                    if re.is_finite() {
                        re.clamp(-lim, lim) as f32
                    } else {
                        0.0
                    },
                    if im.is_finite() {
                        im.clamp(-lim, lim) as f32
                    } else {
                        0.0
                    },
                ];
            }
        });
    let Ok(spatial) = ImageMath::ifft_2d_real(&img_spec, fft_w, fft_h, padded_w, padded_h) else {
        dst.copy_from_slice(src);
        return;
    };
    let max_f32: f64 = f64::from(f32::MAX);
    dst.par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, d_row): (usize, &mut [f32])| {
            let s_off: usize = (y + pad_t) * padded_w + pad_l;
            let s_row: &[f32] = &spatial[s_off..s_off + w];
            if scale_down {
                for (d, &s) in d_row.iter_mut().zip(s_row.iter()) {
                    let v: f64 = if s.is_finite() {
                        f64::from(s) * peak
                    } else {
                        0.0
                    };
                    *d = v.clamp(0.0, max_f32) as f32;
                }
            } else {
                for (d, &s) in d_row.iter_mut().zip(s_row.iter()) {
                    *d = if s.is_finite() { s.max(0.0) } else { 0.0 };
                }
            }
        });
}

/// Extracts one sky-subtracted, peak-normalized subpixel-centered star stamp.
///
/// # Arguments
///
/// - `&[f64]` - Image luminance plane.
/// - `(usize, usize)` - Image `(width, height)`.
/// - `f32` - Star horizontal centroid in pixel-edge coordinates.
/// - `f32` - Star vertical centroid in pixel-edge coordinates.
///
/// # Returns
///
/// - `Option<[f64; STAMP_LEN]>` - Normalized 15x15 star stamp or `None` if invalid.
fn extract_star_stamp(
    luma: &[f64],
    dims: (usize, usize),
    cx: f32,
    cy: f32,
) -> Option<[f64; STAMP_LEN]> {
    let (w, h): (usize, usize) = dims;
    let mut ring: Vec<f64> = Vec::with_capacity(64);
    let icx: i32 = cx.floor() as i32;
    let icy: i32 = cy.floor() as i32;
    for dy in -8_i32..=8 {
        let py: i32 = icy + dy;
        if py < 0 || py >= h as i32 {
            continue;
        }
        let row: usize = py as usize * w;
        for dx in -8_i32..=8 {
            let px: i32 = icx + dx;
            if px < 0 || px >= w as i32 {
                continue;
            }
            let r2: i32 = dx * dx + dy * dy;
            if (42..=72).contains(&r2) {
                let sample: f64 = luma[row + px as usize];
                if sample.is_finite() {
                    ring.push(sample);
                }
            }
        }
    }
    if ring.is_empty() {
        return None;
    }
    let local_sky: f64 = combine::median(&mut ring);
    let mut stamp: [f64; STAMP_LEN] = [0.0; STAMP_LEN];
    for sy in 0..STAMP_SIZE {
        let oy: f64 = (sy as i32 - STAMP_RAD) as f64;
        let py: f64 = f64::from(cy) + oy - 0.5;
        for sx in 0..STAMP_SIZE {
            let ox: f64 = (sx as i32 - STAMP_RAD) as f64;
            let px: f64 = f64::from(cx) + ox - 0.5;
            let val: f64 = sample_bilinear_f64(luma, w, h, px, py)?;
            stamp[sy * STAMP_SIZE + sx] = (val - local_sky).max(0.0);
        }
    }
    let center: f64 = stamp[STAMP_RAD as usize * STAMP_SIZE + STAMP_RAD as usize];
    if !center.is_finite() || center <= 1.0e-6 {
        return None;
    }
    let inv: f64 = 1.0 / center;
    for v in &mut stamp {
        *v *= inv;
    }
    Some(stamp)
}

/// Bilinearly samples a scalar luminance plane at floating-point pixel-center coordinates.
///
/// # Arguments
///
/// - `&[f64]` - Source luminance plane.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `f64` - Horizontal pixel-center coordinate.
/// - `f64` - Vertical pixel-center coordinate.
///
/// # Returns
///
/// - `Option<f64>` - Interpolated sample or `None` when out of bounds or non-finite.
fn sample_bilinear_f64(luma: &[f64], w: usize, h: usize, x: f64, y: f64) -> Option<f64> {
    if x < 0.0 || y < 0.0 {
        return None;
    }
    let x0: usize = x.floor() as usize;
    let y0: usize = y.floor() as usize;
    if x0 + 1 >= w || y0 + 1 >= h {
        return None;
    }
    let tx: f64 = x - x0 as f64;
    let ty: f64 = y - y0 as f64;
    let v00: f64 = luma[y0 * w + x0];
    let v10: f64 = luma[y0 * w + x0 + 1];
    let v01: f64 = luma[(y0 + 1) * w + x0];
    let v11: f64 = luma[(y0 + 1) * w + x0 + 1];
    let finite_a: bool = v00.is_finite() && v10.is_finite();
    let finite_b: bool = v01.is_finite() && v11.is_finite();
    if !finite_a || !finite_b {
        return None;
    }
    let top: f64 = v00 + (v10 - v00) * tx;
    let bot: f64 = v01 + (v11 - v01) * tx;
    Some(top + (bot - top) * ty)
}

/// Estimates minor-to-major axis ratio and position angle from isophote second moments.
///
/// # Arguments
///
/// - `&[f64; STAMP_LEN]` - Peak-normalized empirical 15x15 median star stamp.
///
/// # Returns
///
/// - `(f64, f64)` - Axis ratio in `0.2..=1.0` and major-axis orientation angle in radians.
fn estimate_ellipse(stamp: &[f64; STAMP_LEN]) -> (f64, f64) {
    let peak: f64 = stamp[STAMP_RAD as usize * STAMP_SIZE + STAMP_RAD as usize].max(1.0e-6);
    let iso: f64 = peak * 0.12;
    let mut sum_w: f64 = 0.0;
    let mut m_xx: f64 = 0.0;
    let mut m_yy: f64 = 0.0;
    let mut m_xy: f64 = 0.0;
    for sy in 0..STAMP_SIZE {
        let oy: f64 = (sy as i32 - STAMP_RAD) as f64;
        for sx in 0..STAMP_SIZE {
            let ox: f64 = (sx as i32 - STAMP_RAD) as f64;
            if ox * ox + oy * oy > 42.25 {
                continue;
            }
            let val: f64 = stamp[sy * STAMP_SIZE + sx];
            if val >= iso {
                sum_w += val;
                m_xx += val * ox * ox;
                m_yy += val * oy * oy;
                m_xy += val * ox * oy;
            }
        }
    }
    if sum_w <= 1.0e-12 {
        return (1.0, 0.0);
    }
    let vx: f64 = m_xx / sum_w;
    let vy: f64 = m_yy / sum_w;
    let vxy: f64 = m_xy / sum_w;
    let trace: f64 = vx + vy;
    let disc: f64 = ((vx - vy) * (vx - vy) + 4.0 * vxy * vxy).max(0.0).sqrt();
    let lam1: f64 = (trace + disc) * 0.5;
    let lam2: f64 = ((trace - disc) * 0.5).max(0.0);
    let axis_ratio: f64 = if lam1 > 1.0e-12 {
        (lam2 / lam1).sqrt().clamp(0.2, 1.0)
    } else {
        1.0
    };
    let pa: f64 = 0.5 * (2.0 * vxy).atan2(vx - vy);
    (axis_ratio, pa)
}

/// Fits Moffat `(alpha, beta)` parameters to an empirical stamp via grid search and refinement.
///
/// # Arguments
///
/// - `&[f64; STAMP_LEN]` - Empirical 15x15 median star stamp.
/// - `f64` - Estimated minor-to-major axis ratio.
/// - `f64` - Estimated major-axis orientation angle in radians.
///
/// # Returns
///
/// - `(f64, f64)` - Optimal `(alpha, beta)` parameters.
fn fit_moffat_params(stamp: &[f64; STAMP_LEN], axis_ratio: f64, pa: f64) -> (f64, f64) {
    let (sin_p, cos_p): (f64, f64) = pa.sin_cos();
    let inv_q2: f64 = 1.0 / (axis_ratio * axis_ratio);
    let mut r2_vals: Vec<(f64, f64, f64)> = Vec::with_capacity(STAMP_LEN);
    for sy in 0..STAMP_SIZE {
        let oy: f64 = (sy as i32 - STAMP_RAD) as f64;
        for sx in 0..STAMP_SIZE {
            let ox: f64 = (sx as i32 - STAMP_RAD) as f64;
            let u: f64 = cos_p * ox + sin_p * oy;
            let v: f64 = -sin_p * ox + cos_p * oy;
            let r2: f64 = u * u + v * v * inv_q2;
            if r2 <= 42.25 {
                let weight: f64 = 1.0 / (1.0 + 0.1 * r2.sqrt());
                r2_vals.push((r2, stamp[sy * STAMP_SIZE + sx], weight));
            }
        }
    }
    let mut best_alpha: f64 = 2.0;
    let mut best_beta: f64 = 3.0;
    let mut best_err: f64 = f64::INFINITY;
    for &beta in &BETA_GRID {
        let mut a_step: i32 = 2;
        while a_step <= 32 {
            let alpha: f64 = f64::from(a_step) * 0.25;
            let err: f64 = eval_moffat_sse(&r2_vals, alpha, beta);
            if err < best_err {
                best_err = err;
                best_alpha = alpha;
                best_beta = beta;
            }
            a_step += 1;
        }
    }
    for (da, db) in [(0.05_f64, 0.10_f64), (0.01_f64, 0.025_f64)] {
        let base_a: f64 = best_alpha;
        let base_b: f64 = best_beta;
        for ib in -5_i32..=5 {
            let beta: f64 = (base_b + f64::from(ib) * db).clamp(1.5, 6.0);
            for ia in -5_i32..=5 {
                let alpha: f64 = (base_a + f64::from(ia) * da).clamp(0.4, 10.0);
                let err: f64 = eval_moffat_sse(&r2_vals, alpha, beta);
                if err < best_err {
                    best_err = err;
                    best_alpha = alpha;
                    best_beta = beta;
                }
            }
        }
    }
    (best_alpha, best_beta)
}

/// Evaluates weighted Moffat profile residual sum of squares with optimal amplitude scaling.
///
/// # Arguments
///
/// - `&[(f64, f64, f64)]` - Sample tuples `(elliptical_r2, observed_value, weight)`.
/// - `f64` - Candidate Moffat `alpha`.
/// - `f64` - Candidate Moffat `beta`.
///
/// # Returns
///
/// - `f64` - Weighted sum of squared residuals.
fn eval_moffat_sse(samples: &[(f64, f64, f64)], alpha: f64, beta: f64) -> f64 {
    let inv_a2: f64 = 1.0 / (alpha * alpha);
    let mut num: f64 = 0.0;
    let mut den: f64 = 0.0;
    for &(r2, obs, w) in samples {
        let m: f64 = (1.0 + r2 * inv_a2).powf(-beta);
        num += w * obs * m;
        den += w * m * m;
    }
    let scale: f64 = if den > 1.0e-12 {
        (num / den).clamp(0.85, 1.15)
    } else {
        1.0
    };
    let mut sse: f64 = 0.0;
    for &(r2, obs, w) in samples {
        let m: f64 = scale * (1.0 + r2 * inv_a2).powf(-beta);
        let diff: f64 = obs - m;
        sse += w * diff * diff;
    }
    sse
}

/// Synthesizes a unit-sum odd square 2D elliptical Moffat kernel.
///
/// # Arguments
///
/// - `usize` - Odd side length of the square kernel.
/// - `f32` - Moffat core parameter `alpha`.
/// - `f32` - Moffat wing exponent `beta`.
/// - `f32` - Minor-to-major axis ratio.
/// - `f32` - Major-axis position angle in radians.
///
/// # Returns
///
/// - `Vec<f32>` - Unit-sum row-major 2D PSF kernel.
fn build_moffat_kernel(ksize: usize, alpha: f32, beta: f32, axis_ratio: f32, pa: f32) -> Vec<f32> {
    let rad: i32 = (ksize / 2) as i32;
    let (sin_p, cos_p): (f32, f32) = pa.sin_cos();
    let inv_a2: f32 = 1.0 / (alpha * alpha);
    let inv_q2: f32 = 1.0 / (axis_ratio * axis_ratio);
    let mut kernel: Vec<f32> = vec![0.0; ksize * ksize];
    let mut sum: f64 = 0.0;
    for ky in 0..ksize {
        let dy: f32 = (ky as i32 - rad) as f32;
        for kx in 0..ksize {
            let dx: f32 = (kx as i32 - rad) as f32;
            let u: f32 = cos_p * dx + sin_p * dy;
            let v: f32 = -sin_p * dx + cos_p * dy;
            let r2: f32 = u * u + v * v * inv_q2;
            let val: f32 = (1.0 + r2 * inv_a2).powf(-beta);
            kernel[ky * ksize + kx] = val;
            sum += f64::from(val);
        }
    }
    let inv: f64 = 1.0 / sum.max(1.0e-12);
    for v in &mut kernel {
        *v = (f64::from(*v) * inv) as f32;
    }
    kernel
}

/// Runs regularized Richardson-Lucy iterations with star-support deringing on one scalar plane.
///
/// # Arguments
///
/// - `&[f32]` - Observed non-negative scalar plane.
/// - `(usize, usize)` - Plane `(width, height)`.
/// - `(&[f32], &[f32], usize)` - Forward kernel, flipped adjoint kernel and odd kernel side length.
/// - `Option<&SepPsf>` - Optional low-rank separable PSF decomposition for fast 1D ping-pong convolution.
/// - `&DeconvolveRegularizedOptions` - Regularization and deringing settings.
///
/// # Returns
///
/// - `Vec<f32>` - Deconvolved scalar plane.
fn run_regularized_rl_plane(
    obs: &[f32],
    dims: (usize, usize),
    psf: (&[f32], &[f32], usize),
    sep_psf: Option<&SepPsf>,
    options: &DeconvolveRegularizedOptions,
) -> Vec<f32> {
    let (w, h): (usize, usize) = dims;
    let (kernel, kernel_t, ksize): (&[f32], &[f32], usize) = psf;
    let count: usize = w * h;
    let strip: usize = (h / 16).clamp(8, 64);
    let chunk: usize = w * strip;
    let reg_weight: f32 = options.get_regularization_weight();
    let reg_mode: RlRegularization = options.get_regularization();
    let use_tv: bool = reg_mode == RlRegularization::TotalVariation && reg_weight > 0.0;
    let use_wav: bool = reg_mode == RlRegularization::Wavelet && reg_weight > 0.0;
    let mut est: Vec<f32> = obs.to_vec();
    let mut blurred: Vec<f32> = if sep_psf.is_none() || use_wav {
        vec![0.0; count]
    } else {
        Vec::new()
    };
    let mut ratio: Vec<f32> = vec![0.0; count];
    let mut corr: Vec<f32> = if sep_psf.is_none() {
        vec![0.0; count]
    } else {
        Vec::new()
    };
    let rad_sep: usize = ksize / 2;
    let sep_strip: usize = (h / 8).clamp(16, 64);
    let sep_buf_rows: usize = sep_strip + 2 * rad_sep;
    let sep_n_strips: usize = h.div_ceil(sep_strip);
    let mut sep_pool: Vec<f32> = if sep_psf.is_some() {
        vec![0.0; sep_n_strips * sep_buf_rows * w]
    } else {
        Vec::new()
    };
    let mut corr_row_pool: Vec<f32> = if sep_psf.is_some() {
        vec![0.0; sep_n_strips * sep_strip * w]
    } else {
        Vec::new()
    };
    let (sky_bg, sky_noise): (f32, f32) = estimate_plane_sky(obs);
    let dering_dark: f32 = options.get_deringing_dark();
    let dering_bright: f32 = options.get_deringing_bright();
    let use_dering: bool = dering_dark > 0.0 || dering_bright > 0.0;
    let (local_min, local_max): (Vec<f32>, Vec<f32>) = if use_dering {
        local_bounds_3x3(obs, w, h)
    } else {
        (Vec::new(), Vec::new())
    };
    let ring_mask: Vec<f32> = if use_dering {
        build_star_ring_mask(obs, (w, h), (sky_bg, sky_noise), ksize / 2 + 2)
    } else {
        Vec::new()
    };
    let mut tv_div: Vec<f32> = if use_tv { vec![0.0; count] } else { Vec::new() };
    let mut wav_res: Vec<f32> = if use_wav {
        vec![0.0; count]
    } else {
        Vec::new()
    };
    let mut wav_h: Vec<f32> = if use_wav {
        vec![0.0; count]
    } else {
        Vec::new()
    };
    let mut wav_s1: Vec<f32> = if use_wav {
        vec![0.0; count]
    } else {
        Vec::new()
    };
    let mut wav_s2: Vec<f32> = if use_wav {
        vec![0.0; count]
    } else {
        Vec::new()
    };
    let tv_eps: f32 = (sky_noise * 0.5).max(1.0e-4);
    let tv_lambda: f32 = reg_weight * 0.45;
    let dark_sky_floor: f32 = (sky_bg - 0.5 * sky_noise).max(0.0);
    let use_fft_conv: bool = sep_psf.is_none() && should_use_fft_rl(w, h, ksize);
    if use_fft_conv
        && let Some(plan) =
            build_fft_rl_plan(w, h, kernel, kernel_t, ksize, options.get_iterations())
    {
        let mut pad_buf: Vec<f32> = vec![0.0; plan.fft_w * plan.fft_h];
        for _ in 0..options.get_iterations() {
            convolve_fft_cached(&est, &mut blurred, &mut pad_buf, (w, h), &plan, false);
            if use_wav {
                wavelet_regularized_ratio(
                    obs,
                    &blurred,
                    &mut ratio,
                    (&mut wav_res, &mut wav_h, &mut wav_s1, &mut wav_s2),
                    (w, h),
                    reg_weight,
                );
            } else {
                ratio.par_chunks_mut(chunk).enumerate().for_each(
                    |(si, r_blk): (usize, &mut [f32])| {
                        let start: usize = si * chunk;
                        let len: usize = r_blk.len();
                        let o_blk: &[f32] = &obs[start..start + len];
                        let b_blk: &[f32] = &blurred[start..start + len];
                        for i in 0..len {
                            let b: f32 = b_blk[i];
                            r_blk[i] = if b > FLOOR_EPSILON {
                                (o_blk[i] / b).clamp(0.0, 10.0)
                            } else {
                                1.0
                            };
                        }
                    },
                );
            }
            convolve_fft_cached(&ratio, &mut corr, &mut pad_buf, (w, h), &plan, true);
            if use_tv {
                compute_tv_divergence_fused(&est, &mut tv_div, w, h, tv_eps);
            }
            est.par_chunks_mut(chunk)
                .enumerate()
                .for_each(|(si, est_blk): (usize, &mut [f32])| {
                    let start: usize = si * chunk;
                    let len: usize = est_blk.len();
                    let corr_blk: &[f32] = &corr[start..start + len];
                    for i in 0..len {
                        let idx: usize = start + i;
                        let mut next: f32 = (est_blk[i] * corr_blk[i]).max(0.0);
                        if use_tv {
                            let denom: f32 = (1.0 - tv_lambda * tv_div[idx]).clamp(0.55, 2.0);
                            next /= denom;
                        }
                        if use_dering {
                            if dering_dark > 0.0 {
                                let floor: f32 =
                                    local_min[idx].max(ring_mask[idx] * dark_sky_floor);
                                if next < floor {
                                    next += dering_dark * (floor - next);
                                }
                            }
                            if dering_bright > 0.0 {
                                let cap: f32 =
                                    local_max[idx] * (1.0 + 1.8 * (1.0 - dering_bright * 0.5));
                                if next > cap {
                                    next = cap + (next - cap) * (1.0 - dering_bright);
                                }
                            }
                        }
                        est_blk[i] = next.max(0.0);
                    }
                });
        }
        return est;
    }
    for _ in 0..options.get_iterations() {
        if let Some(sep) = sep_psf {
            if use_wav {
                convolve_separable_pooled(
                    &est,
                    &mut blurred,
                    &mut sep_pool,
                    (w, h, sep_strip),
                    &sep.fwd,
                );
                wavelet_regularized_ratio(
                    obs,
                    &blurred,
                    &mut ratio,
                    (&mut wav_res, &mut wav_h, &mut wav_s1, &mut wav_s2),
                    (w, h),
                    reg_weight,
                );
            } else {
                convolve_separable_ratio(
                    &est,
                    obs,
                    &mut ratio,
                    &mut sep_pool,
                    (w, h, sep_strip),
                    &sep.fwd,
                );
            }
            if use_tv {
                compute_tv_divergence_fused(&est, &mut tv_div, w, h, tv_eps);
            }
            convolve_separable_update(
                &ratio,
                &mut est,
                (&mut sep_pool, &mut corr_row_pool),
                (w, h, sep_strip),
                &sep.adj,
                (&tv_div, &local_min, &local_max, &ring_mask),
                (tv_lambda, dering_dark, dering_bright, dark_sky_floor),
            );
            continue;
        }
        if use_fft_conv {
            convolve_2d_fft_safe(&est, &mut blurred, (w, h), kernel, ksize);
        } else {
            convolve_2d(&est, &mut blurred, (w, h), kernel_t, ksize);
        }
        if use_wav {
            wavelet_regularized_ratio(
                obs,
                &blurred,
                &mut ratio,
                (&mut wav_res, &mut wav_h, &mut wav_s1, &mut wav_s2),
                (w, h),
                reg_weight,
            );
        } else {
            ratio
                .par_chunks_mut(chunk)
                .enumerate()
                .for_each(|(si, r_blk): (usize, &mut [f32])| {
                    let start: usize = si * chunk;
                    let len: usize = r_blk.len();
                    let o_blk: &[f32] = &obs[start..start + len];
                    let b_blk: &[f32] = &blurred[start..start + len];
                    for i in 0..len {
                        let b: f32 = b_blk[i];
                        r_blk[i] = if b > FLOOR_EPSILON {
                            (o_blk[i] / b).clamp(0.0, 10.0)
                        } else {
                            1.0
                        };
                    }
                });
        }
        if use_fft_conv {
            convolve_2d_fft_safe(&ratio, &mut corr, (w, h), kernel_t, ksize);
        } else {
            convolve_2d(&ratio, &mut corr, (w, h), kernel, ksize);
        }
        if use_tv {
            compute_tv_divergence_fused(&est, &mut tv_div, w, h, tv_eps);
        }
        est.par_chunks_mut(chunk)
            .enumerate()
            .for_each(|(si, est_blk): (usize, &mut [f32])| {
                let start: usize = si * chunk;
                let len: usize = est_blk.len();
                let corr_blk: &[f32] = &corr[start..start + len];
                for i in 0..len {
                    let idx: usize = start + i;
                    let mut next: f32 = (est_blk[i] * corr_blk[i]).max(0.0);
                    if use_tv {
                        let denom: f32 = (1.0 - tv_lambda * tv_div[idx]).clamp(0.55, 2.0);
                        next /= denom;
                    }
                    if use_dering {
                        if dering_dark > 0.0 {
                            let floor: f32 = local_min[idx].max(ring_mask[idx] * dark_sky_floor);
                            if next < floor {
                                next += dering_dark * (floor - next);
                            }
                        }
                        if dering_bright > 0.0 {
                            let cap: f32 =
                                local_max[idx] * (1.0 + 1.8 * (1.0 - dering_bright * 0.5));
                            if next > cap {
                                next = cap + (next - cap) * (1.0 - dering_bright);
                            }
                        }
                    }
                    est_blk[i] = next.max(0.0);
                }
            });
    }
    est
}

/// Decomposes a 2D odd PSF kernel into up to 3 separable 1D outer-product pairs when accurate.
///
/// # Arguments
///
/// - `&[f32]` - Normalized row-major 2D PSF kernel of length `ksize * ksize`.
/// - `usize` - Odd kernel side length.
///
/// # Returns
///
/// - `Option<SepPsf>` - Low-rank separable forward and adjoint pairs when Frobenius error `<= 5e-4`.
fn decompose_separable_psf(kernel: &[f32], ksize: usize) -> Option<SepPsf> {
    if ksize < 5 {
        return None;
    }
    let max_rank: usize = 3.min(ksize / 2);
    let mut res: Vec<f64> = kernel.iter().map(|&v: &f32| f64::from(v)).collect();
    let norm_sq: f64 = res.iter().map(|&v: &f64| v * v).sum();
    if norm_sq <= 1.0e-24 {
        return None;
    }
    let mut fwd_f64: Vec<(Vec<f64>, Vec<f64>)> = Vec::with_capacity(max_rank);
    let mut converged: bool = false;
    for _ in 0..max_rank {
        let mut best_y: usize = 0;
        let mut best_x: usize = 0;
        let mut best_abs: f64 = 0.0;
        for ky in 0..ksize {
            for kx in 0..ksize {
                let a: f64 = res[ky * ksize + kx].abs();
                if a > best_abs {
                    best_abs = a;
                    best_y = ky;
                    best_x = kx;
                }
            }
        }
        if best_abs <= 1.0e-12 {
            converged = true;
            break;
        }
        let mut u: Vec<f64> = vec![0.0; ksize];
        for ky in 0..ksize {
            u[ky] = res[ky * ksize + best_x];
        }
        let mut v: Vec<f64> = vec![0.0; ksize];
        for _ in 0..16 {
            let u_norm: f64 = u.iter().map(|&val: &f64| val * val).sum::<f64>().sqrt();
            if u_norm <= 1.0e-15 {
                break;
            }
            let inv_u: f64 = 1.0 / u_norm;
            for val in &mut u {
                *val *= inv_u;
            }
            for kx in 0..ksize {
                let mut acc: f64 = 0.0;
                for ky in 0..ksize {
                    acc += u[ky] * res[ky * ksize + kx];
                }
                v[kx] = acc;
            }
            let v_norm: f64 = v.iter().map(|&val: &f64| val * val).sum::<f64>().sqrt();
            if v_norm <= 1.0e-15 {
                break;
            }
            let inv_v: f64 = 1.0 / v_norm;
            for ky in 0..ksize {
                let mut acc: f64 = 0.0;
                for kx in 0..ksize {
                    acc += res[ky * ksize + kx] * v[kx] * inv_v;
                }
                u[ky] = acc;
            }
        }
        let u_norm: f64 = u.iter().map(|&val: &f64| val * val).sum::<f64>().sqrt();
        if u_norm <= 1.0e-15 {
            break;
        }
        let inv_u: f64 = 1.0 / u_norm;
        for val in &mut u {
            *val *= inv_u;
        }
        for kx in 0..ksize {
            let mut acc: f64 = 0.0;
            for ky in 0..ksize {
                acc += u[ky] * res[ky * ksize + kx];
            }
            v[kx] = acc;
        }
        let _seed_y: usize = best_y;
        for ky in 0..ksize {
            for kx in 0..ksize {
                res[ky * ksize + kx] -= u[ky] * v[kx];
            }
        }
        fwd_f64.push((u, v));
        let rem_sq: f64 = res.iter().map(|&val: &f64| val * val).sum();
        if (rem_sq / norm_sq).sqrt() <= 3.0e-3 {
            converged = true;
            break;
        }
    }
    if !converged || fwd_f64.is_empty() {
        return None;
    }
    let approx_sum: f64 = fwd_f64
        .iter()
        .map(|(u, v): &(Vec<f64>, Vec<f64>)| u.iter().sum::<f64>() * v.iter().sum::<f64>())
        .sum();
    if approx_sum <= 1.0e-6 {
        return None;
    }
    let dc_scale: f64 = 1.0 / approx_sum;
    let mut fwd: Vec<(Vec<f32>, Vec<f32>)> = Vec::with_capacity(fwd_f64.len());
    let mut adj: Vec<(Vec<f32>, Vec<f32>)> = Vec::with_capacity(fwd_f64.len());
    for (u, v) in fwd_f64 {
        let uf: Vec<f32> = u.iter().map(|&val: &f64| val as f32).collect();
        let vf: Vec<f32> = v.iter().map(|&val: &f64| (val * dc_scale) as f32).collect();
        let ur: Vec<f32> = uf.iter().rev().copied().collect();
        let vr: Vec<f32> = vf.iter().rev().copied().collect();
        fwd.push((ur, vr));
        adj.push((uf, vf));
    }
    Some(SepPsf { fwd, adj })
}

/// Evaluates whether 2D FFT convolution beats strip-vectorized spatial `convolve_2d` for RL.
///
/// # Arguments
///
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `usize` - Odd PSF kernel side length.
///
/// # Returns
///
/// - `bool` - `true` when padded FFT complexity strictly undercuts spatial `w * h * ksize^2` cost.
fn should_use_fft_rl(w: usize, h: usize, ksize: usize) -> bool {
    if ksize < FFT_RL_MIN_KSIZE || w.saturating_mul(h) < FFT_RL_MIN_PIXELS {
        return false;
    }
    let Some(pw) = w.checked_add(ksize - 1) else {
        return false;
    };
    let Some(ph) = h.checked_add(ksize - 1) else {
        return false;
    };
    let Some(fw) = pw.checked_next_power_of_two() else {
        return false;
    };
    let Some(fh) = ph.checked_next_power_of_two() else {
        return false;
    };
    let Some(fft_n) = fw.checked_mul(fh) else {
        return false;
    };
    let log2_n: u64 = u64::from(fft_n.trailing_zeros()).max(1);
    let spatial_ops: u64 = (w as u64)
        .saturating_mul(h as u64)
        .saturating_mul(ksize as u64)
        .saturating_mul(ksize as u64);
    let fft_ops: u64 = (fft_n as u64).saturating_mul(log2_n);
    spatial_ops >= fft_ops.saturating_mul(FFT_RL_COST_RATIO)
}

/// Convolves one strip with a low-rank separable PSF using a preallocated horizontal scratch slice.
///
/// # Arguments
///
/// - `&[f32]` - Full source scalar plane.
/// - `&mut [f32]` - Preallocated strip horizontal scratch buffer of length `(strip + 2*rad) * w`.
/// - `&mut [f32]` - Destination strip block of length `rows_in_blk * w`.
/// - `(usize, usize, usize)` - Tuple `(w, h, y_base)`.
/// - `&[(Vec<f32>, Vec<f32>)]` - Separable `(vertical_u, horizontal_v)` 1D kernel pairs.
/// - `&[(bool, bool)]` - Per-pair `(sym_u, sym_v)` symmetry flags.
fn convolve_strip_low_rank(
    src: &[f32],
    strip_h: &mut [f32],
    dst_blk: &mut [f32],
    geom: (usize, usize, usize),
    pairs: &[(Vec<f32>, Vec<f32>)],
    sym_flags: &[(bool, bool)],
) {
    let (w, h, y_base): (usize, usize, usize) = geom;
    let ksize: usize = pairs[0].0.len();
    let rad: usize = ksize / 2;
    let w_i32: i32 = w as i32;
    let h_i32: i32 = h as i32;
    let rad_i32: i32 = rad as i32;
    let inner_start: usize = rad.min(w);
    let inner_end: usize = w.saturating_sub(rad).max(inner_start);
    let rows_in_blk: usize = dst_blk.len() / w;
    let total_h_rows: usize = rows_in_blk + 2 * rad;
    for (rank_idx, (ku, kv)) in pairs.iter().enumerate() {
        let (sym_u, sym_v): (bool, bool) = sym_flags[rank_idx];
        for hr in 0..total_h_rows {
            let sy: usize = (y_base as i32 + hr as i32 - rad_i32).clamp(0, h_i32 - 1) as usize;
            let s_row: &[f32] = &src[sy * w..(sy + 1) * w];
            let out_row: &mut [f32] = &mut strip_h[hr * w..(hr + 1) * w];
            for (x, slot) in out_row.iter_mut().enumerate().take(inner_start) {
                let mut acc: f32 = 0.0;
                for (kx, &kw) in kv.iter().enumerate() {
                    let sx: usize = (x as i32 + kx as i32 - rad_i32).clamp(0, w_i32 - 1) as usize;
                    acc += s_row[sx] * kw;
                }
                *slot = acc;
            }
            if inner_start < inner_end {
                let dst_in: &mut [f32] = &mut out_row[inner_start..inner_end];
                let len_in: usize = dst_in.len();
                if sym_v {
                    let kc: f32 = kv[rad];
                    let sc: &[f32] = &s_row[inner_start..inner_end];
                    for i in 0..len_in {
                        dst_in[i] = sc[i] * kc;
                    }
                    for k in 1..=rad {
                        let kw: f32 = kv[rad + k];
                        if kw == 0.0 {
                            continue;
                        }
                        let sl: &[f32] = &s_row[inner_start - k..inner_end - k];
                        let sr: &[f32] = &s_row[inner_start + k..inner_end + k];
                        for i in 0..len_in {
                            dst_in[i] += (sl[i] + sr[i]) * kw;
                        }
                    }
                } else {
                    let k0: f32 = kv[0];
                    let src0: &[f32] = &s_row[inner_start - rad..inner_end - rad];
                    for i in 0..len_in {
                        dst_in[i] = src0[i] * k0;
                    }
                    for (kx, &kw) in kv.iter().enumerate().skip(1) {
                        let src_s: &[f32] = &s_row[inner_start + kx - rad..inner_end + kx - rad];
                        for i in 0..len_in {
                            dst_in[i] += src_s[i] * kw;
                        }
                    }
                }
            }
            for (x, slot) in out_row.iter_mut().enumerate().skip(inner_end) {
                let mut acc: f32 = 0.0;
                for (kx, &kw) in kv.iter().enumerate() {
                    let sx: usize = (x as i32 + kx as i32 - rad_i32).clamp(0, w_i32 - 1) as usize;
                    acc += s_row[sx] * kw;
                }
                *slot = acc;
            }
        }
        let accumulate: bool = rank_idx > 0;
        for ry in 0..rows_in_blk {
            let out_row: &mut [f32] = &mut dst_blk[ry * w..(ry + 1) * w];
            if sym_u {
                let kc: f32 = ku[rad];
                let rc: &[f32] = &strip_h[(ry + rad) * w..(ry + rad + 1) * w];
                if accumulate {
                    for x in 0..w {
                        out_row[x] += rc[x] * kc;
                    }
                } else {
                    for x in 0..w {
                        out_row[x] = rc[x] * kc;
                    }
                }
                for k in 1..=rad {
                    let kw: f32 = ku[rad + k];
                    if kw == 0.0 {
                        continue;
                    }
                    let rm: &[f32] = &strip_h[(ry + rad - k) * w..(ry + rad - k + 1) * w];
                    let rp: &[f32] = &strip_h[(ry + rad + k) * w..(ry + rad + k + 1) * w];
                    for x in 0..w {
                        out_row[x] += (rm[x] + rp[x]) * kw;
                    }
                }
            } else {
                let r0: &[f32] = &strip_h[ry * w..(ry + 1) * w];
                let ku0: f32 = ku[0];
                if accumulate {
                    for x in 0..w {
                        out_row[x] += r0[x] * ku0;
                    }
                } else {
                    for x in 0..w {
                        out_row[x] = r0[x] * ku0;
                    }
                }
                for (ky, &kw) in ku.iter().enumerate().skip(1) {
                    let r_src: &[f32] = &strip_h[(ry + ky) * w..(ry + ky + 1) * w];
                    for x in 0..w {
                        out_row[x] += r_src[x] * kw;
                    }
                }
            }
        }
    }
}

/// Convolves a plane with a low-rank separable PSF using a zero-alloc preallocated strip pool.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane.
/// - `&mut [f32]` - Destination convolved plane.
/// - `&mut [f32]` - Preallocated strip horizontal scratch pool.
/// - `(usize, usize, usize)` - Tuple `(w, h, strip)`.
/// - `&[(Vec<f32>, Vec<f32>)]` - Separable `(vertical_u, horizontal_v)` 1D kernel pairs.
fn convolve_separable_pooled(
    src: &[f32],
    dst: &mut [f32],
    pool: &mut [f32],
    dims: (usize, usize, usize),
    pairs: &[(Vec<f32>, Vec<f32>)],
) {
    let (w, h, strip): (usize, usize, usize) = dims;
    let rad: usize = pairs[0].0.len() / 2;
    let chunk: usize = w * strip;
    let pool_stride: usize = (strip + 2 * rad) * w;
    let sym_flags: Vec<(bool, bool)> = pairs
        .iter()
        .map(|(ku, kv): &(Vec<f32>, Vec<f32>)| (is_symmetric_1d(ku), is_symmetric_1d(kv)))
        .collect();
    dst.par_chunks_mut(chunk)
        .zip(pool.par_chunks_mut(pool_stride))
        .enumerate()
        .for_each(
            |(si, (dst_blk, strip_h)): (usize, (&mut [f32], &mut [f32]))| {
                convolve_strip_low_rank(
                    src,
                    strip_h,
                    dst_blk,
                    (w, h, si * strip),
                    pairs,
                    &sym_flags,
                );
            },
        );
}

/// Fuses forward low-rank separable PSF convolution with RL ratio computation inside each strip.
///
/// # Arguments
///
/// - `&[f32]` - Current RL estimate plane.
/// - `&[f32]` - Observed scalar plane.
/// - `&mut [f32]` - Output RL ratio plane.
/// - `&mut [f32]` - Preallocated strip horizontal scratch pool.
/// - `(usize, usize, usize)` - Tuple `(w, h, strip)`.
/// - `&[(Vec<f32>, Vec<f32>)]` - Forward separable PSF pairs.
fn convolve_separable_ratio(
    est: &[f32],
    obs: &[f32],
    ratio: &mut [f32],
    pool: &mut [f32],
    dims: (usize, usize, usize),
    pairs: &[(Vec<f32>, Vec<f32>)],
) {
    let (w, h, strip): (usize, usize, usize) = dims;
    let rad: usize = pairs[0].0.len() / 2;
    let chunk: usize = w * strip;
    let pool_stride: usize = (strip + 2 * rad) * w;
    let sym_flags: Vec<(bool, bool)> = pairs
        .iter()
        .map(|(ku, kv): &(Vec<f32>, Vec<f32>)| (is_symmetric_1d(ku), is_symmetric_1d(kv)))
        .collect();
    ratio
        .par_chunks_mut(chunk)
        .zip(pool.par_chunks_mut(pool_stride))
        .enumerate()
        .for_each(
            |(si, (r_blk, strip_h)): (usize, (&mut [f32], &mut [f32]))| {
                let y_base: usize = si * strip;
                convolve_strip_low_rank(est, strip_h, r_blk, (w, h, y_base), pairs, &sym_flags);
                let start: usize = y_base * w;
                let o_blk: &[f32] = &obs[start..start + r_blk.len()];
                for i in 0..r_blk.len() {
                    let b: f32 = r_blk[i];
                    r_blk[i] = if b > FLOOR_EPSILON {
                        (o_blk[i] / b).clamp(0.0, 10.0)
                    } else {
                        1.0
                    };
                }
            },
        );
}

/// Fuses adjoint low-rank separable PSF convolution with TV-regularized and deringed RL update.
///
/// # Arguments
///
/// - `&[f32]` - RL ratio plane.
/// - `&mut [f32]` - RL estimate plane updated in place.
/// - `(&mut [f32], &mut [f32])` - Preallocated horizontal scratch pool and per-strip correlation pool.
/// - `(usize, usize, usize)` - Tuple `(w, h, strip)`.
/// - `&[(Vec<f32>, Vec<f32>)]` - Adjoint separable PSF pairs.
/// - `(&[f32], &[f32], &[f32], &[f32])` - Optional TV divergence, 3x3 local min, 3x3 local max and star ring mask.
/// - `(f32, f32, f32, f32)` - Tuple `(tv_lambda, dering_dark, dering_bright, dark_sky_floor)`.
fn convolve_separable_update(
    ratio: &[f32],
    est: &mut [f32],
    pools: (&mut [f32], &mut [f32]),
    dims: (usize, usize, usize),
    pairs: &[(Vec<f32>, Vec<f32>)],
    aux: (&[f32], &[f32], &[f32], &[f32]),
    params: (f32, f32, f32, f32),
) {
    let (pool, corr_pool): (&mut [f32], &mut [f32]) = pools;
    let (w, h, strip): (usize, usize, usize) = dims;
    let (tv_div, local_min, local_max, ring_mask): (&[f32], &[f32], &[f32], &[f32]) = aux;
    let (tv_lambda, dering_dark, dering_bright, dark_sky_floor): (f32, f32, f32, f32) = params;
    let rad: usize = pairs[0].0.len() / 2;
    let chunk: usize = w * strip;
    let pool_stride: usize = (strip + 2 * rad) * w;
    let use_tv: bool = !tv_div.is_empty();
    let use_dering: bool = dering_dark > 0.0 || dering_bright > 0.0;
    let sym_flags: Vec<(bool, bool)> = pairs
        .iter()
        .map(|(ku, kv): &(Vec<f32>, Vec<f32>)| (is_symmetric_1d(ku), is_symmetric_1d(kv)))
        .collect();
    est.par_chunks_mut(chunk)
        .zip(pool.par_chunks_mut(pool_stride))
        .zip(corr_pool.par_chunks_mut(chunk))
        .enumerate()
        .for_each(
            |(si, ((est_blk, strip_h), corr_blk)): UpdateStripTuple<'_>| {
                let y_base: usize = si * strip;
                let len: usize = est_blk.len();
                let corr_slice: &mut [f32] = &mut corr_blk[..len];
                convolve_strip_low_rank(
                    ratio,
                    strip_h,
                    corr_slice,
                    (w, h, y_base),
                    pairs,
                    &sym_flags,
                );
                let start: usize = y_base * w;
                for i in 0..len {
                    let idx: usize = start + i;
                    let mut next: f32 = (est_blk[i] * corr_slice[i]).max(0.0);
                    if use_tv {
                        let denom: f32 = (1.0 - tv_lambda * tv_div[idx]).clamp(0.55, 2.0);
                        next /= denom;
                    }
                    if use_dering {
                        if dering_dark > 0.0 {
                            let floor: f32 = local_min[idx].max(ring_mask[idx] * dark_sky_floor);
                            if next < floor {
                                next += dering_dark * (floor - next);
                            }
                        }
                        if dering_bright > 0.0 {
                            let cap: f32 =
                                local_max[idx] * (1.0 + 1.8 * (1.0 - dering_bright * 0.5));
                            if next > cap {
                                next = cap + (next - cap) * (1.0 - dering_bright);
                            }
                        }
                    }
                    est_blk[i] = next.max(0.0);
                }
            },
        );
}

/// Checks whether a 1D odd kernel is symmetric around its center within floating-point tolerance.
///
/// # Arguments
///
/// - `&[f32]` - Odd-length 1D kernel vector.
///
/// # Returns
///
/// - `bool` - True when `k[i]` equals `k[len - 1 - i]` within `1e-6`.
fn is_symmetric_1d(k: &[f32]) -> bool {
    let n: usize = k.len();
    for i in 0..(n / 2) {
        if (k[i] - k[n - 1 - i]).abs() > 1.0e-6 {
            return false;
        }
    }
    true
}

/// Convolves a scalar plane with an arbitrary odd square 2D kernel in parallel strips.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane.
/// - `&mut [f32]` - Output convolved plane.
/// - `(usize, usize)` - Plane `(width, height)`.
/// - `&[f32]` - Row-major 2D kernel of length `ksize * ksize`.
/// - `usize` - Odd kernel side length.
fn convolve_2d(src: &[f32], dst: &mut [f32], dims: (usize, usize), kernel: &[f32], ksize: usize) {
    let (w, h): (usize, usize) = dims;
    let rad: usize = ksize / 2;
    let w_i32: i32 = w as i32;
    let h_i32: i32 = h as i32;
    let rad_i32: i32 = rad as i32;
    let strip: usize = (h / 16).clamp(8, 64);
    let inner_start: usize = rad.min(w);
    let inner_end: usize = w.saturating_sub(rad).max(inner_start);
    dst.par_chunks_mut(w * strip).enumerate().for_each_init(
        || vec![0_usize; ksize],
        |src_rows: &mut Vec<usize>, (si, block): (usize, &mut [f32])| {
            let y_base: usize = si * strip;
            let rows_in_blk: usize = block.len() / w;
            for ry in 0..rows_in_blk {
                let y: usize = y_base + ry;
                let out_row: &mut [f32] = &mut block[ry * w..(ry + 1) * w];
                for (ky, slot) in src_rows.iter_mut().enumerate().take(ksize) {
                    let sy: usize = (y as i32 + ky as i32 - rad_i32).clamp(0, h_i32 - 1) as usize;
                    *slot = sy * w;
                }
                for (x, slot) in out_row.iter_mut().enumerate().take(inner_start) {
                    let mut acc: f32 = 0.0;
                    for (ky, &row_off) in src_rows.iter().enumerate().take(ksize) {
                        let s_row: &[f32] = &src[row_off..row_off + w];
                        let k_row: &[f32] = &kernel[ky * ksize..(ky + 1) * ksize];
                        for (kx, &kw) in k_row.iter().enumerate() {
                            let sx: usize =
                                (x as i32 + kx as i32 - rad_i32).clamp(0, w_i32 - 1) as usize;
                            acc += s_row[sx] * kw;
                        }
                    }
                    *slot = acc;
                }
                if inner_start < inner_end {
                    out_row[inner_start..inner_end].fill(0.0);
                    for (ky, &row_off) in src_rows.iter().enumerate().take(ksize) {
                        let s_row: &[f32] = &src[row_off..row_off + w];
                        let k_row: &[f32] = &kernel[ky * ksize..(ky + 1) * ksize];
                        for (kx, &kw) in k_row.iter().enumerate() {
                            let src_slice: &[f32] =
                                &s_row[inner_start + kx - rad..inner_end + kx - rad];
                            let dst_slice: &mut [f32] = &mut out_row[inner_start..inner_end];
                            for i in 0..dst_slice.len() {
                                dst_slice[i] += src_slice[i] * kw;
                            }
                        }
                    }
                }
                for (x, slot) in out_row.iter_mut().enumerate().skip(inner_end) {
                    let mut acc: f32 = 0.0;
                    for (ky, &row_off) in src_rows.iter().enumerate().take(ksize) {
                        let s_row: &[f32] = &src[row_off..row_off + w];
                        let k_row: &[f32] = &kernel[ky * ksize..(ky + 1) * ksize];
                        for (kx, &kw) in k_row.iter().enumerate() {
                            let sx: usize =
                                (x as i32 + kx as i32 - rad_i32).clamp(0, w_i32 - 1) as usize;
                            acc += s_row[sx] * kw;
                        }
                    }
                    *slot = acc;
                }
            }
        },
    );
}

/// Computes normalized Total Variation divergence in one L1-fused strip pass without full gradient planes.
///
/// # Arguments
///
/// - `&[f32]` - Current RL estimate plane.
/// - `&mut [f32]` - Output divergence plane.
/// - `usize` - Plane width.
/// - `usize` - Plane height.
/// - `f32` - Smoothing epsilon preventing zero-gradient singularities.
fn compute_tv_divergence_fused(src: &[f32], div: &mut [f32], w: usize, h: usize, eps: f32) {
    let eps2: f32 = eps * eps;
    let last_x: usize = w - 1;
    let last_y: usize = h - 1;
    let strip: usize = (h / 16).clamp(8, 64);
    let chunk: usize = w * strip;
    div.par_chunks_mut(chunk).enumerate().for_each_init(
        || vec![0.0_f32; w],
        |prev_py: &mut Vec<f32>, (si, blk): (usize, &mut [f32])| {
            let y_base: usize = si * strip;
            let rows_in_blk: usize = blk.len() / w;
            if y_base > 0 {
                let y_prev: usize = y_base - 1;
                let row: &[f32] = &src[y_prev * w..(y_prev + 1) * w];
                let next_row: &[f32] = &src[y_base * w..(y_base + 1) * w];
                for x in 0..w {
                    let c: f32 = row[x];
                    let dx: f32 = row[(x + 1).min(last_x)] - c;
                    let dy: f32 = next_row[x] - c;
                    prev_py[x] = dy / (dx * dx + dy * dy + eps2).sqrt();
                }
            } else {
                prev_py.fill(0.0);
            }
            for ry in 0..rows_in_blk {
                let y: usize = y_base + ry;
                let row: &[f32] = &src[y * w..(y + 1) * w];
                let next_row: &[f32] = &src[(y + 1).min(last_y) * w..][..w];
                let out_row: &mut [f32] = &mut blk[ry * w..(ry + 1) * w];
                let mut prev_px: f32 = 0.0;
                for x in 0..w {
                    let c: f32 = row[x];
                    let dx: f32 = row[(x + 1).min(last_x)] - c;
                    let dy: f32 = next_row[x] - c;
                    let inv_norm: f32 = 1.0 / (dx * dx + dy * dy + eps2).sqrt();
                    let cur_px: f32 = dx * inv_norm;
                    let cur_py: f32 = dy * inv_norm;
                    let div_x: f32 = if x == 0 {
                        cur_px
                    } else if x == last_x {
                        -prev_px
                    } else {
                        cur_px - prev_px
                    };
                    let div_y: f32 = if y == 0 {
                        cur_py
                    } else if y == last_y {
                        -prev_py[x]
                    } else {
                        cur_py - prev_py[x]
                    };
                    out_row[x] = div_x + div_y;
                    prev_px = cur_px;
                    prev_py[x] = cur_py;
                }
            }
        },
    );
}

/// Computes Starck-Murtagh two-scale B3 wavelet-thresholded RL ratio plane.
///
/// # Arguments
///
/// - `&[f32]` - Observed image plane.
/// - `&[f32]` - Forward-convolved estimate plane.
/// - `&mut [f32]` - Output regularized RL ratio plane.
/// - `(&mut [f32], &mut [f32], &mut [f32], &mut [f32])` - Reusable residual, horizontal, scale-1 and scale-2 scratch buffers.
/// - `(usize, usize)` - Plane `(width, height)`.
/// - `f32` - Regularization weight in `0.0..=1.0`.
fn wavelet_regularized_ratio(
    obs: &[f32],
    blurred: &[f32],
    ratio: &mut [f32],
    scratch: (&mut [f32], &mut [f32], &mut [f32], &mut [f32]),
    dims: (usize, usize),
    reg_weight: f32,
) {
    let (res, horiz, s1, s2): (&mut [f32], &mut [f32], &mut [f32], &mut [f32]) = scratch;
    let (w, h): (usize, usize) = dims;
    res.par_iter_mut()
        .zip(obs.par_iter())
        .zip(blurred.par_iter())
        .for_each(|((d, &o), &b): ((&mut f32, &f32), &f32)| {
            *d = o - b;
        });
    b3_atrous_pass(res, horiz, s1, (w, h), 1);
    b3_atrous_pass(s1, horiz, s2, (w, h), 2);
    let mut w1_samples: Vec<f32> = Vec::with_capacity(SAMPLE_CAP);
    let mut w2_samples: Vec<f32> = Vec::with_capacity(SAMPLE_CAP);
    let step: usize = (res.len() / SAMPLE_CAP).max(1);
    let mut idx: usize = 0;
    while idx < res.len() {
        w1_samples.push(res[idx] - s1[idx]);
        w2_samples.push(s1[idx] - s2[idx]);
        idx += step;
    }
    let sigma1: f32 = robust_mad_f32(&mut w1_samples);
    let sigma2: f32 = robust_mad_f32(&mut w2_samples);
    let t1: f32 = reg_weight * 45.0 * sigma1;
    let t2: f32 = reg_weight * 25.0 * sigma2;
    ratio
        .par_iter_mut()
        .enumerate()
        .for_each(|(i, slot): (usize, &mut f32)| {
            let b: f32 = blurred[i];
            if b <= FLOOR_EPSILON {
                *slot = 1.0;
                return;
            }
            let w1: f32 = soft_thresh(res[i] - s1[i], t1);
            let w2: f32 = soft_thresh(s1[i] - s2[i], t2);
            let clean_obs: f32 = (b + w1 + w2 + s2[i]).max(0.0);
            *slot = (clean_obs / b).clamp(0.0, 10.0);
        });
}

/// Applies symmetric soft thresholding to one wavelet coefficient.
///
/// # Arguments
///
/// - `f32` - Raw wavelet coefficient.
/// - `f32` - Non-negative threshold magnitude.
///
/// # Returns
///
/// - `f32` - Thresholded wavelet coefficient.
fn soft_thresh(val: f32, thresh: f32) -> f32 {
    let mag: f32 = val.abs();
    if mag > thresh {
        val.signum() * (mag - thresh)
    } else {
        0.0
    }
}

/// Executes one separable B3 a-trous smoothing pass on a scalar plane.
///
/// # Arguments
///
/// - `&[f32]` - Input plane.
/// - `&mut [f32]` - Reusable horizontal scratch buffer.
/// - `&mut [f32]` - Smoothed destination plane.
/// - `(usize, usize)` - Plane `(width, height)`.
/// - `usize` - Tap dilation spacing.
fn b3_atrous_pass(
    src: &[f32],
    horiz: &mut [f32],
    dst: &mut [f32],
    dims: (usize, usize),
    dilation: usize,
) {
    let (w, h): (usize, usize) = dims;
    let d1: usize = dilation;
    let d2: usize = dilation * 2;
    let w_i32: i32 = w as i32;
    let h_i32: i32 = h as i32;
    let d_i32: i32 = dilation as i32;
    let left_end: usize = d2.min(w);
    let right_start: usize = w.saturating_sub(d2).max(left_end);
    horiz
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [f32])| {
            let row: &[f32] = &src[y * w..(y + 1) * w];
            for x in 0..left_end {
                let xi: i32 = x as i32;
                let m2: f32 = row[(xi - 2 * d_i32).clamp(0, w_i32 - 1) as usize];
                let m1: f32 = row[(xi - d_i32).clamp(0, w_i32 - 1) as usize];
                let p1: f32 = row[(xi + d_i32).clamp(0, w_i32 - 1) as usize];
                let p2: f32 = row[(xi + 2 * d_i32).clamp(0, w_i32 - 1) as usize];
                out_row[x] = B3_K0 * (m2 + p2) + B3_K1 * (m1 + p1) + B3_K2 * row[x];
            }
            for x in left_end..right_start {
                out_row[x] = B3_K0 * (row[x - d2] + row[x + d2])
                    + B3_K1 * (row[x - d1] + row[x + d1])
                    + B3_K2 * row[x];
            }
            for x in right_start..w {
                let xi: i32 = x as i32;
                let m2: f32 = row[(xi - 2 * d_i32).clamp(0, w_i32 - 1) as usize];
                let m1: f32 = row[(xi - d_i32).clamp(0, w_i32 - 1) as usize];
                let p1: f32 = row[(xi + d_i32).clamp(0, w_i32 - 1) as usize];
                let p2: f32 = row[(xi + 2 * d_i32).clamp(0, w_i32 - 1) as usize];
                out_row[x] = B3_K0 * (m2 + p2) + B3_K1 * (m1 + p1) + B3_K2 * row[x];
            }
        });
    dst.par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [f32])| {
            let yi: i32 = y as i32;
            let rm2: &[f32] = &horiz[(yi - 2 * d_i32).clamp(0, h_i32 - 1) as usize * w..][..w];
            let rm1: &[f32] = &horiz[(yi - d_i32).clamp(0, h_i32 - 1) as usize * w..][..w];
            let r0: &[f32] = &horiz[y * w..][..w];
            let rp1: &[f32] = &horiz[(yi + d_i32).clamp(0, h_i32 - 1) as usize * w..][..w];
            let rp2: &[f32] = &horiz[(yi + 2 * d_i32).clamp(0, h_i32 - 1) as usize * w..][..w];
            for x in 0..w {
                out_row[x] = B3_K0 * (rm2[x] + rp2[x]) + B3_K1 * (rm1[x] + rp1[x]) + B3_K2 * r0[x];
            }
        });
}

/// Estimates robust sky median and MAD sigma on a scalar plane.
///
/// # Arguments
///
/// - `&[f32]` - Scalar image plane.
///
/// # Returns
///
/// - `(f32, f32)` - Sky background median and robust noise standard deviation.
fn estimate_plane_sky(plane: &[f32]) -> (f32, f32) {
    if plane.is_empty() {
        return (0.0, 0.0);
    }
    let bg: f32 = ImageMath::quantile_plane_fast(plane, &[0.5])[0];
    let step: usize = (plane.len() / (SAMPLE_CAP * 4)).max(1);
    let mut devs: Vec<f32> = Vec::with_capacity((plane.len() / step) + 1);
    let mut idx: usize = 0;
    let max_f32: f64 = f64::from(f32::MAX);
    while idx < plane.len() {
        let v: f32 = plane[idx];
        if v.is_finite() {
            devs.push((f64::from(v) - f64::from(bg)).abs().min(max_f32) as f32);
        }
        idx += step;
    }
    if devs.is_empty() {
        return (0.0, 0.0);
    }
    let mad: f32 = ImageMath::quantile_plane_fast(&devs, &[0.5])[0];
    (bg, mad * MAD_TO_SIGMA)
}

/// Computes MAD-scaled standard deviation from a mutable sample buffer.
///
/// # Arguments
///
/// - `&mut [f32]` - Sample values partitioned in place.
///
/// # Returns
///
/// - `f32` - Robust MAD-scaled sigma.
fn robust_mad_f32(vals: &mut [f32]) -> f32 {
    if vals.is_empty() {
        return 0.0;
    }
    let med: f32 = ImageMath::quantile_plane_fast(vals, &[0.5])[0];
    let max_f32: f64 = f64::from(f32::MAX);
    for v in vals.iter_mut() {
        *v = (f64::from(*v) - f64::from(med)).abs().min(max_f32) as f32;
    }
    ImageMath::quantile_plane_fast(vals, &[0.5])[0] * MAD_TO_SIGMA
}

/// Computes 3x3 neighborhood minimum and maximum bounds per pixel.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane.
/// - `usize` - Plane width.
/// - `usize` - Plane height.
///
/// # Returns
///
/// - `(Vec<f32>, Vec<f32>)` - Local 3x3 minimum and maximum planes.
fn local_bounds_3x3(src: &[f32], w: usize, h: usize) -> (Vec<f32>, Vec<f32>) {
    let mut mins: Vec<f32> = vec![0.0; w * h];
    let mut maxs: Vec<f32> = vec![0.0; w * h];
    let last_x: usize = w - 1;
    let last_y: usize = h - 1;
    let strip: usize = (h / 16).clamp(8, 64);
    let chunk: usize = w * strip;
    mins.par_chunks_mut(chunk)
        .zip(maxs.par_chunks_mut(chunk))
        .enumerate()
        .for_each(
            |(si, (lo_blk, hi_blk)): (usize, (&mut [f32], &mut [f32]))| {
                let y_base: usize = si * strip;
                let rows_in_blk: usize = lo_blk.len() / w;
                for ry in 0..rows_in_blk {
                    let y: usize = y_base + ry;
                    let r0: &[f32] = &src[y.saturating_sub(1) * w..][..w];
                    let r1: &[f32] = &src[y * w..][..w];
                    let r2: &[f32] = &src[(y + 1).min(last_y) * w..][..w];
                    let lo_row: &mut [f32] = &mut lo_blk[ry * w..(ry + 1) * w];
                    let hi_row: &mut [f32] = &mut hi_blk[ry * w..(ry + 1) * w];
                    for x in 0..w {
                        let xm: usize = x.saturating_sub(1);
                        let xp: usize = (x + 1).min(last_x);
                        let lo: f32 = r0[xm]
                            .min(r0[x])
                            .min(r0[xp])
                            .min(r1[xm])
                            .min(r1[x])
                            .min(r1[xp])
                            .min(r2[xm])
                            .min(r2[x])
                            .min(r2[xp]);
                        let hi: f32 = r0[xm]
                            .max(r0[x])
                            .max(r0[xp])
                            .max(r1[xm])
                            .max(r1[x])
                            .max(r1[xp])
                            .max(r2[xm])
                            .max(r2[x])
                            .max(r2[xp]);
                        lo_row[x] = lo;
                        hi_row[x] = hi;
                    }
                }
            },
        );
    (mins, maxs)
}

/// Builds a dilated star-support halo mask around bright stellar sources via O(1) sliding counts.
///
/// # Arguments
///
/// - `&[f32]` - Observed scalar plane.
/// - `(usize, usize)` - Plane `(width, height)`.
/// - `(f32, f32)` - Global `(sky_bg, sky_noise)`.
/// - `usize` - Halo dilation radius in pixels.
///
/// # Returns
///
/// - `Vec<f32>` - `[0, 1]` halo protection weight map around bright stars.
fn build_star_ring_mask(
    obs: &[f32],
    dims: (usize, usize),
    sky: (f32, f32),
    radius: usize,
) -> Vec<f32> {
    let (w, h): (usize, usize) = dims;
    let (sky_bg, sky_noise): (f32, f32) = sky;
    let count: usize = w * h;
    let core_thresh: f32 = sky_bg + (sky_noise * 8.0).max(0.05);
    let rad: usize = radius.clamp(2, 10);
    let strip: usize = (h / 16).clamp(8, 64);
    let chunk: usize = w * strip;
    let mut horiz: Vec<u8> = vec![0; count];
    horiz
        .par_chunks_mut(chunk)
        .enumerate()
        .for_each(|(si, blk): (usize, &mut [u8])| {
            let y_base: usize = si * strip;
            let rows_in_blk: usize = blk.len() / w;
            for ry in 0..rows_in_blk {
                let row: &[f32] = &obs[(y_base + ry) * w..(y_base + ry + 1) * w];
                let out_row: &mut [u8] = &mut blk[ry * w..(ry + 1) * w];
                let mut active_cnt: usize = 0;
                let init_end: usize = rad.min(w - 1);
                for &v in &row[..=init_end] {
                    if v > core_thresh {
                        active_cnt += 1;
                    }
                }
                for (x, slot) in out_row.iter_mut().enumerate() {
                    if active_cnt > 0 {
                        *slot = 1;
                    }
                    if x >= rad && row[x - rad] > core_thresh {
                        active_cnt -= 1;
                    }
                    let next_r: usize = x + rad + 1;
                    if next_r < w && row[next_r] > core_thresh {
                        active_cnt += 1;
                    }
                }
            }
        });
    let mut mask: Vec<f32> = vec![0.0; count];
    mask.par_chunks_mut(chunk)
        .enumerate()
        .for_each(|(si, blk): (usize, &mut [f32])| {
            let y_base: usize = si * strip;
            let rows_in_blk: usize = blk.len() / w;
            for ry in 0..rows_in_blk {
                let y: usize = y_base + ry;
                let y0: usize = y.saturating_sub(rad);
                let y1: usize = (y + rad).min(h - 1);
                let out_row: &mut [f32] = &mut blk[ry * w..(ry + 1) * w];
                for py in y0..=y1 {
                    let h_row: &[u8] = &horiz[py * w..(py + 1) * w];
                    for x in 0..w {
                        if h_row[x] != 0 {
                            out_row[x] = 1.0;
                        }
                    }
                }
            }
        });
    mask
}
