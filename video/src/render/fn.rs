use super::*;

/// Renders the composited multi-track RGBA32F timeline frame at `time_sec`.
///
/// # Arguments
/// - `&mut VideoSession` - Session holding timeline project, memory bank and LRU cache.
/// - `f64` - Timeline timestamp in seconds.
///
/// # Returns
/// `Result<Rgba32FImage, String>` - Rendered linear straight-alpha RGBA32F frame.
pub(crate) fn render_timeline_frame(
    session: &mut VideoSession,
    time_sec: f64,
) -> Result<Rgba32FImage, String> {
    if !time_sec.is_finite() || time_sec < 0.0 {
        return Err(ERR_RENDER_TIME.to_string());
    }
    let width: u32 = session.get_project().get_width();
    let height: u32 = session.get_project().get_height();
    let fps: f64 = session.get_project().get_fps();
    let tracks: Vec<VideoTrack> = session.get_project().get_video_tracks().clone();
    let mut canvas: Rgba32FImage =
        Rgba32FImage::from_pixel(width, height, Rgba([0.0, 0.0, 0.0, 1.0]));
    for track in &tracks {
        if !track.get_visible() || track.get_opacity() <= 0.0 {
            continue;
        }
        let track_opacity: f32 = track.get_opacity().clamp(0.0, 1.0);
        if track.get_adjustment_track() {
            for clip in track.get_clips() {
                if clip.source_time_at(time_sec).is_some() && !clip.get_grade().is_neutral() {
                    let cached_lut: Option<Arc<CubeLut>> =
                        resolve_cached_lut(session, clip.get_grade().lut_cube());
                    let mut graded: Rgba32FImage = apply_video_ps_grade_with_lut(
                        &canvas,
                        clip.get_grade(),
                        None,
                        None,
                        cached_lut.as_deref(),
                    );
                    let mask_weights: Option<Vec<f32>> =
                        combine_masks(clip.get_masks(), &mut graded, time_sec, false);
                    let eff_op: f32 = (clip.get_opacity() * track_opacity).clamp(0.0, 1.0);
                    let adj_blend: BlendMode = if clip.get_blend() != BlendMode::Normal {
                        clip.get_blend()
                    } else {
                        track.get_blend()
                    };
                    blend_masked_grade(
                        &mut canvas,
                        &graded,
                        mask_weights.as_deref(),
                        eff_op,
                        adj_blend,
                    );
                }
            }
            continue;
        }
        for clip in track.get_clips() {
            let Some(src_time) = clip.source_time_at(time_sec) else {
                continue;
            };
            let raw_frame: Arc<Rgba32FImage> =
                fetch_clip_frame(session, clip, src_time, width, height)?;
            let mut placed: Rgba32FImage = crop_and_transform(
                &raw_frame,
                width,
                height,
                clip.get_crop(),
                clip.get_transform(),
            );
            let temporal_strength: f32 = clip.get_grade().get_temporal_denoise();
            let (prev_frame, next_frame): (Option<Rgba32FImage>, Option<Rgba32FImage>) =
                if temporal_strength > 0.0 {
                    let step: f64 = 1.0 / fps.max(1.0);
                    let prev_t: f64 = (src_time - step).max(clip.get_source_in_sec());
                    let next_t: f64 = (src_time + step).min(clip.get_source_out_sec());
                    let p: Option<Rgba32FImage> =
                        fetch_clip_frame(session, clip, prev_t, width, height)
                            .ok()
                            .map(|f: Arc<Rgba32FImage>| {
                                crop_and_transform(
                                    &f,
                                    width,
                                    height,
                                    clip.get_crop(),
                                    clip.get_transform(),
                                )
                            });
                    let n: Option<Rgba32FImage> =
                        fetch_clip_frame(session, clip, next_t, width, height)
                            .ok()
                            .map(|f: Arc<Rgba32FImage>| {
                                crop_and_transform(
                                    &f,
                                    width,
                                    height,
                                    clip.get_crop(),
                                    clip.get_transform(),
                                )
                            });
                    (p, n)
                } else {
                    (None, None)
                };
            if !clip.get_grade().is_neutral() {
                let cached_lut: Option<Arc<CubeLut>> =
                    resolve_cached_lut(session, clip.get_grade().lut_cube());
                let mut graded: Rgba32FImage = apply_video_ps_grade_with_lut(
                    &placed,
                    clip.get_grade(),
                    prev_frame.as_ref(),
                    next_frame.as_ref(),
                    cached_lut.as_deref(),
                );
                let fx_mask: Option<Vec<f32>> =
                    combine_masks(clip.get_masks(), &mut graded, time_sec, false);
                blend_masked_grade(
                    &mut placed,
                    &graded,
                    fx_mask.as_deref(),
                    1.0,
                    BlendMode::Normal,
                );
            }
            if let Some(alpha_mask) = combine_masks(clip.get_masks(), &mut placed, time_sec, true) {
                let px: &mut [[f32; 4]] = placed.as_mut().as_chunks_mut::<4>().0;
                px.par_iter_mut().zip(alpha_mask.par_iter()).for_each(
                    |(p, &m): (&mut [f32; 4], &f32)| {
                        p[3] *= m.clamp(0.0, 1.0);
                    },
                );
            }
            let (trans_frame, trans_opacity): (Rgba32FImage, f32) =
                apply_clip_transitions(placed, clip, time_sec);
            let final_opacity: f32 =
                (clip.get_opacity() * track_opacity * trans_opacity).clamp(0.0, 1.0);
            let blend: BlendMode = if clip.get_blend() != BlendMode::Normal {
                clip.get_blend()
            } else {
                track.get_blend()
            };
            composite_over(&mut canvas, &trans_frame, final_opacity, blend);
        }
    }
    Ok(canvas)
}

