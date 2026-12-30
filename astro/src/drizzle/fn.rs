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
    if !(2..=3).contains(&scale) {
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
    let half_drop: f64 = 0.5 * f64::from(drop_frac) * scale_f;
    let cx: f64 = f64::from(width) * 0.5;
    let cy: f64 = f64::from(height) * 0.5;
    let out_w_usize: usize = out_w as usize;
    let out_h_usize: usize = out_h as usize;
    let out_len: usize = out_w_usize * out_h_usize;
    let mut accum: Vec<[f64; 5]> = vec![[0.0; 5]; out_len];
    for (idx, frame) in frames.iter().enumerate() {
        let off: Offset = offsets[idx];
        let (slope, bias): ([f32; 3], [f32; 3]) = sky_adj[idx];
        let (sin, cos): (f64, f64) = f64::from(off.get_rotation()).sin_cos();
        let dx: f64 = f64::from(off.get_dx());
        let dy: f64 = f64::from(off.get_dy());
        for sy in 0..height {
            for sx in 0..width {
                let pixel: [f32; 4] = frame.get_pixel(sx, sy).0;
                let alpha: f64 = f64::from(pixel[3].clamp(0.0, 1.0));
                if alpha <= 0.0 {
                    continue;
                }
                let tx: f64 = f64::from(sx) + 0.5 - dx - cx;
                let ty: f64 = f64::from(sy) + 0.5 - dy - cy;
                let rx: f64 = cx + cos * tx + sin * ty;
                let ry: f64 = cy - sin * tx + cos * ty;
                let ox_center: f64 = rx * scale_f;
                let oy_center: f64 = ry * scale_f;
                let x0: f64 = ox_center - half_drop;
                let x1: f64 = ox_center + half_drop;
                let y0: f64 = oy_center - half_drop;
                let y1: f64 = oy_center + half_drop;
                let ix0: i64 = x0.floor() as i64;
                let ix1: i64 = x1.ceil() as i64;
                let iy0: i64 = y0.floor() as i64;
                let iy1: i64 = y1.ceil() as i64;
                let r: f64 = f64::from(pixel[0] * slope[0] + bias[0]);
                let g: f64 = f64::from(pixel[1] * slope[1] + bias[1]);
                let b: f64 = f64::from(pixel[2] * slope[2] + bias[2]);
                for oy in iy0.max(0)..iy1.min(out_h_usize as i64) {
                    let wy: f64 = (y1.min((oy + 1) as f64) - y0.max(oy as f64)).max(0.0);
                    if wy <= 0.0 {
                        continue;
                    }
                    let row_base: usize = oy as usize * out_w_usize;
                    for ox in ix0.max(0)..ix1.min(out_w_usize as i64) {
                        let wx: f64 = (x1.min((ox + 1) as f64) - x0.max(ox as f64)).max(0.0);
                        let area: f64 = wx * wy;
                        if area <= 0.0 {
                            continue;
                        }
                        let w: f64 = area * alpha;
                        let slot: &mut [f64; 5] = &mut accum[row_base + ox as usize];
                        slot[0] += r * w;
                        slot[1] += g * w;
                        slot[2] += b * w;
                        slot[3] += w;
                        slot[4] += area;
                    }
                }
            }
        }
    }
    let mut output: Rgba32FImage = Rgba32FImage::new(out_w, out_h);
    let out_pixels: &mut [[f32; 4]] = output.as_mut().as_chunks_mut::<4>().0;
    out_pixels.par_iter_mut().zip(accum.par_iter()).for_each(
        |(dst, slot): (&mut [f32; 4], &[f64; 5])| {
            if slot[3] > WEIGHT_EPSILON && slot[4] > WEIGHT_EPSILON {
                *dst = [
                    (slot[0] / slot[3]) as f32,
                    (slot[1] / slot[3]) as f32,
                    (slot[2] / slot[3]) as f32,
                    (slot[3] / slot[4]).clamp(0.0, 1.0) as f32,
                ];
            } else {
                *dst = [0.0; 4];
            }
        },
    );
    Ok(output)
}
