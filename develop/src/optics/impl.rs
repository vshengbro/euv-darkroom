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
            defringe_purple_amount: 0.0,
            defringe_purple_hue: DEFAULT_PURPLE_HUE,
            defringe_green_amount: 0.0,
            defringe_green_hue: DEFAULT_GREEN_HUE,
        }
    }
}

/// Default neutral post-crop vignette settings.
impl Default for PostCropVignette {
    /// Construct neutral zero-amount post-crop vignette controls.
    ///
    /// # Returns
    ///
    /// - `Self` - Neutral post-crop vignette.
    fn default() -> Self {
        Self {
            amount: 0.0,
            midpoint: 0.5,
            roundness: 0.0,
            feather: 0.5,
            highlights: 0.0,
        }
    }
}

/// Lens optics, post-crop vignette, 2D background extraction, focus stacking, and HDR merge extensions on [`Develop`].
impl Develop {
    /// Apply Brown-Conrady lens distortion, lateral and axial chromatic aberration defringing, positive/negative vignetting, horizon straighten, and perspective keystone correction.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Source linear RGBA32F image.
    /// - `&LensCorrection` - Lens, axial defringe, and geometry correction parameters.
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
        let defringe_active: bool = lens.get_defringe_purple_amount().clamp(0.0, 1.0) > 1.0e-5
            || lens.get_defringe_green_amount().clamp(0.0, 1.0) > 1.0e-5;
        let geom_active: bool = k1.abs() > 1.0e-6
            || k2.abs() > 1.0e-6
            || (ca_r - 1.0).abs() > 1.0e-6
            || (ca_b - 1.0).abs() > 1.0e-6
            || angle.abs() > 1.0e-6
            || pv.abs() > 1.0e-6
            || ph.abs() > 1.0e-6;
        if !geom_active && vig_ev.abs() <= 1.0e-6 && !defringe_active {
            let mut clean: Rgba32FImage = image.clone();
            sanitize_image_rgb_nonfinite(&mut clean);
            return clean;
        }
        let sanitized_src: Option<Rgba32FImage> =
            if geom_active && image.as_raw().iter().any(|v: &f32| !v.is_finite()) {
                let mut copy: Rgba32FImage = image.clone();
                sanitize_image_rgb_nonfinite(&mut copy);
                Some(copy)
            } else {
                None
            };
        let sample_img: &Rgba32FImage = sanitized_src.as_ref().unwrap_or(image);
        let mut out: Rgba32FImage = if geom_active || vig_ev.abs() > 1.0e-6 {
            let cx: f32 = (w as f32 - 1.0) * 0.5;
            let cy: f32 = (h as f32 - 1.0) * 0.5;
            let norm_r: f32 = (cx * cx + cy * cy).sqrt().max(1.0);
            let (sin_a, cos_a): (f32, f32) = (-angle).sin_cos();
            let wu: usize = w as usize;
            let mut raw: Vec<f32> = vec![0.0; wu * h as usize * 4];
            raw.par_chunks_exact_mut(wu * 4).enumerate().for_each(
                |(y, row): (usize, &mut [f32])| {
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
                            let g_sample: [f32; 4] = Resampler::sample(
                                sample_img,
                                sx_g,
                                sy_g,
                                ResampleFilter::Bicubic,
                                false,
                            );
                            if (ca_r - 1.0).abs() > 1.0e-6 || (ca_b - 1.0).abs() > 1.0e-6 {
                                let sx_r: f32 = cx + rx * dist * ca_r * norm_r;
                                let sy_r: f32 = cy + ry * dist * ca_r * norm_r;
                                let sx_b: f32 = cx + rx * dist * ca_b * norm_r;
                                let sy_b: f32 = cy + ry * dist * ca_b * norm_r;
                                let r_s: [f32; 4] = Resampler::sample(
                                    sample_img,
                                    sx_r,
                                    sy_r,
                                    ResampleFilter::Bicubic,
                                    false,
                                );
                                let b_s: [f32; 4] = Resampler::sample(
                                    sample_img,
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
                            sample_img.get_pixel(x as u32, y as u32).0
                        };
                        px[0] = sanitize_finite(px[0]);
                        px[1] = sanitize_finite(px[1]);
                        px[2] = sanitize_finite(px[2]);
                        px[3] = sanitize_finite(px[3]);
                        if vig_ev.abs() > 1.0e-6 {
                            let t: f32 = ((r_len - vig_mid * 0.5)
                                / (1.0 - vig_mid * 0.5).max(0.05))
                            .clamp(0.0, 1.0);
                            let falloff: f32 = t * t * (3.0 - 2.0 * t);
                            let gain: f32 = 2.0_f32.powf(vig_ev * falloff);
                            px[0] = sanitize_finite(px[0].clamp(-1.0e12, 1.0e12) * gain);
                            px[1] = sanitize_finite(px[1].clamp(-1.0e12, 1.0e12) * gain);
                            px[2] = sanitize_finite(px[2].clamp(-1.0e12, 1.0e12) * gain);
                        }
                        let base: usize = x * 4;
                        row[base..base + 4].copy_from_slice(&px);
                    }
                },
            );
            Rgba32FImage::from_raw(w, h, raw).unwrap_or_else(|| image.clone())
        } else {
            let mut clean: Rgba32FImage = image.clone();
            sanitize_image_rgb_nonfinite(&mut clean);
            clean
        };
        if defringe_active {
            apply_axial_defringe(&mut out, lens);
        }
        out
    }

    /// Apply a creative bright or dark post-crop vignette with midpoint, roundness, feather, and highlight protection.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear RGBA32F input image.
    /// - `&PostCropVignette` - Post-crop vignette settings.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Vignetted linear RGBA32F image preserving alpha.
    pub fn apply_post_crop_vignette(
        image: &Rgba32FImage,
        vignette: &PostCropVignette,
    ) -> Rgba32FImage {
        let amt: f32 = bounded(vignette.get_amount(), MIN_SIGNED, MAX_SIGNED);
        let (w, h): (u32, u32) = image.dimensions();
        if w == 0 || h == 0 {
            return image.clone();
        }
        if amt.abs() <= 1.0e-6 {
            let mut clean: Rgba32FImage = image.clone();
            sanitize_image_rgb_nonfinite(&mut clean);
            return clean;
        }
        let wu: usize = w as usize;
        let wf: f32 = w as f32;
        let hf: f32 = h as f32;
        let norm: f32 = (wf * hf).sqrt().max(1.0);
        let circ_sx: f32 = wf / norm;
        let circ_sy: f32 = hf / norm;
        let mid: f32 = 0.25 + clamp01(vignette.get_midpoint()) * 1.25;
        let round: f32 = bounded(vignette.get_roundness(), MIN_SIGNED, MAX_SIGNED);
        let half_f: f32 = clamp01(vignette.get_feather()) * 0.55;
        let hi_prot: f32 = clamp01(vignette.get_highlights());
        let super_p: f32 = 2.0 + (-round).max(0.0) * 6.0;
        let inv_p: f32 = 1.0 / super_p;
        let mut out: Rgba32FImage = image.clone();
        out.as_mut()
            .par_chunks_exact_mut(wu * 4)
            .enumerate()
            .for_each(|(y, row): (usize, &mut [f32])| {
                let ny: f32 = (y as f32 + 0.5) / hf * 2.0 - 1.0;
                let ny2: f32 = ny * ny;
                let cy2: f32 = (ny * circ_sy) * (ny * circ_sy);
                let ny_p: f32 = if round < 0.0 {
                    ny.abs().powf(super_p)
                } else {
                    0.0
                };
                for x in 0..wu {
                    let base: usize = x * 4;
                    if row[base + 3] <= 0.0 {
                        sanitize_rgb_nonfinite(&mut row[base..base + 4]);
                        continue;
                    }
                    let nx: f32 = (x as f32 + 0.5) / wf * 2.0 - 1.0;
                    let d: f32 = if round >= 0.0 {
                        let r_ell: f32 = (nx * nx + ny2).sqrt();
                        let cx: f32 = nx * circ_sx;
                        let r_circ: f32 = (cx * cx + cy2).sqrt();
                        r_ell * (1.0 - round) + r_circ * round
                    } else {
                        (nx.abs().powf(super_p) + ny_p).powf(inv_p)
                    };
                    let t: f32 = if half_f <= 1.0e-6 {
                        if d > mid { 1.0 } else { 0.0 }
                    } else {
                        smoothstep((mid - half_f).max(0.0), mid + half_f, d)
                    };
                    if t <= 1.0e-6 {
                        sanitize_rgb_nonfinite(&mut row[base..base + 4]);
                        continue;
                    }
                    let r0: f32 = finite_nonnegative(row[base]).min(1.0e12);
                    let g0: f32 = finite_nonnegative(row[base + 1]).min(1.0e12);
                    let b0: f32 = finite_nonnegative(row[base + 2]).min(1.0e12);
                    if amt < 0.0 {
                        let luma: f32 = luminance([r0, g0, b0]).max(0.0);
                        let prot: f32 = hi_prot * smoothstep(0.35, 1.2, luma);
                        let ev_drop: f32 = amt * 3.0 * t * (1.0 - prot * 0.85);
                        let gain: f32 = ev_drop.exp2();
                        row[base] = finite_nonnegative(r0 * gain);
                        row[base + 1] = finite_nonnegative(g0 * gain);
                        row[base + 2] = finite_nonnegative(b0 * gain);
                    } else {
                        let gain: f32 = (amt * 2.0 * t).exp2();
                        let lift: f32 = amt * 0.15 * t;
                        row[base] = finite_nonnegative(r0 * gain + lift);
                        row[base + 1] = finite_nonnegative(g0 * gain + lift);
                        row[base + 2] = finite_nonnegative(b0 * gain + lift);
                    }
                }
            });
        out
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

    /// Fits a 2D polynomial sky/lighting surface (degree `1..=3`) via zero-alloc parallel tile reduction and removes it via subtraction or division.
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
            let mut clean: Rgba32FImage = image.clone();
            sanitize_image_rgb_nonfinite(&mut clean);
            return Ok(clean);
        }
        let wu: usize = w as usize;
        let hu: usize = h as usize;
        let grid: usize = ABE_GRID_TILES.min(wu).min(hu);
        let tile_w: usize = wu / grid;
        let tile_h: usize = hu / grid;
        let (_, terms): ([f64; 10], usize) = poly_basis_stack(0.0, 0.0, degree);
        let pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..wu * hu];
        let tile_count: usize = grid * grid;
        let samples: Vec<(f64, f64, [f64; 3])> = (0..tile_count)
            .into_par_iter()
            .map_init(
                || [Vec::<f32>::new(), Vec::<f32>::new(), Vec::<f32>::new()],
                |bufs: &mut [Vec<f32>; 3], tile_idx: usize| {
                    let gy: usize = tile_idx / grid;
                    let gx: usize = tile_idx % grid;
                    let y0: usize = gy * tile_h;
                    let y1: usize = if gy + 1 == grid { hu } else { y0 + tile_h };
                    let x0: usize = gx * tile_w;
                    let x1: usize = if gx + 1 == grid { wu } else { x0 + tile_w };
                    let tw: usize = x1 - x0;
                    let th: usize = y1 - y0;
                    let area: usize = tw * th;
                    let stride: usize = if area > ABE_MAX_TILE_SAMPLES {
                        ((area as f64 / ABE_MAX_TILE_SAMPLES as f64).sqrt().ceil() as usize).max(1)
                    } else {
                        1
                    };
                    for buf in bufs.iter_mut() {
                        buf.clear();
                    }
                    let mut py: usize = y0;
                    while py < y1 {
                        let row_off: usize = py * wu;
                        let mut px: usize = x0;
                        while px < x1 {
                            let pixel: [f32; 4] = pixels[row_off + px];
                            if pixel[3] > 0.0 {
                                for c in 0..3 {
                                    if pixel[c].is_finite() {
                                        bufs[c].push(pixel[c]);
                                    }
                                }
                            }
                            px += stride;
                        }
                        py += stride;
                    }
                    let mut rgb_med: [f64; 3] = [0.0; 3];
                    let mut any_visible: bool = false;
                    for c in 0..3 {
                        if !bufs[c].is_empty() {
                            any_visible = true;
                            let q25: usize = bufs[c].len() / 4;
                            bufs[c].select_nth_unstable_by(q25, |a: &f32, b: &f32| a.total_cmp(b));
                            rgb_med[c] = f64::from(bufs[c][q25]);
                        }
                    }
                    if any_visible {
                        let nx: f64 = ((x0 + x1) as f64) / f64::from(w) - 1.0;
                        let ny: f64 = ((y0 + y1) as f64) / f64::from(h) - 1.0;
                        Some((nx, ny, rgb_med))
                    } else {
                        None
                    }
                },
            )
            .flatten()
            .collect();
        if samples.len() < terms {
            let mut clean: Rgba32FImage = image.clone();
            sanitize_image_rgb_nonfinite(&mut clean);
            return Ok(clean);
        }
        let mut coeffs: [[f64; 10]; 3] = [[0.0; 10]; 3];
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
                let (phi, _): ([f64; 10], usize) = poly_basis_stack(nx, ny, degree);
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
                for (i, &v) in solved.iter().enumerate() {
                    coeffs[c][i] = v;
                }
                target_floor[c] = med;
            }
        }
        let inv_w: f64 = 2.0 / f64::from(w);
        let inv_h: f64 = 2.0 / f64::from(h);
        let mut out: Rgba32FImage = image.clone();
        out.as_mut()
            .par_chunks_exact_mut(wu * 4)
            .enumerate()
            .for_each(|(y, row): (usize, &mut [f32])| {
                let ny: f64 = (y as f64 + 0.5) * inv_h - 1.0;
                let ny2: f64 = ny * ny;
                let ny3: f64 = ny2 * ny;
                let mut k0: [f64; 3] = [0.0; 3];
                let mut k1: [f64; 3] = [0.0; 3];
                let mut k2: [f64; 3] = [0.0; 3];
                let mut k3: [f64; 3] = [0.0; 3];
                for c in 0..3 {
                    let cf: &[f64; 10] = &coeffs[c];
                    k0[c] = cf[0] + cf[2] * ny + cf[5] * ny2 + cf[9] * ny3;
                    k1[c] = cf[1] + cf[4] * ny + cf[8] * ny2;
                    k2[c] = cf[3] + cf[7] * ny;
                    k3[c] = cf[6];
                }
                for x in 0..wu {
                    let base: usize = x * 4;
                    if row[base + 3] <= 0.0 {
                        sanitize_rgb_nonfinite(&mut row[base..base + 4]);
                        continue;
                    }
                    let nx: f64 = (x as f64 + 0.5) * inv_w - 1.0;
                    for c in 0..3 {
                        let src_v: f64 = f64::from(sanitize_finite(row[base + c]));
                        let bg: f64 = k0[c] + nx * (k1[c] + nx * (k2[c] + nx * k3[c]));
                        let adjusted: f64 = if subtract {
                            src_v - (bg - target_floor[c])
                        } else {
                            let denom: f64 = bg.max(1.0e-5);
                            src_v * (target_floor[c].max(1.0e-5) / denom)
                        };
                        row[base + c] = sanitize_finite(adjusted as f32);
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
                        acc[c] += sanitize_finite(raw[base + c]) * weight;
                    }
                    w_sum += weight;
                }
                let inv: f32 = 1.0 / w_sum.max(1.0e-9);
                for c in 0..4 {
                    dst[c] = sanitize_finite(acc[c] * inv);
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
                    if !px.iter().all(|v: &f32| v.is_finite()) {
                        continue;
                    }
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
                    dst[0] = sanitize_finite((acc[0] / w_sum) as f32);
                    dst[1] = sanitize_finite((acc[1] / w_sum) as f32);
                    dst[2] = sanitize_finite((acc[2] / w_sum) as f32);
                    dst[3] = sanitize_finite((alpha_acc / w_sum).clamp(0.0, 1.0) as f32);
                }
            });
        Rgba32FImage::from_raw(dims.0, dims.1, out_raw).ok_or_else(|| ERROR_NEED_FRAMES.to_owned())
    }

    /// Subpixel-align a focus bracket to the first frame and blend focal planes using a multi-scale Laplacian focus pyramid.
    ///
    /// # Arguments
    ///
    /// - `&[&Rgba32FImage]` - Two or more focal-plane frames sharing dimensions.
    /// - `u32` - Smoothness radius (`1..=16`) for focus-map regularization.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Registered, halo-free focus-stacked linear image or validation error.
    pub fn focus_stack_aligned(
        frames: &[&Rgba32FImage],
        radius: u32,
    ) -> Result<Rgba32FImage, String> {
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
        let wu: usize = dims.0 as usize;
        let hu: usize = dims.1 as usize;
        let ref_luma: Vec<f32> = luma_plane(frames[0]);
        let max_shift: i32 = (dims.0.min(dims.1) / 4).clamp(4, 24) as i32;
        let aligned_owned: Vec<Rgba32FImage> = frames
            .iter()
            .enumerate()
            .map(|(idx, frame): (usize, &&Rgba32FImage)| {
                if idx == 0 {
                    (*frame).clone()
                } else {
                    let mov_luma: Vec<f32> = luma_plane(frame);
                    let (ox, oy): (f32, f32) =
                        estimate_subpixel_shift(&ref_luma, &mov_luma, wu, hu, max_shift);
                    warp_image_shift(frame, ox, oy)
                }
            })
            .collect();
        let aligned_refs: Vec<&Rgba32FImage> = aligned_owned.iter().collect();
        let maps: Vec<Vec<f32>> = aligned_refs
            .iter()
            .map(|frame: &&Rgba32FImage| focus_sharpness_map(frame, radius))
            .collect();
        let pixel_count: usize = wu * hu;
        let mut weights: Vec<Vec<f32>> = vec![vec![0.0; pixel_count]; aligned_refs.len()];
        let per_pixel_norm: Vec<(f32, f32)> = (0..pixel_count)
            .into_par_iter()
            .map(|i: usize| {
                let mut max_s: f32 = 0.0;
                for map in &maps {
                    if map[i] > max_s {
                        max_s = map[i];
                    }
                }
                let scale: f32 = max_s.max(1.0e-6);
                let mut sum: f32 = 0.0;
                for map in &maps {
                    let norm: f32 = (map[i] / scale).clamp(0.0, 1.0);
                    sum += norm.powi(4) + 1.0e-5;
                }
                (scale, 1.0 / sum.max(1.0e-9))
            })
            .collect();
        for (f_idx, w_plane) in weights.iter_mut().enumerate() {
            let map: &[f32] = &maps[f_idx];
            w_plane
                .par_iter_mut()
                .enumerate()
                .for_each(|(i, dst): (usize, &mut f32)| {
                    let (scale, inv_sum): (f32, f32) = per_pixel_norm[i];
                    let norm: f32 = (map[i] / scale).clamp(0.0, 1.0);
                    *dst = (norm.powi(4) + 1.0e-5) * inv_sum;
                });
        }
        Ok(multiband_blend_frames(
            &aligned_refs,
            &weights,
            6,
            aligned_refs[0],
        ))
    }

    /// Align exposure-bracketed frames and merge them into a linear HDR radiance map with irradiance outlier deghosting.
    ///
    /// # Arguments
    ///
    /// - `&[&Rgba32FImage]` - Two or more exposure-bracketed frames sharing dimensions.
    /// - `&[f32]` - Exposure offset in EV stops per frame (e.g. `[-2.0, 0.0, 2.0]`).
    /// - `f32` - Deghosting aggressiveness in `0..=1` (`0.0` disables outlier rejection, `1.0` strictly rejects moving ghosts).
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Aligned, deghosted linear HDR radiance image or validation error.
    pub fn hdr_merge_deghosted(
        frames: &[&Rgba32FImage],
        ev_offsets: &[f32],
        deghost_strength: f32,
    ) -> Result<Rgba32FImage, String> {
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
        let strength: f32 = if deghost_strength.is_finite() {
            deghost_strength.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let mut ref_idx: usize = frames.len() / 2;
        let mut best_ev: f32 = ev_offsets[ref_idx].abs();
        for (idx, &ev) in ev_offsets.iter().enumerate() {
            if ev.abs() < best_ev {
                best_ev = ev.abs();
                ref_idx = idx;
            }
        }
        let gains: Vec<f32> = ev_offsets
            .iter()
            .map(|&ev: &f32| 2.0_f32.powf(-ev))
            .collect();
        let wu: usize = dims.0 as usize;
        let hu: usize = dims.1 as usize;
        let log_irrad_plane: fn(&Rgba32FImage, f32) -> Vec<f32> =
            |img: &Rgba32FImage, gain: f32| {
                let (sum, cnt): (f64, usize) = img
                    .as_raw()
                    .par_chunks_exact(4)
                    .fold(
                        || (0.0_f64, 0_usize),
                        |(s, c): (f64, usize), px: &[f32]| {
                            if px[0].is_finite()
                                && px[1].is_finite()
                                && px[2].is_finite()
                                && px[3].is_finite()
                                && px[3] > 0.0
                            {
                                let lum: f32 =
                                    ColorMath::luminance([px[0], px[1], px[2]]).clamp(0.0, 1.0);
                                (s + f64::from((lum * gain + 0.01).ln()), c + 1)
                            } else {
                                (s, c)
                            }
                        },
                    )
                    .reduce(
                        || (0.0_f64, 0_usize),
                        |(s0, c0): (f64, usize), (s1, c1): (f64, usize)| (s0 + s1, c0 + c1),
                    );
                let fill: f32 = if cnt > 0 {
                    (sum / cnt as f64) as f32
                } else {
                    0.01_f32.ln()
                };
                img.as_raw()
                    .par_chunks_exact(4)
                    .map(|px: &[f32]| {
                        if px[0].is_finite()
                            && px[1].is_finite()
                            && px[2].is_finite()
                            && px[3].is_finite()
                            && px[3] > 0.0
                        {
                            let lum: f32 =
                                ColorMath::luminance([px[0], px[1], px[2]]).clamp(0.0, 1.0);
                            (lum * gain + 0.01).ln()
                        } else {
                            fill
                        }
                    })
                    .collect()
            };
        let ref_log: Vec<f32> = log_irrad_plane(frames[ref_idx], gains[ref_idx]);
        let max_shift: i32 = (dims.0.min(dims.1) / 4).clamp(4, 24) as i32;
        let aligned_owned: Vec<Rgba32FImage> = frames
            .iter()
            .enumerate()
            .map(|(idx, frame): (usize, &&Rgba32FImage)| {
                if idx == ref_idx {
                    (*frame).clone()
                } else {
                    let mov_log: Vec<f32> = log_irrad_plane(frame, gains[idx]);
                    let (ox, oy): (f32, f32) =
                        estimate_subpixel_shift(&ref_log, &mov_log, wu, hu, max_shift);
                    warp_image_shift(frame, ox, oy)
                }
            })
            .collect();
        let pixel_count: usize = wu * hu;
        let anchor_irrad: Vec<([f32; 3], usize)> = (0..pixel_count)
            .into_par_iter()
            .map(|i: usize| {
                let base: usize = i * 4;
                let r_raw: &[f32] = aligned_owned[ref_idx].as_raw();
                let r_px: [f32; 3] = [r_raw[base], r_raw[base + 1], r_raw[base + 2]];
                let r_valid: bool = r_px.iter().all(|v: &f32| v.is_finite())
                    && r_raw[base + 3].is_finite()
                    && r_raw[base + 3] > 0.0;
                if r_valid {
                    let r_peak: f32 = r_px[0].max(r_px[1]).max(r_px[2]);
                    let r_lum: f32 = ColorMath::luminance(r_px);
                    if r_peak < 0.98 && r_lum > 0.005 {
                        let g: f32 = gains[ref_idx];
                        return ([r_px[0] * g, r_px[1] * g, r_px[2] * g], ref_idx);
                    }
                }
                let mut best_k: Option<usize> = None;
                let mut best_score: f32 = -1.0;
                for (k, img) in aligned_owned.iter().enumerate() {
                    let raw: &[f32] = img.as_raw();
                    let px: [f32; 3] = [raw[base], raw[base + 1], raw[base + 2]];
                    if !px.iter().all(|v: &f32| v.is_finite())
                        || !raw[base + 3].is_finite()
                        || raw[base + 3] <= 0.0
                    {
                        continue;
                    }
                    let peak: f32 = px[0].max(px[1]).max(px[2]);
                    let s_l: f32 =
                        ColorMath::linear_to_srgb(ColorMath::luminance(px).clamp(0.0, 1.0));
                    let score: f32 = if peak >= 0.99 {
                        0.01
                    } else {
                        1.0 - (s_l - 0.5).abs() * 2.0
                    };
                    if score > best_score {
                        best_score = score;
                        best_k = Some(k);
                    }
                }
                if let Some(bk) = best_k {
                    let b_raw: &[f32] = aligned_owned[bk].as_raw();
                    let g: f32 = gains[bk];
                    (
                        [b_raw[base] * g, b_raw[base + 1] * g, b_raw[base + 2] * g],
                        bk,
                    )
                } else {
                    ([0.0; 3], ref_idx)
                }
            })
            .collect();
        let ghost_maps: Vec<Vec<f32>> = aligned_owned
            .iter()
            .enumerate()
            .map(|(k, img): (usize, &Rgba32FImage)| {
                let raw: &[f32] = img.as_raw();
                let g: f32 = gains[k];
                let diff: Vec<f32> = (0..pixel_count)
                    .into_par_iter()
                    .map(|i: usize| {
                        let (anc, anc_k): ([f32; 3], usize) = anchor_irrad[i];
                        if k == anc_k {
                            return 0.0;
                        }
                        let base: usize = i * 4;
                        if !raw[base].is_finite()
                            || !raw[base + 1].is_finite()
                            || !raw[base + 2].is_finite()
                        {
                            return 1.0;
                        }
                        let e0: f32 = raw[base] * g;
                        let e1: f32 = raw[base + 1] * g;
                        let e2: f32 = raw[base + 2] * g;
                        let d: f32 = (e0 - anc[0])
                            .abs()
                            .max((e1 - anc[1]).abs())
                            .max((e2 - anc[2]).abs());
                        let denom: f32 = anc[0]
                            .max(anc[1])
                            .max(anc[2])
                            .max(e0.max(e1).max(e2))
                            .max(0.02);
                        (d / denom).clamp(0.0, 4.0)
                    })
                    .collect();
                box_blur_plane(&diff, dims.0, dims.1, 2)
            })
            .collect();
        let tau: f64 = f64::from(0.45 - 0.35 * strength);
        let mut out_raw: Vec<f32> = vec![0.0; pixel_count * 4];
        out_raw
            .par_chunks_exact_mut(4)
            .enumerate()
            .for_each(|(i, dst): (usize, &mut [f32])| {
                let (_, anc_k): ([f32; 3], usize) = anchor_irrad[i];
                let mut acc: [f64; 3] = [0.0; 3];
                let mut w_sum: f64 = 0.0;
                let mut alpha_acc: f64 = 0.0;
                for (k, frame) in aligned_owned.iter().enumerate() {
                    let base: usize = i * 4;
                    let raw: &[f32] = frame.as_raw();
                    let px: [f32; 4] = [raw[base], raw[base + 1], raw[base + 2], raw[base + 3]];
                    if !px.iter().all(|v: &f32| v.is_finite()) || px[3] <= 0.0 {
                        continue;
                    }
                    let peak: f32 = px[0].max(px[1]).max(px[2]);
                    let luma: f32 = ColorMath::luminance([px[0], px[1], px[2]]).clamp(0.0, 1.0);
                    let srgb_l: f32 = ColorMath::linear_to_srgb(luma);
                    let well: f64 = if peak >= 0.995 {
                        0.005
                    } else {
                        let d: f64 = f64::from(srgb_l) - 0.5;
                        (-d * d / 0.08).exp().max(0.01)
                    };
                    let ghost_w: f64 = if strength <= 1.0e-5 || k == anc_k {
                        1.0
                    } else {
                        let ratio: f64 = f64::from(ghost_maps[k][i]) / tau.max(0.02);
                        (-(ratio * ratio * ratio * ratio)).exp()
                    };
                    let weight: f64 = well * ghost_w * f64::from(px[3].clamp(0.0, 1.0));
                    let inv_exp: f64 = f64::from(gains[k]);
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
