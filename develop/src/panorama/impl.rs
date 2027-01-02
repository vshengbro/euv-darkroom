use super::*;

/// Inherent helpers for [`PanoramaProjection`].
impl PanoramaProjection {
    /// Return the stable snake_case key for this projection mode.
    ///
    /// # Returns
    ///
    /// - `&'static str` - Machine-readable projection key.
    pub fn key(self) -> &'static str {
        match self {
            Self::Planar => PROJ_PLANAR,
            Self::Cylindrical => PROJ_CYLINDRICAL,
            Self::Spherical => PROJ_SPHERICAL,
        }
    }

    /// Parse a panorama projection mode from its key name.
    ///
    /// # Arguments
    ///
    /// - `&str` - Projection key.
    ///
    /// # Returns
    ///
    /// - `Option<PanoramaProjection>` - Parsed projection when recognized.
    pub fn from_key(name: &str) -> Option<PanoramaProjection> {
        match name.trim().to_ascii_lowercase().as_str() {
            PROJ_PLANAR => Some(Self::Planar),
            PROJ_CYLINDRICAL => Some(Self::Cylindrical),
            PROJ_SPHERICAL => Some(Self::Spherical),
            _ => None,
        }
    }
}

/// Inherent helpers for [`PanoramaBlendMode`].
impl PanoramaBlendMode {
    /// Return the stable snake_case key for this blending mode.
    ///
    /// # Returns
    ///
    /// - `&'static str` - Machine-readable blend mode key.
    pub fn key(self) -> &'static str {
        match self {
            Self::MultiBand => BLEND_MULTIBAND,
            Self::Feather => BLEND_FEATHER,
        }
    }

    /// Parse a panorama blending mode from its key name.
    ///
    /// # Arguments
    ///
    /// - `&str` - Blend mode key.
    ///
    /// # Returns
    ///
    /// - `Option<PanoramaBlendMode>` - Parsed blend mode when recognized.
    pub fn from_key(name: &str) -> Option<PanoramaBlendMode> {
        match name.trim().to_ascii_lowercase().as_str() {
            BLEND_MULTIBAND => Some(Self::MultiBand),
            BLEND_FEATHER => Some(Self::Feather),
            _ => None,
        }
    }
}

/// Default cylindrical multi-band panorama stitching configuration.
impl Default for PanoramaOptions {
    /// Construct default cylindrical multi-band panorama options with exposure compensation enabled.
    ///
    /// # Returns
    ///
    /// - `Self` - Default panorama stitching options.
    fn default() -> Self {
        Self {
            projection: PanoramaProjection::Cylindrical,
            blend_mode: PanoramaBlendMode::MultiBand,
            focal_length_px: 0.0,
            blend_bands: 5,
            ransac_threshold_px: 3.0,
            exposure_compensate: true,
        }
    }
}

