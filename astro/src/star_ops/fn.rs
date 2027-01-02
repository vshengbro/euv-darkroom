use super::*;

/// Reduces star sizes morphologically while preserving underlying nebula emission.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear straight-alpha input image.
/// - `&StarReduceOptions` - Reduction amount, radius, detection sigma and nebula protection.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Star-reduced linear image or validation error.
pub(crate) fn reduce_stars_morph(
    image: &Rgba32FImage,
    options: &StarReduceOptions,
) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = image.dimensions();
    if width == 0 || height == 0 {
        return Err(String::from(STAR_OPS_EMPTY_ERROR));
    }
    let amount: f32 = options.get_amount();
    if !amount.is_finite() || !(0.0..=1.0).contains(&amount) {
        return Err(String::from(STAR_REDUCE_AMOUNT_ERROR));
    }
    let radius: u32 = options.get_radius();
    if !(1..=6).contains(&radius) {
        return Err(String::from(STAR_REDUCE_RADIUS_ERROR));
    }
    let sigma: f32 = options.get_sigma();
    if !sigma.is_finite() || !(2.0..=12.0).contains(&sigma) {
        return Err(String::from(STAR_OPS_SIGMA_ERROR));
    }
    let w: usize = width as usize;
    let h: usize = height as usize;
    let count: usize = w * h;
    let src_px: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..count];
    if amount <= 0.0 {
        return Ok(sanitized_clone(src_px, width, height));
    }
    let mask_opt: Option<Vec<f32>> = if options.get_preserve_nebula() {
        let mask_rad: f32 = (radius as f32 * 2.0 + 4.0).clamp(2.0, 12.0);
        let (mask, star_count): (Vec<f32>, usize) =
            selection::star_mask(image, sigma, mask_rad, 2.5)?;
        if star_count == 0 {
            return Ok(sanitized_clone(src_px, width, height));
        }
        Some(mask)
    } else {
        None
    };
    let offsets: Vec<(i32, i32)> = build_disk_offsets(radius as i32);
    let outer_r: i32 = (radius as i32 * 2 + 2).min(10);
    let outer_offsets: [(i32, i32); 16] = [
        (outer_r, 0),
        (-outer_r, 0),
        (0, outer_r),
        (0, -outer_r),
        (outer_r, outer_r / 2),
        (-outer_r, outer_r / 2),
        (outer_r, -outer_r / 2),
        (-outer_r, -outer_r / 2),
        (outer_r / 2, outer_r),
        (-outer_r / 2, outer_r),
        (outer_r / 2, -outer_r),
        (-outer_r / 2, -outer_r),
        (outer_r, outer_r),
        (-outer_r, outer_r),
        (outer_r, -outer_r),
        (-outer_r, -outer_r),
    ];
    let mut output: Rgba32FImage = Rgba32FImage::new(width, height);
    let dst_px: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count];
    let strip: usize = (h / 16).clamp(8, 64);
    let chunk: usize = w * strip;
    let w_i32: i32 = w as i32;
    let h_i32: i32 = h as i32;
    let amt_f64: f64 = f64::from(amount);
    let gamma_scale: f64 = 1.5 + 0.5 * f64::from(radius);
    let max_f32: f64 = f64::from(f32::MAX);
    dst_px
        .par_chunks_mut(chunk)
        .enumerate()
        .for_each(|(si, dst_blk): (usize, &mut [[f32; 4]])| {
            let y_base: usize = si * strip;
            let rows_in_blk: usize = dst_blk.len() / w;
            for ry in 0..rows_in_blk {
                let y: usize = y_base + ry;
                let row_off: usize = y * w;
                let blk_off: usize = ry * w;
                for x in 0..w {
                    let idx: usize = row_off + x;
                    let s: [f32; 4] = sanitize_pixel(src_px[idx]);
                    if s[3] <= 0.0 {
                        dst_blk[blk_off + x] = s;
                        continue;
                    }
                    let w_blend: f64 = match &mask_opt {
                        Some(mask) => {
                            let m: f32 = mask[idx].clamp(0.0, 1.0);
                            if m <= 0.0 {
                                dst_blk[blk_off + x] = s;
                                continue;
                            }
                            amt_f64 * f64::from(m)
                        }
                        None => amt_f64,
                    };
                    let mut eroded: [f64; 3] = [
                        f64::from(s[0]).max(0.0),
                        f64::from(s[1]).max(0.0),
                        f64::from(s[2]).max(0.0),
                    ];
                    let orig_y: f64 = 0.2126 * eroded[0] + 0.7152 * eroded[1] + 0.0722 * eroded[2];
                    let mut peak_y: f64 = orig_y;
                    for &(dx, dy) in &offsets {
                        let nx: i32 = (x as i32 + dx).clamp(0, w_i32 - 1);
                        let ny: i32 = (y as i32 + dy).clamp(0, h_i32 - 1);
                        let np: [f32; 4] = sanitize_pixel(src_px[ny as usize * w + nx as usize]);
                        if np[3] > 0.0 {
                            let nr: f64 = f64::from(np[0]).max(0.0);
                            let ng: f64 = f64::from(np[1]).max(0.0);
                            let nb: f64 = f64::from(np[2]).max(0.0);
                            eroded[0] = eroded[0].min(nr);
                            eroded[1] = eroded[1].min(ng);
                            eroded[2] = eroded[2].min(nb);
                            let ny_val: f64 = 0.2126 * nr + 0.7152 * ng + 0.0722 * nb;
                            peak_y = peak_y.max(ny_val);
                        }
                    }
                    let mut floor_rgb: [f64; 3] = eroded;
                    for &(dx, dy) in &outer_offsets {
                        let nx: i32 = (x as i32 + dx).clamp(0, w_i32 - 1);
                        let ny: i32 = (y as i32 + dy).clamp(0, h_i32 - 1);
                        let np: [f32; 4] = sanitize_pixel(src_px[ny as usize * w + nx as usize]);
                        if np[3] > 0.0 {
                            let nr: f64 = f64::from(np[0]).max(0.0);
                            let ng: f64 = f64::from(np[1]).max(0.0);
                            let nb: f64 = f64::from(np[2]).max(0.0);
                            floor_rgb[0] = floor_rgb[0].min(nr);
                            floor_rgb[1] = floor_rgb[1].min(ng);
                            floor_rgb[2] = floor_rgb[2].min(nb);
                            let ny_val: f64 = 0.2126 * nr + 0.7152 * ng + 0.0722 * nb;
                            peak_y = peak_y.max(ny_val);
                        }
                    }
                    let floor_y: f64 =
                        0.2126 * floor_rgb[0] + 0.7152 * floor_rgb[1] + 0.0722 * floor_rgb[2];
                    let span_y: f64 = peak_y - floor_y;
                    let steep_frac: f64 = if span_y > 1.0e-12 {
                        let t: f64 = ((orig_y - floor_y) / span_y).clamp(0.0, 1.0);
                        t.powf(gamma_scale * w_blend)
                    } else {
                        1.0
                    };
                    let erode_mix: f64 = 0.35 * w_blend;
                    let steep_mix: f64 = 1.0 - erode_mix;
                    let mut out_rgb: [f32; 3] = [0.0; 3];
                    for ch in 0..3 {
                        let sc: f64 = f64::from(s[ch]);
                        let fl: f64 = floor_rgb[ch];
                        let val: f64 = if sc > fl {
                            let ec: f64 = eroded[ch].max(fl);
                            let steep: f64 = fl + (sc - fl) * steep_frac;
                            ec * erode_mix + steep * steep_mix
                        } else {
                            sc
                        };
                        out_rgb[ch] = val.clamp(-max_f32, max_f32) as f32;
                    }
                    dst_blk[blk_off + x] = [out_rgb[0], out_rgb[1], out_rgb[2], s[3]];
                }
            }
        });
    Ok(output)
}

