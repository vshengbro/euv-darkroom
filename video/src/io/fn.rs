use super::*;

/// Renders the requested timeline window into encoded PNG frames across all platforms.
///
/// # Arguments
/// - `&mut VideoSession` - Timeline session.
/// - `&VideoExportOptions` - Export settings.
///
/// # Returns
/// `Result<Vec<Vec<u8>>, String>` - Encoded PNG buffers.
pub(crate) fn render_png_sequence_impl(
    session: &mut VideoSession,
    options: &VideoExportOptions,
) -> Result<Vec<Vec<u8>>, String> {
    let (start, end, fps, out_w, out_h): (f64, f64, f64, u32, u32) =
        resolve_export_params(session, options)?;
    let frame_count: usize = (((end - start) * fps).round().max(1.0)) as usize;
    let mut frames: Vec<Vec<u8>> = Vec::with_capacity(frame_count);
    for idx in 0..frame_count {
        let t: f64 = start + idx as f64 / fps;
        let rendered: Rgba32FImage = session.render_frame_at(t)?;
        let sized: Rgba32FImage = if rendered.dimensions() == (out_w, out_h) {
            rendered
        } else {
            Resampler::resize(&rendered, out_w, out_h, ResampleFilter::Bilinear)?
        };
        frames.push(Formats::encode(&sized, EXT_PNG)?);
    }
    Ok(frames)
}

/// Computes concrete export start, end, fps and even-aligned dimensions.
///
/// # Arguments
/// - `&VideoSession` - Timeline session.
/// - `&VideoExportOptions` - Requested overrides.
///
/// # Returns
/// `Result<(f64, f64, f64, u32, u32), String>` - `(start, end, fps, width, height)`.
fn resolve_export_params(
    session: &VideoSession,
    options: &VideoExportOptions,
) -> Result<(f64, f64, f64, u32, u32), String> {
    let proj: &TimelineProject = session.get_project();
    let total: f64 = proj.duration_sec();
    let start: f64 = options.start_sec().unwrap_or(0.0).max(0.0);
    let end: f64 = options.end_sec().unwrap_or(total);
    if !start.is_finite() || !end.is_finite() || end <= start {
        return Err(ERR_EXPORT_EMPTY.to_string());
    }
    let fps: f64 = if options.get_fps().is_finite() && options.get_fps() > 0.0 {
        options.get_fps()
    } else {
        proj.get_fps().max(1.0)
    };
    let raw_w: u32 = if options.get_width() > 0 {
        options.get_width()
    } else {
        proj.get_width()
    };
    let raw_h: u32 = if options.get_height() > 0 {
        options.get_height()
    } else {
        proj.get_height()
    };
    let out_w: u32 = raw_w.max(16) & !1;
    let out_h: u32 = raw_h.max(16) & !1;
    Ok((start, end, fps, out_w, out_h))
}

/// Resolves the FFmpeg executable path honoring `DARKROOM_FFMPEG_DIR` when set to an absolute path.
///
/// # Returns
/// `PathBuf` - Resolved FFmpeg command path.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn resolve_ffmpeg_bin() -> PathBuf {
    if let Some(dir) = env::var_os(ENV_FFMPEG_DIR) {
        let dir_path: PathBuf = PathBuf::from(dir);
        if dir_path.is_absolute() {
            return dir_path.join(FFMPEG_EXE);
        }
    }
    PathBuf::from(FFMPEG_BIN)
}

/// Builds the FFmpeg audio filter graph string for a timeline window without executing FFmpeg.
///
/// # Arguments
/// - `&TimelineProject` - Timeline project containing video and audio tracks.
/// - `f64` - Export start timestamp in seconds.
/// - `f64` - Export end timestamp in seconds.
///
/// # Returns
/// `String` - Complete `-filter_complex` string, or empty string if no audible clips overlap.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) fn audio_filter_graph_impl(project: &TimelineProject, start: f64, end: f64) -> String {
    let items: Vec<AudioMixItem> = collect_audio_mix_items(project, start, end);
    if items.is_empty() {
        return String::new();
    }
    build_audio_filter_complex(&items, (end - start).max(0.01))
}

