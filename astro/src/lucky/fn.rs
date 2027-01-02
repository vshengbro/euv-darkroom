use super::*;

/// Reconstructs full RGB supersampled imagery directly from registered raw Bayer CFA frames.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Raw Bayer CFA frames of identical dimensions.
/// - `&BayerDrizzleOptions` - Scale factor, drop fraction, Bayer pattern, registration and sky settings.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Full-color CFA-drizzled linear image or validation error.
pub(crate) fn drizzle_bayer(
    frames: &[&Rgba32FImage],
    options: &BayerDrizzleOptions,
) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = registration::validate_frames(frames)?;
    let scale: u32 = options.get_scale();
    if !(1..=3).contains(&scale) {
        return Err(String::from(BAYER_SCALE_ERROR));
    }
    let drop_frac: f32 = options.get_drop_fraction();
    if !drop_frac.is_finite() || !(0.1..=1.0).contains(&drop_frac) {
        return Err(String::from(BAYER_DROP_ERROR));
    }
    let out_w: u32 = width.saturating_mul(scale);
    let out_h: u32 = height.saturating_mul(scale);
    if u64::from(out_w) * u64::from(out_h) > MAX_BAYER_PIXELS {
        return Err(String::from(BAYER_SIZE_LIMIT_ERROR));
    }
    let pattern: BayerPattern = options.get_pattern();
    let offsets: Vec<Offset> = if options.get_registration() == Registration::None {
        vec![Offset::default(); frames.len()]
    } else {
        let proxies: Vec<Rgba32FImage> = frames
            .par_iter()
            .map(|frame: &&Rgba32FImage| demosaic_proxy(frame, pattern))
            .collect();
        let proxy_refs: Vec<&Rgba32FImage> = proxies.iter().collect();
        registration::measure_global_offsets(
            &proxy_refs,
            options.get_registration(),
            BAYER_REG_SEARCH,
        )?
    };
    let sky_adj: Vec<([f32; 3], [f32; 3])> =
        compute_bayer_sky_adjustments(frames, pattern, options.get_sky_norm());
    let scale_f: f64 = f64::from(scale);
    let half_out: f64 = 0.5 / scale_f;
    let half_drop: f64 = 0.5 * f64::from(drop_frac);
    let cx: f64 = f64::from(width) * 0.5;
    let cy: f64 = f64::from(height) * 0.5;
    let w_i64: i64 = i64::from(width);
    let h_i64: i64 = i64::from(height);
    let w_usize: usize = width as usize;
    let out_w_usize: usize = out_w as usize;
    let out_h_usize: usize = out_h as usize;
    let transforms: Vec<[f64; 4]> = offsets
        .iter()
        .map(|off: &Offset| {
            let (sin, cos): (f64, f64) = f64::from(off.get_rotation()).sin_cos();
            [f64::from(off.get_dx()), f64::from(off.get_dy()), sin, cos]
        })
        .collect();
    let mut output: Rgba32FImage = Rgba32FImage::new(out_w, out_h);
    let mut coverage: Vec<u8> = vec![0; out_w_usize * out_h_usize];
    let out_pixels: &mut [[f32; 4]] = output.as_mut().as_chunks_mut::<4>().0;
    out_pixels
        .par_chunks_exact_mut(out_w_usize)
        .zip(coverage.par_chunks_exact_mut(out_w_usize))
        .enumerate()
        .for_each(
            |(oy, (row, cov_row)): (usize, (&mut [[f32; 4]], &mut [u8]))| {
                let ry_c: f64 = (oy as f64 + 0.5) / scale_f;
                let uy: f64 = ry_c - cy;
                let mut ch_drops: [Vec<[f64; 3]>; 3] = [
                    Vec::with_capacity(frames.len()),
                    Vec::with_capacity(frames.len() * 2),
                    Vec::with_capacity(frames.len()),
                ];
                let mut scratch: Vec<f64> = Vec::with_capacity(frames.len() * 2);
                for (ox, (dst, cov_slot)) in row.iter_mut().zip(cov_row.iter_mut()).enumerate() {
                    ch_drops[0].clear();
                    ch_drops[1].clear();
                    ch_drops[2].clear();
                    let rx_c: f64 = (ox as f64 + 0.5) / scale_f;
                    let ux: f64 = rx_c - cx;
                    let mut in_frame: bool = false;
                    for (idx, frame) in frames.iter().enumerate() {
                        let [dx, dy, sin, cos]: [f64; 4] = transforms[idx];
                        let (slope, bias): ([f32; 3], [f32; 3]) = sky_adj[idx];
                        let raw: &[f32] = frame.as_raw().as_slice();
                        let sx_c: f64 = cx + dx + cos * ux - sin * uy;
                        let sy_c: f64 = cy + dy + sin * ux + cos * uy;
                        let in_x: bool = sx_c >= 0.0 && sx_c < f64::from(width);
                        let in_y: bool = sy_c >= 0.0 && sy_c < f64::from(height);
                        if in_x && in_y {
                            let cx_u: usize = sx_c.floor() as usize;
                            let cy_u: usize = sy_c.floor() as usize;
                            if raw[(cy_u * w_usize + cx_u) * 4 + 3] > 0.0 {
                                in_frame = true;
                            }
                        }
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
                            let sy_u: usize = sy as usize;
                            let row_off: usize = sy_u * w_usize;
                            for sx in ix0..=ix1 {
                                let dx_src: f64 = (sx as f64 + 0.5) - sx_c;
                                let ox_span: f64 = ((dx_src + half_drop).min(rot_half)
                                    - (dx_src - half_drop).max(-rot_half))
                                .max(0.0);
                                if ox_span <= 0.0 {
                                    continue;
                                }
                                let sx_u: usize = sx as usize;
                                let pidx: usize = (row_off + sx_u) * 4;
                                let alpha: f64 = f64::from(raw[pidx + 3].clamp(0.0, 1.0));
                                if alpha <= 0.0 {
                                    continue;
                                }
                                let ch: usize = bayer_channel(pattern, sx_u, sy_u);
                                let area: f64 = ox_span * oy_span * scale_f * scale_f;
                                let val: f64 = f64::from(raw[pidx + ch] * slope[ch] + bias[ch]);
                                ch_drops[ch].push([val, area * alpha, area]);
                            }
                        }
                    }
                    let mut rgb: [f32; 3] = [0.0; 3];
                    let mut mask: u8 = 0;
                    let mut alpha_sum: f64 = 0.0;
                    let mut alpha_cnt: usize = 0;
                    for ch in 0..3 {
                        if let Some((val, cov_alpha)) =
                            combine_channel_drops(&ch_drops[ch], &mut scratch)
                        {
                            rgb[ch] = val as f32;
                            mask |= 1_u8 << ch;
                            alpha_sum += cov_alpha;
                            alpha_cnt += 1;
                        }
                    }
                    if in_frame {
                        mask |= 8_u8;
                    }
                    *cov_slot = mask;
                    let alpha: f32 = if alpha_cnt > 0 {
                        (alpha_sum / alpha_cnt as f64).clamp(0.0, 1.0) as f32
                    } else {
                        0.0
                    };
                    *dst = [rgb[0], rgb[1], rgb[2], alpha];
                }
            },
        );
    fill_bayer_holes(
        &mut output,
        &coverage,
        (out_w_usize, out_h_usize),
        scale as usize,
    );
    Ok(output)
}