/// Renders a single isolated clip at `time_sec` (cropped, transformed and graded) for motion tracking.
///
/// # Arguments
/// - `&mut VideoSession` - Active timeline session.
/// - `u64` - Target clip identifier.
/// - `f64` - Timeline timestamp in seconds.
///
/// # Returns
/// `Result<Rgba32FImage, String>` - Isolated linear RGBA32F frame.
pub(crate) fn render_single_clip_frame(
    session: &mut VideoSession,
    clip_id: u64,
    time_sec: f64,
) -> Result<Rgba32FImage, String> {
    if !time_sec.is_finite() || time_sec < 0.0 {
        return Err(ERR_RENDER_TIME.to_string());
    }
    let width: u32 = session.get_project().get_width();
    let height: u32 = session.get_project().get_height();
    let clip: VideoClip = session
        .find_clip(clip_id)
        .cloned()
        .ok_or_else(|| ERR_CLIP_NOT_FOUND.to_string())?;
    let clamped_t: f64 = time_sec.clamp(
        clip.get_timeline_start_sec(),
        (clip.timeline_end_sec() - 1.0e-6).max(clip.get_timeline_start_sec()),
    );
    let src_time: f64 = clip
        .source_time_at(clamped_t)
        .unwrap_or_else(|| clip.get_source_in_sec());
    let raw_frame: Arc<Rgba32FImage> = fetch_clip_frame(session, &clip, src_time, width, height)?;
    let mut placed: Rgba32FImage = crop_and_transform(
        &raw_frame,
        width,
        height,
        clip.get_crop(),
        clip.get_transform(),
    );
    if !clip.get_grade().is_neutral() {
        let cached_lut: Option<Arc<CubeLut>> =
            resolve_cached_lut(session, clip.get_grade().lut_cube());
        placed = apply_video_ps_grade_with_lut(
            &placed,
            clip.get_grade(),
            None,
            None,
            cached_lut.as_deref(),
        );
    }
    Ok(placed)
}

/// Resolves and caches a parsed 3D `.cube` LUT on the active session so LUT text is parsed once.
///
/// # Arguments
/// - `&mut VideoSession` - Session owning the bounded LUT cache.
/// - `Option<&str>` - Optional inline `.cube` text.
///
/// # Returns
/// `Option<Arc<CubeLut>>` - Parsed shared LUT table if present and valid.
fn resolve_cached_lut(session: &mut VideoSession, cube_text: Option<&str>) -> Option<Arc<CubeLut>> {
    let text: &str = cube_text?;
    if let Some(cached) = session.get_lut_cache().get(text) {
        return Some(Arc::clone(cached));
    }
    let parsed: Arc<CubeLut> = Arc::new(CubeLut::parse_cube(text).ok()?);
    let cache: &mut BTreeMap<String, Arc<CubeLut>> = session.get_mut_lut_cache();
    if cache.len() >= MAX_LUT_CACHE_ENTRIES
        && let Some(first_key) = cache.keys().next().cloned()
    {
        cache.remove(&first_key);
    }
    cache.insert(text.to_string(), Arc::clone(&parsed));
    Some(parsed)
}

