use super::*;

/// Converts a finite non-negative timeline timestamp in seconds to a rounded millisecond key for [`VideoWorkspaceCache`].
///
/// # Arguments
/// - `f64` - Timeline timestamp in seconds.
///
/// # Returns
/// - `Option<u64>` - Rounded non-negative millisecond timestamp when valid and in range.
pub(crate) fn timestamp_sec_to_ms(time_sec: f64) -> Option<u64> {
    if !time_sec.is_finite() || !(0.0..=1.0e11).contains(&time_sec) {
        return None;
    }
    Some((time_sec * 1000.0).round() as u64)
}

/// Renders the composited multi-track RGBA32F timeline frame at `time_sec`, including animated keyframes, video effects, overlapping A-to-B transitions, nested timelines, multicam, retiming and subtitles.
///
/// # Arguments
/// - `&mut VideoSession` - Session holding timeline project, memory bank, streaming pipes and LRU cache.
/// - `f64` - Timeline timestamp in seconds.
///
/// # Returns
/// - `Result<Rgba32FImage, String>` - Rendered linear straight-alpha RGBA32F frame.
pub(crate) fn render_timeline_frame(
    session: &mut VideoSession,
    time_sec: f64,
) -> Result<Rgba32FImage, String> {
    let mut access: RenderSessionAccess<'_> = RenderSessionAccess::Exclusive(session);
    render_timeline_frame_depth(&mut access, time_sec, 0)
}

/// Renders the composited multi-track timeline frame at `time_sec` through an immutable shared `&VideoSession` for parallel multi-frame and multi-project execution.
///
/// # Arguments
/// - `&VideoSession` - Shared immutable timeline session.
/// - `f64` - Timeline timestamp in seconds.
///
/// # Returns
/// - `Result<Rgba32FImage, String>` - Rendered linear straight-alpha RGBA32F frame.
pub(crate) fn render_timeline_frame_shared(
    session: &VideoSession,
    time_sec: f64,
) -> Result<Rgba32FImage, String> {
    let mut access: RenderSessionAccess<'_> = RenderSessionAccess::Shared(session);
    render_timeline_frame_depth(&mut access, time_sec, 0)
}

/// Renders a timeline frame via `&VideoSession`, checking and populating an attached [`VideoWorkspaceCache`] when configured.
///
/// # Arguments
/// - `&VideoSession` - Shared immutable timeline session.
/// - `f64` - Timeline timestamp in seconds.
///
/// # Returns
/// - `Result<Rgba32FImage, String>` - Rendered or cached linear RGBA32F frame.
pub(crate) fn render_timeline_frame_shared_cached(
    session: &VideoSession,
    time_sec: f64,
) -> Result<Rgba32FImage, String> {
    if !time_sec.is_finite() || time_sec < 0.0 {
        return Err(ERR_RENDER_TIME.to_string());
    }
    let width: u32 = session.get_project().get_width();
    let height: u32 = session.get_project().get_height();
    if let Some(ws_cache) = session.try_get_shared_cache()
        && let Some(ts_ms) = timestamp_sec_to_ms(time_sec)
    {
        let pid: u64 = session.get_project_id();
        let epoch: u64 = session.get_cache_epoch();
        if let Some(hit) = ws_cache.get(pid, epoch, ts_ms)
            && hit.dimensions() == (width, height)
        {
            return Ok(Arc::as_ref(&hit).clone());
        }
        let rendered: Rgba32FImage = render_timeline_frame_shared(session, time_sec)?;
        let shared_img: Arc<Rgba32FImage> = Arc::new(rendered.clone());
        let _: bool = ws_cache.insert(pid, epoch, ts_ms, shared_img);
        return Ok(rendered);
    }
    render_timeline_frame_shared(session, time_sec)
}

/// Renders a multi-track timeline frame with an explicit recursion depth bound for nested compound clips.
///
/// # Arguments
/// - `&mut RenderSessionAccess<'_>` - Exclusive or shared session access wrapper.
/// - `f64` - Timeline timestamp in seconds.
/// - `u8` - Current compound/multicam nesting depth.
///
/// # Returns
/// - `Result<Rgba32FImage, String>` - Rendered linear straight-alpha RGBA32F frame.
fn render_timeline_frame_depth(
    access: &mut RenderSessionAccess<'_>,
    time_sec: f64,
    depth: u8,
) -> Result<Rgba32FImage, String> {
    if !time_sec.is_finite() || time_sec < 0.0 {
        return Err(ERR_RENDER_TIME.to_string());
    }
    if depth > MAX_NESTED_DEPTH {
        return Err(ERR_NESTED_DEPTH.to_string());
    }
    let width: u32 = access.session().get_project().get_width();
    let height: u32 = access.session().get_project().get_height();
    let fps: f64 = access.session().get_project().get_fps();
    let tracks: Vec<VideoTrack> = access.session().get_project().get_video_tracks().clone();
    let subtitle_tracks: Vec<SubtitleTrack> =
        access.session().get_project().get_subtitle_tracks().clone();
    let mut canvas_opt: Option<Rgba32FImage> = None;
    for track in &tracks {
        if !track.get_visible() || track.get_opacity() <= 0.0 {
            continue;
        }
        let track_opacity: f32 = track.get_opacity().clamp(0.0, 1.0);
        if track.get_adjustment_track() {
            let canvas: &mut Rgba32FImage =
                canvas_opt.get_or_insert_with(|| new_opaque_black_canvas(width, height));
            for clip in track.get_clips() {
                if clip.source_time_at(time_sec).is_some() {
                    let eff_grade: VideoPsGrade = clip.effective_grade_at(time_sec);
                    let has_fx: bool = !eff_grade.is_neutral() || !clip.get_effects().is_empty();
                    if has_fx {
                        let cached_lut: Option<Arc<CubeLut>> =
                            access.resolve_lut(eff_grade.lut_cube());
                        let mut graded: Rgba32FImage = if !eff_grade.is_neutral() {
                            apply_video_ps_grade_with_lut(
                                canvas,
                                &eff_grade,
                                None,
                                None,
                                cached_lut.as_deref(),
                            )
                        } else {
                            canvas.clone()
                        };
                        if !clip.get_effects().is_empty() {
                            graded =
                                apply_video_effects_at_time(&graded, clip.get_effects(), time_sec);
                        }
                        let mask_weights: Option<Vec<f32>> =
                            combine_masks(clip.get_masks(), &mut graded, time_sec, false);
                        let eff_op: f32 =
                            (clip.effective_opacity_at(time_sec) * track_opacity).clamp(0.0, 1.0);
                        let adj_blend: BlendMode = if clip.get_blend() != BlendMode::Normal {
                            clip.get_blend()
                        } else {
                            track.get_blend()
                        };
                        blend_masked_grade(
                            canvas,
                            &graded,
                            mask_weights.as_deref(),
                            eff_op,
                            adj_blend,
                        );
                    }
                }
            }
            continue;
        }
        let active: Vec<&VideoClip> = track
            .get_clips()
            .iter()
            .filter(|c: &&VideoClip| c.source_time_at(time_sec).is_some())
            .collect();
        let mut idx: usize = 0;
        while idx < active.len() {
            if idx + 1 < active.len()
                && let Some((kind, p)) =
                    detect_ab_transition(active[idx], active[idx + 1], time_sec)
            {
                let clip_a: &VideoClip = active[idx];
                let clip_b: &VideoClip = active[idx + 1];
                let frame_a: Rgba32FImage =
                    render_clip_prepared(access, clip_a, time_sec, (width, height, fps, depth))?;
                let frame_b: Rgba32FImage =
                    render_clip_prepared(access, clip_b, time_sec, (width, height, fps, depth))?;
                let merged: Rgba32FImage = apply_ab_transition(&frame_a, &frame_b, kind, p);
                let op_a: f32 = clip_a.effective_opacity_at(time_sec);
                let op_b: f32 = clip_b.effective_opacity_at(time_sec);
                let final_opacity: f32 =
                    ((op_a * (1.0 - p) + op_b * p) * track_opacity).clamp(0.0, 1.0);
                let blend: BlendMode = if clip_b.get_blend() != BlendMode::Normal {
                    clip_b.get_blend()
                } else if clip_a.get_blend() != BlendMode::Normal {
                    clip_a.get_blend()
                } else {
                    track.get_blend()
                };
                composite_into_canvas(&mut canvas_opt, merged, final_opacity, blend, width, height);
                idx += 2;
                continue;
            }
            let clip: &VideoClip = active[idx];
            let blend: BlendMode = if clip.get_blend() != BlendMode::Normal {
                clip.get_blend()
            } else {
                track.get_blend()
            };
            let base_opacity: f32 =
                (clip.effective_opacity_at(time_sec) * track_opacity).clamp(0.0, 1.0);
            if try_composite_identity_fused(
                access,
                &mut canvas_opt,
                clip,
                time_sec,
                base_opacity,
                blend,
                (width, height, depth),
            )? {
                idx += 1;
                continue;
            }
            let placed: Rgba32FImage =
                render_clip_prepared(access, clip, time_sec, (width, height, fps, depth))?;
            let (trans_frame, trans_opacity): (Rgba32FImage, f32) =
                apply_clip_transitions(placed, clip, time_sec);
            let final_opacity: f32 = (base_opacity * trans_opacity).clamp(0.0, 1.0);
            composite_into_canvas(
                &mut canvas_opt,
                trans_frame,
                final_opacity,
                blend,
                width,
                height,
            );
            idx += 1;
        }
    }
    let mut canvas: Rgba32FImage =
        canvas_opt.unwrap_or_else(|| new_opaque_black_canvas(width, height));
    for sub_track in &subtitle_tracks {
        if !sub_track.get_visible() {
            continue;
        }
        for cue in sub_track.active_cues_at(time_sec) {
            let mut style: TextStyle = cue
                .style_override()
                .cloned()
                .unwrap_or_else(|| sub_track.get_style().clone());
            style.set_text(cue.get_text().clone());
            let overlay: Rgba32FImage = render_text_overlay(&style, width, height);
            composite_over(&mut canvas, &overlay, 1.0, BlendMode::Normal);
        }
    }
    Ok(canvas)
}

/// Allocates an opaque black linear RGBA32F timeline canvas in parallel.
///
/// # Arguments
/// - `u32` - Canvas width in pixels.
/// - `u32` - Canvas height in pixels.
///
/// # Returns
/// - `Rgba32FImage` - Opaque black canvas `[0.0, 0.0, 0.0, 1.0]`.
fn new_opaque_black_canvas(width: u32, height: u32) -> Rgba32FImage {
    let mut img: Rgba32FImage = Rgba32FImage::new(width, height);
    let px: &mut [[f32; 4]] = img.as_mut().as_chunks_mut::<4>().0;
    px.par_chunks_mut((width as usize).max(1))
        .for_each(|row: &mut [[f32; 4]]| {
            for slot in row.iter_mut() {
                slot[3] = 1.0;
            }
        });
    img
}

/// Composites a layer into the lazily initialized timeline canvas, fast-pathing the first Normal-blended clip in place over opaque black.
///
/// # Arguments
/// - `&mut Option<Rgba32FImage>` - Lazily allocated destination canvas.
/// - `Rgba32FImage` - Source layer frame.
/// - `f32` - Effective compositing opacity in `0..=1`.
/// - `BlendMode` - Photoshop blend mode.
/// - `u32` - Timeline canvas width.
/// - `u32` - Timeline canvas height.
fn composite_into_canvas(
    canvas_opt: &mut Option<Rgba32FImage>,
    mut layer: Rgba32FImage,
    opacity: f32,
    blend: BlendMode,
    width: u32,
    height: u32,
) {
    if opacity <= 0.0 {
        return;
    }
    if canvas_opt.is_none() && blend == BlendMode::Normal && layer.dimensions() == (width, height) {
        let px: &mut [[f32; 4]] = layer.as_mut().as_chunks_mut::<4>().0;
        let row_len: usize = (width as usize).max(1);
        px.par_chunks_mut(row_len).for_each(|row: &mut [[f32; 4]]| {
            for p in row.iter_mut() {
                let r: f32 = if p[0].is_finite() { p[0] } else { 0.0 };
                let g: f32 = if p[1].is_finite() { p[1] } else { 0.0 };
                let b: f32 = if p[2].is_finite() { p[2] } else { 0.0 };
                let a: f32 = if p[3].is_finite() { p[3] } else { 0.0 };
                let sa: f32 = (a * opacity).clamp(0.0, 1.0);
                if sa < 1.0 - 1.0e-6 {
                    *p = [r * sa, g * sa, b * sa, 1.0];
                } else {
                    *p = [r, g, b, 1.0];
                }
            }
        });
        *canvas_opt = Some(layer);
        return;
    }
    let canvas: &mut Rgba32FImage =
        canvas_opt.get_or_insert_with(|| new_opaque_black_canvas(width, height));
    composite_over(canvas, &layer, opacity, blend);
}