/// Places contrast-driven multi-scale Alignment Points on textured regions, skipping black space.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Reference linear planetary or lunar frame.
/// - `&AdaptiveApOptions` - Box size bounds, contrast threshold and maximum point limit.
///
/// # Returns
///
/// - `Result<Vec<AlignmentPoint>, String>` - Placed Alignment Points sorted by descending contrast.
pub(crate) fn place_adaptive_aps(
    image: &Rgba32FImage,
    options: &AdaptiveApOptions,
) -> Result<Vec<AlignmentPoint>, String> {
    validate_ap_options(options)?;
    let (width, height): (u32, u32) = image.dimensions();
    if width < 8 || height < 8 {
        return Err(String::from(AP_IMAGE_ERROR));
    }
    let w: usize = width as usize;
    let h: usize = height as usize;
    let count: usize = w * h;
    let pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..count];
    let mut luma: Vec<f32> = vec![0.0; count];
    let mut max_luma: f32 = 0.0;
    for (slot, p) in luma.iter_mut().zip(pixels.iter()) {
        let non_finite: bool =
            !p[0].is_finite() || !p[1].is_finite() || !p[2].is_finite() || !p[3].is_finite();
        if non_finite {
            return Err(String::from(AP_IMAGE_ERROR));
        }
        let v: f32 = p[3].clamp(0.0, 1.0) * (0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]);
        *slot = v.max(0.0);
        max_luma = max_luma.max(*slot);
    }
    if max_luma <= 1.0e-6 {
        return Ok(Vec::new());
    }
    let min_size: usize = options.get_min_ap_size() as usize;
    let max_size: usize = (options.get_max_ap_size() as usize).min(w.min(h));
    let lit_thresh: f32 = max_luma * 0.05;
    let min_contrast: f32 = options.get_min_contrast();
    let mut points: Vec<AlignmentPoint> = Vec::new();
    let mut y0: usize = 0;
    while y0 + min_size <= h {
        let tile_h: usize = max_size.min(h - y0);
        let mut x0: usize = 0;
        while x0 + min_size <= w {
            let tile_w: usize = max_size.min(w - x0);
            let tile_sz: usize = tile_w.min(tile_h);
            subdivide_ap_tile(
                &luma,
                (w, h),
                (x0, y0, tile_sz),
                (min_size, lit_thresh, min_contrast),
                &mut points,
            );
            x0 += max_size;
        }
        y0 += max_size;
    }
    points.sort_by(|a: &AlignmentPoint, b: &AlignmentPoint| {
        b.get_contrast()
            .total_cmp(&a.get_contrast())
            .then_with(|| a.get_y().total_cmp(&b.get_y()))
            .then_with(|| a.get_x().total_cmp(&b.get_x()))
    });
    points.truncate(options.get_max_points());
    Ok(points)
}

/// Ranks, tracks adaptive Alignment Points locally and stacks planetary or lunar frames.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Sequence of equally sized planetary or lunar frames.
/// - `&AdaptiveApOptions` - Adaptive AP sizing, search radius, retention and combiner settings.
///
/// # Returns
///
/// - `Result<StackResult, String>` - Locally aligned stack and frame quality diagnostics.
pub(crate) fn stack_adaptive_aps(
    frames: &[&Rgba32FImage],
    options: &AdaptiveApOptions,
) -> Result<StackResult, String> {
    let (width, height): (u32, u32) = registration::validate_frames(frames)?;
    validate_ap_options(options)?;
    let telemetry: LuckyTelemetry = analyze_lucky_telemetry(frames)?;
    let raw_scores: &[f32] = telemetry.get_raw_scores();
    let max_raw: f32 = raw_scores
        .iter()
        .copied()
        .fold(0.0_f32, f32::max)
        .max(1.0e-12);
    let quality: Vec<f32> = raw_scores
        .iter()
        .map(|&s: &f32| (s / max_raw).clamp(0.0, 1.0))
        .collect();
    let keep_count: usize =
        ((frames.len() as f32 * options.get_keep()).ceil() as usize).clamp(1, frames.len());
    let selected: Vec<usize> = telemetry.get_sorted_indices()[..keep_count].to_vec();
    let mut decisions: Vec<FrameDecision> = vec![FrameDecision::BelowCut; frames.len()];
    for &idx in &selected {
        decisions[idx] = FrameDecision::Used;
    }
    let global_offsets: Vec<Offset> = registration::measure_global_offsets(
        frames,
        Registration::Surface,
        options.get_search_radius(),
    )
    .unwrap_or_else(|_: String| vec![Offset::default(); frames.len()]);
    let aps: Vec<AlignmentPoint> = place_adaptive_aps(frames[0], options)?;
    let ref_tex: Vec<f32> = highpass_luma(frames[0]);
    let search_rad: i32 = options.get_search_radius() as i32;
    let w: usize = width as usize;
    let h: usize = height as usize;
    let warped: Vec<(Rgba32FImage, f64)> = selected
        .par_iter()
        .map(|&idx: &usize| {
            let q_w: f64 = f64::from(quality[idx]).max(0.05);
            if idx == 0 {
                return ((*frames[0]).clone(), q_w);
            }
            let base: Offset = global_offsets[idx];
            if aps.is_empty() {
                return (
                    registration::warp_global(frames[idx], base, ResampleFilter::Bicubic),
                    q_w,
                );
            }
            let tgt_tex: Vec<f32> = highpass_luma(frames[idx]);
            let tracked: Vec<[f32; 6]> = aps
                .iter()
                .filter_map(|ap: &AlignmentPoint| {
                    track_ap_shift(
                        (&ref_tex, &tgt_tex, w, h),
                        *ap,
                        (base.get_dx(), base.get_dy()),
                        search_rad,
                    )
                })
                .collect();
            let img: Rgba32FImage = if tracked.is_empty() {
                registration::warp_global(frames[idx], base, ResampleFilter::Bicubic)
            } else {
                warp_with_aps(frames[idx], &tracked, (w, h))
            };
            (img, q_w)
        })
        .collect();
    let mut output: Rgba32FImage = Rgba32FImage::new(width, height);
    let combine_mode: Combine = options.get_combine();
    let kappa: f64 = f64::from(DEFAULT_KAPPA);
    let planes: Vec<(&[[f32; 4]], f64)> = warped
        .iter()
        .map(|(img, qw): &(Rgba32FImage, f64)| (&img.as_raw().as_chunks::<4>().0[..w * h], *qw))
        .collect();
    output
        .as_mut()
        .as_chunks_mut::<4>()
        .0
        .par_chunks_exact_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
            let mut samples: Vec<[f32; 4]> = Vec::with_capacity(planes.len());
            let mut weights: Vec<f64> = Vec::with_capacity(planes.len());
            let mut values: Vec<f64> = Vec::with_capacity(planes.len());
            let row_off: usize = y * w;
            for (x, dst) in row.iter_mut().enumerate() {
                samples.clear();
                weights.clear();
                let pidx: usize = row_off + x;
                for &(plane, qw) in &planes {
                    samples.push(plane[pidx]);
                    weights.push(qw);
                }
                *dst = combine::pixel(
                    &mut samples,
                    &mut weights,
                    &mut values,
                    combine_mode,
                    kappa,
                    kappa,
                )
                .0;
            }
        });
    Ok(StackResult {
        image: output,
        used: selected.len(),
        rejected: frames.len() - selected.len(),
        quality,
        decisions,
        offsets: global_offsets,
    })
}