/// Fetches a raw linear source frame for one clip using the LRU cache when applicable.
///
/// # Arguments
/// - `&mut VideoSession` - Active editing session.
/// - `&VideoClip` - Clip being rendered.
/// - `f64` - Source media timestamp in seconds.
/// - `u32` - Timeline canvas width.
/// - `u32` - Timeline canvas height.
///
/// # Returns
/// `Result<Arc<Rgba32FImage>, String>` - Shared source RGBA32F frame.
fn fetch_clip_frame(
    session: &mut VideoSession,
    clip: &VideoClip,
    src_time: f64,
    canvas_w: u32,
    canvas_h: u32,
) -> Result<Arc<Rgba32FImage>, String> {
    match clip.get_kind() {
        ClipKind::SolidColor { rgba } => Ok(Arc::new(Rgba32FImage::from_pixel(
            canvas_w,
            canvas_h,
            Rgba(*rgba),
        ))),
        ClipKind::TextOverlay(style) => {
            Ok(Arc::new(render_text_overlay(style, canvas_w, canvas_h)))
        }
        ClipKind::MemoryFrames { source_id, fps } => {
            let frames: &Arc<Vec<Rgba32FImage>> = session
                .get_memory_sources()
                .get(source_id)
                .ok_or_else(|| ERR_MEMORY_SOURCE_MISSING.to_string())?;
            if frames.is_empty() {
                return Err(ERR_MEMORY_SOURCE_MISSING.to_string());
            }
            let rate: f64 = if fps.is_finite() && *fps > 0.0 {
                *fps
            } else {
                DEFAULT_FPS
            };
            let idx: usize = ((src_time * rate).round().max(0.0) as usize).min(frames.len() - 1);
            Ok(Arc::new(frames[idx].clone()))
        }
        ClipKind::ImageFile { path } => {
            if let Some(cached) = session.get_mut_frame_cache().get(path, 0, 0, 0) {
                return Ok(cached);
            }
            let img: Arc<Rgba32FImage> = Arc::new(load_image_clip(path)?);
            session
                .get_mut_frame_cache()
                .insert_with_dims(path.clone(), 0, 0, 0, Arc::clone(&img));
            Ok(img)
        }
        ClipKind::VideoFile { path } => {
            let fps: f64 = session.get_project().get_fps().max(1.0);
            let frame_idx: i64 = (src_time * fps).round() as i64;
            if let Some(cached) = session
                .get_mut_frame_cache()
                .get(path, frame_idx, canvas_w, canvas_h)
            {
                return Ok(cached);
            }
            let frame: Arc<Rgba32FImage> = Arc::new(VideoIo::decode_frame_from_file(
                path,
                src_time,
                Some((canvas_w, canvas_h)),
            )?);
            session
                .get_mut_frame_cache()
                .insert(path.clone(), frame_idx, Arc::clone(&frame));
            Ok(frame)
        }
    }
}

/// Loads a still image file via `darkroom-formats` on native targets.
///
/// # Arguments
/// - `&str` - Path to image file.
///
/// # Returns
/// `Result<Rgba32FImage, String>` - Decoded linear RGBA32F image.
fn load_image_clip(path: &str) -> Result<Rgba32FImage, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let bytes: Vec<u8> = fs::read(path).map_err(|_| ERR_IMAGE_LOAD.to_string())?;
        let ext: &str = path.rsplit('.').next().unwrap_or("");
        let mut frames: Vec<Rgba32FImage> = Formats::decode(&bytes, ext)?;
        frames
            .drain(..)
            .next()
            .ok_or_else(|| ERR_IMAGE_LOAD.to_string())
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _: &str = path;
        Err(ERR_IMAGE_LOAD.to_string())
    }
}

/// Crops and affinely transforms a source frame onto the output canvas dimensions.
///
/// # Arguments
/// - `&Rgba32FImage` - Source clip frame.
/// - `u32` - Output canvas width.
/// - `u32` - Output canvas height.
/// - `CropRect` - Normalized source crop rectangle.
/// - `ClipTransform` - 2D translation, scale and rotation.
///
/// # Returns
/// `Rgba32FImage` - Placed frame of dimensions `(out_w, out_h)`.
fn crop_and_transform(
    src: &Rgba32FImage,
    out_w: u32,
    out_h: u32,
    crop: CropRect,
    transform: ClipTransform,
) -> Rgba32FImage {
    let is_full_crop: bool = crop.get_x() == 0.0
        && crop.get_y() == 0.0
        && crop.get_width() >= 1.0
        && crop.get_height() >= 1.0;
    let is_identity: bool = transform == ClipTransform::default();
    if is_full_crop && is_identity && src.dimensions() == (out_w, out_h) {
        return src.clone();
    }
    let (sw, sh): (u32, u32) = src.dimensions();
    let cx_out: f32 = out_w as f32 * 0.5;
    let cy_out: f32 = out_h as f32 * 0.5;
    let crop_x: f32 = crop.get_x().clamp(0.0, 0.99) * sw as f32;
    let crop_y: f32 = crop.get_y().clamp(0.0, 0.99) * sh as f32;
    let crop_w: f32 = (crop.get_width().clamp(0.01, 1.0) * sw as f32).min(sw as f32 - crop_x);
    let crop_h: f32 = (crop.get_height().clamp(0.01, 1.0) * sh as f32).min(sh as f32 - crop_y);
    let tx_px: f32 = transform.get_tx() * out_w as f32;
    let ty_px: f32 = transform.get_ty() * out_h as f32;
    let inv_sx: f32 = 1.0 / transform.get_scale_x().abs().max(0.01);
    let inv_sy: f32 = 1.0 / transform.get_scale_y().abs().max(0.01);
    let (sin_r, cos_r): (f32, f32) = (-transform.get_rotation_deg()).to_radians().sin_cos();
    let mut out: Rgba32FImage = Rgba32FImage::new(out_w, out_h);
    let stride: usize = out_w as usize * 4;
    out.as_mut()
        .par_chunks_mut(stride)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [f32])| {
            let dy: f32 = y as f32 + 0.5 - cy_out - ty_px;
            for x in 0..out_w as usize {
                let dx: f32 = x as f32 + 0.5 - cx_out - tx_px;
                let rx: f32 = (cos_r * dx - sin_r * dy) * inv_sx + cx_out;
                let ry: f32 = (sin_r * dx + cos_r * dy) * inv_sy + cy_out;
                let out_x: bool = rx < 0.0 || rx >= out_w as f32;
                let out_y: bool = ry < 0.0 || ry >= out_h as f32;
                if out_x || out_y {
                    continue;
                }
                let u: f32 = rx / out_w as f32;
                let v: f32 = ry / out_h as f32;
                let sx: f32 = crop_x + u * crop_w - 0.5;
                let sy: f32 = crop_y + v * crop_h - 0.5;
                let sample: [f32; 4] =
                    Resampler::sample(src, sx, sy, ResampleFilter::Bilinear, true);
                row[x * 4..x * 4 + 4].copy_from_slice(&sample);
            }
        });
    out
}