/// Renders one active clip through source fetch, crop/transform, Video PS grade, video effects and masks.
///
/// # Arguments
/// - `&mut RenderSessionAccess<'_>` - Active timeline session access wrapper.
/// - `&VideoClip` - Active clip covering `time_sec`.
/// - `f64` - Timeline timestamp in seconds.
/// - `(u32, u32, f64, u8)` - Render context `(width, height, fps, depth)`.
///
/// # Returns
/// - `Result<Rgba32FImage, String>` - Placed, graded, effected and masked linear frame.
fn render_clip_prepared(
    access: &mut RenderSessionAccess<'_>,
    clip: &VideoClip,
    time_sec: f64,
    ctx: (u32, u32, f64, u8),
) -> Result<Rgba32FImage, String> {
    let (width, height, fps, depth): (u32, u32, f64, u8) = ctx;
    let src_time: f64 = clip
        .source_time_at(time_sec)
        .unwrap_or_else(|| clip.get_source_in_sec());
    let local_t: f64 = (time_sec - clip.get_timeline_start_sec()).max(0.0);
    let eff_crop: CropRect = clip.effective_crop_at(time_sec);
    let eff_transform: ClipTransform = clip.effective_transform_at(time_sec);
    let eff_grade: VideoPsGrade = clip.effective_grade_at(time_sec);
    let mut placed: Rgba32FImage = if clip.get_retiming() == RetimingMode::Nearest
        && let ClipKind::MemoryFrames {
            source_id,
            fps: src_fps,
        } = clip.get_kind()
    {
        let frames: Arc<Vec<Rgba32FImage>> = access
            .session()
            .get_memory_sources()
            .get(source_id)
            .cloned()
            .ok_or_else(|| ERR_MEMORY_SOURCE_MISSING.to_string())?;
        if frames.is_empty() {
            return Err(ERR_MEMORY_SOURCE_MISSING.to_string());
        }
        let rate: f64 = if src_fps.is_finite() && *src_fps > 0.0 {
            *src_fps
        } else {
            DEFAULT_FPS
        };
        let idx: usize = ((src_time * rate).round().max(0.0) as usize).min(frames.len() - 1);
        crop_and_transform(&frames[idx], width, height, eff_crop, eff_transform)
    } else {
        let raw_frame: Arc<Rgba32FImage> =
            fetch_retimed_clip_frame(access, clip, src_time, local_t, (width, height, depth))?;
        crop_and_transform(&raw_frame, width, height, eff_crop, eff_transform)
    };
    let temporal_strength: f32 = eff_grade.get_temporal_denoise();
    let (prev_frame, next_frame): (Option<Rgba32FImage>, Option<Rgba32FImage>) =
        if temporal_strength > 0.0 {
            let step: f64 = 1.0 / fps.max(1.0);
            let prev_t: f64 = (src_time - step).max(clip.get_source_in_sec());
            let next_t: f64 = (src_time + step).min(clip.get_source_out_sec());
            let p: Option<Rgba32FImage> =
                fetch_clip_frame_depth(access, clip, prev_t, local_t, (width, height, depth))
                    .ok()
                    .map(|f: Arc<Rgba32FImage>| {
                        crop_and_transform(&f, width, height, eff_crop, eff_transform)
                    });
            let n: Option<Rgba32FImage> =
                fetch_clip_frame_depth(access, clip, next_t, local_t, (width, height, depth))
                    .ok()
                    .map(|f: Arc<Rgba32FImage>| {
                        crop_and_transform(&f, width, height, eff_crop, eff_transform)
                    });
            (p, n)
        } else {
            (None, None)
        };
    if !eff_grade.is_neutral() {
        let cached_lut: Option<Arc<CubeLut>> = access.resolve_lut(eff_grade.lut_cube());
        let mut graded: Rgba32FImage = apply_video_ps_grade_with_lut(
            &placed,
            &eff_grade,
            prev_frame.as_ref(),
            next_frame.as_ref(),
            cached_lut.as_deref(),
        );
        let fx_mask: Option<Vec<f32>> =
            combine_masks(clip.get_masks(), &mut graded, time_sec, false);
        if fx_mask.is_some() {
            blend_masked_grade(
                &mut placed,
                &graded,
                fx_mask.as_deref(),
                1.0,
                BlendMode::Normal,
            );
        } else {
            placed = graded;
        }
    }
    if !clip.get_effects().is_empty() {
        let mut effected: Rgba32FImage = apply_clip_effects_with_context(
            access,
            clip,
            &placed,
            (time_sec, src_time, local_t),
            (eff_crop, eff_transform),
            &eff_grade,
            ctx,
        );
        let fx_mask: Option<Vec<f32>> =
            combine_masks(clip.get_masks(), &mut effected, time_sec, false);
        if fx_mask.is_some() {
            blend_masked_grade(
                &mut placed,
                &effected,
                fx_mask.as_deref(),
                1.0,
                BlendMode::Normal,
            );
        } else {
            placed = effected;
        }
    }
    if let Some(alpha_mask) = combine_masks(clip.get_masks(), &mut placed, time_sec, true) {
        let px: &mut [[f32; 4]] = placed.as_mut().as_chunks_mut::<4>().0;
        px.par_iter_mut()
            .zip(alpha_mask.par_iter())
            .for_each(|(p, &m): (&mut [f32; 4], &f32)| {
                p[3] *= m.clamp(0.0, 1.0);
            });
    }
    Ok(placed)
}

/// Detects whether two overlapping clips on the same track are in an active A-to-B transition at `time_sec`.
///
/// # Arguments
/// - `&VideoClip` - Outgoing clip A (earlier timeline start).
/// - `&VideoClip` - Incoming clip B (overlapping clip A).
/// - `f64` - Current timeline timestamp in seconds.
///
/// # Returns
/// - `Option<(TransitionKind, f32)>` - Active transition kind and progress `p` in `0..=1`.
fn detect_ab_transition(
    clip_a: &VideoClip,
    clip_b: &VideoClip,
    time_sec: f64,
) -> Option<(TransitionKind, f32)> {
    let tr_b: ClipTransition = clip_b.get_transition_in();
    if tr_b.get_kind() != TransitionKind::None && tr_b.get_duration_sec() > 0.0 {
        let elapsed_b: f64 = time_sec - clip_b.get_timeline_start_sec();
        if elapsed_b >= 0.0 && elapsed_b < tr_b.get_duration_sec() {
            let p: f32 = (elapsed_b / tr_b.get_duration_sec()).clamp(0.0, 1.0) as f32;
            return Some((tr_b.get_kind(), p));
        }
    }
    let tr_a: ClipTransition = clip_a.get_transition_out();
    if tr_a.get_kind() != TransitionKind::None && tr_a.get_duration_sec() > 0.0 {
        let rem_a: f64 = clip_a.timeline_end_sec() - time_sec;
        if rem_a > 0.0 && rem_a <= tr_a.get_duration_sec() {
            let p: f32 = (1.0 - rem_a / tr_a.get_duration_sec()).clamp(0.0, 1.0) as f32;
            return Some((tr_a.get_kind(), p));
        }
    }
    None
}

/// Renders a single isolated clip at `time_sec` (cropped, transformed, graded and effected) for motion tracking.
///
/// # Arguments
/// - `&mut VideoSession` - Active timeline session.
/// - `u64` - Target clip identifier.
/// - `f64` - Timeline timestamp in seconds.
///
/// # Returns
/// - `Result<Rgba32FImage, String>` - Isolated linear RGBA32F frame.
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
    let local_t: f64 = (clamped_t - clip.get_timeline_start_sec()).max(0.0);
    let eff_crop: CropRect = clip.effective_crop_at(clamped_t);
    let eff_transform: ClipTransform = clip.effective_transform_at(clamped_t);
    let eff_grade: VideoPsGrade = clip.effective_grade_at(clamped_t);
    let mut access: RenderSessionAccess<'_> = RenderSessionAccess::Exclusive(session);
    let raw_frame: Arc<Rgba32FImage> =
        fetch_retimed_clip_frame(&mut access, &clip, src_time, local_t, (width, height, 0))?;
    let mut placed: Rgba32FImage =
        crop_and_transform(&raw_frame, width, height, eff_crop, eff_transform);
    if !eff_grade.is_neutral() {
        let cached_lut: Option<Arc<CubeLut>> = access.resolve_lut(eff_grade.lut_cube());
        placed =
            apply_video_ps_grade_with_lut(&placed, &eff_grade, None, None, cached_lut.as_deref());
    }
    if !clip.get_effects().is_empty() {
        placed = apply_video_effects_at_time(&placed, clip.get_effects(), clamped_t);
    }
    Ok(placed)
}

/// Evaluates a clip's [`VideoEffect`] stack with full temporal-neighbor access for [`VideoEffect::TemporalDenoise`] and exact timestamps for [`VideoEffect::TimecodeBurnIn`].
///
/// # Arguments
/// - `&mut RenderSessionAccess<'_>` - Active timeline session access wrapper for fetching temporal neighbors.
/// - `&VideoClip` - Clip owning the effect stack.
/// - `&Rgba32FImage` - Placed and graded center frame.
/// - `(f64, f64, f64)` - Timing tuple `(time_sec, src_time, local_t)`.
/// - `(CropRect, ClipTransform)` - Geometry tuple `(eff_crop, eff_transform)`.
/// - `&VideoPsGrade` - Evaluated clip grading specification.
/// - `(u32, u32, f64, u8)` - Render context `(width, height, fps, depth)`.
///
/// # Returns
/// - `Rgba32FImage` - Processed frame after all clip video effects.
fn apply_clip_effects_with_context(
    access: &mut RenderSessionAccess<'_>,
    clip: &VideoClip,
    placed: &Rgba32FImage,
    timing: (f64, f64, f64),
    geom: (CropRect, ClipTransform),
    eff_grade: &VideoPsGrade,
    ctx: (u32, u32, f64, u8),
) -> Rgba32FImage {
    let (time_sec, src_time, local_t): (f64, f64, f64) = timing;
    let (eff_crop, eff_transform): (CropRect, ClipTransform) = geom;
    let (width, height, fps, depth): (u32, u32, f64, u8) = ctx;
    let effects: &[VideoEffect] = clip.get_effects();
    let has_temporal: bool = effects
        .iter()
        .any(|fx: &VideoEffect| matches!(fx, VideoEffect::TemporalDenoise { .. }));
    if !has_temporal {
        return apply_video_effects_at_time(placed, effects, time_sec);
    }
    let mut current: Rgba32FImage = placed.clone();
    let step: f64 = 1.0 / fps.max(1.0);
    let src_in: f64 = clip.get_source_in_sec();
    let src_out: f64 = clip.get_source_out_sec();
    let grade_active: bool = !eff_grade.is_neutral();
    let cached_lut: Option<Arc<CubeLut>> = if grade_active {
        access.resolve_lut(eff_grade.lut_cube())
    } else {
        None
    };
    for fx in effects {
        if let VideoEffect::TemporalDenoise {
            strength,
            motion_threshold,
            radius_frames,
        } = fx
        {
            let r: i32 = i32::from((*radius_frames).clamp(1, 4));
            let mut before: Vec<Rgba32FImage> = Vec::new();
            let mut after: Vec<Rgba32FImage> = Vec::new();
            for offset in -r..=r {
                if offset == 0 {
                    continue;
                }
                let nt: f64 = (src_time + f64::from(offset) * step).clamp(src_in, src_out);
                if (nt - src_time).abs() <= 1.0e-6 {
                    continue;
                }
                if let Ok(raw_n) =
                    fetch_clip_frame_depth(access, clip, nt, local_t, (width, height, depth))
                {
                    let mut placed_n: Rgba32FImage =
                        crop_and_transform(&raw_n, width, height, eff_crop, eff_transform);
                    if grade_active {
                        placed_n = apply_video_ps_grade_with_lut(
                            &placed_n,
                            eff_grade,
                            None,
                            None,
                            cached_lut.as_deref(),
                        );
                    }
                    if offset < 0 {
                        before.push(placed_n);
                    } else {
                        after.push(placed_n);
                    }
                }
            }
            let center_idx: usize = before.len();
            let mut window: Vec<&Rgba32FImage> = Vec::with_capacity(before.len() + 1 + after.len());
            for img in &before {
                window.push(img);
            }
            window.push(&current);
            for img in &after {
                window.push(img);
            }
            current =
                apply_temporal_denoise_frames(&window, center_idx, *strength, *motion_threshold);
        } else {
            current = apply_video_effect_at_time(&current, fx, time_sec);
        }
    }
    current
}

/// Checks whether a [`VideoPsGrade`] uses only pointwise [`Adjustments`] with no spatial, LUT, or stylized passes.
///
/// # Arguments
/// - `&VideoPsGrade` - Clip grading state to inspect.
///
/// # Returns
/// - `bool` - True when the grade can be fused directly into a single-pass compositor.
fn is_pointwise_only_grade(grade: &VideoPsGrade) -> bool {
    if grade.lens().is_some()
        || grade.denoise().is_some()
        || grade.lut_cube().is_some()
        || grade.unsharp().is_some()
        || grade.get_temporal_denoise() > 0.0
        || grade.get_blur_radius() > 0.5
        || grade.get_pixelate_size() > 1
        || grade.get_glitch_amount() > 0.0
        || *grade.get_color_grade() != ColorGrade::default()
    {
        return false;
    }
    let adj: &Adjustments = grade.get_adjustments();
    adj.get_hot_pixel() <= 0.0
        && adj.get_clarity() == 0.0
        && adj.get_dehaze() == 0.0
        && adj.get_denoise() == 0.0
        && adj.get_chroma_noise() == 0.0
        && adj.get_sharpen() == 0.0
        && adj.get_vignette() == 0.0
        && adj.get_gradient() == 0.0
}

/// Clamps a potentially non-finite float to `[lo, hi]` matching [`Develop::develop`].
///
/// # Arguments
/// - `f32` - Input parameter value.
/// - `f32` - Lower bound.
/// - `f32` - Upper bound.
///
/// # Returns
/// - `f32` - Finite clamped value.
fn fused_bounded(value: f32, lo: f32, hi: f32) -> f32 {
    if value.is_finite() {
        value.clamp(lo, hi)
    } else {
        0.0
    }
}

