use super::*;

/// Default neutral lens correction parameters.
impl Default for LensCorrection {
    /// Construct neutral zero-distortion lens correction.
    ///
    /// # Returns
    ///
    /// - `Self` - Neutral lens profile.
    fn default() -> Self {
        Self {
            k1: 0.0,
            k2: 0.0,
            ca_red: 0.0,
            ca_blue: 0.0,
            vignette_ev: 0.0,
            vignette_midpoint: 0.5,
            angle_deg: 0.0,
            perspective_v: 0.0,
            perspective_h: 0.0,
        }
    }
}

/// Lens optics, 2D background extraction, focus stacking, and HDR merge extensions on [`Develop`].
impl Develop {
    /// Apply Brown-Conrady lens distortion, lateral chromatic aberration defringe, positive/negative vignetting, horizon straighten, and perspective keystone correction.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Source linear RGBA32F image.
    /// - `&LensCorrection` - Lens and geometry correction parameters.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Optically corrected linear RGBA32F image.
    pub fn lens_correct(image: &Rgba32FImage, lens: &LensCorrection) -> Rgba32FImage {
        let (w, h): (u32, u32) = image.dimensions();
        if w == 0 || h == 0 {
            return image.clone();
        }
        let k1: f32 = lens.get_k1().clamp(-0.5, 0.5);
        let k2: f32 = lens.get_k2().clamp(-0.5, 0.5);
        let ca_r: f32 = 1.0 + lens.get_ca_red().clamp(-0.02, 0.02);
        let ca_b: f32 = 1.0 + lens.get_ca_blue().clamp(-0.02, 0.02);
        let vig_ev: f32 = lens.get_vignette_ev().clamp(-4.0, 4.0);
        let vig_mid: f32 = lens.get_vignette_midpoint().clamp(0.1, 1.0);
        let angle: f32 = lens.get_angle_deg().clamp(-45.0, 45.0).to_radians();
        let pv: f32 = lens.get_perspective_v().clamp(-0.5, 0.5);
        let ph: f32 = lens.get_perspective_h().clamp(-0.5, 0.5);
        let geom_active: bool = k1.abs() > 1.0e-6
            || k2.abs() > 1.0e-6
            || (ca_r - 1.0).abs() > 1.0e-6
            || (ca_b - 1.0).abs() > 1.0e-6
            || angle.abs() > 1.0e-6
            || pv.abs() > 1.0e-6
            || ph.abs() > 1.0e-6;
        if !geom_active && vig_ev.abs() <= 1.0e-6 {
            return image.clone();
        }
        let cx: f32 = (w as f32 - 1.0) * 0.5;
        let cy: f32 = (h as f32 - 1.0) * 0.5;
        let norm_r: f32 = (cx * cx + cy * cy).sqrt().max(1.0);
        let (sin_a, cos_a): (f32, f32) = (-angle).sin_cos();
        let wu: usize = w as usize;
        let mut raw: Vec<f32> = vec![0.0; wu * h as usize * 4];
        raw.par_chunks_exact_mut(wu * 4)
            .enumerate()
            .for_each(|(y, row): (usize, &mut [f32])| {
                let ny_base: f32 = (y as f32 - cy) / norm_r;
                for x in 0..wu {
                    let nx_base: f32 = (x as f32 - cx) / norm_r;
                    let r_len: f32 = (nx_base * nx_base + ny_base * ny_base).sqrt();
                    let mut px: [f32; 4] = if geom_active {
                        let denom: f32 = (1.0 + pv * ny_base + ph * nx_base).max(0.25);
                        let ux: f32 = nx_base / denom;
                        let uy: f32 = ny_base / denom;
                        let rx: f32 = ux * cos_a - uy * sin_a;
                        let ry: f32 = ux * sin_a + uy * cos_a;
                        let r2: f32 = rx * rx + ry * ry;
                        let dist: f32 = 1.0 + k1 * r2 + k2 * r2 * r2;
                        let sx_g: f32 = cx + rx * dist * norm_r;
                        let sy_g: f32 = cy + ry * dist * norm_r;
                        let g_sample: [f32; 4] =
                            Resampler::sample(image, sx_g, sy_g, ResampleFilter::Bicubic, false);
                        if (ca_r - 1.0).abs() > 1.0e-6 || (ca_b - 1.0).abs() > 1.0e-6 {
                            let sx_r: f32 = cx + rx * dist * ca_r * norm_r;
                            let sy_r: f32 = cy + ry * dist * ca_r * norm_r;
                            let sx_b: f32 = cx + rx * dist * ca_b * norm_r;
                            let sy_b: f32 = cy + ry * dist * ca_b * norm_r;
                            let r_s: [f32; 4] = Resampler::sample(
                                image,
                                sx_r,
                                sy_r,
                                ResampleFilter::Bicubic,
                                false,
                            );
                            let b_s: [f32; 4] = Resampler::sample(
                                image,
                                sx_b,
                                sy_b,
                                ResampleFilter::Bicubic,
                                false,
                            );
                            [r_s[0], g_sample[1], b_s[2], g_sample[3]]
                        } else {
                            g_sample
                        }
                    } else {
                        image.get_pixel(x as u32, y as u32).0
                    };
                    if vig_ev.abs() > 1.0e-6 {
                        let t: f32 = ((r_len - vig_mid * 0.5) / (1.0 - vig_mid * 0.5).max(0.05))
                            .clamp(0.0, 1.0);
                        let falloff: f32 = t * t * (3.0 - 2.0 * t);
                        let gain: f32 = 2.0_f32.powf(vig_ev * falloff);
                        px[0] *= gain;
                        px[1] *= gain;
                        px[2] *= gain;
                    }
                    let base: usize = x * 4;
                    row[base..base + 4].copy_from_slice(&px);
                }
            });
        Rgba32FImage::from_raw(w, h, raw).unwrap_or_else(|| image.clone())
    }

