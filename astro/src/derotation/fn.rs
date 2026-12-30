use super::*;

/// Projects timestamped planetary frames onto a common sphere epoch and combines them.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Planetary frames in capture order.
/// - `&DerotationOptions` - Timestamps, sidereal period, axial tilt, softness and combiner.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Derotated linear planetary stack.
pub(crate) fn derotate_planet(
    frames: &[&Rgba32FImage],
    options: &DerotationOptions,
) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = registration::validate_frames(frames)?;
    let timestamps: &[f32] = options.get_timestamps_sec();
    if timestamps.len() != frames.len() {
        return Err(String::from(TIMESTAMPS_ERROR));
    }
    if timestamps.iter().any(|t: &f32| !t.is_finite()) {
        return Err(String::from(TIMESTAMPS_ERROR));
    }
    let period: f32 = options.get_rotation_period_sec();
    if !period.is_finite() || period.abs() < 1.0e-3 {
        return Err(String::from(PERIOD_ERROR));
    }
    let tilt: f32 = options.get_axial_tilt_rad();
    if !tilt.is_finite() {
        return Err(String::from(TILT_ERROR));
    }
    let softness: f32 = options.get_limb_softness();
    if !softness.is_finite() || !(0.0..=0.5).contains(&softness) {
        return Err(String::from(SOFTNESS_ERROR));
    }
    let discs: Vec<(f32, f32, f32)> = frames
        .par_iter()
        .map(|frame: &&Rgba32FImage| {
            registration::planet_center_and_radius(frame)
                .filter(|(_, _, r): &(f32, f32, f32)| *r >= MIN_RADIUS)
                .ok_or_else(|| String::from(DISC_ERROR))
        })
        .collect::<Result<Vec<(f32, f32, f32)>, String>>()?;
    let (cx0, cy0, r0): (f32, f32, f32) = discs[0];
    let t0: f32 = timestamps[0];
    let (sin_t, cos_t): (f32, f32) = tilt.sin_cos();
    let derotated: Vec<Rgba32FImage> = frames
        .par_iter()
        .enumerate()
        .map(|(idx, frame): (usize, &&Rgba32FImage)| {
            let (cxi, cyi, ri): (f32, f32, f32) = discs[idx];
            let d_lon: f32 = TAU * (timestamps[idx] - t0) / period;
            if idx == 0 || d_lon.abs() < 1.0e-7 {
                return (*frame).clone();
            }
            let (sin_l, cos_l): (f32, f32) = d_lon.sin_cos();
            let mut warped: Rgba32FImage = Rgba32FImage::new(width, height);
            let stride: usize = width as usize * 4;
            warped.as_mut().par_chunks_mut(stride).enumerate().for_each(
                |(y, row): (usize, &mut [f32])| {
                    let dy: f32 = (y as f32 + 0.5 - cy0) / r0;
                    for x in 0..width as usize {
                        let dx: f32 = (x as f32 + 0.5 - cx0) / r0;
                        let r2: f32 = dx * dx + dy * dy;
                        let pixel: [f32; 4] = if r2 >= 1.0 {
                            let sx: f32 = x as f32 + (cxi - cx0);
                            let sy: f32 = y as f32 + (cyi - cy0);
                            Resampler::sample(frame, sx, sy, ResampleFilter::Bicubic, false)
                        } else {
                            let u: f32 = cos_t * dx + sin_t * dy;
                            let v: f32 = -sin_t * dx + cos_t * dy;
                            let z: f32 = (1.0 - r2).max(0.0).sqrt();
                            let u_rot: f32 = u * cos_l + z * sin_l;
                            let z_rot: f32 = -u * sin_l + z * cos_l;
                            if z_rot <= 0.0 {
                                [0.0; 4]
                            } else {
                                let dx_rot: f32 = cos_t * u_rot - sin_t * v;
                                let dy_rot: f32 = sin_t * u_rot + cos_t * v;
                                let sx: f32 = cxi + dx_rot * ri - 0.5;
                                let sy: f32 = cyi + dy_rot * ri - 0.5;
                                let mut s: [f32; 4] = Resampler::sample(
                                    frame,
                                    sx,
                                    sy,
                                    ResampleFilter::Bicubic,
                                    false,
                                );
                                if softness > 0.0 && z_rot < softness {
                                    let t: f32 = (z_rot / softness).clamp(0.0, 1.0);
                                    let fade: f32 = t * t * (3.0 - 2.0 * t);
                                    s[3] *= fade;
                                }
                                s
                            }
                        };
                        row[x * 4..x * 4 + 4].copy_from_slice(&pixel);
                    }
                },
            );
            warped
        })
        .collect();
    let refs: Vec<&Rgba32FImage> = derotated.iter().collect();
    let mut stack_opts: StackOptions = StackOptions::default();
    stack_opts
        .set_registration(Registration::None)
        .set_combine(options.get_combine())
        .set_keep(1.0)
        .set_local(false);
    Ok(registration::stack_frames(&refs, &stack_opts, None, None)?.into_image())
}