/// Clamps non-finite or negative linear RGB values to zero matching [`Develop::develop`].
///
/// # Arguments
/// - `f32` - Raw linear channel value.
///
/// # Returns
/// - `f32` - Finite non-negative linear channel value.
fn fused_nonneg(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

/// Smooth Hermite interpolation over `[edge0, edge1]` matching [`Develop::develop`].
///
/// # Arguments
/// - `f32` - Lower smoothstep edge.
/// - `f32` - Upper smoothstep edge.
/// - `f32` - Input scalar value.
///
/// # Returns
/// - `f32` - Smoothstep weight in `0..=1`.
fn fused_smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t: f32 = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Applies hoisted pointwise [`Adjustments`] math to one RGBA pixel, matching [`Develop::develop`] bit-closely without per-pixel transcendentals.
///
/// # Arguments
/// - `[f32; 4]` - Source linear RGBA pixel.
/// - `&[f32; 16]` - Pre-hoisted grading scalars `[exp_gain, r_wb, g_wb, b_wb, has_wb, contrast, contrast_exp, scene_ln, hi, sh, wh, bl, has_tonal, sat, vib, stretch]`.
/// - `(f32, f32)` - Precomputed `(stretch_softness, stretch_norm)` pair.
///
/// # Returns
/// - `[f32; 4]` - Graded linear RGBA pixel preserving original alpha.
fn grade_pointwise_pixel(pixel: [f32; 4], p: &[f32; 16], stretch_terms: (f32, f32)) -> [f32; 4] {
    if !pixel[3].is_finite() {
        return [0.0; 4];
    }
    if pixel[3] <= 0.0 {
        return sanitize_pixel(pixel);
    }
    let exp_gain: f32 = p[0];
    let mut rgb: [f32; 3] = [
        fused_nonneg(fused_nonneg(pixel[0]) * exp_gain),
        fused_nonneg(fused_nonneg(pixel[1]) * exp_gain),
        fused_nonneg(fused_nonneg(pixel[2]) * exp_gain),
    ];
    if p[4] != 0.0 {
        rgb[0] = fused_nonneg(rgb[0] * p[1]);
        rgb[1] = fused_nonneg(rgb[1] * p[2]);
        rgb[2] = fused_nonneg(rgb[2] * p[3]);
    }
    if p[5] != 0.0 {
        let exponent: f32 = p[6];
        let scene_ln: f32 = p[7];
        for v in &mut rgb {
            if *v > 0.0 {
                let log_v: f32 = scene_ln + (v.ln() - scene_ln) * exponent;
                *v = fused_nonneg(log_v.exp());
            }
        }
    }
    if p[12] != 0.0 {
        let luma: f32 = ColorMath::luminance(rgb);
        let hi_mask: f32 = fused_smoothstep(FUSED_HIGHLIGHT_START, FUSED_HIGHLIGHT_END, luma);
        let sh_mask: f32 = 1.0 - fused_smoothstep(0.0, FUSED_SHADOW_END, luma);
        let wh_mask: f32 = fused_smoothstep(FUSED_WHITE_START, FUSED_WHITE_END, luma);
        let tonal_gain: f32 =
            ((p[8] * hi_mask + p[9] * sh_mask + p[10] * wh_mask) * FUSED_TONAL_GAIN).exp2();
        let black_offset: f32 = p[11] * FUSED_BLACK_LIFT * sh_mask;
        for v in &mut rgb {
            *v = fused_nonneg(*v * tonal_gain + black_offset);
        }
    }
    let sat: f32 = p[13];
    let vib: f32 = p[14];
    if sat != 0.0 || vib != 0.0 {
        let adj_luma: f32 = ColorMath::luminance(rgb);
        let maximum: f32 = rgb[0].max(rgb[1]).max(rgb[2]);
        let minimum: f32 = rgb[0].min(rgb[1]).min(rgb[2]);
        let chroma: f32 = (maximum - minimum) / (maximum + FUSED_EPSILON);
        let factor: f32 = (1.0 + sat) * (1.0 + vib * (1.0 - chroma.clamp(0.0, 1.0)));
        for v in &mut rgb {
            *v = fused_nonneg(adj_luma + (*v - adj_luma) * factor);
        }
    }
    let stretch: f32 = p[15];
    if stretch != 0.0 {
        let (softness, norm): (f32, f32) = stretch_terms;
        let inv_stretch: f32 = 1.0 - stretch;
        for v in &mut rgb {
            let mapped: f32 = (softness * *v).asinh() / norm;
            *v = fused_nonneg(*v * inv_stretch + mapped * stretch);
        }
    }
    [rgb[0], rgb[1], rgb[2], pixel[3]]
}

/// Attempts zero-copy identity-transform + fused color-grade/opacity/blend compositing directly into `canvas_opt`.
///
/// # Arguments
/// - `&mut RenderSessionAccess<'_>` - Active timeline session access wrapper.
/// - `&mut Option<Rgba32FImage>` - Lazily initialized destination canvas.
/// - `&VideoClip` - Active clip to render.
/// - `f64` - Current timeline timestamp in seconds.
/// - `f32` - Effective clip + track opacity in `0..=1`.
/// - `BlendMode` - Active compositing blend mode.
/// - `(u32, u32, u8)` - Render context `(width, height, depth)`.
///
/// # Returns
/// - `Result<bool, String>` - `Ok(true)` when handled via the zero-resample fused fast path, `Ok(false)` to fall back to general clip rendering.
fn try_composite_identity_fused(
    access: &mut RenderSessionAccess<'_>,
    canvas_opt: &mut Option<Rgba32FImage>,
    clip: &VideoClip,
    time_sec: f64,
    opacity: f32,
    blend: BlendMode,
    ctx: (u32, u32, u8),
) -> Result<bool, String> {
    if !clip.get_effects().is_empty()
        || !clip.get_masks().is_empty()
        || clip.get_transition_in().get_kind() != TransitionKind::None
        || clip.get_transition_out().get_kind() != TransitionKind::None
    {
        return Ok(false);
    }
    let eff_crop: CropRect = clip.effective_crop_at(time_sec);
    let eff_transform: ClipTransform = clip.effective_transform_at(time_sec);
    let is_full_crop: bool = eff_crop.get_x() == 0.0
        && eff_crop.get_y() == 0.0
        && eff_crop.get_width() >= 1.0
        && eff_crop.get_height() >= 1.0;
    if !is_full_crop || eff_transform != ClipTransform::default() {
        return Ok(false);
    }
    let eff_grade: VideoPsGrade = clip.effective_grade_at(time_sec);
    if !eff_grade.is_neutral() && !is_pointwise_only_grade(&eff_grade) {
        return Ok(false);
    }
    let (width, height, depth): (u32, u32, u8) = ctx;
    let src_time: f64 = clip
        .source_time_at(time_sec)
        .unwrap_or_else(|| clip.get_source_in_sec());
    let local_t: f64 = (time_sec - clip.get_timeline_start_sec()).max(0.0);
    let adj_opt: Option<&Adjustments> = if *eff_grade.get_adjustments() != Adjustments::default() {
        Some(eff_grade.get_adjustments())
    } else {
        None
    };
    if clip.get_retiming() == RetimingMode::Nearest
        && let ClipKind::MemoryFrames {
            source_id,
            fps: src_fps,
        } = clip.get_kind()
    {
        let frames: Arc<Vec<Rgba32FImage>> = access
            .session()
            .get_memory_sources()
            .get(source_id)
            .cloned()
            .ok_or_else(|| ERR_MEMORY_SOURCE_MISSING.to_string())?;
        if frames.is_empty() {
            return Err(ERR_MEMORY_SOURCE_MISSING.to_string());
        }
        let rate: f64 = if src_fps.is_finite() && *src_fps > 0.0 {
            *src_fps
        } else {
            DEFAULT_FPS
        };
        let idx: usize = ((src_time * rate).round().max(0.0) as usize).min(frames.len() - 1);
        let frame_ref: &Rgba32FImage = &frames[idx];
        if frame_ref.dimensions() != (width, height) {
            return Ok(false);
        }
        composite_identity_fused(
            canvas_opt, frame_ref, adj_opt, opacity, blend, width, height,
        );
        return Ok(true);
    }
    let raw_frame: Arc<Rgba32FImage> =
        fetch_retimed_clip_frame(access, clip, src_time, local_t, (width, height, depth))?;
    if raw_frame.dimensions() != (width, height) {
        return Ok(false);
    }
    composite_identity_fused(
        canvas_opt, &raw_frame, adj_opt, opacity, blend, width, height,
    );
    Ok(true)
}

/// Executes the single-pass zero-resample Rayon fused color-grade, opacity and blend compositor for matching-dimension frames.
///
/// # Arguments
/// - `&mut Option<Rgba32FImage>` - Lazily initialized destination canvas.
/// - `&Rgba32FImage` - Source clip frame with exact dimensions `(width, height)`.
/// - `Option<&Adjustments>` - Optional pointwise [`Adjustments`] grade fused inline.
/// - `f32` - Effective compositing opacity in `0..=1`.
/// - `BlendMode` - Active blend mode.
/// - `u32` - Canvas width in pixels.
/// - `u32` - Canvas height in pixels.
fn composite_identity_fused(
    canvas_opt: &mut Option<Rgba32FImage>,
    src: &Rgba32FImage,
    adj_opt: Option<&Adjustments>,
    opacity: f32,
    blend: BlendMode,
    width: u32,
    height: u32,
) {
    if opacity <= 0.0 || width == 0 || height == 0 {
        return;
    }
    let w: usize = width as usize;
    let src_px: &[[f32; 4]] = src.as_raw().as_chunks::<4>().0;
    let hoisted: Option<([f32; 16], (f32, f32))> = adj_opt.map(|adj: &Adjustments| {
        let exp_gain: f32 = fused_bounded(
            adj.get_exposure(),
            FUSED_MIN_EXPOSURE_EV,
            FUSED_MAX_EXPOSURE_EV,
        )
        .exp2();
        let temp: f32 = fused_bounded(adj.get_temperature(), -1.0, 1.0);
        let tint: f32 = fused_bounded(adj.get_tint(), -1.0, 1.0);
        let has_wb: f32 = if temp != 0.0 || tint != 0.0 { 1.0 } else { 0.0 };
        let warm: f32 = (temp * FUSED_TEMPERATURE_GAIN).exp2();
        let cool: f32 = (-temp * FUSED_TEMPERATURE_GAIN).exp2();
        let mag: f32 = (tint * FUSED_TINT_GAIN).exp2();
        let contrast: f32 = fused_bounded(adj.get_contrast(), -1.0, 1.0);
        let contrast_exp: f32 = contrast.exp2();
        let hi: f32 = fused_bounded(adj.get_highlights(), -1.0, 1.0);
        let sh: f32 = fused_bounded(adj.get_shadows(), -1.0, 1.0);
        let wh: f32 = fused_bounded(adj.get_whites(), -1.0, 1.0);
        let bl: f32 = fused_bounded(adj.get_blacks(), -1.0, 1.0);
        let has_tonal: f32 = if hi != 0.0 || sh != 0.0 || wh != 0.0 || bl != 0.0 {
            1.0
        } else {
            0.0
        };
        let sat: f32 = fused_bounded(adj.get_saturation(), -1.0, 1.0);
        let vib: f32 = fused_bounded(adj.get_vibrance(), -1.0, 1.0);
        let stretch: f32 = fused_bounded(adj.get_stretch(), 0.0, 1.0);
        let softness: f32 = 1.0 + stretch * (FUSED_STRETCH_SOFTNESS - 1.0);
        let norm: f32 = softness.asinh().max(FUSED_EPSILON);
        (
            [
                exp_gain,
                warm * mag,
                1.0 / mag,
                cool * mag,
                has_wb,
                contrast,
                contrast_exp,
                FUSED_SCENE_GRAY.ln(),
                hi,
                sh,
                wh,
                bl,
                has_tonal,
                sat,
                vib,
                stretch,
            ],
            (softness, norm),
        )
    });
    if canvas_opt.is_none() && blend == BlendMode::Normal {
        let mut out: Rgba32FImage = Rgba32FImage::new(width, height);
        let dst_px: &mut [[f32; 4]] = out.as_mut().as_chunks_mut::<4>().0;
        dst_px.par_chunks_mut(w).zip(src_px.par_chunks(w)).for_each(
            |(d_row, s_row): (&mut [[f32; 4]], &[[f32; 4]])| {
                if let Some((params, st_terms)) = hoisted {
                    for (d, &s_in) in d_row.iter_mut().zip(s_row.iter()) {
                        let g: [f32; 4] = grade_pointwise_pixel(s_in, &params, st_terms);
                        let sa: f32 = fused_bounded(g[3] * opacity, 0.0, 1.0);
                        if sa >= 1.0 - 1.0e-6 {
                            *d = [g[0], g[1], g[2], 1.0];
                        } else {
                            *d = [g[0] * sa, g[1] * sa, g[2] * sa, 1.0];
                        }
                    }
                } else {
                    for (d, &s_raw) in d_row.iter_mut().zip(s_row.iter()) {
                        let s_in: [f32; 4] = sanitize_pixel(s_raw);
                        let sa: f32 = fused_bounded(s_in[3] * opacity, 0.0, 1.0);
                        if sa >= 1.0 - 1.0e-6 {
                            *d = [s_in[0], s_in[1], s_in[2], 1.0];
                        } else {
                            *d = [s_in[0] * sa, s_in[1] * sa, s_in[2] * sa, 1.0];
                        }
                    }
                }
            },
        );
        *canvas_opt = Some(out);
        return;
    }
    let canvas: &mut Rgba32FImage =
        canvas_opt.get_or_insert_with(|| new_opaque_black_canvas(width, height));
    if hoisted.is_none() {
        composite_over(canvas, src, opacity, blend);
        return;
    }
    let Some((params, st_terms)) = hoisted else {
        return;
    };
    let dst_px: &mut [[f32; 4]] = canvas.as_mut().as_chunks_mut::<4>().0;
    if blend == BlendMode::Normal {
        dst_px.par_chunks_mut(w).zip(src_px.par_chunks(w)).for_each(
            |(d_row, s_row): (&mut [[f32; 4]], &[[f32; 4]])| {
                for (d, &s_in) in d_row.iter_mut().zip(s_row.iter()) {
                    let g: [f32; 4] = grade_pointwise_pixel(s_in, &params, st_terms);
                    let sa: f32 = fused_bounded(g[3] * opacity, 0.0, 1.0);
                    if sa <= 0.0 {
                        continue;
                    }
                    if sa >= 1.0 - 1.0e-6 {
                        *d = [g[0], g[1], g[2], 1.0];
                        continue;
                    }
                    let da: f32 = d[3].clamp(0.0, 1.0);
                    let out_a: f32 = sa + da * (1.0 - sa);
                    if out_a <= 1.0e-6 {
                        *d = [0.0; 4];
                    } else {
                        let inv_out: f32 = 1.0 / out_a;
                        let w_dst: f32 = da * (1.0 - sa);
                        *d = [
                            (g[0] * sa + d[0] * w_dst) * inv_out,
                            (g[1] * sa + d[1] * w_dst) * inv_out,
                            (g[2] * sa + d[2] * w_dst) * inv_out,
                            out_a,
                        ];
                    }
                }
            },
        );
        return;
    }
    dst_px
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, d_row): (usize, &mut [[f32; 4]])| {
            let s_row: &[[f32; 4]] = &src_px[y * w..(y + 1) * w];
            let y_u32: u32 = y as u32;
            for (x, (d, &s_in)) in d_row.iter_mut().zip(s_row.iter()).enumerate() {
                let mut g: [f32; 4] = grade_pointwise_pixel(s_in, &params, st_terms);
                g[3] *= opacity;
                if g[3] <= 0.0 {
                    continue;
                }
                *d = blend.composite_pixel(*d, g, x as u32, y_u32);
            }
        });
}