/// Computes a lucky-imaging seeing quality curve and adaptive retention recommendation.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Sequence of equally sized linear frames.
///
/// # Returns
///
/// - `Result<LuckyTelemetry, String>` - Sorted sharpness scores, percentiles and recommended keep fraction.
pub(crate) fn analyze_lucky_telemetry(frames: &[&Rgba32FImage]) -> Result<LuckyTelemetry, String> {
    let _dims: (u32, u32) = registration::validate_frames(frames)?;
    let raw_scores: Vec<f32> = frames
        .par_iter()
        .map(|frame: &&Rgba32FImage| frame_seeing_sharpness(frame))
        .collect();
    let max_raw: f32 = raw_scores.iter().copied().fold(0.0_f32, f32::max);
    let norm_scores: Vec<f32> = raw_scores
        .iter()
        .map(|&s: &f32| {
            if max_raw > 1.0e-12 {
                (s / max_raw).clamp(0.0, 1.0)
            } else {
                1.0
            }
        })
        .collect();
    let mut sorted_indices: Vec<usize> = (0..frames.len()).collect();
    sorted_indices.sort_by(|a: &usize, b: &usize| {
        norm_scores[*b]
            .total_cmp(&norm_scores[*a])
            .then_with(|| a.cmp(b))
    });
    let sorted_scores: Vec<f32> = sorted_indices
        .iter()
        .map(|&idx: &usize| norm_scores[idx])
        .collect();
    let n: usize = sorted_scores.len();
    let mean_quality: f32 = sorted_scores.iter().copied().sum::<f32>() / n as f32;
    let median_quality: f32 = if n.is_multiple_of(2) {
        0.5 * (sorted_scores[n / 2 - 1] + sorted_scores[n / 2])
    } else {
        sorted_scores[n / 2]
    };
    let p90_pos: f32 = (n.saturating_sub(1) as f32) * 0.10;
    let p90_lo: usize = p90_pos.floor() as usize;
    let p90_hi: usize = (p90_lo + 1).min(n - 1);
    let p90_frac: f32 = p90_pos - p90_lo as f32;
    let p90_quality: f32 =
        sorted_scores[p90_lo] * (1.0 - p90_frac) + sorted_scores[p90_hi] * p90_frac;
    let frames_above_50pct: usize = sorted_scores.iter().filter(|s: &&f32| **s >= 0.50).count();
    let frames_above_75pct: usize = sorted_scores.iter().filter(|s: &&f32| **s >= 0.75).count();
    let recommended_keep: f32 = compute_recommended_keep(&sorted_scores);
    Ok(LuckyTelemetry {
        frame_count: n,
        sorted_indices,
        sorted_scores,
        raw_scores,
        mean_quality,
        median_quality,
        p90_quality,
        frames_above_50pct,
        frames_above_75pct,
        recommended_keep,
    })
}

/// Tracks subject drift and recenters every frame onto a stabilized ROI canvas.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Sequence of equally sized linear frames.
/// - `&RoiStabilizeOptions` - Tracking model, target crop dimensions, padding and resampler.
///
/// # Returns
///
/// - `Result<(Vec<Rgba32FImage>, Vec<Offset>), String>` - Stabilized ROI frames and measured offsets.
pub(crate) fn stabilize_roi(
    frames: &[&Rgba32FImage],
    options: &RoiStabilizeOptions,
) -> Result<(Vec<Rgba32FImage>, Vec<Offset>), String> {
    let (width, height): (u32, u32) = registration::validate_frames(frames)?;
    let search_rad: usize = options.get_search_radius();
    if !(1..=128).contains(&search_rad) {
        return Err(String::from(ROI_SEARCH_ERROR));
    }
    let padding: u32 = options.get_padding();
    if padding > 512 {
        return Err(String::from(ROI_PADDING_ERROR));
    }
    let req_w: u32 = options.get_crop_width();
    let req_h: u32 = options.get_crop_height();
    if req_w == 1 || req_h == 1 {
        return Err(String::from(ROI_CROP_ERROR));
    }
    let offsets: Vec<Offset> =
        registration::measure_global_offsets(frames, options.get_registration(), search_rad)?;
    let (ref_cx, ref_cy, auto_diam): (f32, f32, u32) =
        if options.get_registration() == Registration::Planet {
            match registration::planet_center_and_radius(frames[0]) {
                Some((cx, cy, rad)) => (cx, cy, (rad * 2.0).ceil() as u32),
                None => (width as f32 * 0.5, height as f32 * 0.5, width.min(height)),
            }
        } else {
            (width as f32 * 0.5, height as f32 * 0.5, width.min(height))
        };
    let crop_w: u32 = if req_w > 0 {
        req_w
    } else {
        auto_diam
            .saturating_add(padding.saturating_mul(2))
            .clamp(2, width)
    };
    let crop_h: u32 = if req_h > 0 {
        req_h
    } else {
        auto_diam
            .saturating_add(padding.saturating_mul(2))
            .clamp(2, height)
    };
    let img_cx: f32 = width as f32 * 0.5;
    let img_cy: f32 = height as f32 * 0.5;
    let half_cw: f32 = crop_w as f32 * 0.5;
    let half_ch: f32 = crop_h as f32 * 0.5;
    let filter: ResampleFilter = options.get_resample();
    let stabilized: Vec<Rgba32FImage> = frames
        .par_iter()
        .enumerate()
        .map(|(idx, frame): (usize, &&Rgba32FImage)| {
            let off: Offset = offsets[idx];
            let (sin_r, cos_r): (f32, f32) = off.get_rotation().sin_cos();
            let dx: f32 = off.get_dx();
            let dy: f32 = off.get_dy();
            let mut crop: Rgba32FImage = Rgba32FImage::new(crop_w, crop_h);
            let stride: usize = crop_w as usize * 4;
            crop.as_mut().par_chunks_mut(stride).enumerate().for_each(
                |(oy, row): (usize, &mut [f32])| {
                    let ry: f32 = ref_cy + (oy as f32 + 0.5 - half_ch);
                    let uy: f32 = ry - img_cy;
                    for ox in 0..crop_w as usize {
                        let rx: f32 = ref_cx + (ox as f32 + 0.5 - half_cw);
                        let ux: f32 = rx - img_cx;
                        let sx: f32 = img_cx + dx + cos_r * ux - sin_r * uy - 0.5;
                        let sy: f32 = img_cy + dy + sin_r * ux + cos_r * uy - 0.5;
                        let px: [f32; 4] = Resampler::sample(frame, sx, sy, filter, false);
                        row[ox * 4..ox * 4 + 4].copy_from_slice(&px);
                    }
                },
            );
            crop
        })
        .collect();
    Ok((stabilized, offsets))
}