/// Probes a video container via desktop `ffmpeg -i` diagnostics.
///
/// # Arguments
/// - `&str` - Local file path.
///
/// # Returns
/// `Result<MediaProbe, String>` - Probed video metadata.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) fn probe_file_impl(path: &str) -> Result<MediaProbe, String> {
    let out: Output = Command::new(resolve_ffmpeg_bin())
        .args([FFMPEG_ARG_NOSTDIN, FFMPEG_ARG_INPUT, path])
        .output()
        .map_err(|_| ERR_FFMPEG_EXEC.to_string())?;
    let stderr: String = String::from_utf8_lossy(&out.stderr).into_owned();
    let mut probe: MediaProbe = MediaProbe::default();
    for line in stderr.lines() {
        let trimmed: &str = line.trim();
        if let Some(pos) = trimmed.find(FFMPEG_TOKEN_DURATION) {
            let after: &str = trimmed[pos + FFMPEG_TOKEN_DURATION.len()..].trim();
            let token: &str = after.split(',').next().unwrap_or("").trim();
            if token != FFMPEG_TOKEN_NA {
                probe.duration_sec = parse_hms(token);
            }
        }
        if trimmed.contains(FFMPEG_TOKEN_VIDEO) {
            if let Some((w, h)) = parse_dimensions(trimmed) {
                probe.set_width(w).set_height(h);
            }
            if let Some(fps) = parse_fps(trimmed) {
                probe.fps = Some(fps);
            }
        }
        if trimmed.contains(FFMPEG_TOKEN_AUDIO) {
            probe.set_has_audio(true);
        }
    }
    if !probe.get_has_audio() && (probe.get_width() == 0 || probe.get_height() == 0) {
        return Err(ERR_FFMPEG_PROBE.to_string());
    }
    Ok(probe)
}

/// Fallback probe stub on non-desktop targets.
///
/// # Arguments
/// - `&str` - Local file path.
///
/// # Returns
/// `Result<MediaProbe, String>` - Platform unsupported error.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
pub(crate) fn probe_file_impl(_path: &str) -> Result<MediaProbe, String> {
    Err(ERR_VIDEO_PLATFORM.to_string())
}

/// Decodes a single linear RGBA32F frame via desktop FFmpeg raw RGBA pipe.
///
/// # Arguments
/// - `&str` - Local video file path.
/// - `f64` - Source timestamp in seconds.
/// - `Option<(u32, u32)>` - Optional target dimensions.
///
/// # Returns
/// `Result<Rgba32FImage, String>` - Decoded linear RGBA32F frame.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) fn decode_frame_impl(
    path: &str,
    time_sec: f64,
    target_dims: Option<(u32, u32)>,
) -> Result<Rgba32FImage, String> {
    let (w, h): (u32, u32) = match target_dims {
        Some((tw, th)) if tw > 0 && th > 0 => (tw, th),
        _ => {
            let p: MediaProbe = probe_file_impl(path)?;
            (p.get_width(), p.get_height())
        }
    };
    let seek: String = format!("{:.6}", time_sec.max(0.0));
    let scale_filter: String = format!("scale={w}:{h}");
    let out: Output = Command::new(resolve_ffmpeg_bin())
        .args([
            FFMPEG_ARG_NOSTDIN,
            FFMPEG_ARG_LOGLEVEL,
            FFMPEG_VAL_ERROR,
            FFMPEG_ARG_SEEK,
            &seek,
            FFMPEG_ARG_INPUT,
            path,
            FFMPEG_ARG_VFRAMES,
            "1",
            FFMPEG_ARG_VF,
            &scale_filter,
            FFMPEG_ARG_FMT,
            FFMPEG_VAL_RAWVIDEO,
            FFMPEG_ARG_PIXFMT,
            FFMPEG_VAL_RGBA,
            FFMPEG_VAL_PIPE_OUT,
        ])
        .output()
        .map_err(|_| ERR_FFMPEG_EXEC.to_string())?;
    let expected: usize = w as usize * h as usize * 4;
    if !out.status.success() || out.stdout.len() != expected {
        return Err(ERR_FFMPEG_DECODE.to_string());
    }
    let linear: Vec<f32> = out
        .stdout
        .as_chunks::<4>()
        .0
        .par_iter()
        .flat_map_iter(|rgba: &[u8; 4]| {
            [
                ColorMath::srgb_to_linear(f32::from(rgba[0]) / 255.0),
                ColorMath::srgb_to_linear(f32::from(rgba[1]) / 255.0),
                ColorMath::srgb_to_linear(f32::from(rgba[2]) / 255.0),
                f32::from(rgba[3]) / 255.0,
            ]
        })
        .collect();
    Rgba32FImage::from_raw(w, h, linear).ok_or_else(|| ERR_FFMPEG_DECODE.to_string())
}