/// Fetches a clip frame honoring [`RetimingMode`] (`Nearest`, `FrameBlend`, `OpticalFlow`).
///
/// # Arguments
/// - `&mut RenderSessionAccess<'_>` - Active timeline session access wrapper.
/// - `&VideoClip` - Clip being evaluated.
/// - `f64` - Continuous source media timestamp in seconds.
/// - `f64` - Local elapsed clip timestamp in seconds for multicam switching.
/// - `(u32, u32, u8)` - Render context `(canvas_w, canvas_h, depth)`.
///
/// # Returns
/// - `Result<Arc<Rgba32FImage>, String>` - Raw or temporally interpolated source frame.
fn fetch_retimed_clip_frame(
    access: &mut RenderSessionAccess<'_>,
    clip: &VideoClip,
    src_time: f64,
    local_t: f64,
    ctx: (u32, u32, u8),
) -> Result<Arc<Rgba32FImage>, String> {
    let mode: RetimingMode = clip.get_retiming();
    if mode == RetimingMode::Nearest {
        return fetch_clip_frame_depth(access, clip, src_time, local_t, ctx);
    }
    let src_fps: Option<f64> = match clip.get_kind() {
        ClipKind::MemoryFrames { fps, .. } => Some(if fps.is_finite() && *fps > 0.0 {
            *fps
        } else {
            DEFAULT_FPS
        }),
        ClipKind::VideoFile { .. } => Some(access.session().get_project().get_fps().max(1.0)),
        _ => None,
    };
    let Some(rate) = src_fps else {
        return fetch_clip_frame_depth(access, clip, src_time, local_t, ctx);
    };
    let exact: f64 = src_time.max(0.0) * rate;
    let f0: f64 = exact.floor();
    let frac: f32 = (exact - f0).clamp(0.0, 1.0) as f32;
    if frac <= 1.0e-3 || frac >= 1.0 - 1.0e-3 {
        return fetch_clip_frame_depth(access, clip, src_time, local_t, ctx);
    }
    let t0: f64 = (f0 / rate).clamp(clip.get_source_in_sec(), clip.get_source_out_sec());
    let t1: f64 = ((f0 + 1.0) / rate).clamp(clip.get_source_in_sec(), clip.get_source_out_sec());
    let frame_a: Arc<Rgba32FImage> = fetch_clip_frame_depth(access, clip, t0, local_t, ctx)?;
    let frame_b: Arc<Rgba32FImage> = fetch_clip_frame_depth(access, clip, t1, local_t, ctx)?;
    if frame_a.dimensions() != frame_b.dimensions() {
        return Ok(frame_a);
    }
    let blended: Rgba32FImage = match mode {
        RetimingMode::Nearest => return Ok(frame_a),
        RetimingMode::FrameBlend => blend_frames_linear(&frame_a, &frame_b, frac),
        RetimingMode::OpticalFlow => interpolate_optical_flow(&frame_a, &frame_b, frac),
    };
    Ok(Arc::new(blended))
}

/// Linearly blends two equal-sized frames by fractional weight `alpha` in `0..=1`.
///
/// # Arguments
/// - `&Rgba32FImage` - First bracketing frame (`alpha = 0`).
/// - `&Rgba32FImage` - Second bracketing frame (`alpha = 1`).
/// - `f32` - Blend fraction in `0..=1`.
///
/// # Returns
/// - `Rgba32FImage` - Linearly cross-blended frame.
fn blend_frames_linear(a: &Rgba32FImage, b: &Rgba32FImage, alpha: f32) -> Rgba32FImage {
    let (w, h): (u32, u32) = a.dimensions();
    let inv: f32 = 1.0 - alpha;
    let raw_a: &[f32] = a.as_raw();
    let raw_b: &[f32] = b.as_raw();
    let mut out_raw: Vec<f32> = vec![0.0; raw_a.len()];
    out_raw
        .par_chunks_exact_mut(4)
        .zip(raw_a.par_chunks_exact(4).zip(raw_b.par_chunks_exact(4)))
        .for_each(|(dst, (pa, pb)): (&mut [f32], (&[f32], &[f32]))| {
            dst[0] = pa[0] * inv + pb[0] * alpha;
            dst[1] = pa[1] * inv + pb[1] * alpha;
            dst[2] = pa[2] * inv + pb[2] * alpha;
            dst[3] = pa[3] * inv + pb[3] * alpha;
        });
    Rgba32FImage::from_raw(w, h, out_raw).unwrap_or_else(|| a.clone())
}

/// Extracts a parallel row-major luminance plane from an RGBA32F image.
///
/// # Arguments
/// - `&Rgba32FImage` - Source linear RGBA32F frame.
///
/// # Returns
/// - `Vec<f32>` - Row-major linear luminance buffer of length `width * height`.
fn extract_luma_plane(img: &Rgba32FImage) -> Vec<f32> {
    img.as_raw()
        .as_chunks::<4>()
        .0
        .par_iter()
        .map(|p: &[f32; 4]| ColorMath::luminance([p[0], p[1], p[2]]))
        .collect()
}

/// Evaluates regularized Sum of Absolute Differences for one block shifted by `(dx, dy)`.
///
/// # Arguments
/// - `&[f32]` - Source frame luminance plane.
/// - `&[f32]` - Destination frame luminance plane.
/// - `(usize, usize)` - Frame dimensions `(width, height)`.
/// - `(usize, usize, usize, usize)` - Block bounds `(bx, by, bw, bh)`.
/// - `(isize, isize)` - Candidate displacement `(dx, dy)`.
///
/// # Returns
/// - `f32` - Normalized SAD cost with weak zero-motion preference.
fn compute_block_sad(
    src_luma: &[f32],
    dst_luma: &[f32],
    dims: (usize, usize),
    rect: (usize, usize, usize, usize),
    disp: (isize, isize),
) -> f32 {
    let (w, h): (usize, usize) = dims;
    let (bx, by, bw, bh): (usize, usize, usize, usize) = rect;
    let (dx, dy): (isize, isize) = disp;
    let area: f32 = (bw * bh).max(1) as f32;
    let mut acc: f32 = 0.0;
    for py in 0..bh {
        let sy: usize = by + py;
        let ty: usize = (sy as isize + dy).clamp(0, h as isize - 1) as usize;
        let s_row: usize = sy * w + bx;
        let t_row: usize = ty * w;
        for px in 0..bw {
            let sx: usize = bx + px;
            let tx: usize = (sx as isize + dx).clamp(0, w as isize - 1) as usize;
            acc += (src_luma[s_row + px] - dst_luma[t_row + tx]).abs();
        }
    }
    acc / area + 1.0e-4 * (dx * dx + dy * dy) as f32
}

/// Estimates per-block motion vectors from `src_luma` to `dst_luma` via SAD block matching.
///
/// # Arguments
/// - `&[f32]` - Source frame luminance plane.
/// - `&[f32]` - Destination frame luminance plane.
/// - `usize` - Frame width in pixels.
/// - `usize` - Frame height in pixels.
/// - `usize` - Square block size in pixels.
/// - `isize` - Maximum search radius in pixels along each axis.
///
/// # Returns
/// - `Vec<(f32, f32, f32)>` - Per-block `(vx, vy, energy)` tuples across `(gw * gh)` blocks.
fn estimate_block_flow(
    src_luma: &[f32],
    dst_luma: &[f32],
    w: usize,
    h: usize,
    block: usize,
    radius: isize,
) -> Vec<(f32, f32, f32)> {
    let gw: usize = w.div_ceil(block);
    let gh: usize = h.div_ceil(block);
    let step: isize = if radius > 10 { 2 } else { 1 };
    (0..gw * gh)
        .into_par_iter()
        .map(|idx: usize| {
            let bx: usize = (idx % gw) * block;
            let by: usize = (idx / gw) * block;
            let bw: usize = block.min(w - bx);
            let bh: usize = block.min(h - by);
            let mut mean: f32 = 0.0;
            let mut sum_abs: f32 = 0.0;
            let area: f32 = (bw * bh).max(1) as f32;
            for py in 0..bh {
                let row: usize = (by + py) * w + bx;
                for px in 0..bw {
                    let v: f32 = src_luma[row + px];
                    mean += v;
                    sum_abs += v.abs();
                }
            }
            mean /= area;
            let mut contrast: f32 = 0.0;
            for py in 0..bh {
                let row: usize = (by + py) * w + bx;
                for px in 0..bw {
                    contrast += (src_luma[row + px] - mean).abs();
                }
            }
            let energy: f32 = (contrast + sum_abs * 0.25) / area;
            let rect: (usize, usize, usize, usize) = (bx, by, bw, bh);
            let mut best_dx: isize = 0;
            let mut best_dy: isize = 0;
            let mut best_cost: f32 = compute_block_sad(src_luma, dst_luma, (w, h), rect, (0, 0));
            let mut dy: isize = -radius;
            while dy <= radius {
                let mut dx: isize = -radius;
                while dx <= radius {
                    let cost: f32 = compute_block_sad(src_luma, dst_luma, (w, h), rect, (dx, dy));
                    if cost < best_cost {
                        best_cost = cost;
                        best_dx = dx;
                        best_dy = dy;
                    }
                    dx += step;
                }
                dy += step;
            }
            if step > 1 {
                let cx: isize = best_dx;
                let cy: isize = best_dy;
                for rdy in -1..=1isize {
                    for rdx in -1..=1isize {
                        let ndx: isize = (cx + rdx).clamp(-radius, radius);
                        let ndy: isize = (cy + rdy).clamp(-radius, radius);
                        let cost: f32 =
                            compute_block_sad(src_luma, dst_luma, (w, h), rect, (ndx, ndy));
                        if cost < best_cost {
                            best_cost = cost;
                            best_dx = ndx;
                            best_dy = ndy;
                        }
                    }
                }
            }
            (best_dx as f32, best_dy as f32, energy)
        })
        .collect()
}

/// Synthesizes an intermediate frame at fraction `alpha` using bidirectional block-matching optical flow with occlusion awareness.
///
/// # Arguments
/// - `&Rgba32FImage` - Earlier bracketing frame (`alpha = 0`).
/// - `&Rgba32FImage` - Later bracketing frame (`alpha = 1`).
/// - `f32` - Interpolation timestamp fraction in `0..=1`.
///
/// # Returns
/// - `Rgba32FImage` - Motion-compensated interpolated frame.
fn interpolate_optical_flow(a: &Rgba32FImage, b: &Rgba32FImage, alpha: f32) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = a.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    let block: usize = if w.max(h) >= 640 { 16 } else { 8 };
    let radius: isize = if w.max(h) >= 640 { 16 } else { 14 };
    let luma_a: Vec<f32> = extract_luma_plane(a);
    let luma_b: Vec<f32> = extract_luma_plane(b);
    let fwd_flow: Vec<(f32, f32, f32)> = estimate_block_flow(&luma_a, &luma_b, w, h, block, radius);
    let bwd_flow: Vec<(f32, f32, f32)> = estimate_block_flow(&luma_b, &luma_a, w, h, block, radius);
    let gw: usize = w.div_ceil(block);
    let gh: usize = h.div_ceil(block);
    let mut mid_vx: Vec<f32> = vec![0.0; w * h];
    let mut mid_vy: Vec<f32> = vec![0.0; w * h];
    let mut mid_prio: Vec<f32> = vec![-1.0; w * h];
    let mut fwd_moving: Vec<bool> = vec![false; w * h];
    let mut bwd_moving: Vec<bool> = vec![false; w * h];
    for by_idx in 0..gh {
        for bx_idx in 0..gw {
            let (vx, vy, energy): (f32, f32, f32) = fwd_flow[by_idx * gw + bx_idx];
            let mag: f32 = vx.hypot(vy);
            let is_moving: bool = mag >= FLOW_MOTION_EPS;
            let sx0: usize = bx_idx * block;
            let sy0: usize = by_idx * block;
            let sx1: usize = (sx0 + block).min(w);
            let sy1: usize = (sy0 + block).min(h);
            let prio: f32 = if is_moving {
                10.0 + energy + mag * 0.05
            } else {
                energy * 0.1
            };
            let shift_x: isize = (alpha * vx).round() as isize;
            let shift_y: isize = (alpha * vy).round() as isize;
            for sy in sy0..sy1 {
                let dy: isize = sy as isize + shift_y;
                for sx in sx0..sx1 {
                    if is_moving {
                        fwd_moving[sy * w + sx] = true;
                    }
                    let dx: isize = sx as isize + shift_x;
                    if dx >= 0 && dx < w as isize && dy >= 0 && dy < h as isize {
                        let di: usize = dy as usize * w + dx as usize;
                        if prio > mid_prio[di] {
                            mid_prio[di] = prio;
                            mid_vx[di] = vx;
                            mid_vy[di] = vy;
                        }
                    }
                }
            }
        }
    }
    let inv_alpha: f32 = 1.0 - alpha;
    for by_idx in 0..gh {
        for bx_idx in 0..gw {
            let (bvx, bvy, energy): (f32, f32, f32) = bwd_flow[by_idx * gw + bx_idx];
            let vx: f32 = -bvx;
            let vy: f32 = -bvy;
            let mag: f32 = vx.hypot(vy);
            let is_moving: bool = mag >= FLOW_MOTION_EPS;
            let sx0: usize = bx_idx * block;
            let sy0: usize = by_idx * block;
            let sx1: usize = (sx0 + block).min(w);
            let sy1: usize = (sy0 + block).min(h);
            let prio: f32 = if is_moving {
                10.0 + energy + mag * 0.05
            } else {
                energy * 0.1
            };
            let shift_x: isize = (inv_alpha * bvx).round() as isize;
            let shift_y: isize = (inv_alpha * bvy).round() as isize;
            for sy in sy0..sy1 {
                let dy: isize = sy as isize + shift_y;
                for sx in sx0..sx1 {
                    if is_moving {
                        bwd_moving[sy * w + sx] = true;
                    }
                    let dx: isize = sx as isize + shift_x;
                    if dx >= 0 && dx < w as isize && dy >= 0 && dy < h as isize {
                        let di: usize = dy as usize * w + dx as usize;
                        if prio > mid_prio[di] {
                            mid_prio[di] = prio;
                            mid_vx[di] = vx;
                            mid_vy[di] = vy;
                        }
                    }
                }
            }
        }
    }
    let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    let stride: usize = w * 4;
    out.as_mut()
        .par_chunks_mut(stride)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [f32])| {
            for x in 0..w {
                let idx: usize = y * w + x;
                let vx: f32 = mid_vx[idx];
                let vy: f32 = mid_vy[idx];
                let ax: f32 = (x as f32 - alpha * vx).clamp(0.0, (w - 1) as f32);
                let ay: f32 = (y as f32 - alpha * vy).clamp(0.0, (h - 1) as f32);
                let bx: f32 = (x as f32 + inv_alpha * vx).clamp(0.0, (w - 1) as f32);
                let by: f32 = (y as f32 + inv_alpha * vy).clamp(0.0, (h - 1) as f32);
                let sa: [f32; 4] = Resampler::sample(a, ax, ay, ResampleFilter::Bilinear, true);
                let sb: [f32; 4] = Resampler::sample(b, bx, by, ResampleFilter::Bilinear, true);
                let la: f32 = ColorMath::luminance([sa[0], sa[1], sa[2]]);
                let lb: f32 = ColorMath::luminance([sb[0], sb[1], sb[2]]);
                let pixel: [f32; 4] = if (la - lb).abs() > FLOW_OCCLUSION_DIFF
                    && vx.hypot(vy) < FLOW_MOTION_EPS
                {
                    let a_moved: bool = fwd_moving[ay.round() as usize * w + ax.round() as usize];
                    let b_moved: bool = bwd_moving[by.round() as usize * w + bx.round() as usize];
                    if a_moved && !b_moved {
                        sb
                    } else if b_moved && !a_moved {
                        sa
                    } else {
                        [
                            sa[0] * inv_alpha + sb[0] * alpha,
                            sa[1] * inv_alpha + sb[1] * alpha,
                            sa[2] * inv_alpha + sb[2] * alpha,
                            sa[3] * inv_alpha + sb[3] * alpha,
                        ]
                    }
                } else {
                    [
                        sa[0] * inv_alpha + sb[0] * alpha,
                        sa[1] * inv_alpha + sb[1] * alpha,
                        sa[2] * inv_alpha + sb[2] * alpha,
                        sa[3] * inv_alpha + sb[3] * alpha,
                    ]
                };
                row[x * 4..x * 4 + 4].copy_from_slice(&pixel);
            }
        });
    out
}

