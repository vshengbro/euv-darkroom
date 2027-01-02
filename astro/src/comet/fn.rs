use super::*;

/// Performs dual-pass star-aligned and comet-aligned stacking then merges both sharp layers.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Ordered sequence of linear frames.
/// - `&CometOptions` - Per-frame comet motion vector and rejection settings.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Combined image with sharp stars and sharp comet.
pub(crate) fn stack_comet(
    frames: &[&Rgba32FImage],
    options: &CometOptions,
) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = registration::validate_frames(frames)?;
    let vx: f32 = options.get_velocity_dx();
    let vy: f32 = options.get_velocity_dy();
    if !vx.is_finite() || !vy.is_finite() {
        return Err(String::from(VELOCITY_ERROR));
    }
    let kappa: f32 = options.get_kappa();
    if !kappa.is_finite() || !(0.5..=10.0).contains(&kappa) {
        return Err(String::from(KAPPA_RANGE_ERROR));
    }
    let mut star_opts: StackOptions = StackOptions::default();
    star_opts
        .set_registration(options.get_registration())
        .set_combine(options.get_combine())
        .set_keep(1.0)
        .set_local(false)
        .set_kappa_low(kappa)
        .set_kappa_high(kappa);
    let star_result: StackResult = registration::stack_frames(frames, &star_opts, None, None)?;
    if frames.len() < 2 || (vx.abs() < 1.0e-5 && vy.abs() < 1.0e-5) {
        return Ok(star_result.into_image());
    }
    let star_offsets: &[Offset] = star_result.get_offsets();
    let comet_warped: Vec<Rgba32FImage> = frames
        .par_iter()
        .enumerate()
        .map(|(idx, frame): (usize, &&Rgba32FImage)| {
            let base: Offset = star_offsets[idx];
            let shifted: Offset = Offset {
                dx: base.get_dx() + vx * idx as f32,
                dy: base.get_dy() + vy * idx as f32,
                rotation: base.get_rotation(),
            };
            registration::warp_global(frame, shifted, ResampleFilter::Bilinear)
        })
        .collect();
    let comet_refs: Vec<&Rgba32FImage> = comet_warped.iter().collect();
    let mut comet_opts: StackOptions = StackOptions::default();
    comet_opts
        .set_registration(Registration::None)
        .set_combine(options.get_combine())
        .set_keep(1.0)
        .set_local(false)
        .set_kappa_low(kappa)
        .set_kappa_high(kappa);
    let comet_stack: Rgba32FImage =
        registration::stack_frames(&comet_refs, &comet_opts, None, None)?.into_image();
    let sky: [f32; 3] = estimate_median_rgb(&comet_stack);
    let mut output: Rgba32FImage = star_result.into_image();
    let count: usize = width as usize * height as usize;
    let dst_pixels: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count];
    let comet_pixels: &[[f32; 4]] = &comet_stack.as_raw().as_chunks::<4>().0[..count];
    dst_pixels
        .par_iter_mut()
        .zip(comet_pixels.par_iter())
        .for_each(|(dst, comet_px): (&mut [f32; 4], &[f32; 4])| {
            let alpha: f32 = comet_px[3].clamp(0.0, 1.0);
            if alpha <= 0.0 {
                return;
            }
            for ch in 0..3 {
                let excess: f32 = (comet_px[ch] - sky[ch]).max(0.0) * alpha;
                dst[ch] = (dst[ch] + excess).max(comet_px[ch]);
            }
            dst[3] = dst[3].max(alpha);
        });
    Ok(output)
}