/// Fallback frame decode stub on non-desktop targets.
///
/// # Arguments
/// - `&str` - Local path.
/// - `f64` - Source time.
/// - `Option<(u32, u32)>` - Target dimensions.
///
/// # Returns
/// `Result<Rgba32FImage, String>` - Platform unsupported error.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
pub(crate) fn decode_frame_impl(
    _path: &str,
    _time_sec: f64,
    _target_dims: Option<(u32, u32)>,
) -> Result<Rgba32FImage, String> {
    Err(ERR_VIDEO_PLATFORM.to_string())
}

/// Collects all audible clip segments from video and audio tracks overlapping `[start, end)`.
///
/// # Arguments
/// - `&TimelineProject` - Timeline project containing video and audio tracks.
/// - `f64` - Export window start in seconds.
/// - `f64` - Export window end in seconds.
///
/// # Returns
/// `Vec<AudioMixItem>` - Resolved audible segments ready for FFmpeg mixing.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn collect_audio_mix_items(proj: &TimelineProject, start: f64, end: f64) -> Vec<AudioMixItem> {
    let mut probed: BTreeMap<String, bool> = BTreeMap::new();
    let mut items: Vec<AudioMixItem> = Vec::new();
    for track in proj.get_video_tracks() {
        if !track.get_visible() || track.get_adjustment_track() {
            continue;
        }
        for clip in track.get_clips() {
            if clip.get_muted() || clip.get_volume() <= 0.0 || clip.freeze_frame_sec().is_some() {
                continue;
            }
            let ClipKind::VideoFile { path } = clip.get_kind() else {
                continue;
            };
            let ov_start: f64 = clip.get_timeline_start_sec().max(start);
            let ov_end: f64 = clip.timeline_end_sec().min(end);
            if ov_end - ov_start < 0.01 {
                continue;
            }
            let has_audio: bool = *probed.entry(path.clone()).or_insert_with(|| {
                probe_file_impl(path).is_ok_and(|p: MediaProbe| p.get_has_audio())
            });
            if !has_audio {
                continue;
            }
            let spd: f64 = clip.get_speed().clamp(0.1, 16.0);
            let (src_in, src_out): (f64, f64) = if clip.get_reversed() {
                let hi: f64 = (clip.get_source_out_sec()
                    - (ov_start - clip.get_timeline_start_sec()) * spd)
                    .clamp(clip.get_source_in_sec(), clip.get_source_out_sec());
                let lo: f64 = (clip.get_source_out_sec()
                    - (ov_end - clip.get_timeline_start_sec()) * spd)
                    .clamp(clip.get_source_in_sec(), clip.get_source_out_sec());
                (lo, hi)
            } else {
                let lo: f64 =
                    clip.get_source_in_sec() + (ov_start - clip.get_timeline_start_sec()) * spd;
                let hi: f64 =
                    clip.get_source_in_sec() + (ov_end - clip.get_timeline_start_sec()) * spd;
                (lo, hi)
            };
            if src_out - src_in < 0.01 {
                continue;
            }
            items.push(AudioMixItem {
                path: path.clone(),
                source_in_sec: src_in.max(0.0),
                source_out_sec: src_out.max(src_in + 0.01),
                delay_ms: ((ov_start - start).max(0.0) * 1000.0).round() as u64,
                speed: spd,
                gain: clip.get_volume(),
                pan: 0.0,
                reversed: clip.get_reversed(),
                fade_in_sec: clip.get_fade_in_sec().max(0.0),
                fade_out_sec: clip.get_fade_out_sec().max(0.0),
            });
        }
    }
    let any_solo: bool = proj
        .get_audio_tracks()
        .iter()
        .any(|t: &AudioTrack| t.get_solo());
    for atrack in proj.get_audio_tracks() {
        if atrack.get_muted() || (any_solo && !atrack.get_solo()) || atrack.get_gain() <= 0.0 {
            continue;
        }
        for aclip in atrack.get_clips() {
            let eff_gain: f32 = aclip.get_gain() * atrack.get_gain();
            if aclip.get_muted() || eff_gain <= 0.0 {
                continue;
            }
            let a_start: f64 = aclip.get_timeline_start_sec();
            let a_dur: f64 = (aclip.get_source_out_sec() - aclip.get_source_in_sec()).max(0.0);
            let ov_start: f64 = a_start.max(start);
            let ov_end: f64 = (a_start + a_dur).min(end);
            if ov_end - ov_start < 0.01 {
                continue;
            }
            let path: &String = aclip.get_source_path();
            let has_audio: bool = *probed.entry(path.clone()).or_insert_with(|| {
                probe_file_impl(path).is_ok_and(|p: MediaProbe| p.get_has_audio())
            });
            if !has_audio {
                continue;
            }
            let src_in: f64 = aclip.get_source_in_sec() + (ov_start - a_start);
            let src_out: f64 = aclip.get_source_in_sec() + (ov_end - a_start);
            let eff_pan: f32 = (atrack.get_pan() + aclip.get_pan()).clamp(-1.0, 1.0);
            items.push(AudioMixItem {
                path: path.clone(),
                source_in_sec: src_in.max(0.0),
                source_out_sec: src_out.max(src_in + 0.01),
                delay_ms: ((ov_start - start).max(0.0) * 1000.0).round() as u64,
                speed: 1.0,
                gain: eff_gain,
                pan: eff_pan,
                reversed: false,
                fade_in_sec: aclip.get_fade_in_sec().max(0.0),
                fade_out_sec: aclip.get_fade_out_sec().max(0.0),
            });
        }
    }
    items
}