/// Executes the complete Video PS grading, LUT, denoising, optics and FX pipeline on one frame.
///
/// # Arguments
/// - `&Rgba32FImage` - Placed clip frame.
/// - `&VideoPsGrade` - Grading and FX specification.
/// - `Option<&Rgba32FImage>` - Previous neighbor frame for temporal denoising.
/// - `Option<&Rgba32FImage>` - Next neighbor frame for temporal denoising.
/// - `Option<&CubeLut>` - Optional pre-parsed cached LUT table.
///
/// # Returns
/// `Rgba32FImage` - Graded linear frame.
fn apply_video_ps_grade_with_lut(
    source: &Rgba32FImage,
    grade: &VideoPsGrade,
    prev: Option<&Rgba32FImage>,
    next: Option<&Rgba32FImage>,
    cached_lut: Option<&CubeLut>,
) -> Rgba32FImage {
    let mut img: Rgba32FImage = source.clone();
    if let Some(lens) = grade.lens() {
        img = Develop::lens_correct(&img, lens);
    }
    if grade.get_temporal_denoise() > 0.0 {
        img = apply_temporal_denoise(&img, prev, next, grade.get_temporal_denoise());
    }
    if let Some(denoise) = grade.denoise() {
        img = Develop::denoise_advanced(&img, denoise);
    }
    if *grade.get_adjustments() != Adjustments::default() {
        img = Develop::develop(&img, grade.get_adjustments());
    }
    if *grade.get_color_grade() != ColorGrade::default() {
        img = Develop::color_grade(&img, grade.get_color_grade());
    }
    if let Some(lut) = cached_lut {
        img = Develop::apply_lut(&img, lut, 1.0);
    } else if let Some(cube_text) = grade.lut_cube()
        && let Ok(lut) = CubeLut::parse_cube(cube_text)
    {
        img = Develop::apply_lut(&img, &lut, 1.0);
    }
    if let Some(usm) = grade.unsharp() {
        img = Develop::unsharp_mask(&img, usm);
    }
    if grade.get_blur_radius() > 0.5 {
        img = apply_rgba_box_blur(
            &img,
            grade.get_blur_radius().round().clamp(1.0, 64.0) as usize,
        );
    }
    if grade.get_pixelate_size() > 1 {
        img = apply_pixelate(&img, grade.get_pixelate_size());
    }
    if grade.get_glitch_amount() > 0.0 {
        img = apply_glitch(&img, grade.get_glitch_amount());
    }
    img
}

/// Applies motion-aware temporal bilateral blending across `[prev, curr, next]`.
///
/// # Arguments
/// - `&Rgba32FImage` - Current frame.
/// - `Option<&Rgba32FImage>` - Previous frame.
/// - `Option<&Rgba32FImage>` - Next frame.
/// - `f32` - Strength in `0..=1`.
///
/// # Returns
/// `Rgba32FImage` - Temporally denoised frame preserving moving edges and scene cuts.
fn apply_temporal_denoise(
    curr: &Rgba32FImage,
    prev: Option<&Rgba32FImage>,
    next: Option<&Rgba32FImage>,
    strength: f32,
) -> Rgba32FImage {
    let s: f32 = strength.clamp(0.0, 1.0);
    if s <= 0.0 || (prev.is_none() && next.is_none()) {
        return curr.clone();
    }
    let (w, h): (u32, u32) = curr.dimensions();
    let count: usize = w as usize * h as usize;
    let c_px: &[[f32; 4]] = &curr.as_raw().as_chunks::<4>().0[..count];
    let p_px: Option<&[[f32; 4]]> = prev
        .filter(|img: &&Rgba32FImage| img.dimensions() == (w, h))
        .map(|img: &Rgba32FImage| &img.as_raw().as_chunks::<4>().0[..count]);
    let n_px: Option<&[[f32; 4]]> = next
        .filter(|img: &&Rgba32FImage| img.dimensions() == (w, h))
        .map(|img: &Rgba32FImage| &img.as_raw().as_chunks::<4>().0[..count]);
    let sigma2: f32 = (TEMPORAL_SIGMA * (0.5 + s * 1.5)).powi(2);
    let mut out: Rgba32FImage = curr.clone();
    let dst: &mut [[f32; 4]] = &mut out.as_mut().as_chunks_mut::<4>().0[..count];
    dst.par_iter_mut()
        .enumerate()
        .for_each(|(i, slot): (usize, &mut [f32; 4])| {
            let c: [f32; 4] = c_px[i];
            let mut sum: [f32; 3] = [c[0], c[1], c[2]];
            let mut w_sum: f32 = 1.0;
            for neighbor in [p_px, n_px].into_iter().flatten() {
                let n: [f32; 4] = neighbor[i];
                let d2: f32 = (n[0] - c[0]).powi(2) + (n[1] - c[1]).powi(2) + (n[2] - c[2]).powi(2);
                let w_n: f32 = s * (-d2 / sigma2).exp();
                sum[0] += n[0] * w_n;
                sum[1] += n[1] * w_n;
                sum[2] += n[2] * w_n;
                w_sum += w_n;
            }
            slot[0] = sum[0] / w_sum;
            slot[1] = sum[1] / w_sum;
            slot[2] = sum[2] / w_sum;
            slot[3] = c[3];
        });
    out
}