/// Restores chromatic halo color inside saturated star cores and circularizes elongated stars.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear straight-alpha input image.
/// - `&StarRepairOptions` - Clip threshold, chroma strength, roundness strength and eccentricity floor.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Core-repaired linear image or validation error.
pub(crate) fn repair_star_cores(
    image: &Rgba32FImage,
    options: &StarRepairOptions,
) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = image.dimensions();
    if width == 0 || height == 0 {
        return Err(String::from(STAR_OPS_EMPTY_ERROR));
    }
    let clip: f32 = options.get_clip_threshold();
    if !clip.is_finite() || !(0.5..=1.0e6).contains(&clip) {
        return Err(String::from(STAR_REPAIR_CLIP_ERROR));
    }
    let chroma_s: f32 = options.get_chroma_strength();
    let round_s: f32 = options.get_roundness_strength();
    let chroma_bad: bool = !chroma_s.is_finite() || !(0.0..=1.0).contains(&chroma_s);
    let round_bad: bool = !round_s.is_finite() || !(0.0..=1.0).contains(&round_s);
    if chroma_bad || round_bad {
        return Err(String::from(STAR_REPAIR_STRENGTH_ERROR));
    }
    let max_ecc: f32 = options.get_max_eccentricity();
    if !max_ecc.is_finite() || !(0.0..=0.95).contains(&max_ecc) {
        return Err(String::from(STAR_REPAIR_ECC_ERROR));
    }
    let sigma: f32 = options.get_sigma();
    if !sigma.is_finite() || !(2.0..=12.0).contains(&sigma) {
        return Err(String::from(STAR_OPS_SIGMA_ERROR));
    }
    let w: usize = width as usize;
    let h: usize = height as usize;
    let count: usize = w * h;
    let src_px: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..count];
    let mut output: Rgba32FImage = sanitized_clone(src_px, width, height);
    let no_ops: bool = chroma_s <= 0.0 && round_s <= 0.0;
    let too_small: bool = w < 15 || h < 15;
    if no_ops || too_small {
        return Ok(output);
    }
    let report: StarFieldReport = masters::measure_stars(image, sigma)?;
    let stars: &[StarMetric] = report.get_stars();
    if stars.is_empty() {
        return Ok(output);
    }
    let sky_noise: f64 = f64::from(report.get_sky_noise()).max(1.0e-5);
    let out_px: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count];
    if chroma_s > 0.0 {
        for star in stars {
            repair_single_star_chroma(
                out_px,
                (w, h),
                star,
                f64::from(clip),
                f64::from(chroma_s),
                sky_noise,
            );
        }
    }
    if round_s > 0.0
        && stars
            .iter()
            .any(|s: &StarMetric| s.get_eccentricity() > max_ecc)
    {
        let snapshot: Vec<[f32; 4]> = out_px.to_vec();
        for star in stars {
            if star.get_eccentricity() > max_ecc {
                circularize_single_star(&snapshot, out_px, (w, h), star, f64::from(round_s));
            }
        }
    }
    Ok(output)
}

