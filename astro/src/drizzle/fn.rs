use super::*;

/// Reconstructs a supersampled linear image by projecting shrunken registered pixel drops.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Input frames of identical dimensions.
/// - `&DrizzleOptions` - Scale factor, drop fraction, registration and normalization settings.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Supersampled linear straight-alpha image.
pub(crate) fn drizzle_frames(
    frames: &[&Rgba32FImage],
    options: &DrizzleOptions,
) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = registration::validate_frames(frames)?;
    let scale: u32 = options.get_scale();
    if !(1..=3).contains(&scale) {
        return Err(String::from(SCALE_ERROR));
    }
    let drop_frac: f32 = options.get_drop_fraction();
    if !drop_frac.is_finite() || !(0.1..=1.0).contains(&drop_frac) {
        return Err(String::from(DROP_ERROR));
    }
    let out_w: u32 = width.saturating_mul(scale);
    let out_h: u32 = height.saturating_mul(scale);
    if u64::from(out_w) * u64::from(out_h) > MAX_DRIZZLE_PIXELS {
        return Err(String::from(SIZE_LIMIT_ERROR));
    }
    let offsets: Vec<Offset> = registration::measure_global_offsets(
        frames,
        options.get_registration(),
        StackOptions::default().get_search_radius(),
    )?;
    let sky_adj: Vec<([f32; 3], [f32; 3])> =
        registration::compute_sky_adjustments(frames, options.get_sky_norm());
    let scale_f: f64 = f64::from(scale);
    let half_out: f64 = 0.5 / scale_f;
    let half_drop: f64 = 0.5 * f64::from(drop_frac);
    let cx: f64 = f64::from(width) * 0.5;
    let cy: f64 = f64::from(height) * 0.5;
    let w_i64: i64 = i64::from(width);
    let h_i64: i64 = i64::from(height);
    let w_usize: usize = width as usize;
    let out_w_usize: usize = out_w as usize;
    let transforms: Vec<[f64; 4]> = offsets
        .iter()
        .map(|off: &Offset| {
            let (sin, cos): (f64, f64) = f64::from(off.get_rotation()).sin_cos();
            [f64::from(off.get_dx()), f64::from(off.get_dy()), sin, cos]
        })
        .collect();
    let mut output: Rgba32FImage = Rgba32FImage::new(out_w, out_h);
    let out_pixels: &mut [[f32; 4]] = output.as_mut().as_chunks_mut::<4>().0;
    out_pixels
        .par_chunks_exact_mut(out_w_usize)
        .enumerate()
        .for_each(|(oy, row): (usize, &mut [[f32; 4]])| {
            let ry_c: f64 = (oy as f64 + 0.5) / scale_f;
            let uy: f64 = ry_c - cy;
            let mut drops: Vec<[f64; 5]> = Vec::with_capacity(frames.len() * 2);
            let mut scratch: Vec<f64> = Vec::with_capacity(frames.len() * 2);
            for (ox, dst) in row.iter_mut().enumerate() {
                drops.clear();
                let rx_c: f64 = (ox as f64 + 0.5) / scale_f;
                let ux: f64 = rx_c - cx;
                for (idx, frame) in frames.iter().enumerate() {
                    let [dx, dy, sin, cos]: [f64; 4] = transforms[idx];
                    let (slope, bias): ([f32; 3], [f32; 3]) = sky_adj[idx];
                    let raw: &[f32] = frame.as_raw().as_slice();
                    let sx_c: f64 = cx + dx + cos * ux - sin * uy;
                    let sy_c: f64 = cy + dy + sin * ux + cos * uy;
                    let rot_half: f64 = half_out * (cos.abs() + sin.abs());
                    let search: f64 = half_drop + rot_half;
                    let ix0: i64 = (sx_c - search - 0.5).floor().max(0.0) as i64;
                    let ix1: i64 = (sx_c + search - 0.5).ceil().min((w_i64 - 1) as f64) as i64;
                    let iy0: i64 = (sy_c - search - 0.5).floor().max(0.0) as i64;
                    let iy1: i64 = (sy_c + search - 0.5).ceil().min((h_i64 - 1) as f64) as i64;
                    for sy in iy0..=iy1 {
                        let dy_src: f64 = (sy as f64 + 0.5) - sy_c;
                        let oy_span: f64 = ((dy_src + half_drop).min(rot_half)
                            - (dy_src - half_drop).max(-rot_half))
                        .max(0.0);
                        if oy_span <= 0.0 {
                            continue;
                        }
                        let row_off: usize = sy as usize * w_usize;
                        for sx in ix0..=ix1 {
                            let dx_src: f64 = (sx as f64 + 0.5) - sx_c;
                            let ox_span: f64 = ((dx_src + half_drop).min(rot_half)
                                - (dx_src - half_drop).max(-rot_half))
                            .max(0.0);
                            if ox_span <= 0.0 {
                                continue;
                            }
                            let idx: usize = (row_off + sx as usize) * 4;
                            let alpha: f64 = f64::from(raw[idx + 3].clamp(0.0, 1.0));
                            if alpha <= 0.0 {
                                continue;
                            }
                            let area: f64 = ox_span * oy_span * scale_f * scale_f;
                            let r: f64 = f64::from(raw[idx] * slope[0] + bias[0]);
                            let g: f64 = f64::from(raw[idx + 1] * slope[1] + bias[1]);
                            let b: f64 = f64::from(raw[idx + 2] * slope[2] + bias[2]);
                            drops.push([r, g, b, area * alpha, area]);
                        }
                    }
                }
                if drops.is_empty() {
                    *dst = [0.0; 4];
                    continue;
                }
                let mut sum_r: f64 = 0.0;
                let mut sum_g: f64 = 0.0;
                let mut sum_b: f64 = 0.0;
                let mut sum_w: f64 = 0.0;
                let mut sum_area: f64 = 0.0;
                if drops.len() >= 4 {
                    scratch.clear();
                    scratch.extend(
                        drops
                            .iter()
                            .map(|d: &[f64; 5]| 0.2126 * d[0] + 0.7152 * d[1] + 0.0722 * d[2]),
                    );
                    let med: f64 = combine::median(&mut scratch);
                    for v in &mut scratch {
                        *v = (*v - med).abs();
                    }
                    let sigma: f64 = combine::median(&mut scratch) * DRIZZLE_MAD_SIGMA;
                    let bound: f64 = (DRIZZLE_REJECT_KAPPA * sigma).max(1.0e-5);
                    for d in &drops {
                        let luma: f64 = 0.2126 * d[0] + 0.7152 * d[1] + 0.0722 * d[2];
                        if (luma - med).abs() <= bound {
                            sum_r += d[0] * d[3];
                            sum_g += d[1] * d[3];
                            sum_b += d[2] * d[3];
                            sum_w += d[3];
                            sum_area += d[4];
                        }
                    }
                }
                if sum_w <= WEIGHT_EPSILON {
                    for d in &drops {
                        sum_r += d[0] * d[3];
                        sum_g += d[1] * d[3];
                        sum_b += d[2] * d[3];
                        sum_w += d[3];
                        sum_area += d[4];
                    }
                }
                if sum_w > WEIGHT_EPSILON && sum_area > WEIGHT_EPSILON {
                    *dst = [
                        (sum_r / sum_w) as f32,
                        (sum_g / sum_w) as f32,
                        (sum_b / sum_w) as f32,
                        (sum_w / sum_area).clamp(0.0, 1.0) as f32,
                    ];
                } else {
                    *dst = [0.0; 4];
                }
            }
        });
    Ok(output)
}