/// Applies separable box blur to RGBA channels.
///
/// # Arguments
/// - `&Rgba32FImage` - Input image.
/// - `usize` - Blur radius in pixels.
///
/// # Returns
/// `Rgba32FImage` - Blurred image.
fn apply_rgba_box_blur(src: &Rgba32FImage, radius: usize) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = src.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    let mut horiz: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    let src_px: &[[f32; 4]] = src.as_raw().as_chunks::<4>().0;
    let win: f64 = (radius * 2 + 1) as f64;
    let r: isize = radius as isize;
    horiz
        .as_mut()
        .as_chunks_mut::<4>()
        .0
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
            let srow: &[[f32; 4]] = &src_px[y * w..(y + 1) * w];
            let mut acc: [f64; 4] = [0.0; 4];
            for dx in -r..=r {
                let sx: usize = dx.clamp(0, w as isize - 1) as usize;
                for c in 0..4 {
                    acc[c] += f64::from(srow[sx][c]);
                }
            }
            for (x, slot) in row.iter_mut().enumerate() {
                for c in 0..4 {
                    slot[c] = (acc[c] / win) as f32;
                }
                let leave: usize = (x as isize - r).clamp(0, w as isize - 1) as usize;
                let enter: usize = (x as isize + r + 1).clamp(0, w as isize - 1) as usize;
                for c in 0..4 {
                    acc[c] += f64::from(srow[enter][c]) - f64::from(srow[leave][c]);
                }
            }
        });
    let h_px: &[[f32; 4]] = horiz.as_raw().as_chunks::<4>().0;
    let out_px: &mut [[f32; 4]] = out.as_mut().as_chunks_mut::<4>().0;
    for x in 0..w {
        let mut acc: [f64; 4] = [0.0; 4];
        for dy in -r..=r {
            let sy: usize = dy.clamp(0, h as isize - 1) as usize;
            for c in 0..4 {
                acc[c] += f64::from(h_px[sy * w + x][c]);
            }
        }
        for y in 0..h {
            for c in 0..4 {
                out_px[y * w + x][c] = (acc[c] / win) as f32;
            }
            let leave: usize = (y as isize - r).clamp(0, h as isize - 1) as usize;
            let enter: usize = (y as isize + r + 1).clamp(0, h as isize - 1) as usize;
            for c in 0..4 {
                acc[c] += f64::from(h_px[enter * w + x][c]) - f64::from(h_px[leave * w + x][c]);
            }
        }
    }
    out
}

/// Applies mosaic block pixelation to an image.
///
/// # Arguments
/// - `&Rgba32FImage` - Input frame.
/// - `u32` - Mosaic block size in pixels.
///
/// # Returns
/// `Rgba32FImage` - Pixelated frame.
fn apply_pixelate(src: &Rgba32FImage, block: u32) -> Rgba32FImage {
    let (w, h): (u32, u32) = src.dimensions();
    let step: u32 = block.clamp(2, 128);
    let mut out: Rgba32FImage = Rgba32FImage::new(w, h);
    let stride: usize = w as usize * 4;
    out.as_mut()
        .par_chunks_mut(stride)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [f32])| {
            let sy: u32 = ((y as u32 / step) * step + step / 2).min(h - 1);
            for x in 0..w as usize {
                let sx: u32 = ((x as u32 / step) * step + step / 2).min(w - 1);
                row[x * 4..x * 4 + 4].copy_from_slice(&src.get_pixel(sx, sy).0);
            }
        });
    out
}

/// Applies horizontal chromatic RGB channel split and scanline glitch displacement.
///
/// # Arguments
/// - `&Rgba32FImage` - Input frame.
/// - `f32` - Glitch intensity in `0..=1`.
///
/// # Returns
/// `Rgba32FImage` - Glitch-stylized frame.
fn apply_glitch(src: &Rgba32FImage, amount: f32) -> Rgba32FImage {
    let (w, h): (u32, u32) = src.dimensions();
    let shift: i32 = (amount.clamp(0.0, 1.0) * (w as f32 * 0.03).max(2.0)).round() as i32;
    let mut out: Rgba32FImage = Rgba32FImage::new(w, h);
    let stride: usize = w as usize * 4;
    out.as_mut()
        .par_chunks_mut(stride)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [f32])| {
            let line_jitter: i32 = if (y / 8).is_multiple_of(3) { shift } else { 0 };
            for x in 0..w as usize {
                let rx: u32 = (x as i32 - shift + line_jitter).clamp(0, w as i32 - 1) as u32;
                let gx: u32 = (x as i32 + line_jitter).clamp(0, w as i32 - 1) as u32;
                let bx: u32 = (x as i32 + shift + line_jitter).clamp(0, w as i32 - 1) as u32;
                let r: f32 = src.get_pixel(rx, y as u32).0[0];
                let gp: [f32; 4] = src.get_pixel(gx, y as u32).0;
                let b: f32 = src.get_pixel(bx, y as u32).0[2];
                row[x * 4..x * 4 + 4].copy_from_slice(&[r, gp[1], b, gp[3]]);
            }
        });
    out
}