/// Stacks a moving comet using per-frame starless extraction and ephemeris timestamps.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Timestamped sequence of linear frames.
/// - `&CometEphemerisOptions` - Timestamps, ephemeris rates, target epoch, starless and blend settings.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Trail-free sharp comet recomposed with sharp stationary stars.
pub(crate) fn stack_comet_ephemeris(
    frames: &[&Rgba32FImage],
    options: &CometEphemerisOptions,
) -> Result<Rgba32FImage, String> {
    let _dims: (u32, u32) = registration::validate_frames(frames)?;
    let timestamps: &[f32] = options.get_timestamps_sec();
    let ts_invalid: bool =
        timestamps.len() != frames.len() || timestamps.iter().any(|t: &f32| !t.is_finite());
    if ts_invalid {
        return Err(String::from(EPHEMERIS_TIMESTAMPS_ERROR));
    }
    let rate_dx: f32 = options.get_rate_dx_per_sec();
    let rate_dy: f32 = options.get_rate_dy_per_sec();
    if !rate_dx.is_finite() || !rate_dy.is_finite() {
        return Err(String::from(VELOCITY_ERROR));
    }
    let kappa: f32 = options.get_kappa();
    if !kappa.is_finite() || !(0.5..=10.0).contains(&kappa) {
        return Err(String::from(KAPPA_RANGE_ERROR));
    }
    let t_ref: f32 = match options.try_get_epoch_sec() {
        Some(epoch) => {
            if !epoch.is_finite() {
                return Err(String::from(EPOCH_ERROR));
            }
            epoch
        }
        None => {
            let mut t_min: f32 = f32::INFINITY;
            let mut t_max: f32 = f32::NEG_INFINITY;
            for &t in timestamps {
                t_min = t_min.min(t);
                t_max = t_max.max(t);
            }
            0.5 * (t_min + t_max)
        }
    };
    let mut star_opts: StackOptions = StackOptions::default();
    star_opts
        .set_registration(options.get_registration())
        .set_combine(options.get_combine())
        .set_keep(1.0)
        .set_local(false)
        .set_kappa_low(kappa)
        .set_kappa_high(kappa);
    let star_result: StackResult = registration::stack_frames(frames, &star_opts, None, None)?;
    if frames.len() < 2 {
        return Ok(star_result.into_image());
    }
    let star_offsets: Vec<Offset> = star_result.get_offsets().to_vec();
    let star_stack: Rgba32FImage = star_result.into_image();
    let starless_opts: StarlessOptions = options.get_starless();
    let (_stack_starless, stars_only): (Rgba32FImage, Rgba32FImage) =
        starless::extract_starless(&star_stack, &starless_opts)?;
    let comet_warped: Vec<Rgba32FImage> = frames
        .par_iter()
        .enumerate()
        .map(|(idx, frame): (usize, &&Rgba32FImage)| {
            let (sl_frame, _frame_stars): (Rgba32FImage, Rgba32FImage) =
                starless::extract_starless(frame, &starless_opts)?;
            let base: Offset = star_offsets[idx];
            let dt: f32 = timestamps[idx] - t_ref;
            let cdx: f32 = rate_dx * dt;
            let cdy: f32 = rate_dy * dt;
            let (sin_r, cos_r): (f32, f32) = base.get_rotation().sin_cos();
            let shifted: Offset = Offset {
                dx: base.get_dx() + cos_r * cdx - sin_r * cdy,
                dy: base.get_dy() + sin_r * cdx + cos_r * cdy,
                rotation: base.get_rotation(),
            };
            Ok(registration::warp_global(
                &sl_frame,
                shifted,
                ResampleFilter::Bilinear,
            ))
        })
        .collect::<Result<Vec<Rgba32FImage>, String>>()?;
    let comet_refs: Vec<&Rgba32FImage> = comet_warped.iter().collect();
    let mut comet_opts: StackOptions = StackOptions::default();
    comet_opts
        .set_registration(Registration::None)
        .set_combine(options.get_combine())
        .set_keep(1.0)
        .set_local(false)
        .set_kappa_low(kappa)
        .set_kappa_high(kappa);
    let comet_stack: Rgba32FImage =
        registration::stack_frames(&comet_refs, &comet_opts, None, None)?.into_image();
    starless::recompose_stars(&comet_stack, &stars_only, options.get_recompose_mode(), 1.0)
}

/// Estimates a stratified per-channel median sky background of one image.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear source image.
///
/// # Returns
///
/// - `[f32; 3]` - Per-channel sky background median.
fn estimate_median_rgb(image: &Rgba32FImage) -> [f32; 3] {
    let total: usize = image.width() as usize * image.height() as usize;
    let pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..total];
    let step: usize = (total / SKY_SAMPLE_LIMIT).max(1);
    let mut ch_vals: [Vec<f64>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut i: usize = 0;
    while i < total {
        let p: [f32; 4] = pixels[i];
        if p[3] > 0.5 && p[0].is_finite() && p[1].is_finite() && p[2].is_finite() {
            ch_vals[0].push(f64::from(p[0]));
            ch_vals[1].push(f64::from(p[1]));
            ch_vals[2].push(f64::from(p[2]));
        }
        i += step;
    }
    let mut out: [f32; 3] = [0.0; 3];
    for ch in 0..3 {
        if !ch_vals[ch].is_empty() {
            out[ch] = combine::median(&mut ch_vals[ch]) as f32;
        }
    }
    out
}