/// Fetches a raw linear source frame for one clip using proxy routing, nested timelines, multicam, LRU cache and persistent [`StreamingDecoderPool`].
///
/// # Arguments
/// - `&mut RenderSessionAccess<'_>` - Active editing session access wrapper.
/// - `&VideoClip` - Clip being rendered.
/// - `f64` - Source media timestamp in seconds.
/// - `f64` - Local elapsed clip time in seconds for multicam switching.
/// - `(u32, u32, u8)` - Render context `(canvas_w, canvas_h, depth)`.
///
/// # Returns
/// - `Result<Arc<Rgba32FImage>, String>` - Shared source RGBA32F frame.
fn fetch_clip_frame_depth(
    access: &mut RenderSessionAccess<'_>,
    clip: &VideoClip,
    src_time: f64,
    local_t: f64,
    ctx: (u32, u32, u8),
) -> Result<Arc<Rgba32FImage>, String> {
    let (canvas_w, canvas_h, depth): (u32, u32, u8) = ctx;
    if depth > MAX_NESTED_DEPTH {
        return Err(ERR_NESTED_DEPTH.to_string());
    }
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
            let frames: &Arc<Vec<Rgba32FImage>> = access
                .session()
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
            if let Some(cached) = access.get_source_frame(path, 0, 0, 0) {
                return Ok(cached);
            }
            let img: Arc<Rgba32FImage> = Arc::new(load_image_clip(path)?);
            access.insert_source_frame_with_dims(path.clone(), 0, 0, 0, Arc::clone(&img));
            Ok(img)
        }
        ClipKind::VideoFile { path } => {
            let effective_path: String = if access.session().get_project().get_use_proxies() {
                clip.proxy_path().unwrap_or(path.as_str()).to_string()
            } else {
                path.clone()
            };
            let fps: f64 = access.session().get_project().get_fps().max(1.0);
            let frame_idx: i64 = (src_time * fps).round() as i64;
            if let Some(cached) =
                access.get_source_frame(&effective_path, frame_idx, canvas_w, canvas_h)
            {
                return Ok(cached);
            }
            let frame: Arc<Rgba32FImage> = access.session().get_stream_pool().decode_frame(
                &effective_path,
                src_time,
                fps,
                canvas_w,
                canvas_h,
            )?;
            access.insert_source_frame(effective_path, frame_idx, Arc::clone(&frame));
            Ok(frame)
        }
        ClipKind::NestedTimeline { project } => {
            let mut nested_session: VideoSession = VideoSession::new((**project).clone());
            nested_session.set_memory_sources(access.session().get_memory_sources().clone());
            nested_session.set_lut_cache(access.session().get_lut_cache().clone());
            nested_session.attach_stream_pool(Arc::clone(access.session().get_stream_pool()));
            let mut nested_access: RenderSessionAccess<'_> =
                RenderSessionAccess::Exclusive(&mut nested_session);
            let nested_frame: Rgba32FImage =
                render_timeline_frame_depth(&mut nested_access, src_time.max(0.0), depth + 1)?;
            Ok(Arc::new(nested_frame))
        }
        ClipKind::MultiCam {
            angles,
            active_angle,
            cuts,
        } => {
            if angles.is_empty() {
                return Ok(Arc::new(Rgba32FImage::new(canvas_w, canvas_h)));
            }
            let mut chosen: usize = (*active_angle).min(angles.len() - 1);
            for cut in cuts {
                if cut.get_time_sec() <= local_t + 1.0e-6 {
                    chosen = cut.get_angle_index().min(angles.len() - 1);
                }
            }
            let angle: &MultiCamAngle = &angles[chosen];
            let mut temp_clip: VideoClip = clip.clone();
            temp_clip.set_kind(angle.get_kind().clone());
            let angle_src_time: f64 = (src_time + angle.get_sync_offset_sec()).max(0.0);
            fetch_clip_frame_depth(
                access,
                &temp_clip,
                angle_src_time,
                local_t,
                (canvas_w, canvas_h, depth + 1),
            )
        }
    }
}

/// Loads a still image file via `darkroom-formats` on native targets.
///
/// # Arguments
/// - `&str` - Path to image file.
///
/// # Returns
/// - `Result<Rgba32FImage, String>` - Decoded linear RGBA32F image.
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

/// Crops and affinely transforms a source frame onto the output canvas dimensions using hoisted Jacobian steps and inline bilinear sampling.
///
/// # Arguments
/// - `&Rgba32FImage` - Source clip frame.
/// - `u32` - Output canvas width.
/// - `u32` - Output canvas height.
/// - `CropRect` - Normalized source crop rectangle.
/// - `ClipTransform` - 2D translation, scale and rotation.
///
/// # Returns
/// - `Rgba32FImage` - Placed frame of dimensions `(out_w, out_h)`.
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
    let (sw_u32, sh_u32): (u32, u32) = src.dimensions();
    let sw: usize = sw_u32 as usize;
    let sh: usize = sh_u32 as usize;
    let ow: usize = out_w as usize;
    let oh: usize = out_h as usize;
    if sw == 0 || sh == 0 || ow == 0 || oh == 0 {
        return Rgba32FImage::new(out_w, out_h);
    }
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
    let scale_u: f32 = crop_w / out_w as f32;
    let scale_v: f32 = crop_h / out_h as f32;
    let src_px: &[[f32; 4]] = src.as_raw().as_chunks::<4>().0;
    let mut out: Rgba32FImage = Rgba32FImage::new(out_w, out_h);
    let out_px: &mut [[f32; 4]] = out.as_mut().as_chunks_mut::<4>().0;
    if transform.get_rotation_deg().abs() < 1.0e-5 {
        let max_sx: f32 = (sw - 1) as f32;
        let max_sy: f32 = (sh - 1) as f32;
        let x_lut: Vec<Option<(usize, usize, f32)>> = (0..ow)
            .map(|x: usize| {
                let dx: f32 = x as f32 + 0.5 - cx_out - tx_px;
                let rx: f32 = dx * inv_sx + cx_out;
                if rx < 0.0 || rx >= out_w as f32 {
                    None
                } else {
                    let sx: f32 = (crop_x + rx * scale_u - 0.5).clamp(0.0, max_sx);
                    let x0: usize = sx.floor() as usize;
                    let x1: usize = (x0 + 1).min(sw - 1);
                    Some((x0, x1, sx - x0 as f32))
                }
            })
            .collect();
        out_px
            .par_chunks_mut(ow)
            .enumerate()
            .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
                let dy: f32 = y as f32 + 0.5 - cy_out - ty_px;
                let ry: f32 = dy * inv_sy + cy_out;
                if ry < 0.0 || ry >= out_h as f32 {
                    return;
                }
                let sy: f32 = (crop_y + ry * scale_v - 0.5).clamp(0.0, max_sy);
                let y0: usize = sy.floor() as usize;
                let y1: usize = (y0 + 1).min(sh - 1);
                let fy: f32 = sy - y0 as f32;
                let ify: f32 = 1.0 - fy;
                let r0: &[[f32; 4]] = &src_px[y0 * sw..(y0 + 1) * sw];
                let r1: &[[f32; 4]] = &src_px[y1 * sw..(y1 + 1) * sw];
                for (slot, entry) in row.iter_mut().zip(x_lut.iter()) {
                    if let Some((x0, x1, fx)) = *entry {
                        let ifx: f32 = 1.0 - fx;
                        let w00: f32 = ifx * ify;
                        let w10: f32 = fx * ify;
                        let w01: f32 = ifx * fy;
                        let w11: f32 = fx * fy;
                        let p00: [f32; 4] = r0[x0];
                        let p10: [f32; 4] = r0[x1];
                        let p01: [f32; 4] = r1[x0];
                        let p11: [f32; 4] = r1[x1];
                        *slot = [
                            p00[0] * w00 + p10[0] * w10 + p01[0] * w01 + p11[0] * w11,
                            p00[1] * w00 + p10[1] * w10 + p01[1] * w01 + p11[1] * w11,
                            p00[2] * w00 + p10[2] * w10 + p01[2] * w01 + p11[2] * w11,
                            p00[3] * w00 + p10[3] * w10 + p01[3] * w01 + p11[3] * w11,
                        ];
                    }
                }
            });
        return out;
    }
    let max_sx: f32 = (sw - 1) as f32;
    let max_sy: f32 = (sh - 1) as f32;
    let (sin_r, cos_r): (f32, f32) = (-transform.get_rotation_deg()).to_radians().sin_cos();
    let d_rx_dx: f32 = cos_r * inv_sx;
    let d_ry_dx: f32 = sin_r * inv_sy;
    let d_sx_dx: f32 = d_rx_dx * scale_u;
    let d_sy_dx: f32 = d_ry_dx * scale_v;
    let x0_off: f32 = 0.5 - cx_out - tx_px;
    let ow_f: f32 = out_w as f32;
    let oh_f: f32 = out_h as f32;
    out_px
        .par_chunks_mut(ow)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
            let dy: f32 = y as f32 + 0.5 - cy_out - ty_px;
            let rx0: f32 = (cos_r * x0_off - sin_r * dy) * inv_sx + cx_out;
            let ry0: f32 = (sin_r * x0_off + cos_r * dy) * inv_sy + cy_out;
            let (x_lo, x_hi): (usize, usize) =
                affine_row_span(rx0, d_rx_dx, ow_f, ry0, d_ry_dx, oh_f, ow);
            if x_lo >= x_hi {
                return;
            }
            let x_lo_f: f32 = x_lo as f32;
            let mut sx: f32 = crop_x + (rx0 + d_rx_dx * x_lo_f) * scale_u - 0.5;
            let mut sy: f32 = crop_y + (ry0 + d_ry_dx * x_lo_f) * scale_v - 0.5;
            for slot in &mut row[x_lo..x_hi] {
                let cx: f32 = sx.clamp(0.0, max_sx);
                let cy: f32 = sy.clamp(0.0, max_sy);
                let x0: usize = cx as usize;
                let y0: usize = cy as usize;
                let x1: usize = (x0 + 1).min(sw - 1);
                let y1: usize = (y0 + 1).min(sh - 1);
                let fx: f32 = cx - x0 as f32;
                let fy: f32 = cy - y0 as f32;
                let ifx: f32 = 1.0 - fx;
                let ify: f32 = 1.0 - fy;
                let w00: f32 = ifx * ify;
                let w10: f32 = fx * ify;
                let w01: f32 = ifx * fy;
                let w11: f32 = fx * fy;
                let r0: usize = y0 * sw;
                let r1: usize = y1 * sw;
                let p00: [f32; 4] = src_px[r0 + x0];
                let p10: [f32; 4] = src_px[r0 + x1];
                let p01: [f32; 4] = src_px[r1 + x0];
                let p11: [f32; 4] = src_px[r1 + x1];
                *slot = [
                    p00[0] * w00 + p10[0] * w10 + p01[0] * w01 + p11[0] * w11,
                    p00[1] * w00 + p10[1] * w10 + p01[1] * w01 + p11[1] * w11,
                    p00[2] * w00 + p10[2] * w10 + p01[2] * w01 + p11[2] * w11,
                    p00[3] * w00 + p10[3] * w10 + p01[3] * w01 + p11[3] * w11,
                ];
                sx += d_sx_dx;
                sy += d_sy_dx;
            }
        });
    out
}