/// Returns the color channel index (`0=R, 1=G, 2=B`) for a Bayer CFA photosite coordinate.
///
/// # Arguments
///
/// - `BayerPattern` - Sensor 2x2 Bayer CFA mosaic layout.
/// - `usize` - Horizontal photosite coordinate.
/// - `usize` - Vertical photosite coordinate.
///
/// # Returns
///
/// - `usize` - Channel index (`0`, `1`, or `2`).
fn bayer_channel(pattern: BayerPattern, x: usize, y: usize) -> usize {
    let odd_x: bool = (x & 1) == 1;
    let odd_y: bool = (y & 1) == 1;
    match (pattern, odd_x, odd_y) {
        (BayerPattern::Rggb, false, false)
        | (BayerPattern::Bggr, true, true)
        | (BayerPattern::Grbg, true, false)
        | (BayerPattern::Gbrg, false, true) => 0,
        (BayerPattern::Rggb, true, true)
        | (BayerPattern::Bggr, false, false)
        | (BayerPattern::Grbg, false, true)
        | (BayerPattern::Gbrg, true, false) => 2,
        _ => 1,
    }
}

/// Builds a smooth bilinearly demosaiced proxy image solely for CFA frame registration.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Raw Bayer CFA frame.
/// - `BayerPattern` - Sensor 2x2 Bayer mosaic pattern.
///
/// # Returns
///
/// - `Rgba32FImage` - Bilinearly demosaiced RGB proxy image.
fn demosaic_proxy(frame: &Rgba32FImage, pattern: BayerPattern) -> Rgba32FImage {
    let (width, height): (u32, u32) = frame.dimensions();
    let w: usize = width as usize;
    let h: usize = height as usize;
    let src: &[[f32; 4]] = &frame.as_raw().as_chunks::<4>().0[..w * h];
    let mut proxy: Rgba32FImage = Rgba32FImage::new(width, height);
    let dst: &mut [[f32; 4]] = &mut proxy.as_mut().as_chunks_mut::<4>().0[..w * h];
    dst.par_chunks_exact_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
            let y0: usize = y.saturating_sub(1);
            let y1: usize = (y + 1).min(h - 1);
            for (x, slot) in row.iter_mut().enumerate() {
                let x0: usize = x.saturating_sub(1);
                let x1: usize = (x + 1).min(w - 1);
                let mut sums: [f32; 3] = [0.0; 3];
                let mut cnts: [f32; 3] = [0.0; 3];
                for ny in y0..=y1 {
                    let row_off: usize = ny * w;
                    for nx in x0..=x1 {
                        let ch: usize = bayer_channel(pattern, nx, ny);
                        let p: [f32; 4] = src[row_off + nx];
                        if p[3] > 0.0 {
                            sums[ch] += p[ch];
                            cnts[ch] += 1.0;
                        }
                    }
                }
                let center_a: f32 = src[y * w + x][3];
                let r: f32 = if cnts[0] > 0.0 {
                    sums[0] / cnts[0]
                } else {
                    0.0
                };
                let g: f32 = if cnts[1] > 0.0 {
                    sums[1] / cnts[1]
                } else {
                    0.0
                };
                let b: f32 = if cnts[2] > 0.0 {
                    sums[2] / cnts[2]
                } else {
                    0.0
                };
                *slot = [r, g, b, center_a];
            }
        });
    proxy
}

/// Computes per-CFA-channel sky normalization adjustments across input Bayer frames.
///
/// # Arguments
///
/// - `&[&Rgba32FImage]` - Raw Bayer CFA frames.
/// - `BayerPattern` - Sensor Bayer mosaic pattern.
/// - `SkyNormalization` - Requested background normalization mode.
///
/// # Returns
///
/// - `Vec<([f32; 3], [f32; 3])>` - Per-frame `(slope, bias)` adjustments per color channel.
fn compute_bayer_sky_adjustments(
    frames: &[&Rgba32FImage],
    pattern: BayerPattern,
    mode: SkyNormalization,
) -> Vec<([f32; 3], [f32; 3])> {
    if mode == SkyNormalization::None || frames.len() <= 1 {
        return vec![([1.0; 3], [0.0; 3]); frames.len()];
    }
    let ref_sky: [f64; 3] = estimate_bayer_sky(frames[0], pattern);
    frames
        .par_iter()
        .enumerate()
        .map(|(idx, frame): (usize, &&Rgba32FImage)| {
            if idx == 0 {
                return ([1.0; 3], [0.0; 3]);
            }
            let sky: [f64; 3] = estimate_bayer_sky(frame, pattern);
            let mut slope: [f32; 3] = [1.0; 3];
            let mut bias: [f32; 3] = [0.0; 3];
            for ch in 0..3 {
                match mode {
                    SkyNormalization::None => {}
                    SkyNormalization::Additive => {
                        bias[ch] = (ref_sky[ch] - sky[ch]) as f32;
                    }
                    SkyNormalization::Multiplicative => {
                        if sky[ch].abs() > 1.0e-7 {
                            slope[ch] = (ref_sky[ch] / sky[ch]).clamp(0.1, 10.0) as f32;
                        }
                    }
                }
            }
            (slope, bias)
        })
        .collect()
}