/// Formats an FFmpeg `-filter_complex` audio mixing graph producing `[aout]`.
///
/// # Arguments
/// - `&[AudioMixItem]` - Resolved audio segments matching inputs `1..=N`.
/// - `f64` - Total output duration in seconds.
///
/// # Returns
/// `String` - Complete FFmpeg filter graph string.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn build_audio_filter_complex(items: &[AudioMixItem], total_dur: f64) -> String {
    let mut chains: Vec<String> = Vec::with_capacity(items.len() + 1);
    let mut labels: Vec<String> = Vec::with_capacity(items.len());
    for (idx, item) in items.iter().enumerate() {
        let input_idx: usize = idx + 1;
        let label: String = format!("[a{input_idx}]");
        let mut filters: Vec<String> = vec![
            format!(
                "atrim=start={:.6}:end={:.6}",
                item.get_source_in_sec(),
                item.get_source_out_sec()
            ),
            FFMPEG_FILTER_ASETPTS.to_string(),
        ];
        if item.get_reversed() {
            filters.push(FFMPEG_FILTER_AREVERSE.to_string());
        }
        let mut rem_speed: f64 = item.get_speed().clamp(0.1, 16.0);
        while rem_speed > 2.0 {
            filters.push(FFMPEG_FILTER_ATEMPO_UP.to_string());
            rem_speed *= 0.5;
        }
        while rem_speed < 0.5 {
            filters.push(FFMPEG_FILTER_ATEMPO_DN.to_string());
            rem_speed *= 2.0;
        }
        if (rem_speed - 1.0).abs() > 1.0e-3 {
            filters.push(format!("atempo={rem_speed:.6}"));
        }
        if (item.get_gain() - 1.0).abs() > 1.0e-3 {
            filters.push(format!("volume={:.4}", item.get_gain()));
        }
        let pan: f32 = item.get_pan().clamp(-1.0, 1.0);
        if pan.abs() > 1.0e-3 {
            let left: f32 = (1.0 - pan.max(0.0)).clamp(0.0, 1.0);
            let right: f32 = (1.0 + pan.min(0.0)).clamp(0.0, 1.0);
            filters.push(FFMPEG_FILTER_STEREO.to_string());
            filters.push(format!("pan=stereo|c0={left:.4}*c0|c1={right:.4}*c1"));
        }
        let seg_dur: f64 = ((item.get_source_out_sec() - item.get_source_in_sec())
            / item.get_speed().max(0.1))
        .max(0.01);
        if item.get_fade_in_sec() > 1.0e-3 {
            let fi: f64 = item.get_fade_in_sec().min(seg_dur);
            filters.push(format!("afade=t=in:st=0:d={fi:.4}"));
        }
        if item.get_fade_out_sec() > 1.0e-3 {
            let fo: f64 = item.get_fade_out_sec().min(seg_dur);
            let st: f64 = (seg_dur - fo).max(0.0);
            filters.push(format!("afade=t=out:st={st:.4}:d={fo:.4}"));
        }
        if item.get_delay_ms() > 0 {
            let dms: u64 = item.get_delay_ms();
            filters.push(format!("adelay={dms}|{dms}"));
        }
        chains.push(format!("[{input_idx}:a]{}{label}", filters.join(",")));
        labels.push(label);
    }
    if labels.len() == 1 {
        chains.push(format!(
            "{}atrim=0:{total_dur:.6},asetpts=PTS-STARTPTS{FFMPEG_VAL_MAP_AOUT}",
            labels[0]
        ));
    } else {
        chains.push(format!(
            "{}amix=inputs={}:duration=longest:normalize=0,atrim=0:{total_dur:.6},asetpts=PTS-STARTPTS{FFMPEG_VAL_MAP_AOUT}",
            labels.join(""),
            labels.len()
        ));
    }
    chains.join(";")
}

