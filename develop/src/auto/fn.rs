use super::*;

/// Normalize a 3-channel illuminant estimate to unit channel mean.
///
/// # Arguments
///
/// - `[f64; 3]` - Raw RGB channel statistics.
///
/// # Returns
///
/// - `Option<[f64; 3]>` - Unit-mean RGB illuminant estimate if positive and finite.
pub(crate) fn normalize_illuminant(rgb: [f64; 3]) -> Option<[f64; 3]> {
    let min_val: f64 = f64::from(EPSILON) * 1.0e-6;
    if !rgb.iter().all(|v: &f64| v.is_finite() && *v > min_val) {
        return None;
    }
    let mean: f64 = (rgb[0] + rgb[1] + rgb[2]) / 3.0;
    if mean <= min_val || !mean.is_finite() {
        return None;
    }
    Some([rgb[0] / mean, rgb[1] / mean, rgb[2] / mean])
}

/// Extract a downsampled perceptual luminance plane and validity mask (`<= 256` max edge) for horizon tilt estimation.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source linear RGBA32F image.
///
/// # Returns
///
/// - `(Vec<f32>, Vec<u8>, usize, usize)` - Compressed luminance plane, validity flags, working width, and working height.
pub(crate) fn horizon_downsampled_luma(image: &Rgba32FImage) -> (Vec<f32>, Vec<u8>, usize, usize) {
    let (w, h): (u32, u32) = image.dimensions();
    let wu: usize = w as usize;
    let hu: usize = h as usize;
    if wu < 5 || hu < 5 {
        return (Vec::new(), Vec::new(), 0, 0);
    }
    let max_dim: usize = wu.max(hu);
    let step: usize = max_dim.div_ceil(HORIZON_MAX_DIM).max(1);
    let dw: usize = wu / step;
    let dh: usize = hu / step;
    if dw < 5 || dh < 5 {
        return (Vec::new(), Vec::new(), 0, 0);
    }
    let src_px: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..wu * hu];
    let n_out: usize = dw * dh;
    let mut luma: Vec<f32> = vec![0.0; n_out];
    let mut valid: Vec<u8> = vec![0; n_out];
    let sub_step: usize = (step / 4).max(1);
    luma.par_chunks_exact_mut(dw)
        .zip(valid.par_chunks_exact_mut(dw))
        .enumerate()
        .for_each(|(dy, (l_row, v_row)): (usize, (&mut [f32], &mut [u8]))| {
            let sy0: usize = dy * step;
            let sy1: usize = (sy0 + step).min(hu);
            for dx in 0..dw {
                let sx0: usize = dx * step;
                let sx1: usize = (sx0 + step).min(wu);
                let mut sum: f64 = 0.0;
                let mut cnt: usize = 0;
                let mut all_valid: bool = true;
                let mut sy: usize = sy0;
                while sy < sy1 {
                    let row_off: usize = sy * wu;
                    let mut sx: usize = sx0;
                    while sx < sx1 {
                        let px: [f32; 4] = src_px[row_off + sx];
                        if !px[3].is_finite()
                            || px[3] <= 0.0
                            || !px[0].is_finite()
                            || !px[1].is_finite()
                            || !px[2].is_finite()
                        {
                            all_valid = false;
                            sx += sub_step;
                            continue;
                        }
                        let r: f32 = px[0].clamp(0.0, AUTO_TONE_HDR_CAP);
                        let g: f32 = px[1].clamp(0.0, AUTO_TONE_HDR_CAP);
                        let b: f32 = px[2].clamp(0.0, AUTO_TONE_HDR_CAP);
                        let y_lin: f32 = ColorMath::luminance([r, g, b]).max(0.0);
                        let y_comp: f64 = f64::from(y_lin / (1.0 + y_lin)).sqrt();
                        sum += y_comp;
                        cnt += 1;
                        sx += sub_step;
                    }
                    sy += sub_step;
                }
                if all_valid && cnt > 0 {
                    l_row[dx] = (sum / cnt as f64) as f32;
                    v_row[dx] = 1;
                }
            }
        });
    (luma, valid, dw, dh)
}