/// Estimates per-channel sky medians directly from native Bayer photosites.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Raw Bayer CFA frame.
/// - `BayerPattern` - Sensor Bayer pattern.
///
/// # Returns
///
/// - `[f64; 3]` - Per-channel sky medians.
fn estimate_bayer_sky(frame: &Rgba32FImage, pattern: BayerPattern) -> [f64; 3] {
    let (width, height): (u32, u32) = frame.dimensions();
    let w: usize = width as usize;
    let total: usize = w * height as usize;
    let pixels: &[[f32; 4]] = &frame.as_raw().as_chunks::<4>().0[..total];
    let step: usize = (total / BAYER_SKY_SAMPLES).max(1);
    let mut vals: [Vec<f64>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut idx: usize = 0;
    while idx < total {
        let p: [f32; 4] = pixels[idx];
        if p[3] > 0.5 {
            let ch: usize = bayer_channel(pattern, idx % w, idx / w);
            if p[ch].is_finite() {
                vals[ch].push(f64::from(p[ch]));
            }
        }
        idx += step;
    }
    let mut out: [f64; 3] = [0.0; 3];
    for ch in 0..3 {
        if !vals[ch].is_empty() {
            out[ch] = combine::median(&mut vals[ch]);
        }
    }
    out
}

/// Combines single-channel drizzle drops with optional MAD rejection for 4+ samples.
///
/// # Arguments
///
/// - `&[[f64; 3]]` - Drop samples `[value, area * alpha, area]`.
/// - `&mut Vec<f64>` - Reusable scratch buffer for MAD calculation.
///
/// # Returns
///
/// - `Option<(f64, f64)>` - Combined `(value, alpha_coverage)` or `None` when uncovered.
fn combine_channel_drops(drops: &[[f64; 3]], scratch: &mut Vec<f64>) -> Option<(f64, f64)> {
    if drops.is_empty() {
        return None;
    }
    let mut sum_v: f64 = 0.0;
    let mut sum_w: f64 = 0.0;
    let mut sum_a: f64 = 0.0;
    if drops.len() >= 4 {
        scratch.clear();
        scratch.extend(drops.iter().map(|d: &[f64; 3]| d[0]));
        let med: f64 = combine::median(scratch);
        for v in scratch.iter_mut() {
            *v = (*v - med).abs();
        }
        let sigma: f64 = combine::median(scratch) * MAD_SIGMA;
        let bound: f64 = (REJECT_KAPPA * sigma).max(1.0e-5);
        for d in drops {
            if (d[0] - med).abs() <= bound {
                sum_v += d[0] * d[1];
                sum_w += d[1];
                sum_a += d[2];
            }
        }
    }
    if sum_w <= WEIGHT_EPSILON {
        for d in drops {
            sum_v += d[0] * d[1];
            sum_w += d[1];
            sum_a += d[2];
        }
    }
    if sum_w > WEIGHT_EPSILON && sum_a > WEIGHT_EPSILON {
        Some((sum_v / sum_w, (sum_w / sum_a).clamp(0.0, 1.0)))
    } else {
        None
    }
}

/// Fills uncovered interior CFA channels and alpha gaps from covered neighbors within the Bayer pitch.
///
/// # Arguments
///
/// - `&mut Rgba32FImage` - Bayer-drizzled output image modified in place.
/// - `&[u8]` - Per-pixel 3-bit RGB coverage plus bit-3 opaque frame-support mask.
/// - `(usize, usize)` - Output `(width, height)`.
/// - `usize` - Drizzle linear magnification factor in `1..=3`.
fn fill_bayer_holes(
    output: &mut Rgba32FImage,
    coverage: &[u8],
    dims: (usize, usize),
    scale: usize,
) {
    let (w, h): (usize, usize) = dims;
    let needs_fill: bool = coverage.iter().any(|&c: &u8| {
        let rgb_cov: u8 = c & 7;
        let in_frame: bool = (c & 8) != 0;
        let has_partial: bool = rgb_cov != 0;
        rgb_cov != 7 && (has_partial || in_frame)
    });
    if !needs_fill {
        return;
    }
    let max_rad: usize = (scale * 2).max(2);
    let snapshot: Vec<[f32; 4]> = output.as_raw().as_chunks::<4>().0[..w * h].to_vec();
    let dst: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..w * h];
    dst.par_chunks_exact_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
            for (x, pixel) in row.iter_mut().enumerate() {
                let cov: u8 = coverage[y * w + x];
                let rgb_cov: u8 = cov & 7;
                let in_frame: bool = (cov & 8) != 0;
                if rgb_cov == 7 || (rgb_cov == 0 && !in_frame) {
                    continue;
                }
                for ch in 0..3 {
                    if (rgb_cov & (1_u8 << ch)) != 0 {
                        continue;
                    }
                    let bit: u8 = 1_u8 << ch;
                    for rad in 1..=max_rad {
                        let y0: usize = y.saturating_sub(rad);
                        let y1: usize = (y + rad).min(h - 1);
                        let x0: usize = x.saturating_sub(rad);
                        let x1: usize = (x + rad).min(w - 1);
                        let mut sum_v: f32 = 0.0;
                        let mut sum_w: f32 = 0.0;
                        for ny in y0..=y1 {
                            let dy: f32 = ny as f32 - y as f32;
                            let dy2: f32 = dy * dy;
                            let row_off: usize = ny * w;
                            for nx in x0..=x1 {
                                let nidx: usize = row_off + nx;
                                if (coverage[nidx] & bit) != 0 {
                                    let dx: f32 = nx as f32 - x as f32;
                                    let inv_d2: f32 = 1.0 / (dx * dx + dy2).max(1.0);
                                    sum_v += snapshot[nidx][ch] * inv_d2;
                                    sum_w += inv_d2;
                                }
                            }
                        }
                        if sum_w > 0.0 {
                            pixel[ch] = sum_v / sum_w;
                            break;
                        }
                    }
                }
                if rgb_cov == 0 {
                    for rad in 1..=max_rad {
                        let y0: usize = y.saturating_sub(rad);
                        let y1: usize = (y + rad).min(h - 1);
                        let x0: usize = x.saturating_sub(rad);
                        let x1: usize = (x + rad).min(w - 1);
                        let mut sum_a: f32 = 0.0;
                        let mut sum_w: f32 = 0.0;
                        for ny in y0..=y1 {
                            let dy: f32 = ny as f32 - y as f32;
                            let dy2: f32 = dy * dy;
                            let row_off: usize = ny * w;
                            for nx in x0..=x1 {
                                let nidx: usize = row_off + nx;
                                if (coverage[nidx] & 7) != 0 {
                                    let dx: f32 = nx as f32 - x as f32;
                                    let inv_d2: f32 = 1.0 / (dx * dx + dy2).max(1.0);
                                    sum_a += snapshot[nidx][3] * inv_d2;
                                    sum_w += inv_d2;
                                }
                            }
                        }
                        if sum_w > 0.0 {
                            pixel[3] = (sum_a / sum_w).clamp(0.0, 1.0);
                            break;
                        }
                    }
                }
            }
        });
}