/// Evaluates and multiplies all masks matching `affect_alpha` on a clip.
///
/// # Arguments
/// - `&[VideoMask]` - Clip mask list.
/// - `&mut Rgba32FImage` - Frame (updated for chroma spill suppression when keying).
/// - `f64` - Timeline timestamp.
/// - `bool` - Filter for alpha-cutting vs effect-scoping masks.
///
/// # Returns
/// `Option<Vec<f32>>` - Combined coverage plane if any matching masks exist.
fn combine_masks(
    masks: &[VideoMask],
    frame: &mut Rgba32FImage,
    time_sec: f64,
    affect_alpha: bool,
) -> Option<Vec<f32>> {
    let mut combined: Option<Vec<f32>> = None;
    for mask in masks {
        if mask.get_affect_alpha() != affect_alpha {
            continue;
        }
        let plane: Vec<f32> = mask.rasterize(frame, time_sec);
        match &mut combined {
            None => combined = Some(plane),
            Some(existing) => {
                existing.par_iter_mut().zip(plane.par_iter()).for_each(
                    |(a, &b): (&mut f32, &f32)| {
                        *a *= b;
                    },
                );
            }
        }
    }
    combined
}

/// Blends a graded frame over the ungraded frame according to an optional mask, opacity and blend mode.
///
/// # Arguments
/// - `&mut Rgba32FImage` - Base image modified in place.
/// - `&Rgba32FImage` - Graded image of identical dimensions.
/// - `Option<&[f32]>` - Optional row-major mask coverage.
/// - `f32` - Overall opacity factor in `0..=1`.
/// - `BlendMode` - Blend mode used to composite the graded result over the base image.
fn blend_masked_grade(
    base: &mut Rgba32FImage,
    graded: &Rgba32FImage,
    mask: Option<&[f32]>,
    opacity: f32,
    blend: BlendMode,
) {
    let width: usize = base.width() as usize;
    let dst: &mut [[f32; 4]] = base.as_mut().as_chunks_mut::<4>().0;
    let src: &[[f32; 4]] = graded.as_raw().as_chunks::<4>().0;
    dst.par_iter_mut()
        .enumerate()
        .for_each(|(i, d): (usize, &mut [f32; 4])| {
            let m: f32 = (mask.map_or(1.0, |v: &[f32]| v[i]) * opacity).clamp(0.0, 1.0);
            if m <= 0.0 {
                return;
            }
            let s: [f32; 4] = src[i];
            if blend == BlendMode::Normal {
                for c in 0..3 {
                    d[c] = d[c] * (1.0 - m) + s[c] * m;
                }
            } else {
                let x: u32 = (i % width) as u32;
                let y: u32 = (i / width) as u32;
                let orig_alpha: f32 = d[3];
                let mut blended: [f32; 4] = blend.composite_pixel(*d, [s[0], s[1], s[2], m], x, y);
                blended[3] = orig_alpha;
                *d = blended;
            }
        });
}

/// Applies head and tail clip transitions (`Crossfade`, `FadeBlack`, `Wipe`, `Slide`, `Zoom`).
///
/// # Arguments
/// - `Rgba32FImage` - Graded clip frame.
/// - `&VideoClip` - Active clip with transition specs.
/// - `f64` - Timeline timestamp in seconds.
///
/// # Returns
/// `(Rgba32FImage, f32)` - Transition-modified frame and alpha multiplier.
fn apply_clip_transitions(
    mut frame: Rgba32FImage,
    clip: &VideoClip,
    time_sec: f64,
) -> (Rgba32FImage, f32) {
    let mut alpha_scale: f32 = 1.0;
    let local_in: f64 = time_sec - clip.get_timeline_start_sec();
    let local_out: f64 = clip.timeline_end_sec() - time_sec;
    let trans_in: ClipTransition = clip.get_transition_in();
    if trans_in.get_kind() != TransitionKind::None
        && trans_in.get_duration_sec() > 0.0
        && local_in < trans_in.get_duration_sec()
    {
        let p: f32 = (local_in / trans_in.get_duration_sec()).clamp(0.0, 1.0) as f32;
        let (f, a): (Rgba32FImage, f32) = apply_single_transition(frame, trans_in.get_kind(), p);
        frame = f;
        alpha_scale *= a;
    }
    let trans_out: ClipTransition = clip.get_transition_out();
    if trans_out.get_kind() != TransitionKind::None
        && trans_out.get_duration_sec() > 0.0
        && local_out < trans_out.get_duration_sec()
    {
        let p: f32 = (local_out / trans_out.get_duration_sec()).clamp(0.0, 1.0) as f32;
        let (f, a): (Rgba32FImage, f32) = apply_single_transition(frame, trans_out.get_kind(), p);
        frame = f;
        alpha_scale *= a;
    }
    (frame, alpha_scale)
}