/// Restores unsaturated halo chroma ratios inside a clipped star core.
///
/// # Arguments
///
/// - `&mut [[f32; 4]]` - Working RGBA pixel buffer modified in place.
/// - `(usize, usize)` - Image `(width, height)`.
/// - `&StarMetric` - Detected star location and FWHM estimate.
/// - `f64` - Linear channel clip threshold.
/// - `f64` - Chromatic restoration strength in `[0, 1]`.
/// - `f64` - Sky luminance noise sigma.
fn repair_single_star_chroma(
    pixels: &mut [[f32; 4]],
    dims: (usize, usize),
    star: &StarMetric,
    clip: f64,
    strength: f64,
    sky_noise: f64,
) {
    let (w, h): (usize, usize) = dims;
    let cx: f64 = f64::from(star.get_x());
    let cy: f64 = f64::from(star.get_y());
    let rad: i32 = (star.get_fwhm() * 2.5).ceil().clamp(6.0, 20.0) as i32;
    let icx: i32 = cx.floor() as i32;
    let icy: i32 = cy.floor() as i32;
    let y0: i32 = (icy - rad).max(0);
    let y1: i32 = (icy + rad).min(h as i32 - 1);
    let x0: i32 = (icx - rad).max(0);
    let x1: i32 = (icx + rad).min(w as i32 - 1);
    let core_r: f64 = (rad as f64 * 0.5).max(3.0);
    let mut has_clipped: bool = false;
    let mut ring: [Vec<f64>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let inner_ring: f64 = (rad - 2).max(3) as f64;
    let outer_ring: f64 = rad as f64;
    for py in y0..=y1 {
        let row: usize = py as usize * w;
        for px in x0..=x1 {
            let d: f64 = (f64::from(px) + 0.5 - cx).hypot(f64::from(py) + 0.5 - cy);
            let p: [f32; 4] = pixels[row + px as usize];
            if p[3] <= 0.0 {
                continue;
            }
            if d <= core_r {
                let max_c: f64 = f64::from(p[0]).max(f64::from(p[1])).max(f64::from(p[2]));
                if max_c >= clip {
                    has_clipped = true;
                }
            }
            if d >= inner_ring && d <= outer_ring {
                ring[0].push(f64::from(p[0]).max(0.0));
                ring[1].push(f64::from(p[1]).max(0.0));
                ring[2].push(f64::from(p[2]).max(0.0));
            }
        }
    }
    if !has_clipped || ring[0].is_empty() {
        return;
    }
    let sky: [f64; 3] = [
        combine::median(&mut ring[0]),
        combine::median(&mut ring[1]),
        combine::median(&mut ring[2]),
    ];
    let y_sky: f64 = 0.2126 * sky[0] + 0.7152 * sky[1] + 0.0722 * sky[2];
    let halo_cap: f64 = clip * 0.92;
    let halo_floor: f64 = (3.0 * sky_noise).max(1.0e-4);
    let mut halo_sum: [f64; 3] = [0.0; 3];
    let mut halo_w: f64 = 0.0;
    for py in y0..=y1 {
        let row: usize = py as usize * w;
        for px in x0..=x1 {
            let d: f64 = (f64::from(px) + 0.5 - cx).hypot(f64::from(py) + 0.5 - cy);
            if d > inner_ring {
                continue;
            }
            let p: [f32; 4] = pixels[row + px as usize];
            if p[3] <= 0.0 {
                continue;
            }
            let r: f64 = f64::from(p[0]).max(0.0);
            let g: f64 = f64::from(p[1]).max(0.0);
            let b: f64 = f64::from(p[2]).max(0.0);
            let max_c: f64 = r.max(g).max(b);
            if max_c >= halo_cap {
                continue;
            }
            let er: f64 = (r - sky[0]).max(0.0);
            let eg: f64 = (g - sky[1]).max(0.0);
            let eb: f64 = (b - sky[2]).max(0.0);
            let ey: f64 = 0.2126 * er + 0.7152 * eg + 0.0722 * eb;
            if ey > halo_floor {
                halo_sum[0] += er;
                halo_sum[1] += eg;
                halo_sum[2] += eb;
                halo_w += ey;
            }
        }
    }
    if halo_w <= 1.0e-9 {
        return;
    }
    let ratio: [f64; 3] = [
        halo_sum[0] / halo_w,
        halo_sum[1] / halo_w,
        halo_sum[2] / halo_w,
    ];
    let knee: f64 = clip * 0.85;
    let span: f64 = (clip - knee).max(1.0e-5);
    let max_f32: f64 = f64::from(f32::MAX);
    for py in y0..=y1 {
        let row: usize = py as usize * w;
        for px in x0..=x1 {
            let d: f64 = (f64::from(px) + 0.5 - cx).hypot(f64::from(py) + 0.5 - cy);
            if d > inner_ring {
                continue;
            }
            let slot: &mut [f32; 4] = &mut pixels[row + px as usize];
            if slot[3] <= 0.0 {
                continue;
            }
            let r: f64 = f64::from(slot[0]).max(0.0);
            let g: f64 = f64::from(slot[1]).max(0.0);
            let b: f64 = f64::from(slot[2]).max(0.0);
            let max_c: f64 = r.max(g).max(b);
            let clip_w: f64 = ((max_c - knee) / span).clamp(0.0, 1.0);
            if clip_w <= 0.0 {
                continue;
            }
            let y_cur: f64 = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            let y_ex: f64 = (y_cur - y_sky).max(0.0);
            let w_b: f64 = strength * clip_w;
            let inv_b: f64 = 1.0 - w_b;
            let tr: f64 = sky[0] + y_ex * ratio[0];
            let tg: f64 = sky[1] + y_ex * ratio[1];
            let tb: f64 = sky[2] + y_ex * ratio[2];
            slot[0] = (r * inv_b + tr * w_b).clamp(0.0, max_f32) as f32;
            slot[1] = (g * inv_b + tg * w_b).clamp(0.0, max_f32) as f32;
            slot[2] = (b * inv_b + tb * w_b).clamp(0.0, max_f32) as f32;
        }
    }
}

/// Circularizes an elongated star by compressing its major axis toward its minor axis.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Immutable snapshot before elongation circularization.
/// - `&mut [[f32; 4]]` - Destination RGBA pixel buffer.
/// - `(usize, usize)` - Image `(width, height)`.
/// - `&StarMetric` - Detected elongated star metrics.
/// - `f64` - Circularization strength in `[0, 1]`.
fn circularize_single_star(
    src: &[[f32; 4]],
    dst: &mut [[f32; 4]],
    dims: (usize, usize),
    star: &StarMetric,
    strength: f64,
) {
    let (w, h): (usize, usize) = dims;
    let cx: f64 = f64::from(star.get_x());
    let cy: f64 = f64::from(star.get_y());
    let rad: i32 = (star.get_fwhm() * 2.5).ceil().clamp(6.0, 16.0) as i32;
    let icx: i32 = cx.floor() as i32;
    let icy: i32 = cy.floor() as i32;
    let y0: i32 = (icy - rad).max(0);
    let y1: i32 = (icy + rad).min(h as i32 - 1);
    let x0: i32 = (icx - rad).max(0);
    let x1: i32 = (icx + rad).min(w as i32 - 1);
    let inner_ring: f64 = (rad - 2).max(4) as f64;
    let outer_ring: f64 = rad as f64;
    let mut ring: [Vec<f64>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    for py in y0..=y1 {
        let row: usize = py as usize * w;
        for px in x0..=x1 {
            let d: f64 = (f64::from(px) + 0.5 - cx).hypot(f64::from(py) + 0.5 - cy);
            let p: [f32; 4] = src[row + px as usize];
            if p[3] > 0.0 && d >= inner_ring && d <= outer_ring {
                ring[0].push(f64::from(p[0]).max(0.0));
                ring[1].push(f64::from(p[1]).max(0.0));
                ring[2].push(f64::from(p[2]).max(0.0));
            }
        }
    }
    if ring[0].is_empty() {
        return;
    }
    let sky: [f64; 3] = [
        combine::median(&mut ring[0]),
        combine::median(&mut ring[1]),
        combine::median(&mut ring[2]),
    ];
    let y_sky: f64 = 0.2126 * sky[0] + 0.7152 * sky[1] + 0.0722 * sky[2];
    let mut sum_w: f64 = 0.0;
    let mut m_xx: f64 = 0.0;
    let mut m_yy: f64 = 0.0;
    let mut m_xy: f64 = 0.0;
    for py in y0..=y1 {
        let row: usize = py as usize * w;
        for px in x0..=x1 {
            let dx: f64 = f64::from(px) + 0.5 - cx;
            let dy: f64 = f64::from(py) + 0.5 - cy;
            if dx * dx + dy * dy > inner_ring * inner_ring {
                continue;
            }
            let p: [f32; 4] = src[row + px as usize];
            if p[3] <= 0.0 {
                continue;
            }
            let y_val: f64 = 0.2126 * f64::from(p[0]).max(0.0)
                + 0.7152 * f64::from(p[1]).max(0.0)
                + 0.0722 * f64::from(p[2]).max(0.0);
            let ex: f64 = (y_val - y_sky).max(0.0);
            if ex > 0.0 {
                sum_w += ex;
                m_xx += ex * dx * dx;
                m_yy += ex * dy * dy;
                m_xy += ex * dx * dy;
            }
        }
    }
    if sum_w <= 1.0e-9 {
        return;
    }
    let vx: f64 = m_xx / sum_w;
    let vy: f64 = m_yy / sum_w;
    let vxy: f64 = m_xy / sum_w;
    let trace: f64 = vx + vy;
    let disc: f64 = ((vx - vy) * (vx - vy) + 4.0 * vxy * vxy).max(0.0).sqrt();
    let lam1: f64 = (trace + disc) * 0.5;
    let lam2: f64 = ((trace - disc) * 0.5).max(0.0);
    if lam1 <= 1.0e-9 {
        return;
    }
    let q: f64 = (lam2 / lam1).sqrt().clamp(0.25, 1.0);
    if q >= 0.98 {
        return;
    }
    let q_target: f64 = q + strength * (1.0 - q);
    let scale_u: f64 = q_target / q;
    let pa: f64 = 0.5 * (2.0 * vxy).atan2(vx - vy);
    let (sin_p, cos_p): (f64, f64) = pa.sin_cos();
    let core_taper: f64 = inner_ring * 0.7;
    let taper_span: f64 = (outer_ring - core_taper).max(1.0);
    let max_f32: f64 = f64::from(f32::MAX);
    for py in y0..=y1 {
        let row: usize = py as usize * w;
        for px in x0..=x1 {
            let dx: f64 = f64::from(px) + 0.5 - cx;
            let dy: f64 = f64::from(py) + 0.5 - cy;
            let d: f64 = dx.hypot(dy);
            if d > outer_ring {
                continue;
            }
            let idx: usize = row + px as usize;
            let orig: [f32; 4] = dst[idx];
            if orig[3] <= 0.0 {
                continue;
            }
            let win_w: f64 = if d <= core_taper {
                1.0
            } else {
                let t: f64 = 1.0 - ((d - core_taper) / taper_span).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            };
            let u: f64 = cos_p * dx + sin_p * dy;
            let v: f64 = -sin_p * dx + cos_p * dy;
            let u_s: f64 = u * scale_u;
            let sx: f64 = cx + cos_p * u_s - sin_p * v - 0.5;
            let sy: f64 = cy + sin_p * u_s + cos_p * v - 0.5;
            let sampled: [f64; 3] = sample_rgb_bilinear(src, dims, sx, sy);
            let inv_w: f64 = 1.0 - win_w;
            for ch in 0..3 {
                let target: f64 = sky[ch] + (sampled[ch] - sky[ch]).max(0.0);
                let orig_c: f64 = f64::from(orig[ch]);
                dst[idx][ch] = (orig_c * inv_w + target * win_w).clamp(0.0, max_f32) as f32;
            }
        }
    }
}

/// Bilinearly samples non-negative RGB from a pixel slice with clamped edges.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Source RGBA pixel slice.
/// - `(usize, usize)` - Image `(width, height)`.
/// - `f64` - Fractional horizontal coordinate.
/// - `f64` - Fractional vertical coordinate.
///
/// # Returns
///
/// - `[f64; 3]` - Interpolated RGB sample.
fn sample_rgb_bilinear(src: &[[f32; 4]], dims: (usize, usize), x: f64, y: f64) -> [f64; 3] {
    let (w, h): (usize, usize) = dims;
    let cx: f64 = x.clamp(0.0, (w - 1) as f64);
    let cy: f64 = y.clamp(0.0, (h - 1) as f64);
    let x0: usize = cx.floor() as usize;
    let y0: usize = cy.floor() as usize;
    let x1: usize = (x0 + 1).min(w - 1);
    let y1: usize = (y0 + 1).min(h - 1);
    let tx: f64 = cx - x0 as f64;
    let ty: f64 = cy - y0 as f64;
    let p00: [f32; 4] = src[y0 * w + x0];
    let p10: [f32; 4] = src[y0 * w + x1];
    let p01: [f32; 4] = src[y1 * w + x0];
    let p11: [f32; 4] = src[y1 * w + x1];
    let mut out: [f64; 3] = [0.0; 3];
    for ch in 0..3 {
        let top: f64 = f64::from(p00[ch]).max(0.0) * (1.0 - tx) + f64::from(p10[ch]).max(0.0) * tx;
        let bot: f64 = f64::from(p01[ch]).max(0.0) * (1.0 - tx) + f64::from(p11[ch]).max(0.0) * tx;
        out[ch] = top * (1.0 - ty) + bot * ty;
    }
    out
}

/// Builds integer `(dx, dy)` offsets covering a Euclidean disk of radius `rad`.
///
/// # Arguments
///
/// - `i32` - Disk radius in pixels.
///
/// # Returns
///
/// - `Vec<(i32, i32)>` - Disk structuring element offsets.
fn build_disk_offsets(rad: i32) -> Vec<(i32, i32)> {
    let r2: i32 = rad * rad;
    let mut offsets: Vec<(i32, i32)> = Vec::new();
    for dy in -rad..=rad {
        for dx in -rad..=rad {
            if dx * dx + dy * dy <= r2 {
                offsets.push((dx, dy));
            }
        }
    }
    offsets
}

/// Creates a sanitized clone replacing non-finite values with zero while preserving finite bits.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Source pixels.
/// - `u32` - Image width.
/// - `u32` - Image height.
///
/// # Returns
///
/// - `Rgba32FImage` - Sanitized linear RGBA image.
fn sanitized_clone(src_px: &[[f32; 4]], width: u32, height: u32) -> Rgba32FImage {
    let count: usize = width as usize * height as usize;
    let mut out: Rgba32FImage = Rgba32FImage::new(width, height);
    let dst_px: &mut [[f32; 4]] = &mut out.as_mut().as_chunks_mut::<4>().0[..count];
    for i in 0..count {
        dst_px[i] = sanitize_pixel(src_px[i]);
    }
    out
}

/// Replaces non-finite channels with zero while preserving finite pixels bit-identically.
///
/// # Arguments
///
/// - `[f32; 4]` - Source pixel.
///
/// # Returns
///
/// - `[f32; 4]` - Finite pixel.
fn sanitize_pixel(p: [f32; 4]) -> [f32; 4] {
    let ok: bool = p[0].is_finite() && p[1].is_finite() && p[2].is_finite() && p[3].is_finite();
    if ok {
        p
    } else {
        [
            if p[0].is_finite() { p[0] } else { 0.0 },
            if p[1].is_finite() { p[1] } else { 0.0 },
            if p[2].is_finite() { p[2] } else { 0.0 },
            if p[3].is_finite() {
                p[3].clamp(0.0, 1.0)
            } else {
                0.0
            },
        ]
    }
}