    /// Remove complex diagonal, radial, or multi-dome sky light pollution using a 2D polynomial background model (ABE).
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear RGBA32F input image.
    /// - `u8` - Polynomial surface degree (`1`, `2`, or `3`).
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Background-flattened linear image or degree error.
    pub fn extract_background_poly(
        image: &Rgba32FImage,
        degree: u8,
    ) -> Result<Rgba32FImage, String> {
        Self::extract_background_poly_mode(image, degree, true)
    }

    /// Fits a 2D polynomial sky/lighting surface (degree `1..=3`) and removes it via subtraction or division.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear RGBA32F input image.
    /// - `u8` - Polynomial surface degree (`1`, `2`, or `3`).
    /// - `bool` - When `true`, subtracts additive gradient; when `false`, divides multiplicative vignetting.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Background-flattened linear image or degree error.
    pub fn extract_background_poly_mode(
        image: &Rgba32FImage,
        degree: u8,
        subtract: bool,
    ) -> Result<Rgba32FImage, String> {
        if !(1..=3).contains(&degree) {
            return Err(ERROR_POLY_DEGREE.to_owned());
        }
        let (w, h): (u32, u32) = image.dimensions();
        if w < 4 || h < 4 {
            return Ok(image.clone());
        }
        let grid: usize = ABE_GRID_TILES.min(w as usize).min(h as usize);
        let tile_w: usize = (w as usize) / grid;
        let tile_h: usize = (h as usize) / grid;
        let terms: usize = poly_basis(0.0, 0.0, degree).len();
        let mut samples: Vec<(f64, f64, [f64; 3])> = Vec::with_capacity(grid * grid);
        let mut buf: Vec<f32> = Vec::with_capacity(tile_w * tile_h);
        for gy in 0..grid {
            let y0: usize = gy * tile_h;
            let y1: usize = if gy + 1 == grid {
                h as usize
            } else {
                y0 + tile_h
            };
            for gx in 0..grid {
                let x0: usize = gx * tile_w;
                let x1: usize = if gx + 1 == grid {
                    w as usize
                } else {
                    x0 + tile_w
                };
                let mut rgb_med: [f64; 3] = [0.0; 3];
                let mut any_visible: bool = false;
                for (c, slot) in rgb_med.iter_mut().enumerate() {
                    buf.clear();
                    for py in y0..y1 {
                        for px in x0..x1 {
                            let pixel: [f32; 4] = image.get_pixel(px as u32, py as u32).0;
                            if pixel[3] > 0.0 && pixel[c].is_finite() {
                                buf.push(pixel[c]);
                            }
                        }
                    }
                    if !buf.is_empty() {
                        any_visible = true;
                        let n: usize = buf.len();
                        let q25: usize = n / 4;
                        buf.select_nth_unstable_by(q25, |a: &f32, b: &f32| a.total_cmp(b));
                        *slot = f64::from(buf[q25]);
                    }
                }
                if any_visible {
                    let nx: f64 = ((x0 + x1) as f64) / f64::from(w) - 1.0;
                    let ny: f64 = ((y0 + y1) as f64) / f64::from(h) - 1.0;
                    samples.push((nx, ny, rgb_med));
                }
            }
        }
        if samples.len() < terms {
            return Ok(image.clone());
        }
        let mut coeffs: [Vec<f64>; 3] = [vec![0.0; terms], vec![0.0; terms], vec![0.0; terms]];
        let mut target_floor: [f64; 3] = [0.0; 3];
        for c in 0..3 {
            let mut vals: Vec<f32> = samples
                .iter()
                .map(|s: &(f64, f64, [f64; 3])| s.2[c] as f32)
                .collect();
            let med: f64 = f64::from(ImageMath::median_f32(&mut vals));
            let mut devs: Vec<f32> = samples
                .iter()
                .map(|s: &(f64, f64, [f64; 3])| (s.2[c] - med).abs() as f32)
                .collect();
            let mad: f64 = (f64::from(ImageMath::median_f32(&mut devs)) * 1.4826).max(1.0e-5);
            let mut ata: Vec<Vec<f64>> = vec![vec![0.0; terms]; terms];
            let mut atb: Vec<f64> = vec![0.0; terms];
            for &(nx, ny, rgb) in &samples {
                if (rgb[c] - med).abs() > 2.5 * mad {
                    continue;
                }
                let phi: Vec<f64> = poly_basis(nx, ny, degree);
                for i in 0..terms {
                    atb[i] += phi[i] * rgb[c];
                    for j in 0..terms {
                        ata[i][j] += phi[i] * phi[j];
                    }
                }
            }
            for (i, row) in ata.iter_mut().enumerate() {
                row[i] += 1.0e-8;
            }
            if let Some(solved) = solve_linear(ata, atb) {
                coeffs[c] = solved;
                target_floor[c] = med;
            }
        }
        let wu: usize = w as usize;
        let mut out: Rgba32FImage = image.clone();
        out.as_mut()
            .par_chunks_exact_mut(wu * 4)
            .enumerate()
            .for_each(|(y, row): (usize, &mut [f32])| {
                let ny: f64 = (2.0 * (y as f64 + 0.5)) / f64::from(h) - 1.0;
                for x in 0..wu {
                    let nx: f64 = (2.0 * (x as f64 + 0.5)) / f64::from(w) - 1.0;
                    let phi: Vec<f64> = poly_basis(nx, ny, degree);
                    let base: usize = x * 4;
                    if row[base + 3] <= 0.0 {
                        continue;
                    }
                    for c in 0..3 {
                        let bg: f64 = coeffs[c]
                            .iter()
                            .zip(phi.iter())
                            .map(|(&a, &p): (&f64, &f64)| a * p)
                            .sum();
                        let adjusted: f64 = if subtract {
                            f64::from(row[base + c]) - (bg - target_floor[c])
                        } else {
                            let denom: f64 = bg.max(1.0e-5);
                            f64::from(row[base + c]) * (target_floor[c].max(1.0e-5) / denom)
                        };
                        row[base + c] = adjusted as f32;
                    }
                }
            });
        Ok(out)
    }