/// Evaluates one transition at progress `p` in `0..=1` (`0` = fully hidden, `1` = fully visible).
///
/// # Arguments
/// - `Rgba32FImage` - Clip frame.
/// - `TransitionKind` - Transition type.
/// - `f32` - Visibility progress in `0..=1`.
///
/// # Returns
/// `(Rgba32FImage, f32)` - Transformed frame and global opacity multiplier.
fn apply_single_transition(
    mut frame: Rgba32FImage,
    kind: TransitionKind,
    p: f32,
) -> (Rgba32FImage, f32) {
    let (w, h): (u32, u32) = frame.dimensions();
    match kind {
        TransitionKind::None => (frame, 1.0),
        TransitionKind::Crossfade => (frame, p),
        TransitionKind::FadeBlack => {
            for px in frame.as_mut().as_chunks_mut::<4>().0 {
                px[0] *= p;
                px[1] *= p;
                px[2] *= p;
            }
            (frame, 1.0)
        }
        TransitionKind::FadeWhite => {
            let inv: f32 = 1.0 - p;
            for px in frame.as_mut().as_chunks_mut::<4>().0 {
                if px[3] > 0.0 {
                    px[0] = px[0] * p + inv;
                    px[1] = px[1] * p + inv;
                    px[2] = px[2] * p + inv;
                }
            }
            (frame, 1.0)
        }
        TransitionKind::WipeLeft
        | TransitionKind::WipeRight
        | TransitionKind::WipeDown
        | TransitionKind::WipeUp => {
            let stride: usize = w as usize * 4;
            frame.as_mut().par_chunks_mut(stride).enumerate().for_each(
                |(y, row): (usize, &mut [f32])| {
                    let ny: f32 = (y as f32 + 0.5) / h.max(1) as f32;
                    for x in 0..w as usize {
                        let nx: f32 = (x as f32 + 0.5) / w.max(1) as f32;
                        let keep: bool = match kind {
                            TransitionKind::WipeLeft => nx <= p,
                            TransitionKind::WipeRight => nx >= 1.0 - p,
                            TransitionKind::WipeDown => ny <= p,
                            TransitionKind::WipeUp => ny >= 1.0 - p,
                            _ => true,
                        };
                        if !keep {
                            row[x * 4 + 3] = 0.0;
                        }
                    }
                },
            );
            (frame, 1.0)
        }
        TransitionKind::SlideLeft | TransitionKind::SlideRight => {
            let dir: f32 = if kind == TransitionKind::SlideLeft {
                -1.0
            } else {
                1.0
            };
            let t: ClipTransform = ClipTransform {
                tx: dir * (1.0 - p),
                ty: 0.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotation_deg: 0.0,
            };
            (crop_and_transform(&frame, w, h, CropRect::full(), t), 1.0)
        }
        TransitionKind::ZoomIn | TransitionKind::ZoomOut => {
            let scale: f32 = if kind == TransitionKind::ZoomIn {
                0.2 + 0.8 * p
            } else {
                1.8 - 0.8 * p
            };
            let t: ClipTransform = ClipTransform {
                tx: 0.0,
                ty: 0.0,
                scale_x: scale,
                scale_y: scale,
                rotation_deg: 0.0,
            };
            (crop_and_transform(&frame, w, h, CropRect::full(), t), p)
        }
    }
}

/// Composites one clip frame over the timeline canvas using any of the 27 Photoshop blend modes.
///
/// # Arguments
/// - `&mut Rgba32FImage` - Destination timeline canvas.
/// - `&Rgba32FImage` - Source clip frame of identical dimensions.
/// - `f32` - Effective opacity in `0..=1`.
/// - `BlendMode` - Photoshop blend mode.
fn composite_over(canvas: &mut Rgba32FImage, layer: &Rgba32FImage, opacity: f32, blend: BlendMode) {
    if opacity <= 0.0 {
        return;
    }
    let width: usize = canvas.width() as usize;
    let dst: &mut [[f32; 4]] = canvas.as_mut().as_chunks_mut::<4>().0;
    let src: &[[f32; 4]] = layer.as_raw().as_chunks::<4>().0;
    dst.par_iter_mut()
        .enumerate()
        .for_each(|(idx, d): (usize, &mut [f32; 4])| {
            let mut s: [f32; 4] = src[idx];
            s[3] *= opacity;
            if s[3] <= 0.0 {
                return;
            }
            let x: u32 = (idx % width) as u32;
            let y: u32 = (idx / width) as u32;
            *d = blend.composite_pixel(*d, s, x, y);
        });
}