/// Extract centered Sobel edge points `[dx, dy, gx, gy]` above an adaptive magnitude threshold for coherent Radon horizon scoring.
///
/// # Arguments
///
/// - `&[f32]` - Working perceptual luminance plane.
/// - `&[u8]` - Pixel validity mask (`1` valid, `0` invalid/transparent).
/// - `usize` - Plane width (`>= 5`).
/// - `usize` - Plane height (`>= 5`).
///
/// # Returns
///
/// - `Vec<[f32; 4]>` - Bounded list of `[dx, dy, gx, gy]` edge samples.
pub(crate) fn extract_horizon_edges(
    luma: &[f32],
    valid: &[u8],
    w: usize,
    h: usize,
) -> Vec<[f32; 4]> {
    let cx: f32 = (w as f32 - 1.0) * 0.5;
    let cy: f32 = (h as f32 - 1.0) * 0.5;
    let mut raw: Vec<([f32; 4], f32)> = Vec::new();
    let mut max_m: f32 = 0.0;
    for y in 2..h - 2 {
        let r_up: usize = (y - 1) * w;
        let r_mid: usize = y * w;
        let r_dn: usize = (y + 1) * w;
        let dy: f32 = y as f32 - cy;
        for x in 2..w - 2 {
            if valid[r_up + x - 1] == 0
                || valid[r_up + x] == 0
                || valid[r_up + x + 1] == 0
                || valid[r_mid + x - 1] == 0
                || valid[r_mid + x] == 0
                || valid[r_mid + x + 1] == 0
                || valid[r_dn + x - 1] == 0
                || valid[r_dn + x] == 0
                || valid[r_dn + x + 1] == 0
            {
                continue;
            }
            let tl: f32 = luma[r_up + x - 1];
            let tc: f32 = luma[r_up + x];
            let tr: f32 = luma[r_up + x + 1];
            let ml: f32 = luma[r_mid + x - 1];
            let mr: f32 = luma[r_mid + x + 1];
            let bl: f32 = luma[r_dn + x - 1];
            let bc: f32 = luma[r_dn + x];
            let br: f32 = luma[r_dn + x + 1];
            let gx: f32 = ((tr - tl) + 2.0 * (mr - ml) + (br - bl)) * 0.125;
            let gy: f32 = ((bl - tl) + 2.0 * (bc - tc) + (br - tr)) * 0.125;
            let m: f32 = gx.hypot(gy);
            if m.is_finite() && m > 1.0e-4 {
                if m > max_m {
                    max_m = m;
                }
                raw.push(([x as f32 - cx, dy, gx, gy], m));
            }
        }
    }
    if max_m <= 1.0e-4 {
        return Vec::new();
    }
    let thr: f32 = max_m * 0.08;
    let filtered: Vec<[f32; 4]> = raw
        .into_iter()
        .filter_map(|(edge, mag): ([f32; 4], f32)| if mag >= thr { Some(edge) } else { None })
        .collect();
    if filtered.len() <= HORIZON_MAX_EDGES {
        return filtered;
    }
    let stride: usize = filtered.len().div_ceil(HORIZON_MAX_EDGES).max(1);
    filtered.into_iter().step_by(stride).collect()
}

/// Evaluate coherent signed-gradient horizontal and vertical Radon projection energy at candidate tilt `angle_deg`.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Sparse centered edge list `[dx, dy, gx, gy]`.
/// - `usize` - Projection bin array length (`>= ceil(hypot(w, h)) + 4`).
/// - `f64` - Candidate clockwise camera tilt angle in degrees.
///
/// # Returns
///
/// - `f64` - Combined squared horizontal + vertical coherent projection energy.
pub(crate) fn score_horizon_radon(edges: &[[f32; 4]], diag: usize, angle_deg: f64) -> f64 {
    let rad: f64 = angle_deg.to_radians();
    let cos_a: f32 = rad.cos() as f32;
    let sin_a: f32 = rad.sin() as f32;
    let half: f32 = diag as f32 * 0.5;
    let max_bin: isize = (diag - 1) as isize;
    let mut hb: Vec<f32> = vec![0.0; diag];
    let mut vb: Vec<f32> = vec![0.0; diag];
    for &[dx, dy, gx, gy] in edges {
        let ph: f32 = dy * cos_a - dx * sin_a + half;
        let kh: isize = ph.floor() as isize;
        if kh >= 0 && kh < max_bin {
            let fh: f32 = ph - kh as f32;
            let gh: f32 = gy * cos_a - gx * sin_a;
            let ku: usize = kh as usize;
            hb[ku] += gh * (1.0 - fh);
            hb[ku + 1] += gh * fh;
        }
        let pv: f32 = dx * cos_a + dy * sin_a + half;
        let kv: isize = pv.floor() as isize;
        if kv >= 0 && kv < max_bin {
            let fv: f32 = pv - kv as f32;
            let gv: f32 = gx * cos_a + gy * sin_a;
            let ku: usize = kv as usize;
            vb[ku] += gv * (1.0 - fv);
            vb[ku + 1] += gv * fv;
        }
    }
    let mut energy: f64 = 0.0;
    for (&h_val, &v_val) in hb.iter().zip(vb.iter()) {
        let hf: f64 = f64::from(h_val);
        let vf: f64 = f64::from(v_val);
        energy += hf * hf + vf * vf;
    }
    energy
}