/// Validates adaptive Alignment Point option bounds.
///
/// # Arguments
///
/// - `&AdaptiveApOptions` - Adaptive AP options to validate.
///
/// # Returns
///
/// - `Result<(), String>` - Unit ok or descriptive validation error.
fn validate_ap_options(options: &AdaptiveApOptions) -> Result<(), String> {
    let min_sz: u32 = options.get_min_ap_size();
    let max_sz: u32 = options.get_max_ap_size();
    let min_bad: bool = min_sz < 8;
    let max_bad: bool = max_sz < min_sz || max_sz > 256;
    if min_bad || max_bad {
        return Err(String::from(AP_SIZE_ERROR));
    }
    let min_c: f32 = options.get_min_contrast();
    if !min_c.is_finite() || !(0.0..=1.0).contains(&min_c) {
        return Err(String::from(AP_CONTRAST_ERROR));
    }
    if !(1..=1024).contains(&options.get_max_points()) {
        return Err(String::from(AP_MAX_POINTS_ERROR));
    }
    if !(1..=64).contains(&options.get_search_radius()) {
        return Err(String::from(AP_SEARCH_ERROR));
    }
    let keep: f32 = options.get_keep();
    if !keep.is_finite() || !(0.0..=1.0).contains(&keep) {
        return Err(String::from(KEEP_ERROR));
    }
    Ok(())
}

/// Recursively inspects a quadtree tile and emits multi-scale Alignment Points on textured regions.
///
/// # Arguments
///
/// - `&[f32]` - Reference luminance plane.
/// - `(usize, usize)` - Image `(width, height)`.
/// - `(usize, usize, usize)` - Tile origin and side `(x0, y0, size)`.
/// - `(usize, f32, f32)` - Constraints `(min_size, lit_thresh, min_contrast)`.
/// - `&mut Vec<AlignmentPoint>` - Accumulator for accepted Alignment Points.
fn subdivide_ap_tile(
    luma: &[f32],
    dims: (usize, usize),
    tile: (usize, usize, usize),
    limits: (usize, f32, f32),
    out: &mut Vec<AlignmentPoint>,
) {
    let (w, h): (usize, usize) = dims;
    let (x0, y0, size): (usize, usize, usize) = tile;
    let (min_size, lit_thresh, min_contrast): (usize, f32, f32) = limits;
    let x1: usize = (x0 + size).min(w);
    let y1: usize = (y0 + size).min(h);
    let tw: usize = x1.saturating_sub(x0);
    let th: usize = y1.saturating_sub(y0);
    let area: usize = tw * th;
    if area == 0 {
        return;
    }
    let mut sum: f64 = 0.0;
    let mut sum_sq: f64 = 0.0;
    let mut grad_sum: f64 = 0.0;
    let mut lit_count: usize = 0;
    for y in y0..y1 {
        let row: usize = y * w;
        let next_row: usize = (y + 1).min(h - 1) * w;
        for x in x0..x1 {
            let v: f32 = luma[row + x];
            if v >= lit_thresh {
                lit_count += 1;
            }
            let vf: f64 = f64::from(v);
            sum += vf;
            sum_sq += vf * vf;
            let rx: f32 = luma[row + (x + 1).min(w - 1)];
            let by: f32 = luma[next_row + x];
            grad_sum += f64::from((rx - v).hypot(by - v));
        }
    }
    let lit_frac: f32 = lit_count as f32 / area as f32;
    if lit_frac < 0.10 {
        return;
    }
    let mean: f64 = sum / area as f64;
    let std_dev: f32 = (sum_sq / area as f64 - mean * mean).max(0.0).sqrt() as f32;
    let grad_mean: f32 = (grad_sum / area as f64) as f32;
    let contrast: f32 = std_dev + grad_mean;
    let half: usize = size / 2;
    let can_split: bool = half >= min_size && tw >= min_size * 2 && th >= min_size * 2;
    let should_split: bool = contrast >= min_contrast * 1.8 || lit_frac < 0.75;
    if can_split && should_split {
        for qy in 0..2 {
            for qx in 0..2 {
                subdivide_ap_tile(
                    luma,
                    dims,
                    (x0 + qx * half, y0 + qy * half, half),
                    limits,
                    out,
                );
            }
        }
        return;
    }
    let cx: f32 = x0 as f32 + tw as f32 * 0.5;
    let cy: f32 = y0 as f32 + th as f32 * 0.5;
    let center_luma: f32 = luma[(cy as usize).min(h - 1) * w + (cx as usize).min(w - 1)];
    if center_luma >= lit_thresh && lit_frac >= 0.35 && contrast >= min_contrast {
        out.push(AlignmentPoint {
            x: cx,
            y: cy,
            radius: ((size / 2) as u32).max(4),
            contrast,
        });
    }
}

/// Computes a zero-mean 3x3 high-pass luminance plane for local AP correlation.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear source frame.
///
/// # Returns
///
/// - `Vec<f32>` - Row-major high-pass luminance texture.
fn highpass_luma(image: &Rgba32FImage) -> Vec<f32> {
    let (width, height): (u32, u32) = image.dimensions();
    let w: usize = width as usize;
    let h: usize = height as usize;
    let pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..w * h];
    let luma: Vec<f32> = pixels
        .par_iter()
        .map(|p: &[f32; 4]| p[3].clamp(0.0, 1.0) * (0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]))
        .collect();
    let mut hp: Vec<f32> = vec![0.0; w * h];
    let last_x: usize = w - 1;
    let last_y: usize = h - 1;
    hp.par_chunks_exact_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [f32])| {
            let r0: &[f32] = &luma[y.saturating_sub(1) * w..][..w];
            let r1: &[f32] = &luma[y * w..][..w];
            let r2: &[f32] = &luma[(y + 1).min(last_y) * w..][..w];
            for (x, slot) in row.iter_mut().enumerate() {
                let xm: usize = x.saturating_sub(1);
                let xp: usize = (x + 1).min(last_x);
                let avg: f32 =
                    (r0[xm] + r0[x] + r0[xp] + r1[xm] + r1[x] + r1[xp] + r2[xm] + r2[x] + r2[xp])
                        * (1.0 / 9.0);
                *slot = r1[x] - avg;
            }
        });
    hp
}