/// Computes the inclusive-start exclusive-end horizontal span `[x_lo, x_hi)` where both `0 <= rx0 + x * d_rx < ow_f` and `0 <= ry0 + x * d_ry < oh_f`.
///
/// # Arguments
/// - `f32` - Initial `rx` at `x = 0`.
/// - `f32` - Per-pixel derivative `d_rx / dx`.
/// - `f32` - Exclusive upper bound for `rx`.
/// - `f32` - Initial `ry` at `x = 0`.
/// - `f32` - Per-pixel derivative `d_ry / dx`.
/// - `f32` - Exclusive upper bound for `ry`.
/// - `usize` - Total output row width in pixels.
///
/// # Returns
/// - `(usize, usize)` - Tight in-bounds `[x_lo, x_hi)` pixel range.
fn affine_row_span(
    rx0: f32,
    d_rx: f32,
    ow_f: f32,
    ry0: f32,
    d_ry: f32,
    oh_f: f32,
    ow: usize,
) -> (usize, usize) {
    let mut lo: f32 = 0.0;
    let mut hi: f32 = ow as f32;
    for &(v0, dv, lim) in &[(rx0, d_rx, ow_f), (ry0, d_ry, oh_f)] {
        if dv.abs() < 1.0e-9 {
            if v0 < 0.0 || v0 >= lim {
                return (0, 0);
            }
        } else {
            let t0: f32 = -v0 / dv;
            let t1: f32 = (lim - v0) / dv;
            let (seg_lo, seg_hi): (f32, f32) = if dv > 0.0 { (t0, t1) } else { (t1, t0) };
            lo = lo.max(seg_lo);
            hi = hi.min(seg_hi);
        }
    }
    let start: usize = (lo.ceil().max(0.0) as usize).min(ow);
    let end: usize = (hi.ceil().max(0.0) as usize).min(ow);
    (start, end)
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
/// - `Rgba32FImage` - Graded linear frame.
fn apply_video_ps_grade_with_lut(
    source: &Rgba32FImage,
    grade: &VideoPsGrade,
    prev: Option<&Rgba32FImage>,
    next: Option<&Rgba32FImage>,
    cached_lut: Option<&CubeLut>,
) -> Rgba32FImage {
    let mut owned: Option<Rgba32FImage> = None;
    if let Some(lens) = grade.lens() {
        let cur: &Rgba32FImage = owned.as_ref().unwrap_or(source);
        owned = Some(Develop::lens_correct(cur, lens));
    }
    if grade.get_temporal_denoise() > 0.0 {
        let cur: &Rgba32FImage = owned.as_ref().unwrap_or(source);
        owned = Some(apply_temporal_denoise(
            cur,
            prev,
            next,
            grade.get_temporal_denoise(),
        ));
    }
    if let Some(denoise) = grade.denoise() {
        let cur: &Rgba32FImage = owned.as_ref().unwrap_or(source);
        owned = Some(Develop::denoise_advanced(cur, denoise));
    }
    if *grade.get_adjustments() != Adjustments::default() {
        let cur: &Rgba32FImage = owned.as_ref().unwrap_or(source);
        owned = Some(Develop::develop(cur, grade.get_adjustments()));
    }
    if *grade.get_color_grade() != ColorGrade::default() {
        let cur: &Rgba32FImage = owned.as_ref().unwrap_or(source);
        owned = Some(Develop::color_grade(cur, grade.get_color_grade()));
    }
    if let Some(lut) = cached_lut {
        let cur: &Rgba32FImage = owned.as_ref().unwrap_or(source);
        owned = Some(Develop::apply_lut(cur, lut, 1.0));
    } else if let Some(cube_text) = grade.lut_cube()
        && let Ok(lut) = CubeLut::parse_cube(cube_text)
    {
        let cur: &Rgba32FImage = owned.as_ref().unwrap_or(source);
        owned = Some(Develop::apply_lut(cur, &lut, 1.0));
    }
    if let Some(usm) = grade.unsharp() {
        let cur: &Rgba32FImage = owned.as_ref().unwrap_or(source);
        owned = Some(Develop::unsharp_mask(cur, usm));
    }
    if grade.get_blur_radius() > 0.5 {
        let cur: &Rgba32FImage = owned.as_ref().unwrap_or(source);
        owned = Some(apply_rgba_box_blur(
            cur,
            grade.get_blur_radius().round().clamp(1.0, 64.0) as usize,
        ));
    }
    if grade.get_pixelate_size() > 1 {
        let cur: &Rgba32FImage = owned.as_ref().unwrap_or(source);
        owned = Some(apply_pixelate(cur, grade.get_pixelate_size()));
    }
    if grade.get_glitch_amount() > 0.0 {
        let cur: &Rgba32FImage = owned.as_ref().unwrap_or(source);
        owned = Some(apply_glitch(cur, grade.get_glitch_amount()));
    }
    owned.unwrap_or_else(|| source.clone())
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
/// - `Rgba32FImage` - Temporally denoised frame preserving moving edges and scene cuts.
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

/// Applies separable O(1) tiled box blur to RGBA channels.
///
/// # Arguments
/// - `&Rgba32FImage` - Input image.
/// - `usize` - Blur radius in pixels.
///
/// # Returns
/// - `Rgba32FImage` - Blurred image.
fn apply_rgba_box_blur(src: &Rgba32FImage, radius: usize) -> Rgba32FImage {
    apply_fast_box_blur(src, radius)
}

/// Applies mosaic block pixelation to an image.
///
/// # Arguments
/// - `&Rgba32FImage` - Input frame.
/// - `u32` - Mosaic block size in pixels.
///
/// # Returns
/// - `Rgba32FImage` - Pixelated frame.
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
/// - `Rgba32FImage` - Glitch-stylized frame.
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
/// - `Option<Vec<f32>>` - Combined coverage plane if any matching masks exist.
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
/// - `(Rgba32FImage, f32)` - Transition-modified frame and alpha multiplier.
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

/// Evaluates a smooth cubic Hermite step in `0..=1` across `[edge0, edge1]`.
///
/// # Arguments
/// - `f32` - Lower threshold.
/// - `f32` - Upper threshold.
/// - `f32` - Input scalar value.
///
/// # Returns
/// - `f32` - Smoothstepped weight in `0..=1`.
fn transition_smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t: f32 = ((x - edge0) / (edge1 - edge0).max(1.0e-5)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Evaluates a true overlapping A-to-B transition between outgoing frame `a` and incoming frame `b` at progress `p` in `0..=1`.
///
/// # Arguments
/// - `&Rgba32FImage` - Outgoing clip A frame (`p = 0`).
/// - `&Rgba32FImage` - Incoming clip B frame (`p = 1`).
/// - `TransitionKind` - Transition style.
/// - `f32` - Progress fraction in `0..=1`.
///
/// # Returns
/// - `Rgba32FImage` - Seamlessly transitioned composite frame.
fn apply_ab_transition(
    a: &Rgba32FImage,
    b: &Rgba32FImage,
    kind: TransitionKind,
    p_raw: f32,
) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = a.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    let p: f32 = if p_raw.is_finite() {
        p_raw.clamp(0.0, 1.0)
    } else {
        0.5
    };
    if w == 0 || h == 0 || b.dimensions() != (w_u32, h_u32) {
        return b.clone();
    }
    let a_px: &[[f32; 4]] = a.as_raw().as_chunks::<4>().0;
    let b_px: &[[f32; 4]] = b.as_raw().as_chunks::<4>().0;
    match kind {
        TransitionKind::None => b.clone(),
        TransitionKind::Crossfade | TransitionKind::Dissolve => blend_frames_linear(a, b, p),
        TransitionKind::FadeBlack | TransitionKind::DipBlack => {
            let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
            let out_px: &mut [[f32; 4]] = out.as_mut().as_chunks_mut::<4>().0;
            if p < 0.5 {
                let gain: f32 = 1.0 - 2.0 * p;
                out_px.par_iter_mut().zip(a_px.par_iter()).for_each(
                    |(dst, &pa): (&mut [f32; 4], &[f32; 4])| {
                        *dst = [pa[0] * gain, pa[1] * gain, pa[2] * gain, pa[3]];
                    },
                );
            } else {
                let gain: f32 = 2.0 * (p - 0.5);
                out_px.par_iter_mut().zip(b_px.par_iter()).for_each(
                    |(dst, &pb): (&mut [f32; 4], &[f32; 4])| {
                        *dst = [pb[0] * gain, pb[1] * gain, pb[2] * gain, pb[3]];
                    },
                );
            }
            out
        }
        TransitionKind::FadeWhite | TransitionKind::DipWhite => {
            let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
            let out_px: &mut [[f32; 4]] = out.as_mut().as_chunks_mut::<4>().0;
            if p < 0.5 {
                let t: f32 = 2.0 * p;
                let inv: f32 = 1.0 - t;
                out_px.par_iter_mut().zip(a_px.par_iter()).for_each(
                    |(dst, &pa): (&mut [f32; 4], &[f32; 4])| {
                        *dst = [pa[0] * inv + t, pa[1] * inv + t, pa[2] * inv + t, pa[3]];
                    },
                );
            } else {
                let t: f32 = 2.0 * (p - 0.5);
                let inv: f32 = 1.0 - t;
                out_px.par_iter_mut().zip(b_px.par_iter()).for_each(
                    |(dst, &pb): (&mut [f32; 4], &[f32; 4])| {
                        *dst = [pb[0] * t + inv, pb[1] * t + inv, pb[2] * t + inv, pb[3]];
                    },
                );
            }
            out
        }
        TransitionKind::PushLeft
        | TransitionKind::PushRight
        | TransitionKind::PushUp
        | TransitionKind::PushDown => {
            let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
            let out_px: &mut [[f32; 4]] = out.as_mut().as_chunks_mut::<4>().0;
            let wf: f32 = w as f32;
            let hf: f32 = h as f32;
            out_px
                .par_chunks_mut(w)
                .enumerate()
                .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
                    let fy: f32 = y as f32;
                    for (x, slot) in row.iter_mut().enumerate() {
                        let fx: f32 = x as f32;
                        *slot = match kind {
                            TransitionKind::PushLeft => {
                                let split: f32 = (1.0 - p) * wf;
                                if fx < split {
                                    sample_bilinear_clamped(a_px, w, h, fx + p * wf, fy)
                                } else {
                                    sample_bilinear_clamped(b_px, w, h, fx - split, fy)
                                }
                            }
                            TransitionKind::PushRight => {
                                let split: f32 = p * wf;
                                if fx < split {
                                    sample_bilinear_clamped(b_px, w, h, fx + (1.0 - p) * wf, fy)
                                } else {
                                    sample_bilinear_clamped(a_px, w, h, fx - split, fy)
                                }
                            }
                            TransitionKind::PushUp => {
                                let split: f32 = (1.0 - p) * hf;
                                if fy < split {
                                    sample_bilinear_clamped(a_px, w, h, fx, fy + p * hf)
                                } else {
                                    sample_bilinear_clamped(b_px, w, h, fx, fy - split)
                                }
                            }
                            _ => {
                                let split: f32 = p * hf;
                                if fy < split {
                                    sample_bilinear_clamped(b_px, w, h, fx, fy + (1.0 - p) * hf)
                                } else {
                                    sample_bilinear_clamped(a_px, w, h, fx, fy - split)
                                }
                            }
                        };
                    }
                });
            out
        }
        TransitionKind::WhipPan => {
            let eased: f32 = p * p * (3.0 - 2.0 * p);
            let pushed: Rgba32FImage = apply_ab_transition(a, b, TransitionKind::PushLeft, eased);
            let vel: f32 = 4.0 * p * (1.0 - p);
            let dist: f32 = vel * (w as f32 * 0.25).max(4.0);
            VideoEffect::MotionBlur {
                angle_deg: 0.0,
                distance_px: dist,
                samples: 9,
            }
            .apply(&pushed)
        }
        TransitionKind::WipeLeft
        | TransitionKind::WipeRight
        | TransitionKind::WipeDown
        | TransitionKind::WipeUp
        | TransitionKind::FeatheredWipe
        | TransitionKind::IrisCircle
        | TransitionKind::ClockWipe
        | TransitionKind::LumaMatte => {
            let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
            let out_px: &mut [[f32; 4]] = out.as_mut().as_chunks_mut::<4>().0;
            let inv_w: f32 = 1.0 / w.max(1) as f32;
            let inv_h: f32 = 1.0 / h.max(1) as f32;
            let tau: f32 = (2.0 * PI) as f32;
            out_px
                .par_chunks_mut(w)
                .enumerate()
                .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
                    let ny: f32 = (y as f32 + 0.5) * inv_h;
                    let a_row: &[[f32; 4]] = &a_px[y * w..(y + 1) * w];
                    let b_row: &[[f32; 4]] = &b_px[y * w..(y + 1) * w];
                    for (x, slot) in row.iter_mut().enumerate() {
                        let nx: f32 = (x as f32 + 0.5) * inv_w;
                        let pa: [f32; 4] = a_row[x];
                        let pb: [f32; 4] = b_row[x];
                        let wb: f32 = match kind {
                            TransitionKind::WipeLeft => {
                                if nx <= p {
                                    1.0
                                } else {
                                    0.0
                                }
                            }
                            TransitionKind::WipeRight => {
                                if nx >= 1.0 - p {
                                    1.0
                                } else {
                                    0.0
                                }
                            }
                            TransitionKind::WipeDown => {
                                if ny <= p {
                                    1.0
                                } else {
                                    0.0
                                }
                            }
                            TransitionKind::WipeUp => {
                                if ny >= 1.0 - p {
                                    1.0
                                } else {
                                    0.0
                                }
                            }
                            TransitionKind::FeatheredWipe => {
                                let edge: f32 =
                                    p * (1.0 + 2.0 * WIPE_FEATHER_HALF) - WIPE_FEATHER_HALF;
                                1.0 - transition_smoothstep(
                                    edge - WIPE_FEATHER_HALF,
                                    edge + WIPE_FEATHER_HALF,
                                    nx,
                                )
                            }
                            TransitionKind::IrisCircle => {
                                let dx: f32 = 2.0 * nx - 1.0;
                                let dy: f32 = 2.0 * ny - 1.0;
                                let dist: f32 = dx.hypot(dy) * INV_SQRT_2;
                                let rad: f32 =
                                    p * (1.0 + 2.0 * IRIS_FEATHER_HALF) - IRIS_FEATHER_HALF;
                                1.0 - transition_smoothstep(
                                    rad - IRIS_FEATHER_HALF,
                                    rad + IRIS_FEATHER_HALF,
                                    dist,
                                )
                            }
                            TransitionKind::ClockWipe => {
                                let dx: f32 = nx - 0.5;
                                let dy: f32 = ny - 0.5;
                                let ang: f32 = dx.atan2(-dy);
                                let frac: f32 = if ang < 0.0 {
                                    ang / tau + 1.0
                                } else {
                                    ang / tau
                                };
                                let edge: f32 =
                                    p * (1.0 + 2.0 * CLOCK_FEATHER_HALF) - CLOCK_FEATHER_HALF;
                                1.0 - transition_smoothstep(
                                    edge - CLOCK_FEATHER_HALF,
                                    edge + CLOCK_FEATHER_HALF,
                                    frac,
                                )
                            }
                            _ => {
                                let luma: f32 =
                                    ColorMath::luminance([pa[0], pa[1], pa[2]]).clamp(0.0, 1.0);
                                let thresh: f32 = p * (1.0 + 2.0 * LUMA_MATTE_FEATHER_HALF)
                                    - LUMA_MATTE_FEATHER_HALF;
                                1.0 - transition_smoothstep(
                                    thresh - LUMA_MATTE_FEATHER_HALF,
                                    thresh + LUMA_MATTE_FEATHER_HALF,
                                    luma,
                                )
                            }
                        };
                        let wa: f32 = 1.0 - wb;
                        *slot = [
                            pa[0] * wa + pb[0] * wb,
                            pa[1] * wa + pb[1] * wb,
                            pa[2] * wa + pb[2] * wb,
                            pa[3] * wa + pb[3] * wb,
                        ];
                    }
                });
            out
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
            let slid_b: Rgba32FImage = crop_and_transform(b, w_u32, h_u32, CropRect::full(), t);
            let mut out: Rgba32FImage = a.clone();
            composite_over(&mut out, &slid_b, 1.0, BlendMode::Normal);
            out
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
            let zoomed_b: Rgba32FImage = crop_and_transform(b, w_u32, h_u32, CropRect::full(), t);
            blend_frames_linear(a, &zoomed_b, p)
        }
    }
}