/// Panorama stitching engine on [`Develop`].
impl Develop {
    /// Stitch ordered overlapping frames into a seamless panorama using feature matching, RANSAC registration, projection warping, exposure compensation, and multi-band or feathered seam blending.
    ///
    /// # Arguments
    ///
    /// - `&[&Rgba32FImage]` - Two or more ordered overlapping linear RGBA32F frames.
    /// - `&PanoramaOptions` - Projection, blending, focal length, RANSAC, and exposure settings.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Seamless stitched panorama image or alignment error.
    pub fn stitch_panorama(
        frames: &[&Rgba32FImage],
        options: &PanoramaOptions,
    ) -> Result<Rgba32FImage, String> {
        if frames.len() < 2 {
            return Err(ERROR_PANO_FRAMES.to_owned());
        }
        for frame in frames {
            if frame.width() == 0 || frame.height() == 0 {
                return Err(ERROR_PANO_FRAMES.to_owned());
            }
        }
        let projection: PanoramaProjection = options.get_projection();
        let focal: f32 = options.get_focal_length_px();
        let projected: Vec<ProjectedFrame> = frames
            .iter()
            .map(|frame: &&Rgba32FImage| project_frame(frame, projection, focal))
            .collect();
        let keypoints: Vec<Vec<PanoKeypoint>> = projected.iter().map(extract_keypoints).collect();
        let count: usize = projected.len();
        let mut pairwise: Vec<[f64; 9]> = Vec::with_capacity(count - 1);
        let thresh: f32 = options.get_ransac_threshold_px();
        for i in 0..count - 1 {
            let h: [f64; 9] = estimate_pairwise_transform(
                &projected[i],
                &projected[i + 1],
                &keypoints[i + 1],
                &keypoints[i],
                projection,
                thresh,
            )?;
            pairwise.push(h);
        }
        let ref_idx: usize = count / 2;
        let identity: [f64; 9] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        let mut global_h: Vec<[f64; 9]> = vec![identity; count];
        for i in (0..ref_idx).rev() {
            let inv_pair: [f64; 9] =
                mat3_inv_f64(pairwise[i]).ok_or_else(|| ERROR_PANO_ALIGN.to_owned())?;
            global_h[i] = mat3_mul_f64(global_h[i + 1], inv_pair);
        }
        for i in ref_idx + 1..count {
            global_h[i] = mat3_mul_f64(global_h[i - 1], pairwise[i - 1]);
        }
        let mut gains: Vec<f32> = vec![1.0; count];
        if options.get_exposure_compensate() {
            for i in (0..ref_idx).rev() {
                let ratio_next_to_cur: f32 =
                    estimate_exposure_ratio(&projected[i], &projected[i + 1], pairwise[i]);
                gains[i] = (gains[i + 1] / ratio_next_to_cur.max(0.25)).clamp(0.5, 2.0);
            }
            for i in ref_idx + 1..count {
                let ratio_cur_to_prev: f32 =
                    estimate_exposure_ratio(&projected[i - 1], &projected[i], pairwise[i - 1]);
                gains[i] = (gains[i - 1] * ratio_cur_to_prev).clamp(0.5, 2.0);
            }
        }
        let mut min_x: f64 = f64::INFINITY;
        let mut max_x: f64 = f64::NEG_INFINITY;
        let mut min_y: f64 = f64::INFINITY;
        let mut max_y: f64 = f64::NEG_INFINITY;
        for (i, pf) in projected.iter().enumerate() {
            let (fw, fh): (u32, u32) = pf.image.dimensions();
            let corners: [(f64, f64); 4] = [
                (0.0, 0.0),
                (f64::from(fw - 1), 0.0),
                (0.0, f64::from(fh - 1)),
                (f64::from(fw - 1), f64::from(fh - 1)),
            ];
            for (cx, cy) in corners {
                let (px, py): (f64, f64) = apply_homography(global_h[i], cx, cy)
                    .ok_or_else(|| ERROR_PANO_CANVAS.to_owned())?;
                min_x = min_x.min(px);
                max_x = max_x.max(px);
                min_y = min_y.min(py);
                max_y = max_y.max(py);
            }
        }
        if !min_x.is_finite() || !max_x.is_finite() || !min_y.is_finite() || !max_y.is_finite() {
            return Err(ERROR_PANO_CANVAS.to_owned());
        }
        let shift_x: f64 = min_x.floor();
        let shift_y: f64 = min_y.floor();
        let out_w: usize = (max_x.ceil() - shift_x) as usize + 1;
        let out_h: usize = (max_y.ceil() - shift_y) as usize + 1;
        if out_w < 2
            || out_h < 2
            || out_w > PANO_MAX_DIM
            || out_h > PANO_MAX_DIM
            || out_w.saturating_mul(out_h) > PANO_MAX_PIXELS
        {
            return Err(ERROR_PANO_CANVAS.to_owned());
        }
        let shift_m: [f64; 9] = [1.0, 0.0, -shift_x, 0.0, 1.0, -shift_y, 0.0, 0.0, 1.0];
        let mut inv_h: Vec<[f64; 9]> = Vec::with_capacity(count);
        for h in &global_h {
            let shifted: [f64; 9] = mat3_mul_f64(shift_m, *h);
            inv_h.push(mat3_inv_f64(shifted).ok_or_else(|| ERROR_PANO_CANVAS.to_owned())?);
        }
        let canvas_len: usize = out_w * out_h;
        let mut warped_imgs: Vec<Rgba32FImage> = Vec::with_capacity(count);
        let mut dist_weights: Vec<Vec<f32>> = Vec::with_capacity(count);
        for (i, pf) in projected.iter().enumerate() {
            let (fw, fh): (u32, u32) = pf.image.dimensions();
            let fwu: usize = fw as usize;
            let max_sx: f64 = f64::from(fw - 1);
            let max_sy: f64 = f64::from(fh - 1);
            let hi: [f64; 9] = inv_h[i];
            let gain: f32 = gains[i];
            let mut raw: Vec<f32> = vec![0.0; canvas_len * 4];
            let mut dist: Vec<f32> = vec![0.0; canvas_len];
            raw.par_chunks_exact_mut(out_w * 4)
                .zip(dist.par_chunks_exact_mut(out_w))
                .enumerate()
                .for_each(|(y, (row, w_row)): (usize, (&mut [f32], &mut [f32]))| {
                    let yf: f64 = y as f64;
                    for (x, w_slot) in w_row.iter_mut().enumerate() {
                        if let Some((sx, sy)) = apply_homography(hi, x as f64, yf)
                            && sx >= 0.0
                            && sx <= max_sx
                            && sy >= 0.0
                            && sy <= max_sy
                        {
                            let sxi: usize = sx.round() as usize;
                            let syi: usize = sy.round() as usize;
                            if pf.valid[syi * fwu + sxi] {
                                let px: [f32; 4] = Resampler::sample(
                                    &pf.image,
                                    sx as f32,
                                    sy as f32,
                                    ResampleFilter::Bicubic,
                                    false,
                                );
                                let base: usize = x * 4;
                                row[base] = finite_nonnegative(px[0] * gain);
                                row[base + 1] = finite_nonnegative(px[1] * gain);
                                row[base + 2] = finite_nonnegative(px[2] * gain);
                                row[base + 3] = px[3].clamp(0.0, 1.0);
                                let dx_e: f64 = sx.min(max_sx - sx);
                                let dy_e: f64 = sy.min(max_sy - sy);
                                *w_slot = (dx_e.min(dy_e) as f32).max(0.0) + 1.0;
                            }
                        }
                    }
                });
            let warped: Rgba32FImage = Rgba32FImage::from_raw(out_w as u32, out_h as u32, raw)
                .ok_or_else(|| ERROR_PANO_CANVAS.to_owned())?;
            warped_imgs.push(warped);
            dist_weights.push(dist);
        }
        let mut feather_raw: Vec<f32> = vec![0.0; canvas_len * 4];
        feather_raw.par_chunks_exact_mut(4).enumerate().for_each(
            |(idx, dst): (usize, &mut [f32])| {
                let mut acc: [f32; 4] = [0.0; 4];
                let mut w_sum: f32 = 0.0;
                for (fi, w_img) in warped_imgs.iter().enumerate() {
                    let dw: f32 = dist_weights[fi][idx];
                    if dw > 0.0 {
                        let wt: f32 = dw * dw;
                        let raw: &[f32] = w_img.as_raw();
                        let base: usize = idx * 4;
                        acc[0] += raw[base] * wt;
                        acc[1] += raw[base + 1] * wt;
                        acc[2] += raw[base + 2] * wt;
                        acc[3] += raw[base + 3] * wt;
                        w_sum += wt;
                    }
                }
                if w_sum > 0.0 {
                    let inv: f32 = 1.0 / w_sum;
                    dst[0] = finite_nonnegative(acc[0] * inv);
                    dst[1] = finite_nonnegative(acc[1] * inv);
                    dst[2] = finite_nonnegative(acc[2] * inv);
                    dst[3] = (acc[3] * inv).clamp(0.0, 1.0);
                }
            },
        );
        let feather_img: Rgba32FImage =
            Rgba32FImage::from_raw(out_w as u32, out_h as u32, feather_raw)
                .ok_or_else(|| ERROR_PANO_CANVAS.to_owned())?;
        if options.get_blend_mode() == PanoramaBlendMode::Feather {
            return Ok(feather_img);
        }
        let mut seam_masks: Vec<Vec<f32>> = vec![vec![0.0; canvas_len]; count];
        let winners: Vec<usize> = (0..canvas_len)
            .into_par_iter()
            .map(|idx: usize| {
                let mut best_i: usize = 0;
                let mut best_w: f32 = -1.0;
                for (fi, dw_plane) in dist_weights.iter().enumerate() {
                    if dw_plane[idx] > best_w {
                        best_w = dw_plane[idx];
                        best_i = fi;
                    }
                }
                best_i
            })
            .collect();
        for (fi, mask) in seam_masks.iter_mut().enumerate() {
            mask.par_iter_mut().zip(winners.par_iter()).for_each(
                |(slot, &win): (&mut f32, &usize)| {
                    *slot = if win == fi { 1.0 } else { 0.0 };
                },
            );
        }
        let f_raw: &[f32] = feather_img.as_raw();
        for (fi, w_img) in warped_imgs.iter_mut().enumerate() {
            let dw_plane: &[f32] = &dist_weights[fi];
            w_img.as_mut().par_chunks_exact_mut(4).enumerate().for_each(
                |(idx, px): (usize, &mut [f32])| {
                    if dw_plane[idx] <= 0.0 {
                        let base: usize = idx * 4;
                        px[0] = f_raw[base];
                        px[1] = f_raw[base + 1];
                        px[2] = f_raw[base + 2];
                        px[3] = f_raw[base + 3];
                    }
                },
            );
        }
        let refs: Vec<&Rgba32FImage> = warped_imgs.iter().collect();
        let bands: usize = options.get_blend_bands().clamp(1, 7) as usize;
        let mut blended: Rgba32FImage =
            multiband_blend_frames(&refs, &seam_masks, bands, &feather_img);
        blended
            .as_mut()
            .par_chunks_exact_mut(4)
            .enumerate()
            .for_each(|(idx, px): (usize, &mut [f32])| {
                if f_raw[idx * 4 + 3] <= 0.0 {
                    px[0] = 0.0;
                    px[1] = 0.0;
                    px[2] = 0.0;
                    px[3] = 0.0;
                }
            });
        Ok(blended)
    }
}