/// Tracks one Alignment Point's local subpixel displacement using NCC and parabolic refinement.
///
/// # Arguments
///
/// - `(&[f32], &[f32], usize, usize)` - Reference texture, target texture, width and height.
/// - `AlignmentPoint` - Alignment point position and correlation radius.
/// - `(f32, f32)` - Prior global `(dx, dy)` displacement.
/// - `i32` - Local search radius in pixels.
///
/// # Returns
///
/// - `Option<[f32; 6]>` - Tracked node `[x, y, radius, dx, dy, score]` or `None` on weak match.
fn track_ap_shift(
    planes: (&[f32], &[f32], usize, usize),
    ap: AlignmentPoint,
    prior: (f32, f32),
    search_rad: i32,
) -> Option<[f32; 6]> {
    let (ref_tex, tgt_tex, w, h): (&[f32], &[f32], usize, usize) = planes;
    let cx: i32 = ap.get_x().floor() as i32;
    let cy: i32 = ap.get_y().floor() as i32;
    let patch_r: i32 = (ap.get_radius() as i32).clamp(4, 24);
    let stride: i32 = if patch_r > 14 { 2 } else { 1 };
    let base_dx: i32 = prior.0.round() as i32;
    let base_dy: i32 = prior.1.round() as i32;
    let mut best_score: f32 = f32::NEG_INFINITY;
    let mut best_dx: i32 = base_dx;
    let mut best_dy: i32 = base_dy;
    for sy in -search_rad..=search_rad {
        for sx in -search_rad..=search_rad {
            let cand_dx: i32 = base_dx + sx;
            let cand_dy: i32 = base_dy + sy;
            if let Some(score) = ncc_int(
                (ref_tex, tgt_tex, w, h),
                (cx, cy),
                (cand_dx, cand_dy),
                (patch_r, stride),
            ) && score > best_score
            {
                best_score = score;
                best_dx = cand_dx;
                best_dy = cand_dy;
            }
        }
    }
    if best_score < 0.1 {
        return None;
    }
    let left: f32 = ncc_int(
        (ref_tex, tgt_tex, w, h),
        (cx, cy),
        (best_dx - 1, best_dy),
        (patch_r, stride),
    )
    .unwrap_or(best_score);
    let right: f32 = ncc_int(
        (ref_tex, tgt_tex, w, h),
        (cx, cy),
        (best_dx + 1, best_dy),
        (patch_r, stride),
    )
    .unwrap_or(best_score);
    let up: f32 = ncc_int(
        (ref_tex, tgt_tex, w, h),
        (cx, cy),
        (best_dx, best_dy - 1),
        (patch_r, stride),
    )
    .unwrap_or(best_score);
    let down: f32 = ncc_int(
        (ref_tex, tgt_tex, w, h),
        (cx, cy),
        (best_dx, best_dy + 1),
        (patch_r, stride),
    )
    .unwrap_or(best_score);
    let sub_x: f32 = parabolic_peak(left, best_score, right);
    let sub_y: f32 = parabolic_peak(up, best_score, down);
    Some([
        ap.get_x(),
        ap.get_y(),
        ap.get_radius() as f32,
        best_dx as f32 + sub_x,
        best_dy as f32 + sub_y,
        best_score,
    ])
}

/// Evaluates zero-mean normalized cross-correlation at an integer displacement.
///
/// # Arguments
///
/// - `(&[f32], &[f32], usize, usize)` - Reference texture, target texture, width and height.
/// - `(i32, i32)` - Patch center `(cx, cy)`.
/// - `(i32, i32)` - Candidate shift `(dx, dy)`.
/// - `(i32, i32)` - Patch `(radius, stride)`.
///
/// # Returns
///
/// - `Option<f32>` - Correlation score in `-1.0..=1.0`, or `None` when variance is degenerate.
fn ncc_int(
    planes: (&[f32], &[f32], usize, usize),
    center: (i32, i32),
    shift: (i32, i32),
    patch: (i32, i32),
) -> Option<f32> {
    let (ref_tex, tgt_tex, w, h): (&[f32], &[f32], usize, usize) = planes;
    let (cx, cy): (i32, i32) = center;
    let (dx, dy): (i32, i32) = shift;
    let (rad, stride): (i32, i32) = patch;
    let w_i32: i32 = w as i32;
    let h_i32: i32 = h as i32;
    let mut sum_a: f64 = 0.0;
    let mut sum_b: f64 = 0.0;
    let mut sum_aa: f64 = 0.0;
    let mut sum_bb: f64 = 0.0;
    let mut sum_ab: f64 = 0.0;
    let mut count: usize = 0;
    let mut ry: i32 = -rad;
    while ry <= rad {
        let y0: i32 = cy + ry;
        let y1: i32 = y0 + dy;
        let valid_y: bool = y0 >= 0 && y0 < h_i32 && y1 >= 0 && y1 < h_i32;
        if valid_y {
            let ref_row: usize = y0 as usize * w;
            let tgt_row: usize = y1 as usize * w;
            let mut rx: i32 = -rad;
            while rx <= rad {
                let x0: i32 = cx + rx;
                let x1: i32 = x0 + dx;
                let valid_x: bool = x0 >= 0 && x0 < w_i32 && x1 >= 0 && x1 < w_i32;
                if valid_x {
                    let a: f64 = f64::from(ref_tex[ref_row + x0 as usize]);
                    let b: f64 = f64::from(tgt_tex[tgt_row + x1 as usize]);
                    sum_a += a;
                    sum_b += b;
                    sum_aa += a * a;
                    sum_bb += b * b;
                    sum_ab += a * b;
                    count += 1;
                }
                rx += stride;
            }
        }
        ry += stride;
    }
    if count < 9 {
        return None;
    }
    let inv_n: f64 = 1.0 / count as f64;
    let var_a: f64 = sum_aa - sum_a * sum_a * inv_n;
    let var_b: f64 = sum_bb - sum_b * sum_b * inv_n;
    let denom: f64 = (var_a * var_b).sqrt();
    if denom <= 1.0e-12 {
        return None;
    }
    let cov: f64 = sum_ab - sum_a * sum_b * inv_n;
    Some((cov / denom) as f32)
}