/// Pre-decodes continuous `VideoFile` clip segments into `FrameCache` with one FFmpeg stream per clip.
///
/// # Arguments
/// - `&mut VideoSession` - Active timeline session.
/// - `f64` - Export start time in seconds.
/// - `f64` - Export end time in seconds.
/// - `f64` - Output export frame rate.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn prefill_export_cache(session: &mut VideoSession, start: f64, end: f64, fps: f64) {
    let proj_w: u32 = session.get_project().get_width();
    let proj_h: u32 = session.get_project().get_height();
    let proj_fps: f64 = session.get_project().get_fps().max(1.0);
    if (fps - proj_fps).abs() > 1.0e-3 || proj_w == 0 || proj_h == 0 {
        return;
    }
    let frame_bytes: usize = proj_w as usize * proj_h as usize * 4;
    let clips: Vec<(String, f64, f64)> = session
        .get_project()
        .get_video_tracks()
        .iter()
        .filter(|t: &&VideoTrack| t.get_visible() && !t.get_adjustment_track())
        .flat_map(|t: &VideoTrack| t.get_clips().iter())
        .filter_map(|c: &VideoClip| {
            if (c.get_speed() - 1.0).abs() > 1.0e-3
                || c.get_reversed()
                || c.freeze_frame_sec().is_some()
            {
                return None;
            }
            let ClipKind::VideoFile { path } = c.get_kind() else {
                return None;
            };
            let ov_start: f64 = c.get_timeline_start_sec().max(start);
            let ov_end: f64 = c.timeline_end_sec().min(end);
            if ov_end <= ov_start {
                return None;
            }
            let src_start: f64 =
                (c.get_source_in_sec() + (ov_start - c.get_timeline_start_sec())).max(0.0);
            let src_end: f64 =
                (c.get_source_in_sec() + (ov_end - c.get_timeline_start_sec())).max(src_start);
            Some((path.clone(), src_start, src_end))
        })
        .collect();
    let frame_f32_bytes: usize = proj_w as usize * proj_h as usize * 4 * size_of::<f32>();
    let budget_frames: usize =
        (session.get_frame_cache().get_max_bytes() / frame_f32_bytes.max(1)).clamp(1, 240);
    for (path, src_start, src_end) in clips {
        let count: usize =
            (((src_end - src_start) * proj_fps).ceil() as usize + 2).min(budget_frames);
        if count < 3 {
            continue;
        }
        let seek_arg: String = format!("{src_start:.6}");
        let vf_arg: String = format!("fps={proj_fps:.6},scale={proj_w}:{proj_h}");
        let count_arg: String = count.to_string();
        let Ok(out) = Command::new(resolve_ffmpeg_bin())
            .args([
                FFMPEG_ARG_NOSTDIN,
                FFMPEG_ARG_LOGLEVEL,
                FFMPEG_VAL_ERROR,
                FFMPEG_ARG_SEEK,
                &seek_arg,
                FFMPEG_ARG_INPUT,
                &path,
                FFMPEG_ARG_VFRAMES,
                &count_arg,
                FFMPEG_ARG_VF,
                &vf_arg,
                FFMPEG_ARG_FMT,
                FFMPEG_VAL_RAWVIDEO,
                FFMPEG_ARG_PIXFMT,
                FFMPEG_VAL_RGBA,
                FFMPEG_VAL_PIPE_OUT,
            ])
            .output()
        else {
            continue;
        };
        if !out.status.success() || out.stdout.len() < frame_bytes {
            continue;
        }
        let decoded_count: usize = (out.stdout.len() / frame_bytes).min(budget_frames);
        let needed_cap: usize = session
            .get_frame_cache()
            .get_capacity()
            .max(decoded_count)
            .min(budget_frames);
        session.get_mut_frame_cache().set_capacity(needed_cap);
        let base_idx: i64 = (src_start * proj_fps).round() as i64;
        for f_i in 0..decoded_count {
            let chunk: &[u8] = &out.stdout[f_i * frame_bytes..(f_i + 1) * frame_bytes];
            let linear: Vec<f32> = chunk
                .as_chunks::<4>()
                .0
                .par_iter()
                .flat_map_iter(|rgba: &[u8; 4]| {
                    [
                        ColorMath::srgb_to_linear(f32::from(rgba[0]) / 255.0),
                        ColorMath::srgb_to_linear(f32::from(rgba[1]) / 255.0),
                        ColorMath::srgb_to_linear(f32::from(rgba[2]) / 255.0),
                        f32::from(rgba[3]) / 255.0,
                    ]
                })
                .collect();
            if let Some(img) = Rgba32FImage::from_raw(proj_w, proj_h, linear) {
                session.get_mut_frame_cache().insert(
                    path.clone(),
                    base_idx + f_i as i64,
                    Arc::new(img),
                );
            }
        }
    }
}