    /// Combine a multi-plane focus bracket into one extended depth-of-field photograph.
    ///
    /// # Arguments
    ///
    /// - `&[&Rgba32FImage]` - Two or more aligned focal-plane frames sharing dimensions.
    /// - `u32` - Smoothness radius (`1..=16`) for blending transitions across focus planes.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Focus-stacked linear image or validation error.
    pub fn focus_stack(frames: &[&Rgba32FImage], radius: u32) -> Result<Rgba32FImage, String> {
        if frames.len() < 2 {
            return Err(ERROR_NEED_FRAMES.to_owned());
        }
        let dims: (u32, u32) = frames[0].dimensions();
        if dims.0 == 0 || dims.1 == 0 {
            return Err(ERROR_NEED_FRAMES.to_owned());
        }
        for frame in frames {
            if frame.dimensions() != dims {
                return Err(ERROR_NEED_FRAMES.to_owned());
            }
        }
        let maps: Vec<Vec<f32>> = frames
            .iter()
            .map(|frame: &&Rgba32FImage| focus_sharpness_map(frame, radius))
            .collect();
        let pixel_count: usize = dims.0 as usize * dims.1 as usize;
        let mut out_raw: Vec<f32> = vec![0.0; pixel_count * 4];
        out_raw
            .par_chunks_exact_mut(4)
            .enumerate()
            .for_each(|(i, dst): (usize, &mut [f32])| {
                let mut max_s: f32 = 0.0;
                for map in &maps {
                    if map[i] > max_s {
                        max_s = map[i];
                    }
                }
                let scale: f32 = max_s.max(1.0e-6);
                let mut w_sum: f32 = 0.0;
                let mut acc: [f32; 4] = [0.0; 4];
                for (f_idx, frame) in frames.iter().enumerate() {
                    let norm: f32 = (maps[f_idx][i] / scale).clamp(0.0, 1.0);
                    let weight: f32 = norm.powi(4) + 1.0e-5;
                    let raw: &[f32] = frame.as_raw();
                    let base: usize = i * 4;
                    for c in 0..4 {
                        acc[c] += raw[base + c] * weight;
                    }
                    w_sum += weight;
                }
                let inv: f32 = 1.0 / w_sum.max(1.0e-9);
                for c in 0..4 {
                    dst[c] = acc[c] * inv;
                }
            });
        Rgba32FImage::from_raw(dims.0, dims.1, out_raw).ok_or_else(|| ERROR_NEED_FRAMES.to_owned())
    }