/// Renders a crisp cross-platform bitmap title overlay onto a transparent RGBA32F canvas.
///
/// # Arguments
/// - `&TextStyle` - Title text, font size, colors and anchor position.
/// - `u32` - Canvas width.
/// - `u32` - Canvas height.
///
/// # Returns
/// `Rgba32FImage` - Transparent canvas containing the rendered title overlay.
fn render_text_overlay(style: &TextStyle, width: u32, height: u32) -> Rgba32FImage {
    let mut canvas: Rgba32FImage = Rgba32FImage::new(width, height);
    let text: &str = style.get_text();
    if text.is_empty() {
        return canvas;
    }
    let scale: usize = ((style.get_font_size().max(7) as usize) / FONT_GLYPH_H).max(1);
    let char_adv: usize = (FONT_GLYPH_W + 1) * scale;
    let chars: Vec<char> = text.chars().collect();
    let total_w: usize = chars.len() * char_adv;
    let total_h: usize = FONT_GLYPH_H * scale;
    let anchor_x: i32 = (style.get_pos_x().clamp(0.0, 1.0) * width as f32).round() as i32;
    let anchor_y: i32 = (style.get_pos_y().clamp(0.0, 1.0) * height as f32).round() as i32;
    let start_x: i32 = match style.get_align() {
        TextAlign::Left => anchor_x,
        TextAlign::Center => anchor_x - (total_w as i32) / 2,
        TextAlign::Right => anchor_x - total_w as i32,
    };
    let start_y: i32 = anchor_y - (total_h as i32) / 2;
    let bg: [f32; 4] = style.get_bg_color();
    if bg[3] > 0.0 {
        let pad: i32 = (scale as i32 * 2).max(4);
        let x0: i32 = (start_x - pad).max(0);
        let y0: i32 = (start_y - pad).max(0);
        let x1: i32 = (start_x + total_w as i32 + pad).min(width as i32);
        let y1: i32 = (start_y + total_h as i32 + pad).min(height as i32);
        for y in y0..y1 {
            for x in x0..x1 {
                canvas.put_pixel(x as u32, y as u32, Rgba(bg));
            }
        }
    }
    let fg: [f32; 4] = style.get_color();
    let w_usize: usize = width as usize;
    let h_usize: usize = height as usize;
    let mut glyph_mask: Vec<bool> = vec![false; w_usize * h_usize];
    for (ci, ch) in chars.iter().enumerate() {
        let glyph: [u8; 7] = bitmap_glyph(*ch);
        let gx: i32 = start_x + (ci * char_adv) as i32;
        for (row_idx, &bits) in glyph.iter().enumerate() {
            for col in 0..FONT_GLYPH_W {
                if (bits >> (FONT_GLYPH_W - 1 - col)) & 1 == 0 {
                    continue;
                }
                for sy in 0..scale {
                    let py: i32 = start_y + (row_idx * scale + sy) as i32;
                    if py < 0 || py >= height as i32 {
                        continue;
                    }
                    for sx in 0..scale {
                        let px: i32 = gx + (col * scale + sx) as i32;
                        if px >= 0 && px < width as i32 {
                            glyph_mask[py as usize * w_usize + px as usize] = true;
                        }
                    }
                }
            }
        }
    }
    let stroke_r: i32 = style.get_stroke_px().min(16) as i32;
    if stroke_r > 0 {
        let stroke_rgba: [f32; 4] = [0.0, 0.0, 0.0, fg[3]];
        let r2: i32 = stroke_r * stroke_r;
        for y in 0..h_usize {
            for x in 0..w_usize {
                if !glyph_mask[y * w_usize + x] {
                    continue;
                }
                for dy in -stroke_r..=stroke_r {
                    let ny: i32 = y as i32 + dy;
                    if ny < 0 || ny >= height as i32 {
                        continue;
                    }
                    for dx in -stroke_r..=stroke_r {
                        if dx * dx + dy * dy > r2 {
                            continue;
                        }
                        let nx: i32 = x as i32 + dx;
                        if nx >= 0
                            && nx < width as i32
                            && !glyph_mask[ny as usize * w_usize + nx as usize]
                        {
                            canvas.put_pixel(nx as u32, ny as u32, Rgba(stroke_rgba));
                        }
                    }
                }
            }
        }
    }
    for y in 0..h_usize {
        for x in 0..w_usize {
            if glyph_mask[y * w_usize + x] {
                canvas.put_pixel(x as u32, y as u32, Rgba(fg));
            }
        }
    }
    canvas
}

/// Returns a compact 5x7 monochrome glyph bitmap for printable ASCII and fallback block for non-ASCII.
///
/// # Arguments
/// - `char` - Character to rasterize.
///
/// # Returns
/// `[u8; 7]` - Seven 5-bit rows.
fn bitmap_glyph(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        ' ' => [0; 7],
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x12, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' | '0' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x06, 0x08, 0x10, 0x1F],
        '3' => [0x1E, 0x01, 0x01, 0x0E, 0x01, 0x01, 0x1E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x0E, 0x10, 0x1E, 0x11, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x01, 0x0E],
        ':' => [0x00, 0x04, 0x04, 0x00, 0x04, 0x04, 0x00],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C],
        '!' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x00, 0x04],
        _ => [0x1F, 0x11, 0x15, 0x15, 0x15, 0x11, 0x1F],
    }
}