/// Exports a rendered multi-track timeline to a local video container or PNG sequence directory.
///
/// # Arguments
/// - `&mut VideoSession` - Timeline session.
/// - `&str` - Output file path (or directory for `PngSequence`).
/// - `&VideoExportOptions` - Codec, resolution, fps and quality settings.
///
/// # Returns
/// `Result<usize, String>` - Number of frames exported.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) fn export_to_file_impl(
    session: &mut VideoSession,
    output_path: &str,
    options: &VideoExportOptions,
) -> Result<usize, String> {
    let (start, end, fps, out_w, out_h): (f64, f64, f64, u32, u32) =
        resolve_export_params(session, options)?;
    if options.get_codec() == VideoCodec::PngSequence {
        let dir: &Path = Path::new(output_path);
        fs::create_dir_all(dir).map_err(|_| ERR_FFMPEG_ENCODE.to_string())?;
        let pngs: Vec<Vec<u8>> = render_png_sequence_impl(session, options)?;
        for (i, bytes) in pngs.iter().enumerate() {
            let file: String = format!("frame_{i:06}.png");
            fs::write(dir.join(file), bytes).map_err(|_| ERR_FFMPEG_ENCODE.to_string())?;
        }
        return Ok(pngs.len());
    }
    let frame_count: usize = (((end - start) * fps).round().max(1.0)) as usize;
    let size_arg: String = format!("{out_w}x{out_h}");
    let rate_arg: String = format!("{fps:.6}");
    let crf_arg: String = options.get_crf().min(51).to_string();
    let mut args: Vec<String> = vec![
        FFMPEG_ARG_OVERWRITE.to_string(),
        FFMPEG_ARG_LOGLEVEL.to_string(),
        FFMPEG_VAL_ERROR.to_string(),
        FFMPEG_ARG_FMT.to_string(),
        FFMPEG_VAL_RAWVIDEO.to_string(),
        FFMPEG_ARG_PIXFMT.to_string(),
        FFMPEG_VAL_RGBA.to_string(),
        FFMPEG_ARG_SIZE.to_string(),
        size_arg,
        FFMPEG_ARG_RATE.to_string(),
        rate_arg,
        FFMPEG_ARG_INPUT.to_string(),
        FFMPEG_VAL_PIPE_IN.to_string(),
    ];
    let audio_items: Vec<AudioMixItem> =
        if options.get_include_audio() && options.get_codec() != VideoCodec::Gif {
            collect_audio_mix_items(session.get_project(), start, end)
        } else {
            Vec::new()
        };
    for item in &audio_items {
        args.push(FFMPEG_ARG_INPUT.to_string());
        args.push(item.get_path().clone());
    }
    if !audio_items.is_empty() {
        let graph: String = build_audio_filter_complex(&audio_items, (end - start).max(0.01));
        args.extend([
            FFMPEG_ARG_FILTER_COMPLEX.to_string(),
            graph,
            FFMPEG_ARG_MAP.to_string(),
            FFMPEG_VAL_MAP_V0.to_string(),
            FFMPEG_ARG_MAP.to_string(),
            FFMPEG_VAL_MAP_AOUT.to_string(),
        ]);
    }
    match options.get_codec() {
        VideoCodec::H264 => {
            args.extend([
                FFMPEG_ARG_VCODEC.to_string(),
                FFMPEG_CODEC_H264.to_string(),
                FFMPEG_ARG_PIXFMT.to_string(),
                FFMPEG_VAL_YUV420P.to_string(),
                FFMPEG_ARG_CRF.to_string(),
                crf_arg,
                FFMPEG_ARG_MOVFLAGS.to_string(),
                FFMPEG_VAL_FASTSTART.to_string(),
            ]);
        }
        VideoCodec::H265 => {
            args.extend([
                FFMPEG_ARG_VCODEC.to_string(),
                FFMPEG_CODEC_H265.to_string(),
                FFMPEG_ARG_PIXFMT.to_string(),
                FFMPEG_VAL_YUV420P.to_string(),
                FFMPEG_ARG_CRF.to_string(),
                crf_arg,
            ]);
        }
        VideoCodec::Vp9 => {
            args.extend([
                FFMPEG_ARG_VCODEC.to_string(),
                FFMPEG_CODEC_VP9.to_string(),
                FFMPEG_ARG_PIXFMT.to_string(),
                FFMPEG_VAL_YUV420P.to_string(),
                FFMPEG_ARG_CRF.to_string(),
                crf_arg,
            ]);
        }
        VideoCodec::ProRes => {
            args.extend([
                FFMPEG_ARG_VCODEC.to_string(),
                FFMPEG_CODEC_PRORES.to_string(),
                FFMPEG_ARG_PIXFMT.to_string(),
                FFMPEG_VAL_YUVA444P.to_string(),
            ]);
        }
        VideoCodec::Gif => {
            args.extend([FFMPEG_ARG_VCODEC.to_string(), FFMPEG_CODEC_GIF.to_string()]);
        }
        VideoCodec::PngSequence => {}
    }
    if !audio_items.is_empty() {
        let acodec: &str = if options.get_codec() == VideoCodec::Vp9 {
            FFMPEG_ACODEC_OPUS
        } else {
            FFMPEG_ACODEC_AAC
        };
        let kbps: u32 = options.get_audio_bitrate_kbps().clamp(32, 512);
        args.extend([
            FFMPEG_ARG_ACODEC.to_string(),
            acodec.to_string(),
            FFMPEG_ARG_ABITRATE.to_string(),
            format!("{kbps}k"),
            FFMPEG_ARG_SHORTEST.to_string(),
        ]);
    }
    args.push(output_path.to_string());
    let mut child: Child = Command::new(resolve_ffmpeg_bin())
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| ERR_FFMPEG_EXEC.to_string())?;
    let mut stdin: ChildStdin = child
        .stdin
        .take()
        .ok_or_else(|| ERR_FFMPEG_EXEC.to_string())?;
    prefill_export_cache(session, start, end, fps);
    for idx in 0..frame_count {
        let t: f64 = start + idx as f64 / fps;
        let rendered: Rgba32FImage = session.render_frame_at(t)?;
        let sized: Rgba32FImage = if rendered.dimensions() == (out_w, out_h) {
            rendered
        } else {
            Resampler::resize(&rendered, out_w, out_h, ResampleFilter::Bilinear)?
        };
        let bytes: Vec<u8> = sized
            .as_raw()
            .as_chunks::<4>()
            .0
            .par_iter()
            .flat_map_iter(|px: &[f32; 4]| {
                [
                    ColorMath::linear_to_srgb_u8(px[0]),
                    ColorMath::linear_to_srgb_u8(px[1]),
                    ColorMath::linear_to_srgb_u8(px[2]),
                    (px[3].clamp(0.0, 1.0) * 255.0).round() as u8,
                ]
            })
            .collect();
        stdin
            .write_all(&bytes)
            .map_err(|_| ERR_FFMPEG_ENCODE.to_string())?;
    }
    drop(stdin);
    let output: Output = child
        .wait_with_output()
        .map_err(|_| ERR_FFMPEG_ENCODE.to_string())?;
    if !output.status.success() {
        return Err(ERR_FFMPEG_ENCODE.to_string());
    }
    Ok(frame_count)
}