/// Refines a discrete 1D correlation peak with a clamped parabolic fit.
///
/// # Arguments
///
/// - `f32` - Left neighbor score.
/// - `f32` - Center peak score.
/// - `f32` - Right neighbor score.
///
/// # Returns
///
/// - `f32` - Subpixel offset clamped to `-0.5..=0.5`.
fn parabolic_peak(left: f32, center: f32, right: f32) -> f32 {
    let denom: f32 = left - 2.0 * center + right;
    if denom.abs() <= 1.0e-6 {
        0.0
    } else {
        (0.5 * (left - right) / denom).clamp(-0.5, 0.5)
    }
}

/// Warps a frame onto reference coordinates using localized IDW-blended Alignment Point shifts.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source frame to warp.
/// - `&[[f32; 6]]` - Tracked AP nodes `[x, y, radius, dx, dy, score]`.
/// - `(usize, usize)` - Frame `(width, height)`.
///
/// # Returns
///
/// - `Rgba32FImage` - Locally warped linear frame.
fn warp_with_aps(frame: &Rgba32FImage, nodes: &[[f32; 6]], dims: (usize, usize)) -> Rgba32FImage {
    let (w, h): (usize, usize) = dims;
    let mut warped: Rgba32FImage = Rgba32FImage::new(w as u32, h as u32);
    let stride: usize = w * 4;
    warped
        .as_mut()
        .par_chunks_mut(stride)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [f32])| {
            let py: f32 = y as f32 + 0.5;
            for x in 0..w {
                let px: f32 = x as f32 + 0.5;
                let mut sum_w: f32 = 0.0;
                let mut sum_dx: f32 = 0.0;
                let mut sum_dy: f32 = 0.0;
                for n in nodes {
                    let d2: f32 = (px - n[0]).powi(2) + (py - n[1]).powi(2);
                    let core: f32 = (n[2] * 0.75).max(4.0);
                    let denom: f32 = d2 + core * core;
                    let w_i: f32 = n[5].max(0.05) / (denom * denom);
                    sum_w += w_i;
                    sum_dx += w_i * n[3];
                    sum_dy += w_i * n[4];
                }
                let dx: f32 = if sum_w > 0.0 { sum_dx / sum_w } else { 0.0 };
                let dy: f32 = if sum_w > 0.0 { sum_dy / sum_w } else { 0.0 };
                let sx: f32 = x as f32 + dx;
                let sy: f32 = y as f32 + dy;
                let sample: [f32; 4] =
                    Resampler::sample(frame, sx, sy, ResampleFilter::Bicubic, false);
                row[x * 4..x * 4 + 4].copy_from_slice(&sample);
            }
        });
    warped
}

/// Measures multi-scale Laplacian and Sobel seeing sharpness for one frame.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear frame to evaluate.
///
/// # Returns
///
/// - `f32` - Non-negative raw seeing sharpness score.
fn frame_seeing_sharpness(frame: &Rgba32FImage) -> f32 {
    let (width, height): (u32, u32) = frame.dimensions();
    let w: usize = width as usize;
    let h: usize = height as usize;
    let pixels: &[[f32; 4]] = &frame.as_raw().as_chunks::<4>().0[..w * h];
    let step: usize = if w * h > TELEMETRY_SAMPLE_LIMIT {
        ((w * h) / TELEMETRY_SAMPLE_LIMIT).isqrt().max(1)
    } else {
        1
    };
    let mut sum: f64 = 0.0;
    let mut count: usize = 0;
    let mut y: usize = 1;
    while y + 1 < h {
        let r0: usize = (y - 1) * w;
        let r1: usize = y * w;
        let r2: usize = (y + 1) * w;
        let mut x: usize = 1;
        while x + 1 < w {
            let c: f64 = pixel_luma(pixels[r1 + x]);
            let l: f64 = pixel_luma(pixels[r1 + x - 1]);
            let r: f64 = pixel_luma(pixels[r1 + x + 1]);
            let u: f64 = pixel_luma(pixels[r0 + x]);
            let d: f64 = pixel_luma(pixels[r2 + x]);
            let lap: f64 = (4.0 * c - l - r - u - d).abs();
            let grad: f64 = (r - l).hypot(d - u) * 0.5;
            sum += lap + grad;
            count += 1;
            x += step;
        }
        y += step;
    }
    if count == 0 {
        0.0
    } else {
        (sum / count as f64) as f32
    }
}

/// Computes alpha-weighted linear luminance of one pixel.
///
/// # Arguments
///
/// - `[f32; 4]` - Linear RGBA pixel.
///
/// # Returns
///
/// - `f64` - Alpha-weighted luminance.
fn pixel_luma(p: [f32; 4]) -> f64 {
    f64::from(p[3].clamp(0.0, 1.0))
        * (0.2126 * f64::from(p[0]) + 0.7152 * f64::from(p[1]) + 0.0722 * f64::from(p[2]))
}

/// Estimates a seeing-adaptive recommended keep fraction from descending normalized quality scores.
///
/// # Arguments
///
/// - `&[f32]` - Descending normalized quality scores in `0.0..=1.0`.
///
/// # Returns
///
/// - `f32` - Recommended retention fraction clamped to `0.10..=1.0`.
fn compute_recommended_keep(sorted_scores: &[f32]) -> f32 {
    let n: usize = sorted_scores.len();
    if n <= 1 {
        return 1.0;
    }
    let s0: f32 = sorted_scores[0];
    let s1: f32 = sorted_scores[n - 1];
    if (s0 - s1).abs() < 0.05 {
        return 0.8;
    }
    let mut best_idx: usize = 0;
    let mut best_dist: f32 = f32::NEG_INFINITY;
    let denom: f32 = (n - 1) as f32;
    for (i, &score) in sorted_scores.iter().enumerate() {
        let t: f32 = i as f32 / denom;
        let chord: f32 = s0 + (s1 - s0) * t;
        let dist: f32 = score - chord;
        if dist > best_dist {
            best_dist = dist;
            best_idx = i;
        }
    }
    let knee_frac: f32 = (best_idx + 1) as f32 / n as f32;
    let above_60: f32 =
        sorted_scores.iter().filter(|s: &&f32| **s >= 0.60).count() as f32 / n as f32;
    (0.5 * (knee_frac + above_60)).clamp(0.10, 1.0)
}
