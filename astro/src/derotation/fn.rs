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

/// Projects timestamped planetary frames onto an oblate spheroid at a target mid-epoch.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Planetary frames in capture order.
/// - `&OblateDerotationOptions` - Timestamps, target epoch, period, tilt, sub-Earth latitude and flattening.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Oblate mid-epoch derotated planetary stack.
pub(crate) fn derotate_planet_oblate(
    frames: &[&Rgba32FImage],
    options: &OblateDerotationOptions,
) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = registration::validate_frames(frames)?;
    let timestamps: &[f32] = options.get_timestamps_sec();
    let ts_invalid: bool =
        timestamps.len() != frames.len() || timestamps.iter().any(|t: &f32| !t.is_finite());
    if ts_invalid {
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
    let sub_earth: f32 = options.get_sub_earth_lat_rad();
    if !sub_earth.is_finite() || sub_earth.abs() > MAX_SUB_EARTH_LAT {
        return Err(String::from(SUB_EARTH_ERROR));
    }
    let flattening: f32 = options.get_flattening();
    if !flattening.is_finite() || !(0.0..=0.3).contains(&flattening) {
        return Err(String::from(FLATTENING_ERROR));
    }
    let softness: f32 = options.get_limb_softness();
    if !softness.is_finite() || !(0.0..=0.5).contains(&softness) {
        return Err(String::from(SOFTNESS_ERROR));
    }
    let target_epoch: f32 = match options.try_get_target_epoch_sec() {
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
    let q: f32 = 1.0 - flattening;
    let inv_q2: f32 = 1.0 / (q * q);
    let (sin_t, cos_t): (f32, f32) = tilt.sin_cos();
    let (sin_b, cos_b): (f32, f32) = sub_earth.sin_cos();
    let q_proj: f32 = (q * q * cos_b * cos_b + sin_b * sin_b).sqrt().max(0.5);
    let discs: Vec<(f32, f32, f32)> = frames
        .par_iter()
        .map(|frame: &&Rgba32FImage| {
            oblate_center_and_radius(frame, (sin_t, cos_t), q_proj)
                .filter(|(_, _, r): &(f32, f32, f32)| *r >= MIN_RADIUS)
                .ok_or_else(|| String::from(DISC_ERROR))
        })
        .collect::<Result<Vec<(f32, f32, f32)>, String>>()?;
    let mut ref_idx: usize = 0;
    let mut best_dt: f32 = f32::INFINITY;
    for (idx, &t) in timestamps.iter().enumerate() {
        let dt: f32 = (t - target_epoch).abs();
        if dt < best_dt {
            best_dt = dt;
            ref_idx = idx;
        }
    }
    let (cx_ref, cy_ref, r_ref): (f32, f32, f32) = discs[ref_idx];
    let quad_a: f32 = cos_b * cos_b + sin_b * sin_b * inv_q2;
    let quad_b_coeff: f32 = 2.0 * sin_b * cos_b * (inv_q2 - 1.0);
    let quad_c_v: f32 = cos_b * cos_b * inv_q2 + sin_b * sin_b;
    let derotated: Vec<Rgba32FImage> = frames
        .par_iter()
        .enumerate()
        .map(|(idx, frame): (usize, &&Rgba32FImage)| {
            let (cxi, cyi, ri): (f32, f32, f32) = discs[idx];
            let d_lon: f32 = TAU * (timestamps[idx] - target_epoch) / period;
            let same_center: bool = (cxi - cx_ref).abs() < 1.0e-4 && (cyi - cy_ref).abs() < 1.0e-4;
            if d_lon.abs() < 1.0e-7 && same_center && (ri - r_ref).abs() < 1.0e-4 {
                return (*frame).clone();
            }
            let (sin_l, cos_l): (f32, f32) = d_lon.sin_cos();
            let mut warped: Rgba32FImage = Rgba32FImage::new(width, height);
            let stride: usize = width as usize * 4;
            warped.as_mut().par_chunks_mut(stride).enumerate().for_each(
                |(y, row): (usize, &mut [f32])| {
                    let dy: f32 = (y as f32 + 0.5 - cy_ref) / r_ref;
                    for x in 0..width as usize {
                        let dx: f32 = (x as f32 + 0.5 - cx_ref) / r_ref;
                        let u: f32 = cos_t * dx + sin_t * dy;
                        let v: f32 = -sin_t * dx + cos_t * dy;
                        let quad_b: f32 = quad_b_coeff * v;
                        let quad_c: f32 = u * u + quad_c_v * v * v - 1.0;
                        let disc_val: f32 = quad_b * quad_b - 4.0 * quad_a * quad_c;
                        let pixel: [f32; 4] = if disc_val <= 0.0 {
                            let sx: f32 = x as f32 + (cxi - cx_ref);
                            let sy: f32 = y as f32 + (cyi - cy_ref);
                            Resampler::sample(frame, sx, sy, ResampleFilter::Bicubic, false)
                        } else {
                            let z_cam: f32 = (-quad_b + disc_val.sqrt()) / (2.0 * quad_a);
                            let px: f32 = u;
                            let py: f32 = v * cos_b + z_cam * sin_b;
                            let pz: f32 = -v * sin_b + z_cam * cos_b;
                            let rx: f32 = px * cos_l + pz * sin_l;
                            let ry: f32 = py;
                            let rz: f32 = -px * sin_l + pz * cos_l;
                            let n_y: f32 = ry * inv_q2;
                            let n_norm: f32 =
                                (rx * rx + n_y * n_y + rz * rz).sqrt().max(OBLATE_EPSILON);
                            let mu: f32 = (n_y * sin_b + rz * cos_b) / n_norm;
                            if mu <= 0.0 {
                                [0.0; 4]
                            } else {
                                let u_rot: f32 = rx;
                                let v_rot: f32 = ry * cos_b - rz * sin_b;
                                let dx_rot: f32 = cos_t * u_rot - sin_t * v_rot;
                                let dy_rot: f32 = sin_t * u_rot + cos_t * v_rot;
                                let sx: f32 = cxi + dx_rot * ri - 0.5;
                                let sy: f32 = cyi + dy_rot * ri - 0.5;
                                let mut s: [f32; 4] = Resampler::sample(
                                    frame,
                                    sx,
                                    sy,
                                    ResampleFilter::Bicubic,
                                    false,
                                );
                                if softness > 0.0 && mu < softness {
                                    let t: f32 = (mu / softness).clamp(0.0, 1.0);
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

/// Estimates an oblate planetary disc centroid and equatorial radius invariant to surface albedo spots.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Planetary input frame.
/// - `(f32, f32)` - Precomputed `(sin, cos)` of the spin-axis tilt angle.
/// - `f32` - Projected polar-to-equatorial axis ratio `q_proj`.
///
/// # Returns
///
/// - `Option<(f32, f32, f32)>` - Disc center `(cx, cy)` and equatorial radius `r_eq` in pixels.
fn oblate_center_and_radius(
    image: &Rgba32FImage,
    tilt_sc: (f32, f32),
    q_proj: f32,
) -> Option<(f32, f32, f32)> {
    let (width, height): (u32, u32) = image.dimensions();
    let count: usize = width as usize * height as usize;
    let pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..count];
    let mut minimum: f32 = f32::INFINITY;
    let mut maximum: f32 = f32::NEG_INFINITY;
    for p in pixels {
        let val: f32 = p[3].clamp(0.0, 1.0) * (0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]);
        minimum = minimum.min(val);
        maximum = maximum.max(val);
    }
    let span: f32 = maximum - minimum;
    if !span.is_finite() || span < OBLATE_EPSILON {
        return None;
    }
    let threshold: f32 = minimum + span * DISC_THRESHOLD_FRAC;
    let (sin_t, cos_t): (f32, f32) = tilt_sc;
    let inv_q2: f64 = 1.0 / (f64::from(q_proj) * f64::from(q_proj));
    let mut cx: f32 = width as f32 * 0.5;
    let mut cy: f32 = height as f32 * 0.5;
    let mut r_eq: f32 = width.min(height) as f32 * 0.5;
    for _ in 0..4 {
        let ap_sq: f32 = (r_eq * 1.8).powi(2);
        let mut mx: f64 = 0.0;
        let mut my: f64 = 0.0;
        let mut area: f64 = 0.0;
        for y in 0..height as usize {
            let dy: f32 = y as f32 + 0.5 - cy;
            let row_off: usize = y * width as usize;
            for x in 0..width as usize {
                let dx: f32 = x as f32 + 0.5 - cx;
                if dx * dx + dy * dy > ap_sq {
                    continue;
                }
                let p: [f32; 4] = pixels[row_off + x];
                let val: f32 =
                    p[3].clamp(0.0, 1.0) * (0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]);
                if val >= threshold {
                    mx += x as f64 + 0.5;
                    my += y as f64 + 0.5;
                    area += 1.0;
                }
            }
        }
        if area < 4.0 {
            return None;
        }
        cx = (mx / area) as f32;
        cy = (my / area) as f32;
        let mut ell_var: f64 = 0.0;
        let mut ell_area: f64 = 0.0;
        for y in 0..height as usize {
            let dy: f32 = y as f32 + 0.5 - cy;
            let row_off: usize = y * width as usize;
            for x in 0..width as usize {
                let dx: f32 = x as f32 + 0.5 - cx;
                if dx * dx + dy * dy > ap_sq {
                    continue;
                }
                let p: [f32; 4] = pixels[row_off + x];
                let val: f32 =
                    p[3].clamp(0.0, 1.0) * (0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]);
                if val >= threshold {
                    let u: f64 = f64::from(cos_t * dx + sin_t * dy);
                    let v: f64 = f64::from(-sin_t * dx + cos_t * dy);
                    ell_var += u * u + v * v * inv_q2;
                    ell_area += 1.0;
                }
            }
        }
        if ell_area < 4.0 {
            return None;
        }
        r_eq = ((ell_var / ell_area * 2.0).sqrt() as f32).max(1.0);
    }
    Some((cx, cy, r_eq))
}