/// Fallback export stub on non-desktop targets.
///
/// # Arguments
/// - `&mut VideoSession` - Timeline session.
/// - `&str` - Destination path.
/// - `&VideoExportOptions` - Export options.
///
/// # Returns
/// `Result<usize, String>` - Platform unsupported error.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
pub(crate) fn export_to_file_impl(
    _session: &mut VideoSession,
    _output_path: &str,
    _options: &VideoExportOptions,
) -> Result<usize, String> {
    Err(ERR_VIDEO_PLATFORM.to_string())
}

/// Parses `HH:MM:SS.ff` into seconds.
///
/// # Arguments
/// - `&str` - Duration token.
///
/// # Returns
/// `Option<f64>` - Duration in seconds.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn parse_hms(token: &str) -> Option<f64> {
    let mut parts: Split<'_, char> = token.split(':');
    let h: f64 = parts.next()?.trim().parse().ok()?;
    let m: f64 = parts.next()?.trim().parse().ok()?;
    let s: f64 = parts.next()?.trim().parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + s)
}

/// Extracts `WxH` dimensions from an FFmpeg `Video:` stream description line.
///
/// # Arguments
/// - `&str` - FFmpeg stream line.
///
/// # Returns
/// `Option<(u32, u32)>` - Width and height.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn parse_dimensions(line: &str) -> Option<(u32, u32)> {
    for part in line.split(',') {
        let token: &str = part.split_whitespace().next().unwrap_or("");
        if let Some((w_s, h_s)) = token.split_once('x')
            && let (Ok(w), Ok(h)) = (w_s.parse::<u32>(), h_s.parse::<u32>())
            && w >= 16
            && h >= 16
        {
            return Some((w, h));
        }
    }
    None
}

/// Extracts floating-point `fps` from an FFmpeg `Video:` stream description line.
///
/// # Arguments
/// - `&str` - FFmpeg stream line.
///
/// # Returns
/// `Option<f64>` - Frame rate in fps.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn parse_fps(line: &str) -> Option<f64> {
    for part in line.split(',') {
        let trimmed: &str = part.trim();
        if let Some(num) = trimmed.strip_suffix(FFMPEG_TOKEN_FPS)
            && let Ok(val) = num.trim().parse::<f64>()
            && val.is_finite()
            && val > 0.0
        {
            return Some(val);
        }
    }
    None
}