    /// Merge exposure-bracketed linear frames into a true high-dynamic-range linear radiance map.
    ///
    /// # Arguments
    ///
    /// - `&[&Rgba32FImage]` - Two or more aligned bracket frames sharing dimensions.
    /// - `&[f32]` - Exposure offset in EV stops per frame (e.g. `[-2.0, 0.0, 2.0]`).
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Merged linear HDR radiance image or validation error.
    pub fn hdr_merge(frames: &[&Rgba32FImage], ev_offsets: &[f32]) -> Result<Rgba32FImage, String> {
        if frames.len() < 2 {
            return Err(ERROR_NEED_FRAMES.to_owned());
        }
        if ev_offsets.len() != frames.len() || ev_offsets.iter().any(|v: &f32| !v.is_finite()) {
            return Err(ERROR_EV_OFFSETS.to_owned());
        }
        let dims: (u32, u32) = frames[0].dimensions();
        if dims.0 == 0 || dims.1 == 0 {
            return Err(ERROR_NEED_FRAMES.to_owned());
        }
        for frame in frames {
            if frame.dimensions() != dims {
                return Err(ERROR_NEED_FRAMES.to_owned());
            }
        }
        let gains: Vec<f32> = ev_offsets
            .iter()
            .map(|&ev: &f32| 2.0_f32.powf(-ev))
            .collect();
        let pixel_count: usize = dims.0 as usize * dims.1 as usize;
        let mut out_raw: Vec<f32> = vec![0.0; pixel_count * 4];
        out_raw
            .par_chunks_exact_mut(4)
            .enumerate()
            .for_each(|(i, dst): (usize, &mut [f32])| {
                let mut acc: [f64; 3] = [0.0; 3];
                let mut w_sum: f64 = 0.0;
                let mut alpha_acc: f64 = 0.0;
                for (f_idx, frame) in frames.iter().enumerate() {
                    let base: usize = i * 4;
                    let raw: &[f32] = frame.as_raw();
                    let px: [f32; 4] = [raw[base], raw[base + 1], raw[base + 2], raw[base + 3]];
                    let peak: f32 = px[0].max(px[1]).max(px[2]);
                    let luma: f32 = ColorMath::luminance([px[0], px[1], px[2]]).clamp(0.0, 1.0);
                    let srgb_l: f32 = ColorMath::linear_to_srgb(luma);
                    let well: f64 = if peak >= 0.995 {
                        0.02
                    } else {
                        let d: f64 = f64::from(srgb_l) - 0.5;
                        (-d * d / 0.08).exp().max(0.01)
                    };
                    let weight: f64 = well * f64::from(px[3].clamp(0.0, 1.0));
                    let inv_exp: f64 = f64::from(gains[f_idx]);
                    for c in 0..3 {
                        acc[c] += f64::from(px[c]) * inv_exp * weight;
                    }
                    alpha_acc += f64::from(px[3]) * weight;
                    w_sum += weight;
                }
                if w_sum > 1.0e-9 {
                    dst[0] = (acc[0] / w_sum) as f32;
                    dst[1] = (acc[1] / w_sum) as f32;
                    dst[2] = (acc[2] / w_sum) as f32;
                    dst[3] = (alpha_acc / w_sum).clamp(0.0, 1.0) as f32;
                }
            });
        Rgba32FImage::from_raw(dims.0, dims.1, out_raw).ok_or_else(|| ERROR_NEED_FRAMES.to_owned())
    }
}