/// Evaluates one solo transition at progress `p` in `0..=1` (`0` = fully hidden, `1` = fully visible).
///
/// # Arguments
/// - `Rgba32FImage` - Clip frame.
/// - `TransitionKind` - Transition type.
/// - `f32` - Visibility progress in `0..=1`.
///
/// # Returns
/// - `(Rgba32FImage, f32)` - Transformed frame and global opacity multiplier.
fn apply_single_transition(
    mut frame: Rgba32FImage,
    kind: TransitionKind,
    p: f32,
) -> (Rgba32FImage, f32) {
    let (w, h): (u32, u32) = frame.dimensions();
    match kind {
        TransitionKind::None => (frame, 1.0),
        TransitionKind::Crossfade | TransitionKind::Dissolve => (frame, p),
        TransitionKind::FadeBlack | TransitionKind::DipBlack => {
            for px in frame.as_mut().as_chunks_mut::<4>().0 {
                px[0] *= p;
                px[1] *= p;
                px[2] *= p;
            }
            (frame, 1.0)
        }
        TransitionKind::FadeWhite | TransitionKind::DipWhite => {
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
        | TransitionKind::WipeUp
        | TransitionKind::FeatheredWipe
        | TransitionKind::IrisCircle
        | TransitionKind::ClockWipe
        | TransitionKind::LumaMatte => {
            let transparent: Rgba32FImage = Rgba32FImage::new(w, h);
            (apply_ab_transition(&transparent, &frame, kind, p), 1.0)
        }
        TransitionKind::SlideLeft
        | TransitionKind::SlideRight
        | TransitionKind::PushLeft
        | TransitionKind::PushRight
        | TransitionKind::PushUp
        | TransitionKind::PushDown
        | TransitionKind::WhipPan => {
            let (tx, ty): (f32, f32) = match kind {
                TransitionKind::SlideLeft | TransitionKind::PushRight => (-(1.0 - p), 0.0),
                TransitionKind::SlideRight | TransitionKind::PushLeft | TransitionKind::WhipPan => {
                    (1.0 - p, 0.0)
                }
                TransitionKind::PushUp => (0.0, 1.0 - p),
                _ => (0.0, -(1.0 - p)),
            };
            let t: ClipTransform = ClipTransform {
                tx,
                ty,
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
    if blend == BlendMode::Normal {
        let row_px: usize = width.max(1);
        dst.par_chunks_mut(row_px)
            .zip(src.par_chunks(row_px))
            .for_each(|(d_row, s_row): (&mut [[f32; 4]], &[[f32; 4]])| {
                for (d, s_in) in d_row.iter_mut().zip(s_row.iter()) {
                    let sr: f32 = if s_in[0].is_finite() { s_in[0] } else { 0.0 };
                    let sg: f32 = if s_in[1].is_finite() { s_in[1] } else { 0.0 };
                    let sb: f32 = if s_in[2].is_finite() { s_in[2] } else { 0.0 };
                    let sa_raw: f32 = if s_in[3].is_finite() { s_in[3] } else { 0.0 };
                    let sa: f32 = (sa_raw * opacity).clamp(0.0, 1.0);
                    if sa <= 0.0 {
                        continue;
                    }
                    if sa >= 1.0 - 1.0e-6 {
                        *d = [sr, sg, sb, 1.0];
                        continue;
                    }
                    let da: f32 = if d[3].is_finite() {
                        d[3].clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let out_a: f32 = sa + da * (1.0 - sa);
                    if out_a <= 1.0e-6 {
                        *d = [0.0; 4];
                    } else {
                        let inv_out: f32 = 1.0 / out_a;
                        let w_dst: f32 = da * (1.0 - sa);
                        *d = [
                            (sr * sa + d[0] * w_dst) * inv_out,
                            (sg * sa + d[1] * w_dst) * inv_out,
                            (sb * sa + d[2] * w_dst) * inv_out,
                            out_a,
                        ];
                    }
                }
            });
        return;
    }
    dst.par_iter_mut()
        .enumerate()
        .for_each(|(idx, d): (usize, &mut [f32; 4])| {
            let raw: [f32; 4] = src[idx];
            let mut s: [f32; 4] = [
                if raw[0].is_finite() { raw[0] } else { 0.0 },
                if raw[1].is_finite() { raw[1] } else { 0.0 },
                if raw[2].is_finite() { raw[2] } else { 0.0 },
                if raw[3].is_finite() { raw[3] } else { 0.0 },
            ];
            s[3] *= opacity;
            if s[3] <= 0.0 {
                return;
            }
            let x: u32 = (idx % width) as u32;
            let y: u32 = (idx / width) as u32;
            *d = blend.composite_pixel(*d, s, x, y);
        });
}

/// Reports whether a Unicode scalar value should occupy a square full-width CJK em box.
///
/// # Arguments
/// - `char` - Unicode character.
///
/// # Returns
/// - `bool` - True for CJK ideographs, Kana, Hangul and fullwidth forms.
fn is_wide_unicode(ch: char) -> bool {
    let cp: u32 = ch as u32;
    (0x2E80..=0x9FFF).contains(&cp)
        || (0xAC00..=0xD7AF).contains(&cp)
        || (0xF900..=0xFAFF).contains(&cp)
        || (0xFF00..=0xFFEF).contains(&cp)
        || (0x20000..=0x2FA1F).contains(&cp)
}

/// Returns glyph bounding width in output pixels for character `ch` at height `font_h`.
///
/// # Arguments
/// - `char` - Character to measure.
/// - `f32` - Font height in pixels.
///
/// # Returns
/// - `f32` - Glyph box width in pixels.
fn char_glyph_width(ch: char, font_h: f32) -> f32 {
    if is_wide_unicode(ch) {
        font_h * 0.92
    } else if ch == ' ' {
        font_h * 0.45
    } else {
        font_h * (FONT_GLYPH_W as f32 / FONT_GLYPH_H as f32)
    }
}

/// Returns horizontal advance in pixels for character `ch` including inter-glyph gap and letter spacing.
///
/// # Arguments
/// - `char` - Character to measure.
/// - `f32` - Font height in pixels.
/// - `f32` - Extra letter spacing in pixels.
///
/// # Returns
/// - `f32` - Advance step in pixels.
fn char_advance(ch: char, font_h: f32, letter_spacing: f32) -> f32 {
    let base_gap: f32 = (font_h / FONT_GLYPH_H as f32).max(1.0);
    (char_glyph_width(ch, font_h) + base_gap + letter_spacing).max(1.0)
}

/// Measures the pixel width of a single text line.
///
/// # Arguments
/// - `&[char]` - Characters belonging to the line.
/// - `f32` - Font height in pixels.
/// - `f32` - Extra letter spacing in pixels.
///
/// # Returns
/// - `f32` - Total horizontal span in pixels.
fn measure_line_width(chars: &[char], font_h: f32, letter_spacing: f32) -> f32 {
    if chars.is_empty() {
        return 0.0;
    }
    let mut width: f32 = 0.0;
    for (i, &ch) in chars.iter().enumerate() {
        if i + 1 == chars.len() {
            width += char_glyph_width(ch, font_h);
        } else {
            width += char_advance(ch, font_h, letter_spacing);
        }
    }
    width
}

/// Splits and wraps UTF-8 text into display lines respecting `\n`, word boundaries and CJK break points.
///
/// # Arguments
/// - `&str` - Input UTF-8 text.
/// - `f32` - Font height in pixels.
/// - `f32` - Extra letter spacing in pixels.
/// - `f32` - Maximum allowed line width in pixels (`f32::INFINITY` disables wrapping).
///
/// # Returns
/// - `Vec<Vec<char>>` - Wrapped display lines.
fn wrap_text_lines(text: &str, font_h: f32, letter_spacing: f32, max_w: f32) -> Vec<Vec<char>> {
    let mut lines: Vec<Vec<char>> = Vec::new();
    for para in text.split('\n') {
        let chars: Vec<char> = para.chars().collect();
        if chars.is_empty() {
            lines.push(Vec::new());
            continue;
        }
        let mut cur: Vec<char> = Vec::new();
        let mut cur_w: f32 = 0.0;
        let mut last_space: Option<usize> = None;
        for ch in chars {
            let adv: f32 = char_advance(ch, font_h, letter_spacing);
            if !cur.is_empty() && cur_w + char_glyph_width(ch, font_h) > max_w {
                if let Some(sp) = last_space {
                    let tail: Vec<char> = cur.split_off(sp + 1);
                    while cur.last() == Some(&' ') {
                        cur.pop();
                    }
                    lines.push(cur);
                    cur = tail;
                    last_space = cur.iter().rposition(|c: &char| *c == ' ');
                    cur_w = cur
                        .iter()
                        .map(|c: &char| char_advance(*c, font_h, letter_spacing))
                        .sum();
                    if ch != ' ' || !cur.is_empty() {
                        if ch == ' ' {
                            last_space = Some(cur.len());
                        }
                        cur.push(ch);
                        cur_w += adv;
                    }
                } else {
                    lines.push(cur);
                    cur = Vec::new();
                    cur_w = 0.0;
                    last_space = None;
                    if ch != ' ' {
                        cur.push(ch);
                        cur_w = adv;
                    }
                }
            } else {
                if ch == ' ' {
                    last_space = Some(cur.len());
                }
                cur.push(ch);
                cur_w += adv;
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
    }
    lines
}

/// Hermite smoothstep clamping `x` smoothly between `edge0` and `edge1`.
///
/// # Arguments
/// - `f32` - Lower edge.
/// - `f32` - Upper edge.
/// - `f32` - Sample scalar.
///
/// # Returns
/// - `f32` - Smooth weight in `0..=1`.
fn smoothstep_f32(edge0: f32, edge1: f32, x: f32) -> f32 {
    if (edge1 - edge0).abs() < 1.0e-6 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t: f32 = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Reads one binary cell from a monochrome glyph bitmask returning `0.0` outside bounds.
///
/// # Arguments
/// - `&[u16]` - Row bitmasks (MSB at column `0`).
/// - `usize` - Grid width in bits.
/// - `usize` - Grid height in rows.
/// - `isize` - Signed column coordinate.
/// - `isize` - Signed row coordinate.
///
/// # Returns
/// - `f32` - `1.0` when inside bounds and lit, otherwise `0.0`.
fn glyph_bit_at(rows: &[u16], gw: usize, gh: usize, cx: isize, cy: isize) -> f32 {
    let out_x: bool = cx < 0 || cx >= gw as isize;
    let out_y: bool = cy < 0 || cy >= gh as isize;
    if out_x || out_y {
        return 0.0;
    }
    let bits: u16 = rows[cy as usize];
    if ((bits >> (gw - 1 - cx as usize)) & 1) != 0 {
        1.0
    } else {
        0.0
    }
}

/// Samples a monochrome glyph bitmap at continuous grid coordinate `(gx, gy)` using bilinear interpolation.
///
/// # Arguments
/// - `&[u16]` - Row bitmasks (MSB at column `0`).
/// - `usize` - Grid width in bits.
/// - `usize` - Grid height in rows.
/// - `f32` - Continuous column coordinate in `0..=gw`.
/// - `f32` - Continuous row coordinate in `0..=gh`.
///
/// # Returns
/// - `f32` - Smooth interpolated coverage in `0..=1`.
fn sample_glyph_grid_bilinear(rows: &[u16], gw: usize, gh: usize, gx: f32, gy: f32) -> f32 {
    let sx: f32 = gx - 0.5;
    let sy: f32 = gy - 0.5;
    let x0: isize = sx.floor() as isize;
    let y0: isize = sy.floor() as isize;
    let fx: f32 = sx - x0 as f32;
    let fy: f32 = sy - y0 as f32;
    let v00: f32 = glyph_bit_at(rows, gw, gh, x0, y0);
    let v10: f32 = glyph_bit_at(rows, gw, gh, x0 + 1, y0);
    let v01: f32 = glyph_bit_at(rows, gw, gh, x0, y0 + 1);
    let v11: f32 = glyph_bit_at(rows, gw, gh, x0 + 1, y0 + 1);
    let top: f32 = v00 + (v10 - v00) * fx;
    let bot: f32 = v01 + (v11 - v01) * fx;
    top + (bot - top) * fy
}

/// Applies a separable 2-pass scalar box blur to a single-channel alpha plane.
///
/// # Arguments
/// - `&mut [f32]` - Row-major alpha plane modified in place.
/// - `usize` - Plane width.
/// - `usize` - Plane height.
/// - `usize` - Blur radius in pixels.
fn blur_alpha_plane(plane: &mut [f32], w: usize, h: usize, radius: usize) {
    if radius == 0 || w == 0 || h == 0 {
        return;
    }
    let r: isize = radius as isize;
    let win: f32 = (radius * 2 + 1) as f32;
    let mut temp: Vec<f32> = vec![0.0; w * h];
    for _ in 0..2usize {
        for y in 0..h {
            let mut acc: f32 = 0.0;
            for dx in -r..=r {
                let sx: usize = dx.clamp(0, w as isize - 1) as usize;
                acc += plane[y * w + sx];
            }
            for x in 0..w {
                temp[y * w + x] = acc / win;
                let leave: usize = (x as isize - r).clamp(0, w as isize - 1) as usize;
                let enter: usize = (x as isize + r + 1).clamp(0, w as isize - 1) as usize;
                acc += plane[y * w + enter] - plane[y * w + leave];
            }
        }
        for x in 0..w {
            let mut acc: f32 = 0.0;
            for dy in -r..=r {
                let sy: usize = dy.clamp(0, h as isize - 1) as usize;
                acc += temp[sy * w + x];
            }
            for y in 0..h {
                plane[y * w + x] = acc / win;
                let leave: usize = (y as isize - r).clamp(0, h as isize - 1) as usize;
                let enter: usize = (y as isize + r + 1).clamp(0, h as isize - 1) as usize;
                acc += temp[enter * w + x] - temp[leave * w + x];
            }
        }
    }
}

/// Blends straight-alpha foreground color `src` over destination pixel `dst`.
///
/// # Arguments
/// - `[f32; 4]` - Existing straight-alpha RGBA pixel.
/// - `[f32; 4]` - Foreground straight-alpha RGBA color.
/// - `f32` - Additional coverage factor in `0..=1`.
///
/// # Returns
/// - `[f32; 4]` - Composited straight-alpha RGBA pixel.
fn over_straight_rgba(dst: [f32; 4], src: [f32; 4], cov: f32) -> [f32; 4] {
    let sa: f32 = (src[3] * cov).clamp(0.0, 1.0);
    if sa <= 1.0e-6 {
        return dst;
    }
    let da: f32 = dst[3].clamp(0.0, 1.0);
    let out_a: f32 = sa + da * (1.0 - sa);
    if out_a <= 1.0e-6 {
        return [0.0; 4];
    }
    let inv_out: f32 = 1.0 / out_a;
    let w_dst: f32 = da * (1.0 - sa);
    [
        (src[0] * sa + dst[0] * w_dst) * inv_out,
        (src[1] * sa + dst[1] * w_dst) * inv_out,
        (src[2] * sa + dst[2] * w_dst) * inv_out,
        out_a,
    ]
}

/// Renders a high-resolution supersampled anti-aliased multi-line Unicode/CJK text overlay with outline and drop shadow.
///
/// # Arguments
/// - `&TextStyle` - Title or subtitle text styling parameters.
/// - `u32` - Canvas width in pixels.
/// - `u32` - Canvas height in pixels.
///
/// # Returns
/// - `Rgba32FImage` - Transparent RGBA32F canvas containing the anti-aliased overlay.
pub(crate) fn render_text_overlay(style: &TextStyle, width: u32, height: u32) -> Rgba32FImage {
    let mut canvas: Rgba32FImage = Rgba32FImage::new(width, height);
    let text: &str = style.get_text();
    if text.is_empty() || width == 0 || height == 0 {
        return canvas;
    }
    let font_h: f32 = style.get_font_size().max(7) as f32;
    let letter_spacing: f32 = style.get_letter_spacing();
    let line_step: f32 = font_h * style.get_line_height().clamp(0.8, 3.0);
    let max_w: f32 = if style.get_max_width_frac() > 0.0 {
        (width as f32 * style.get_max_width_frac().clamp(0.1, 1.0)).max(font_h)
    } else {
        f32::INFINITY
    };
    let lines: Vec<Vec<char>> = wrap_text_lines(text, font_h, letter_spacing, max_w);
    if lines.is_empty() {
        return canvas;
    }
    let line_widths: Vec<f32> = lines
        .iter()
        .map(|l: &Vec<char>| measure_line_width(l, font_h, letter_spacing))
        .collect();
    let max_line_w: f32 = line_widths.iter().copied().fold(0.0_f32, f32::max);
    let total_h: f32 = if lines.len() == 1 {
        font_h
    } else {
        (lines.len() - 1) as f32 * line_step + font_h
    };
    let anchor_x: f32 = style.get_pos_x().clamp(0.0, 1.0) * width as f32;
    let anchor_y: f32 = style.get_pos_y().clamp(0.0, 1.0) * height as f32;
    let block_top: f32 = anchor_y - total_h * 0.5;
    let block_left: f32 = match style.get_align() {
        TextAlign::Left => anchor_x,
        TextAlign::Center => anchor_x - max_line_w * 0.5,
        TextAlign::Right => anchor_x - max_line_w,
    };
    let w_usize: usize = width as usize;
    let h_usize: usize = height as usize;
    let bg: [f32; 4] = style.get_bg_color();
    if bg[3] > 0.0 {
        let pad: f32 = (font_h * 0.25).max(4.0);
        let x0: i32 = (block_left - pad).floor().max(0.0) as i32;
        let y0: i32 = (block_top - pad).floor().max(0.0) as i32;
        let x1: i32 = (block_left + max_line_w + pad).ceil().min(width as f32) as i32;
        let y1: i32 = (block_top + total_h + pad).ceil().min(height as f32) as i32;
        for y in y0..y1 {
            for x in x0..x1 {
                canvas.put_pixel(x as u32, y as u32, Rgba(bg));
            }
        }
    }
    let mut glyph_alpha: Vec<f32> = vec![0.0; w_usize * h_usize];
    let ss: usize = TEXT_SUPERSAMPLE;
    let ss_inv: f32 = 1.0 / ss as f32;
    let ss_area_inv: f32 = 1.0 / (ss * ss) as f32;
    for (li, chars) in lines.iter().enumerate() {
        let lw: f32 = line_widths[li];
        let mut cursor_x: f32 = match style.get_align() {
            TextAlign::Left => anchor_x,
            TextAlign::Center => anchor_x - lw * 0.5,
            TextAlign::Right => anchor_x - lw,
        };
        let line_y: f32 = block_top + li as f32 * line_step;
        for &ch in chars {
            let gw_px: f32 = char_glyph_width(ch, font_h);
            let adv_px: f32 = char_advance(ch, font_h, letter_spacing);
            if ch != ' ' {
                let (rows, grid_w, grid_h): (Vec<u16>, usize, usize) = if is_wide_unicode(ch) {
                    (cjk_glyph_9x9(ch).to_vec(), CJK_GLYPH_DIM, CJK_GLYPH_DIM)
                } else {
                    (
                        bitmap_glyph_5x7(ch)
                            .iter()
                            .map(|&b: &u8| u16::from(b))
                            .collect(),
                        FONT_GLYPH_W,
                        FONT_GLYPH_H,
                    )
                };
                let px0: i32 = (cursor_x - 1.0).floor().max(0.0) as i32;
                let py0: i32 = (line_y - 1.0).floor().max(0.0) as i32;
                let px1: i32 = (cursor_x + gw_px + 1.0).ceil().min(width as f32) as i32;
                let py1: i32 = (line_y + font_h + 1.0).ceil().min(height as f32) as i32;
                for py in py0..py1 {
                    for px in px0..px1 {
                        let mut acc: f32 = 0.0;
                        for sy in 0..ss {
                            let sample_y: f32 = py as f32 + (sy as f32 + 0.5) * ss_inv;
                            let gy: f32 = ((sample_y - line_y) / font_h) * grid_h as f32;
                            for sx in 0..ss {
                                let sample_x: f32 = px as f32 + (sx as f32 + 0.5) * ss_inv;
                                let gx: f32 = ((sample_x - cursor_x) / gw_px) * grid_w as f32;
                                let raw_cov: f32 =
                                    sample_glyph_grid_bilinear(&rows, grid_w, grid_h, gx, gy);
                                acc += smoothstep_f32(0.24, 0.72, raw_cov);
                            }
                        }
                        let cov: f32 = (acc * ss_area_inv).clamp(0.0, 1.0);
                        let idx: usize = py as usize * w_usize + px as usize;
                        if cov > glyph_alpha[idx] {
                            glyph_alpha[idx] = cov;
                        }
                    }
                }
            }
            cursor_x += adv_px;
        }
    }
    let stroke_r: f32 = style.get_stroke_px().min(16) as f32;
    let mut stroke_alpha: Vec<f32> = vec![0.0; w_usize * h_usize];
    if stroke_r > 0.0 {
        let search_r: i32 = (stroke_r + 1.0).ceil() as i32;
        let max_d2: f32 = (stroke_r + 1.0) * (stroke_r + 1.0);
        stroke_alpha.par_chunks_mut(w_usize).enumerate().for_each(
            |(y, row): (usize, &mut [f32])| {
                for (x, slot) in row.iter_mut().enumerate() {
                    let mut best: f32 = 0.0;
                    for dy in -search_r..=search_r {
                        let ny: i32 = y as i32 + dy;
                        if ny < 0 || ny >= height as i32 {
                            continue;
                        }
                        let dy2: f32 = (dy * dy) as f32;
                        for dx in -search_r..=search_r {
                            let d2: f32 = (dx * dx) as f32 + dy2;
                            if d2 > max_d2 {
                                continue;
                            }
                            let nx: i32 = x as i32 + dx;
                            if nx < 0 || nx >= width as i32 {
                                continue;
                            }
                            let g: f32 = glyph_alpha[ny as usize * w_usize + nx as usize];
                            if g <= 1.0e-3 {
                                continue;
                            }
                            let dist: f32 = d2.sqrt();
                            let ring: f32 = smoothstep_f32(stroke_r + 0.65, stroke_r - 0.65, dist);
                            let cov: f32 = (g * ring).clamp(0.0, 1.0);
                            if cov > best {
                                best = cov;
                            }
                        }
                    }
                    *slot = best;
                }
            },
        );
    }
    let sh_col: [f32; 4] = style.get_shadow_color();
    let has_shadow: bool = sh_col[3] > 0.0
        && (style.get_shadow_offset_x().abs() > 0.0
            || style.get_shadow_offset_y().abs() > 0.0
            || style.get_shadow_blur_px() > 0.0);
    let shadow_alpha: Vec<f32> = if has_shadow {
        let ox: i32 = style.get_shadow_offset_x().round() as i32;
        let oy: i32 = style.get_shadow_offset_y().round() as i32;
        let mut sh: Vec<f32> = vec![0.0; w_usize * h_usize];
        for y in 0..h_usize {
            let sy: i32 = y as i32 - oy;
            if sy < 0 || sy >= height as i32 {
                continue;
            }
            for x in 0..w_usize {
                let sx: i32 = x as i32 - ox;
                if sx >= 0 && sx < width as i32 {
                    let sidx: usize = sy as usize * w_usize + sx as usize;
                    sh[y * w_usize + x] = glyph_alpha[sidx].max(stroke_alpha[sidx]);
                }
            }
        }
        let blur_r: usize = style.get_shadow_blur_px().round().clamp(0.0, 24.0) as usize;
        if blur_r > 0 {
            blur_alpha_plane(&mut sh, w_usize, h_usize, blur_r);
        }
        sh
    } else {
        Vec::new()
    };
    let fg: [f32; 4] = style.get_color();
    let mut stroke_col: [f32; 4] = style.get_stroke_color();
    stroke_col[3] *= fg[3];
    let dst_px: &mut [[f32; 4]] = canvas.as_mut().as_chunks_mut::<4>().0;
    for i in 0..w_usize * h_usize {
        let mut px: [f32; 4] = dst_px[i];
        if has_shadow && shadow_alpha[i] > 1.0e-4 {
            px = over_straight_rgba(px, sh_col, shadow_alpha[i]);
        }
        if stroke_r > 0.0 && stroke_alpha[i] > 1.0e-4 {
            px = over_straight_rgba(px, stroke_col, stroke_alpha[i]);
        }
        if glyph_alpha[i] > 1.0e-4 {
            px = over_straight_rgba(px, fg, glyph_alpha[i]);
        }
        dst_px[i] = px;
    }
    canvas
}

/// Generates a deterministic 9x9 calligraphic wide-em glyph bitmap for CJK and fullwidth Unicode characters.
///
/// # Arguments
/// - `char` - Wide Unicode or CJK character.
///
/// # Returns
/// - `[u16; 9]` - Nine 9-bit rows (bit 8 is leftmost column).
fn cjk_glyph_9x9(ch: char) -> [u16; 9] {
    match ch {
        '。' => [
            0x000, 0x000, 0x000, 0x000, 0x000, 0x070, 0x088, 0x088, 0x070,
        ],
        '，' | '、' => [
            0x000, 0x000, 0x000, 0x000, 0x000, 0x060, 0x060, 0x020, 0x040,
        ],
        '！' => [
            0x010, 0x010, 0x010, 0x010, 0x010, 0x010, 0x000, 0x010, 0x010,
        ],
        '？' => [
            0x078, 0x084, 0x004, 0x018, 0x010, 0x010, 0x000, 0x010, 0x010,
        ],
        '「' => [
            0x07C, 0x040, 0x040, 0x040, 0x040, 0x000, 0x000, 0x000, 0x000,
        ],
        '」' => [
            0x000, 0x000, 0x000, 0x000, 0x004, 0x004, 0x004, 0x004, 0x07C,
        ],
        '中' => [
            0x010, 0x010, 0x0FE, 0x092, 0x092, 0x0FE, 0x010, 0x010, 0x010,
        ],
        '文' => [
            0x010, 0x010, 0x1FF, 0x044, 0x028, 0x010, 0x028, 0x044, 0x183,
        ],
        '字' => [
            0x010, 0x1FF, 0x101, 0x07C, 0x008, 0x1FF, 0x010, 0x010, 0x030,
        ],
        '幕' => [
            0x044, 0x1FF, 0x07C, 0x044, 0x07C, 0x1FF, 0x092, 0x092, 0x010,
        ],
        _ => {
            let mut h: u32 = (ch as u32).wrapping_mul(2_654_435_761);
            h ^= h >> 13;
            h = h.wrapping_mul(1_597_334_677);
            h ^= h >> 16;
            let mut rows: [u16; 9] = [0u16; 9];
            let has_top_bar: bool = (h & 1) != 0;
            let has_mid_bar: bool = (h & 2) != 0;
            let has_bot_bar: bool = (h & 4) != 0;
            let has_spine: bool = (h & 8) != 0;
            let has_box: bool = (h & 16) != 0;
            let has_diag: bool = (h & 32) != 0;
            if has_top_bar {
                rows[1] |= 0x0FE;
            }
            if has_mid_bar {
                rows[4] |= 0x1FF;
            }
            if has_bot_bar {
                rows[7] |= 0x0FE;
            }
            if has_spine || (!has_box && !has_diag) {
                for row in rows.iter_mut() {
                    *row |= 0x010;
                }
            }
            if has_box {
                rows[2] |= 0x0FE;
                rows[3] |= 0x082;
                rows[4] |= 0x082;
                rows[5] |= 0x082;
                rows[6] |= 0x0FE;
            }
            if has_diag {
                for (k, slot) in rows.iter_mut().enumerate().take(8).skip(1) {
                    *slot |= 1u16 << (8 - k);
                    *slot |= 1u16 << k;
                }
            }
            let detail: u32 = h >> 6;
            for (r, slot) in rows.iter_mut().enumerate() {
                let bits: u16 = ((detail >> ((r * 3) % 24)) & 0x7) as u16;
                *slot |= (bits << 5) | (bits << 1);
                *slot &= 0x1FF;
            }
            rows
        }
    }
}

/// Maps accented Latin-1 characters to their ASCII base letter for readable fallback rendering.
///
/// # Arguments
/// - `char` - Input Unicode character.
///
/// # Returns
/// - `char` - Normalized base ASCII character.
fn normalize_latin_char(ch: char) -> char {
    match ch {
        'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'A',
        'Ç' | 'ç' => 'C',
        'È' | 'É' | 'Ê' | 'Ë' | 'è' | 'é' | 'ê' | 'ë' => 'E',
        'Ì' | 'Í' | 'Î' | 'Ï' | 'ì' | 'í' | 'î' | 'ï' => 'I',
        'Ñ' | 'ñ' => 'N',
        'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'O',
        'Ù' | 'Ú' | 'Û' | 'Ü' | 'ù' | 'ú' | 'û' | 'ü' => 'U',
        'Ý' | 'ý' | 'ÿ' => 'Y',
        _ => ch.to_ascii_uppercase(),
    }
}

/// Returns a 5x7 monochrome glyph bitmap for printable ASCII, Latin-1 and common punctuation.
///
/// # Arguments
/// - `char` - Character to rasterize.
///
/// # Returns
/// - `[u8; 7]` - Seven 5-bit rows.
fn bitmap_glyph_5x7(ch: char) -> [u8; 7] {
    match normalize_latin_char(ch) {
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
        ';' => [0x00, 0x04, 0x04, 0x00, 0x04, 0x04, 0x08],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        '+' => [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00],
        '=' => [0x00, 0x00, 0x1F, 0x00, 0x1F, 0x00, 0x00],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C],
        ',' => [0x00, 0x00, 0x00, 0x00, 0x06, 0x04, 0x08],
        '!' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x00, 0x04],
        '?' => [0x0E, 0x11, 0x01, 0x06, 0x04, 0x00, 0x04],
        '/' => [0x01, 0x02, 0x02, 0x04, 0x08, 0x08, 0x10],
        '(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        ')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        '\'' => [0x04, 0x04, 0x08, 0x00, 0x00, 0x00, 0x00],
        '"' => [0x0A, 0x0A, 0x00, 0x00, 0x00, 0x00, 0x00],
        '_' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1F],
        '%' => [0x19, 0x1A, 0x02, 0x04, 0x08, 0x0B, 0x13],
        _ => [0x1F, 0x11, 0x15, 0x15, 0x15, 0x11, 0x1F],
    }
}
